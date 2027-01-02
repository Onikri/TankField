//! [сессия sim-host, 2026-12-07] Engine navigation mesh: the constrained Delaunay triangulation the game builds for
//! pathing, ported operation by operation from the engine code (image `big_98785_04`, RVA = file offset).
//!
//! Layout (one mesh is 0x24410 bytes in the engine; the manager `[image+0x33aae68]` holds the static mesh at +0x400
//! and the dynamic mesh at +0x24818):
//! - `+0` shift x, `+4` shift y (grid cell = coordinate >> shift), `+8` vertex count, `+0xc` triangle count;
//! - `+0x10` vertices, u32 each, at most 0x1000: x = bits 0..11, y = bits 12..23 (1/16 cell), bits 24..27 the cliff
//!   nibble, bits 28..31 whatever the writer left;
//! - `+0x4010` triangles, 16 bytes each, at most 0x2000, triangle 0 is a dummy. Word k (k = 0..2): bits 0..14 corner
//!   vertex k, bit 15 "edge opposite corner k is constrained", bits 16..31 the neighbour across that edge. Byte
//!   `+0xc` region (0 walkable, 1 and 2 blocked, 0xff unset), bytes `+0xd`/`+0xe` flood temporaries, `+0xf` unused;
//! - `+0x24010` grid of 16 x 16 u32 triangle hints.
//!
//! The whole arrays are kept (not only the live part): the engine reads stale slots in some paths (a copied
//! triangle keeps byte `+0xf`, reset keeps the top byte of the four corner vertices, an absent slot reads word 3).
//! Every function names its RVA; behaviour that would hang the engine is reported through [`NavMesh::fault`].

pub const MAX_VERTICES: usize = 0x1000;
pub const MAX_TRIANGLES: usize = 0x2000;

/// `next3(i)`: the engine idiom `(int)(i - 2) >> 31 & (i + 1)` (0 -> 1 -> 2 -> 0; 3 -> 0).
#[inline]
pub(crate) fn next3(i: u32) -> u32 {
    ((i.wrapping_sub(2) as i32) >> 31) as u32 & i.wrapping_add(1)
}

#[inline]
pub(crate) fn vx(v: u32) -> i32 {
    (v & 0xfff) as i32
}

#[inline]
pub(crate) fn vy(v: u32) -> i32 {
    ((v >> 12) & 0xfff) as i32
}

#[inline]
fn nib(v: u32) -> u8 {
    ((v >> 24) & 0xf) as u8
}

/// Median of the three corner nibbles (0xa7b990 / 0xa7b690).
fn median3(n0: u8, n1: u8, n2: u8) -> u8 {
    if n0 < n1 {
        if n0 <= n2 {
            if n1 < n2 { n1 } else { n2 }
        } else {
            n0
        }
    } else if n2 <= n0 {
        if n2 < n1 { n1 } else { n2 }
    } else {
        n0
    }
}

/// `a74620`: tie-break of collinear points (x smaller, or x equal and y larger).
#[inline]
fn tie(a: u32, b: u32) -> bool {
    let (ax, bx) = (a & 0xfff, b & 0xfff);
    if ax == bx {
        (b & 0xfff000) < (a & 0xfff000)
    } else {
        ax < bx
    }
}

/// Midpoint of two packed vertices the way the engine writes it (nibble `((nb - na) + 1) / 2 + na`, coordinates
/// `(b - a) / 2 + a`, all signed divisions truncating, fields masked).
fn midpoint(a: u32, b: u32) -> u32 {
    let n = (((nib(b) as i32 - nib(a) as i32) + 1) / 2).wrapping_mul(0x1000000) as u32;
    let y = ((vy(b) - vy(a)) / 2).wrapping_mul(0x1000) as u32;
    let x = ((vx(b) - vx(a)) / 2) as u32;
    (n.wrapping_add(a) & 0xf000000) | (y.wrapping_add(a) & 0xfff000) | (x.wrapping_add(a) & 0xfff)
}

/// One segment of a footprint shape (12 bytes at shape `+0x310`): the u32 at `+8` holds the region in its low byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShapeSegment {
    pub from: u32,
    pub to: u32,
    pub word: u32,
}

impl ShapeSegment {
    pub fn region(&self) -> u8 {
        self.word as u8
    }
}

/// Footprint shape (`0x992e60(unit) + 0x4098` and the static ones of the terrain builder): `+0` kind, `+4` radius,
/// `+8` point count (at most 0x60), `+0xc` (x, y) i32 pairs, `+0x30c` segment count, `+0x310` segments.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavShape {
    pub kind: i32,
    pub radius: i32,
    pub points: Vec<(i32, i32)>,
    pub segments: Vec<ShapeSegment>,
}

impl NavShape {
    /// Reads the engine struct from its bytes (at least 0x310 + 12 * segments).
    pub fn from_bytes(raw: &[u8]) -> Option<Self> {
        let u32_at = |off: usize| -> Option<u32> {
            raw.get(off..off + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        let n = u32_at(8)? as usize;
        let ns = u32_at(0x30c)? as usize;
        if n > 0x60 || 0x310 + ns * 12 > raw.len() {
            return None;
        }
        let mut points = Vec::with_capacity(n);
        for i in 0..n {
            points.push((u32_at(0xc + 8 * i)? as i32, u32_at(0x10 + 8 * i)? as i32));
        }
        let mut segments = Vec::with_capacity(ns);
        for s in 0..ns {
            let base = 0x310 + 12 * s;
            segments.push(ShapeSegment { from: u32_at(base)?, to: u32_at(base + 4)?, word: u32_at(base + 8)? });
        }
        Some(Self { kind: u32_at(0)? as i32, radius: u32_at(4)? as i32, points, segments })
    }
}

#[derive(Clone, Debug)]
pub struct NavMesh {
    pub shift_x: u32,
    pub shift_y: u32,
    pub vertex_count: u32,
    pub triangle_count: u32,
    pub vertices: Vec<u32>,
    /// Flat: word `t * 4 + k` (k = 3 is the region/temporary word, bytes `+0xc..+0xf`).
    pub triangles: Vec<u32>,
    pub grid: [u32; 256],
    /// Set when the engine would not return (an endless loop in the original); the operation stops there.
    pub fault: Option<&'static str>,
}

impl Default for NavMesh {
    fn default() -> Self {
        Self::new()
    }
}

impl NavMesh {
    pub fn new() -> Self {
        Self {
            shift_x: 0,
            shift_y: 0,
            vertex_count: 0,
            triangle_count: 0,
            vertices: vec![0; MAX_VERTICES],
            triangles: vec![0; MAX_TRIANGLES * 4],
            grid: [0; 256],
            fault: None,
        }
    }

    // ---- raw access -------------------------------------------------------------------------------------------

    #[inline]
    pub fn word(&self, t: u32, k: u32) -> u32 {
        self.triangles[(t as usize) * 4 + k as usize]
    }

    #[inline]
    fn word_mut(&mut self, t: u32, k: u32) -> &mut u32 {
        &mut self.triangles[(t as usize) * 4 + k as usize]
    }

    /// Neighbour across the edge opposite corner `k`.
    #[inline]
    pub fn neighbour(&self, t: u32, k: u32) -> u32 {
        self.word(t, k) >> 16
    }

    /// Corner vertex `k`.
    #[inline]
    pub fn corner(&self, t: u32, k: u32) -> u32 {
        self.word(t, k) & 0x7fff
    }

    #[inline]
    fn set_neighbour(&mut self, t: u32, k: u32, n: u32) {
        let w = self.word_mut(t, k);
        *w = (*w & 0xffff) | ((n & 0xffff) << 16);
    }

    #[inline]
    fn set_corner(&mut self, t: u32, k: u32, v: u32) {
        let w = self.word_mut(t, k);
        *w = (*w & 0xffff8000) | (v & 0x7fff);
    }

    #[inline]
    fn clear_constraint(&mut self, t: u32, k: u32) {
        *self.word_mut(t, k) &= 0xffff7fff;
    }

    #[inline]
    pub fn region(&self, t: u32) -> u8 {
        self.word(t, 3) as u8
    }

    #[inline]
    pub fn set_region_byte(&mut self, t: u32, r: u8) {
        let w = self.word_mut(t, 3);
        *w = (*w & 0xffffff00) | r as u32;
    }

    #[inline]
    fn byte_d(&self, t: u32) -> u8 {
        (self.word(t, 3) >> 8) as u8
    }

    #[inline]
    fn byte_e(&self, t: u32) -> u8 {
        (self.word(t, 3) >> 16) as u8
    }

    /// Vertex `v` (the engine indexes with 15 bits; an index past 0x1000 reads into the triangle array).
    #[inline]
    pub fn vertex(&self, v: u32) -> u32 {
        let v = v as usize;
        if v < MAX_VERTICES {
            self.vertices[v]
        } else {
            self.triangles[v - MAX_VERTICES]
        }
    }

    /// Slot of neighbour `n` in triangle `t` (0..2), or 3 when absent.
    fn slot_of_neighbour(&self, t: u32, n: u32) -> u32 {
        if self.neighbour(t, 0) == n {
            0
        } else if self.neighbour(t, 1) == n {
            1
        } else if self.neighbour(t, 2) == n {
            2
        } else {
            3
        }
    }

    /// Words of `t` rotated so that the first is the one whose neighbour is `n` (fall back: slot 2).
    fn rotated_to(&self, t: u32, n: u32) -> (u32, u32, u32, u32) {
        if self.neighbour(t, 0) == n {
            (self.word(t, 0), self.word(t, 1), self.word(t, 2), 0)
        } else if self.neighbour(t, 1) == n {
            (self.word(t, 1), self.word(t, 2), self.word(t, 0), 1)
        } else {
            (self.word(t, 2), self.word(t, 0), self.word(t, 1), 2)
        }
    }

    // ---- 0xa84220 reset ---------------------------------------------------------------------------------------

    /// `0xa84220(mesh, w, h)`: two triangles over the rectangle (8, 8)..(w - 8, h - 8), grid hints 1 / 2.
    pub fn reset(&mut self, w: u32, h: u32) {
        self.triangle_count = 3;
        for k in 0..3 {
            *self.word_mut(0, k) = 0;
        }
        self.set_region_byte(0, 0);
        *self.word_mut(1, 0) = 0x0002_0000;
        *self.word_mut(1, 1) = 0x0000_8001;
        *self.word_mut(1, 2) = 0x0000_8002;
        self.set_region_byte(1, 0);
        *self.word_mut(2, 0) = 0x0001_0003;
        *self.word_mut(2, 1) = 0x0000_8002;
        *self.word_mut(2, 2) = 0x0000_8001;
        self.set_region_byte(2, 0);
        self.vertex_count = 4;
        let xr = w.wrapping_sub(8) & 0xfff;
        let yr = h.wrapping_sub(8) & 0xfff;
        let corners = [(8, 8), (8, yr), (xr, 8), (xr, yr)];
        for (i, (x, y)) in corners.into_iter().enumerate() {
            self.vertices[i] = (self.vertices[i] & 0xff000000) | (y << 12) | x;
        }
        self.shift_x = 0;
        let mut u = w.wrapping_sub(1);
        while u > 0xf {
            self.shift_x += 1;
            u >>= 1;
        }
        self.shift_y = 0;
        let mut u = h.wrapping_sub(1);
        while u > 0xf {
            self.shift_y += 1;
            u >>= 1;
        }
        for row in 0..16u32 {
            for k in 0..16u32 {
                self.grid[(row * 16 + k) as usize] = (row + k > 15) as u32 + 1;
            }
        }
    }

    // ---- point location -----------------------------------------------------------------------------------------

    /// `0xa838c0(mesh, &point, &tri, &vertex, &kind)`: walks from `tri` (or the grid hint) to the triangle holding
    /// the packed point. Returns true with `vertex` (and `kind` = corner) when the point is a vertex; otherwise
    /// `tri` is the triangle (0 when outside) and `kind` 3 = interior, 0/1/2 = on the edge opposite that corner.
    pub fn locate_vertex(&mut self, pt: u32, tri: &mut u32, vertex: &mut u32, kind: &mut u32) -> bool {
        let cx = (pt & 0xfff) >> (self.shift_x & 31);
        let cy = ((pt >> 12) & 0xfff) >> (self.shift_y & 31);
        if (cx | cy) > 0xf {
            *tri = 0;
            return false;
        }
        let cell = (cy * 16 + cx) as usize;
        let mut t = *tri;
        if t == 0 {
            t = self.grid[cell];
            *tri = t;
        }
        let px = vx(pt);
        let py = vy(pt);
        let mut guard = self.triangle_count.wrapping_add(1);
        loop {
            if t == 0 {
                return false;
            }
            if guard == 0 {
                break;
            }
            guard -= 1;
            let (w0, w1, w2) = (self.word(t, 0), self.word(t, 1), self.word(t, 2));
            let p0 = self.vertex(w0 & 0x7fff);
            let p1 = self.vertex(w1 & 0x7fff);
            let p2 = self.vertex(w2 & 0x7fff);
            let (d0x, d0y) = (vx(p0) - px, vy(p0) - py);
            let (d1x, d1y) = (vx(p1) - px, vy(p1) - py);
            let c0 = d0x.wrapping_mul(d1y).wrapping_sub(d1x.wrapping_mul(d0y));
            let next;
            if c0 < 1 && (c0 != 0 || !tie(p0, p1)) {
                let (d2x, d2y) = (vx(p2) - px, vy(p2) - py);
                let c1 = d1x.wrapping_mul(d2y).wrapping_sub(d1y.wrapping_mul(d2x));
                if c1 < 1 && (c1 != 0 || !tie(p1, p2)) {
                    let c2 = d2x.wrapping_mul(d0y).wrapping_sub(d0x.wrapping_mul(d2y));
                    if c2 < 1 && (c2 != 0 || !tie(p2, p0)) {
                        self.grid[cell] = t;
                        let k = if px == vx(p0) && py == vy(p0) {
                            0
                        } else if px == vx(p1) && py == vy(p1) {
                            1
                        } else if px == vx(p2) && py == vy(p2) {
                            2
                        } else {
                            3
                        };
                        if k == 3 {
                            *kind = if c1 != 0 {
                                if c2 == 0 {
                                    1
                                } else if c0 != 0 {
                                    3
                                } else {
                                    2
                                }
                            } else {
                                0
                            };
                            return false;
                        }
                        *kind = k;
                        *vertex = self.word(t, k) & 0x7fff;
                        return true;
                    }
                    next = w1 >> 16;
                } else {
                    next = w0 >> 16;
                }
            } else {
                next = w2 >> 16;
            }
            *tri = next;
            t = next;
        }
        *tri = 0;
        false
    }

    /// `0xa7d080(mesh, &point, hint)`: triangle holding a point in 1/4096 cell, walking from `hint` (0 when the
    /// walk leaves the mesh).
    pub fn locate(&self, px: i32, py: i32, hint: u32) -> u32 {
        if hint == 0 {
            return 0;
        }
        let mut t = hint;
        let (mut r0, mut r1, mut r2) = (self.word(t, 0), self.word(t, 1), self.word(t, 2));
        let apex = self.vertex(r2 & 0x7fff);
        let (ax, ay) = (vx(apex), vy(apex));
        let dy = py.wrapping_sub(ay.wrapping_mul(0x100)) as i64;
        let dx = px.wrapping_sub(ax.wrapping_mul(0x100)) as i64;
        let side = |v: u32| -> (i64, i32, i32) {
            let p = self.vertex(v & 0x7fff);
            let (ex, ey) = (vx(p) - ax, vy(p) - ay);
            ((ex as i64).wrapping_mul(dy).wrapping_sub((ey as i64).wrapping_mul(dx)), ex, ey)
        };
        // Turn one way round the apex.
        let mut s48;
        loop {
            let (c, ex, ey) = side(r0);
            s48 = r0;
            if c < 0 || (c == 0 && (ey > 0 || (ey == 0 && ex < 0))) {
                break;
            }
            let n = r1 >> 16;
            if n == 0 {
                return 0;
            }
            let (a, b, c2, _) = self.rotated_to(n, t);
            r0 = a;
            r1 = b;
            r2 = c2;
            t = n;
        }
        // And the other way.
        loop {
            let (c, ex, ey) = side(r1);
            if c >= 0 && (c != 0 || (ey < 1 && (ey != 0 || ex >= 0))) {
                break;
            }
            let n = r0 >> 16;
            if n == 0 {
                return 0;
            }
            let (a, b, c2, _) = self.rotated_to(n, t);
            r1 = a;
            r2 = b;
            r0 = c2;
            s48 = c2;
            t = n;
        }
        let edge = |from: u32, to: u32| -> (i64, i32, i32) {
            let f = self.vertex(from & 0x7fff);
            let g = self.vertex(to & 0x7fff);
            let c = (py.wrapping_sub(vy(f).wrapping_mul(0x100)) as i64)
                .wrapping_mul((vx(g) - vx(f)) as i64)
                .wrapping_sub((px.wrapping_sub(vx(f).wrapping_mul(0x100)) as i64).wrapping_mul((vy(g) - vy(f)) as i64));
            (c, vx(g) - vx(f), vy(g) - vy(f))
        };
        let (c, ex, ey) = edge(s48, r1);
        if c < 0 || (c == 0 && (ey > 0 || (ey == 0 && ex < 0))) {
            return t;
        }
        let n = r2 >> 16;
        if n == 0 {
            return 0;
        }
        let (mut d, mut e, mut f, _) = self.rotated_to(n, t);
        let mut cur = n;
        loop {
            let (sd, ex, ey) = side(d);
            let next_word;
            if sd < 0 || (sd == 0 && (ey > 0 || (ey == 0 && ex < 0))) {
                let (c, gx, gy) = edge(d, e);
                if c < 0 || (c == 0 && (gy > 0 || (gy == 0 && gx < 0))) {
                    break;
                }
                next_word = f;
            } else {
                let (c, gx, gy) = edge(f, d);
                if c < 0 || (c == 0 && (gy > 0 || (gy == 0 && gx < 0))) {
                    break;
                }
                next_word = e;
            }
            let nn = next_word >> 16;
            if nn == 0 {
                return 0;
            }
            let (a, b, c2, _) = self.rotated_to(nn, cur);
            d = a;
            e = b;
            f = c2;
            cur = nn;
        }
        cur
    }

    /// `0xa7cfe0(mesh, &point)`: [`Self::locate`] from the grid hint, the hint updated with the answer.
    pub fn locate_hinted(&mut self, px: i32, py: i32) -> u32 {
        let cx = ((px >> 8) as u32 & 0xfff) >> (self.shift_x & 31);
        let cy = ((py >> 8) as u32 & 0xfff) >> (self.shift_y & 31);
        let valid = (cx | cy) < 0x10;
        let hint = if valid { self.grid[(cy * 16 + cx) as usize] } else { 0 };
        let t = self.locate(px, py, hint);
        if t != 0 && valid {
            self.grid[(cy * 16 + cx) as usize] = t;
        }
        t
    }

    // ---- triangle surgery -------------------------------------------------------------------------------------

    /// `0xa74530(dst, src)`: copies words 0..2 and bytes `+0xc..+0xe` (byte `+0xf` stays).
    fn copy_triangle(&mut self, dst: u32, src: u32) {
        for k in 0..3 {
            let w = self.word(src, k);
            *self.word_mut(dst, k) = w;
        }
        let s = self.word(src, 3);
        let d = self.word_mut(dst, 3);
        *d = (*d & 0xff000000) | (s & 0x00ffffff);
    }

    /// `0xa75260(mesh, t, old, new)`: in triangle `t` the first neighbour equal to `old` becomes `new`.
    fn replace_neighbour(&mut self, t: u32, old: u32, new: u32) {
        if t == 0 {
            return;
        }
        for k in 0..3 {
            if self.neighbour(t, k) == old {
                self.set_neighbour(t, k, new);
                return;
            }
        }
    }

    /// `0xa7c790(mesh, t, v)`: splits triangle `t` at the interior vertex `v` into three.
    fn split_interior(&mut self, t: u32, v: u32) {
        let t1 = self.triangle_count;
        let t2 = t1 + 1;
        self.triangle_count = t1 + 2;
        self.copy_triangle(t1, t);
        self.copy_triangle(t2, t);
        self.set_corner(t, 0, v);
        self.set_neighbour(t, 1, t1);
        self.clear_constraint(t, 1);
        self.set_neighbour(t, 2, t2);
        self.clear_constraint(t, 2);
        self.set_corner(t1, 1, v);
        self.set_neighbour(t1, 0, t);
        self.clear_constraint(t1, 0);
        self.set_neighbour(t1, 2, t2);
        self.clear_constraint(t1, 2);
        self.set_corner(t2, 2, v);
        self.set_neighbour(t2, 0, t);
        self.set_neighbour(t2, 1, t1);
        self.clear_constraint(t2, 1);
        self.clear_constraint(t2, 0);
        let n = self.neighbour(t1, 1);
        if n != 0 {
            self.replace_neighbour(n, t, t1);
        }
        let n = self.neighbour(t2, 2);
        if n != 0 {
            self.replace_neighbour(n, t, t2);
        }
        self.legalize(t, self.neighbour(t, 0));
        self.legalize(t1, self.neighbour(t1, 1));
        self.legalize(t2, self.neighbour(t2, 2));
    }

    /// `0xa7c480(mesh, t, v, k)`: splits the edge opposite corner `k` of `t` (and the triangle beyond it) at `v`.
    fn split_edge(&mut self, t: u32, v: u32, k: u32) {
        let tn = self.triangle_count;
        let k1 = next3(k);
        let k2 = next3(k1);
        let nb = self.neighbour(t, k);
        self.triangle_count = tn + 1;
        self.copy_triangle(tn, t);
        let mut t2 = 0;
        if nb != 0 {
            t2 = self.triangle_count;
            self.triangle_count += 1;
            self.copy_triangle(t2, nb);
        }
        self.set_neighbour(t, k1, tn);
        self.clear_constraint(t, k1);
        self.set_corner(t, k2, v);
        self.set_neighbour(tn, k, t2);
        self.set_neighbour(tn, k2, t);
        self.clear_constraint(tn, k2);
        self.set_corner(tn, k1, v);
        let x = self.neighbour(tn, k1);
        if x != 0 {
            self.replace_neighbour(x, t, tn);
        }
        if nb != 0 {
            let m = self.slot_of_neighbour(nb, t);
            // Slot 0 -> (2, 1), 1 -> (0, 2), 2 -> (1, 0); absent -> (1, 0) with the write into bytes +0xe/+0xf.
            let (m2, m1) = match m {
                0 => (2, 1),
                1 => (0, 2),
                _ => (1, 0),
            };
            self.set_neighbour(nb, m2, t2);
            self.clear_constraint(nb, m2);
            self.set_corner(nb, m1, v);
            if m == 3 {
                let w = self.word_mut(t2, 3);
                *w = (*w & 0xffff) | ((tn & 0xffff) << 16);
            } else {
                self.set_neighbour(t2, m, tn);
            }
            self.set_neighbour(t2, m1, nb);
            self.clear_constraint(t2, m1);
            self.set_corner(t2, m2, v);
            let y = self.neighbour(t2, m2);
            if y != 0 {
                self.replace_neighbour(y, nb, t2);
            }
            self.legalize(nb, self.neighbour(nb, m1));
            self.legalize(t2, self.neighbour(t2, m2));
        }
        self.legalize(t, self.neighbour(t, k2));
        self.legalize(tn, self.neighbour(tn, k1));
    }

    /// `0xa78cb0(mesh, t, nb)`: Delaunay flips across the edge shared by `t` and `nb`, propagating; a constrained
    /// edge is split at its midpoint instead (when the midpoint keeps both sides convex).
    fn legalize(&mut self, mut t: u32, mut nb: u32) {
        if t == 0 {
            return;
        }
        while nb != 0 {
            let (a, b, c, k) = self.rotated_to(t, nb);
            let (q, r, s, _) = self.rotated_to(nb, t);
            let qv = self.vertex(q & 0x7fff);
            let (qx, qy) = (vx(qv), vy(qv));
            let av = self.vertex(a & 0x7fff);
            let bv = self.vertex(b & 0x7fff);
            let cv = self.vertex(c & 0x7fff);
            let (ax, ay) = (vx(av) - qx, vy(av) - qy);
            let (bx, by) = (vx(bv) - qx, vy(bv) - qy);
            let (cx, cy) = (vx(cv) - qx, vy(cv) - qy);
            let i9 = by.wrapping_mul(ax).wrapping_sub(bx.wrapping_mul(ay));
            let det = (cy.wrapping_mul(bx).wrapping_sub(cx.wrapping_mul(by)) as i64)
                .wrapping_mul(ax.wrapping_mul(ax).wrapping_add(ay.wrapping_mul(ay)) as i64)
                .wrapping_add(
                    (by.wrapping_mul(by).wrapping_add(bx.wrapping_mul(bx)) as i64)
                        .wrapping_mul(cx.wrapping_mul(ay).wrapping_sub(cy.wrapping_mul(ax)) as i64),
                )
                .wrapping_add((cy.wrapping_mul(cy).wrapping_add(cx.wrapping_mul(cx)) as i64).wrapping_mul(i9 as i64));
            if det >= 0 || i9 >= 0 || cy.wrapping_mul(ax).wrapping_sub(cx.wrapping_mul(ay)) < 1 {
                return;
            }
            if a & 0x8000 != 0 {
                // Constrained: split it at the midpoint of b-c if the four checks pass.
                let my_field = (((vy(cv) - vy(bv)) / 2).wrapping_mul(0x1000) as u32).wrapping_add(bv) & 0xfff000;
                let mx = (((vx(cv) - vx(bv)) / 2) as u32).wrapping_add(bv) & 0xfff;
                let (mx, my) = (mx as i32, (my_field >> 12) as i32);
                let (bxa, bya, axa, aya, cxa, cya) = (vx(bv), vy(bv), vx(av), vy(av), vx(cv), vy(cv));
                if (mx - bxa).wrapping_mul(aya - bya).wrapping_sub((axa - bxa).wrapping_mul(my - bya)) >= 0 {
                    return;
                }
                if (mx - axa).wrapping_mul(cya - aya).wrapping_sub((my - aya).wrapping_mul(cxa - axa)) >= 0 {
                    return;
                }
                let rv = self.vertex(r & 0x7fff);
                if (mx - vx(rv)).wrapping_mul(qy - vy(rv)).wrapping_sub((my - vy(rv)).wrapping_mul(qx - vx(rv))) >= 0 {
                    return;
                }
                let sv = self.vertex(s & 0x7fff);
                if (vy(sv) - qy).wrapping_mul(mx - qx).wrapping_sub((vx(sv) - qx).wrapping_mul(my - qy)) >= 0 {
                    return;
                }
                let nv = self.vertex_count;
                if nv > 0xfff {
                    return;
                }
                self.vertex_count = nv + 1;
                let n = ((((nib(cv) as i32 - nib(bv) as i32) + 1) / 2).wrapping_mul(0x1000000) as u32).wrapping_add(bv)
                    & 0xf000000;
                self.vertices[nv as usize] = n | my_field | mx as u32;
                self.split_edge(t, nv, k);
                return;
            }
            *self.word_mut(t, 0) = (r & 0xffff8000) | (a & 0x7fff);
            *self.word_mut(t, 1) = b;
            *self.word_mut(t, 2) = (c & 0xffff8000) | (q & 0x7fff);
            self.set_neighbour(t, 1, nb);
            self.clear_constraint(t, 1);
            *self.word_mut(nb, 0) = (b & 0xffff8000) | (q & 0x7fff);
            *self.word_mut(nb, 1) = r;
            self.set_neighbour(nb, 1, t);
            self.clear_constraint(nb, 1);
            *self.word_mut(nb, 2) = (s & 0xffff8000) | (a & 0x7fff);
            self.replace_neighbour(b >> 16, t, nb);
            self.replace_neighbour(r >> 16, nb, t);
            self.legalize(t, self.neighbour(t, 0));
            let nn = self.neighbour(nb, 2);
            t = nb;
            nb = nn;
        }
    }

    /// `0xa7b990(mesh, &point, &tri, &vertex)`: the vertex at the point, inserting it when new (nibble = median of
    /// the containing triangle's corners). False when the point is outside (the vertex is still added then).
    pub fn insert_point(&mut self, pt: u32, tri: &mut u32, vertex: &mut u32) -> bool {
        let mut kind = 0;
        if self.locate_vertex(pt, tri, vertex, &mut kind) {
            return true;
        }
        if self.vertex_count >= MAX_VERTICES as u32 {
            return false;
        }
        let v = self.vertex_count;
        *vertex = v;
        self.vertex_count += 1;
        self.vertices[v as usize] = pt;
        let t = *tri;
        if t == 0 {
            return false;
        }
        self.add_split(t, v, pt, kind);
        true
    }

    /// The common tail of 0xa7b990 / 0xa7b690: nibble from the corners, then the split by kind.
    fn add_split(&mut self, t: u32, v: u32, pt: u32, kind: u32) {
        let n = median3(
            nib(self.vertex(self.corner(t, 0))),
            nib(self.vertex(self.corner(t, 1))),
            nib(self.vertex(self.corner(t, 2))),
        );
        self.vertices[v as usize] = (pt & 0xf0ffffff) | ((n as u32 & 0xf) << 24);
        if kind == 3 {
            self.split_interior(t, v);
        } else {
            self.split_edge(t, v, kind);
        }
    }

    // ---- constrained segments ---------------------------------------------------------------------------------

    /// `0xa830e0(mesh, &tri, &slot, &target)`: turns round the vertex at corner `slot` of `tri` to the triangle
    /// whose wedge holds the direction to `target`.
    fn walk_vertex(&mut self, tri: &mut u32, slot: &mut u32, target: u32) {
        let mut t = *tri;
        let mut k = *slot;
        let v = self.word(t, k) & 0x7fff;
        let vv = self.vertex(v);
        let (tx, ty) = (vx(target), vy(target));
        let cross = |w: u32| -> i32 {
            (ty - vy(w)).wrapping_mul(vx(vv) - vx(w)).wrapping_sub((vy(vv) - vy(w)).wrapping_mul(tx - vx(w)))
        };
        let slot_table = |m: &Self, n: u32, vi: u32| -> (u32, u32) {
            if m.corner(n, 0) == vi {
                (0, 2)
            } else if m.corner(n, 1) == vi {
                (1, 0)
            } else if m.corner(n, 2) == vi {
                (2, 1)
            } else {
                (3, 1)
            }
        };
        let mut guard = 4 * MAX_TRIANGLES as u32;
        let mut k1 = next3(k);
        let mut c = cross(self.vertex(self.word(t, k1) & 0x7fff));
        while c < 0 {
            if guard == 0 {
                self.fault = Some("0xa830e0: turn round a vertex does not end");
                return;
            }
            guard -= 1;
            let nb = self.neighbour(t, k1);
            if nb == 0 {
                let vi = self.word(t, k) & 0x7fff;
                let mut j = next3(next3(k));
                let mut moved = false;
                while self.neighbour(t, j) != 0 {
                    let n = self.neighbour(t, j);
                    *tri = n;
                    let (s, jj) = slot_table(self, n, vi);
                    *slot = s;
                    k = s;
                    t = n;
                    j = jj;
                    moved = true;
                }
                if !moved {
                    self.fault = Some("0xa830e0: border vertex without a way round");
                    return;
                }
            } else {
                *tri = nb;
                let s = if self.corner(nb, 0) == v {
                    0
                } else if self.corner(nb, 1) == v {
                    1
                } else if self.corner(nb, 2) != v {
                    3
                } else {
                    2
                };
                *slot = s;
                t = nb;
                k = s;
            }
            k1 = next3(k);
            c = cross(self.vertex(self.word(t, k1) & 0x7fff));
        }
        c = cross(self.vertex(self.word(t, next3(k1)) & 0x7fff));
        loop {
            if c < 1 {
                return;
            }
            if guard == 0 {
                self.fault = Some("0xa830e0: turn round a vertex does not end");
                return;
            }
            guard -= 1;
            let nb = self.neighbour(t, k1);
            if nb == 0 {
                let vi = self.word(t, k) & 0x7fff;
                let mut j = next3(next3(k));
                if self.neighbour(t, j) == 0 {
                    self.fault = Some("0xa830e0: border vertex without a way round");
                    return;
                }
                while self.neighbour(t, j) != 0 {
                    let n = self.neighbour(t, j);
                    *tri = n;
                    let (s, jj) = slot_table(self, n, vi);
                    *slot = s;
                    k = s;
                    t = n;
                    j = jj;
                }
            } else {
                *tri = nb;
                let s = if self.corner(nb, 0) == v {
                    0
                } else if self.corner(nb, 1) == v {
                    1
                } else if self.corner(nb, 2) != v {
                    3
                } else {
                    2
                };
                *slot = s;
                t = nb;
                k = s;
            }
            k1 = next3(k);
            c = cross(self.vertex(self.word(t, next3(k1)) & 0x7fff));
        }
    }

    /// `0xa7cbf0(mesh, &out, a, b, c, d)`: intersection of a-b with c-d (vertex indices); parallel: the nearer of
    /// c / d to a.
    fn intersect(&self, a: u32, b: u32, c: u32, d: u32) -> u32 {
        let av = self.vertex(a);
        let bv = self.vertex(b);
        let cv = self.vertex(c);
        let dv = self.vertex(d);
        let (ax, ay, bx, by, cx, cy, dx, dy) = (vx(av), vy(av), vx(bv), vy(bv), vx(cv), vy(cv), vx(dv), vy(dv));
        let e12 = cx - dx;
        let e2 = cy - dy;
        let den = (ax - bx).wrapping_mul(e2).wrapping_sub((ay - by).wrapping_mul(e12));
        if den == 0 {
            let near_d = (ay - dy).wrapping_mul(ay - dy).wrapping_add((ax - dx).wrapping_mul(ax - dx));
            let near_c = (ay - cy).wrapping_mul(ay - cy).wrapping_add((ax - cx).wrapping_mul(ax - cx));
            return if near_d < near_c { dv } else { cv };
        }
        let num = (by - dy).wrapping_mul(e12).wrapping_sub((bx - dx).wrapping_mul(e2)) as i64;
        let y = (((ay - by) as i64).wrapping_mul(num) / den as i64) as i32;
        let x = (((ax - bx) as i64).wrapping_mul(num) / den as i64) as i32;
        let nc = nib(cv) as i32;
        let n = ((nib(dv) as i32 - nc + 1) / 2 + nc) as u32 & 0xf;
        (((y.wrapping_add(by)) as u32 & 0xfff) << 12) | (n << 24) | ((x.wrapping_add(bx)) as u32 & 0xfff)
    }

    /// `0xa7bde0(mesh, from, tri, to, _)`: makes the edge from-to a chain of constrained edges, adding midpoints
    /// or crossing points where it has to.
    pub fn insert_segment(&mut self, from: u32, tri_hint: u32, to: u32, pass: u32) -> bool {
        if from == to {
            return false;
        }
        let mut from = from;
        let mut tri = tri_hint;
        loop {
            if self.fault.is_some() {
                return false;
            }
            let mut slot = 0;
            let mut vout = 0;
            if !self.locate_vertex(self.vertex(from), &mut tri, &mut vout, &mut slot) {
                return false;
            }
            let target = self.vertex(to);
            self.walk_vertex(&mut tri, &mut slot, target);
            if self.fault.is_some() {
                return false;
            }
            let t = tri;
            let hit = (0..3).find(|&i| self.corner(t, i) == to);
            if let Some(i) = hit {
                let third = (i + slot) ^ 3;
                *self.word_mut(t, third) |= 0x8000;
                let nb = self.neighbour(t, third);
                if nb != 0 {
                    let off = match self.slot_of_neighbour(nb, t) {
                        s @ 0..=2 => s,
                        _ => 3,
                    };
                    *self.word_mut(nb, off) |= 0x8000;
                }
                return true;
            }
            let tv = self.vertex(to);
            let (tx, ty) = (vx(tv), vy(tv));
            let k1 = next3(slot);
            let wk1 = self.word(t, k1);
            let bv = self.vertex(wk1 & 0x7fff);
            let fv = self.vertex(from);
            let (fx, fy) = (vx(fv), vy(fv));
            let (ex, ey) = (fx - tx, fy - ty);
            let k2 = (slot + k1) ^ 3;
            let wk2 = self.word(t, k2);
            let next_word;
            if (vy(bv) - ty).wrapping_mul(ex) == (vx(bv) - tx).wrapping_mul(ey) {
                *self.word_mut(t, k2) = wk2 | 0x8000;
                self.flag_back(t, self.neighbour(t, k2));
                next_word = self.word(t, k1);
            } else {
                let cv = self.vertex(wk2 & 0x7fff);
                if (vy(cv) - ty).wrapping_mul(ex) != (vx(cv) - tx).wrapping_mul(ey) {
                    if self.word(t, slot) & 0x8000 == 0 {
                        let m = midpoint(fv, tv);
                        let mut tri2 = t;
                        let mut v2 = 0;
                        if !self.insert_point(m, &mut tri2, &mut v2) || v2 == from || v2 == to {
                            return false;
                        }
                        if !self.insert_segment(from, t, v2, tri2) {
                            return false;
                        }
                        return self.insert_segment(v2, tri2, to, pass);
                    }
                    let x = self.intersect(from, to, self.word(t, k1) & 0x7fff, self.word(t, k2) & 0x7fff);
                    if (vx(x), vy(x)) == (fx, fy) || (vx(x), vy(x)) == (tx, ty) {
                        return false;
                    }
                    let mut tri3 = t;
                    let mut v3 = 0;
                    let mut kind3 = 0;
                    if !self.locate_vertex(x, &mut tri3, &mut v3, &mut kind3) {
                        let p = self.vertex(self.word(t, slot) & 0x7fff);
                        let q = self.vertex(self.word(t, k1) & 0x7fff);
                        if (vy(p) - vy(q)).wrapping_mul(vx(x) - vx(q)).wrapping_sub((vx(p) - vx(q)).wrapping_mul(vy(x) - vy(q)))
                            >= 0
                        {
                            return false;
                        }
                        let r = self.vertex(self.word(t, k2) & 0x7fff);
                        if (vy(r) - vy(p)).wrapping_mul(vx(x) - vx(p)).wrapping_sub((vx(r) - vx(p)).wrapping_mul(vy(x) - vy(p)))
                            >= 0
                        {
                            return false;
                        }
                        let nv = self.vertex_count;
                        if nv > 0xfff {
                            return false;
                        }
                        self.vertex_count = nv + 1;
                        self.vertices[nv as usize] = x;
                        self.split_edge(t, nv, slot);
                        if !self.locate_vertex(x, &mut tri3, &mut v3, &mut kind3) {
                            return false;
                        }
                    }
                    if !self.insert_segment(from, t, v3, tri3) {
                        return false;
                    }
                    return self.insert_segment(v3, tri3, to, pass);
                }
                *self.word_mut(t, k1) = wk1 | 0x8000;
                self.flag_back(t, self.neighbour(t, k1));
                next_word = self.word(t, k2);
            }
            from = next_word & 0x7fff;
            if from == to {
                return false;
            }
        }
    }

    /// The mirror flag in the neighbour (word 0 when `t` is its first neighbour, then 1, 2, else word 3).
    fn flag_back(&mut self, t: u32, nb: u32) {
        if nb != 0 {
            let off = self.slot_of_neighbour(nb, t);
            *self.word_mut(nb, off) |= 0x8000;
        }
    }

    /// `0xa7b690(mesh, points, count, region)`: inserts the points, constrains the closed polyline through them
    /// and gives the triangles along it the region (unless 0xff).
    pub fn insert_polyline(&mut self, pts: &[u32], region: u8) {
        let n = pts.len();
        let mut hint = 0u32;
        let mut last_hint = 0u32;
        let mut kind = 0u32;
        let mut v = 0u32;
        for &p in pts {
            let found = self.locate_vertex(p, &mut hint, &mut v, &mut kind);
            last_hint = hint;
            if !found {
                let nv = self.vertex_count;
                if nv > 0xfff {
                    return;
                }
                self.vertex_count = nv + 1;
                self.vertices[nv as usize] = p;
                if hint == 0 {
                    return;
                }
                self.add_split(hint, nv, p, kind);
            }
        }
        if n <= 1 {
            return;
        }
        let mut prev_tri = last_hint;
        let mut prev_v = 0;
        if !self.locate_vertex(pts[n - 1], &mut prev_tri, &mut prev_v, &mut kind) {
            return;
        }
        let mut failed = false;
        for &p in pts {
            let mut vi = 0;
            let mut ki = 0;
            if !self.locate_vertex(p, &mut hint, &mut vi, &mut ki) {
                return;
            }
            if !self.insert_segment(prev_v, prev_tri, vi, hint) {
                failed = true;
            }
            prev_v = vi;
            prev_tri = hint;
        }
        if n > 2 && region != 0xff {
            let mut prev = n - 1;
            for i in 0..n {
                if !failed {
                    self.mark_segment(pts[prev], 0, pts[i], 0, region, 0xff, 0);
                } else {
                    let t = self.segment_side(pts[prev], pts[i]);
                    if t != 0 && self.region(t) != region {
                        self.set_region_byte(t, region);
                    }
                }
                prev = i;
            }
        }
    }

    /// `0xa786f0(mesh, &a, hint a, &b, hint b, region, _, mode)`: gives the region (by [`Self::set_region`]) to the
    /// triangles on the left of the constrained chain a-b.
    #[allow(clippy::too_many_arguments)]
    fn mark_segment(&mut self, a: u32, hint_a: u32, b: u32, hint_b: u32, region: u8, p7: u8, mode: i32) {
        let (mut a, mut hint_a, mut b, mut hint_b) = (a, hint_a, b, hint_b);
        let mut vb = 0;
        let mut kind = 0;
        let mut found = self.locate_vertex(b, &mut hint_b, &mut vb, &mut kind);
        loop {
            if !found || self.fault.is_some() {
                return;
            }
            let mut va = 0;
            if !self.locate_vertex(a, &mut hint_a, &mut va, &mut kind) || va == vb {
                return;
            }
            self.walk_vertex(&mut hint_a, &mut kind, b);
            if self.fault.is_some() {
                return;
            }
            let t = hint_a;
            let k1 = next3(kind);
            let c1 = self.corner(t, k1);
            let c2 = self.corner(t, next3(k1));
            if c1 == vb {
                self.set_region(t, region, p7, mode);
                return;
            }
            if c2 == vb {
                self.set_region(self.neighbour(t, k1), region, p7, mode);
                return;
            }
            let pb = self.vertex(vb);
            let pa = self.vertex(va);
            let collinear = |p: u32| {
                (vy(p) - vy(pb)).wrapping_mul(vx(pa) - vx(pb)) == (vx(p) - vx(pb)).wrapping_mul(vy(pa) - vy(pb))
            };
            if collinear(self.vertex(c1)) {
                self.set_region(t, region, p7, mode);
                a = self.vertex(c1);
            } else if collinear(self.vertex(c2)) {
                self.set_region(self.neighbour(t, k1), region, p7, mode);
                a = self.vertex(c2);
            } else {
                let mut h = t;
                let m = midpoint(pa, pb);
                let mut vm = 0;
                let mut km = 0;
                if !self.locate_vertex(m, &mut h, &mut vm, &mut km) {
                    return;
                }
                if vm != va {
                    self.mark_segment(self.vertex(va), t, self.vertex(vm), h, region, p7, mode);
                }
                if vm == vb {
                    return;
                }
                hint_a = h;
                a = self.vertex(vm);
            }
            b = self.vertex(vb);
            found = self.locate_vertex(b, &mut hint_b, &mut vb, &mut kind);
        }
    }

    /// `0xa78a50(mesh, &a, &b)`: the triangle on the left of the edge a-b.
    fn segment_side(&mut self, a: u32, b: u32) -> u32 {
        let mut tb = 0;
        let mut vb = 0;
        let mut kind = 0;
        if !self.locate_vertex(b, &mut tb, &mut vb, &mut kind) {
            return 0;
        }
        let mut t = 0;
        let mut va = 0;
        if !self.locate_vertex(a, &mut t, &mut va, &mut kind) {
            return 0;
        }
        self.walk_vertex(&mut t, &mut kind, b);
        if self.fault.is_some() {
            return 0;
        }
        let k1 = next3(kind);
        let c1 = self.corner(t, k1);
        let c2 = self.corner(t, next3(k1));
        if c1 == vb {
            return t;
        }
        if c2 == vb {
            return self.neighbour(t, k1);
        }
        let m = self.vertex(va);
        let pb = self.vertex(vb);
        let collinear = |p: u32| {
            (vy(p) - vy(pb)).wrapping_mul(vx(m) - vx(pb)) == (vx(p) - vx(pb)).wrapping_mul(vy(m) - vy(pb))
        };
        if collinear(self.vertex(c1)) {
            return t;
        }
        if collinear(self.vertex(c2)) {
            return self.neighbour(t, k1);
        }
        let mid = midpoint(m, pb);
        let mut x = 0;
        let mut y = 0;
        if self.locate_vertex(mid, &mut t, &mut x, &mut y) {
            // The engine loops back with the same registers and never leaves (0xa78c5e -> 0xa78b40).
            self.fault = Some("0xa78a50: midpoint is a vertex, the engine loop does not end");
        }
        0
    }

    // ---- regions ------------------------------------------------------------------------------------------------

    /// `0xa78630(mesh, t, region, _, mode)`: mode 0 sets the region and floods it over unconstrained edges
    /// (0xa79210); mode 1 marks a temporary region (0xa79360), mode 2 restores it (0xa792c0).
    pub fn set_region(&mut self, t: u32, region: u8, _p4: u8, mode: i32) {
        if t == 0 || self.region(t) == region {
            return;
        }
        match mode {
            0 => {
                self.set_region_byte(t, region);
                self.flood(t);
            }
            1 if region != 0 => self.flood_mark(t, region),
            2 if region != 0 => self.flood_restore(t),
            _ => {}
        }
    }

    /// `0xa79210(t, triangles)`: the region of `t` spreads over unconstrained edges to triangles that differ
    /// (triangle 0 included when a border edge is unconstrained). The engine recurses; the set reached does not
    /// depend on the order, so an explicit stack is used.
    pub(crate) fn flood(&mut self, t: u32) {
        let value = self.region(t);
        let mut stack = vec![t];
        while let Some(cur) = stack.pop() {
            for k in 0..3 {
                let w = self.word(cur, k);
                let n = w >> 16;
                if w & 0x8000 == 0 && self.region(n) != value {
                    self.set_region_byte(n, value);
                    stack.push(n);
                }
            }
        }
    }

    /// `0xa79360`: byte `+0xd` keeps the region, `+0xc` takes `region`, `+0xe` = 1; spreads to unmarked triangles.
    fn flood_mark(&mut self, t: u32, region: u8) {
        let mut stack = vec![t];
        while let Some(cur) = stack.pop() {
            if self.byte_e(cur) != 0 {
                continue;
            }
            let w3 = self.word(cur, 3);
            *self.word_mut(cur, 3) = (w3 & 0xff000000) | (1 << 16) | ((w3 & 0xff) << 8) | region as u32;
            for k in 0..3 {
                let w = self.word(cur, k);
                if w & 0x8000 == 0 && self.byte_e(w >> 16) == 0 {
                    stack.push(w >> 16);
                }
            }
        }
    }

    /// `0xa792c0`: undoes [`Self::flood_mark`] (`+0xc` = `+0xd`, `+0xd` = `+0xe` = 0).
    fn flood_restore(&mut self, t: u32) {
        let mut stack = vec![t];
        while let Some(cur) = stack.pop() {
            if self.byte_e(cur) == 0 {
                continue;
            }
            let w3 = self.word(cur, 3);
            *self.word_mut(cur, 3) = (w3 & 0xff000000) | self.byte_d(cur) as u32;
            for k in 0..3 {
                let w = self.word(cur, k);
                if w & 0x8000 == 0 && self.byte_e(w >> 16) != 0 {
                    stack.push(w >> 16);
                }
            }
        }
    }

    /// `0xa74070(list, mesh, bitset, center, r2)`: triangles reached from the one at `center` over neighbours whose
    /// apex (corner opposite the shared edge) lies within squared distance `r2` (vertex units), breadth first.
    fn triangles_in_radius(&mut self, center: u32, r2: u32) -> Vec<u32> {
        let mut t = 0;
        let mut v = 0;
        let mut k = 0;
        self.locate_vertex(center, &mut t, &mut v, &mut k);
        if t == 0 {
            return Vec::new();
        }
        let mut seen = vec![false; 0x10000];
        seen[t as usize] = true;
        let mut list = vec![t];
        let mut i = 0;
        let (cx, cy) = (vx(center), vy(center));
        while i < list.len() {
            let cur = list[i];
            i += 1;
            for k in 0..3 {
                let nb = self.neighbour(cur, k);
                if nb == 0 || seen[nb as usize] {
                    continue;
                }
                let apex = if self.neighbour(nb, 2) == cur {
                    self.word(nb, 2)
                } else if self.neighbour(nb, 1) == cur {
                    self.word(nb, 1)
                } else {
                    self.word(nb, 0)
                };
                let p = self.vertex(apex & 0x7fff);
                let (dx, dy) = (vx(p) - cx, vy(p) - cy);
                if (dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx))) as u32 <= r2 {
                    seen[nb as usize] = true;
                    list.push(nb);
                }
            }
        }
        list
    }

    /// `0xa84630(shape, &pos, points, &point)`: region of the shape at a point (1/4096 cell): crossing count over
    /// the segments grouped by region, 0xff when outside the radius or outside every group.
    fn classify(shape: &NavShape, pos: (i32, i32), pts: &[u32], p: (i32, i32)) -> u8 {
        if shape.points.len() < 3 {
            return 0xff;
        }
        let dx = p.0.wrapping_sub(pos.0) as i64;
        let dy = p.1.wrapping_sub(pos.1) as i64;
        let r = shape.radius as i64;
        if (dx * dx + dy * dy) as u64 >= (r * r) as u64 {
            return 0xff;
        }
        let mut count = 0u32;
        let mut cur = 0u8;
        for s in &shape.segments {
            let r = s.region();
            if r != cur {
                if count & 1 != 0 {
                    return cur;
                }
                cur = r;
            }
            let a = pts.get(s.to as usize).copied().unwrap_or(0);
            let b = pts.get(s.from as usize).copied().unwrap_or(0);
            let ax = (vx(a) * 0x100).wrapping_sub(p.0) as i64;
            let ay = (vy(a) * 0x100).wrapping_sub(p.1) as i64;
            let bx = (vx(b) * 0x100).wrapping_sub(p.0) as i64;
            let by = (vy(b) * 0x100).wrapping_sub(p.1) as i64;
            let c = by * ax - bx * ay;
            if by > 0 {
                if ay <= 0 && c > 0 {
                    count += 1;
                }
            } else if ay > 0 && c < 0 {
                count += 1;
            }
        }
        if count & 1 != 0 { cur } else { 0xff }
    }

    /// `0xa7b2a0(mesh, shape, &pos, points)`: regions of a static footprint, triangle by triangle (centroid with
    /// weights 0x56 / 0x55 / 0x55), region 2 kept only for shapes of kind 2.
    fn footprint_regions(&mut self, shape: &NavShape, pos: (i32, i32), pts: &[u32]) {
        let center = ((((pos.1 >> 8) + 1) as u32 & 0xffe) << 12) | (((pos.0 >> 8) + 1) as u32 & 0xffe);
        let r = shape.radius.wrapping_add(0x100) >> 8;
        let list = self.triangles_in_radius(center, r.wrapping_mul(r) as u32);
        for t in list {
            let w0 = self.vertex(self.corner(t, 0));
            let w1 = self.vertex(self.corner(t, 1));
            let w2 = self.vertex(self.corner(t, 2));
            let cx = (vx(w2) + vx(w1) + vx(w0)).wrapping_mul(0x55) + vx(w0);
            let cy = (vy(w2) + vy(w1) + vy(w0)).wrapping_mul(0x55) + vy(w0);
            let mut c = Self::classify(shape, pos, pts, (cx, cy));
            if c != 0xff {
                if shape.kind != 2 && c == 2 {
                    c = 0;
                }
                if c != self.region(t) {
                    self.set_region_byte(t, c);
                }
            }
        }
    }

    // ---- footprints ---------------------------------------------------------------------------------------------

    /// `0xa7add0(mesh, shape, &pos, flags)`: static footprint (terrain doodads): rotation `(flags >> 12) & 7`,
    /// position rounded to 2 cells' 1/256, points, constrained segments, then the regions.
    pub fn insert_static_footprint(&mut self, shape: &NavShape, pos: (i32, i32), flags: i32) {
        let n = shape.points.len();
        if n == 0 {
            return;
        }
        let px = (pos.0 as u32).wrapping_add(0x100) & 0xfffffe00;
        let py = (pos.1 as u32).wrapping_add(0x100) & 0xfffffe00;
        let q = |v: u32| -> u32 { (((v as i32) >> 8) + 1) as u32 & 0xffe };
        let mut pts = [0u32; 0x60];
        let mut tri_of = [0u32; 0x60];
        let mut vtx_of = [0u32; 0x60];
        let mut hint = 0u32;
        let mut vout = 0u32;
        for (i, &(sx, sy)) in shape.points.iter().enumerate() {
            let (sx, sy) = (sx as u32, sy as u32);
            let (x, y) = match (flags >> 12) & 7 {
                1 | 2 => (q(px.wrapping_sub(sy)), q(sx.wrapping_add(py))),
                3 | 4 => (q(px.wrapping_sub(sx)), q(py.wrapping_sub(sy))),
                5 | 6 => (q(sy.wrapping_add(px)), q(py.wrapping_sub(sx))),
                _ => (q(sx.wrapping_add(px)), q(sy.wrapping_add(py))),
            };
            pts[i] = (y << 12) | x;
            if !self.insert_point(pts[i], &mut hint, &mut vout) {
                return;
            }
            tri_of[i] = hint;
            vtx_of[i] = vout;
        }
        let mut ok = true;
        for s in &shape.segments {
            let (f, t) = (s.from as usize, s.to as usize);
            if f >= 0x60 || t >= 0x60 {
                self.fault = Some("0xa7add0: segment index past the 0x60 point arrays");
                return;
            }
            if vtx_of[f] != vtx_of[t] && !self.insert_segment(vtx_of[f], tri_of[f], vtx_of[t], tri_of[t]) {
                ok = false;
            }
        }
        if !shape.segments.is_empty() && !ok {
            return;
        }
        self.footprint_regions(shape, (px as i32, py as i32), &pts);
    }

    /// `0xa7bab0(mesh, shape, &pos, code)`: dynamic footprint (units): points, constrained segments, then each
    /// segment's region (1 skipped, 2 replaced by `code`) marked along it.
    pub fn insert_dynamic_footprint(&mut self, shape: &NavShape, pos: (i32, i32), code: u8) {
        if shape.points.is_empty() || shape.segments.is_empty() || shape.segments[0].word == 1 {
            return;
        }
        let mut pts = [0u32; 0x60];
        let mut tri_of = [0u32; 0x60];
        let mut vtx_of = [0u32; 0x60];
        let mut hint = 0u32;
        let mut vout = 0u32;
        for (i, &(sx, sy)) in shape.points.iter().enumerate() {
            let x = ((sx.wrapping_add(pos.0) >> 8) + 1) as u32 & 0xffe;
            let y = ((sy.wrapping_add(pos.1) >> 8) + 1) as u32 & 0xffe;
            pts[i] = (y << 12) | x;
            if !self.insert_point(pts[i], &mut hint, &mut vout) {
                return;
            }
            tri_of[i] = hint;
            vtx_of[i] = vout;
        }
        let mut ok = true;
        for s in &shape.segments {
            let (f, t) = (s.from as usize, s.to as usize);
            if f >= 0x60 || t >= 0x60 {
                self.fault = Some("0xa7bab0: segment index past the 0x60 point arrays");
                return;
            }
            if vtx_of[f] != vtx_of[t] && !self.insert_segment(vtx_of[f], tri_of[f], vtx_of[t], tri_of[t]) {
                ok = false;
            }
        }
        if !ok {
            return;
        }
        for s in &shape.segments {
            let r = s.region();
            if r == 1 {
                continue;
            }
            let r = if r == 2 { code } else { r };
            let (f, t) = (s.from as usize, s.to as usize);
            self.mark_segment(pts[f], tri_of[f], pts[t], tri_of[t], r, 0xff, 0);
        }
    }

    /// `0xa82c90(mesh, shape, &pos)`: removes a dynamic footprint (units, `0x9976a0` -> `0xb66170` -> `0xa82f80`).
    /// Nothing without points or segments, or when the first segment word is 1. Each point is snapped as in
    /// [`Self::insert_dynamic_footprint`] and located (`0xa838c0`, one running triangle hint); a point that is
    /// not found ends the removal. Every segment whose word is not 1 gives region 1 back along its chain
    /// (`0xa786f0(mesh, &a, hint a, &b, hint b, 1, 0xff, 0)`). The constrained edges and vertices stay.
    pub fn remove_dynamic_footprint(&mut self, shape: &NavShape, pos: (i32, i32)) {
        if shape.points.is_empty() || shape.segments.is_empty() || shape.segments[0].word == 1 {
            return;
        }
        let mut pts = [0u32; 0x60];
        let mut tri_of = [0u32; 0x60];
        let mut hint = 0u32;
        for (i, &(sx, sy)) in shape.points.iter().enumerate().take(0x60) {
            let x = ((sx.wrapping_add(pos.0) >> 8) + 1) as u32 & 0xffe;
            let y = ((sy.wrapping_add(pos.1) >> 8) + 1) as u32 & 0xffe;
            pts[i] = (y << 12) | x;
            let (mut vertex, mut kind) = (0u32, 0u32);
            if !self.locate_vertex(pts[i], &mut hint, &mut vertex, &mut kind) {
                return;
            }
            tri_of[i] = hint;
        }
        for s in &shape.segments {
            if s.word == 1 {
                continue;
            }
            let (f, t) = (s.from as usize, s.to as usize);
            if f >= 0x60 || t >= 0x60 {
                self.fault = Some("0xa82c90: segment index past the 0x60 point arrays");
                return;
            }
            self.mark_segment(pts[f], tri_of[f], pts[t], tri_of[t], 1, 0xff, 0);
        }
    }

    // ---- serialisation of the live part (header, vertices, triangles, grid) as the engine lays it out -----------

    /// Bytes of the live part: 16-byte header, `vertex_count` vertices, `triangle_count` triangles, the grid.
    pub fn live_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for v in [self.shift_x, self.shift_y, self.vertex_count, self.triangle_count] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in &self.vertices[..(self.vertex_count as usize).min(MAX_VERTICES)] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for w in &self.triangles[..(self.triangle_count as usize).min(MAX_TRIANGLES) * 4] {
            out.extend_from_slice(&w.to_le_bytes());
        }
        for g in &self.grid {
            out.extend_from_slice(&g.to_le_bytes());
        }
        out
    }

    /// Overwrites the live part from [`Self::live_bytes`] layout (the rest of the arrays is kept).
    pub fn load_live_bytes(&mut self, raw: &[u8]) -> bool {
        let rd = |off: usize| -> Option<u32> {
            raw.get(off..off + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        let (Some(sx), Some(sy), Some(nv), Some(nt)) = (rd(0), rd(4), rd(8), rd(12)) else {
            return false;
        };
        if nv as usize > MAX_VERTICES || nt as usize > MAX_TRIANGLES {
            return false;
        }
        let need = 16 + 4 * nv as usize + 16 * nt as usize + 0x400;
        if raw.len() != need {
            return false;
        }
        self.shift_x = sx;
        self.shift_y = sy;
        self.vertex_count = nv;
        self.triangle_count = nt;
        let mut off = 16;
        for i in 0..nv as usize {
            self.vertices[i] = rd(off).unwrap();
            off += 4;
        }
        for i in 0..nt as usize * 4 {
            self.triangles[i] = rd(off).unwrap();
            off += 4;
        }
        for i in 0..256 {
            self.grid[i] = rd(off).unwrap();
            off += 4;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn next3_matches_the_engine_idiom() {
        assert_eq!([next3(0), next3(1), next3(2), next3(3)], [1, 2, 0, 0]);
    }

    #[test]
    fn reset_builds_two_triangles() {
        let mut m = NavMesh::new();
        m.vertices[0] = 0xab00_0000;
        m.reset(0x7c0, 0x680);
        assert_eq!((m.vertex_count, m.triangle_count), (4, 3));
        assert_eq!(m.vertices[0], 0xab00_8008);
        assert_eq!(m.vertices[3], ((0x680 - 8) << 12) | (0x7c0 - 8));
        assert_eq!((m.shift_x, m.shift_y), (7, 7));
        assert_eq!(m.locate(0x100 * 0x10, 0x100 * 0x10, 1), 1);
    }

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
        fn blob(&mut self) -> &'a [u8] {
            let n = self.u32() as usize;
            self.take(n)
        }
    }

    fn first_difference(a: &[u8], b: &[u8]) -> String {
        if a.len() != b.len() {
            return format!("length {} vs {} (header {:02x?} vs {:02x?})", a.len(), b.len(), &a[..16], &b[..16]);
        }
        let i = (0..a.len()).find(|&i| a[i] != b[i]).unwrap();
        let nv = u32::from_le_bytes(a[8..12].try_into().unwrap()) as usize;
        let place = if i < 16 {
            "header".to_string()
        } else if i < 16 + 4 * nv {
            format!("vertex {}", (i - 16) / 4)
        } else if i < a.len() - 0x400 {
            let t = (i - 16 - 4 * nv) / 16;
            format!("triangle {} byte {:#x}", t, (i - 16 - 4 * nv) % 16)
        } else {
            format!("grid {}", (i - (a.len() - 0x400)) / 4)
        };
        let count = (0..a.len()).filter(|&i| a[i] != b[i]).count();
        format!("{place}: ours {:#04x} engine {:#04x} ({count} bytes differ)", a[i], b[i])
    }

    /// Replays every recorded top-level mesh operation of the replay_join map build (snapshot_host.py
    /// `--navmesh-vectors`, converted by `navvec.py` into `.codex-local/sim-host/nav/vectors.bin`): the state before
    /// is loaded, the port runs, the result must equal the engine's bytes after.
    #[test]
    fn engine_vectors_replay_bit_exact() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/sim-host/nav/vectors.bin");
        let Ok(data) = std::fs::read(path) else {
            eprintln!("skipped: {path} is missing");
            return;
        };
        let mut r = Reader { data: &data, pos: 0 };
        let mut meshes: HashMap<u64, (NavMesh, Vec<u8>)> = HashMap::new();
        let mut done: HashMap<u32, (usize, usize, usize)> = HashMap::new();
        let mut first_failures = Vec::new();
        while r.pos < data.len() {
            assert_eq!(r.u32(), 0x504F_564E);
            let rva = r.u32();
            let nargs = r.u32() as usize;
            let args: Vec<u64> = (0..nargs).map(|_| r.u64()).collect();
            let nblobs = r.u32() as usize;
            let blobs: Vec<&[u8]> = (0..nblobs).map(|_| r.blob()).collect();
            let entry = meshes.entry(args[0]).or_insert_with(|| (NavMesh::new(), Vec::new()));
            let before = if r.take(1)[0] == 1 { r.blob().to_vec() } else { entry.1.clone() };
            let after = if r.take(1)[0] == 1 { r.blob().to_vec() } else { before.clone() };
            let result = r.u64();
            let mesh = &mut entry.0;
            assert!(mesh.load_live_bytes(&before), "before state of {rva:#x} does not load");
            mesh.fault = None;
            let i32_pair = |b: &[u8]| -> (i32, i32) {
                (i32::from_le_bytes(b[0..4].try_into().unwrap()), i32::from_le_bytes(b[4..8].try_into().unwrap()))
            };
            let mut got_result = 0u64;
            match rva {
                0xa84220 => mesh.reset(args[1] as u32, args[2] as u32),
                0xa7b690 => {
                    let pts: Vec<u32> =
                        blobs[0].chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
                    mesh.insert_polyline(&pts, args[3] as u8);
                }
                0xa7add0 => {
                    let shape = NavShape::from_bytes(blobs[0]).expect("shape");
                    mesh.insert_static_footprint(&shape, i32_pair(blobs[1]), args[3] as u32 as i32);
                }
                0xa7bab0 => {
                    let shape = NavShape::from_bytes(blobs[0]).expect("shape");
                    mesh.insert_dynamic_footprint(&shape, i32_pair(blobs[1]), args[3] as u8);
                }
                0xa7d080 => {
                    let (x, y) = i32_pair(blobs[0]);
                    got_result = mesh.locate(x, y, args[2] as u32) as u64;
                }
                other => panic!("unexpected op {other:#x}"),
            }
            let ours = mesh.live_bytes();
            let result_ok = rva != 0xa7d080 || got_result == (result & 0xffff_ffff);
            let stat = done.entry(rva).or_default();
            stat.0 += 1;
            if after != before {
                stat.2 += 1;
            }
            if ours != after || !result_ok || mesh.fault.is_some() {
                stat.1 += 1;
                if first_failures.len() < 12 {
                    let what = if ours != after {
                        first_difference(&ours, &after)
                    } else if !result_ok {
                        format!("result {got_result:#x} engine {result:#x}")
                    } else {
                        format!("fault {:?}", mesh.fault)
                    };
                    first_failures.push(format!("op {:#x} #{} args {:x?}: {what}", rva, stat.0, &args[1..]));
                }
                // Continue from the engine's state.
                mesh.load_live_bytes(&after);
            }
            entry.1 = after;
        }
        let mut summary: Vec<_> = done.into_iter().collect();
        summary.sort();
        for (rva, (n, bad, changed)) in &summary {
            eprintln!("{rva:#x}: {n} calls ({changed} change the mesh), {bad} differ");
        }
        for f in &first_failures {
            eprintln!("{f}");
        }
        assert!(first_failures.is_empty(), "{} operations differ", summary.iter().map(|s| s.1 .1).sum::<usize>());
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
