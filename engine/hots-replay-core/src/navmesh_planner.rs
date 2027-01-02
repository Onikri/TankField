//! The unit path planner of the engine (Base98785): `0xb83810(unit, layer, p3, p4, &p5)`, run for every mover tick
//! before the ground mover step `0xb816f0` ([`crate::engine_mover`]).
//! [NavMesh wave, 2026-12-08] ported from the machine code (image `big_98785_04`, RVA = file offset); checked against
//! the calls of the recorded hero (`.codex-local/sim-host/navq/p.hsim.planner.jsonl`, loops 68..73).
//!
//! What it does, in the order of the code:
//! 1. Reads the unit's position `+0x60` and move target `+0xd0` (point codec `[0x3366118]`, variant 14 here), and
//!    takes two query handles on the layer (`0xa73a10` for `q0`, `0xa73ad0` for `q1`: each takes the next slot of the
//!    ring `[0x36351a8]`: `slot = [ring]`, flag byte `[ring + 4 + slot] = 0`, `[ring] = (slot + 1) & 0x1f`).
//! 2. Unless the call is a repeat (`p4 >= 10`, `*p5 != 0`) or the unit follows a unit (`+0xc8` bit 5): when the
//!    position is passable (`0xa76320`), the move target is pushed to a clearance of the unit radius (`0xa78a30`), and
//!    a different result is written back to `+0xd0` (codec setter).
//! 3. Direct line (`0xa82690`, corridor of the unit radius, at least `0x200`) from the position to the waypoint
//!    `+0xe0` (paired codec: table `0x32c1c90`, mixing `0x55555555`, no key): clear -> `+0xd8 = +0xe0`, `+0xe0` = the
//!    encoded target, state `+0xa3 = 10` when the unit moves; return.
//! 4. Otherwise the "ahead of the unit" test on the old waypoint `+0xd8` (`0xa76440` against `0xa76320`), then the
//!    clearance radius from `+0x100`, `0xb83770` (the target unit's extra radius, none here), the direct line to the
//!    target itself (`0xa82690`; a clear line writes `+0xd8 = +0xe0 = target`, state 10), the flagged-unit area test
//!    (`0xa7aa00` -> `0xa76510`), and the path search `0xa7f320` (a third query handle `0xa73b80`) with the request
//!    `{pos, target, radius, clearance, 0, scale, 0}`.
//! 5. A found path gives up to two waypoints (ring `+0x124 + slot * 0x10`, read by `0xa7a3f0`) and the result block
//!    (`0xa7a4d0`, ring `+0x2b28 + slot * 0x40`): `+0xd8` / `+0xe0` = the waypoints (paired codec), state 10; when the
//!    block's point `+0x1c` differs from the target it becomes the new `+0xd0` (the goal was unreachable), `+0x100`
//!    grows to the unit radius when `0xa7aa00` reports the area blocked, and a clear line (`0xa82690`) to it makes
//!    both waypoints that point. No path: `+0xd8 = +0xe0 = target`, state 12.
//!
//! Not ported (reported as [`Unported`], the unit is left untouched until the first such branch is reached, but
//! the earlier writes of the call stay): everything that needs a unit target or its handle table: `p3 != 0`
//! (`0xb86b70`, `0xb87d40`, `0xa7f680` -> `0xa7f6a0`, the mode-1 query layer), `+0xc8` bit 5 (the lookups
//! `0x63e130`, `0x98acf0`, `0x9b16b0`, `0x99ecf0`, `0x987ba0` and the grid table `0x2f5d660`), `+0xc8` bit 6 (the
//! target unit `0x63d630`), a nonzero object part of the handle `+0xb0` (`0x63e590` reads its type), the integrity
//! counters the engine increments in its codec getters (`[0x3388a70]`), the debug flush `0xa82ff0` (a no-op while
//! `0xb87d40` is not called) and the other codec variants (0..13, 15). The codec key `[[0x3388ae0]]` and the table
//! `0x32c1c90` are process values: they are read from the snapshot (`navp/codec.bin`).
//!
//! The decompiler output of `0xa426b0` / `0xb86bd0` / `0xb83810` leaves out the type pointer choice
//! `[unit + 0x18 + 8 * (+0x39 < 0)]`; this port follows the machine code.

use crate::navmesh::NavMesh;
use crate::navmesh_path::{circle_blocked_fresh, find_path, PathRequest, PathStats, Ring};
use crate::navmesh_query::{corridor_clear, point_passable, push_to_clearance, segment_clear_edge, NavLayer};
use std::collections::HashMap;

/// A branch of the engine code that is not ported (see the module notes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unported(pub &'static str);

// ---- point codec ---------------------------------------------------------------------------------------------------

const MIX: u32 = 0x5555_5555;

/// The point codecs of `[0x3366118]` (variant 14 only) and the paired codec of the waypoints.
#[derive(Clone, Debug)]
pub struct PointCodec {
    /// `[0x3366118]`.
    pub variant: u32,
    /// `[[0x3388ae0]]`.
    pub key: u32,
    /// The 4096 words at `0x32c1c90`.
    pub table: Vec<u32>,
}

impl PointCodec {
    #[inline]
    fn t(&self, i: u32) -> u32 {
        self.table[(i & 0xfff) as usize]
    }

    /// `0x316030(&out, &encoded)` (variant 14, the getter of `+0x60`, `+0xd0`).
    pub fn get(&self, w: [u32; 2]) -> (i32, i32) {
        let (a, b) = (w[0], w[1]);
        let r8 = !b.wrapping_sub(self.t((!a).wrapping_sub(a >> 12))) ^ self.key;
        let ecx = self.t((r8 >> 12).wrapping_add(r8)).wrapping_add(a);
        let m = (r8 ^ ecx) & MIX;
        ((m ^ ecx) as i32, (m ^ r8) as i32)
    }

    /// `0x318bc0(&encoded, &point)` (variant 14, the setter of `+0xd0`).
    pub fn set(&self, p: (i32, i32)) -> [u32; 2] {
        let (x, y) = (p.0 as u32, p.1 as u32);
        let m = (x ^ y) & MIX;
        let r9 = m ^ y;
        let mut r10 = m ^ x;
        let edx = !(self.key ^ r9);
        r10 = r10.wrapping_sub(self.t((r9 >> 12).wrapping_add(r9)));
        let hi = edx.wrapping_add(self.t((!r10).wrapping_sub(r10 >> 12)));
        [r10, hi]
    }

    /// The paired decode of `0xb83810` (`+0xd8`, `+0xe0`; no key).
    pub fn pair_decode(&self, w: [u32; 2]) -> (i32, i32) {
        let (lo, hi) = (w[0], w[1]);
        let a = !hi.wrapping_sub(self.t(lo.wrapping_sub(lo >> 12)));
        let b = !lo.wrapping_sub(self.t((a >> 12).wrapping_add(a)));
        let m = (a ^ b) & MIX;
        ((m ^ b) as i32, (m ^ a) as i32)
    }

    /// The paired encode of `0xb83810` (inverse of [`Self::pair_decode`]).
    pub fn pair_encode(&self, p: (i32, i32)) -> [u32; 2] {
        let (x, y) = (p.0 as u32, p.1 as u32);
        let m = (x ^ y) & MIX;
        let a = m ^ y;
        let b0 = m ^ x;
        let lo = (!b0).wrapping_add(self.t((a >> 12).wrapping_add(a)));
        let hi = (!a).wrapping_add(self.t(lo.wrapping_sub(lo >> 12)));
        [lo, hi]
    }
}

// ---- unit ------------------------------------------------------------------------------------------------------------

/// What the planner reads and writes of a unit.
#[derive(Clone, Debug)]
pub struct PlannerUnit {
    /// The unit's bytes (at least 0x2f0; offsets as in the engine).
    pub raw: Vec<u8>,
    /// The type object `[[ptr & ~0x1f] + 0x70][ptr & 0x1f] * 8]` of `ptr = [unit + 0x18 + 8 * (+0x39 < 0)]`
    /// (0x200 bytes; `+0xf8` / `+0xfc` radius).
    pub type_obj: Vec<u8>,
    /// `[(ptr & ~0x1f) + 0x5dc]`: the path request scale.
    pub path_scale: u32,
}

impl PlannerUnit {
    pub fn u8(&self, o: usize) -> u8 {
        self.raw[o]
    }
    pub fn i32(&self, o: usize) -> i32 {
        i32::from_le_bytes(self.raw[o..o + 4].try_into().unwrap())
    }
    pub fn u32(&self, o: usize) -> u32 {
        self.i32(o) as u32
    }
    pub fn w(&self, o: usize) -> [u32; 2] {
        [self.u32(o), self.u32(o + 4)]
    }
    pub fn set_u8(&mut self, o: usize, v: u8) {
        self.raw[o] = v;
    }
    pub fn set_u32(&mut self, o: usize, v: u32) {
        self.raw[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    pub fn set_w(&mut self, o: usize, w: [u32; 2]) {
        self.raw[o..o + 4].copy_from_slice(&w[0].to_le_bytes());
        self.raw[o + 4..o + 8].copy_from_slice(&w[1].to_le_bytes());
    }
    /// `0xa426b0(unit)`: the value at the returned pointer, type `+0xfc` when `+0x39 & 6`, else `+0xf8`.
    pub(crate) fn radius(&self) -> i32 {
        let o = if self.u8(0x39) & 6 != 0 { 0xfc } else { 0xf8 };
        i32::from_le_bytes(self.type_obj[o..o + 4].try_into().unwrap())
    }
    /// `0xb86bd0(unit, &out)`: the radius, at least `0x200`.
    fn radius_min(&self) -> i32 {
        self.radius().max(0x200)
    }
}

// ---- queries ---------------------------------------------------------------------------------------------------------

/// A query handle (`0xa73a10` / `0xa73ad0` / `0xa73b80`): layer id and ring slot.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Handle {
    slot: u32,
}

/// One nested query of the planner, in call order (for the replay test).
#[derive(Clone, Debug)]
pub struct QueryRecord {
    /// `0xa76320`, `0xa78a30`, `0xa82690`, `0xa76440` or `0xa7f320`.
    pub rva: u32,
    pub slot: u32,
    /// Input points (`0xa76320`: the point; `0xa78a30`: the point; `0xa82690`: from, to; `0xa76440`: from, to).
    pub pts: Vec<(i32, i32)>,
    /// `0xa78a30`: the radius value; `0xa82690`: the half width.
    pub radius: i32,
    pub result: bool,
    /// `0xa78a30`: the out point.
    pub out: Option<(i32, i32)>,
    /// `0xa7f320`: the request.
    pub request: Option<PathRequest>,
}

/// The engine state the planner works on.
pub struct RepathCtx<'a> {
    /// Mesh B (`[0x33aae68] + 0x24818`).
    pub mesh: &'a mut NavMesh,
    /// The layers by id: `manager + 0x10 + (id & 0xffff) * 0x70`, or `manager + 0x390` when `id == [manager + 0x388]`.
    pub layers: &'a HashMap<u32, NavLayer>,
    /// The query ring `[0x36351a8]`.
    pub ring: &'a mut Ring,
    pub codec: &'a PointCodec,
    /// `0x980420()`: the game loop counter (read by `0x9961b0` while the unit is in state 12).
    pub game_loop: i32,
    pub log: Vec<QueryRecord>,
    pub stats: PathStats,
}

impl RepathCtx<'_> {
    /// `0xa73a10` / `0xa73a70` / `0xa73ad0` / `0xa73b80`: the next ring slot (its flag byte cleared, the counter
    /// `+0` raised modulo 0x20). The mover and the avoidance build such handles too ([`crate::ground_mover`]).
    pub(crate) fn alloc(&mut self) -> Handle {
        let b = &mut self.ring.bytes;
        let slot = u32::from_le_bytes(b[0..4].try_into().unwrap());
        b[4 + slot as usize] = 0;
        let next = (slot + 1) & 0x1f;
        b[0..4].copy_from_slice(&next.to_le_bytes());
        Handle { slot }
    }

    /// `0xa76320(q, &p)`.
    fn passable(&mut self, layer: &NavLayer, q: Handle, p: (i32, i32)) -> bool {
        let result = point_passable(self.mesh, layer, p);
        self.log.push(QueryRecord { rva: 0xa76320, slot: q.slot, pts: vec![p], radius: 0, result, out: None, request: None });
        result
    }

    /// `0xa78a30(q, &p, &radius, &out)`.
    fn goal(&mut self, layer: &NavLayer, q: Handle, p: (i32, i32), radius: i32) -> (bool, (i32, i32)) {
        let (result, out) = push_to_clearance(self.mesh, layer, p, radius);
        self.log.push(QueryRecord { rva: 0xa78a30, slot: q.slot, pts: vec![p], radius, result, out: Some(out), request: None });
        (result, out)
    }

    /// `0xa82690(q, &from, &to, &radius)` (`0xb83810` with `p3 == 0`).
    fn corridor(&mut self, layer: &NavLayer, q: Handle, from: (i32, i32), to: (i32, i32), radius: i32) -> bool {
        let result = corridor_clear(self.mesh, layer, from, to, radius);
        self.log.push(QueryRecord { rva: 0xa82690, slot: q.slot, pts: vec![from, to], radius, result, out: None, request: None });
        result
    }

    /// `0xa76440(q, &from, &to)`: `0xa76460` with the handle's slot: clears bit 0 of the slot flag, a blocked segment
    /// leaves its edge in the ring (`+0x24 + slot * 8`) and sets the bit.
    fn segment(&mut self, layer: &NavLayer, q: Handle, from: (i32, i32), to: (i32, i32)) -> bool {
        self.ring.bytes[4 + q.slot as usize] &= 0xfe;
        let result = match segment_clear_edge(self.mesh, layer, from, to) {
            Ok(()) => true,
            Err((hi, lo)) => {
                self.ring.write_edge_hit(q.slot, (u64::from(hi) << 32) | u64::from(lo));
                false
            }
        };
        self.log.push(QueryRecord { rva: 0xa76440, slot: q.slot, pts: vec![from, to], radius: 0, result, out: None, request: None });
        result
    }

    /// `0xa7aa00(q, &p, &radius)`: true = blocked: the point's triangle is in a blocked class, or the circle of
    /// `radius - 0x100` around it is (`0xa76510`).
    fn area_blocked(&mut self, layer: &NavLayer, p: (i32, i32), radius: i32) -> bool {
        area_blocked(self.mesh, layer, p, radius)
    }
}

/// 0xa7aa00, shared by repath and the two candidate sides of 0xb7b3d0.
pub(crate) fn area_blocked(mesh: &mut NavMesh, layer: &NavLayer, p: (i32, i32), radius: i32) -> bool {
    let tri = mesh.locate_hinted(p.0, p.1);
    let class = layer.bytes[0x14 + mesh.region(tri) as usize];
    if layer.bytes[class as usize] != 0 {
        return true;
    }
    let r = radius.wrapping_sub(0x100);
    r > 0 && circle_blocked_fresh(mesh, layer, p, (r.wrapping_mul(r) as u32) >> 14, tri)
}

/// The state the planner leaves a direct line in (`0xb841b?`/`0xb8412d`): `+0xd8 = +0xe0 = encoded target`.
fn set_both_waypoints(c: &PointCodec, unit: &mut PlannerUnit, target: (i32, i32)) {
    let w = c.pair_encode(target);
    unit.set_w(0xd8, w);
    unit.set_w(0xe0, w);
}

/// `0xb83810(unit, layer_id, p3, p4, &p5)`. `p3` is the unit target pointer (only 0 is ported), `p5` the value
/// at the pointer. Writes the unit's `+0xd0`, `+0xd8`, `+0xe0`, `+0xa3`, `+0x100` as the engine does.
pub fn repath(
    c: &mut RepathCtx,
    unit: &mut PlannerUnit,
    layer_id: u32,
    p3: u64,
    p4: i32,
    p5: i32,
) -> Result<(), Unported> {
    if c.codec.variant != 14 {
        return Err(Unported("point codec variants other than 14"));
    }
    if p3 != 0 {
        return Err(Unported("p3 != 0: unit target (0xb86b70, 0xb87d40, 0xa7f680)"));
    }
    let layer = c.layers.get(&layer_id).cloned().ok_or(Unported("layer id not in the table"))?;
    let codec = c.codec;
    let pos = codec.get(unit.w(0x60));
    let mut target = codec.get(unit.w(0xd0));
    let q0 = c.alloc();
    let q1 = c.alloc();
    let target_unit = (unit.u8(0xc8) >> 5) & 1 != 0;

    // 2. the goal clearance
    if p4 < 10 && p5 == 0 && !target_unit && c.passable(&layer, q0, pos) {
        let radius = unit.radius();
        let (ok, out) = c.goal(&layer, q1, target, radius);
        if ok && out != target {
            unit.set_w(0xd0, codec.set(out));
            target = out;
        }
    }

    // 3. the direct line to the waypoint +0xe0
    let waypoint = codec.pair_decode(unit.w(0xe0));
    if c.corridor(&layer, q0, pos, waypoint, unit.radius_min()) {
        let e0 = unit.w(0xe0);
        unit.set_w(0xd8, e0);
        unit.set_w(0xe0, codec.pair_encode(target));
        if unit.u8(0xa3) != 10 && (unit.i32(0x78) != 0 || unit.i32(0x74) != 0) {
            unit.set_u8(0xa3, 10);
        }
        return Ok(());
    }

    // 4. the old waypoint is ahead of the moving unit
    if waypoint != target {
        let old = codec.pair_decode(unit.w(0xd8));
        let (vx, vy) = (i64::from(unit.i32(0x74)), i64::from(unit.i32(0x78)));
        let (dx, dy) = (old.0.wrapping_sub(pos.0), old.1.wrapping_sub(pos.1));
        let dot = (((i64::from(dx) * vx) >> 12) as i32).wrapping_add(((i64::from(dy) * vy) >> 12) as i32);
        let speed2 = vx.wrapping_mul(vx).wrapping_add(vy.wrapping_mul(vy)) as u64;
        let dist2 = i64::from(dx).wrapping_mul(i64::from(dx)).wrapping_add(i64::from(dy).wrapping_mul(i64::from(dy))) as u64;
        if dot > 0 && speed2 < dist2 {
            let segment = c.segment(&layer, q0, pos, old);
            let passable = c.passable(&layer, q0, old);
            if segment == passable {
                unit.set_u8(0xa3, 10);
                return Ok(());
            }
        }
    }

    // the clearance radius of the request (aiStackX_20)
    let r100 = unit.i32(0x100);
    let mut clearance;
    if r100 < 0x1000 {
        clearance = 0;
    } else {
        clearance = r100;
        if (r100.wrapping_sub(1) as u32) <= 0x16affe {
            if unit.u8(0x3f) & 0x10 != 0 {
                clearance = 0;
            } else if target_unit {
                return Err(Unported("+0xc8 bit 5: unit target in the clearance (0x63e130, 0x98acf0, grid 0x2f5d660)"));
            }
        }
    }
    if unit.u8(0xa3) == 0xc {
        // 0x9961b0: 0x980420() - ([unit + 0x10] >> 0x16)
        let word = c.game_loop.wrapping_sub((unit.u32(0x10) >> 0x16) as i32);
        if word & 7 != 0 {
            return Ok(());
        }
    }
    // 0xb83770(unit + 0xa8, &0x100, &clearance): + the target's extra radius, - 0x100, not below 0
    if unit.raw[0xc8] & 0x40 != 0 {
        return Err(Unported("+0xc8 bit 6: target unit (0x63d630)"));
    }
    if u64::from_le_bytes(unit.raw[0xb0..0xb8].try_into().unwrap()) & !0x1f != 0 {
        return Err(Unported("+0xb0 object part != 0 (0x63e590 reads its type)"));
    }
    // 0x63d720 gives no unit for the empty handle (0x201a4d0 clears it), 0x63e590 gives 0 for a null object part
    clearance = clearance.wrapping_sub(0x100);
    if clearance < 0 {
        clearance = 0;
    }

    // the direct line to the target
    let rr = unit.radius_min();
    if c.corridor(&layer, q0, pos, target, rr) {
        set_both_waypoints(codec, unit, target);
        unit.set_u8(0xa3, 10);
        return Ok(());
    }
    if (unit.u8(0x40) & 0x40 != 0 || unit.raw[0x152] & 0x40 != 0) && (!unit.u8(0x3b)) & 1 != 0 {
        let r = i64::from(unit.radius());
        let wide = (((r * 3) << 11) >> 12) as i32;
        if !c.area_blocked(&layer, pos, wide) {
            set_both_waypoints(codec, unit, target);
            unit.set_u8(0xa3, 10);
            return Ok(());
        }
    }
    if clearance == 0 && !c.passable(&layer, q0, target) {
        clearance = unit.radius().wrapping_add(0x800);
    }

    // 5. the path search
    let q2 = c.alloc();
    let request = PathRequest {
        from: pos,
        to: target,
        radius: unit.radius_min(),
        clearance,
        limit: 0,
        scale: unit.path_scale as i32,
        flags: None,
    };
    let found = find_path(c.mesh, &layer, c.ring, layer_id, q2.slot, &request, &mut c.stats).map_err(Unported)?;
    c.log.push(QueryRecord {
        rva: 0xa7f320,
        slot: q2.slot,
        pts: vec![],
        radius: 0,
        result: found,
        out: None,
        request: Some(request),
    });
    if unit.u8(0x3f) & 0x10 == 0 && target_unit {
        return Err(Unported("+0xc8 bit 5: unit target after the search (0x9b16b0, 0x99ecf0, 0x987ba0)"));
    }
    if !found {
        set_both_waypoints(codec, unit, target);
        unit.set_u8(0xa3, 0xc);
        return Ok(());
    }
    // 0xa7a4d0: the result block of the slot (flag bit 3), its point +0x1c; 0xa7a3f0: the two waypoints (flag bit 1)
    let slot = q2.slot;
    let flags = c.ring.bytes[4 + slot as usize];
    let at = |ring: &Ring, o: usize| i32::from_le_bytes(ring.bytes[o..o + 4].try_into().unwrap());
    let mut pt1 = (0, 0);
    if flags & 8 != 0 {
        let b = Ring::block_offset(slot) + 0x1c;
        pt1 = (at(c.ring, b), at(c.ring, b + 4));
    }
    let mut wp = [(0, 0); 2];
    if flags & 2 != 0 {
        let o = 0x124 + slot as usize * 0x10;
        wp = [(at(c.ring, o), at(c.ring, o + 4)), (at(c.ring, o + 8), at(c.ring, o + 12))];
    }
    unit.set_w(0xd8, codec.pair_encode(wp[0]));
    unit.set_w(0xe0, codec.pair_encode(wp[1]));
    unit.set_u8(0xa3, 10);
    if target != pt1 {
        unit.set_w(0xd0, codec.set(pt1));
        target = pt1;
        let r = unit.radius();
        if c.area_blocked(&layer, target, r) {
            let grown = unit.i32(0x100).max(r);
            unit.raw[0x100..0x104].copy_from_slice(&grown.to_le_bytes());
        }
        let rr = unit.radius_min();
        if c.corridor(&layer, q0, pos, target, rr) {
            set_both_waypoints(codec, unit, target);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    // ---- a small JSON reader for the recorded lines ------------------------------------------------------------
    #[derive(Clone, Debug)]
    enum J {
        Null,
        Num(i64),
        Str(String),
        Arr(Vec<J>),
        Obj(Vec<(String, J)>),
    }

    impl J {
        fn get(&self, k: &str) -> Option<&J> {
            match self {
                J::Obj(v) => v.iter().find(|(n, _)| n == k).map(|(_, j)| j),
                _ => None,
            }
        }
        fn num(&self) -> i64 {
            match self {
                J::Num(n) => *n,
                other => panic!("not a number: {other:?}"),
            }
        }
        fn str(&self) -> &str {
            match self {
                J::Str(s) => s,
                other => panic!("not a string: {other:?}"),
            }
        }
        fn arr(&self) -> &[J] {
            match self {
                J::Arr(a) => a,
                other => panic!("not an array: {other:?}"),
            }
        }
        fn point(&self) -> (i32, i32) {
            let a = self.arr();
            (a[0].num() as i32, a[1].num() as i32)
        }
    }

    fn parse(s: &[u8], p: &mut usize) -> J {
        while s[*p] == b' ' {
            *p += 1;
        }
        match s[*p] {
            b'{' => {
                *p += 1;
                let mut v = Vec::new();
                loop {
                    while s[*p] == b' ' || s[*p] == b',' {
                        *p += 1;
                    }
                    if s[*p] == b'}' {
                        *p += 1;
                        return J::Obj(v);
                    }
                    let J::Str(k) = parse(s, p) else { panic!("key") };
                    while s[*p] == b' ' || s[*p] == b':' {
                        *p += 1;
                    }
                    v.push((k, parse(s, p)));
                }
            }
            b'[' => {
                *p += 1;
                let mut v = Vec::new();
                loop {
                    while s[*p] == b' ' || s[*p] == b',' {
                        *p += 1;
                    }
                    if s[*p] == b']' {
                        *p += 1;
                        return J::Arr(v);
                    }
                    v.push(parse(s, p));
                }
            }
            b'"' => {
                *p += 1;
                let start = *p;
                while s[*p] != b'"' {
                    *p += 1;
                }
                let r = J::Str(String::from_utf8(s[start..*p].to_vec()).unwrap());
                *p += 1;
                r
            }
            b'n' => {
                *p += 4;
                J::Null
            }
            _ => {
                let start = *p;
                while *p < s.len() && (s[*p] == b'-' || s[*p].is_ascii_digit()) {
                    *p += 1;
                }
                J::Num(std::str::from_utf8(&s[start..*p]).unwrap().parse().unwrap())
            }
        }
    }

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
    }

    fn hex_u64(s: &str) -> u64 {
        u64::from_str_radix(s, 16).unwrap()
    }

    // ---- fixtures -------------------------------------------------------------------------------------------------

    #[derive(Clone, Debug)]
    struct Nested {
        rva: u32,
        ins: Vec<(i32, i32)>,
        radius: Option<i32>,
        result: bool,
        out: Option<(i32, i32)>,
        ctx: Vec<u8>,
    }

    struct Call {
        loop_no: u32,
        layer_id: u32,
        p3: u64,
        p4: i32,
        p5: i32,
        before: Vec<u8>,
        after: Vec<u8>,
        nested: Vec<Nested>,
        // filled from queries.bin
        matched: usize,
        mesh_raw: Option<Vec<u8>>,
        layer: Option<NavLayer>,
        radii: Vec<i32>,
    }

    impl Call {
        /// The nested queries `queries.bin` (NVQ1) records; `0xa7f320` is in `astar.bin` (NVQA).
        fn mesh_queries(&self) -> Vec<&Nested> {
            self.nested.iter().filter(|n| n.rva != 0xa7f320).collect()
        }
    }

    fn load_calls(dir: &str) -> Option<Vec<Call>> {
        let text = std::fs::read(format!("{dir}/p.hsim.planner.jsonl")).ok()?;
        let mut calls = Vec::new();
        let mut pending: Vec<(Nested, u64)> = Vec::new();
        for line in text.split(|&b| b == b'\n').filter(|l| !l.is_empty()) {
            let mut p = 0;
            let j = parse(line, &mut p);
            let rva = u32::from_str_radix(j.get("fn").unwrap().str(), 16).unwrap();
            let args: Vec<u64> = j.get("args").unwrap().arr().iter().map(|a| hex_u64(a.str())).collect();
            if rva == 0xb83810 {
                let frame_hi = args[4];
                let nested: Vec<Nested> = pending
                    .drain(..)
                    .filter(|(_, ctx)| *ctx > frame_hi - 0x1500 && *ctx < frame_hi)
                    .map(|(n, _)| n)
                    .collect();
                calls.push(Call {
                    loop_no: j.get("loop").unwrap().num() as u32,
                    layer_id: args[1] as u32,
                    p3: args[2],
                    p4: args[3] as i32,
                    p5: j.get("p5").unwrap().num() as i32,
                    before: unhex(j.get("unit_before").unwrap().str()),
                    after: unhex(j.get("unit_after").unwrap().str()),
                    nested,
                    matched: 0,
                    mesh_raw: None,
                    layer: None,
                    radii: Vec::new(),
                });
                continue;
            }
            let pts = |k: &str| -> Vec<(i32, i32)> { j.get(k).map(|v| v.arr().iter().map(J::point).collect()).unwrap_or_default() };
            let (ins, radius, out) = match rva {
                0xa76320 => (pts("pt"), None, None),
                0xa78a30 => (pts("pt"), None, Some(pts("out")[0])),
                0xa82690 => {
                    let mut v = pts("from");
                    v.extend(pts("to"));
                    (v, Some(j.get("radius").unwrap().num() as i32), None)
                }
                0xa7f320 => (vec![], None, None),
                other => panic!("unexpected {other:#x}"),
            };
            let result = j.get("result").unwrap().num() != 0;
            let ctx = unhex(j.get("ctx").unwrap().str());
            pending.push((Nested { rva, ins, radius, result, out, ctx }, args[0]));
        }
        Some(calls)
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

    /// Walks `queries.bin`, keeping the mesh bytes current, and ties every nested mesh query of every planner call to
    /// its recorded NVQ1 record (same loop, function, points, result, radius / out), in order. The first tied record
    /// of a call gives the mesh bytes before the call and the layer object; the others give the radius values the
    /// planner jsonl has as pointers (`0xa78a30`).
    fn align(data: &[u8], calls: &mut [Call]) {
        let mut r = Reader { data, pos: 0 };
        let mut raw: HashMap<u64, Vec<u8>> = HashMap::new();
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
                    let result = r.take(1)[0] != 0;
                    for call in calls.iter_mut().filter(|c| c.loop_no == lp) {
                        let want = call.mesh_queries();
                        let Some(w) = want.get(call.matched) else { continue };
                        let same = w.rva == rva
                            && w.result == result
                            && w.ins[0] == ins[0]
                            && match rva {
                                0xa78a30 => w.out == Some(outs[0]),
                                0xa82690 => w.ins[1] == ins[1] && w.radius == Some(radius),
                                _ => true,
                            };
                        if !same {
                            continue;
                        }
                        if call.matched == 0 {
                            call.mesh_raw = Some(raw[&address].clone());
                            call.layer = Some(layer.clone());
                        }
                        call.radii.push(radius);
                        call.matched += 1;
                        break;
                    }
                }
                other => panic!("bad record {other:#x} at {}", r.pos - 4),
            }
        }
    }

    struct PathRecord {
        loop_no: u32,
        id: u32,
        slot: u32,
        req: PathRequest,
        after: Vec<u8>,
    }

    fn load_path_records(data: &[u8], loops: &[u32]) -> Vec<PathRecord> {
        let mut r = Reader { data, pos: 0 };
        let mut out = Vec::new();
        while r.pos < data.len() {
            match r.u32() {
                0x4451_564E => {
                    r.u64();
                    r.u32();
                    r.u32();
                    let runs = r.u32();
                    for _ in 0..runs {
                        r.u32();
                        let n = r.u32() as usize;
                        r.take(n);
                    }
                }
                0x4151_564E => {
                    let loop_no = r.u32();
                    let ctx = r.take(0x18);
                    r.take(0x68);
                    r.u64();
                    r.u32();
                    let req = PathRequest::from_bytes(r.take(0x28));
                    r.take(0x3400);
                    let after = r.take(0x3400).to_vec();
                    r.take(1);
                    if loops.contains(&loop_no) {
                        out.push(PathRecord {
                            loop_no,
                            id: u32::from_le_bytes(ctx[0..4].try_into().unwrap()),
                            slot: u32::from_le_bytes(ctx[4..8].try_into().unwrap()),
                            req,
                            after,
                        });
                    }
                }
                other => panic!("bad record {other:#x}"),
            }
        }
        out
    }

    /// Every recorded call of `0xb83810` (loops 68..73 of replay_join: slot 51, the hero of player 1) is replayed
    /// from its recorded inputs and gives:
    /// - the same nested mesh queries in the same order (`0xa76320`, `0xa78a30`, `0xa82690`, `0xa7f320`): points,
    ///   result, `0xa82690` half width, `0xa78a30` out point; the `0xa78a30` radius is checked against the NVQ1
    ///   record of the same query (the planner jsonl keeps a pointer there);
    /// - the same unit bytes `+0xa0..0x100` as the recorded `unit_after` (every byte), and for loops 68..72 the bytes
    ///   `+0xd0..0xe8` of the raw unit of that loop (`unitraw.jsonl`);
    /// - the path request `0xa7f320` got (all fields) and the ring slot it leaves (waypoints, flag byte, result block
    ///   without the bytes the engine leaves uninitialised, the ring counter) as recorded in `astar.bin` (NVQA);
    /// - an unchanged `p5`; the function returns nothing.
    ///
    /// Inputs: the unit slice `+0xa0..0x100` of `unit_before`; everything else of the unit (position `+0x60`,
    /// velocity `+0x74`, flags, `+0x100`) from the raw unit of the previous loop; the type object from the same
    /// line; the request scale `[(+0x18 & ~0x1f) + 0x5dc]` and the codec table and key from the snapshot
    /// (`navp/type_block.bin`, `navp/codec.bin`); layer and mesh bytes from `queries.bin`; the ring is empty except
    /// its counter (the first recorded slot).
    ///
    /// Not compared: the queries `0xa76440` (not hooked in the recording; they only appear when the "ahead of the
    /// unit" test runs, which it does not in these loops) and the engine's integrity counters; the unit bytes outside
    /// `+0xa0..0x100` that the planner does not write; `+0xe8` and `+0xf0..0xff` of the raw units (the mover
    /// writes them later in the tick); loop 73 has no raw unit after the call, only the slice. The branches listed
    /// under "Not ported" in the module notes are not exercised by the recording.
    #[test]
    fn planner_replay_bit_exact() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/sim-host/navq");
        let navp = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/sim-host/navp");
        let (Some(mut calls), Ok(queries), Ok(astar), Ok(unitraw), Ok(codec_raw), Ok(block)) = (
            load_calls(dir),
            std::fs::read(format!("{dir}/queries.bin")),
            std::fs::read(format!("{dir}/astar.bin")),
            std::fs::read(format!("{dir}/p.hsim.unitraw.jsonl")),
            std::fs::read(format!("{navp}/codec.bin")),
            std::fs::read(format!("{navp}/type_block.bin")),
        ) else {
            eprintln!("skipped: the planner recordings are missing");
            return;
        };
        assert!(!calls.is_empty());
        align(&queries, &mut calls);
        let loops: Vec<u32> = calls.iter().map(|c| c.loop_no).collect();
        let paths = load_path_records(&astar, &loops);

        let codec = PointCodec {
            variant: u32::from_le_bytes(codec_raw[0..4].try_into().unwrap()),
            key: u32::from_le_bytes(codec_raw[4..8].try_into().unwrap()),
            table: (0..4096).map(|i| u32::from_le_bytes(codec_raw[12 + 4 * i..16 + 4 * i].try_into().unwrap())).collect(),
        };
        let path_scale = u32::from_le_bytes(block[8..12].try_into().unwrap());

        // raw units by loop
        let mut raws: HashMap<u32, (Vec<u8>, Vec<u8>)> = HashMap::new();
        for line in unitraw.split(|&b| b == b'\n').filter(|l| !l.is_empty()) {
            let mut p = 0;
            let j = parse(line, &mut p);
            raws.insert(j.get("loop").unwrap().num() as u32, (unhex(j.get("raw").unwrap().str()), unhex(j.get("type").unwrap().str())));
        }

        let mut failures: Vec<String> = Vec::new();
        let mut compared_queries = 0usize;
        let mut path_calls = 0usize;
        for call in &calls {
            let tag = format!("loop {}", call.loop_no);
            if call.matched != call.mesh_queries().len() {
                failures.push(format!("{tag}: only {} of {} mesh queries found in queries.bin", call.matched, call.mesh_queries().len()));
                continue;
            }
            // mesh, layer, ring
            let mut mesh = NavMesh::new();
            assert!(mesh.load_live_bytes(call.mesh_raw.as_ref().unwrap()), "mesh does not load");
            let mut layers = HashMap::new();
            layers.insert(call.layer_id, call.layer.clone().unwrap());
            let first_slot = u32::from_le_bytes(call.nested[0].ctx[4..8].try_into().unwrap());
            let mut ring = Ring::from_bytes(&[]);
            ring.bytes[0..4].copy_from_slice(&first_slot.to_le_bytes());
            // unit: previous loop's raw bytes with the recorded slice on top
            let (prev_raw, type_obj) = &raws[&(call.loop_no - 1)];
            let mut raw = prev_raw.clone();
            raw.resize(0x300, 0);
            raw[0xa0..0x100].copy_from_slice(&call.before);
            let mut unit = PlannerUnit { raw, type_obj: type_obj.clone(), path_scale };
            let mut ctx = RepathCtx {
                mesh: &mut mesh,
                layers: &layers,
                ring: &mut ring,
                codec: &codec,
                game_loop: 0,
                log: Vec::new(),
                stats: PathStats::default(),
            };
            let p5 = call.p5;
            if let Err(e) = repath(&mut ctx, &mut unit, call.layer_id, call.p3, call.p4, p5) {
                failures.push(format!("{tag}: unported branch reached: {e:?}"));
                continue;
            }
            let log = std::mem::take(&mut ctx.log);
            // nested queries
            let ours: Vec<&QueryRecord> = log.iter().filter(|q| q.rva != 0xa76440).collect();
            if ours.len() != call.nested.len() {
                failures.push(format!("{tag}: {} nested queries, the engine made {}", ours.len(), call.nested.len()));
            }
            let mut mesh_index = 0;
            for (q, n) in ours.iter().zip(&call.nested) {
                compared_queries += 1;
                let expect_slot = u32::from_le_bytes(n.ctx[4..8].try_into().unwrap());
                let mut bad = q.rva != n.rva || q.result != n.result || q.slot != expect_slot;
                match n.rva {
                    0xa76320 => bad |= q.pts != n.ins,
                    0xa78a30 => {
                        bad |= q.pts != n.ins || q.out != n.out || q.radius != call.radii[mesh_index];
                    }
                    0xa82690 => bad |= q.pts != n.ins || Some(q.radius) != n.radius,
                    _ => {}
                }
                if n.rva != 0xa7f320 {
                    mesh_index += 1;
                }
                if bad {
                    failures.push(format!("{tag}: query {:#x}: ours {q:?}, engine {n:?}", n.rva));
                }
            }
            // unit bytes
            if unit.raw[0xa0..0x100] != call.after[..] {
                let d: Vec<String> = (0..0x60)
                    .filter(|&i| unit.raw[0xa0 + i] != call.after[i])
                    .map(|i| format!("{:#x}: engine {:02x} ours {:02x}", 0xa0 + i, call.after[i], unit.raw[0xa0 + i]))
                    .collect();
                failures.push(format!("{tag}: unit bytes differ: {d:?}"));
            }
            if let Some((after_raw, _)) = raws.get(&call.loop_no) {
                if unit.raw[0xd0..0xe8] != after_raw[0xd0..0xe8] {
                    failures.push(format!("{tag}: +0xd0..0xe8 differ from the raw unit of the loop"));
                }
            }
            // path request and ring slot
            for q in log.iter().filter(|q| q.rva == 0xa7f320) {
                path_calls += 1;
                let rec = paths.iter().find(|p| p.loop_no == call.loop_no && p.slot == q.slot && p.id == call.layer_id);
                let Some(rec) = rec else {
                    failures.push(format!("{tag}: no NVQA record for the path search"));
                    continue;
                };
                let req = q.request.as_ref().unwrap();
                let want = &rec.req;
                if (req.from, req.to, req.radius, req.clearance, req.limit, req.scale)
                    != (want.from, want.to, want.radius, want.clearance, want.limit, want.scale)
                {
                    failures.push(format!("{tag}: path request {req:?} != recorded {want:?}"));
                }
                let slot = q.slot;
                let wp = 0x124 + slot as usize * 0x10;
                let blk = Ring::block_offset(slot);
                let masked = |i: usize| i >= blk + 0x2d && i < blk + 0x30 || i >= blk + 0x34 && i < blk + 0x38;
                let mut diffs: Vec<usize> = (wp..wp + 0x10).filter(|&i| ring.bytes[i] != rec.after[i]).collect();
                diffs.extend((blk..blk + 0x40).filter(|&i| !masked(i) && ring.bytes[i] != rec.after[i]));
                if ring.bytes[4 + slot as usize] != rec.after[4 + slot as usize] {
                    diffs.push(4 + slot as usize);
                }
                if ring.bytes[0..4] != rec.after[0..4] {
                    diffs.push(0);
                }
                if !diffs.is_empty() {
                    failures.push(format!("{tag}: ring bytes differ at {diffs:x?}"));
                }
            }
        }
        eprintln!(
            "{} calls, {compared_queries} nested queries compared, {path_calls} path searches, {} failures",
            calls.len(),
            failures.len()
        );
        for f in &failures {
            eprintln!("  {f}");
        }
        assert!(failures.is_empty(), "planner differs from the engine");
    }

    #[test]
    fn pair_codec_round_trips() {
        let table: Vec<u32> = (0..4096u32).map(|i| i.wrapping_mul(0x9e37_79b9) ^ (i << 7)).collect();
        let c = PointCodec { variant: 14, key: 0x1234_5678, table };
        for p in [(0, 0), (129024, 409600), (-5, 77), (i32::MAX, i32::MIN)] {
            assert_eq!(c.pair_decode(c.pair_encode(p)), p);
            assert_eq!(c.get(c.set(p)), p);
        }
    }
}

/// `0x98acf0(shape, &position, &point, reach)`: whether `point` is within `reach` of the footprint `shape` placed
/// at `position` (snapped to 1/8 cell: `(p + 0x100) & !0x1ff`). Outside the shape's radius plus `reach`: no. A
/// shape without points, a point within `reach` of the centre or inside the polygon (`0x98ac00`): yes. Else yes
/// when some segment comes within `reach`: its far end when the projection is behind it, otherwise the distance
/// of the line, compared as the code does (squared, `>> 8` / `>> 16` scaled).
pub fn footprint_within(shape: &crate::navmesh::NavShape, position: (i32, i32), point: (i32, i32), reach: i32) -> bool {
    let x = point.0.wrapping_sub(position.0.wrapping_add(0x100) & !0x1ff);
    let y = point.1.wrapping_sub(position.1.wrapping_add(0x100) & !0x1ff);
    let distance = (i64::from(x) * i64::from(x)).wrapping_add(i64::from(y) * i64::from(y)) as u64;
    let outer = i64::from(shape.radius.wrapping_add(reach));
    if ((outer * outer) as u64) < distance {
        return false;
    }
    let reach2 = i64::from(reach) * i64::from(reach);
    if shape.points.is_empty() || distance <= reach2 as u64 || footprint_contains(shape, (x, y)) {
        return true;
    }
    let point_at = |index: u32| shape.points.get(index as usize).copied().unwrap_or_default();
    for segment in &shape.segments {
        let (to, from) = (point_at(segment.to), point_at(segment.from));
        let ty = to.1.wrapping_sub(y);
        let tx = to.0.wrapping_sub(x);
        let ey = i64::from(ty.wrapping_sub(from.1).wrapping_add(y));
        let ex = i64::from(tx.wrapping_sub(from.0).wrapping_add(x));
        let (ty, tx) = (i64::from(ty), i64::from(tx));
        let dot = ey.wrapping_mul(ty).wrapping_add(ex.wrapping_mul(tx));
        let end = tx.wrapping_mul(tx).wrapping_add(ty.wrapping_mul(ty));
        if dot <= 0 {
            if end as u64 <= reach2 as u64 {
                return true;
            }
            continue;
        }
        let length = ex.wrapping_mul(ex).wrapping_add(ey.wrapping_mul(ey));
        if dot > length {
            continue;
        }
        let excess = end.wrapping_sub(reach2);
        if excess <= 0 {
            return true;
        }
        let length = (length as u64 >> 16) as u32;
        let projection = i64::from((dot as u64 >> 8) as u32 as i32);
        let high = ((excess as u64 >> 0x1c) as u32).wrapping_mul(length);
        let low = (excess as u64 & 0xfff_ffff) as i64 * i64::from(length as i32);
        let scaled = (u64::from(high) << 0x1c).wrapping_add(low as u64);
        if projection.wrapping_mul(projection) as u64 >= scaled {
            return true;
        }
    }
    false
}

/// `0x98ac00(shape, &offset)`: the parity of the segments a ray from `offset` crosses; under 3 points, outside.
fn footprint_contains(shape: &crate::navmesh::NavShape, (x, y): (i32, i32)) -> bool {
    if shape.points.len() < 3 {
        return false;
    }
    let point_at = |index: u32| shape.points.get(index as usize).copied().unwrap_or_default();
    let mut crossings = 0u32;
    for segment in &shape.segments {
        let (to, from) = (point_at(segment.to), point_at(segment.from));
        let (tx, ty) = (to.0.wrapping_sub(x), to.1.wrapping_sub(y));
        let (fx, fy) = (from.0.wrapping_sub(x), from.1.wrapping_sub(y));
        let a = ((i64::from(fx) * i64::from(ty)) >> 12) as i32;
        let b = ((i64::from(fy) * i64::from(tx)) >> 12) as i32;
        if fy <= 0 && ty > 0 && b < a || fy > 0 && ty <= 0 && b > a {
            crossings += 1;
        }
    }
    crossings & 1 != 0
}

#[cfg(test)]
mod footprint_tests {
    use super::footprint_within;
    use crate::navmesh::{NavShape, ShapeSegment};

    #[test]
    fn square_footprint_reach() {
        // A 2x2 cell square around the origin (20.12), segments counter-clockwise.
        let points = vec![(-0x1000, -0x1000), (0x1000, -0x1000), (0x1000, 0x1000), (-0x1000, 0x1000)];
        let segments = (0..4).map(|i| ShapeSegment { from: i, to: (i + 1) % 4, word: 0 }).collect();
        let shape = NavShape { kind: 0, radius: 0x16a1, points, segments };
        assert!(footprint_within(&shape, (0, 0), (0x800, 0x800), 0)); // inside
        assert!(footprint_within(&shape, (0, 0), (0x1800, 0), 0x900)); // 0x800 from the edge
        assert!(!footprint_within(&shape, (0, 0), (0x1800, 0), 0x700));
        assert!(!footprint_within(&shape, (0, 0), (0x4000, 0x4000), 0x1000)); // beyond radius + reach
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
