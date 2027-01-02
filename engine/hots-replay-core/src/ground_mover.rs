//! The ground mover `0xb816f0(unit)` of Base98785 around its velocity step: the layer of the tick (`0xa84f50` →
//! `0xa780f0`), the repath `0xb83810` ([`crate::navmesh_planner::repath`]), the velocity step
//! ([`crate::engine_mover::ground_velocity_step`]) with the avoidance `0xb7b3d0`, the progress counter `+0xf8` /
//! progress point `+0xe8`, the map clamp `0x9805f0`, the turn of a just ordered unit and the tail `0xb88fb0`.
//!
//! Source: the decompilation of `0xb816f0` (`.codex-local/briefs/w7move/b816f0.c`), `0xb7b3d0`
//! (`b7b3d0.c`), `0xb88fb0`, the query handles `0xa73a10` / `0xa73a70` / `0xa73ad0` (each takes the next ring slot).
//!
//! The unit is the engine object (`PlannerUnit::raw`, offsets as in the engine, points through the codec). The mover
//! never writes the position `+0x60`: it leaves the shift of the tick in `+0x74` (clamped to the map) for the crowd
//! pass `0xb855b0`.
//!
//! Not ported (each returns [`Unported`]): a unit target (`+0xc8 & 0x20`: lead, footprint, the target's radius),
//! another type object than `+0x18` (`+0x39 & 0x80` for the planner, `+0x3a & 2` for the lateral limit), the
//! stuck threshold between 0x20 and 0x80
//! for ordinary movers (order target comparison), queued successors and tail behavior modifiers.

use crate::engine_math::{atan2, isqrt64, mul, normalize};
use crate::engine_mover::{ground_velocity_step, integrate, AvoidanceIntervals, MoverInput};
use crate::navmesh::NavMesh;
use crate::navmesh_layer::{LayerDesc, LayerTable};
use crate::navmesh_path::{PathStats, Ring};
use crate::navmesh_planner::{repath, PlannerUnit, PointCodec, RepathCtx, Unported};
use std::collections::HashMap;

/// The engine state the mover works on (besides the unit).
pub struct MoverWorld<'a> {
    /// Mesh B (`[0x33aae68] + 0x24818`).
    pub mesh: &'a mut NavMesh,
    /// The manager's layer slots (`0xa780f0`).
    pub layers: &'a mut LayerTable,
    /// The low byte of the manager `+0` (the change counter): the high byte of every layer id.
    pub nav_counter: u8,
    /// The manager `+0x388`.
    pub word_388: u32,
    /// The query ring `[0x36351a8]`.
    pub ring: &'a mut Ring,
    pub codec: &'a PointCodec,
    /// `0x980420()`.
    pub game_loop: i32,
    /// `0x97ac40()`: the map object's `+0xc8` / `+0xcc` (the clamp of `0x9805f0`).
    pub map_size: [i32; 2],
    pub stats: PathStats,
}

/// What the mover reads outside the unit and its type object.
pub struct MoverInfo {
    /// The layer description `0xa84f50` builds for the unit.
    pub layer: LayerDesc,
    /// `(link & ~0x1f) + 0xdf & 0x80` of the unit's `+0x18` link: `FlagArray[TurnBeforeMove]` (EUnitFlag 31).
    pub turn_before_move: bool,
    /// `(type + 0x48 | unit + 0x2e4) & !unit + 0x2e8`: the collision mask the avoidance `0xb7b3d0` tests.
    pub collision_mask: u32,
}

/// What [`ground_move`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoverOutcome {
    /// Inside the arrival radius of the target: `+0xa3 = 11`, the velocity slowed, nothing integrated.
    Arrived,
    /// The velocity `+0x74` is the shift of this tick.
    Moved,
    /// The turn of a just ordered unit was larger than its rate: facing turned, `+0x74 = 0`, `+0xa3 = 5`.
    Turned,
}

fn i32_at(b: &[u8], o: usize) -> i32 {
    i32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}

/// `0x828f80(unit)`: type `+0xf4` when `+0x39 & 6`, else `+0xf0`.
fn unit_radius(unit: &PlannerUnit) -> i32 {
    i32_at(&unit.type_obj, if unit.u8(0x39) & 6 != 0 { 0xf4 } else { 0xf0 })
}

fn d2(a: (i32, i32), b: (i32, i32)) -> u64 {
    let dx = i64::from(a.0.wrapping_sub(b.0));
    let dy = i64::from(a.1.wrapping_sub(b.1));
    (dx * dx).wrapping_add(dy * dy) as u64
}

/// Point-order avoidance after repath and before the velocity blend.
pub struct AvoidanceSearch<'a> {
    pub center: [i32; 2],
    pub reach: i32,
    pub velocity: [i32; 2],
    direction: [i32; 2],
    position: [i32; 2],
    waypoint: [i32; 2],
    target: [i32; 2],
    max_speed: i32,
    inner: i32,
    remaining: u8,
    intervals: AvoidanceIntervals,
    growth: i32,
    blocked: &'a mut dyn FnMut([i32; 2]) -> bool,
}

fn sub(a: [i32; 2], b: [i32; 2]) -> [i32; 2] {
    [a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1])]
}

fn length_sq([x, y]: [i32; 2]) -> i64 {
    i64::from(x).pow(2).wrapping_add(i64::from(y).pow(2))
}

fn fixed_sq([x, y]: [i32; 2]) -> i32 {
    mul(x, x).wrapping_add(mul(y, y))
}

fn cross(a: [i32; 2], b: [i32; 2]) -> i32 {
    mul(a[0], b[1]).wrapping_sub(mul(a[1], b[0]))
}

impl AvoidanceSearch<'_> {
    /// 0xb7b3d0 after 0xb7c4c0. Returns true once three candidates have been spent.
    /// A target is supplied for neighbours in move state 10 only.
    pub fn consider(&mut self, pos: [i32; 2], velocity: [i32; 2], moving_target: Option<[i32; 2]>,
                    pair_radius: i32, sum_radii: i32) -> bool {
        let delta = sub(pos, self.position);
        let goal = sub(self.target, self.position);
        let r = pair_radius - 0x100;
        let r2 = i64::from(r).pow(2);
        if self.waypoint == self.target {
            if length_sq(sub(goal, delta)) < r2 {
                if length_sq(sub(delta, self.velocity)) < r2 {
                    self.growth = self.growth.wrapping_add(r * 2);
                }
                return false;
            }
            if length_sq(goal) < length_sq(delta) {
                return false;
            }
        }
        self.remaining -= 1;
        // 0xb7daa0: movers converging on virtually the same destination.
        if let Some(t) = moving_target {
            if fixed_sq(sub(self.target, t)).wrapping_mul(50)
                <= fixed_sq(sub(t, pos)).wrapping_add(fixed_sq(goal)) {
                return self.remaining == 0;
            }
        }

        // 0xb7ab10 and 0xb7afc0 share the predicted position and segment gates.
        let d = self.direction;
        let p = [delta[0] + velocity[0], delta[1] + velocity[1]];
        let along = mul(d[0], p[0]).wrapping_add(mul(d[1], p[1]));
        let wp = sub(self.waypoint, self.position);
        let dist2 = length_sq(p);
        if along <= 0 || along > self.max_speed * 16 + r || dist2 == 0
            || (dist2 > r2 && dist2 > length_sq(wp) && length_sq(sub(wp, p)) > r2) {
            return self.remaining == 0;
        }
        if self.intervals.count == 0 && velocity != [0, 0] {
            let lateral = sub([mul(d[0], along), mul(d[1], along)], p);
            let distance = isqrt64(length_sq(lateral) as u64) as i32;
            if distance < r {
                let width = pair_radius + 0x100;
                let fraction = ((i64::from(width - distance) << 12) / i64::from(width)) as i32;
                let axis = if i64::from(d[0]) * i64::from(p[1]) < i64::from(d[1]) * i64::from(p[0]) {
                    [-d[1], d[0]]
                } else {
                    [d[1], -d[0]]
                };
                let out = axis.map(|v| mul(mul(v, fraction), self.max_speed));
                if out != [0, 0] && (cross(velocity, delta) ^ cross(out, delta)) >= 0 {
                    self.intervals.insert([0, sum_radii * 4]);
                }
            }
        }
        // Test the side points about the current position, not the predicted one.
        let center = cross(d, p);
        let (mut lo, mut hi) = (center - r, center + r);
        let across = [mul(-d[1], r), mul(d[0], r)];
        if hi > 0 && (self.blocked)([pos[0] + across[0], pos[1] + across[1]]) {
            hi = (self.inner + r) * 4;
        }
        if lo < 0 && (self.blocked)(sub(pos, across)) {
            lo = -(self.inner + r) * 4;
        }
        self.intervals.insert([lo, hi]);
        self.remaining == 0
    }
}

#[test]
fn edge_projection_converts_packed_vertices_to_fixed_points() {
    let a = 2 | (3 << 12);
    let b = 6 | (3 << 12);
    assert_eq!(edge_projection((1024, 880), a, b), (1024, 768));
    assert_eq!(edge_projection((0, 0), a, b), (512, 768));
    assert_eq!(edge_projection((2000, 0), a, b), (1536, 768));
}

fn edge_projection(p: (i32, i32), lo: u32, hi: u32) -> (i32, i32) {
    use crate::navmesh::{vx, vy};
    let (a, b) = ((vx(lo) << 8, vy(lo) << 8), (vx(hi) << 8, vy(hi) << 8));
    let (dx, dy) = ((b.0 - a.0) >> 8, (b.1 - a.1) >> 8);
    let dot = i64::from(p.0 - a.0) * i64::from(dx) + i64::from(p.1 - a.1) * i64::from(dy);
    let square = i64::from(dx * dx + dy * dy);
    if dot <= 0 { return a; }
    if dot >= square * 256 { return b; }
    let scale = (dot / square) as i32;
    (a.0 + scale * dx, a.1 + scale * dy)
}

/// `0xb816f0(unit)` for a ground unit without a unit target. `neighbours` is the grid search of
/// the avoidance (`0x9a8450` with `+0x2c |= 0x70000000`, `+0x30 &= 0x8fffffff`, `+0x44 = 1`, the unit itself
/// excluded by `0x9a8d40`). It sees the blended velocity before integration.
pub fn ground_move(
    w: &mut MoverWorld,
    unit: &mut PlannerUnit,
    info: &MoverInfo,
    neighbours: &mut dyn FnMut(&mut AvoidanceSearch<'_>) -> Result<(), Unported>,
) -> Result<MoverOutcome, Unported> {
    ground_move_with_contacts(w, unit, info, neighbours, &mut |_, _| {
        Err(Unported("0xb82fce: missing destination contact search"))
    })
}

/// The additional circle search at 0xb82fce counts bodies occupying the
/// destination. Its area sum uses the padded radius, not the avoidance radius.
pub fn ground_move_with_contacts(
    w: &mut MoverWorld,
    unit: &mut PlannerUnit,
    info: &MoverInfo,
    neighbours: &mut dyn FnMut(&mut AvoidanceSearch<'_>) -> Result<(), Unported>,
    contacts: &mut dyn FnMut([i32; 2], i32) -> Result<i64, Unported>,
) -> Result<MoverOutcome, Unported> {
    if unit.u8(0x39) & 0x80 != 0 || unit.u8(0x3a) & 2 != 0 {
        return Err(Unported("0xb816f0: type object other than +0x18 (+0x39 & 0x80 or +0x3a & 2)"));
    }
    if unit.u8(0xc8) & 0x20 != 0 {
        return Err(Unported("0xb816f0: unit target (+0xc8 & 0x20)"));
    }
    let codec = w.codec;
    // 0xb81720..: the state is raised to 10, +0x3b bit 2 cleared.
    let entry = unit.u8(0xa3);
    if entry < 10 {
        unit.set_u8(0xa3, 10);
    }
    unit.set_u8(0x3b, unit.u8(0x3b) & 0xfb);
    let old_velocity = [unit.i32(0x74), unit.i32(0x78)];
    // The reach: +0xfc, plus the unit radius when +0xfc != 0 and +0x42 & 4.
    let fc = unit.i32(0xfc);
    let mut reach = fc;
    if fc != 0 && unit.u8(0x42) & 4 != 0 {
        reach = reach.wrapping_add(unit_radius(unit));
    }
    let arrival = unit.i32(0x100).wrapping_sub(fc).wrapping_add(reach);
    // 0xa84f50 -> 0xa780f0: the layer of this tick, then the repath on it.
    let (code, layer_id) = w.layers.acquire(w.nav_counter, &info.layer);
    if code != 3 {
        return Err(Unported("0xa780f0: the unit's layer description does not build a layer"));
    }
    let layer = w.layers.get(layer_id, w.word_388).ok_or(Unported("layer id equals the manager +0x388"))?.clone();
    let before_repath = unit.u8(0xa3);
    let layers = HashMap::from([(layer_id, layer)]);
    {
        let mut ctx = RepathCtx {
            mesh: &mut *w.mesh,
            layers: &layers,
            ring: &mut *w.ring,
            codec,
            game_loop: w.game_loop,
            log: Vec::new(),
            stats: std::mem::take(&mut w.stats),
        };
        let result = repath(&mut ctx, unit, layer_id, 0, i32::from(entry), reach);
        w.stats = std::mem::take(&mut ctx.stats);
        result?;
    }
    let after_repath = unit.u8(0xa3);

    let position = codec.get(unit.w(0x60));
    let target = codec.get(unit.w(0xd0));
    let waypoint = codec.pair_decode(unit.w(0xd8));
    let lateral = i32_at(&unit.type_obj, 0xac).wrapping_mul(4);
    let normalize_flag = unit.u8(0x3b) & 1 != 0 || unit.u8(0x3a) & 0x80 != 0;
    let input = MoverInput {
        velocity: old_velocity,
        position: [position.0, position.1],
        waypoint: [waypoint.0, waypoint.1],
        target: [target.0, target.1],
        state: entry,
        arrival_radius: arrival,
        max_speed: unit.i32(0x10c),
        acceleration: unit.i32(0x110),
        deceleration: unit.i32(0x114),
        stops_instantly: unit.u8(0x3a) & 0x40 != 0,
        lateral_limit: lateral,
        normalize_avoidance: normalize_flag,
    };

    // 0xb7b3d0(unit, &out, target unit): only with a collision mask, and not for a unit with +0x3b & 1 that has
    // made progress (+0xf8 == 0); the velocity it sees is the blended one (stored in +0x74 by then).
    let mut avoidance_error = None;
    let avoid_f8 = unit.u32(0xf8);
    let avoid_3b = unit.u8(0x3b);
    let radius = unit_radius(unit);
    let max_speed = unit.i32(0x10c);
    let inner = i32_at(&unit.type_obj, if unit.u8(0x39) & 6 != 0 { 0xfc } else { 0xf8 });
    let mut growth = 0;
    let step = {
        let layer_table = &mut *w.layers;
        let ring = &mut *w.ring;
        let (counter, desc) = (w.nav_counter, &info.layer);
        let avoidance = |velocity: [i32; 2]| -> i32 {
            if info.collision_mask == 0 || (avoid_3b & 1 != 0 && avoid_f8 == 0) {
                return 0;
            }
            let mut n = velocity;
            if normalize(&mut n) == 0 {
                return 0;
            }
            // 0xa84f50 (the layer id goes to the handle only) and the handle 0xa73ad0.
            layer_table.acquire(counter, desc);
            take_slot(ring);
            let two_r = radius.wrapping_mul(2);
            let centre = [
                ((i64::from(n[0]) * i64::from(two_r)) >> 12) as i32 + position.0,
                ((i64::from(n[1]) * i64::from(two_r)) >> 12) as i32 + position.1,
            ];
            let mut query = AvoidanceSearch {
                center: centre, reach: two_r.wrapping_add(max_speed), velocity, direction: n,
                position: position.into(), waypoint: waypoint.into(), target: target.into(),
                max_speed, inner, remaining: 3, intervals: AvoidanceIntervals::default(), growth: 0,
                blocked: &mut |p| crate::navmesh_planner::area_blocked(w.mesh, &layers[&layer_id], p.into(), inner),
            };
            match neighbours(&mut query) {
                Ok(()) => {
                    growth = query.growth;
                    query.intervals.side()
                }
                Err(e) => {
                    avoidance_error = Some(e);
                    0
                }
            }
        };
        ground_velocity_step(input, avoidance)
    };
    if let Some(e) = avoidance_error {
        return Err(e);
    }
    unit.set_u32(0x100, unit.u32(0x100).wrapping_add(growth as u32));

    if !step.integrate {
        // Arrived: 0xb81a6b.. writes the state and the slowed velocity, then the tail.
        unit.set_u8(0xa3, 11);
        unit.set_u32(0x74, step.velocity[0] as u32);
        unit.set_u32(0x78, step.velocity[1] as u32);
        tail(unit, entry, old_velocity)?;
        return Ok(MoverOutcome::Arrived);
    }
    // The state: 11 when braking; a unit that entered in state 11 leaves it (0xb81891); else the repath's value.
    let state = if step.state == 11 {
        11
    } else if before_repath == 11 && after_repath == 11 {
        10
    } else {
        after_repath
    };
    unit.set_u8(0xa3, state);
    unit.set_u32(0x74, step.velocity[0] as u32);
    unit.set_u32(0x78, step.velocity[1] as u32);
    if step.clears_stops_instantly {
        unit.set_u8(0x3a, unit.u8(0x3a) & 0xbf);
    }

    // 0xb8232e: two query handles (0xa73a10, 0xa73a70) on the tick's layer, then the progress counter.
    take_slot(w.ring);
    take_slot(w.ring);
    let mut f8 = unit.u32(0xf8).wrapping_add(1);
    let goal = codec.pair_decode(unit.w(0xe0));
    let reference = if goal == target { target } else { waypoint };
    let progress = codec.get(unit.w(0xe8));
    if d2(position, reference) < d2(progress, reference) {
        unit.set_w(0xe8, codec.set(position));
        if f8 == 1 && fc < unit.i32(0x100) && unit.u8(0x3a) & 0x80 == 0 && unit.u8(0x3b) & 1 == 0 {
            // The navigation clearance radius (type +0xf8) and the collision
            // radius subtracted from the arrival window (+0xf0) may differ.
            if !crate::navmesh_query::target_obstructed(w.mesh, &layers[&layer_id], target, unit.radius()) {
                let smaller = unit.i32(0x100).wrapping_sub(unit_radius(unit)).max(fc);
                unit.set_u32(0x100, smaller as u32);
            }
        }
        f8 = 0;
    } else if unit.u8(0xf0) == 0 {
        if progress == position {
            f8 = f8.wrapping_add(7);
        }
    } else {
        unit.set_u8(0xf0, 0);
    }
    unit.set_u32(0xf8, f8);
    // 0xb82a73: single point order, no queued successor. The comparison
    // uses the current waypoint, not the unit position. 0x9961b0 spreads
    // the clearance and occupancy searches over eight phases.
    if normalize_flag && waypoint == target && (w.game_loop - (unit.u32(0x10) >> 22) as i32) & 7 == 0 {
        let layer = &layers[&layer_id];
        let mut dest = target;
        if unit.i32(0x100) == 0 {
            use crate::navmesh_query::{point_passable, push_to_clearance, segment_clear_edge};
            if !point_passable(w.mesh, layer, target) {
                if let Err((hi, lo)) = segment_clear_edge(w.mesh, layer, position, target) {
                    // 0xa7a050 returns the low vertex first.
                    dest = edge_projection(target, lo, hi);
                    unit.set_w(0xd0, codec.set(dest));
                }
            }
            let (changed, pushed) = push_to_clearance(w.mesh, layer, dest, inner);
            if changed && pushed != dest {
                dest = pushed;
                unit.set_w(0xd0, codec.set(dest));
                unit.set_w(0xd8, codec.pair_encode(dest));
                unit.set_w(0xe0, codec.pair_encode(dest));
            }
        }
        let limit = arrival + radius * 10;
        if d2(position, dest) <= (i64::from(limit) * i64::from(limit)) as u64 {
            let area = i64::from(radius).pow(2) >> 12;
            let cap = area.max(i64::from(arrival).pow(2) >> 12);
            let extra = contacts(dest.into(), radius + arrival)?;
            if cap > 0 && area + extra > cap {
                let steps = (area + extra - 1) / cap;
                unit.set_u32(0x100, unit.u32(0x100).wrapping_add((steps * i64::from(radius)) as u32));
            }
        }
    }
    // A single Move order (vtable 0x26ea890, 0xb47a10 returns class
    // 0xc) takes the false branch of 0xb7da50: no successor. This
    // threshold is independent of the staggered clearance search.
    let threshold = if normalize_flag {
        0x40
    } else if f8 > 0x20 && f8 <= 0x80 {
        return Err(Unported("0xb816f0: stuck threshold needs the order target's point (0x63e130)"));
    } else {
        0x80
    };
    if f8 > threshold {
        let grown = unit.i32(0x100).wrapping_add(radius);
        unit.set_u32(0x100, grown as u32);
    }

    // 0x9805f0: position + velocity clamped to the map; the velocity becomes the shift.
    let velocity = [unit.i32(0x74), unit.i32(0x78)];
    let (_, shift) = integrate([position.0, position.1], velocity, w.map_size);
    unit.set_u32(0x74, shift[0] as u32);
    unit.set_u32(0x78, shift[1] as u32);

    // The turn of a just ordered unit (TurnBeforeMove): toward the shift, at most +0x11c per tick.
    let mut outcome = MoverOutcome::Moved;
    if info.turn_before_move && entry == 9 && (shift[0] != 0 || shift[1] != 0) {
        let old = unit.i32(0x7c);
        let mut facing = atan2(shift[0] as u32, shift[1].wrapping_neg() as u32) as i32;
        let turn = ((facing.wrapping_sub(old).wrapping_sub(1)).wrapping_mul(0x20000) >> 0x11).wrapping_add(1);
        let sign = turn >> 31;
        let size = (sign ^ turn).wrapping_sub(sign);
        let mut rate = unit.i32(0x11c);
        if rate < size {
            if size < rate.wrapping_mul(2) {
                rate = size / 2;
            }
            facing = (((sign ^ rate).wrapping_sub(sign).wrapping_add(old)).wrapping_mul(0x20000).wrapping_sub(0x20000)
                >> 0x11)
                .wrapping_add(1);
            unit.set_u32(0x7c, facing as u32);
            unit.set_u32(0x74, 0);
            unit.set_u32(0x78, 0);
            unit.set_u8(0xa3, 5);
            unit.set_u32(0xf8, 0);
            outcome = MoverOutcome::Turned;
        } else {
            unit.set_u32(0x7c, facing as u32);
        }
        if facing != old {
            unit.set_u8(0x39, unit.u8(0x39) | 0x10);
        }
    }
    tail(unit, entry, old_velocity)?;
    Ok(outcome)
}

/// `0x980710(&point, k)`: each axis clamped to `[lo, hi - 1]` of the rectangle `{x0, y0, x1, y1}` of player `k`
/// (game `+0xe0 + k * 0x10`, fixed point).
pub fn snap_to_rect(point: (i32, i32), rect: [i32; 4]) -> (i32, i32) {
    let clamp = |v: i32, lo: i32, hi: i32| {
        let span = hi.wrapping_sub(1).wrapping_sub(lo);
        lo.wrapping_add(v.wrapping_sub(lo).max(0).min(span))
    };
    (clamp(point.0, rect[0], rect[2]), clamp(point.1, rect[1], rect[3]))
}

/// `0xb7ff30(unit, target, a, b, c, flags)` for a point target of a unit without a mover object (`+0x1d0 == 0`)
/// that is not blocked ([`crate::move_target::unit_target`]): `+0x3b` bit 2 and `+0x3f` bit 4 cleared, the flags'
/// bits 0..2 into `+0x3a` bit 6, `+0x40` bit 6, `+0x42` bit 2, the target `+0xd0`; the unit's point `here` snapped
/// (`0x980710` with the owner's rectangle `snap_rect`): unchanged, the goal is the target snapped the same way, else
/// the target clamped to the map (`0x9805f0`); `+0xd0` the goal, `+0xd8` / `+0xe0` the pair hashes of `here` and the
/// goal, `a`, `b`, `c` into `+0xfc..`, `+0xa3 = 9`, `+0xe8 = here`, `+0xf4 = 0`, `+0xf0 = 1`, `+0xf1` raised (0 wraps
/// to 1): the result. The target struct `+0xa8` is not modelled (its point is the order's target).
/// `None` when the unit refuses the target (`+0x4d` > 0 or `+0x3b & 0x40`, with `+0x4e` > 0, `+0x3b & 0x80` or
/// `+0x43 & 2`).
pub fn point_target(
    codec: &PointCodec,
    unit: &mut PlannerUnit,
    point: (i32, i32),
    abc: [u32; 3],
    flags: u32,
    snap_rect: [i32; 4],
    map_size: [i32; 2],
) -> Result<Option<u8>, Unported> {
    if unit.w(0x1d0) != [0, 0] {
        return Err(Unported("0xb7ff30: a unit with a mover object (+0x1d0)"));
    }
    let blocked = unit.u8(0x4d) as i8 > 0 || unit.u8(0x3b) & 0x40 != 0;
    if blocked && (unit.u8(0x4e) as i8 > 0 || unit.u8(0x3b) & 0x80 != 0 || unit.u8(0x43) & 2 != 0) {
        return Ok(None);
    }
    unit.set_u8(0x3b, unit.u8(0x3b) & 0xfb);
    unit.set_u8(0x3f, unit.u8(0x3f) & 0xef);
    let bit = |v: u8, on: bool, b: u8| if on { v | b } else { v & !b };
    unit.set_u8(0x3a, bit(unit.u8(0x3a), flags & 1 != 0, 0x40));
    unit.set_u8(0x40, bit(unit.u8(0x40), flags & 2 != 0, 0x40));
    unit.set_u8(0x42, bit(unit.u8(0x42), flags & 4 != 0, 4));
    let here = codec.get(unit.w(0x60));
    let goal = if snap_to_rect(here, snap_rect) == here {
        snap_to_rect(point, snap_rect)
    } else {
        (point.0.clamp(0, map_size[0] - 1), point.1.clamp(0, map_size[1] - 1))
    };
    unit.set_w(0xd0, codec.set(goal));
    unit.set_w(0xd8, codec.pair_encode(here));
    unit.set_w(0xe0, codec.pair_encode(goal));
    unit.set_u32(0xfc, abc[0]);
    unit.set_u32(0x100, abc[1]);
    unit.set_u32(0x104, abc[2]);
    unit.set_u8(0xa3, 9);
    unit.set_w(0xe8, codec.set(here));
    unit.set_w(0xf4, [0, 0]);
    unit.set_u8(0xf0, 1);
    let count = unit.u8(0xf1).wrapping_add(1);
    let count = if count == 0 { 1 } else { count };
    unit.set_u8(0xf1, count);
    Ok(Some(count))
}

/// `0xa73a10` / `0xa73a70` / `0xa73ad0`: the next ring slot (flag byte cleared, counter + 1 modulo 0x20).
fn take_slot(ring: &mut Ring) {
    let b = &mut ring.bytes;
    let slot = u32::from_le_bytes(b[0..4].try_into().unwrap());
    b[4 + slot as usize] = 0;
    b[0..4].copy_from_slice(&((slot + 1) & 0x1f).to_le_bytes());
}

/// `0xb88fb0(unit, entry state, &velocity before)`: for a unit that started moving this tick (state 9 on entry, now
/// above 9, a non-zero velocity, and before it either no velocity or `+0x3f & 8` without `+0x3f & 4`), the
/// behavior modifiers of `+0x148` (`+0x156 & 0x80`, `0x1348e90`) list units it moves along; without them it does
/// nothing.
fn tail(unit: &PlannerUnit, entry: u8, before: [i32; 2]) -> Result<(), Unported> {
    let moving = unit.i32(0x74) != 0 || unit.i32(0x78) != 0;
    let started = before == [0, 0] || (unit.u8(0x3f) & 8 != 0 && unit.u8(0x3f) & 4 == 0);
    if entry == 9 && unit.u8(0xa3) > 9 && moving && started && unit.u8(0x156) & 0x80 != 0 {
        return Err(Unported("0xb88fb0: behavior modifiers +0x156 & 0x80 (0x1348e90)"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight_path(blocked: &mut dyn FnMut([i32; 2]) -> bool) -> AvoidanceSearch<'_> {
        AvoidanceSearch {
            position: [0, 0], velocity: [0x400, 0], direction: [0x1000, 0],
            center: [0x1000, 0], reach: 0x1400, target: [0x8000, 0], waypoint: [0x8000, 0],
            max_speed: 0x400, inner: 0x600, remaining: 3, intervals: AvoidanceIntervals::default(),
            growth: 0, blocked,
        }
    }

    #[test]
    fn avoidance_checks_both_sides_and_steers_away_from_blocked_edge() {
        let mut points = Vec::new();
        let mut blocked = |p: [i32; 2]| {
            points.push(p);
            p[1] < 0
        };
        let mut q = straight_path(&mut blocked);
        assert!(!q.consider([0x1000, 0x200], [0, 0], None, 0x900, 0x1000));
        assert_eq!(q.intervals.side(), 0xe00);
        assert_eq!(points, [[0x1000, 0xa00], [0x1000, -0x600]]);
    }

    #[test]
    fn avoidance_counts_converging_movers_but_skips_neighbours_past_the_goal() {
        let mut blocked = |_| panic!("no clearance test expected");
        let mut q = straight_path(&mut blocked);
        assert!(!q.consider([0xa000, 0], [0, 0], None, 0x900, 0x1000));
        assert_eq!(q.remaining, 3);
        for i in 1..=3 {
            assert_eq!(q.consider([i * 0x800, 0], [0x200, 0], Some(q.target), 0x900, 0x1000), i == 3);
        }
        assert_eq!(q.intervals.side(), 0);
    }

    #[test]
    fn avoidance_grows_arrival_radius_only_when_next_step_also_overlaps() {
        let mut blocked = |_| panic!("neighbour covers destination");
        let mut q = straight_path(&mut blocked);
        q.target = [0x1000, 0];
        q.waypoint = q.target;
        q.consider([0x1000, 0], [0, 0], None, 0x900, 0x1000);
        assert_eq!(q.growth, 0);
        q.consider([0xa00, 0], [0, 0], None, 0x900, 0x1000);
        assert_eq!(q.growth, 0x1000);
        assert_eq!(q.remaining, 3);
    }

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
    }

    /// The hero of `replay_join` (slot 51, player 1) walks loops 68..100 with this module: the orders of the replay
    /// through [`point_target`] (arguments `a = b = c = 0`, flags 4: the order chain is not ported, these are the
    /// values the raw unit shows), the layer of [`LayerDesc::for_unit`], the repath on mesh B as recorded before
    /// loop 68, the avoidance search empty, and the position advanced by the shift (the crowd pass `0xb855b0` with
    /// no other unit near). Every loop's position, velocity, state, the points `+0xd0` / `+0xd8` / `+0xe0` /
    /// `+0xe8` and the counters `+0xf0`, `+0xf1`, `+0xf8`, `+0xfc`, `+0x100` equal the raw unit of that loop.
    #[test]
    fn hero_walks_replay_join_68_100() {
        let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local");
        let (Ok(text), Ok(mesh_raw), Ok(codec_raw), Ok(block)) = (
            std::fs::read_to_string(format!("{base}/reports/hero-move-join-raw.txt")),
            std::fs::read(format!("{base}/sim-host/navq/meshB_68.bin")),
            std::fs::read(format!("{base}/sim-host/navp/codec.bin")),
            std::fs::read(format!("{base}/sim-host/navp/type_block.bin")),
        ) else {
            eprintln!("skipped: the hero recordings are missing");
            return;
        };
        let codec = PointCodec {
            variant: u32::from_le_bytes(codec_raw[0..4].try_into().unwrap()),
            key: u32::from_le_bytes(codec_raw[4..8].try_into().unwrap()),
            table: (0..4096).map(|i| u32::from_le_bytes(codec_raw[12 + 4 * i..16 + 4 * i].try_into().unwrap())).collect(),
        };
        let path_scale = u32::from_le_bytes(block[8..12].try_into().unwrap());
        let mut type_obj = Vec::new();
        let mut raws: HashMap<u32, Vec<u8>> = HashMap::new();
        let mut points: HashMap<u32, HashMap<String, (i32, i32)>> = HashMap::new();
        let mut orders: Vec<(u32, (i32, i32))> = Vec::new();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let f: Vec<&str> = line.split(' ').collect();
            match f[0] {
                "type" => type_obj = unhex(f[1]),
                "raw" => {
                    raws.insert(f[1].parse().unwrap(), unhex(f[2]));
                }
                "points" => {
                    let m = f[2..]
                        .iter()
                        .map(|kv| {
                            let (k, v) = kv.split_once('=').unwrap();
                            let (x, y) = v.split_once(',').unwrap();
                            (k.to_string(), (x.parse().unwrap(), y.parse().unwrap()))
                        })
                        .collect();
                    points.insert(f[1].parse().unwrap(), m);
                }
                "order" => {
                    assert_eq!(f[4], "524552", "flags 0x80108 only");
                    orders.push((f[1].parse().unwrap(), (f[2].parse().unwrap(), f[3].parse().unwrap())));
                }
                "update" => orders.push((f[1].parse().unwrap(), (f[2].parse().unwrap(), f[3].parse().unwrap()))),
                _ => panic!("bad line {line}"),
            }
        }
        // The recording's codec is the one of navp/codec.bin.
        for (lp, raw) in &raws {
            let unit = PlannerUnit { raw: raw.clone(), type_obj: type_obj.clone(), path_scale };
            assert_eq!(codec.get(unit.w(0x60)), points[lp]["60"], "codec of loop {lp}");
        }

        let mut mesh = NavMesh::new();
        assert!(mesh.load_live_bytes(&mesh_raw), "mesh does not load");
        let mut layers = LayerTable::new();
        let mut ring = Ring::from_bytes(&[]);
        let desc = LayerDesc::for_unit(0, 1, false, false, None).unwrap();
        let mut unit = PlannerUnit { raw: raws[&67].clone(), type_obj: type_obj.clone(), path_scale };
        let mask = (u32::from_le_bytes(type_obj[0x48..0x4c].try_into().unwrap()) | unit.u32(0x2e4)) & !unit.u32(0x2e8);
        // The engine's facing after the order is not atan2 of the shift (0x30d620 gives 0x25eb at loop 68, the unit has
        // 0x25c3): the mover's turn does not run for this hero; the facing is turned later in the tick (the crowd
        // pass 0xb855b0, not ported), so +0x7c is not compared.
        let info = MoverInfo { layer: desc, turn_before_move: false, collision_mask: mask };
        let mut failures = Vec::new();
        let mut searches = 0;
        for lp in 68..=100u32 {
            for &(_, point) in orders.iter().filter(|(at, _)| *at == lp) {
                // replay_join's map: playable [8, 24, 240, 182] cells (snapshot_07: every player's rectangle), 248 x 208.
                let rect = [8 << 12, 24 << 12, 240 << 12, 182 << 12];
                point_target(&codec, &mut unit, point, [0, 0, 0], 4, rect, [248 << 12, 208 << 12]).unwrap().unwrap();
            }
            if unit.u8(0xa3) < 8 {
                failures.push(format!("loop {lp}: the hero is not moving (state {})", unit.u8(0xa3)));
                break;
            }
            let mut world = MoverWorld {
                mesh: &mut mesh,
                layers: &mut layers,
                nav_counter: 0x49,
                word_388: 0,
                ring: &mut ring,
                codec: &codec,
                game_loop: lp as i32,
                map_size: [0x10_0000, 0x10_0000],
                stats: PathStats::default(),
            };
            let outcome = ground_move(&mut world, &mut unit, &info, &mut |_| {
                searches += 1;
                Ok(())
            });
            match outcome {
                Ok(MoverOutcome::Moved) => {
                    let p = codec.get(unit.w(0x60));
                    let next = (p.0.wrapping_add(unit.i32(0x74)), p.1.wrapping_add(unit.i32(0x78)));
                    unit.set_w(0x60, codec.set(next));
                }
                Ok(other) => failures.push(format!("loop {lp}: {other:?}")),
                Err(e) => {
                    failures.push(format!("loop {lp}: {e:?}"));
                    break;
                }
            }
            let want = &raws[&lp];
            let pts = &points[&lp];
            let mut diffs = Vec::new();
            for key in ["60", "d0", "e8"] {
                let o = usize::from_str_radix(key, 16).unwrap();
                let ours = codec.get(unit.w(o));
                if ours != pts[key] {
                    diffs.push(format!("+0x{key} {ours:?} want {:?}", pts[key]));
                }
            }
            for key in ["d8", "e0"] {
                let o = usize::from_str_radix(key, 16).unwrap();
                let ours = codec.pair_decode(unit.w(o));
                if ours != pts[key] {
                    diffs.push(format!("+0x{key} {ours:?} want {:?}", pts[key]));
                }
            }
            for (o, n) in [(0x74, 4), (0x78, 4), (0xa3, 1), (0xf0, 1), (0xf1, 1), (0xf8, 4), (0xfc, 4), (0x100, 4)] {
                if unit.raw[o..o + n] != want[o..o + n] {
                    diffs.push(format!("+{o:#x} {:02x?} want {:02x?}", &unit.raw[o..o + n], &want[o..o + n]));
                }
            }
            for (o, m) in [(0x3a, 0x40u8), (0x42, 4)] {
                if unit.raw[o] & m != want[o] & m {
                    diffs.push(format!("+{o:#x} & {m:#x}"));
                }
            }
            if !diffs.is_empty() {
                failures.push(format!("loop {lp}: {}", diffs.join("; ")));
            }
        }
        eprintln!("avoidance searches: {searches}");
        assert!(failures.is_empty(), "{}", failures.join("\n"));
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
