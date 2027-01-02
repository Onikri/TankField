//! Path search on the engine navigation mesh (Base98785): `0xa7f320(ctx, &request)` -> `0xa6a860` and the query
//! ring `[0x36351a8]` that carries its result back to the planner (`0xa7a3f0`, `0xa7a4d0`).
//! [NavMesh wave, 2026-12-07] being ported; checked by replaying `.codex-local/sim-host/navq/astar.bin`.
//!
//! `0xa6a860(id, ring, slot, layer, &request)` is an A* over the triangles of the layer's mesh (from the triangle of
//! `request.from` to the one of `request.to`, nodes `{parent, g, f}` + a binary heap of `{triangle, f, entry point}`),
//! followed by a funnel pass over the triangle chain that yields at most two waypoints. Everything it reports goes to
//! the ring slot: waypoints at `+0x124 + slot * 0x10`, a 0x40-byte result block at `+0x2b28 + slot * 0x40`, the flag
//! byte `+4 + slot` (`|= 0xa`, bit 0 = "blocking edge at `+0x24 + slot * 8`").
//!
//! Only the layer mode `+0x48 != 1` is ported (the recorded layers all have mode 0); mode 1 would use `0xa7f6a0` and
//! `0xa75900` in place of `0xa826b0` / `0xa76460` and is reported as an error.

use crate::engine_math::{isqrt64, normalize};
use crate::navmesh::NavMesh;
use crate::navmesh_query::{push_to_clearance_edge, segment_clear_edge, NavLayer};

pub const RING_SIZE: usize = 0x3400;
const RING_FLAGS: usize = 4;
const RING_EDGE: usize = 0x24;
const RING_WAYPOINTS: usize = 0x124;
const RING_BLOCK: usize = 0x2b28;

/// The query ring object `[0x36351a8]`, kept as raw bytes (0x3400 are recorded).
#[derive(Clone, Debug)]
pub struct Ring {
    pub bytes: Vec<u8>,
}

impl Ring {
    pub fn from_bytes(raw: &[u8]) -> Self {
        let mut bytes = raw.to_vec();
        bytes.resize(RING_SIZE, 0);
        Self { bytes }
    }

    pub fn flag(&self, slot: u32) -> u8 {
        self.bytes[RING_FLAGS + slot as usize]
    }

    fn set_flag(&mut self, slot: u32, v: u8) {
        self.bytes[RING_FLAGS + slot as usize] = v;
    }

    /// The 8 bytes at `+0x24 + slot * 8` (blocking edge: high dword = first vertex word, low = second).
    pub fn edge(&self, slot: u32) -> u64 {
        let o = RING_EDGE + slot as usize * 8;
        u64::from_le_bytes(self.bytes[o..o + 8].try_into().unwrap())
    }

    fn set_edge(&mut self, slot: u32, v: u64) {
        let o = RING_EDGE + slot as usize * 8;
        self.bytes[o..o + 8].copy_from_slice(&v.to_le_bytes());
    }

    /// Offset of the result block of a slot.
    pub fn block_offset(slot: u32) -> usize {
        RING_BLOCK + slot as usize * 0x40
    }

    pub(crate) fn write_edge_hit(&mut self, slot: u32, edge: u64) {
        self.set_edge(slot, edge);
        let f = self.flag(slot);
        self.set_flag(slot, f | 1);
    }
}

/// The request `0xb83810` builds (0x28 bytes).
#[derive(Clone, Debug, Default)]
pub struct PathRequest {
    pub from: (i32, i32),
    pub to: (i32, i32),
    /// `+0x10`: agent radius (1/256 cell).
    pub radius: i32,
    /// `+0x14`: clearance used for the "near the target" threshold and the `0xa76d00` test.
    pub clearance: i32,
    /// `+0x18`: cost limit (`0x10000` when zero).
    pub limit: u32,
    /// `+0x1c`: scale (20.12) of the funnel margin.
    pub scale: i32,
    /// `+0x20`: pointer to per-triangle flag bytes (None = null).
    pub flags: Option<Vec<u8>>,
}

impl PathRequest {
    pub fn from_bytes(raw: &[u8]) -> Self {
        let i = |o: usize| i32::from_le_bytes(raw[o..o + 4].try_into().unwrap());
        Self {
            from: (i(0), i(4)),
            to: (i(8), i(12)),
            radius: i(0x10),
            clearance: i(0x14),
            limit: i(0x18) as u32,
            scale: i(0x1c),
            flags: None,
        }
    }
}

// ---- packed point helpers (x bits 0..11, y bits 12..23, nibble 24..27) ---------------------------------------------

#[inline]
fn px(p: u32) -> i32 {
    (p & 0xfff) as i32
}

#[inline]
fn py(p: u32) -> i32 {
    ((p >> 12) & 0xfff) as i32
}

/// `((base + add) ^ base) & 0xfff ^ base`: low 12 bits of `base + add`, the other bits of `base`.
#[inline]
fn set_x(base: u32, add: i32) -> u32 {
    ((base.wrapping_add(add as u32) ^ base) & 0xfff) ^ base
}

/// `((add * 0x1000 + base) ^ base) & 0xfff000 ^ base`.
#[inline]
fn set_y(base: u32, add: i32) -> u32 {
    (((add.wrapping_mul(0x1000) as u32).wrapping_add(base) ^ base) & 0xfff000) ^ base
}

/// Engine idiom: `floor(sqrt(x))` (`cvtsi2ss/sqrtss` estimate corrected to the exact value, x < 2^25).
fn floor_sqrt(x: u32) -> i32 {
    let mut s = ((x as f64).sqrt()) as u32;
    while s.wrapping_mul(s) > x {
        s -= 1;
    }
    while (s + 1).wrapping_mul(s + 1) <= x {
        s += 1;
    }
    s as i32
}

/// `0xa77100(&out, a, b, p)`: `p` projected onto the segment `a`-`b` (truncating integer division).
fn proj_segment(a: u32, b: u32, p: u32) -> u32 {
    let dy = py(b).wrapping_sub(py(a));
    let dx = px(b).wrapping_sub(px(a));
    let dot = (py(p).wrapping_sub(py(a))).wrapping_mul(dy).wrapping_add((px(p).wrapping_sub(px(a))).wrapping_mul(dx));
    if dot < 1 {
        return a;
    }
    let len2 = dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx));
    if dot < len2 {
        let qx = ((dx as i64).wrapping_mul(dot as i64) / len2 as i64) as i32;
        let qy = ((dy as i64).wrapping_mul(dot as i64) / len2 as i64) as i32;
        let a1 = set_x(a, qx);
        set_y(a1, qy)
    } else {
        b
    }
}

/// `0xa76f40(&out, a, b, c, p)`: the point of the triangle (a, b, c) closest to `p` (Voronoi regions).
fn closest_in_triangle(a: u32, b: u32, c: u32, p: u32) -> u32 {
    let (ax, ay, bx, by, cx, cy, qx, qy) = (px(a), py(a), px(b), py(b), px(c), py(c), px(p), py(p));
    let m = |x: i32, y: i32| x.wrapping_mul(y);
    let d1 = m(ax.wrapping_sub(qx), by.wrapping_sub(qy)).wrapping_sub(m(bx.wrapping_sub(qx), ay.wrapping_sub(qy)));
    if d1 < 1 {
        let d2 = m(cy.wrapping_sub(qy), bx.wrapping_sub(qx)).wrapping_sub(m(cx.wrapping_sub(qx), by.wrapping_sub(qy)));
        if 0 < d2 {
            let t = m(qy.wrapping_sub(cy), by.wrapping_sub(cy)).wrapping_add(m(bx.wrapping_sub(cx), qx.wrapping_sub(cx)));
            if t < 1 {
                return proj_segment(c, a, p);
            }
            return proj_segment(b, c, p);
        }
        let d3 = m(cx.wrapping_sub(qx), ay.wrapping_sub(qy)).wrapping_sub(m(cy.wrapping_sub(qy), ax.wrapping_sub(qx)));
        if d3 < 1 {
            return p;
        }
    } else {
        let t1 = m(qy.wrapping_sub(ay), by.wrapping_sub(ay)).wrapping_add(m(bx.wrapping_sub(ax), qx.wrapping_sub(ax)));
        if 0 < t1 {
            let t2 = m(qx.wrapping_sub(bx), ax.wrapping_sub(bx)).wrapping_add(m(ay.wrapping_sub(by), qy.wrapping_sub(by)));
            if 0 < t2 {
                return proj_segment(a, b, p);
            }
            return proj_segment(b, c, p);
        }
    }
    proj_segment(c, a, p)
}

/// `0xa7e300(&out, a, b)`: midpoint of the packed points (`/ 2` truncating), other bits of `a`.
fn mid_xy(a: u32, b: u32) -> u32 {
    let u = set_x(a, (px(b).wrapping_sub(px(a))) / 2);
    set_y(u, (py(b).wrapping_sub(py(a))) / 2)
}

/// `0xa771f0(&out, thr, a, b, p)`: entry point of the edge `a`-`b` for the point `p`, the edge shrunk until its squared
/// length is within `thr` (midpoint when it is shorter than `4 * thr`).
fn edge_entry(thr: u32, a: u32, b: u32, p: u32) -> u32 {
    let mut dx = px(b).wrapping_sub(px(a));
    let mut dy = py(b).wrapping_sub(py(a));
    let mut len = (dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx))) as u32;
    if len < thr.wrapping_mul(4) {
        let u = set_x(a, dx / 2);
        return set_y(u, dy / 2);
    }
    loop {
        len >>= 2;
        dx /= 2;
        dy /= 2;
        if len <= thr {
            break;
        }
    }
    let a1 = set_y(set_x(a, dx), dy);
    let b1 = set_y(set_x(b, dx.wrapping_neg()), dy.wrapping_neg());
    proj_segment(a1, b1, p)
}

/// `0xa7caa0(&p, r2, a, b)`: the point `p` (1/256 mesh cells) is closer than `sqrt(r2)` to the segment `a`-`b`; false
/// whenever a 64-bit intermediate does not fit in 32 bits.
fn near_segment(p: (i32, i32), r2: u32, a: u32, b: u32) -> bool {
    let (ax, ay, bx, by) = (px(a), py(a), px(b), py(b));
    let dx = (p.0.wrapping_sub(ax.wrapping_mul(0x100))) as i64;
    let dy = (p.1.wrapping_sub(ay.wrapping_mul(0x100))) as i64;
    let ex = (bx - ax) as i64;
    let ey = (by - ay) as i64;
    let dot = ex.wrapping_mul(dx).wrapping_add(ey.wrapping_mul(dy));
    if dot < 1 {
        let d2 = (dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))) as u64;
        if d2 >> 32 != 0 {
            return false;
        }
        return (d2 as u32) < r2;
    }
    let len2 = ((by - ay).wrapping_mul(by - ay).wrapping_add((bx - ax).wrapping_mul(bx - ax))) as u32;
    if (dot as u64) < u64::from(len2) << 8 {
        let cross = ex.wrapping_mul(dy).wrapping_sub(ey.wrapping_mul(dx));
        let abs = if cross < 0 { cross.wrapping_neg() } else { cross } as u64;
        if abs >> 32 != 0 {
            return false;
        }
        let lo = abs & 0xffff_ffff;
        return lo.wrapping_mul(lo) < u64::from(r2).wrapping_mul(u64::from(len2));
    }
    let dx2 = (p.0.wrapping_sub(bx.wrapping_mul(0x100))) as i64;
    let dy2 = (p.1.wrapping_sub(by.wrapping_mul(0x100))) as i64;
    let d2 = (dx2.wrapping_mul(dx2).wrapping_add(dy2.wrapping_mul(dy2))) as u64;
    if d2 >> 32 != 0 {
        return false;
    }
    (d2 as u32) < r2
}

/// `0xa76360(thr, a, p, b, flip)`: the clearance test of the apex `p` against the edge (`a`, `b`).
fn edge_wide_enough(thr: u32, a: u32, p: u32, b: u32, flip: bool) -> bool {
    if thr == 0 {
        return true;
    }
    let (base, end) = if flip { (b, a) } else { (a, b) };
    let by_ = py(base);
    let dy = py(end).wrapping_sub(by_);
    let dx = px(end).wrapping_sub(px(base));
    let qx = px(p).wrapping_sub(px(base));
    let qy = py(p).wrapping_sub(by_);
    let dot = (dy.wrapping_mul(qy).wrapping_add(dx.wrapping_mul(qx))) as u32;
    if (dot as i32) < 1 {
        return thr <= (dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx))) as u32;
    }
    let len2q = (qy.wrapping_mul(qy).wrapping_add(qx.wrapping_mul(qx))) as u32;
    if dot < len2q {
        let cross = ((dy.wrapping_sub(qy)).wrapping_mul(dx).wrapping_sub((dx.wrapping_sub(qx)).wrapping_mul(dy))) as i64;
        let c2 = cross.wrapping_mul(cross) as u64;
        let t = u64::from(len2q).wrapping_mul(u64::from(thr));
        return t < c2 || t.wrapping_sub(c2) == 0;
    }
    true
}

/// `0xa76d00(&point, r, a, b)`: the point is closer than `r` to the line through the vertices `a`, `b`.
fn near_line(p: (i32, i32), r: i32, a: u32, b: u32) -> bool {
    let (ax, ay, bx, by) = (px(a), py(a), px(b), py(b));
    let ex = bx - ax;
    let ey = by - ay;
    let cross = ((p.1.wrapping_sub(ay.wrapping_mul(0x100))) as i64)
        .wrapping_mul((bx - ax) as i64)
        .wrapping_sub(((p.0.wrapping_sub(ax.wrapping_mul(0x100))) as i64).wrapping_mul((by - ay) as i64));
    let abs = if cross < 0 { cross.wrapping_neg() } else { cross } as u64;
    if (abs >> 32) as i32 != 0 {
        return false;
    }
    let len2 = ey.wrapping_mul(ey).wrapping_add(ex.wrapping_mul(ex)) as u32;
    let rhs = u64::from(len2).wrapping_mul(r as i64 as u64).wrapping_mul(r as i64 as u64);
    let lo = abs & 0xffff_ffff;
    lo.wrapping_mul(lo) < rhs
}

/// `0xa7d5e0(&a, &b, margin)`: shrinks the portal `a`-`b` by `margin + 0x100` at both ends (both become the midpoint
/// when it is shorter than `2 * margin + 0x200`).
fn shrink_portal(a: &mut (i32, i32), b: &mut (i32, i32), margin: i32) {
    let mut d = [b.0.wrapping_sub(a.0), b.1.wrapping_sub(a.1)];
    let len = normalize(&mut d) as i32;
    if len <= margin.wrapping_mul(2).wrapping_add(0x200) {
        let m = (
            (b.0.wrapping_add(a.0)) / 2,
            (b.1.wrapping_add(a.1)) / 2,
        );
        *a = m;
        *b = m;
        return;
    }
    let sx = ((d[0] as i64).wrapping_mul(margin.wrapping_add(0x100) as i64) >> 12) as i32;
    let sy = ((d[1] as i64).wrapping_mul(margin.wrapping_add(0x100) as i64) >> 12) as i32;
    a.0 = a.0.wrapping_add(sx);
    a.1 = a.1.wrapping_add(sy);
    b.0 = b.0.wrapping_sub(sx);
    b.1 = b.1.wrapping_sub(sy);
}

/// Waypoint list of the funnel pass: `cnt` is the engine's count word (shared with slot 0), points live in 1..=3.
#[derive(Clone, Copy, Debug)]
struct List {
    cnt: u32,
    p: [(i32, i32); 4],
}

/// The 0x40-byte result block of the ring slot.
#[derive(Clone, Copy, Debug)]
struct Block {
    id: u32,
    f4: u32,
    f8: u64,
    limit: u32,
    cnt: i32,
    tri_s: u32,
    pt1: (i32, i32),
    pt2: (i32, i32),
    flag: u8,
    t30: u32,
    t38: u64,
}

struct Out {
    blk: Block,
    wp: [(i32, i32); 2],
}

/// Counters of the code paths a run took (test diagnostics).
#[derive(Clone, Debug, Default)]
pub struct PathStats {
    pub same_triangle: u32,
    pub funnel: u32,
    pub simple: u32,
    pub fallback_best: u32,
    pub cost_limit: u32,
    pub max_heap: u32,
    pub last_heap: u32,
    pub last_pops: u32,
    pub c510: u32,
    pub c_near: u32,
    pub c_notwide: u32,
    pub c_start: u32,
    pub c_mask: u32,
}

struct Search<'a> {
    mesh: &'a mut NavMesh,
    layer: &'a NavLayer,
    ring: &'a mut Ring,
    slot: u32,
    req: &'a PathRequest,
    r: i32,
    rr16: u32,
    thr: u32,
}

impl Search<'_> {
    fn cls(&self, region: u8) -> u8 {
        self.layer.bytes[0x14 + region as usize]
    }

    fn blocked(&self, class: u8) -> bool {
        self.layer.bytes.get(class as usize).copied().unwrap_or(0) != 0
    }

    fn step(&self, from: u8, to: u8) -> u8 {
        self.layer.bytes.get(4 + from as usize * 4 + to as usize).copied().unwrap_or(0)
    }

    fn lu32(&self, off: usize) -> u32 {
        u32::from_le_bytes(self.layer.bytes[off..off + 4].try_into().unwrap())
    }

    fn masked(&self, region: u8) -> bool {
        let k = region.wrapping_sub(0x14);
        k <= 0xf && (self.lu32(0x5c) >> k) & 1 != 0
    }

    fn vtx(&self, w: u32) -> u32 {
        self.mesh.vertex(w & 0x7fff)
    }

    /// `0xa76460(layer, slot, &from, &to)`: segment clear with the ring side effects.
    fn seg(&mut self, f: (i32, i32), t: (i32, i32)) -> bool {
        let fl = self.ring.flag(self.slot);
        self.ring.set_flag(self.slot, fl & 0xfe);
        match segment_clear_edge(self.mesh, self.layer, f, t) {
            Ok(()) => true,
            Err((hi, lo)) => {
                self.ring.write_edge_hit(self.slot, (u64::from(hi) << 32) | u64::from(lo));
                false
            }
        }
    }

    /// `0xa826b0(layer, slot, &from, &to, &half_width)`: corridor clear with the ring side effects.
    fn corridor(&mut self, f: (i32, i32), t: (i32, i32), half_width: i32) -> bool {
        if !self.seg(f, t) {
            return false;
        }
        if half_width <= 0 {
            return true;
        }
        let mut d = [t.0.wrapping_sub(f.0), t.1.wrapping_sub(f.1)];
        if normalize(&mut d) == 0 {
            return true;
        }
        let ux = ((d[0] as i64).wrapping_mul(half_width as i64) >> 12) as i32;
        let uy = ((d[1] as i64).wrapping_mul(half_width as i64) >> 12) as i32;
        let t_left = (t.0.wrapping_sub(uy), t.1.wrapping_add(ux));
        let t_right = (t.0.wrapping_add(uy), t.1.wrapping_sub(ux));
        if !self.seg(f, t_left) || !self.seg(f, t_right) {
            return false;
        }
        let f_left = (f.0.wrapping_sub(uy), f.1.wrapping_add(ux));
        if self.seg(f, f_left) && !self.seg(f_left, t_left) {
            return false;
        }
        let f_right = (f.0.wrapping_add(uy), f.1.wrapping_sub(ux));
        if !self.seg(f, f_right) {
            return true;
        }
        self.seg(f_right, t_right)
    }

    /// `0xa777f0(layer, slot, &p, radius, &out)`: result (the engine writes `out` first, so it is returned always).
    fn push(&mut self, p: (i32, i32), radius: i32) -> (bool, (i32, i32)) {
        let (ok, out, edge) = push_to_clearance_edge(self.mesh, self.layer, p, radius);
        if let Some((va, vb)) = edge {
            let fl = self.ring.flag(self.slot);
            self.ring.set_flag(self.slot, fl & 0xfe);
            self.ring.write_edge_hit(self.slot, (u64::from(vb) << 32) | u64::from(va));
        }
        (ok, out)
    }

    /// `0xa83600(&out, mesh, tri, p, radius)`: the point at `radius` from `p` towards the triangle's centroid (the
    /// centroid when it is nearer).
    fn toward_centroid(&self, tri: u32, p: u32, radius: i32) -> (i32, i32) {
        let v = [self.vtx(self.mesh.word(tri, 0)), self.vtx(self.mesh.word(tri, 1)), self.vtx(self.mesh.word(tri, 2))];
        let sx = (px(v[0]) + px(v[1]) + px(v[2])) as u32;
        let sy = (py(v[0]) + py(v[1]) + py(v[2])) as u32;
        let cx = sx.wrapping_mul(0x100) / 3;
        let cy = sy.wrapping_mul(0x100) / 3;
        let mut d = [(cx as i32).wrapping_sub(px(p).wrapping_mul(0x100)), (cy as i32).wrapping_sub(py(p).wrapping_mul(0x100))];
        let len = normalize(&mut d) as i32;
        if radius <= len {
            (
                (((d[0] as i64).wrapping_mul(radius as i64) >> 12) as i32).wrapping_add(px(p).wrapping_mul(0x100)),
                (((d[1] as i64).wrapping_mul(radius as i64) >> 12) as i32).wrapping_add(py(p).wrapping_mul(0x100)),
            )
        } else {
            (cx as i32, cy as i32)
        }
    }

    /// `0xa69740(layer, slot, &pt, &list, &r)`: appends a waypoint pushed out to the clearance, dropping the
    /// intermediate ones when the corridor from the first is clear.
    fn append(&mut self, pt: (i32, i32), list: &mut List) {
        let (_, tmp) = self.push(pt, self.r.wrapping_add(0x200));
        let last = list.p[list.cnt as usize];
        let dy = last.1.wrapping_sub(pt.1) as i64;
        let dx = last.0.wrapping_sub(pt.0) as i64;
        let d = (dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))) as u64;
        if d < u64::from(self.rr16 << 16) {
            return;
        }
        if list.cnt > 1 && self.corridor(list.p[1], tmp, self.r) {
            list.cnt = 1;
        }
        let n = list.cnt + 1;
        if n <= 3 {
            list.cnt = n;
            list.p[n as usize] = tmp;
        }
    }
}

// ---- the open list (`0xa82bd0`) --------------------------------------------------------------------------------

struct Heap {
    e: Vec<[u32; 3]>,
    count: u32,
}

impl Heap {
    fn push(&mut self, tri: u32, f: i32, pos: u32) {
        self.count += 1;
        let mut k = self.count;
        while k > 1 {
            let parent = k >> 1;
            if (self.e[(parent - 1) as usize][1] as i32) < f {
                break;
            }
            self.e[(k - 1) as usize] = self.e[(parent - 1) as usize];
            k >>= 1;
        }
        self.e[(k - 1) as usize] = [tri, f as u32, pos];
    }

    /// `0xa82bd0(heap, k)`: removes the element at the 1-based position `k` (sift down only).
    fn remove(&mut self, k: u32) {
        let half = self.count >> 1;
        self.count -= 1;
        let last = self.e[self.count as usize];
        let mut pos = k;
        if k <= half {
            loop {
                let cur = pos;
                let mut child = cur * 2;
                if child < self.count
                    && (self.e[child as usize][1] as i32) < (self.e[(child - 1) as usize][1] as i32)
                {
                    child += 1;
                }
                if (last[1] as i32) < (self.e[(child - 1) as usize][1] as i32) {
                    break;
                }
                self.e[(cur - 1) as usize] = self.e[(child - 1) as usize];
                pos = child;
                if child > half {
                    break;
                }
            }
        }
        self.e[(pos - 1) as usize] = last;
    }
}

/// The mark set of `0xa76510` (scratch object `{mesh, u32 group mask, byte bitmap}`): one bit per triangle, toggled
/// by `0xa748c0`, groups of 256 * 8 triangles are zeroed when first touched, `0xa84cb0` unmarks a connected set.
struct Scratch {
    mask: u32,
    bytes: Vec<u8>,
}

impl Scratch {
    /// `0xa748c0(scratch, tri)`.
    fn toggle(&mut self, t: u32) {
        let grp = t / 2048;
        let bit = 1u32 << (grp & 31);
        if self.mask & bit == 0 {
            self.mask |= bit;
            let o = (grp * 256) as usize;
            for b in &mut self.bytes[o..o + 256] {
                *b = 0;
            }
        }
        self.bytes[(t >> 3) as usize] ^= 1 << (t & 7);
    }

    fn marked(&self, t: u32) -> bool {
        (self.mask >> ((t / 2048) & 31)) & 1 != 0 && self.bytes[(t >> 3) as usize] & (1 << (t & 7)) != 0
    }

    /// `0xa84cb0(scratch, mesh, tri)`.
    fn unmark(&mut self, mesh: &NavMesh, mut t: u32) {
        while self.marked(t) {
            self.toggle(t);
            let n0 = mesh.word(t, 0) >> 16;
            let n1 = mesh.word(t, 1) >> 16;
            self.unmark(mesh, n0);
            self.unmark(mesh, n1);
            t = mesh.word(t, 2) >> 16;
        }
    }
}

fn sign_cross(a: i64, b: i64, c: i64, d: i64) -> i64 {
    a.wrapping_mul(b).wrapping_sub(c.wrapping_mul(d))
}

/// `0xa7f320(ctx, &request)` -> `0xa6a860(id, ring, slot, layer, &request)`. `Err` names a path of the engine code
/// that is not ported (the ring is left untouched then).
pub fn find_path(
    mesh: &mut NavMesh,
    layer: &NavLayer,
    ring: &mut Ring,
    id: u32,
    slot: u32,
    req: &PathRequest,
    stats: &mut PathStats,
) -> Result<bool, &'static str> {
    if u32::from_le_bytes(layer.bytes[0x48..0x4c].try_into().unwrap()) == 1 {
        return Err("layer mode 1 (0xa7f6a0 / 0xa75900) is not ported");
    }
    let fl = ring.flag(slot);
    ring.set_flag(slot, fl & 0xf0);
    let limit = if req.limit != 0 { req.limit } else { 0x10000 };
    let mut out = Out {
        blk: Block {
            id,
            f4: 0xffff_ffff,
            f8: 0,
            limit,
            cnt: 0,
            tri_s: 0xffff_ffff,
            pt1: req.to,
            pt2: req.to,
            flag: 0,
            t30: 0xffff_ffff,
            t38: 0,
        },
        wp: [req.to, req.to],
    };
    let r = req.radius.wrapping_sub(0x100).max(0);
    let rr16 = ((r.wrapping_mul(r) as u32).wrapping_add(0xffff)) >> 16;
    let mut s = Search { mesh, layer, ring, slot, req, r, rr16, thr: rr16 * 4 };
    let result = run(&mut s, &mut out, stats)?;
    // the ring write of the epilogue (`0xa6e368`)
    let ring = s.ring;
    let o = RING_WAYPOINTS + slot as usize * 0x10;
    for (i, w) in out.wp.iter().enumerate() {
        ring.bytes[o + i * 8..o + i * 8 + 4].copy_from_slice(&w.0.to_le_bytes());
        ring.bytes[o + i * 8 + 4..o + i * 8 + 8].copy_from_slice(&w.1.to_le_bytes());
    }
    let b = Ring::block_offset(slot);
    let blk = out.blk;
    let mut buf = [0u8; 0x40];
    buf[0..4].copy_from_slice(&blk.id.to_le_bytes());
    buf[4..8].copy_from_slice(&blk.f4.to_le_bytes());
    buf[8..16].copy_from_slice(&blk.f8.to_le_bytes());
    buf[0x10..0x14].copy_from_slice(&blk.limit.to_le_bytes());
    buf[0x14..0x18].copy_from_slice(&blk.cnt.to_le_bytes());
    buf[0x18..0x1c].copy_from_slice(&blk.tri_s.to_le_bytes());
    buf[0x1c..0x20].copy_from_slice(&blk.pt1.0.to_le_bytes());
    buf[0x20..0x24].copy_from_slice(&blk.pt1.1.to_le_bytes());
    buf[0x24..0x28].copy_from_slice(&blk.pt2.0.to_le_bytes());
    buf[0x28..0x2c].copy_from_slice(&blk.pt2.1.to_le_bytes());
    buf[0x2c] = blk.flag;
    // bytes 0x2d..0x2f and 0x34..0x37 are uninitialised stack in the engine (left zero here)
    buf[0x30..0x34].copy_from_slice(&blk.t30.to_le_bytes());
    buf[0x38..0x40].copy_from_slice(&blk.t38.to_le_bytes());
    ring.bytes[b..b + 0x40].copy_from_slice(&buf);
    let f = ring.flag(slot);
    ring.set_flag(slot, f | 0xa);
    Ok(result)
}

fn run(s: &mut Search, out: &mut Out, stats: &mut PathStats) -> Result<bool, &'static str> {
    let req = s.req;
    let r = s.r;
    let (from, to) = (req.from, req.to);
    let dest0 = s.mesh.locate_hinted(to.0, to.1);
    if dest0 == 0 {
        return Ok(false);
    }
    let start = s.mesh.locate_hinted(from.0, from.1);
    if start == 0 {
        return Ok(false);
    }
    let from_pk = (((from.1 >> 8) as u32 & 0xfff) << 12) | ((from.0 >> 8) as u32 & 0xfff);
    let to_pk = (((to.1 >> 8) as u32 & 0xfff) << 12) | ((to.0 >> 8) as u32 & 0xfff);
    let (to_xm, to_ym) = (px(to_pk), py(to_pk));
    let dxm = px(from_pk) - to_xm;
    let dym = py(from_pk) - to_ym;
    let d0 = (dym.wrapping_mul(dym).wrapping_add(dxm.wrapping_mul(dxm))) as u32;
    let h0 = floor_sqrt(d0);
    out.blk.tri_s = start;
    if dest0 == start {
        out.blk.t30 = 0xffff_fffe;
        let dy = to.1.wrapping_sub(from.1) as i64;
        let dx = to.0.wrapping_sub(from.0) as i64;
        let v = isqrt64((dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))) as u64) as i32;
        out.blk.limit = (v >> 12) as u32;
        stats.same_triangle += 1;
        return Ok(true);
    }
    let flags = req.flags.as_deref();
    out.blk.t38 = 0; // set to the flags pointer on the reconstruction path
    let clr = (((req.clearance << 4) >> 12) + 1) as i32;
    let thr2 = clr.wrapping_mul(clr) as u32;
    let thr = s.thr;
    let rr16 = s.rr16;

    // search state (the node arrays and the stamp array are per-call here, the engine reuses stamped statics)
    const N: usize = 0x2000;
    let mut visited = vec![false; N];
    let mut parent = vec![0u32; N];
    let mut gcost = vec![0i32; N];
    let mut fcost = vec![0i32; N];
    let mut heap = Heap { e: vec![[0; 3]; 0x2000], count: 0 };
    let mut scratch = Scratch { mask: 0, bytes: vec![0; 0x2000 + 0x100] };
    visited[start as usize] = true;
    parent[start as usize] = start;
    gcost[start as usize] = 0;
    fcost[start as usize] = h0;
    heap.push(start, h0, from_pk);
    let mut best = start; // uStack_66b8
    let mut best_d = d0; // uStack_6620
    let mut iter: i32 = 0; // uStack_6690
    let mut dest = dest0; // uStack_6670
    let mut f_pop: i32;
    stats.last_heap = 0;
    stats.last_pops = 0;
    stats.c510 = 0;
    stats.c_near = 0;
    stats.c_notwide = 0;
    stats.c_start = 0;
    stats.c_mask = 0;
    let mut cur: u32;
    let mut ref_pos: u32;
    let mut g_cur_old: i32;

    loop {
        // LAB_7ff6f135ac90
        if heap.count == 0 || iter > 0x800 {
            // no more nodes: finish with the best triangle
            let w = [s.mesh.word(best, 0), s.mesh.word(best, 1), s.mesh.word(best, 2)];
            let v = [s.vtx(w[0]), s.vtx(w[1]), s.vtx(w[2])];
            let c = closest_in_triangle(v[0], v[1], v[2], to_pk);
            let mut pnt = s.toward_centroid(best, c, r.wrapping_add(0x100));
            out.blk.pt1 = pnt;
            let cb = s.cls(s.mesh.region(best));
            if !s.blocked(cb) {
                let (_, p2) = s.push(pnt, r.wrapping_add(0x100));
                pnt = p2;
                out.blk.pt1 = pnt;
            }
            out.wp = [pnt, pnt];
            let dx = px(c) - px(from_pk);
            let dy = py(c) - py(from_pk);
            if ((dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx))) as u32) < thr {
                out.blk.pt2 = pnt;
                return Ok(true);
            }
            best_d = 0;
            dest = best;
            f_pop = 0x100000;
            gcost[best as usize] = !gcost[best as usize];
            cur = best;
            ref_pos = c;
            stats.fallback_best += 1;
        } else {
            stats.last_pops += 1;
            stats.last_heap = stats.last_heap.max(heap.count);
            stats.max_heap = stats.max_heap.max(heap.count);
            let top = heap.e[0];
            ref_pos = top[2];
            f_pop = top[1] as i32;
            let top_tri = top[0];
            heap.remove(1);
            if s.limit_exceeded(&out.blk, f_pop) {
                stats.cost_limit += 1;
                if best == dest {
                    out.blk.pt1 = to;
                    out.blk.pt2 = to;
                } else {
                    let w = [s.mesh.word(best, 0), s.mesh.word(best, 1), s.mesh.word(best, 2)];
                    let v = [s.vtx(w[0]), s.vtx(w[1]), s.vtx(w[2])];
                    let c = closest_in_triangle(v[0], v[1], v[2], to_pk);
                    let p = s.toward_centroid(best, c, r);
                    out.blk.pt1 = p;
                    out.blk.pt2 = p;
                }
                return Ok(false);
            }
            cur = top_tri;
        }

        // the popped node
        g_cur_old = gcost[cur as usize];
        gcost[cur as usize] = !g_cur_old;
        let w = [s.mesh.word(cur, 0), s.mesh.word(cur, 1), s.mesh.word(cur, 2)];
        let region_cur = s.mesh.region(cur);
        let v = [s.vtx(w[0]), s.vtx(w[1]), s.vtx(w[2])];
        let mut d28 = 0u32;
        if cur != dest {
            let c = closest_in_triangle(v[0], v[1], v[2], to_pk);
            let ex = px(c) - to_xm;
            let ey = py(c) - to_ym;
            d28 = (ey.wrapping_mul(ey).wrapping_add(ex.wrapping_mul(ex))) as u32;
        }
        iter += 1;
        if d28 < best_d {
            best_d = d28;
            iter = 0;
            best = cur;
        }
        if thr2 < best_d {
            // ---- expansion
            let cls_cur = s.cls(region_cur);
            let parent_cur = parent[cur as usize];
            let nb = [w[0] >> 16, w[1] >> 16, w[2] >> 16];
            let con = [(w[0] >> 15) & 1, (w[1] >> 15) & 1, (w[2] >> 15) & 1];
            let len2 = |a: u32, b: u32| -> u32 {
                let dy = py(a).wrapping_sub(py(b));
                let dx = px(a).wrapping_sub(px(b));
                (dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx))) as u32
            };
            let wall = |s: &Search, i: usize| -> bool {
                con[i] != 0 && s.step(cls_cur, s.cls(s.mesh.region(nb[i]))) == 0
            };
            // bVar48: the triangle is passable everywhere except at most through the parent edge
            let mut wide = false;
            'wide: {
                if nb[0] != parent_cur {
                    if wall(s, 0) || thr > len2(v[1], v[2]) {
                        break 'wide;
                    }
                }
                if nb[1] != parent_cur {
                    if wall(s, 1) || thr > len2(v[2], v[0]) {
                        break 'wide;
                    }
                }
                if nb[2] == parent_cur
                    || ((con[2] == 0 || s.step(cls_cur, s.cls(s.mesh.region(nb[2]))) != 0) && thr <= len2(v[0], v[1]))
                {
                    wide = true;
                }
            }
            let mut ww = w;
            let mut vv = v;
            for _ in 0..3 {
                let n = ww[0] >> 16;
                if n != 0 && n != parent_cur {
                    let mut accept = false;
                    if s.blocked(cls_cur) {
                        accept = true;
                    } else {
                        let cls_n = s.cls(s.mesh.region(n));
                        let mut skip = (ww[0] >> 15) & 1 != 0 && s.step(cls_cur, cls_n) == 0;
                        if let Some(fl) = flags {
                            let b = fl.get(cur as usize).copied().unwrap_or(0);
                            let l = |o: usize| i32::from_le_bytes(s.layer.bytes[o..o + 4].try_into().unwrap());
                            if (l(0x4c) < 0 && b & 9 != 0) || (l(0x50) < 0 && b & 2 != 0) || (l(0x54) < 0 && b & 4 != 0) {
                                skip = true;
                            }
                        }
                        if !skip {
                            if cur != start {
                                accept = true;
                                if !wide {
                                    stats.c_notwide += 1;
                                    let flip = parent_cur == ww[1] >> 16;
                                    if !edge_wide_enough(thr, vv[2], vv[0], vv[1], flip) {
                                        let words = [ww[0], ww[1], ww[2], u32::from(region_cur)];
                                        if !s.near_blocked_edge(&words, thr) {
                                            // 0xa76510 on the edge midpoint and both corners: all three blocked = skip
                                            stats.c510 += 1;
                                            let m = mid_xy(vv[1], vv[2]);
                                            let pts = [
                                                (px(m) << 8, py(m) << 8),
                                                (px(vv[1]) << 8, py(vv[1]) << 8),
                                                (px(vv[2]) << 8, py(vv[2]) << 8),
                                            ];
                                            let mut all_blocked = true;
                                            for pt in pts {
                                                if !s.circle_blocked(&mut scratch, pt, thr, cur) {
                                                    all_blocked = false;
                                                    break;
                                                }
                                            }
                                            if all_blocked {
                                                accept = false;
                                            }
                                        }
                                    }
                                }
                            } else {
                                stats.c_start += 1;
                                let wide_enough = len2(vv[1], vv[2]) >= thr;
                                let words = [ww[0], ww[1], ww[2], u32::from(region_cur)];
                                if wide_enough || s.near_blocked_edge(&words, thr) {
                                    accept = true;
                                } else {
                                    let r2 = (r as i64).wrapping_mul(r as i64) as u64;
                                    let d = |p: u32| -> u64 {
                                        let lx = (req.from.0.wrapping_sub(px(p).wrapping_mul(0x100))) as i64;
                                        let ly = (req.from.1.wrapping_sub(py(p).wrapping_mul(0x100))) as i64;
                                        lx.wrapping_mul(lx).wrapping_add(ly.wrapping_mul(ly)) as u64
                                    };
                                    if d(vv[1]) < r2 || d(vv[2]) < r2 {
                                        accept = true;
                                    }
                                }
                            }
                        }
                    }
                    if accept {
                        // ---- LAB_7ff6f135c05e: the node across the edge (v1, v2)
                        let v1 = vv[1];
                        let v2 = vv[2];
                        let mut dy = py(v2).wrapping_sub(py(v1));
                        let mut dx = px(v2).wrapping_sub(px(v1));
                        let mut len = (dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx))) as u32;
                        loop {
                            len >>= 2;
                            dx /= 2;
                            dy /= 2;
                            if rr16 >= len {
                                break;
                            }
                        }
                        let p1 = set_y(set_x(v1, dx), dy);
                        let p2 = set_y(set_x(v2, dx.wrapping_neg()), dy.wrapping_neg());
                        let e = proj_segment(p1, p2, ref_pos);
                        let sy = py(ref_pos).wrapping_sub(py(e));
                        let sx = px(ref_pos).wrapping_sub(px(e));
                        let sq = (sy.wrapping_mul(sy).wrapping_add(sx.wrapping_mul(sx))) as u32;
                        let mut step = floor_sqrt(sq) + 1;
                        let hy = py(e) - to_ym;
                        let hx = px(e) - to_xm;
                        let h = floor_sqrt((hy.wrapping_mul(hy).wrapping_add(hx.wrapping_mul(hx))) as u32);
                        if s.blocked(cls_cur) || (region_cur > 3 && s.layer.bytes[0x16] != 0) {
                            step = step.wrapping_mul(2);
                        }
                        let mode_cost = s.lu32(0x60) as i32;
                        if mode_cost != 0 {
                            let pr = s.mesh.region(parent_cur);
                            if region_cur.wrapping_sub(0x14) < 0x10
                                && (s.lu32(0x5c) >> (region_cur.wrapping_sub(0x14) & 0x1f)) & 1 != 0
                                && (pr.wrapping_sub(0x14) > 0xf || (s.lu32(0x5c) >> (pr.wrapping_sub(0x14) & 0x1f)) & 1 == 0)
                            {
                                if mode_cost == 1 {
                                    stats.c_mask += 1;
                                    step = step.wrapping_add(0x1a0);
                                } else if mode_cost == 2 {
                                    step = step.wrapping_add(0x800);
                                }
                            }
                        }
                        if let Some(fl) = flags {
                            let b = fl.get(cur as usize).copied().unwrap_or(0);
                            let l = |o: usize| i32::from_le_bytes(s.layer.bytes[o..o + 4].try_into().unwrap());
                            let mut extra = 0i32;
                            if 0 < l(0x4c) {
                                if b & 1 != 0 {
                                    extra = l(0x4c);
                                }
                                if b & 8 != 0 {
                                    extra = extra.wrapping_add(l(0x4c).wrapping_mul(8));
                                }
                            }
                            if 0 < l(0x50) && b & 2 != 0 {
                                extra = extra.wrapping_add(l(0x50));
                            }
                            if 0 < l(0x54) && b & 4 != 0 {
                                extra = extra.wrapping_add(l(0x54));
                            }
                            if l(0x58) != 0 && b & 0x10 != 0 {
                                extra = extra.wrapping_add(l(0x58));
                            }
                            if 0 < extra {
                                step = ((((step << 12) as i64).wrapping_mul(extra.wrapping_add(0x1000) as i64) >> 12) as i32) >> 12;
                            }
                        }
                        let new_g = step.wrapping_add(g_cur_old);
                        let new_f = new_g.wrapping_add(h);
                        let nn = n as usize;
                        let mut count = heap.count;
                        let mut skip_n = false;
                        if visited[nn] {
                            let f_old = fcost[nn];
                            if f_old < new_f {
                                skip_n = true;
                            } else {
                                let g_old = gcost[nn];
                                if f_old == new_f {
                                    let g_abs = if g_old < 0 { !g_old } else { g_old };
                                    if g_abs == new_g || g_abs < new_g {
                                        skip_n = true;
                                    }
                                }
                                if !skip_n && g_old >= 0 {
                                    let mut k = 1u32;
                                    while k <= heap.count {
                                        if heap.e[(k - 1) as usize][0] == n {
                                            heap.remove(k);
                                            break;
                                        }
                                        k += 1;
                                    }
                                    count = heap.count;
                                }
                            }
                        }
                        let _ = count;
                        if !skip_n {
                            visited[nn] = true;
                            parent[nn] = cur;
                            gcost[nn] = new_g;
                            fcost[nn] = new_f;
                            heap.push(n, new_f, e);
                        }
                    }
                }
                // rotate the triangle by one corner
                ww = [ww[1], ww[2], ww[0]];
                vv = [vv[1], vv[2], vv[0]];
            }
            continue;
        }

        // ---- the goal (or the best reachable) triangle `cur` is reached: build the result
        out.blk.t30 = cur;
        let flags_ptr: u64 = if flags.is_some() { 1 } else { 0 };
        out.blk.t38 = flags_ptr;
        let cur_end = cur;
        let class3 = |s: &Search, t: u32| s.cls(s.mesh.region(t)) == 3;
        let _ = class3;
        if flags.is_some() || parent[cur as usize] == cur {
            stats.simple += 1;
            s.simple_walk(out, flags.is_some(), cur, dest, best, to_pk, &parent, thr)?;
        } else {
            stats.funnel += 1;
            s.funnel(out, cur, dest, start, to_pk, &mut parent)?;
        }
        // LAB_7ff6f135e250
        if ((f_pop >> 4) as u32) < out.blk.limit {
            out.blk.limit = (f_pop >> 4) as u32;
        }
        if best != dest {
            let w = [s.mesh.word(cur_end, 0), s.mesh.word(cur_end, 1), s.mesh.word(cur_end, 2)];
            let v = [s.vtx(w[0]), s.vtx(w[1]), s.vtx(w[2])];
            let c = closest_in_triangle(v[0], v[1], v[2], to_pk);
            let p = s.toward_centroid(cur_end, c, r);
            let ok = s.corridor(p, to, r);
            out.blk.pt2 = if ok { to } else { p };
        }
        return Ok(true);
    }
}

impl Search<'_> {
    /// `0xa76510(layer, mesh, scratch, &pt, thr, tri)`: true = the circle of `sqrt(thr << 14)` around `pt` is blocked.
    fn circle_blocked(&mut self, scratch: &mut Scratch, pt: (i32, i32), thr: u32, tri_in: u32) -> bool {
        let mut tri = tri_in;
        if tri == 0 {
            tri = self.mesh.locate_hinted(pt.0, pt.1);
            if tri == 0 {
                return true;
            }
        }
        let w = [self.mesh.word(tri, 0), self.mesh.word(tri, 1), self.mesh.word(tri, 2)];
        let cls_cur = self.cls(self.mesh.region(tri));
        scratch.toggle(tri);
        let r2 = thr << 14;
        let r2l = u64::from(r2);
        let v = [self.vtx(w[0]), self.vtx(w[1]), self.vtx(w[2])];
        let dist = |p: u32| -> u64 {
            let dy = (py(p).wrapping_mul(0x100).wrapping_sub(pt.1)) as i64;
            let dx = (px(p).wrapping_mul(0x100).wrapping_sub(pt.0)) as i64;
            (dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))) as u64
        };
        let (d0, d1, d2) = (dist(v[0]), dist(v[1]), dist(v[2]));
        let pass = |s: &Search, wd: u32| -> bool {
            (wd >> 15) & 1 == 0 || s.step(cls_cur, s.cls(s.mesh.region(wd >> 16))) != 0
        };
        let mut result = true;
        let e0 = (r2l <= d1 && r2l <= d2 && !near_segment(pt, r2, v[1], v[2]))
            || (pass(self, w[0]) && !self.ring_check(scratch, pt, r2, w[0] >> 16, tri, d2 < r2l, d1 < r2l));
        if e0 {
            let e1 = scratch.marked(w[1] >> 16)
                || (r2l <= d2 && r2l <= d0 && !near_segment(pt, r2, v[2], v[0]))
                || (pass(self, w[1]) && !self.ring_check(scratch, pt, r2, w[1] >> 16, tri, d0 < r2l, d2 < r2l));
            if e1 {
                let e2 = scratch.marked(w[2] >> 16)
                    || (r2l <= d0 && r2l <= d1 && !near_segment(pt, r2, v[0], v[1]))
                    || (pass(self, w[2]) && !self.ring_check(scratch, pt, r2, w[2] >> 16, tri, d1 < r2l, d0 < r2l));
                if e2 {
                    result = false;
                }
            }
        }
        scratch.unmark(self.mesh, tri);
        result
    }

    /// `0xa769a0(layer, mesh, scratch, &pt, r2, next, prev, skip8, skip9)`: 1 (true) = blocked.
    #[allow(clippy::too_many_arguments)]
    fn ring_check(
        &mut self,
        scratch: &mut Scratch,
        pt: (i32, i32),
        r2: u32,
        next: u32,
        prev: u32,
        skip8: bool,
        skip9: bool,
    ) -> bool {
        let (u7, u11, u8, b2);
        if next == 0 {
            // the engine reads its own stack argument here
            u7 = r2;
            u11 = r2;
            u8 = r2;
            b2 = r2 as u8;
        } else {
            let w = [self.mesh.word(next, 0), self.mesh.word(next, 1), self.mesh.word(next, 2)];
            b2 = self.mesh.region(next);
            let (a, b, c) = if w[0] >> 16 == prev {
                (w[0], w[1], w[2])
            } else if w[1] >> 16 == prev {
                (w[1], w[2], w[0])
            } else {
                (w[2], w[0], w[1])
            };
            u7 = a;
            u11 = b;
            u8 = c;
        }
        scratch.toggle(next);
        let r2l = u64::from(r2);
        let apex = self.vtx(u7);
        let v11 = self.vtx(u11);
        let v8 = self.vtx(u8);
        let d = {
            let dy = (py(apex).wrapping_mul(0x100).wrapping_sub(pt.1)) as i64;
            let dx = (px(apex).wrapping_mul(0x100).wrapping_sub(pt.0)) as i64;
            (dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))) as u64
        };
        let cls_b2 = self.cls(b2);
        let pass = |s: &Search, wd: u32| -> bool {
            (wd >> 15) & 1 == 0 || s.step(cls_b2, s.cls(s.mesh.region(wd >> 16))) != 0
        };
        let c1 = scratch.marked(u11 >> 16)
            || (!skip9 && r2l <= d && !near_segment(pt, r2, v8, apex))
            || (pass(self, u11) && !self.ring_check(scratch, pt, r2, u11 >> 16, next, d < r2l, skip9));
        if c1 {
            let c2 = scratch.marked(u8 >> 16)
                || (r2l <= d && !skip8 && !near_segment(pt, r2, apex, v11))
                || (pass(self, u8) && !self.ring_check(scratch, pt, r2, u8 >> 16, next, skip8, d < r2l));
            if c2 {
                return false;
            }
        }
        true
    }

    fn limit_exceeded(&self, blk: &Block, f_pop: i32) -> bool {
        blk.limit < ((f_pop as u32) >> 4)
    }

    /// `0xa7a8f0(layer, &request, thr, words)`: a constrained, blocked edge of the triangle passes within `thr`.
    fn near_blocked_edge(&self, words: &[u32; 4], thr: u32) -> bool {
        let cur_class = self.cls(words[3] as u8);
        let r2 = thr << 14;
        let p = self.req.from;
        let v0 = self.vtx(words[0]);
        let blocked_edge = |i: usize| -> bool {
            (words[i] >> 15) & 1 != 0 && {
                let nb_region = self.mesh.region(words[i] >> 16);
                self.step(cur_class, self.cls(nb_region)) == 0
            }
        };
        if blocked_edge(1) && near_segment(p, r2, v0, self.vtx(words[2])) {
            return true;
        }
        if blocked_edge(2) && near_segment(p, r2, v0, self.vtx(words[1])) {
            return true;
        }
        false
    }

    fn simple_walk(
        &mut self,
        out: &mut Out,
        with_flags: bool,
        cur: u32,
        dest: u32,
        best: u32,
        to_pk: u32,
        parent: &[u32],
        thr: u32,
    ) -> Result<(), &'static str> {
        let req = self.req;
        let slot = self.slot;
        let r = self.r;
        let mut v = cur;
        let mut carry = to_pk;
        let mut puvar35 = out.wp[0];
        loop {
            let w = [self.mesh.word(v, 0), self.mesh.word(v, 1), self.mesh.word(v, 2)];
            let cl = self.cls(self.mesh.region(v));
            let packed;
            if cl == 3 {
                let vs = [self.vtx(w[0]), self.vtx(w[1]), self.vtx(w[2])];
                let sy = (py(vs[0]) + py(vs[1]) + py(vs[2])) as u32 / 3;
                let sx = (px(vs[0]) + px(vs[1]) + px(vs[2])) as u32 / 3;
                packed = ((sy & 0xfff) << 12) | (sx & 0xfff) | (vs[0] & 0xff00_0000);
            } else {
                let par = parent[v as usize];
                let (a, b) = if par == w[0] >> 16 {
                    (self.vtx(w[1]), self.vtx(w[2]))
                } else if par == w[1] >> 16 {
                    (self.vtx(w[2]), self.vtx(w[0]))
                } else if par == w[2] >> 16 {
                    (self.vtx(w[0]), self.vtx(w[1]))
                } else {
                    break;
                };
                packed = edge_entry(thr, a, b, carry);
            }
            carry = packed;
            let pt0 = (px(packed) << 8, py(packed) << 8);
            if !with_flags {
                let mut pt = pt0;
                if !self.blocked(cl) {
                    let (_, p2) = self.push(pt, r.wrapping_add(0x100));
                    pt = p2;
                }
                if !self.corridor(pt, out.wp[1], r) {
                    out.wp[1] = out.wp[0];
                }
                out.wp[0] = pt;
                if self.corridor(req.from, pt, r) {
                    break;
                }
                // (the engine re-tests wp[0] against the request origin, see `0xa6a860+0x7ee5`)
            } else {
                out.wp[0] = pt0;
                out.wp[1] = puvar35;
                let t = self.mesh.locate_hinted(pt0.0, pt0.1);
                if !self.blocked(self.cls(self.mesh.region(t))) {
                    puvar35 = pt0;
                }
            }
            let par = parent[v as usize];
            if par == v {
                break;
            }
            v = par;
        }
        // LAB_7ff6f135def0
        if !with_flags {
            if v == cur && v != dest && self.blocked(self.cls(self.mesh.region(v))) {
                let w = [self.mesh.word(v, 0), self.mesh.word(v, 1), self.mesh.word(v, 2)];
                let vs = [self.vtx(w[0]), self.vtx(w[1]), self.vtx(w[2])];
                let c = closest_in_triangle(vs[0], vs[1], vs[2], to_pk);
                let pt0 = (px(c) << 8, py(c) << 8);
                let (_, pt) = self.push(pt0, r.wrapping_add(0x100));
                out.blk.pt1 = pt;
                if !self.seg(req.from, pt) {
                    if self.ring.flag(slot) & 1 != 0 {
                        let e = self.ring.edge(slot);
                        if near_line(req.to, req.clearance, e as u32, (e >> 32) as u32) {
                            out.wp = [pt, pt];
                        }
                    }
                } else if self.corridor(req.from, pt, r) {
                    out.wp = [pt, pt];
                }
            }
        } else if req.to == out.blk.pt1 && best != dest {
            let w = [self.mesh.word(best, 0), self.mesh.word(best, 1), self.mesh.word(best, 2)];
            let vs = [self.vtx(w[0]), self.vtx(w[1]), self.vtx(w[2])];
            let c = closest_in_triangle(vs[0], vs[1], vs[2], to_pk);
            let p = self.toward_centroid(best, c, r);
            out.blk.pt1 = p;
            if self.corridor(p, req.to, r) {
                out.blk.pt1 = req.to;
            }
        }
        Ok(())
    }

    /// The funnel pass over the reversed triangle chain (`0xa6a860+0x2400..`).
    fn funnel(
        &mut self,
        out: &mut Out,
        cur_end: u32,
        dest: u32,
        start: u32,
        to_pk: u32,
        parent: &mut [u32],
    ) -> Result<(), &'static str> {
        let req = self.req;
        let r = self.r;
        // reverse the parent chain: afterwards parent[x] is the next triangle towards `cur_end` (0 at the end)
        let mut v = cur_end;
        let mut prev = 0u32;
        loop {
            let nxt = parent[v as usize];
            parent[v as usize] = prev;
            let old = v;
            v = nxt;
            prev = old;
            if nxt == old {
                break;
            }
        }
        out.blk.t30 = start; // uVar33 = the start triangle (its old parent is itself)
        out.blk.flag = 1;
        let margin = ((req.scale as i64).wrapping_mul(r as i64) >> 12) as i32;
        let mut list = List { cnt: 1, p: [(0, 0), req.from, (0, 0), (0, 0)] };
        // end point E
        let mut e_pt = req.to;
        if cur_end != dest {
            let w = [self.mesh.word(cur_end, 0), self.mesh.word(cur_end, 1), self.mesh.word(cur_end, 2)];
            let vs = [self.vtx(w[0]), self.vtx(w[1]), self.vtx(w[2])];
            let c = closest_in_triangle(vs[0], vs[1], vs[2], to_pk);
            e_pt = self.toward_centroid(cur_end, c, r);
            if self.corridor(e_pt, req.to, r) {
                e_pt = req.to;
            }
        }
        let mut apex = req.from;
        let mut left = req.from;
        let mut right = req.from;
        let mut idx_l = 0u32;
        let mut idx_r = 0u32;
        let mut chain = start;
        loop {
            if list.cnt >= 3 {
                break;
            }
            let c = chain;
            let next = parent[c as usize];
            if next == 0 {
                let t = sign_cross(
                    (left.0.wrapping_sub(apex.0)) as i64,
                    (e_pt.1.wrapping_sub(apex.1)) as i64,
                    (left.1.wrapping_sub(apex.1)) as i64,
                    (e_pt.0.wrapping_sub(apex.0)) as i64,
                );
                if t < 0 {
                    self.append(left, &mut list);
                    apex = left;
                    right = left;
                    chain = idx_l;
                    idx_r = 0;
                    continue;
                }
                let t2 = sign_cross(
                    (right.0.wrapping_sub(apex.0)) as i64,
                    (e_pt.1.wrapping_sub(apex.1)) as i64,
                    (right.1.wrapping_sub(apex.1)) as i64,
                    (e_pt.0.wrapping_sub(apex.0)) as i64,
                );
                if t2 <= 0 {
                    if req.to != e_pt {
                        self.append(e_pt, &mut list);
                    }
                    self.append(req.to, &mut list);
                    break;
                }
                self.append(right, &mut list);
                apex = right;
                left = right;
                chain = idx_r;
                idx_r = 0;
                continue;
            }
            // the shared edge of `c` and `next`
            let words = [self.mesh.word(c, 0), self.mesh.word(c, 1), self.mesh.word(c, 2)];
            let (a_w, b_w) = if words[0] >> 16 == next {
                (words[1], words[2])
            } else if words[1] >> 16 == next {
                (words[2], words[0])
            } else {
                (words[0], words[1])
            };
            let va = self.vtx(a_w);
            let vb = self.vtx(b_w);
            let mut a_pt = (px(va) << 8, py(va) << 8);
            let mut b_pt = (px(vb) << 8, py(vb) << 8);
            shrink_portal(&mut a_pt, &mut b_pt, margin);
            if idx_r == 0 {
                right = a_pt;
                left = b_pt;
                idx_r = next;
                idx_l = next;
                chain = next;
                continue;
            }
            let s1 = sign_cross(
                (a_pt.1.wrapping_sub(apex.1)) as i64,
                (left.0.wrapping_sub(apex.0)) as i64,
                (left.1.wrapping_sub(apex.1)) as i64,
                (a_pt.0.wrapping_sub(apex.0)) as i64,
            );
            if s1 < 0 {
                // the new right point is past the left one: the left point becomes a corner
                self.append(left, &mut list);
                apex = left;
                right = left;
                chain = idx_l;
                idx_r = 0;
                continue;
            }
            let s2 = sign_cross(
                (b_pt.1.wrapping_sub(apex.1)) as i64,
                (right.0.wrapping_sub(apex.0)) as i64,
                (b_pt.0.wrapping_sub(apex.0)) as i64,
                (right.1.wrapping_sub(apex.1)) as i64,
            );
            if s2 > 0 {
                self.append(right, &mut list);
                apex = right;
                left = right;
                chain = idx_r;
                idx_r = 0;
                continue;
            }
            let s3 = sign_cross(
                (a_pt.1.wrapping_sub(apex.1)) as i64,
                (right.0.wrapping_sub(apex.0)) as i64,
                (a_pt.0.wrapping_sub(apex.0)) as i64,
                (right.1.wrapping_sub(apex.1)) as i64,
            );
            if s3 <= 0 {
                right = a_pt;
            }
            if s3 <= 0 {
                idx_r = next;
            }
            let s4 = sign_cross(
                (b_pt.1.wrapping_sub(apex.1)) as i64,
                (left.0.wrapping_sub(apex.0)) as i64,
                (left.1.wrapping_sub(apex.1)) as i64,
                (b_pt.0.wrapping_sub(apex.0)) as i64,
            );
            if s4 >= 0 {
                left = b_pt;
                idx_l = next;
            }
            chain = next;
        }
        // LAB_7ff6f135db96: the end point twice (when there is room), then the two waypoints
        let mut n = list.cnt;
        for _ in 0..2 {
            if n + 1 < 4 {
                n += 1;
                list.cnt = n;
                list.p[n as usize] = req.to;
            }
        }
        let k = n.min(3);
        if k > 1 {
            out.wp[0] = list.p[2];
            if k > 2 {
                out.wp[1] = list.p[3];
            }
        }
        out.blk.cnt = k as i32 - 1;
        Ok(())
    }
}

/// `0xa76510(layer, mesh, scratch, &pt, thr, tri)` on the fresh scratch object `0xa73ad0` leaves in a query handle
/// (mask 0), as `0xa7aa00` calls it: true = the circle of `sqrt(thr << 14)` around `pt` is blocked. Added for the
/// planner `0xb83810` ([`crate::navmesh_planner`]); the path search itself is unchanged.
pub(crate) fn circle_blocked_fresh(mesh: &mut NavMesh, layer: &NavLayer, pt: (i32, i32), thr: u32, tri: u32) -> bool {
    let req = PathRequest::default();
    let mut ring = Ring::from_bytes(&[]);
    let mut s = Search { mesh, layer, ring: &mut ring, slot: 0, req: &req, r: 0, rr16: 0, thr: 0 };
    let mut scratch = Scratch { mask: 0, bytes: vec![0; 0x2000 + 0x100] };
    s.circle_blocked(&mut scratch, pt, thr, tri)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashMap};

    struct Reader<'a> {
        data: &'a [u8],
        pos: usize,
    }

    impl<'a> Reader<'a> {
        fn take(&mut self, n: usize) -> &'a [u8] {
            let s = &self.data[self.pos..self.pos + n];
            self.pos += n;
            s
        }
        fn u32(&mut self) -> u32 {
            u32::from_le_bytes(self.take(4).try_into().unwrap())
        }
        fn u64(&mut self) -> u64 {
            u64::from_le_bytes(self.take(8).try_into().unwrap())
        }
    }

    /// Every `0xa7f320` call of the recording (`astar.bin`) gives the same result and the same ring bytes. The bytes
    /// the engine leaves uninitialised in the result block (`+0x2d..0x30`, `+0x34..0x38`) are not compared.
    #[test]
    fn engine_path_search_replay_bit_exact() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/sim-host/navq/astar.bin");
        let Ok(data) = std::fs::read(path) else {
            eprintln!("skipped: {path} is missing");
            return;
        };
        let mut r = Reader { data: &data, pos: 0 };
        let mut raw: HashMap<u64, Vec<u8>> = HashMap::new();
        let mut meshes: HashMap<u64, NavMesh> = HashMap::new();
        let mut calls = 0usize;
        let mut differ = 0usize;
        let mut errors: BTreeMap<&'static str, usize> = BTreeMap::new();
        let mut mesh_differ = 0usize;
        let mut mesh_outside_grid = 0usize;
        let mut shown = 0usize;
        let mut stats = PathStats::default();
        let mut pending_check: Option<(u64, Vec<u8>)> = None;
        while r.pos < data.len() {
            match r.u32() {
                0x4451_564E => {
                    let address = r.u64();
                    let _crc = r.u32();
                    let len = r.u32() as usize;
                    let runs = r.u32();
                    let buf = raw.entry(address).or_default();
                    buf.resize(len, 0);
                    for _ in 0..runs {
                        let at = r.u32() as usize;
                        let n = r.u32() as usize;
                        buf[at..at + n].copy_from_slice(r.take(n));
                    }
                    let mesh = meshes.entry(address).or_insert_with(NavMesh::new);
                    if let Some((a, mine)) = pending_check.take() {
                        if a == address && &mine != buf {
                            mesh_differ += 1;
                            if mine.iter().zip(buf.iter()).take(mine.len().saturating_sub(0x400)).any(|(x, y)| x != y) {
                                mesh_outside_grid += 1;
                            }
                        }
                    }
                    assert!(mesh.load_live_bytes(buf), "mesh {address:#x} does not load");
                }
                0x4151_564E => {
                    let loop_no = r.u32();
                    let ctx = r.take(0x18);
                    let id = u32::from_le_bytes(ctx[0..4].try_into().unwrap());
                    let slot = u32::from_le_bytes(ctx[4..8].try_into().unwrap());
                    let layer = NavLayer::from_bytes(r.take(0x68)).expect("layer");
                    let address = r.u64();
                    let _crc = r.u32();
                    let req = PathRequest::from_bytes(r.take(0x28));
                    let before = r.take(RING_SIZE);
                    let after = r.take(RING_SIZE);
                    let result = r.take(1)[0];
                    if let Some((a, mine)) = pending_check.take() {
                        if a == address && Some(&mine) != raw.get(&address) {
                            mesh_differ += 1;
                            if let Some(buf) = raw.get(&address) {
                                if mine.iter().zip(buf.iter()).take(mine.len().saturating_sub(0x400)).any(|(x, y)| x != y) {
                                    mesh_outside_grid += 1;
                                }
                            }
                        }
                    }
                    let mesh = meshes.get_mut(&address).expect("call before its mesh");
                    let mut ring = Ring::from_bytes(before);
                    calls += 1;
                    let got = find_path(mesh, &layer, &mut ring, id, slot, &req, &mut stats);
                    let got = match got {
                        Ok(v) => v,
                        Err(e) => {
                            *errors.entry(e).or_default() += 1;
                            differ += 1;
                            pending_check = None;
                            continue;
                        }
                    };
                    pending_check = Some((address, mesh.live_bytes()));
                    let block = Ring::block_offset(slot);
                    let masked = |i: usize| -> bool {
                        i >= block + 0x2d && i < block + 0x30 || i >= block + 0x34 && i < block + 0x38
                    };
                    let diffs: Vec<usize> =
                        (0..RING_SIZE).filter(|&i| !masked(i) && ring.bytes[i] != after[i]).collect();
                    if u8::from(got) != result || !diffs.is_empty() {
                        differ += 1;
                        if shown < 12 {
                            shown += 1;
                            let sample: Vec<String> = diffs
                                .iter()
                                .take(8)
                                .map(|&i| format!("{i:#x}: engine {:#04x} ours {:#04x}", after[i], ring.bytes[i]))
                                .collect();
                            let hx = |b: &[u8]| -> String {
                                b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join("")
                            };
                            let wpo = RING_WAYPOINTS + slot as usize * 0x10;
                            eprintln!(
                                "  req {:?} layer5c/60 {:02x?} | engine wp {} blk {} | ours wp {} blk {}",
                                (req.from, req.to, req.radius, req.clearance, req.scale),
                                &layer.bytes[0x5c..0x64],
                                hx(&after[wpo..wpo + 16]),
                                hx(&after[block..block + 0x40]),
                                hx(&ring.bytes[wpo..wpo + 16]),
                                hx(&ring.bytes[block..block + 0x40]),
                            );
                            eprintln!(
                                "loop {loop_no} c510 {} notwide {} start {} mask {} heap {} pops {} slot {slot}: result engine {result} ours {} ({} bytes differ) {sample:?}",
                                stats.c510,
                                stats.c_notwide,
                                stats.c_start,
                                stats.c_mask,
                                stats.last_heap,
                                stats.last_pops,
                                u8::from(got),
                                diffs.len()
                            );
                        }
                    }
                }
                other => panic!("bad record {other:#x} at {}", r.pos - 4),
            }
        }
        eprintln!("{calls} calls, {differ} differ, mesh bytes after the call differed {mesh_differ} times (outside the grid hints: {mesh_outside_grid}); stats {stats:?}");
        for (e, n) in &errors {
            eprintln!("  unported: {e}: {n} calls");
        }
        assert!(calls > 0);
        assert_eq!(differ, 0, "path searches differ from the engine");
    }
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
