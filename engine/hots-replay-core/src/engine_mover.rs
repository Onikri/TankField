//! Ground unit movement of the engine (Base98785), ported from `0xb816f0` (ground mover, dispatched from the unit
//! pass `0x999550 → 0x996ac0` for mover kind 1) and verified against per-tick unit state read from the running
//! game (`decomp/scripts/unit_motion_trace.py`, run `motion_trace_01`; samples exported by
//! `decomp/scripts/unit_motion_samples.py` to `.codex-local/reports/mover-steps-98785.txt`).
//!
//! Units are 20.12 fixed values per tick: `unit+0x74` velocity, `+0x10c` max speed (= catalog Speed / 16),
//! `+0x110` acceleration (= catalog Acceleration / 256), `+0x114` deceleration, `+0xd8` current waypoint,
//! `+0xd0` move target, `+0xa3` move state (9 = move just ordered, 10 = moving, 11 = braking/arrived).
//!
//! Ported: the whole velocity step of `0xb816f0` for a point target (arrival, braking toward the final waypoint,
//! snapping onto it, the 15:16 direction blend, the lateral limit, the avoidance blend), the avoidance interval
//! list of `0xb7b3d0` (`0xb79d80`) and its side choice, and the position integration with the map clamp.
//! Repath, candidate selection, progress and facing live in `ground_mover`.
//! The replay world supplies the live neighbours and runs the crowd pass after all velocity steps.

use crate::engine_math::normalize;

/// `0xb816f0` tail + `0x9805f0`: `position + velocity`, each axis clamped to `[0, map_size − 1]` (map size from
/// the game object `+0xc8/+0xcc`); the velocity becomes the actual shift. Returns (position, velocity).
pub fn integrate(position: [i32; 2], velocity: [i32; 2], map_size: [i32; 2]) -> ([i32; 2], [i32; 2]) {
    let mut next = [position[0].wrapping_add(velocity[0]), position[1].wrapping_add(velocity[1])];
    for axis in 0..2 {
        // `(v − (v>>31 & v))` = max(v, 0), then `((d>>31) & d) + limit` = min(v, limit), as the engine computes it.
        let limit = map_size[axis].wrapping_sub(1);
        let v = next[axis];
        let non_negative = v.wrapping_sub((v >> 31) & v);
        let d = non_negative.wrapping_sub(limit);
        next[axis] = ((d >> 31) & d).wrapping_add(limit);
    }
    (next, [next[0].wrapping_sub(position[0]), next[1].wrapping_sub(position[1])])
}

/// Inputs of the velocity step of `0xb816f0` (point target, no unit target).
#[derive(Clone, Copy, Debug)]
pub struct MoverInput {
    /// `unit+0x74` before the step.
    pub velocity: [i32; 2],
    /// Decoded `unit+0x60`.
    pub position: [i32; 2],
    /// Decoded `unit+0xd8` (after the repath of `0xb83810`).
    pub waypoint: [i32; 2],
    /// Decoded `unit+0xd0`.
    pub target: [i32; 2],
    /// `unit+0xa3` as the mover is entered (values below 10 are raised to 10; 9 = move just ordered).
    pub state: u8,
    /// `(+0x100 − +0xfc) + r`, where `r = +0xfc`, plus the unit radius (type `+0xf0`, `+0xf4` when `+0x39 & 6`)
    /// when `+0xfc ≠ 0` and `+0x42 & 4`.
    pub arrival_radius: i32,
    /// `unit+0x10c`.
    pub max_speed: i32,
    /// `unit+0x110`.
    pub acceleration: i32,
    /// `unit+0x114`.
    pub deceleration: i32,
    /// `unit+0x3a & 0x40`: stopping distance counts as one tick.
    pub stops_instantly: bool,
    /// `4 · type+0xac` (type record from `unit+0x20` when `unit+0x3a & 2`, else `unit+0x18`).
    pub lateral_limit: i32,
    /// `unit+0x3b & 1` or `unit+0x3a & 0x80`: the avoidance vector is normalized before blending.
    pub normalize_avoidance: bool,
}

/// Result of [`ground_velocity_step`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoverStep {
    /// New `unit+0x74` (before [`integrate`]).
    pub velocity: [i32; 2],
    /// New `unit+0xa3`: 11 when arrived or braking, else 10.
    pub state: u8,
    /// False on arrival: the engine writes the velocity and leaves the position for this tick.
    pub integrate: bool,
    /// The step cleared `unit+0x3a & 0x40` (the waypoint is within one step).
    pub clears_stops_instantly: bool,
}

fn shift12(product: i64) -> i32 {
    (product >> 12) as i32
}

fn toward_zero12(product: i64) -> i32 {
    ((product + ((product >> 63) & 0xfff)) >> 12) as i32
}

fn squared(x: i32, y: i32) -> u64 {
    let (x, y) = (i64::from(x), i64::from(y));
    (x * x).wrapping_add(y * y) as u64
}

/// Velocity step of `0xb816f0`. `avoidance` stands for `0xb7b3d0`: it gets the blended velocity (already stored in
/// `unit+0x74` when the engine calls it) and returns the avoidance side (0 = nothing to avoid), see
/// [`AvoidanceIntervals::side`].
pub fn ground_velocity_step(input: MoverInput, avoidance: impl FnOnce([i32; 2]) -> i32) -> MoverStep {
    let v0 = input.velocity;
    let mut state = input.state.max(10);
    let mut old_direction = v0;
    let mut speed = normalize(&mut old_direction) as i32;
    if speed < 0x40 {
        old_direction = [0, 0];
    }
    speed = speed.min(input.max_speed);
    let mut stop_ticks = if input.deceleration == 0 || input.stops_instantly {
        1
    } else {
        (((i64::from(speed) << 12) / i64::from(input.deceleration)) as i32) >> 12
    };
    if state == 11 {
        state = 10;
        stop_ticks = stop_ticks.wrapping_add(1);
    }
    let braking = [v0[0].wrapping_mul(stop_ticks) / 2, v0[1].wrapping_mul(stop_ticks) / 2];
    let offset = [
        input.waypoint[0].wrapping_sub(input.position[0]),
        input.waypoint[1].wrapping_sub(input.position[1]),
    ];
    let mut to_waypoint = offset;
    let distance = normalize(&mut to_waypoint) as i32;
    let radius = input.arrival_radius;
    let remaining = distance.wrapping_sub(radius);
    let radius_squared = (i64::from(radius) * i64::from(radius)) as u64;

    let from_target =
        [input.position[0].wrapping_sub(input.target[0]), input.position[1].wrapping_sub(input.target[1])];
    if squared(from_target[0], from_target[1]) <= radius_squared {
        let slowed = speed.wrapping_sub(input.deceleration).max(0);
        return MoverStep {
            velocity: [
                shift12(i64::from(old_direction[0]) * i64::from(slowed)),
                shift12(i64::from(old_direction[1]) * i64::from(slowed)),
            ],
            state: 11,
            integrate: false,
            clears_stops_instantly: false,
        };
    }

    let at_final = input.waypoint == input.target;
    if at_final {
        let brake = if radius == 0 {
            ((i64::from(remaining) * i64::from(remaining)) as u64) < squared(braking[0], braking[1])
        } else {
            squared(offset[0].wrapping_sub(braking[0]), offset[1].wrapping_sub(braking[1])) <= radius_squared
        };
        if brake {
            state = 11;
            speed = speed.wrapping_sub(input.deceleration.wrapping_add(input.acceleration)).max(0);
        }
    }
    let next_speed = speed.wrapping_add(input.acceleration).min(input.max_speed);
    let clears_stops_instantly = remaining <= next_speed;
    if clears_stops_instantly || input.state == 9 {
        old_direction = to_waypoint;
    }

    let walking = next_speed < remaining;
    let velocity = if walking || radius != 0 || !at_final {
        let mut direction = [
            old_direction[0].wrapping_mul(15).wrapping_add(to_waypoint[0].wrapping_mul(16)),
            old_direction[1].wrapping_mul(15).wrapping_add(to_waypoint[1].wrapping_mul(16)),
        ];
        normalize(&mut direction);
        let mut velocity = [
            toward_zero12(i64::from(direction[0]) * i64::from(next_speed)),
            toward_zero12(i64::from(direction[1]) * i64::from(next_speed)),
        ];
        let side = avoidance(velocity);
        if side != 0 {
            if let Some(mut away) = avoidance_vector(velocity, side, input.max_speed) {
                if input.normalize_avoidance {
                    normalize(&mut away);
                }
                let mut blended = [
                    old_direction[0].wrapping_mul(5).wrapping_add(direction[0]).wrapping_add(away[0].wrapping_mul(4)),
                    old_direction[1].wrapping_mul(5).wrapping_add(direction[1]).wrapping_add(away[1].wrapping_mul(4)),
                ];
                normalize(&mut blended);
                velocity = [
                    shift12(i64::from(blended[0]) * i64::from(next_speed)),
                    shift12(i64::from(blended[1]) * i64::from(next_speed)),
                ];
            }
        }
        if walking || !at_final {
            limit_lateral(velocity, v0, old_direction, next_speed, input.lateral_limit)
        } else {
            velocity
        }
    } else {
        offset
    };
    MoverStep { velocity, state, integrate: true, clears_stops_instantly }
}

/// `0xb816f0` lateral limit: when the change of velocity across the old direction exceeds `limit` it is clamped
/// and the velocity becomes `normalize(old + clamped change) · speed >> 12`.
fn limit_lateral(velocity: [i32; 2], old: [i32; 2], old_direction: [i32; 2], speed: i32, limit: i32) -> [i32; 2] {
    let change = [velocity[0].wrapping_sub(old[0]), velocity[1].wrapping_sub(old[1])];
    let across = |amount: i32, axis: i32| shift12(i64::from(amount) * i64::from(axis));
    let lateral =
        across(change[0], old_direction[1].wrapping_neg()).wrapping_add(across(change[1], old_direction[0]));
    let correction = if limit < lateral {
        let excess = limit.wrapping_sub(lateral);
        [across(excess, old_direction[1].wrapping_neg()), across(excess, old_direction[0])]
    } else if lateral < limit.wrapping_neg() {
        let excess = limit.wrapping_add(lateral);
        [
            across(excess, old_direction[1].wrapping_neg()).wrapping_neg(),
            across(excess, old_direction[0]).wrapping_neg(),
        ]
    } else {
        return velocity;
    };
    let mut limited = [
        old[0].wrapping_add(correction[0]).wrapping_add(change[0]),
        old[1].wrapping_add(correction[1]).wrapping_add(change[1]),
    ];
    normalize(&mut limited);
    [shift12(i64::from(limited[0]) * i64::from(speed)), shift12(i64::from(limited[1]) * i64::from(speed))]
}

/// `0xb7b3d0` result: the side offset across the unit's direction, `(−n.y, n.x) · side >> 12 · max_speed >> 12`
/// with `n = normalize(velocity)`; `None` for a zero velocity (the engine returns early).
pub fn avoidance_vector(velocity: [i32; 2], side: i32, max_speed: i32) -> Option<[i32; 2]> {
    let mut n = velocity;
    if normalize(&mut n) == 0 {
        return None;
    }
    let scale = |axis: i32| shift12(i64::from(shift12(i64::from(axis) * i64::from(side))) * i64::from(max_speed));
    Some([scale(n[1].wrapping_neg()), scale(n[0])])
}

/// Blocked side intervals collected by `0xb7b3d0` (stack `{u32 count; [lo, hi] × 4}`), in units of the unit's
/// direction across (4096 = one max-speed step).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AvoidanceIntervals {
    pub count: u32,
    pub entries: [[i32; 2]; 4],
}

impl AvoidanceIntervals {
    /// `0xb79d80`: merge `[lo, hi]` with every overlapping entry (removing it), then append it when fewer than four
    /// entries remain. Entries past `count` keep whatever the removal left there, as in the engine.
    pub fn insert(&mut self, interval: [i32; 2]) {
        let [mut lo, mut hi] = interval;
        let mut count = self.count;
        let mut index: u32 = 0;
        while index < count {
            let [entry_lo, entry_hi] = self.entries[index as usize];
            let overlaps = if lo < entry_lo { entry_lo <= hi } else { lo <= entry_hi };
            if overlaps {
                if lo >= entry_lo {
                    lo = entry_lo;
                }
                hi = hi.max(entry_hi);
                count -= 1;
                if index < count {
                    // `rep movsq`: entries index+1 ..= count move down by one
                    for at in index..count {
                        self.entries[at as usize] = self.entries[at as usize + 1];
                    }
                }
                self.count = count;
                index = index.wrapping_sub(1);
            }
            index = index.wrapping_add(1);
        }
        if count + 1 <= 4 {
            self.count = count + 1;
            self.entries[count as usize] = [lo, hi];
        }
    }

    /// `0xb7b3d0` tail: among the intervals that contain 0 take the lowest start and the highest end; step out on
    /// the nearer side by 0x400 (start when `start + end ≥ 0`, else end). 0 = free.
    pub fn side(&self) -> i32 {
        let (mut low, mut high) = (0i32, 0i32);
        for &[lo, hi] in &self.entries[..self.count as usize] {
            if hi >= 0 && lo < 1 {
                low = low.min(lo);
                high = high.max(hi);
            }
        }
        if low == high {
            return low;
        }
        let edge = if high.wrapping_add(low) >= 0 { low } else { high };
        let sign = edge >> 31;
        ((sign ^ 0x400) - sign).wrapping_add(edge)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(name: &str) -> Option<String> {
        let path = format!("{}/../../.codex-local/reports/{name}", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(&path).ok();
        if text.is_none() {
            eprintln!("skipped: {path} not found");
        }
        text
    }

    #[test]
    fn integration_clamps_to_the_map() {
        assert_eq!(integrate([100, 100], [-300, 50], [1000, 1000]), ([0, 150], [-100, 50]));
        assert_eq!(integrate([990, 5], [20, 0], [1000, 1000]), ([999, 5], [9, 0]));
    }

    /// Walking ticks and integrations read from the running game (first trace export).
    #[test]
    fn matches_live_walking_ticks() {
        let Some(text) = report("mover-trace-98785.txt") else { return };
        let (mut steer, mut integrated) = (0, 0);
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            let f: Vec<&str> = line.split_whitespace().collect();
            let n = |i: usize| f[i].parse::<i32>().unwrap();
            match f[0] {
                "steer" => {
                    // walking toward a waypoint that is not the target, farther than one step
                    let waypoint = [n(5), n(6)];
                    let input = MoverInput {
                        velocity: [n(1), n(2)],
                        position: [n(3), n(4)],
                        waypoint,
                        target: [waypoint[0].wrapping_add(1), waypoint[1]],
                        state: 10,
                        arrival_radius: 0,
                        max_speed: n(7),
                        acceleration: n(8),
                        deceleration: 0,
                        stops_instantly: false,
                        lateral_limit: i32::MAX / 4,
                        normalize_avoidance: false,
                    };
                    assert_eq!(ground_velocity_step(input, |_| 0).velocity, [n(9), n(10)], "{line}");
                    steer += 1;
                }
                "integrate" => {
                    let (position, velocity) = integrate([n(1), n(2)], [n(3), n(4)], [i32::MAX, i32::MAX]);
                    assert_eq!((position, velocity), ([n(5), n(6)], [n(3), n(4)]), "{line}");
                    integrated += 1;
                }
                _ => {}
            }
        }
        assert!(steer > 0 && integrated > 0);
    }

    /// Every mover tick of the trace (`unit_motion_samples.py`). Units away from others are steered by this step
    /// alone; near other units avoidance (`0xb7b3d0`, requires the world grid) changes some ticks. Both are
    /// counted against the first run of this port.
    #[test]
    fn matches_live_mover_ticks() {
        for (name, expected) in TRACES {
            check_mover_ticks(name, expected);
        }
    }

    fn check_mover_ticks(name: &str, expected: [u32; 2]) {
        let Some(text) = report(name) else { return };
        let mut exact = [0u32; 2];
        let mut total = [0u32; 2];
        for line in text.lines().filter(|line| line.starts_with("step ")) {
            let f: Vec<&str> = line.split_whitespace().collect();
            let n = |i: usize| f[i].parse::<i32>().unwrap();
            let class = n(1) as usize;
            let input = MoverInput {
                velocity: [n(2), n(3)],
                position: [n(4), n(5)],
                waypoint: [n(6), n(7)],
                target: [n(8), n(9)],
                state: n(10) as u8,
                arrival_radius: n(11),
                max_speed: n(12),
                acceleration: n(13),
                deceleration: n(14),
                stops_instantly: n(15) != 0,
                lateral_limit: n(16),
                normalize_avoidance: false,
            };
            let step = ground_velocity_step(input, |_| 0);
            total[class] += 1;
            if step.velocity == [n(18), n(19)] {
                exact[class] += 1;
            }
        }
        eprintln!("{name}: isolated {}/{}, near other units {}/{}", exact[0], total[0], exact[1], total[1]);
        // counts of the first run of this port; a regression lowers them
        assert!(exact[0] >= expected[0] && exact[1] >= expected[1], "{name}: {exact:?} of {total:?}");
    }

    // [isolated, near] exact ticks. motion_trace_01: isolated 1192/1211 — the rest slide along walls (one velocity
    // axis zeroed at a cell edge; pathing, not ported), turn in place on a new order (state 9 → 5, facing code not
    // ported) or start from state 4 with a special radius; near other units 11424/11848. motion_trace_02 (second
    // run of the same replay, full 0x2f0-byte units): 1255/1279, 11488/11910.
    const TRACES: [(&str, [u32; 2]); 2] =
        [("mover-steps-98785.txt", [1192, 11424]), ("mover-steps-98785-t2.txt", [1255, 11488])];

    /// replay_join, the first moving hero (slot 51) on loops 68..100, read from the game itself
    /// (`snapshot_host.py --unit-raw 51@60:100` on snapshot_07, whose stream is byte-identical to the `u400`
    /// reference): with the waypoint `+0xd8` / target `+0xd0` that the repath `0xb83810` left (navmesh queries, not
    /// ported) and no avoidance side, the velocity step and the integration give the engine's velocity and position.
    #[test]
    fn matches_replay_join_hero_first_ticks() {
        let Some(text) = report("hero-move-join-u400.txt") else { return };
        let mut checked = 0;
        let mut previous_target = None;
        for line in text.lines().filter(|line| line.starts_with("step ")) {
            let f: Vec<i32> = line.split_whitespace().skip(1).map(|w| w.parse().unwrap()).collect();
            let retargeted = previous_target.is_some_and(|target| target != [f[8], f[9]]);
            previous_target = Some([f[8], f[9]]);
            let previous_state = if retargeted { 9 } else { f[5] as u8 };
            let input = MoverInput {
                velocity: [f[1], f[2]],
                position: [f[3], f[4]],
                waypoint: [f[6], f[7]],
                target: [f[8], f[9]],
                // every new target goes through `0xb7ff30` (`move_target::unit_target`), which writes `+0xa3 = 9`:
                // the order of loop 67 and each SCmdUpdateTargetPointEvent after it
                state: if previous_state < 9 { 9 } else { previous_state },
                arrival_radius: 0,
                max_speed: f[10],
                acceleration: f[11],
                deceleration: f[12],
                stops_instantly: f[13] as u8 & 0x40 != 0,
                lateral_limit: 4 * f[14],
                normalize_avoidance: false,
            };
            let step = ground_velocity_step(input, |_| 0);
            assert!(step.integrate, "{line}");
            let (position, velocity) = integrate(input.position, step.velocity, [i32::MAX, i32::MAX]);
            assert_eq!((velocity, position, step.state), ([f[15], f[16]], [f[17], f[18]], f[19] as u8), "{line}");
            checked += 1;
        }
        assert_eq!(checked, 33);
    }

    /// `0xb79d80` run on random inputs (`decomp/scripts/avoidance_interval_oracle.py`).
    #[test]
    fn interval_list_matches_engine_code() {
        let Some(text) = report("avoidance-intervals-98785.txt") else { return };
        let mut checked = 0;
        for line in text.lines().filter(|line| line.starts_with("interval ")) {
            let f: Vec<i64> = line.split_whitespace().filter_map(|w| w.parse().ok()).collect();
            let pairs = |at: usize| -> [[i32; 2]; 4] {
                std::array::from_fn(|k| [f[at + 2 * k] as i32, f[at + 2 * k + 1] as i32])
            };
            let mut list = AvoidanceIntervals { count: f[0] as u32, entries: pairs(1) };
            list.insert([f[9] as i32, f[10] as i32]);
            assert_eq!(list, AvoidanceIntervals { count: f[11] as u32, entries: pairs(12) }, "{line}");
            checked += 1;
        }
        assert!(checked > 0);
    }

    #[test]
    fn side_steps_out_of_the_nearer_edge() {
        let list = |entries: &[[i32; 2]]| {
            let mut out = AvoidanceIntervals { count: entries.len() as u32, ..Default::default() };
            out.entries[..entries.len()].copy_from_slice(entries);
            out
        };
        assert_eq!(list(&[]).side(), 0);
        assert_eq!(list(&[[-100, 300]]).side(), -0x464);
        assert_eq!(list(&[[-300, 100]]).side(), 0x464);
        assert_eq!(list(&[[100, 300]]).side(), 0);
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
