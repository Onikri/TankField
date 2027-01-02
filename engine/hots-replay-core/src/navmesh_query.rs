//! Queries on the engine navigation mesh (Base98785), transcribed from the machine code and checked against every
//! call the engine makes over 1000 loops of replay_join (`decomp/scripts/snapshot_host.py --navmesh-queries`).
//!
//! A query runs on a "layer" object (0x68 bytes, filled by `0xa7aaa0`; context `+8` of the query handle):
//! - `+0x00..0x04`: per class, nonzero = the class is blocked for this layer;
//! - `+0x04..0x14`: 4x4 class matrix, `[from * 4 + to]` nonzero = the step from class `from` to `to` is allowed;
//! - `+0x14..`: class of each mesh region (the region byte `+0xc` of a triangle);
//! - `+0x40`: the mesh; `+0x5c`: mask of the regions `0x14..0x23`, used when `+0x60` is nonzero: entering a masked
//!   region from an unmasked one is blocked.
//!
//! Entry points: `0xa76320` point passable, `0xa78a30` -> `0xa777f0` point pushed out to a clearance,
//! `0xa82690` -> `0xa826b0` corridor of a half-width clear, and `0xa76460` -> `0xa73020` segment clear.
//! The debug ring `[0x36351a8]` the engine writes on the way is not ported (nothing reads it in the step).

use crate::engine_math::{normalize, sqrt};
use crate::navmesh::{next3, vx, vy, NavMesh};

/// Size of the layer object the queries read.
pub const LAYER_SIZE: usize = 0x68;

/// The query layer object (see the module notes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavLayer {
    pub bytes: [u8; LAYER_SIZE],
}

impl NavLayer {
    pub fn from_bytes(raw: &[u8]) -> Option<Self> {
        Some(Self { bytes: raw.get(..LAYER_SIZE)?.try_into().ok()? })
    }

    /// Class of a mesh region: byte `+0x14 + region`.
    #[inline]
    fn class(&self, region: u8) -> u8 {
        self.bytes[0x14 + region as usize]
    }

    /// Matrix byte `[+4 + from * 4 + to]`: nonzero = the step from class `from` to class `to` is allowed.
    #[inline]
    fn step(&self, from: u8, to: u8) -> u8 {
        self.bytes[4 + from as usize * 4 + to as usize]
    }

    #[inline]
    fn u32_at(&self, off: usize) -> u32 {
        u32::from_le_bytes(self.bytes[off..off + 4].try_into().unwrap())
    }

    /// Region `r` in the `+0x5c` mask (regions `0x14..0x23`).
    #[inline]
    fn masked(&self, r: u8) -> bool {
        let k = r.wrapping_sub(0x14);
        k <= 0xf && (self.u32_at(0x5c) >> k) & 1 != 0
    }
}

#[inline]
fn corner_point(mesh: &NavMesh, word: u32) -> (i32, i32) {
    let v = mesh.vertex(word & 0x7fff);
    (vx(v), vy(v))
}

/// `0xa76320(ctx, &point)`: the point's triangle (grid hint updated) is in a class the layer does not block.
pub fn point_passable(mesh: &mut NavMesh, layer: &NavLayer, p: (i32, i32)) -> bool {
    let t = mesh.locate_hinted(p.0, p.1);
    layer.bytes[layer.class(mesh.region(t)) as usize] == 0
}

/// 0xa7a820 checks the original target once. A blocked triangle or
/// a push from its edges prevents the mover from shrinking its arrival radius.
pub(crate) fn target_obstructed(mesh: &mut NavMesh, layer: &NavLayer, mut point: (i32, i32), radius: i32) -> bool {
    let tri = mesh.locate_hinted(point.0, point.1);
    if layer.bytes[layer.class(mesh.region(tri)) as usize] != 0 {
        return true;
    }
    let r = radius.wrapping_sub(0x100);
    if r <= 0 {
        return false;
    }
    let r2 = (r as u32).wrapping_mul(r as u32);
    clearance(mesh, layer, &mut point, tri, tri, tri, r2, r, &mut 0, &mut 0)
}

/// `0xa78a30(ctx, &point, &radius, &out)` -> `0xa777f0`: `out` = the point, pushed away from blocking edges and
/// corners closer than `radius - 0x100`; false when `radius < 0x100` or the push fails.
pub fn push_to_clearance(mesh: &mut NavMesh, layer: &NavLayer, p: (i32, i32), radius: i32) -> (bool, (i32, i32)) {
    let mut out = p;
    let r = radius.wrapping_sub(0x100);
    if r < 0 {
        return (false, out);
    }
    let tri = mesh.locate_hinted(p.0, p.1);
    if tri == 0 {
        return (true, out);
    }
    let start = mesh.region(tri);
    let r2 = (r as u32).wrapping_mul(r as u32);
    let (mut a, mut b) = (0u32, 0u32);
    if !clearance(mesh, layer, &mut out, tri, tri, tri, r2, r, &mut a, &mut b) {
        return (false, out);
    }
    if out != p {
        let moved = mesh.locate(out.0, out.1, tri);
        if moved == 0 || layer.step(layer.class(start), layer.class(mesh.region(moved))) == 0 {
            out = p;
            return (true, out);
        }
        let mut again = out;
        if clearance(mesh, layer, &mut again, moved, moved, moved, r2, r, &mut a, &mut b) {
            out = p;
        }
    }
    (true, out)
}

/// `0xa77330(layer, &p, keep, from, tri, r2, r, &va, &vb)`: pushes `p` out of the blocking edges and corners of
/// `tri` within `r`, recursing into neighbours across passable edges (`keep` and `from` are not re-entered);
/// `va`/`vb` get the vertices of the edge pushed from. True when `p` moved.
#[allow(clippy::too_many_arguments)]
fn clearance(
    mesh: &NavMesh,
    layer: &NavLayer,
    p: &mut (i32, i32),
    keep: u32,
    from: u32,
    tri: u32,
    r2: u32,
    r: i32,
    va: &mut u32,
    vb: &mut u32,
) -> bool {
    let mut moved = false;
    for i in 0..3u32 {
        let (n1, n2) = (next3(i), next3(next3(i)));
        let wi = mesh.word(tri, i);
        let a_raw = mesh.vertex(wi & 0x7fff);
        let (ax, ay) = (vx(a_raw), vy(a_raw));
        let ex = p.0.wrapping_sub(ax << 8);
        let ey = p.1.wrapping_sub(ay << 8);
        let wn2 = mesh.word(tri, n2);
        let across_n2 = wn2 >> 16;
        let b_raw = mesh.vertex(wn2 & 0x7fff);
        let (bx, by) = (vx(b_raw), vy(b_raw));
        let (dx, dy) = ((bx - ax) as i64, (by - ay) as i64);
        let dot = dx.wrapping_mul(ex as i64).wrapping_add(dy.wrapping_mul(ey as i64));
        if dot < 0 || (ex | ey) == 0 {
            // the corner a
            let d2 = (ex as i64 * ex as i64).wrapping_add(ey as i64 * ey as i64) as u64;
            if d2 >= u64::from(r2) {
                continue;
            }
            let nb = mesh.word(tri, n1) >> 16;
            let c_nb = layer.class(mesh.region(nb));
            let c_self = layer.class(mesh.region(tri));
            let target = if layer.step(c_self, c_nb) == 0 || layer.step(c_nb, c_self) == 0 {
                Some((ax << 8, ay << 8))
            } else {
                // around the corner: the first blocked step out of a triangle sharing it
                let a_index = wi & 0x7fff;
                let mut t = nb;
                let mut found = None;
                while t != 0 && t != across_n2 {
                    let c = u32::from(mesh.corner(t, 0) != a_index);
                    let k = if mesh.corner(t, c) == a_index { c } else { c + 1 };
                    let next = mesh.word(t, next3(k)) >> 16;
                    if layer.step(layer.class(mesh.region(t)), layer.class(mesh.region(next))) == 0 {
                        let (cx, cy) = corner_point(mesh, mesh.word(t, k));
                        found = Some((cx << 8, cy << 8));
                        break;
                    }
                    t = next;
                }
                found
            };
            let Some(target) = target else {
                continue;
            };
            project_to_circle(p, r, target);
            moved = true;
            continue;
        }
        // the edge a-b
        let nb = mesh.word(tri, n1) >> 16;
        if nb == keep || nb == from {
            continue;
        }
        let len2 = ((by - ay) * (by - ay)).wrapping_add((bx - ax) * (bx - ax)) as u32;
        if dot >= (u64::from(len2) << 8) as i64 {
            continue;
        }
        let cross = dx.wrapping_mul(ey as i64).wrapping_sub(dy.wrapping_mul(ex as i64));
        let abs = if cross < 0 { (cross as i32).wrapping_neg() as u32 } else { cross as u32 };
        if u64::from(abs).wrapping_mul(u64::from(abs)) >= u64::from(r2).wrapping_mul(u64::from(len2)) {
            continue;
        }
        let c_nb = layer.class(mesh.region(nb));
        let c_self = layer.class(mesh.region(tri));
        if layer.step(c_self, c_nb) == 0 {
            project_from_edge(p, r, b_raw, a_raw);
            *va = b_raw;
            *vb = a_raw;
            moved = true;
        } else if layer.step(c_nb, c_self) == 0 {
            project_from_edge(p, r, a_raw, b_raw);
            *va = a_raw;
            *vb = b_raw;
            moved = true;
        } else if clearance(mesh, layer, p, keep, tri, nb, r2, r, va, vb) {
            moved = true;
        }
    }
    moved
}

/// `0xa84a60(&p, r, &a, &b)`: moves `p` to distance `r` (1/256 cell) from the line through vertices `a`, `b`, along
/// the line's normal.
fn project_from_edge(p: &mut (i32, i32), r: i32, a: u32, b: u32) {
    let (ax, ay, bx, by) = (vx(a), vy(a), vx(b), vy(b));
    let dy = ay.wrapping_sub(by);
    let dx = ax.wrapping_sub(bx);
    if dx == 0 {
        let s = if ay < by { -1i32 } else { 0 };
        p.0 = (bx << 8).wrapping_sub(s ^ r).wrapping_add(s);
        return;
    }
    if dy == 0 {
        let s = if ax < bx { -1i32 } else { 0 };
        p.1 = (s ^ r).wrapping_sub(s).wrapping_add(by << 8);
        return;
    }
    let q = sqrt((dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx)) as u32).wrapping_shl(4)) as i32;
    let side = ((q as i64).wrapping_mul(r as i64) >> 8) as i32;
    let num = p
        .0
        .wrapping_sub(bx << 8)
        .wrapping_mul(dy)
        .wrapping_add((by << 8).wrapping_sub(p.1).wrapping_mul(dx))
        .wrapping_add(side);
    let den = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
    let t = num.wrapping_div(den).wrapping_add(1);
    p.0 = p.0.wrapping_add(t.wrapping_mul(dy.wrapping_neg()));
    p.1 = p.1.wrapping_add(t.wrapping_mul(dx));
}

/// `0xa84b80(&p, r, &target)`: moves `p` onto the circle of radius `r` around `target` along `p - target`, by
/// doubling the offset past `r` and halving the bracket (the outer end is kept).
fn project_to_circle(p: &mut (i32, i32), r: i32, target: (i32, i32)) {
    let (mut ox, mut oy) = (p.0.wrapping_sub(target.0), p.1.wrapping_sub(target.1));
    let (mut ix, mut iy) = (ox, oy);
    let mut len = (ox as i64 * ox as i64).wrapping_add(oy as i64 * oy as i64) as u64;
    let rr = (r as i64 * r as i64) as u64;
    if len == 0 {
        return;
    }
    loop {
        ox = ox.wrapping_add(ox);
        len <<= 2;
        oy = oy.wrapping_add(oy);
        if len >= rr {
            break;
        }
    }
    let half = |a: i32, b: i32| -> i32 {
        let s = a.wrapping_add(b);
        s.wrapping_sub(s >> 31) >> 1
    };
    let mut m = (half(ix, ox), half(iy, oy));
    if m != (ox, oy) {
        loop {
            if m == (ix, iy) {
                break;
            }
            let d = (m.0 as i64 * m.0 as i64).wrapping_add(m.1 as i64 * m.1 as i64) as u64;
            if d < rr {
                (ix, iy) = m;
            } else {
                (ox, oy) = m;
            }
            m = (half(ix, ox), half(iy, oy));
            if m == (ox, oy) {
                break;
            }
        }
    }
    *p = (target.0.wrapping_add(ox), target.1.wrapping_add(oy));
}

/// `0xa76460(layer, slot, &from, &to)` -> `0xa73020(mesh, &from, &to, &work, &layer)`: the segment crosses no
/// blocked step (class matrix, region mask) and stays on the mesh.
pub fn segment_clear(mesh: &mut NavMesh, layer: &NavLayer, f: (i32, i32), t: (i32, i32)) -> bool {
    let mut cur = mesh.locate_hinted(f.0, f.1);
    let mut w = [mesh.word(cur, 0), mesh.word(cur, 1), mesh.word(cur, 2)];
    let mut region = mesh.region(cur);
    if t == f {
        return true;
    }
    let (fx, fy, tx, ty) = (f.0, f.1, t.0, t.1);
    let tdx = tx.wrapping_sub(fx) as i64;
    let tdy = ty.wrapping_sub(fy) as i64;
    // corner on the left of from->to (ties broken by the corner's offset from `from`)
    let left = |c: (i32, i32)| -> bool {
        let dx = (c.0 << 8).wrapping_sub(fx);
        let dy = (c.1 << 8).wrapping_sub(fy);
        let s = (dx as i64).wrapping_mul(tdy).wrapping_sub((dy as i64).wrapping_mul(tdx));
        s < 0 || (s == 0 && (dy > 0 || (dy == 0 && dx < 0)))
    };
    // `to` on the inner side of the edge p->q (ties broken by the edge direction)
    let reached = |p: (i32, i32), q: (i32, i32)| -> bool {
        let (ex, ey) = (q.0 - p.0, q.1 - p.1);
        let s = (ex as i64)
            .wrapping_mul(ty.wrapping_sub(p.1 << 8) as i64)
            .wrapping_sub((ey as i64).wrapping_mul(tx.wrapping_sub(p.0 << 8) as i64));
        s < 0 || (s == 0 && (ey > 0 || (ey == 0 && ex < 0)))
    };
    let a0 = corner_point(mesh, w[0]);
    if left(a0) {
        let a1 = corner_point(mesh, w[1]);
        if !left(a1) {
            if reached(a0, a1) {
                return true;
            }
            w[0] = w[2];
        } else if reached(a1, corner_point(mesh, w[2])) {
            return true;
        }
    } else {
        let a2 = corner_point(mesh, w[2]);
        if left(a2) {
            if reached(a2, a0) {
                return true;
            }
            w[0] = w[1];
        } else if reached(corner_point(mesh, w[1]), a2) {
            return true;
        }
    }
    loop {
        let n = w[0] >> 16;
        let old = region;
        if n == 0 {
            return false;
        }
        region = mesh.region(n);
        let (n0, n1, n2) = (mesh.word(n, 0), mesh.word(n, 1), mesh.word(n, 2));
        w = if n0 >> 16 == cur {
            [n0, n1, n2]
        } else if n1 >> 16 == cur {
            [n1, n2, n0]
        } else {
            [n2, n0, n1]
        };
        if reached(corner_point(mesh, w[2]), corner_point(mesh, w[1])) {
            return true;
        }
        if layer.u32_at(0x60) != 0 && layer.masked(region) && !layer.masked(old) {
            return false;
        }
        if layer.step(layer.class(old), layer.class(region)) == 0 {
            return false;
        }
        w[0] = if left(corner_point(mesh, w[0])) { w[2] } else { w[1] };
        cur = n;
    }
}

/// Ring-writing variant of [`segment_clear`] (`0xa76460` -> `0xa73020`): `Err((hi, lo))` carries the two vertex words
/// the engine writes to the query ring (`+0x24 + slot * 8` = `hi << 32 | lo`) when the segment is blocked: vertices `w[1]`
/// (high) and `w[2]` (low) of the triangle state at the failure. Same walk as [`segment_clear`].
pub(crate) fn segment_clear_edge(
    mesh: &mut NavMesh,
    layer: &NavLayer,
    f: (i32, i32),
    t: (i32, i32),
) -> Result<(), (u32, u32)> {
    let mut cur = mesh.locate_hinted(f.0, f.1);
    let mut w = [mesh.word(cur, 0), mesh.word(cur, 1), mesh.word(cur, 2)];
    let mut region = mesh.region(cur);
    if t == f {
        return Ok(());
    }
    let (fx, fy, tx, ty) = (f.0, f.1, t.0, t.1);
    let tdx = tx.wrapping_sub(fx) as i64;
    let tdy = ty.wrapping_sub(fy) as i64;
    let left = |c: (i32, i32)| -> bool {
        let dx = (c.0 << 8).wrapping_sub(fx);
        let dy = (c.1 << 8).wrapping_sub(fy);
        let s = (dx as i64).wrapping_mul(tdy).wrapping_sub((dy as i64).wrapping_mul(tdx));
        s < 0 || (s == 0 && (dy > 0 || (dy == 0 && dx < 0)))
    };
    let reached = |p: (i32, i32), q: (i32, i32)| -> bool {
        let (ex, ey) = (q.0 - p.0, q.1 - p.1);
        let s = (ex as i64)
            .wrapping_mul(ty.wrapping_sub(p.1 << 8) as i64)
            .wrapping_sub((ey as i64).wrapping_mul(tx.wrapping_sub(p.0 << 8) as i64));
        s < 0 || (s == 0 && (ey > 0 || (ey == 0 && ex < 0)))
    };
    let a0 = corner_point(mesh, w[0]);
    if left(a0) {
        let a1 = corner_point(mesh, w[1]);
        if !left(a1) {
            if reached(a0, a1) {
                return Ok(());
            }
            w[0] = w[2];
        } else if reached(a1, corner_point(mesh, w[2])) {
            return Ok(());
        }
    } else {
        let a2 = corner_point(mesh, w[2]);
        if left(a2) {
            if reached(a2, a0) {
                return Ok(());
            }
            w[0] = w[1];
        } else if reached(corner_point(mesh, w[1]), a2) {
            return Ok(());
        }
    }
    let fail = |mesh: &NavMesh, w: &[u32; 3]| -> Result<(), (u32, u32)> {
        Err((mesh.vertex(w[1] & 0x7fff), mesh.vertex(w[2] & 0x7fff)))
    };
    loop {
        let n = w[0] >> 16;
        let old = region;
        if n == 0 {
            return fail(mesh, &w);
        }
        region = mesh.region(n);
        let (n0, n1, n2) = (mesh.word(n, 0), mesh.word(n, 1), mesh.word(n, 2));
        w = if n0 >> 16 == cur {
            [n0, n1, n2]
        } else if n1 >> 16 == cur {
            [n1, n2, n0]
        } else {
            [n2, n0, n1]
        };
        if reached(corner_point(mesh, w[2]), corner_point(mesh, w[1])) {
            return Ok(());
        }
        if layer.u32_at(0x60) != 0 && layer.masked(region) && !layer.masked(old) {
            return fail(mesh, &w);
        }
        if layer.step(layer.class(old), layer.class(region)) == 0 {
            return fail(mesh, &w);
        }
        w[0] = if left(corner_point(mesh, w[0])) { w[2] } else { w[1] };
        cur = n;
    }
}

/// Ring-writing variant of [`push_to_clearance`] (`0xa777f0`): besides the result, the vertex words `(va, vb)` the
/// engine stores at ring `+0x24 + slot * 8` (`vb << 32 | va`) after the first successful clearance push
/// (`None` when it returns before that point).
pub(crate) fn push_to_clearance_edge(
    mesh: &mut NavMesh,
    layer: &NavLayer,
    p: (i32, i32),
    radius: i32,
) -> (bool, (i32, i32), Option<(u32, u32)>) {
    let mut out = p;
    let r = radius.wrapping_sub(0x100);
    if r < 0 {
        return (false, out, None);
    }
    let tri = mesh.locate_hinted(p.0, p.1);
    if tri == 0 {
        return (true, out, None);
    }
    let start = mesh.region(tri);
    let r2 = (r as u32).wrapping_mul(r as u32);
    let (mut a, mut b) = (0u32, 0u32);
    if !clearance(mesh, layer, &mut out, tri, tri, tri, r2, r, &mut a, &mut b) {
        return (false, out, None);
    }
    let edge = Some((a, b));
    if out != p {
        let moved = mesh.locate(out.0, out.1, tri);
        if moved == 0 || layer.step(layer.class(start), layer.class(mesh.region(moved))) == 0 {
            out = p;
            return (true, out, edge);
        }
        let mut again = out;
        if clearance(mesh, layer, &mut again, moved, moved, moved, r2, r, &mut a, &mut b) {
            out = p;
        }
    }
    (true, out, edge)
}

/// `0xa82690(ctx, &from, &to, &half_width)` -> `0xa826b0`: the segment and, for a positive half-width, the sides of
/// the corridor around it are clear (see the order of the checks in the body).
pub fn corridor_clear(mesh: &mut NavMesh, layer: &NavLayer, f: (i32, i32), t: (i32, i32), half_width: i32) -> bool {
    if !segment_clear(mesh, layer, f, t) {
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
    if !segment_clear(mesh, layer, f, t_left) || !segment_clear(mesh, layer, f, t_right) {
        return false;
    }
    let f_left = (f.0.wrapping_sub(uy), f.1.wrapping_add(ux));
    if segment_clear(mesh, layer, f, f_left) && !segment_clear(mesh, layer, f_left, t_left) {
        return false;
    }
    let f_right = (f.0.wrapping_add(uy), f.1.wrapping_sub(ux));
    if !segment_clear(mesh, layer, f, f_right) {
        return true;
    }
    segment_clear(mesh, layer, f_right, t_right)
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
        fn i32(&mut self) -> i32 {
            self.u32() as i32
        }
        fn u64(&mut self) -> u64 {
            u64::from_le_bytes(self.take(8).try_into().unwrap())
        }
        fn pair(&mut self) -> (i32, i32) {
            (self.i32(), self.i32())
        }
    }

    /// Every query the engine made over loops 1..1000 of replay_join (`queries.bin`, the zlib stream of
    /// `snapshot_host.py --navmesh-queries` inflated) gives the same answer here. The mesh is reloaded from the
    /// engine's bytes whenever they changed between two queries.
    #[test]
    fn engine_queries_replay_bit_exact() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/sim-host/navq/queries.bin");
        let Ok(data) = std::fs::read(path) else {
            eprintln!("skipped: {path} is missing");
            return;
        };
        let mut r = Reader { data: &data, pos: 0 };
        let mut raw: HashMap<u64, Vec<u8>> = HashMap::new();
        let mut meshes: HashMap<u64, NavMesh> = HashMap::new();
        let mut stats: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
        let mut failures = Vec::new();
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
                    assert!(mesh.load_live_bytes(buf), "mesh {address:#x} does not load");
                }
                0x3151_564E => {
                    let rva = r.u32();
                    let lp = r.u32();
                    let n = r.u32() as usize;
                    let layer = NavLayer::from_bytes(r.take(n)).expect("layer");
                    let address = r.u64();
                    let _crc = r.u32();
                    let ins: Vec<(i32, i32)> = (0..r.u32()).map(|_| r.pair()).collect();
                    let radius = r.i32();
                    let outs: Vec<(i32, i32)> = (0..r.u32()).map(|_| r.pair()).collect();
                    let result = r.take(1)[0];
                    let mesh = meshes.get_mut(&address).expect("query before its mesh");
                    let (got, got_out) = match rva {
                        0xa76320 => (point_passable(mesh, &layer, ins[0]), vec![]),
                        0xa78a30 => {
                            let (ok, p) = push_to_clearance(mesh, &layer, ins[0], radius);
                            (ok, vec![p])
                        }
                        0xa82690 => (corridor_clear(mesh, &layer, ins[0], ins[1], radius), vec![]),
                        other => panic!("unexpected query {other:#x}"),
                    };
                    let stat = stats.entry(rva).or_default();
                    stat.0 += 1;
                    if u8::from(got) != result || got_out != outs {
                        stat.1 += 1;
                        if failures.len() < 16 {
                            failures.push(format!(
                                "{rva:#x} loop {lp}: in {ins:?} radius {radius}: engine {result} {outs:?}, ours {} {got_out:?}",
                                u8::from(got)
                            ));
                        }
                    }
                }
                other => panic!("bad record {other:#x} at {}", r.pos - 4),
            }
        }
        for (rva, (calls, differ)) in &stats {
            eprintln!("{rva:#x}: {calls} calls, {differ} differ");
        }
        for f in &failures {
            eprintln!("  {f}");
        }
        assert!(failures.is_empty(), "queries differ from the engine");
        assert!(!stats.is_empty());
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
