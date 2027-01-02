//! `CBehaviorTrail`: the ring of samples of its sampler (`0xc8ba70` init, `0xc8bed0` rest layout, `0xc8c130` step,
//! `0xc8b960` append, `0xc8bb60` turn limit), hashed by `0xc37ce0` -> `0xc36590`.
use super::replay_effects::{field, fixed, integer};
use super::{missile_heading, StartupWorld};
use hots_replay_core::catalog_value::game_time;
use hots_replay_core::engine_math::{self, mul, sin_binary, sqrt, AsinTable, SinTable};

/// `0xb17a60`: one loop at unit time scale 1 (the loader has no other scale).
const STEP: i32 = 0x1000;

/// Position, then the rotation quaternion (`0x991190`, `0x997e30`).
type Sample = [i32; 7];

/// What the sampler takes from its unit.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pose {
    pub position: [i32; 2],
    /// `+0x68` of a carried unit; `None` stands on the ground.
    pub height: Option<i32>,
    pub facing: i32,
}

/// `STrailSamplerConfiguration`; the defaults are its constructor's (`0x6078b0`).
struct Config {
    period: i32,
    samples: u32,
    turn: i32,
    radius: i32,
    separation: i32,
    bones: u32,
    reset: i32,
    rest: i32,
}

#[derive(Clone, Debug)]
pub(super) struct Trail {
    ring: Vec<Sample>,
    write: usize,
    count: usize,
    same: bool,
    remaining: i32,
    last: [i32; 2],
    /// `+0xb8`: the unit's `+0x98` at the last rest layout.
    seen: u32,
}

fn config(startup: &StartupWorld, link: &str) -> Result<Config, u32> {
    let (_, layers) = startup.script_catalog.record_layers("behavior", link).map_err(|_| 0xc372d0u32)?;
    // 0xc372d0 / 0xc378a0: a `ProceduralEffect` adds its own timer and flag bits, not ported.
    if field(&layers, "ProceduralEffect").is_some_and(|effect| !effect.is_empty()) {
        return Err(0xc36b20);
    }
    // 0xc8c130: flag bit 0 appends without movement, not ported.
    if layers.iter().flat_map(|record| record.nodes.iter()).any(|node| node.path.starts_with("SamplerConfiguration.Flags")) {
        return Err(0xc8c130);
    }
    let number = |key: &str, default| fixed(&layers, &format!("SamplerConfiguration.{key}"), default).map_err(|_| 0xc8ba70u32);
    let count = |key: &str, default| integer(&layers, &format!("SamplerConfiguration.{key}"), default).map_err(|_| 0xc8ba70u32);
    let period = match field(&layers, "SamplerConfiguration.SamplePeriod") {
        None => 0x1000,
        Some(value) => game_time(value).ok_or(0xc8ba70u32)?,
    };
    Ok(Config {
        period,
        samples: count("NumSamples", 8)?,
        turn: number("MaxTurnAngle", 0xb4000)?,
        radius: number("MinTurnRadius", 0)?,
        separation: number("MinSampleSeparation", 0)?,
        bones: count("NumBones", 0)?,
        reset: number("ResetDistance", 0xa000)?,
        rest: number("RestSampleSeparation", 0)?,
    })
}

/// `(sin(a), cos(a))` in 20.12 of an angle of full turn `0x8000`, as `0x997e30` reads the table.
fn sin_cos(table: &SinTable, angle: i32) -> [i32; 2] {
    [angle, angle.wrapping_add(0x2000)].map(|a| {
        let binary = (a as u32) << 17;
        let sign = (binary as i32) >> 31;
        ((sin_binary(table, binary) >> 18) ^ sign).wrapping_sub(sign)
    })
}

fn sample(startup: &StartupWorld, pose: &Pose) -> Result<Sample, u32> {
    let [x, y] = pose.position;
    let z = match pose.height {
        Some(z) => z,
        None => startup.navmesh_files.height_at(pose.position).ok_or(0x7e46b0u32)?,
    };
    // 0x997e30 without a mover object: the half facing, rounded toward zero.
    let [sine, cosine] = sin_cos(startup.sin_table.as_ref().ok_or(0x30d980u32)?, pose.facing / 2);
    Ok([x, y, z, 0, 0, sine, cosine])
}

fn length_squared(x: i32, y: i32) -> i32 {
    mul(y, y).wrapping_add(mul(x, x))
}

impl Trail {
    fn push(&mut self, value: Sample) {
        if self.ring.is_empty() {
            return;
        }
        self.last = [value[0], value[1]];
        self.ring[self.write] = value;
        self.write = (self.write + 1) & (self.ring.len() - 1);
        self.count = (self.count + 1).min(self.ring.len());
    }

    /// `0xc8ba70`: the ring holds copies of the pose, none of them counted.
    fn new(startup: &StartupWorld, config: &Config, pose: &Pose) -> Result<Self, u32> {
        let capacity = if config.samples == 0 { 0 } else { config.samples.next_power_of_two() as usize };
        Ok(Self {
            ring: vec![sample(startup, pose)?; capacity],
            write: 0,
            count: 0,
            same: true,
            remaining: config.period,
            last: pose.position,
            seen: u32::MAX,
        })
    }

    /// `0xc8bed0`: samples at `RestSampleSeparation` behind the unit, unrotated.
    fn lay_out(&mut self, startup: &StartupWorld, config: &Config, pose: &Pose) -> Result<(), u32> {
        let unit = sample(startup, pose)?;
        let [qx, qy, qz, qw] = [unit[3], unit[4], unit[5], unit[6]];
        let double = |v: i32| mul(v.wrapping_add(v), config.rest);
        let step = [
            double(mul(qz, qw).wrapping_sub(mul(qx, qy))),
            mul(mul(qz, qz).wrapping_add(mul(qx, qx)).wrapping_mul(2).wrapping_sub(0x1000), config.rest),
        ];
        for behind in (0..self.ring.len() as i32).rev() {
            let at = [
                unit[0].wrapping_sub(step[0].wrapping_mul(behind)),
                unit[1].wrapping_sub(step[1].wrapping_mul(behind)),
            ];
            let z = startup.navmesh_files.height_at(at).ok_or(0x7e46b0u32)?;
            self.push([at[0], at[1], z, 0, 0, 0, 0x1000]);
        }
        Ok(())
    }

    /// `0xc8bb60`: a turn of `MaxTurnAngle` or more puts the new sample on a circle of `MinTurnRadius` instead.
    fn bend(&self, sin: &SinTable, asin: &AsinTable, config: &Config, value: &mut Sample) {
        if self.count < 2 || config.turn >= 0xb4000 || config.radius == 0 {
            return;
        }
        let mask = self.ring.len() - 1;
        let prev = self.ring[self.write.wrapping_sub(1) & mask];
        let before = self.ring[self.write.wrapping_sub(2) & mask];
        let unit = |x: i32, y: i32| {
            let squared = length_squared(x, y);
            if squared == 0 {
                return [x, y];
            }
            let inverse = 0x100_0000 / sqrt(squared as u32) as i32;
            [mul(inverse, x), mul(inverse, y)]
        };
        let a = unit(prev[0].wrapping_sub(before[0]), prev[1].wrapping_sub(before[1]));
        let b = unit(value[0].wrapping_sub(prev[0]), value[1].wrapping_sub(prev[1]));
        let dot = mul(b[1], a[1]).wrapping_add(mul(a[0], b[0])).clamp(-0x1000, 0x1000);
        let limit = ((i64::from(config.turn) * 0x5b) >> 12) as i32;
        if 0x2000 - engine_math::asin(asin, dot) < limit {
            return;
        }
        // The way on is as long as the sampler's last position is far from the sample, and that is the sample's own
        // (0xc8b960 writes it before): nothing, so `MinTurnRadius`.
        let way = config.radius.max(0);
        let side = if mul(a[0], b[1]) >= mul(b[0], a[1]) { limit.wrapping_neg() } else { limit };
        let [sine, cosine] = sin_cos(sin, -(side / 2));
        // 0x2e7f80, then 0x2e7e50: the old way's orientation turned about the vertical.
        let [lx, ly, lz, lw] = missile_heading::start([0; 3], [a[0], a[1], 0]);
        let mut turned = [
            mul(lx, cosine).wrapping_add(mul(ly, sine)),
            mul(cosine, ly).wrapping_sub(mul(sine, lx)),
            mul(cosine, lz).wrapping_add(mul(sine, lw)),
            mul(cosine, lw).wrapping_sub(mul(lz, sine)),
        ];
        engine_math::normalize4(&mut turned);
        let [x, y, z, w] = turned;
        let across = mul(w, z).wrapping_sub(mul(x, y));
        let along = mul(x, x).wrapping_add(mul(z, z)).wrapping_mul(2).wrapping_sub(0x1000);
        let up = mul(x, w).wrapping_add(mul(y, z)).wrapping_neg();
        value[0] = mul(across.wrapping_add(across), way).wrapping_add(prev[0]);
        value[1] = mul(along, way).wrapping_add(prev[1]);
        value[2] = mul(up.wrapping_add(up), way).wrapping_add(prev[2]);
    }

    /// `0xc8c130`.
    fn step(&mut self, startup: &StartupWorld, config: &Config, pose: &Pose) -> Result<(), u32> {
        if self.ring.is_empty() {
            return Ok(());
        }
        let [x, y] = pose.position;
        if config.reset > 0 && length_squared(x.wrapping_sub(self.last[0]), y.wrapping_sub(self.last[1])) > mul(config.reset, config.reset) {
            self.lay_out(startup, config, pose)?;
        }
        if config.period <= 0 {
            return Err(0xc8c130);
        }
        self.remaining = self.remaining.wrapping_sub(STEP);
        while self.remaining <= 0 {
            self.remaining = self.remaining.wrapping_add(config.period);
            let unmoved = self.count > 0 && pose.position == self.last;
            self.same = unmoved;
            if config.separation > 0 {
                let previous = self.ring[self.write.wrapping_sub(1) & (self.ring.len() - 1)];
                if length_squared(x.wrapping_sub(previous[0]), y.wrapping_sub(previous[1])) < mul(config.separation, config.separation) {
                    self.same = true;
                    continue;
                }
            }
            if !unmoved {
                let mut value = sample(startup, pose)?;
                let sin = startup.sin_table.as_ref().ok_or(0x30d980u32)?;
                let asin = startup.asin_table.as_ref().ok_or(0x30d570u32)?;
                self.bend(sin, asin, config, &mut value);
                self.push(value);
                // 0xc8b960 takes the position before the bend as the last one.
                self.last = pose.position;
            }
        }
        Ok(())
    }
}

/// `0xc378a0` for an enabled trail: a rest layout when the unit's `+0x98` differs from `+0xb8`, then the step.
pub(super) fn update(
    startup: &StartupWorld,
    link: &str,
    state: &mut Option<Box<Trail>>,
    born: &Pose,
    pose: &Pose,
    order: u32,
) -> Result<(), u32> {
    let config = config(startup, link)?;
    if state.is_none() {
        *state = Some(Box::new(Trail::new(startup, &config, born)?));
    }
    let trail = state.as_mut().expect("made above");
    if trail.seen != order {
        trail.seen = order;
        trail.lay_out(startup, &config, pose)?;
    }
    trail.step(startup, &config, pose)
}

/// `0xc37ce0` past the common body: `+0xb8`, `+0xbc`, then `0xc36590`.
pub(super) fn body(
    startup: &StartupWorld,
    link: &str,
    state: Option<&Trail>,
    born: &Pose,
    out: &mut Vec<u8>,
) -> Result<(), u32> {
    let config = config(startup, link)?;
    let made;
    let trail = match state {
        Some(trail) => trail,
        None => {
            made = Trail::new(startup, &config, born)?;
            &made
        }
    };
    let mut put = |value: u32| out.extend_from_slice(&value.to_le_bytes());
    put(trail.seen);
    put(0); // +0xbc, the `ProceduralEffect` timer
    put(trail.ring.len() as u32);
    for value in trail.ring.iter().flatten() {
        put(*value as u32);
    }
    for value in [trail.write as u32, trail.count as u32, u32::from(trail.same), trail.remaining as u32] {
        put(value);
    }
    put(trail.last[0] as u32);
    put(trail.last[1] as u32);
    // The bone history of `0xc8b4d0` exists from two bones on.
    out.push(u8::from(config.bones >= 2));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine's own `0x30d570` and `0xc8bb60` run on these inputs (Base98785): `a x asin`, `b before prev sample turn
    /// radius result`. `HOTS_BEND_TRACE` names a file with more lines of the same kind.
    #[test]
    fn bends_like_the_engine() {
        let exe = std::env::var("HOTS_EXE")
            .unwrap_or_else(|_| r"D:\BattleNet\Heroes of the Storm\Versions\Base98785\HeroesOfTheStorm_x64.exe".to_string());
        let Ok(exe) = std::fs::read(&exe) else {
            eprintln!("skipped: no executable");
            return;
        };
        let sin = SinTable::from_executable(&exe, engine_math::SIN_TABLE_RVA_98785).unwrap();
        let asin = AsinTable::from_executable(&exe).unwrap();
        let mut lines = LINES.to_string();
        if let Ok(path) = std::env::var("HOTS_BEND_TRACE") {
            lines += &std::fs::read_to_string(path).unwrap();
        }
        let mut checked = 0;
        for line in lines.lines() {
            let v: Vec<i32> = line.split(' ').skip(1).map(|v| v.parse().unwrap()).collect();
            checked += 1;
            if line.starts_with('a') {
                assert_eq!(engine_math::asin(&asin, v[0]), v[1], "{line}");
                continue;
            }
            let at = |i: usize| [v[i], v[i + 1], v[i + 2], 0, 0, 0, 0x1000];
            let trail = Trail { ring: vec![at(0), at(3)], write: 0, count: 2, same: false, remaining: 0, last: [v[6], v[7]], seen: 0 };
            let config = Config { period: 0x1000, samples: 2, turn: v[9], radius: v[10], separation: 0, bones: 0, reset: 0, rest: 0 };
            let mut value = at(6);
            trail.bend(&sin, &asin, &config, &mut value);
            assert_eq!(value[..], v[11..], "{line}");
        }
        eprintln!("checked {checked}");
    }

    const LINES: &str = "\
a -4096 -8192
a -3396 -5097
a 104 132
a 4064 7539
a 4065 7549
a 4095 8076
b 1068448 749843 1274 1042167 761706 1224 1049914 796912 1218 20480 14100 1029870 768597 1224 0 0 0 4096
b 434408 16290 20222 433024 21597 20195 423384 16623 20328 184320 4096 429488 23667 20195 0 0 0 4096
b 524156 49098 -4268 559576 72600 -4398 542406 62052 -4590 61440 2048 560932 74135 -4398 0 0 0 4096
b 670910 507351 22210 670914 507309 22404 670915 507333 22415 20480 4096 671650 503279 22404 0 0 0 4096
b 330672 963261 27582 330668 963263 27250 330670 963263 27560 20480 2048 328763 964017 27250 0 0 0 4096
b 844325 515092 33591 844318 515167 33691 844323 515096 33711 399234 819 843518 514985 33691 0 0 0 4096
b 384392 502754 11335 385305 501582 11167 385739 500996 11366 184320 1078 385739 500996 11366 0 0 0 4096
b 785909 66454 5232 785903 66457 5398 785906 66459 5315 656843 1903 785906 66459 5315 0 0 0 4096
";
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
