//! [NavMesh wave, 2026-12-08] Terrain builder of the engine navigation mesh (Base98785), ported from the engine code
//! (image `big_98785_04`, RVA = file offset) and checked against calls recorded in the snapshot host
//! (`--navmesh-grids`, `.codex-local/sim-host/navb/grids.bin`).
//!
//! `0xb63bc0` fills a quarter grid from the map (cliff levels, ramps, heights, pathing flags) and `0x20361b0` turns
//! it into the mesh: every subcell (8 vertex units = 1/2 cell) is split by its two diagonals into four quarter
//! triangles, byte k of the cell's u32 is the region of quarter k (0 bottom, 1 left, 2 top, 3 right, by the edges
//! the sweeps compare), and every run of differing neighbours becomes a constrained polyline.

use crate::navmesh::{NavMesh, NavShape};

/// Side of the quarter grid in subcells.
pub const GRID_SIDE: usize = 0x200;

/// The grid `0x20361b0` reads: `int bounds[4]` (x0, y0, x1, y1 in subcells) then 512 x 512 u32 cells, row-major.
pub struct QuarterGrid {
    pub bounds: [i32; 4],
    pub cells: Vec<u32>,
}

impl QuarterGrid {
    pub fn new() -> Self {
        Self { bounds: [0; 4], cells: vec![0; GRID_SIDE * GRID_SIDE] }
    }

    /// From the engine bytes: 0x10 bytes of bounds, then 0x100000 bytes of cells.
    pub fn from_bytes(raw: &[u8]) -> Option<Self> {
        if raw.len() < 0x10 + 4 * GRID_SIDE * GRID_SIDE {
            return None;
        }
        let rd = |off: usize| u32::from_le_bytes([raw[off], raw[off + 1], raw[off + 2], raw[off + 3]]);
        let bounds = [rd(0) as i32, rd(4) as i32, rd(8) as i32, rd(12) as i32];
        let cells = (0..GRID_SIDE * GRID_SIDE).map(|i| rd(0x10 + 4 * i)).collect();
        Some(Self { bounds, cells })
    }

    #[inline]
    fn cell(&self, x: usize, y: usize) -> u32 {
        self.cells[y * GRID_SIDE + x]
    }

    #[inline]
    fn quarter(&self, x: usize, y: usize, k: u32) -> u8 {
        (self.cell(x, y) >> (8 * k)) as u8
    }
}

impl Default for QuarterGrid {
    fn default() -> Self {
        Self::new()
    }
}

/// Point of a constrained polyline: x and y in vertex units (1/16 cell), packed as the engine packs them.
#[inline]
fn pt(x: u32, y: u32) -> u32 {
    (x & 0xfff) | ((y << 12) & 0xfff000)
}

/// Run state of a diagonal sweep: start (x, y) in half-subcells (4 vertex units), `None` when no run is open
/// (the engine keeps -1 in the x register).
type Run = Option<(u32, u32)>;

/// Closes the run at `end` (vertex units): the engine packs the start as `x * 4 & 0xfff | y << 14 & 0xfff000`.
fn close(mesh: &mut NavMesh, run: &mut Run, end: u32) {
    if let Some((sx, sy)) = run.take() {
        mesh.insert_polyline(&[pt(sx.wrapping_mul(4), sy.wrapping_mul(4)), end], 0xff);
    }
}

/// `0x20361b0(grid, mesh)`: resets the mesh to the grid size, constrains the borders between differing quarters,
/// then gives every unset triangle the region of the quarter holding its centroid and floods it. Returns 1.
pub fn triangulate_quarter_grid(grid: &QuarterGrid, mesh: &mut NavMesh) -> u32 {
    let w = grid.bounds[2].wrapping_sub(grid.bounds[0]);
    let h = grid.bounds[3].wrapping_sub(grid.bounds[1]);
    mesh.reset(w.wrapping_mul(8) as u32, h.wrapping_mul(8) as u32);
    if mesh.region(1) != 0xff {
        mesh.set_region_byte(1, 0xff);
        mesh.flood(1);
    }
    let w1 = w as i64 - 1;
    let h1 = h as i64 - 1;

    // Horizontal borders: quarter 2 of (x, y - 1) against quarter 0 of (x, y); rows 1..h-1, columns 1..w-2.
    for y in 1..=h1.max(0) as u32 {
        if w1 <= 1 {
            continue;
        }
        let (mut start, mut end) = (0u32, 0u32);
        for x in 1..=(w1 - 1) as u32 {
            if grid.quarter(x as usize, y as usize - 1, 2) != grid.quarter(x as usize, y as usize, 0) {
                if start == end {
                    start = x;
                }
                end = x + 1;
            } else {
                if start != end {
                    mesh.insert_polyline(&[pt(start * 8, y * 8), pt(end * 8, y * 8)], 0xff);
                }
                start = end;
            }
        }
        if start != end {
            mesh.insert_polyline(&[pt(start * 8, y * 8), pt(end * 8, y * 8)], 0xff);
        }
    }

    // Vertical borders: quarter 3 of (x - 1, y) against quarter 1 of (x, y); columns 1..w-1, rows 1..h-2.
    for x in 1..=w1.max(0) as u32 {
        if h1 <= 1 {
            continue;
        }
        let (mut start, mut end) = (0u32, 0u32);
        for y in 1..=(h1 - 1) as u32 {
            if grid.quarter(x as usize - 1, y as usize, 3) != grid.quarter(x as usize, y as usize, 1) {
                if start == end {
                    start = y;
                }
                end = y + 1;
            } else {
                if start != end {
                    mesh.insert_polyline(&[pt(x * 8, start * 8), pt(x * 8, end * 8)], 0xff);
                }
                start = end;
            }
        }
        if start != end {
            mesh.insert_polyline(&[pt(x * 8, start * 8), pt(x * 8, end * 8)], 0xff);
        }
    }

    // Main diagonals (x and y growing) over the whole 512 x 512 grid, wrapping as the engine walks them:
    // quarters 0/1 meet on the lower-left half diagonal, 2/3 on the upper-right one.
    let side = GRID_SIDE as i32;
    let (mut x, mut y) = (0i32, 0i32);
    let mut run: Run = None;
    loop {
        loop {
            let (ux, uy) = (x as u32, y as u32);
            let c = grid.cell(x as usize, y as usize);
            let q = c.to_le_bytes();
            if q[0] != q[1] {
                run.get_or_insert((2 * ux, 2 * uy));
            } else {
                close(mesh, &mut run, pt(ux * 8, uy * 8));
            }
            if q[2] != q[3] {
                run.get_or_insert((2 * ux + 1, 2 * uy + 1));
            } else {
                close(mesh, &mut run, pt(ux * 8 + 4, uy * 8 + 4));
            }
            x += 1;
            y += 1;
            if !(x < side && y < side) {
                break;
            }
        }
        close(mesh, &mut run, pt(x as u32 * 8, y as u32 * 8));
        if x >= side {
            x -= side;
            y += 1;
        }
        if y >= side {
            y -= side;
        }
        if x == 0 && y == 0 {
            break;
        }
    }

    // Anti-diagonals (x growing, y falling): quarters 1/2 meet on the upper-left half, 0/3 on the lower-right one.
    let (mut x, mut y) = (0i32, 1i32);
    let mut run: Run = None;
    loop {
        let (mut lx, mut ly);
        loop {
            lx = x;
            ly = y;
            let (ux, uy) = (x as u32, y as u32);
            let q = grid.cell(x as usize, y as usize).to_le_bytes();
            if q[1] != q[2] {
                run.get_or_insert((2 * ux, 2 * uy + 2));
            } else {
                close(mesh, &mut run, pt(ux * 8, (uy + 1) * 8));
            }
            if q[0] != q[3] {
                run.get_or_insert((2 * ux + 1, 2 * uy + 1));
            } else {
                close(mesh, &mut run, pt(ux * 8 + 4, uy * 8 + 4));
            }
            x += 1;
            y -= 1;
            if !(x < side && y >= 0) {
                break;
            }
        }
        close(mesh, &mut run, pt((lx as u32 + 1) * 8, ly as u32 * 8));
        if x >= side {
            x = lx - (side - 1);
            y = ly;
        }
        if y < 0 {
            y += side;
        }
        if x == 0 && y == 1 {
            break;
        }
    }

    // Regions of the triangles still unset: the quarter under the centroid (subcell = 8 vertex units, fixed point
    // 20 bits), then the flood over unconstrained edges.
    let count = mesh.triangle_count;
    for t in 1..count {
        if mesh.region(t) != 0xff {
            continue;
        }
        let (mut sx, mut sy) = (0u32, 0u32);
        for k in 0..3 {
            let v = mesh.vertex(mesh.corner(t, k));
            sx += v & 0xfff;
            sy += (v >> 12) & 0xfff;
        }
        let cx = (sx << 17) / 3;
        let cy = (sy << 17) / 3;
        let (fx, fy) = (cx & 0xfffff, cy & 0xfffff);
        let q = grid.cell((cx >> 20) as usize, (cy >> 20) as usize).to_le_bytes();
        let r = if fx > fy {
            if fx > 0x100000 - fy { q[3] } else { q[0] }
        } else if fx > 0x100000 - fy {
            q[2]
        } else {
            q[1]
        };
        if r != 0xff {
            mesh.set_region_byte(t, r);
            mesh.flood(t);
        }
    }
    1
}

// ---- map sources ----------------------------------------------------------------------------------------------

/// Side of the engine's per-vertex terrain arrays (`[image+0x3de0590]`, stride 0x101).
const LEVEL_STRIDE: usize = 0x101;

/// Cliff level per terrain vertex as the engine keeps it at `[image+0x3de0590] + 0xa1464`: bounds (x0, y0, x1, y1),
/// then 0x101 x 0x101 bytes.
pub struct CliffLevels {
    pub bounds: [i32; 4],
    pub levels: Vec<u8>,
}

impl CliffLevels {
    /// `0x9a53b0`, the cliff part: the vertex grid is the map size + 1 (re-centred when over 0x101), every byte
    /// starts at 1, then the map file `t3SyncHeightMap` (u32 magic, u32 version, 56 more header bytes, then per
    /// vertex a u16 height and, from version 101, a u16 whose low byte is the cliff level) overwrites it. A short
    /// file reads zeroes, as the engine's stream does; `None` (no file) keeps the ones.
    pub fn from_height_map(raw: Option<&[u8]>, map_w: i32, map_h: i32) -> Self {
        let (nx, ny) = (map_w + 1, map_h + 1);
        let mut bounds = [0, 0, nx, ny];
        if nx as u32 > 0x101 {
            bounds[0] = nx / 2 - 0x80;
            bounds[2] = nx / 2 + 0x81;
        }
        if ny as u32 > 0x101 {
            bounds[1] = ny / 2 - 0x80;
            bounds[3] = ny / 2 + 0x81;
        }
        let mut levels = vec![0u8; LEVEL_STRIDE * LEVEL_STRIDE];
        let (cols, rows) = ((bounds[2] - bounds[0]).max(0) as usize, (bounds[3] - bounds[1]).max(0) as usize);
        for r in 0..rows {
            for c in 0..cols.max(1) {
                levels[r * LEVEL_STRIDE + c] = 1;
            }
        }
        if let Some(raw) = raw {
            let u16_at = |off: usize| raw.get(off..off + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
            let version = raw.get(4..8).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0);
            let mut pos = 64usize;
            for r in 0..rows {
                for c in 0..cols {
                    // height (u16), not needed by the builder's cliff pass
                    pos += 2;
                    if version > 100 {
                        let v = u16_at(pos).unwrap_or(0);
                        pos += 2;
                        levels[r * LEVEL_STRIDE + c] = v as u8;
                    }
                }
            }
        }
        Self { bounds, levels }
    }

    /// `0xb66300(reader, x, y)`: the level at a vertex, x and y clamped to the array.
    pub fn level(&self, x: i32, y: i32) -> u8 {
        let x = x.min(self.bounds[2] - self.bounds[0] - 1).max(0);
        let y = y.min(self.bounds[3] - self.bounds[1] - 1).max(0);
        self.levels[y as usize * LEVEL_STRIDE + x as usize]
    }
}

/// Layer names of the cell attribute set, in the engine's order (`image+0x2fac360`, 16 bytes per entry: pointer,
/// length): file `CellAttribute_<name>` of the map.
pub const CELL_ATTRIBUTE_LAYERS: [&str; 14] =
    ["Pnp", "Pgr", "Pnb", "Pde", "Pcl", "Cpl", "Cda", "Vbl", "Vsh", "Vur", "U1", "U2", "U3", "U4"];

/// One bit array of the cell attribute set (`{ u32 bytes?, u32 _, u32 bits, data }` in the engine).
pub struct AttributeLayer {
    pub bits: u32,
    pub data: Vec<u8>,
}

/// The cell attribute set (`0x2034cb0` object, `0x20351b0` load): `w` x `h` cells, 8 bits a cell, 14 layers.
pub struct CellAttributes {
    pub w: i32,
    pub h: i32,
    pub layers: Vec<Option<AttributeLayer>>,
}

impl CellAttributes {
    /// `0x20351b0`: layer k from its file (u32 bit count, then the bytes), grown to `w * h * 8` bits when shorter.
    pub fn load(w: i32, h: i32, files: &[Option<&[u8]>]) -> Self {
        let mut layers = Vec::with_capacity(14);
        for k in 0..14 {
            let layer = files.get(k).copied().flatten().map(|raw| {
                let bits = raw.get(0..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0);
                let mut bits = bits;
                let mut data = raw.get(4..).unwrap_or(&[]).to_vec();
                data.resize((bits as usize + 7) / 8, 0);
                let need = (w.max(0) as u32).wrapping_mul(h.max(0) as u32).wrapping_mul(8);
                if bits < need {
                    bits = need;
                    data.resize((bits as usize + 7) / 8, 0);
                }
                AttributeLayer { bits, data }
            });
            layers.push(layer);
        }
        Self { w, h, layers }
    }

    /// `0x20350d0(set, layer, &(x, y), &(id, sub))`: bit `(w * y + x) * 8 + id * 2 + sub` of the layer.
    pub fn test(&self, layer: usize, x: i32, y: i32, id: u32, sub: u32) -> bool {
        if !(0 <= x && x < self.w && 0 <= y && y < self.h) {
            return false;
        }
        let bit = ((self.w * y + x) as u32).wrapping_mul(8).wrapping_add(id * 2 + sub);
        match self.layers.get(layer).and_then(|l| l.as_ref()) {
            Some(l) if (bit as i32) >= 0 && bit < l.bits => l.data[(bit >> 3) as usize] & (1 << (bit & 7)) != 0,
            _ => false,
        }
    }

    /// `0xb67240(set, &(x, y), &(id, sub))`: the quarter class: layer Pnp 0, Pgr 1, Pcl 3, Pnb 0x81, Pde 0x82,
    /// none 0x80 (values from 0x80 up are not written into the grid).
    pub fn quarter_class(&self, x: i32, y: i32, id: u32, sub: u32) -> u8 {
        for (layer, class) in [(0, 0u8), (1, 1), (4, 3), (2, 0x81), (3, 0x82)] {
            if self.test(layer, x, y, id, sub) {
                return class;
            }
        }
        0x80
    }
}

// ---- the grid passes of 0xb63bc0 ------------------------------------------------------------------------------

impl QuarterGrid {
    #[inline]
    fn set_quarters(&mut self, x: usize, y: usize, q: [u8; 4]) {
        self.cells[y * GRID_SIDE + x] = u32::from_le_bytes(q);
    }

    /// Grid bounds of `0xb63bc0` for a reader area (x0, y0, x1, y1) in cells: (0, 0, 2 x1, 2 y1), re-centred on 512
    /// subcells when larger.
    pub fn bounds_for(area: [i32; 4]) -> [i32; 4] {
        let mut b = [0, 0, area[2] * 2, area[3] * 2];
        if b[2] as u32 > 0x200 {
            b[0] = b[2] / 2 - 0x100;
            b[2] = b[0] + 0x200;
        }
        if b[3] as u32 > 0x200 {
            b[1] = b[3] / 2 - 0x100;
            b[3] = b[1] + 0x200;
        }
        b
    }

    /// The cliff pass of `0xb63bc0`: every 2 x 2 cell block of the area, from the cliff levels of its four corners
    /// (lowered by 2 when all lie in 3..5, by 4 when all lie in 5..7, else all 0 when one is 4 or more), the entry of
    /// table `0x2fac450` gives four values per 2 x 2 subcell block (a, b, c, d) laid out as quarters
    /// (a b b a), (a a d d), (b b c c), (d c c d).
    pub fn fill_cliffs(&mut self, area: [i32; 4], cliffs: &CliffLevels) {
        let mut y = area[1];
        while y < area[3] {
            let mut x = area[0];
            while x < area[2] {
                let mut v = [cliffs.level(x, y), cliffs.level(x + 2, y), cliffs.level(x, y + 2), cliffs.level(x + 2, y + 2)];
                let lo = *v.iter().min().unwrap();
                let hi = *v.iter().max().unwrap();
                if lo >= 3 && hi <= 5 {
                    v.iter_mut().for_each(|l| *l = l.wrapping_sub(2));
                } else if lo >= 5 && hi <= 7 {
                    v.iter_mut().for_each(|l| *l = l.wrapping_sub(4));
                } else if hi >= 4 {
                    v = [0; 4];
                }
                let index = ((v[0] as usize * 4 + v[1] as usize) * 4 + v[2] as usize) * 4 + v[3] as usize;
                let t = &crate::navmesh_cliff_table::CLIFF_QUARTERS[index];
                for by in 0..2usize {
                    for bx in 0..2usize {
                        let q = &t[(by * 2 + bx) * 4..(by * 2 + bx) * 4 + 4];
                        let (a, b, c, d) = (q[0], q[1], q[2], q[3]);
                        let sx = (2 * x) as usize + 2 * bx;
                        let sy = (2 * y) as usize + 2 * by;
                        self.set_quarters(sx, sy, [a, b, b, a]);
                        self.set_quarters(sx + 1, sy, [a, a, d, d]);
                        self.set_quarters(sx, sy + 1, [b, b, c, c]);
                        self.set_quarters(sx + 1, sy + 1, [d, c, c, d]);
                    }
                }
                x += 2;
            }
            y += 2;
        }
    }

    /// `0xb67120(grid, x0, y0, x1, y1)` (and its inlined copy in `0xb63bc0`): zeroes every subcell outside
    /// (2 x0, 2 y0)..(2 x1, 2 y1).
    pub fn clear_outside(&mut self, area: [i32; 4]) {
        let (x0, y0, x1, y1) = (area[0] as i64 * 2, area[1] as i64 * 2, area[2] as i64 * 2, area[3] as i64 * 2);
        let side = GRID_SIDE as i64;
        for y in 0..side {
            for x in 0..side {
                let inside_rows = y >= y0 && y < y1;
                if !inside_rows || x < x0 || x >= x1 {
                    self.cells[(y * side + x) as usize] = 0;
                }
            }
        }
    }

    /// `0x2036140(grid, x, y, a, b)`: quarters of subcell (x, y) from the two values of a cell side, each written only
    /// when below 0x80: (a b b a) when x and y have the same parity, else (a a b b).
    pub fn set_side(&mut self, x: i32, y: i32, a: u8, b: u8) {
        let i = (y as i64 * GRID_SIDE as i64 + x as i64) as usize;
        let mut q = self.cells[i].to_le_bytes();
        let layout = if (x ^ y) & 1 == 0 { [a, b, b, a] } else { [a, a, b, b] };
        for k in 0..4 {
            if layout[k] < 0x80 {
                q[k] = layout[k];
            }
        }
        self.cells[i] = u32::from_le_bytes(q);
    }

    /// The attribute pass of `0xb63bc0`: for every cell of the area, the eight quarter classes (side id 0..3, half
    /// 0/1) go to its four subcells: (2x, 2y) side 2, (2x+1, 2y) side 3, (2x, 2y+1) side 0, (2x+1, 2y+1) side 1.
    /// The reader flags the engine also sets (class 0x81 -> pathing flag 2, 0x82 -> `0xb66e40`) are not part of the
    /// mesh and are not modelled here.
    pub fn fill_attributes(&mut self, area: [i32; 4], attributes: &CellAttributes) {
        for y in area[1]..area[3] {
            for x in area[0]..area[2] {
                let s = |id: u32, sub: u32| attributes.quarter_class(x, y, id, sub);
                self.set_side(2 * x, 2 * y, s(2, 0), s(2, 1));
                self.set_side(2 * x + 1, 2 * y, s(3, 0), s(3, 1));
                self.set_side(2 * x, 2 * y + 1, s(0, 0), s(0, 1));
                self.set_side(2 * x + 1, 2 * y + 1, s(1, 0), s(1, 1));
            }
        }
    }

    /// `0xa7d6b0(grid, mesh, &area)`: reads the mesh regions back into the quarters of every subcell of the area,
    /// one located point per quarter (offsets 0x200 / 0x400 / 0x600 in 1/4096 cell inside the subcell), located from
    /// the mesh's grid hint in the engine's order.
    pub fn rasterize(&mut self, mesh: &mut NavMesh, area: [i32; 4]) {
        // (dx, dy) of the quarter samples of one subcell, in the order the engine locates them, and the quarter each
        // fills: right (3), top (2), left (1), bottom (0).
        const SUBCELL: [((i32, i32), usize); 4] = [((0x600, 0x400), 3), ((0x400, 0x600), 2), ((0x200, 0x400), 1), ((0x400, 0x200), 0)];
        for y in area[1]..area[3] {
            for x in area[0]..area[2] {
                for (sx, sy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let mut q = [0u8; 4];
                    for &((dx, dy), k) in &SUBCELL {
                        let px = x.wrapping_mul(0x1000) + sx * 0x800 + dx;
                        let py = y.wrapping_mul(0x1000) + sy * 0x800 + dy;
                        let t = mesh.locate_hinted(px, py);
                        q[k] = mesh.region(t);
                    }
                    self.set_quarters((2 * x + sx) as usize, (2 * y + sy) as usize, q);
                }
            }
        }
    }
}

/// The seed pass of `0xb63bc0` after the cliff mesh: every point of the reader list `+0x1b8` (map Objects) that
/// falls in a triangle of a nonzero region makes it region 0 and floods it.
pub fn apply_seeds(mesh: &mut NavMesh, points: &[(i32, i32)]) {
    for &(px, py) in points {
        let t = mesh.locate_hinted(px, py);
        if t != 0 && mesh.region(t) != 0 {
            mesh.set_region_byte(t, 0);
            mesh.flood(t);
        }
    }
}

/// One entry of the reader list `+0x1d0` (`0xb66970`, map doodads whose actor names a footprint), 32 bytes in the
/// engine: position rounded to half a cell, rotation word, the actor's `OccludeHeight`, the footprint, the boosted
/// cliff level. Only the position, the rotation word and the shape are used by the mesh.
#[derive(Clone, Debug)]
pub struct DoodadFootprint {
    pub position: (i32, i32),
    pub rotation: i32,
    pub occlude_height: i32,
    pub boosted_cliff_level: u8,
    pub shape: NavShape,
}

/// The footprint stage of `0xb63bc0` between the second and third triangulation, for the list `+0x1d0`: every entry
/// through `0xa7b4c0` (`0xa7add0(mesh, shape, &position, rotation)`; the manager's change counter it also bumps is not
/// part of the mesh).
pub fn insert_doodad_footprints(mesh: &mut NavMesh, footprints: &[DoodadFootprint]) {
    for f in footprints {
        mesh.insert_static_footprint(&f.shape, f.position, f.rotation);
    }
}

/// What `0xb63bc0` reads, from the map and its catalogs: the map size and playable bounds (cells; the reader's
/// `0xb66450` / `0xb66470` rectangles), the files `t3SyncHeightMap` and `CellAttribute_<layer>` (in
/// [`CELL_ATTRIBUTE_LAYERS`] order), the seed points and the doodad footprints of the map's Objects.
#[derive(Clone, Debug, Default)]
pub struct TerrainSources {
    pub map_size: (i32, i32),
    pub playable: [i32; 4],
    pub height_map: Option<Vec<u8>>,
    pub cell_attributes: Vec<Option<Vec<u8>>>,
    pub seeds: Vec<(i32, i32)>,
    pub doodad_footprints: Vec<DoodadFootprint>,
}

/// `0xb63bc0(reader, mesh)`: the terrain mesh. Cliff grid -> first triangulation, seeds, rasterized back with the
/// cell attributes -> second triangulation, doodad footprints, rasterized back -> third triangulation. The reader
/// side effects of the engine (pathing flags, no-fly zones, shrub and footprint maps) are not part of the mesh.
pub fn build_terrain(sources: &TerrainSources, mesh: &mut NavMesh) {
    let area = [0, 0, sources.map_size.0, sources.map_size.1];
    let playable = sources.playable;
    let cliffs = CliffLevels::from_height_map(sources.height_map.as_deref(), sources.map_size.0, sources.map_size.1);
    let mut grid = QuarterGrid::new();
    grid.bounds = QuarterGrid::bounds_for(area);
    grid.fill_cliffs(area, &cliffs);
    grid.clear_outside(playable);
    triangulate_quarter_grid(&grid, mesh);
    apply_seeds(mesh, &sources.seeds);
    grid.rasterize(mesh, playable);
    let files: Vec<Option<&[u8]>> = sources.cell_attributes.iter().map(Option::as_deref).collect();
    let attributes = CellAttributes::load(area[2] - area[0], area[3] - area[1], &files);
    grid.fill_attributes(playable, &attributes);
    triangulate_quarter_grid(&grid, mesh);
    insert_doodad_footprints(mesh, &sources.doodad_footprints);
    grid.rasterize(mesh, playable);
    grid.clear_outside(playable);
    triangulate_quarter_grid(&grid, mesh);
}

/// The pathing manager `[0x3c9ae68]` as the rebuild `0xb66ea0` leaves it: the static mesh A (`+0x400`, terrain and
/// static footprints, regions copied back from B), the mesh B (`+0x24818`, A plus the units' dynamic footprints; the
/// layer key `+0x24810` names B itself), the component labels of the region-1 triangles of A (`+0x48c42`), the
/// change counter (`+0`) with its word `+0x388`, and the dirty byte `+0x94c54`. The identity table `+0x4cc42`
/// (`i` at `i`, 0x2000 entries) is not stored.
#[derive(Clone)]
pub struct NavManager {
    pub counter: u8,
    pub word_388: u32,
    pub static_mesh: NavMesh,
    pub dynamic_mesh: NavMesh,
    pub labels: Vec<u16>,
    pub dirty: bool,
}

impl Default for NavManager {
    fn default() -> Self {
        Self::new()
    }
}

/// A unit footprint for the manager: the shape (`0x992e60(unit) + 0x4098`), the unit position and, for the dynamic
/// pass, the code byte of `0xb66660`.
#[derive(Clone, Debug)]
pub struct UnitFootprint {
    pub shape: NavShape,
    pub position: (i32, i32),
    pub code: u8,
}

impl NavManager {
    pub fn new() -> Self {
        Self {
            counter: 0,
            word_388: 0,
            static_mesh: NavMesh::new(),
            dynamic_mesh: NavMesh::new(),
            labels: vec![0; 0x2000],
            dirty: false,
        }
    }

    /// `0xa845a0(mgr)`: both meshes and both tables cleared, the terrain mesh `0xb65cb0` built into A, then the region
    /// rebuild [`Self::rebuild_regions`].
    pub fn reset_terrain(&mut self, sources: &TerrainSources) {
        self.static_mesh = NavMesh::new();
        self.dynamic_mesh = NavMesh::new();
        self.labels.iter_mut().for_each(|label| *label = 0);
        build_terrain(sources, &mut self.static_mesh);
        // 0xa7b4c0 bumps the manager for every doodad entry, whichever mesh it inserts into.
        for _ in &sources.doodad_footprints {
            self.bump();
        }
        let cliffs = CliffLevels::from_height_map(sources.height_map.as_deref(), sources.map_size.0, sources.map_size.1);
        self.rebuild_regions(sources.map_size, &cliffs);
    }

    /// `0xa779d0(mgr)`: B is reset to the map rectangle (`0x97ab40`, `(w * 16, h * 16)`) as one region 0xff; every
    /// edge of A between triangles of different regions (each pair once, from the lower index) becomes a 0xff
    /// polyline of B; each B triangle still in 0xff takes the region of the A triangle under its centroid (weights
    /// 0x56/0x55/0x55, located with A's grid hint) and spreads it (`0xa79210`); each B vertex gets the cliff level of
    /// its cell in bits 24..27 (the loader's level array, clamped); B is copied into A; the region-1 triangles of A
    /// get component labels from 1 (`0xa6a4e0`, across unconstrained edges).
    pub fn rebuild_regions(&mut self, map_size: (i32, i32), cliffs: &CliffLevels) {
        let a = &mut self.static_mesh;
        let b = &mut self.dynamic_mesh;
        b.reset((map_size.0 * 16) as u32, (map_size.1 * 16) as u32);
        b.set_region_byte(1, 0xff);
        b.flood(1);
        let count = a.triangle_count;
        for t in 1..count {
            let region = a.region(t);
            for (k, (p, q)) in [(0, (1, 2)), (1, (2, 0)), (2, (0, 1))] {
                let n = a.neighbour(t, k);
                if t < n && region != a.region(n) {
                    let pts = [a.vertex(a.corner(t, p)), a.vertex(a.corner(t, q))];
                    b.insert_polyline(&pts, 0xff);
                }
            }
        }
        let count = b.triangle_count;
        for t in 1..count {
            if b.region(t) != 0xff {
                continue;
            }
            let (v0, v1, v2) = (b.vertex(b.corner(t, 0)), b.vertex(b.corner(t, 1)), b.vertex(b.corner(t, 2)));
            let x = (v1 & 0xfff) * 0x55 + (v0 & 0xfff) * 0x56 + (v2 & 0xfff) * 0x55;
            let y = (v1 >> 12 & 0xfff) * 0x55 + (v2 >> 12 & 0xfff) * 0x55 + (v0 >> 12 & 0xfff) * 0x56;
            let under = a.locate_hinted(x as i32, y as i32);
            let region = a.region(under);
            b.set_region_byte(t, region);
            b.flood(t);
        }
        for v in 0..b.vertex_count as usize {
            let w = b.vertices[v];
            let level = cliffs.level((w >> 4 & 0xff) as i32, (w >> 16 & 0xff) as i32);
            b.vertices[v] = (w & !0x0f00_0000) | ((level as u32) << 24 & 0x0f00_0000);
        }
        a.vertex_count = b.vertex_count;
        a.triangle_count = b.triangle_count;
        let (nv, nt) = (b.vertex_count as usize, b.triangle_count as usize);
        a.vertices[..nv].copy_from_slice(&b.vertices[..nv]);
        a.triangles[..nt * 4].copy_from_slice(&b.triangles[..nt * 4]);
        a.grid = b.grid;
        a.shift_x = b.shift_x;
        a.shift_y = b.shift_y;
        self.labels.iter_mut().for_each(|label| *label = 0);
        let mut next = 1u16;
        for t in 1..a.triangle_count {
            if self.labels[t as usize] == 0 && a.region(t) == 1 {
                self.labels[t as usize] = next;
                label_component(a, t, &mut self.labels);
                next = next.wrapping_add(1);
            }
        }
        self.dirty = true;
    }

    /// `0xa7c430(mgr, mesh, shape, &position, code)`: the dynamic footprint `0xa7bab0` into B, then the change counter
    /// (never 0), the word `+0x388` and the dirty byte.
    pub fn insert_dynamic(&mut self, footprint: &UnitFootprint) {
        self.dynamic_mesh.insert_dynamic_footprint(&footprint.shape, footprint.position, footprint.code);
        self.bump();
    }

    /// `0xa82f80(mgr, mesh, shape, &position)` from `0xb66170` (a unit leaves the pathing, `0x9976a0`): the footprint
    /// leaves B ([`NavMesh::remove_dynamic_footprint`], `0xa82c90`), the manager is marked for the next tick
    /// (`0xa7d6a0`: `+0x48c40 = 1`), then the change mark. `0xb66170` skips footprints of kind 2, without
    /// segments or whose first segment word is 1 (the checks of `0xa82c90` itself); the caller filters kind 2.
    pub fn remove_dynamic(&mut self, footprint: &UnitFootprint) {
        self.dynamic_mesh.remove_dynamic_footprint(&footprint.shape, footprint.position);
        self.dirty = true;
        self.bump();
    }

    /// The change mark of `0xa7b4c0` / `0xa7c430`: counter `+0` (skipping 0), word `+0x388`, dirty byte.
    pub fn bump(&mut self) {
        self.counter = self.counter.wrapping_add(1);
        if self.counter == 0 {
            self.counter = 1;
        }
        self.dirty = true;
        self.word_388 = (self.counter as u32) << 24 | 8;
    }

    /// `0xa847e0(mgr)`, the manager's tick at the start of the crowd pass `0xb855b0`: nothing unless the dirty byte
    /// `+0x48c40` is set; then the live part of A (shifts `+0x400`/`+0x404`, counts `+0x408`/`+0x40c`, vertices,
    /// triangles, grid) is copied over B, `0xb66660` inserts the dynamic footprints again (`footprints`: the units
    /// with `+0x38 & 0x40` in unit-list order, each through `0xa7c430`), the counter moves once more only when no
    /// insert moved it (skipping 0, word `+0x388`), and the dirty byte is cleared (`+0x94c54 = 1`, not kept).
    pub fn tick(&mut self, footprints: &[UnitFootprint]) {
        if !self.dirty {
            return;
        }
        let before = self.counter;
        let (a, b) = (&self.static_mesh, &mut self.dynamic_mesh);
        b.shift_x = a.shift_x;
        b.shift_y = a.shift_y;
        b.vertex_count = a.vertex_count;
        b.triangle_count = a.triangle_count;
        let (nv, nt) = (a.vertex_count as usize, a.triangle_count as usize);
        b.vertices[..nv].copy_from_slice(&a.vertices[..nv]);
        b.triangles[..nt * 4].copy_from_slice(&a.triangles[..nt * 4]);
        b.grid = a.grid;
        for footprint in footprints {
            self.insert_dynamic(footprint);
        }
        if self.counter == before {
            self.counter = before.wrapping_add(1);
            if self.counter == 0 {
                self.counter = before.wrapping_add(2);
            }
            self.word_388 = (self.counter as u32) << 24 | 8;
        }
        self.dirty = false;
    }

    /// `0xb66ea0()`: [`Self::reset_terrain`], the static unit footprints (`0xa7b4c0`; kind 2, in unit-list order), the
    /// region rebuild again, then `0xb66660`: each other unit footprint into B ([`Self::insert_dynamic`]).
    pub fn rebuild(
        &mut self,
        sources: &TerrainSources,
        static_units: &[UnitFootprint],
        dynamic_units: &[UnitFootprint],
    ) -> Result<(), &'static str> {
        if !static_units.is_empty() {
            // The recorded maps have no unit footprint of kind 2; their path through 0xa7b4c0 is not ported.
            return Err("static unit footprints (0xa7b4c0 from 0xb66ea0) are not ported");
        }
        self.reset_terrain(sources);
        let cliffs = CliffLevels::from_height_map(sources.height_map.as_deref(), sources.map_size.0, sources.map_size.1);
        self.rebuild_regions(sources.map_size, &cliffs);
        for footprint in dynamic_units {
            self.insert_dynamic(footprint);
        }
        Ok(())
    }
}

/// `0xa6a4e0(mesh, t, labels)`: the label of `t` spreads over unconstrained edges (bit 15 clear) to every triangle
/// whose label differs.
fn label_component(mesh: &NavMesh, t: u32, labels: &mut [u16]) {
    let label = labels[t as usize];
    let mut stack = vec![t];
    while let Some(t) = stack.pop() {
        for k in 0..3 {
            let w = mesh.word(t, k);
            let n = (w >> 16) as usize;
            if w & 0x8000 == 0 && labels[n] != label {
                labels[n] = label;
                stack.push(n as u32);
            }
        }
    }
}

pub struct TerrainRecord {
    pub seeds: Vec<(i32, i32)>,
    pub footprints: Vec<DoodadFootprint>,
    pub grids: Vec<(QuarterGrid, Vec<u8>)>,
    pub rasters: Vec<([i32; 4], Vec<u8>, QuarterGrid, QuarterGrid)>,
}

/// The first `0xb63bc0` call of `snapshot_host.py --navmesh-grids` (records 'NVRD', 'NVGR', 'NVRS' in call order):
/// the reader's seed and doodad footprint lists, the grid and mesh of each triangulation, and the bounds, mesh and
/// grids around each rasterization. Panics on a malformed file (a test and probe oracle).
pub fn read_terrain_record(data: &[u8]) -> TerrainRecord {
    let rd = |off: usize| u32::from_le_bytes(data[off..off + 4].try_into().unwrap());
    let mut pos = 0;
    let mut out = TerrainRecord { seeds: Vec::new(), footprints: Vec::new(), grids: Vec::new(), rasters: Vec::new() };
    let mut readers = 0;
    while pos < data.len() {
        let magic = rd(pos);
        pos += 12;
        match magic {
            0x4452_564E => {
                readers += 1;
                if readers > 1 {
                    break;
                }
                let n = rd(pos) as usize;
                pos += 4;
                for i in 0..n {
                    out.seeds.push((rd(pos + 8 * i) as i32, rd(pos + 8 * i + 4) as i32));
                }
                pos += 8 * n;
                let n = rd(pos) as usize;
                pos += 4;
                let entries = pos;
                pos += 32 * n;
                for i in 0..n {
                    let e = entries + 32 * i;
                    let shape = NavShape::from_bytes(&data[pos..pos + 0xc10]).unwrap();
                    pos += 0xc10;
                    out.footprints.push(DoodadFootprint {
                        position: (rd(e) as i32, rd(e + 4) as i32),
                        rotation: rd(e + 8) as i32,
                        occlude_height: rd(e + 12) as i32,
                        boosted_cliff_level: data[e + 24],
                        shape,
                    });
                }
            }
            0x5247_564E => {
                let grid = QuarterGrid::from_bytes(&data[pos..pos + 0x100010]).unwrap();
                pos += 0x100010;
                let len = rd(pos) as usize;
                out.grids.push((grid, data[pos + 4..pos + 4 + len].to_vec()));
                pos += 4 + len + 8;
            }
            0x5352_564E => {
                let b = [rd(pos) as i32, rd(pos + 4) as i32, rd(pos + 8) as i32, rd(pos + 12) as i32];
                let len = rd(pos + 16) as usize;
                pos += 20;
                let live = data[pos..pos + len].to_vec();
                pos += len;
                let before = QuarterGrid::from_bytes(&data[pos..pos + 0x100010]).unwrap();
                let after = QuarterGrid::from_bytes(&data[pos + 0x100010..pos + 0x200020]).unwrap();
                pos += 0x200020;
                out.rasters.push((b, live, before, after));
            }
            other => panic!("unknown record {other:#x}"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Replays every recorded `0x20361b0` call (`--navmesh-grids`): u32 'NVGR', u64 mesh, the grid, the mesh's live
    /// bytes after (u32 len), u64 result. The mesh before is reset by the call, so a fresh mesh stands in for it.
    #[test]
    fn quarter_grid_replay_bit_exact() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/sim-host/navb/grids.bin");
        let Ok(data) = std::fs::read(path) else {
            eprintln!("skipped: {path} is missing");
            return;
        };
        let rd = |off: usize| u32::from_le_bytes(data[off..off + 4].try_into().unwrap());
        let mut pos = 0;
        let mut calls = 0;
        let mut failures = Vec::new();
        while pos < data.len() {
            assert_eq!(rd(pos), 0x5247_564E);
            let mesh_addr = u64::from_le_bytes(data[pos + 4..pos + 12].try_into().unwrap());
            pos += 12;
            let grid = QuarterGrid::from_bytes(&data[pos..pos + 0x100010]).unwrap();
            pos += 0x100010;
            let len = rd(pos) as usize;
            pos += 4;
            let after = &data[pos..pos + len];
            pos += len;
            let result = u64::from_le_bytes(data[pos..pos + 8].try_into().unwrap());
            pos += 8;
            let mut mesh = NavMesh::new();
            let got = triangulate_quarter_grid(&grid, &mut mesh);
            let ours = mesh.live_bytes();
            let counts = |b: &[u8]| (u32::from_le_bytes(b[8..12].try_into().unwrap()),
                                     u32::from_le_bytes(b[12..16].try_into().unwrap()));
            eprintln!(
                "call {calls} mesh {mesh_addr:#x}: engine {:?} ours {:?} fault {:?}",
                counts(after), counts(&ours), mesh.fault
            );
            if ours != after || got as u64 != result {
                let first = ours.iter().zip(after).position(|(a, b)| a != b).unwrap_or(ours.len().min(after.len()));
                failures.push(format!("call {calls}: first difference at byte {first:#x}"));
            }
            calls += 1;
        }
        assert!(calls > 0);
        assert!(failures.is_empty(), "{failures:#?}");
    }

    fn grid_diff(ours: &QuarterGrid, engine: &QuarterGrid) -> usize {
        ours.cells.iter().zip(&engine.cells).filter(|(a, b)| a != b).count()
            + usize::from(ours.bounds != engine.bounds)
    }

    /// The terrain builder `0xb63bc0` from the map files (`t3SyncHeightMap`, `CellAttribute_*`) against its recorded
    /// grids and meshes; the doodad footprint entries (map Objects + actor catalog) come from the record.
    #[test]
    fn terrain_builder_replay_bit_exact() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/sim-host/");
        let Ok(data) = std::fs::read(format!("{root}navb/grids2.bin")) else {
            eprintln!("skipped: {root}navb/grids2.bin is missing");
            return;
        };
        let map = |name: &str| std::fs::read(format!("{root}nav/map/{name}")).ok();
        let (Some(heights), Some(cliff_header)) = (map("t3SyncHeightMap"), map("t3SyncCliffLevel")) else {
            eprintln!("skipped: map files are missing");
            return;
        };
        // map size in cells: the 'CLIF' header (magic, version, width, height)
        let rd = |b: &[u8], o: usize| i32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let (map_w, map_h) = (rd(&cliff_header, 8), rd(&cliff_header, 12));
        let rec = read_terrain_record(&data);
        assert_eq!(rec.grids.len(), 3);
        assert_eq!(rec.rasters.len(), 2);

        // the rasterizer alone, on both recorded calls
        for (i, (b, live, before, after)) in rec.rasters.iter().enumerate() {
            let mut mesh = NavMesh::new();
            assert!(mesh.load_live_bytes(live));
            let mut grid = QuarterGrid { bounds: before.bounds, cells: before.cells.clone() };
            grid.rasterize(&mut mesh, *b);
            assert_eq!(grid_diff(&grid, after), 0, "rasterizer call {i}");
        }

        let area = [0, 0, map_w, map_h];
        let playable = rec.rasters[0].0;
        let cliffs = CliffLevels::from_height_map(Some(&heights), map_w, map_h);
        let files: Vec<Option<Vec<u8>>> =
            CELL_ATTRIBUTE_LAYERS.iter().map(|n| map(&format!("CellAttribute_{n}"))).collect();
        let refs: Vec<Option<&[u8]>> = files.iter().map(|f| f.as_deref()).collect();
        let attributes = CellAttributes::load(map_w, map_h, &refs);

        let mut grid = QuarterGrid::new();
        grid.bounds = QuarterGrid::bounds_for(area);
        grid.fill_cliffs(area, &cliffs);
        grid.clear_outside(playable);
        assert_eq!(grid_diff(&grid, &rec.grids[0].0), 0, "grid of the first triangulation");
        let mut mesh = NavMesh::new();
        triangulate_quarter_grid(&grid, &mut mesh);
        assert!(mesh.live_bytes() == rec.grids[0].1, "mesh of the first triangulation");

        apply_seeds(&mut mesh, &rec.seeds);
        assert!(mesh.live_bytes() == rec.rasters[0].1, "mesh before the first rasterization");
        grid.rasterize(&mut mesh, playable);
        grid.fill_attributes(playable, &attributes);
        assert_eq!(grid_diff(&grid, &rec.grids[1].0), 0, "grid of the second triangulation");
        triangulate_quarter_grid(&grid, &mut mesh);
        assert!(mesh.live_bytes() == rec.grids[1].1, "mesh of the second triangulation");

        // the map doodads' footprints (entries and shapes as the engine's reader built them)
        insert_doodad_footprints(&mut mesh, &rec.footprints);
        assert!(mesh.live_bytes() == rec.rasters[1].1, "mesh after the doodad footprints");
        grid.rasterize(&mut mesh, playable);
        grid.clear_outside(playable);
        assert_eq!(grid_diff(&grid, &rec.grids[2].0), 0, "grid of the third triangulation");
        triangulate_quarter_grid(&grid, &mut mesh);
        assert!(mesh.live_bytes() == rec.grids[2].1, "mesh of the third triangulation");
        eprintln!("terrain builder: cliffs, attributes, rasterizer, {} doodad footprints and three triangulations bit-exact", rec.footprints.len());

        // the same through the single entry point
        let sources = TerrainSources {
            map_size: (map_w, map_h),
            playable,
            height_map: Some(heights.clone()),
            cell_attributes: files.clone(),
            seeds: rec.seeds.clone(),
            doodad_footprints: rec.footprints.clone(),
        };
        let mut whole = NavMesh::new();
        build_terrain(&sources, &mut whole);
        assert!(whole.live_bytes() == rec.grids[2].1, "build_terrain mesh");
    }


    /// The live part of a mesh inside a manager dump (`navmesh.bin` / `navrebuild.bin` head) at `off`.
    fn mesh_in_dump(head: &[u8], off: usize) -> Vec<u8> {
        let rd = |o: usize| u32::from_le_bytes(head[o..o + 4].try_into().unwrap()) as usize;
        let (nv, nt) = (rd(off + 8), rd(off + 12));
        let mut out = head[off..off + 16].to_vec();
        out.extend_from_slice(&head[off + 0x10..off + 0x10 + 4 * nv]);
        out.extend_from_slice(&head[off + 0x4010..off + 0x4010 + 16 * nt]);
        out.extend_from_slice(&head[off + 0x24010..off + 0x24410]);
        out
    }

    /// The whole rebuild `0xb66ea0` (snapshot_07, replay_join loop 67): terrain, region rebuild, then the units'
    /// dynamic footprints (shapes, positions and codes as the engine passed them to `0xa7bab0`, from `vectors.bin`)
    /// against the manager the engine left (`navrebuild.bin`): meshes A and B, the labels in the dump and the counter.
    #[test]
    fn manager_rebuild_replay_bit_exact() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/sim-host/");
        let read = |name: &str| std::fs::read(format!("{root}{name}")).ok();
        let (Some(grids), Some(vectors), Some(rebuilt), Some(before)) = (
            read("navb/grids2.bin"),
            read("nav/vectors.bin"),
            read("navb/g.hsim.navrebuild.bin"),
            read("navb/g.hsim.navmesh.bin"),
        ) else {
            eprintln!("skipped: references are missing");
            return;
        };
        let map = |name: &str| read(&format!("nav/map/{name}"));
        let cliff_header = map("t3SyncCliffLevel").expect("t3SyncCliffLevel");
        let rd = |b: &[u8], o: usize| i32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let rec = read_terrain_record(&grids);
        let sources = TerrainSources {
            map_size: (rd(&cliff_header, 8), rd(&cliff_header, 12)),
            playable: rec.rasters[0].0,
            height_map: map("t3SyncHeightMap"),
            cell_attributes: CELL_ATTRIBUTE_LAYERS.iter().map(|n| map(&format!("CellAttribute_{n}"))).collect(),
            seeds: rec.seeds.clone(),
            doodad_footprints: rec.footprints.clone(),
        };
        let head_of = |dump: &[u8]| -> (u64, Vec<u8>) {
            let mgr = u64::from_le_bytes(dump[0..8].try_into().unwrap());
            let n = u32::from_le_bytes(dump[8..12].try_into().unwrap()) as usize;
            (mgr, dump[12..12 + n].to_vec())
        };
        let (mgr, engine) = head_of(&rebuilt);
        let (_, start) = head_of(&before);
        let mesh_b = mgr + 0x24818;
        // the dynamic footprints of the rebuild, in call order
        let mut dynamic = Vec::new();
        let mut b_states: Vec<Vec<Option<Vec<u8>>>> = Vec::new();
        let mut pos = 0usize;
        let u32_at = |pos: usize| u32::from_le_bytes(vectors[pos..pos + 4].try_into().unwrap());
        while pos < vectors.len() {
            assert_eq!(u32_at(pos), 0x504F_564E);
            let rva = u32_at(pos + 4);
            let nargs = u32_at(pos + 8) as usize;
            let args: Vec<u64> = (0..nargs)
                .map(|i| u64::from_le_bytes(vectors[pos + 12 + 8 * i..pos + 20 + 8 * i].try_into().unwrap()))
                .collect();
            pos += 12 + 8 * nargs;
            let nblobs = u32_at(pos) as usize;
            pos += 4;
            let mut blobs = Vec::new();
            for _ in 0..nblobs {
                let len = u32_at(pos) as usize;
                blobs.push(&vectors[pos + 4..pos + 4 + len]);
                pos += 4 + len;
            }
            let mut states = Vec::new();
            for _ in 0..2 {
                let present = vectors[pos];
                pos += 1;
                if present == 1 {
                    let len = u32_at(pos) as usize;
                    states.push(Some(vectors[pos + 4..pos + 4 + len].to_vec()));
                    pos += 4 + len;
                } else {
                    states.push(None);
                }
            }
            if rva == 0xa7bab0 {
                b_states.push(states);
            }
            pos += 8;
            if rva == 0xa7bab0 {
                assert_eq!(args[0], mesh_b, "dynamic footprint into another mesh");
                dynamic.push(UnitFootprint {
                    shape: NavShape::from_bytes(blobs[0]).unwrap(),
                    position: (rd(blobs[1], 0), rd(blobs[1], 4)),
                    code: args[3] as u8,
                });
            }
        }
        let labels_of = |head: &[u8]| -> Vec<u16> {
            head[0x48c42..0x49000].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect()
        };
        // The live meshes at the dump (the map load): 0xa845a0, then the dynamic footprints in unit index order
        // (the order of the vectors recording, NAVMESH_SEQUENCE=reset NAVMESH_ORDER=index).
        let mut load = NavManager::new();
        load.reset_terrain(&sources);
        let first = b_states.first().and_then(|s| s[0].clone()).expect("state before the first dynamic footprint");
        assert!(load.dynamic_mesh.live_bytes() == first, "0xa845a0: mesh B before the dynamic footprints");
        let mut recorded = first;
        for (i, (footprint, states)) in dynamic.iter().zip(&b_states).enumerate() {
            load.insert_dynamic(footprint);
            if let Some(after) = &states[1] {
                recorded = after.clone();
            }
            assert!(load.dynamic_mesh.live_bytes() == recorded, "dynamic footprint {i}");
        }
        let labels = labels_of(&start);
        assert!(load.static_mesh.live_bytes() == mesh_in_dump(&start, 0x400), "live mesh A");
        assert!(load.dynamic_mesh.live_bytes() == mesh_in_dump(&start, 0x24818), "live mesh B");
        assert!(load.labels[..labels.len()] == labels[..], "live labels");
        eprintln!("map load: 0xa845a0 + {} dynamic footprints give the live meshes A, B and labels bit-exact", dynamic.len());

        let mut manager = NavManager::new();
        // the counter before the rebuild: the dump's, plus the scratch terrain build the recording ran first
        manager.counter = start[0];
        for _ in &sources.doodad_footprints {
            manager.bump();
        }
        manager.rebuild(&sources, &[], &dynamic).unwrap();
        let a_same = manager.static_mesh.live_bytes() == mesh_in_dump(&engine, 0x400);
        let labels = labels_of(&engine);
        let labels_same = manager.labels[..labels.len()] == labels[..];
        let word_388 = u32::from_le_bytes(engine[0x388..0x38c].try_into().unwrap());
        eprintln!(
            "rebuild 0xb66ea0: A {a_same}, labels {labels_same}, counter ours {} engine {}, word388 {:#x}/{:#x}              (B is not compared: 0xb66660 walks the unit list, whose order the vectors do not hold)",
            manager.counter, engine[0], manager.word_388, word_388
        );
        assert!(a_same, "mesh A");
        assert!(labels_same, "labels");
        assert_eq!((manager.counter, manager.word_388), (engine[0], word_388));
    }

}

#[cfg(test)] #[path = "navmesh_build_tests.rs"] mod extra_tests;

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
