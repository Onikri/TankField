//! The `CAbilEffectTarget` order on a point (`0xba3670`, 0xe0 bytes, vtable `0x26ea340`; map in
//! `docs/handover/abil-effect-target.md`). Ported: issue (`0xba9e10` init, `0xba8290` start, the approach
//! `0xbac170`), the arrival of the mover in range (`0xb79f80` with an arrival range), the stage machine `0xbadac0`
//! for Approach (`0xbae270`), Wait (`0xbb0220`), Prep (`0xbacd40`, its PrepEffect launch `vt+0x150` = `0xbac6f0`
//! through [`CastEffects`]) and Cast (`0xbac4d0`). Everything outside the traced case, and the Channel launch of the
//! Effect (`0xbac570`), fails closed.

use super::super::abil_effect_target::{flag, CastParams};
use super::*;

/// `[0x26ec970]`: the order token `+0xc4` of no mover target.
const NO_TOKEN: u8 = 0;
/// `0xb7ff30` ranges of an order that only holds the unit in place (`0xbac462`, `0xbad0e0`).
const HOLD_RANGE: i32 = 0x16b000;

/// `EAbilEffectStage`.
mod stage {
    pub const APPROACH: i32 = 0;
    pub const WAIT: i32 = 1;
    pub const PREP: i32 = 2;
    pub const CAST: i32 = 3;
    pub const CHANNEL: i32 = 4;
    pub const MOVE: i32 = 5;
    pub const FINISH: i32 = 6;
}

/// What the second unit walk (`0x999160`) needs from the world: the cast order's effects engine and the units'
/// cooldown lists.
pub(in super::super) trait CastEffects {
    fn regenerate(&mut self, tag: u32, gates: Option<super::super::regen::Gates>) -> Result<(), String>;
    /// `0x999191`: a unit's running damage timers `+0x2a4` (taken) and `+0x2a0` (dealt) advance by its clock `+0x294`.
    fn tick_damage_timers(&mut self, tag: u32, clock: i32) -> [Option<i32>; 2];
    /// The weapon part of `0x9b6860` (see the implementation).
    /// `level`: the acquire level `0x9b5370` asks for ([`Motion::acquire_level`]); `ordered`: the queue has a head.
    fn tick_weapons(&mut self, tag: u32, clock: i32, level: i32, ordered: bool) -> Result<(), String>;
    /// The cooldown list of `tag` (`unit + 8` -> `+8`), `None` for a missing unit.
    fn cooldowns(&mut self, tag: u32) -> Option<&mut super::super::cooldown_list::CooldownList>;

    /// `0x978080`: the next number of the game object's `+0x94`.
    fn next_order_number(&mut self) -> u32;
    fn set_cast_head(&mut self, tag: u32, abil: Option<&str>);
    /// The order a launch suspended (`0xb18920`), for its event.
    fn suspended(&mut self, _tag: u32, _head: Option<super::flight::OrderHead>) {}

    /// The charge list of `tag` (`unit + 8` -> `+0`), `None` for a missing unit or one whose list is not known.
    fn charges(&mut self, tag: u32) -> Option<&mut super::super::charge_list::ChargeList>;

    fn position_and_bounds(&self, caster: u32) -> Result<([i32; 2], [i32; 2]), String>;

    /// `0xba8de0` -> `0xb2f150`: run `effect` in the order's effect tree (`0xbaebb0`: caster and source the
    /// order's unit `abil+0x20`, target the order's point `+0x40` through `0x1421a10`, no target unit). Returns the
    /// command result, 0 when the effect ran.
    fn channel_active(&self, id: u32) -> bool;
    /// `lock`: the point is the caster's plus the vector a TargetVectorLock order holds.
    fn launch(&mut self, effect: &str, caster: u32, point: Option<(i32, i32)>, channel: u32, lock: bool) -> Result<u32, String>;

    /// The target point with its recorded height for the launches that follow; returns the one it replaces.
    fn command_point(&mut self, _point: Option<([i32; 2], i32)>) -> Option<([i32; 2], i32)> {
        None
    }

    /// Hand the trigger events raised so far to the engine's one event queue (`0xac1370`), so that they precede the
    /// events of a following effect launch. A world without that queue leaves them in `events`.
    fn raise(&mut self, events: &mut Events);

    /// `0xb221d0`: a record of the global pool `[0x2f72aa8]` (12 bytes: id, links, `+8` a count; CRC word `0x06c`)
    /// for the order's channel (`+0x98`). Returns its id.
    fn channel_record(&mut self) -> Result<u32, String>;

    /// `0xa8b190(&effect, level, context)` on the caster's description context (`0xba2840`): the description's time
    /// (`+0x174`), `None` for a class without a description function (`0xb2abf0` gives 0: CastOutroTime instead).
    fn effect_description_time(&self, caster: u32, effect: &str) -> Result<Option<i32>, String>;

    /// `0xbad210` -> `0xb22270` / `0xb222f0`: the channel record `id` back to the pool.
    fn free_channel_record(&mut self, id: u32) -> Result<(), String>;

    /// `0xba8de0` -> `0xaacd60`: the order's cost spent on the ability `abil` of `tag` (`SCost` copy of `0xbaf510`:
    /// ability `+0x88`, unit `+0x98`, all locations `+0xaa = 0x1f`).
    /// `defer_cooldown`: DeferCooldown (`entry+0x179 & 0x80`) zeroes the copy's `Cooldown.TimeUse` (SCost `+0x5c`,
    /// `0xba8de0`).
    fn spend_cost(&mut self, tag: u32, abil: &str, defer_cooldown: bool) -> Result<(), String>;

    /// `0xbac060` -> `0xaacd60`: only the cooldown of `abil`, which `spend_cost` left out for DeferCooldown.
    fn spend_deferred_cooldown(&mut self, tag: u32, abil: &str) -> Result<(), String>;

    /// The unit `tag`, `None` when it is gone.
    fn unit(&self, tag: u32) -> Option<&Unit>;

    /// The unit's `+0x7c` after a turning step of its order.
    fn turned(&mut self, _tag: u32, _facing: i32) {}

    /// `0x1f1cf40` on stream `stream` of the engine's generators (`0xb61e60`).
    fn random(&mut self, stream: usize) -> u32;

    /// `0x1f1cf40` on a generator of an object's own.
    fn draw(&self, random: &mut hots_replay_core::random::EngineRandom) -> u32;

    /// `0x9b98c0` / `0x9b9980`: an order's count on `+0x4d` (movement) and `+0x4e` (turning) of unit `tag`.
    fn suppress_movement(&mut self, tag: u32, by: i8) -> Result<(), String>;

    /// `0xa41d80` + `0xa44200`: the place of unit `tag` as a `kind` within `range` of where it stands, not looking at
    /// the unit itself.
    fn morph_place(&mut self, tag: u32, kind: &str, range: i32) -> Result<Option<[i32; 2]>, String>;

    /// A cost that `0xaae400` passes and `0xaacd60` spends without a trace; any other is refused.
    fn require_free_cost(&mut self, abil: &str) -> Result<(), String>;

    /// `0x9b9470(unit, &kind)`: the type unit `tag` is changing to (`+0x20`), its aspect bits cleared; nothing when
    /// it is already that type or already changing to it.
    fn morph_pending(&mut self, tag: u32, kind: &str) -> Result<(), String>;

    /// `0x9b9cb0(unit)`: the Abils section of the morph of `tag` from `old` to `new`
    /// ([`super::super::type_change`]).
    fn morph_abilities(&mut self, tag: u32, old: &str, new: &str) -> Result<(), String>;

    /// The Actor (1), Facing (3) and Mover (4) sections of the morph order of ability `abil` on `tag`: the start of
    /// the section's Duration (`end` false, `0xbc45b0`) or its end (`end` true, `0xbc3280`)
    /// ([`super::super::type_change`]).
    fn morph_section(&mut self, tag: u32, section: usize, abil: &str, end: bool) -> Result<(), String>;

    /// `0x989880()`: the creation loop an order keeps at `+0x1c` (`0xb18390`), the loop + 1 while the game steps.
    fn order_start_loop(&self) -> u32;

    /// `0x9b9550(unit, ...)`: complete a morph order's type change (`+0x18 = +0x20`, pending aspects cleared).
    fn finish_morph(&mut self, tag: u32, abil: &str) -> Result<(), String>;

    /// The marker record pool (`0x2f72c00`).
    fn markers(&mut self) -> &mut super::super::marker_pool::MarkerPool;
}

/// The state of a `CAbilEffectTarget` order the port keeps (offsets of the engine order).
pub(super) struct CastOrder {
    pub(super) abil: String,
    pub(super) index: u8,
    /// `+0x40` the point target.
    pub(super) target: Option<(i32, i32)>,
    /// The height the command recorded for it.
    pub(super) target_z: Option<i32>,
    pub(super) params: CastParams,
    /// `+0x90` the stage (`EAbilEffectStage`, -1 before the first `0xbad020`), `+0x94` its timer, `+0xc0` the time
    /// spent in it.
    pub(super) stage: i32,
    pub(super) timer: i32,
    pub(super) stage_time: i32,
    /// `+0x20`, `+0x21`, `+0x22`.
    pub(super) bits: [u8; 3],
    /// `+0x88` the range (Range of the link's level).
    pub(super) range: i32,
    /// `+0xc4` the mover token of the order's `0xb7ff30` call, `+0xcc` the caster's push vector `unit+0x120` then.
    pub(super) token: u8,
    pub(super) push: [i32; 2],
    /// +0xd4/+0xd8, captured once at the start of Prep.
    locked_vector: Option<[i32; 2]>,
    /// Node `+0xf8` of the order's effect tree (`+0xb8`) with node `+4` bit 6: the projected MoveLocation of an
    /// IsMoveEffect ability, cached by every tree build (`0xbaebb0` -> `0xa1f4d0`; see `move_location.rs`).
    move_point: Option<(i32, i32)>,
    /// `+0xc8`: the game's order number (`+0x94`) of the last approach.
    pub(super) number: u32,
    /// The location the caster's `CAbilMove` keeps (`+0x68`, flag `+0x90`; serializer `0xb93f80`) from the move order
    /// the cast removed. Reference (eternal, `--trace-calls b93f80:0x98`): Zagara's move ability holds the point of
    /// her move from 737 through 767 although the cast removes that order at 754, and clears it at 768, when the cast
    /// ends; the end of a cast fails closed here.
    pub(super) held_move_point: Option<((i32, i32), Option<i32>)>,
    /// `+0xb0` the handle of the placement placeholder (`0xbab650`), 0 without one.
    pub(super) placeholder: u32,
    /// `+0xa0` the slot of the order's marker record (`0xb6e740`, `0xbf93b0`), `None` without one.
    pub(super) marker: Option<u32>,
    /// `+0x98` the id of the channel record (`0xb221d0`), 0 without one.
    pub(super) channel: u32,
    /// The caster's unit type (its link object, `unit + 0x18`, gives `+0xe2` to `0xba2bf0`).
    pub(super) caster_type: String,
    /// `+0x3c` the command's flags (`m_cmdFlags`; `| 0x200002` once queued behind a head).
    pub(super) cmd_flags: u32,
    /// Issued in this loop: the sim-host trace of `0xbae270` (eternal, `.codex-local/sim-host/cast/bae270.hsim`)
    /// shows only the tail call of `0xbac170` in the loop of the command and one queue tick per loop after it.
    pub(super) fresh: bool,
}

/// `0xbab650`: `0x201a4d0(&link, data + 0x1a8 Placeholder, &unit+0x5e owner, 0)` and `0xa3dd20` / `0xa3e0b0` of
/// the slot: the link's record index (`record+0x40`, the catalog link order) with the owner in its low five bits,
/// the point and its height: `0x993800` on the grid of the type's mover `HeightMap` (`[0x34f0590]` + 0 / 0x20414 /
/// 0x40828 for Air / Glide / Ground, Ground without a mover; `0x993800` is the bilinear `0x7e46b0`) plus
/// `CUnit.Height` (record `+0x14c`). The Air and Glide grids are not ported.
/// `0x63ef50(unit)` as `0xb6e740` copies it (`0x645c50` takes the link, the encoded point and the facing): the
/// unit's tag, its `CUnitLink` (`unit + 0x18`, `+0x20` when `unit+0x39 & 0x20`, not ported) with the owner's player
/// (`unit + 0x5e`), its point and its facing. Only units on the Ground height map are ported.
pub(in super::super) fn marker_unit(startup: &StartupWorld, bits_39: u8, tag: u32, unit: &Unit) -> Result<super::super::marker_pool::MarkerUnit, String> {
    if bits_39 & 0x20 != 0 {
        return Err("0x641830: the unit link at +0x20 (unit+0x39 & 0x20)".into());
    }
    let links = startup.script_catalog.link_order.as_ref().ok_or("the marker's unit link needs the catalog link order")?;
    let link = links
        .probe_index("Unit", &unit.unit_type)
        .and_then(|index| u16::try_from(index).ok())
        .ok_or_else(|| format!("unit type {:?} has no catalog link index", unit.unit_type))?;
    // 0x641830: the point is +0x60 with the height +0x68 (0x99bb40, the ground grid for a unit on it), the facing
    // +0x7c with the player +0x44 in its top six bits.
    let mover = match startup.unit_catalog.lookup(&unit.unit_type, |record| scalar(record, "Mover")).map_err(|error| error.to_string())? {
        Some(mover) if !mover.is_empty() => {
            let value = startup.script_catalog.get("mover", mover, "HeightMap")?;
            startup.script_catalog.field_int("mover", mover, "HeightMap", value)
                .ok_or_else(|| format!("CMover {mover:?} HeightMap {value:?} is not an EHeightMap value"))?
        }
        _ => 2,
    };
    if mover != 2 {
        return Err(format!("0x99bb40: the height of {} on height map {mover} is not ported", unit.unit_type));
    }
    let z = startup.navmesh_files.height_at(unit.position).ok_or("0x99bb40: no terrain height grid")?;
    Ok(super::super::marker_pool::MarkerUnit {
        tag,
        link,
        player: unit.owner,
        point: [unit.position[0], unit.position[1], z],
        facing: unit.facing as u32 & 0x3ff_ffff | u32::from(unit.owner) << 26,
    })
}

fn mover_link_bits(movers: &BTreeMap<u32, Mover>, tag: u32) -> Result<u8, String> {
    let mover = movers.get(&tag).ok_or("cast order without a mover")?;
    agreed(mover, |u| u.u8(0x39), "+0x39")
}

fn placeholder(
    startup: &StartupWorld,
    unit: &Unit,
    abil: &str,
    (x, y): (i32, i32),
) -> Result<Option<super::super::placeholder_pool::Placeholder>, String> {
    let name = startup.script_catalog.get("abil", abil, "Placeholder")?;
    if name.is_empty() {
        return Ok(None);
    }
    if !startup.unit_type_exists(name) {
        return Err(format!("{abil}: Placeholder {name:?} names no unit type (0x201a4d0)"));
    }
    let links = startup.script_catalog.link_order.as_ref().ok_or("the placeholder link needs the catalog link order")?;
    let link = links
        .probe_index("Unit", name)
        .and_then(|index| u16::try_from(index).ok())
        .ok_or_else(|| format!("{abil}: Placeholder {name:?} has no catalog link index"))?;
    let lookup = |field: &str| -> Result<Option<String>, String> {
        Ok(startup
            .unit_catalog
            .lookup(name, |record| scalar(record, field))
            .map_err(|error| error.to_string())?
            .filter(|value| !value.is_empty())
            .map(str::to_owned))
    };
    let height_map = match lookup("Mover")? {
        None => 2,
        Some(mover) => {
            let value = startup.script_catalog.get("mover", &mover, "HeightMap")?;
            startup
                .script_catalog
                .field_int("mover", &mover, "HeightMap", value)
                .ok_or_else(|| format!("CMover {mover:?} HeightMap {value:?} is not an EHeightMap value"))?
        }
    };
    if height_map != 2 {
        return Err(format!("{abil}: placeholder {name:?} on height map {height_map} (only Ground is ported)"));
    }
    let height = match lookup("Height")? {
        None => 0,
        Some(text) => parse_fixed(&text).ok_or_else(|| format!("CUnit {name:?} Height {text:?}"))?,
    };
    let ground = startup.navmesh_files.height_at([x, y]).ok_or("0x993800: no terrain height grid")?;
    Ok(Some(super::super::placeholder_pool::Placeholder {
        link,
        player: unit.owner,
        point: [x, y, ground.wrapping_add(height)],
    }))
}

/// `0x828f80(unit)`: type `+0xf4` when `+0x39 & 6`, else `+0xf0`.
fn radius(u: &PlannerUnit) -> i32 {
    i32_at(&u.type_obj, if u.u8(0x39) & 6 != 0 { 0xf4 } else { 0xf0 })
}

/// `0xb7fe50(unit)` for a unit whose target struct holds no unit (`+0xc8` bit 5 clear).
fn mover_state(u: &PlannerUnit) -> Result<u32, String> {
    if u.u8(0xa3) == 4 && u.u8(0xc8) >> 5 & 1 != 0 {
        return Err("0xb7fe50: a unit target in state 4 (0x63f2d0)".into());
    }
    if u.u8(0x3f) & 2 != 0 {
        return Ok(0);
    }
    Ok(match u.u8(0xa3) {
        1 => 6,
        2 => 3,
        3 | 4 => 2,
        8 => 4,
        5..=7 | 9..=0xc => 0,
        _ => 1,
    })
}

/// All variants must agree on what the order reads from the caster.
pub(super) fn agreed<T: PartialEq>(mover: &Mover, read: impl Fn(&PlannerUnit) -> T, what: &str) -> Result<T, String> {
    let first = read(&mover.variants[0].unit);
    if mover.variants.iter().any(|v| read(&v.unit) != first) {
        return Err(format!("cast order: the mover variants disagree on {what}"));
    }
    Ok(first)
}

/// `0xb79f80(unit)` for a point target (`+0xc8` bit 5 clear) and any arrival range `+0xfc`: the move states 9 / 8
/// (outside the goal's radius), 1 (stopped short of the target), 6 (decelerating in range) and 4 (in range).
fn arrive(u: &mut PlannerUnit, codec: &PointCodec, target: (i32, i32)) -> Result<(), String> {
    if u.w(0x1c8) != [0, 0] || u.w(0x1d0) != [0, 0] {
        return Err("0xb79f80: a unit with a path follower (+0x1c8) or mover object (+0x1d0)".into());
    }
    if u.u8(0xc8) >> 5 & 1 != 0 {
        return Err("0xb79f80: a unit target (+0xc8 bit 5)".into());
    }
    let state = u.u8(0xa3);
    if state < 4 || state == 7 {
        return Ok(());
    }
    if state == 0xc {
        return Err("0xb79f80: move state 0xc (path end test)".into());
    }
    let fc = u.i32(0xfc);
    let r = radius(u);
    let reach = if fc != 0 && u.u8(0x42) & 4 != 0 { fc.wrapping_add(r) } else { fc };
    let goal = codec.get(u.w(0xd0));
    let here = codec.get(u.w(0x60));
    if u.i32(0x100) > (r << 4).wrapping_add(fc) && u.u32(0xf8) < 0x40 {
        return Err("0xb79f80: the arrival radius above radius << 4 (0x13326b0)".into());
    }
    let pushed = len_sq(push(u));
    let sq = |v: i32| i64::from(v) * i64::from(v);
    let outer = u.i32(0x100).wrapping_sub(fc).wrapping_add(reach);
    if len_sq([here.0.wrapping_sub(goal.0), here.1.wrapping_sub(goal.1)]) > sq(outer) + pushed {
        if state < 0xa {
            let blocked = u.u8(0x4d) as i8 > 0 || u.u8(0x3b) & 0x40 != 0;
            u.set_u8(0xa3, if blocked { 8 } else { 9 });
        }
        return Ok(());
    }
    if len_sq([here.0.wrapping_sub(target.0), here.1.wrapping_sub(target.1)]) > sq(reach) + pushed {
        if len_sq(vel(u)) > sq(u.i32(0x110).wrapping_mul(2)) {
            return Ok(());
        }
        set_pair(u, 0x74, [0, 0]);
        u.set_u8(0xa3, 1);
        u.set_u8(0x3b, u.u8(0x3b) | 4);
        u.set_u32(0xfc, 0);
        return Ok(());
    }
    u.set_u8(0xa3, 6);
    if u.u8(0x3f) & 4 == 0 {
        let mut v = vel(u);
        let speed = if fc == 0 {
            0
        } else {
            let length = normalize(&mut v) as i32;
            set_pair(u, 0x74, v);
            (length.min(u.i32(0x10c)) - u.i32(0x114)).max(0)
        };
        let v = vel(u);
        let scale = |c: i32| ((i64::from(c) * i64::from(speed)) >> 12) as i32;
        set_pair(u, 0x74, [scale(v[0]), scale(v[1])]);
        if speed != 0 {
            return Ok(());
        }
    }
    u.set_u8(0xa3, 4);
    u.set_u8(0x3f, u.u8(0x3f) & !0x10);
    if u.u8(0x4e) as i8 > 0 || u.u8(0x3b) & 0x80 != 0 || u.u8(0x43) & 2 != 0 || u.i32(0x104) >= 0x8000 {
        return Ok(());
    }
    if here == target {
        return Ok(());
    }
    // The facing toward the target (`0x30d620(target.x - here.x, here.y - target.y)`); nothing while twice the wrapped
    // difference to `+0x7c` is within the order arc `+0x104`.
    let toward = hots_replay_core::engine_math::atan2(
        target.0.wrapping_sub(here.0) as u32,
        here.1.wrapping_sub(target.1) as u32,
    ) as i32;
    let off = |u: &PlannerUnit| toward.wrapping_sub(u.i32(0x7c)).wrapping_shl(17);
    let twice = |u: &PlannerUnit| (off(u) >> 16).wrapping_abs();
    if twice(u) <= u.i32(0x104) {
        return Ok(());
    }
    let delta = (off(u).wrapping_sub(0x20000) >> 17).wrapping_add(1);
    // `0x999360`: a stationary turn (`0xb88380`) takes over.
    if hots_replay_core::unit_facing::stationary_turn_active(u, delta)? {
        return Ok(());
    }
    // The step is the delta clamped to the turn rate `+0x11c`, applied by `0x9915d0(unit, step, 0)`.
    let rate = u.i32(0x11c);
    let step = if delta >= rate.wrapping_neg() { rate.min(delta) } else { rate.wrapping_neg() };
    hots_replay_core::unit_facing::apply_facing_delta(u, step, false)?;
    if twice(u) > u.i32(0x104) {
        u.set_u8(0xa3, 5);
    }
    // `0x9b46c0(unit, step > 0)` tells the unit's actor (`+0x210` -> `+0x260`): presentation only.
    Ok(())
}

impl Motion {
    /// `SCmdEvent` (`user`, `player`, sequence) with a `CAbilEffectTarget` command on `target` for `tag`:
    /// `0x2031680` makes the sequence's manager and `0x2031e10` deactivates it (no flag bit 19); `0xa547d0` ->
    /// `0xa532f0` -> ability `vt+0xf8` = `0xba8da0` -> `0xba8af0` -> `0xba3670` (`0xba9e10`) -> `0xb8a850`, whose
    /// `0xb8b790(unit, 1, 0)` removes every order (`cancel_move`) and `0xb185f0` sends stage -3 and starts the order
    /// (`vt+0xf8` = `0xba8290`); then `0xa547d0` -> `0xadd670`.
    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn cast(
        &mut self,
        startup: &StartupWorld,
        unit: &Unit,
        effects: &mut dyn CastEffects,
        tag: u32,
        abil: &str,
        index: u8,
        target: Option<(i32, i32)>,
        params: CastParams,
        manager: (u8, u32, Option<i32>, u8),
        cmd_flags: u32,
        serial: &mut hots_replay_core::sync_checksum::subsystems::OrderSerial,
    ) -> Result<(), String> {
        let (user, sequence, z, player) = manager;
        if self.managers.contains_key(&(user, sequence)) {
            return Err(format!("SCmdEvent repeats sequence {sequence} of user {user} (0x2031940)"));
        }
        if let Some((target, z)) = target.zip(z) {
            self.managers.insert((user, sequence), CommandManager { target, target_z: z, player, active: false });
        }
        // A stage-validated order asks vt+0x148 (0xbaf3c0).
        for (bit, what) in [
            (flag::REQUIRE_TARGET_VISION, "RequireTargetVision (0xba2400 -> 0xa41ab0)"),
            (flag::RANGE_USE_PATHING, "RangeUsePathing (0xbaa850)"),
            (flag::WAIT_TO_SPEND, "WaitToSpend (0xbb0220)"),
        ] {
            // 0xba2418..0xba2458: neither unit nor point bit set jumps to success at 0xba248a.
            if bit == flag::REQUIRE_TARGET_VISION && target.is_none() {
                continue;
            }
            if params.has(bit) {
                return Err(format!("{abil}: the cast order with {what} is not ported"));
            }
        }
        if !self.movers.contains_key(&tag) {
            let kind = startup.mover_type(&unit.unit_type, unit.radius())?;
            if !kind.movable {
                return Err(format!("{abil}: {} is not Movable: the approach needs 0xb7ff30's refusal", unit.unit_type));
            }
            let mover = self.idle_mover(startup, tag, unit, kind)?;
            self.movers.insert(tag, mover);
        }
        // 0xb8a850 meets a cast head of the same AutoQueueId after 0xba9e10 has built the new order (its marker
        // allocated); `Motion::head_takes_queue` decides below whether the new order goes behind it or the head
        // is removed (`0xb8b280` -> 0xb18580 -> 0xba2520) before 0xb8d030 starts the new one.
        let has_head = self.movers.get(&tag).is_some_and(|m| m.cast.is_some());
        if has_head {
            let existing = self.movers[&tag].cast.as_ref().expect("checked above");
            if !super::auto_queue_matches(startup, (&existing.abil, existing.index), (abil, index))? {
                return Err(format!("{abil}: replacing a cast order (vt+0x120 = 0xba2520) is not ported"));
            }
        }
        let mover = self.movers.get_mut(&tag).expect("mover inserted above");
        // 0xa532f0 (0xa53495): a unit with +0x38 & 6 takes another path; +0x33 bit 0 and +0x39 & 6 are not traced.
        let raw = &mover.variants[0].unit;
        if raw.u8(0x33) & 1 != 0 || raw.u8(0x39) & 6 != 0 || raw.u8(0x38) & 6 != 0 {
            return Err("0xa547d0: unit state bits refuse or queue the cast".into());
        }
        let channeling_minimum = params.has(flag::CHANNELING_MINIMUM);
        let mut order = CastOrder {
            abil: abil.to_owned(),
            index,
            target,
            target_z: z,
            range: params.range,
            // 0xba9e10: +0x22 bit 0 Transient, bit 2 ChannelingMinimum; 0xba8290: +0x21 bit 1 RangeUsePathing
            // (refused above), +0x22 bit 3 RangeUseCasterRadius. AbortOnAllianceChange (0xba8290 / 0xbadac0)
            // compares +0x21 bit 3 with "a unit target (+0x60 bit 5) the caster is not allied to (0x1317800)":
            // both are 0 for a point target, so the flag does nothing here.
            bits: [
                0,
                0,
                u8::from(params.has(flag::TRANSIENT))
                    | u8::from(channeling_minimum) << 2
                    | u8::from(params.has(flag::RANGE_USE_CASTER_RADIUS)) << 3,
            ],
            params,
            stage: -1,
            timer: 0,
            stage_time: 0,
            token: NO_TOKEN,
            push: [0, 0],
            locked_vector: None,
            move_point: None,
            number: 0,
            fresh: true,
            held_move_point: None,
            placeholder: 0,
            marker: None,
            channel: 0,
            caster_type: unit.unit_type.clone(),
            cmd_flags,
        };
        // 0xba9e10: TransientPreferred makes an unqueued order Transient when 0xba7bb0 finds nothing in its way.
        if order.params.has(flag::TRANSIENT_PREFERRED) && transient_check(mover, &order)? == 0 {
            order.bits[2] |= 1;
        }
        let transient = order.bits[2] & 1 != 0;
        // 0xb8a850's AutoQueue block runs for an order that is not Transient (`vt+0x68`), with flags bit 8, no
        // flags & 6 and a sequence (`+0x78`); `0xb8bba0(unit, 0xb8c540)` first removes queued orders (`+0x20`
        // bit 1) without flags bit 21, which the port's queue never holds behind a cast head.
        let queue_behind = if has_head {
            if transient || cmd_flags & 0x100 == 0 || cmd_flags & 6 != 0 || sequence == 0 {
                return Err(format!("{abil}: a cast head outside 0xb8a850's AutoQueue block (Transient, flags {cmd_flags:#x})"));
            }
            if mover.queued.is_some() || mover.queued_cast.is_some() {
                return Err(format!("{abil}: 0xb8c540 / 0xb8c340 over an order queued behind the cast head"));
            }
            Self::head_takes_queue(mover, mover.cast.as_ref().expect("has_head"), &order)?
        } else {
            false
        };
        if !queue_behind {
            // 0xb8d030 / 0xb8d2b0: the unit bits that keep the order from starting.
            let raw = &mover.variants[0].unit;
            if raw.u8(0x3d) & 0xa != 0 || raw.u8(0x53) as i8 > 0 || raw.u8(0x54) as i8 > 0 || raw.u8(0x3b) & 0x20 != 0 {
                return Err("0xb8d030: unit state bits queue the cast".into());
            }
        }
        let replace_cast = has_head && !queue_behind;
        order.held_move_point = if queue_behind {
            // The flags bit 1 branch of 0xb8a850 appends the order without 0xb8b790.
            None
        } else if transient {
            // 0xb8a850 with order vt+0x68 (Transient): a head whose vt+0x58 (= 0xb18d30, the command button's
            // PreemptLevel, SAbilCmdButton +0x30) is below the order's is stopped (0xb8ccd0, or +0x20 |= 0x10 / 0x30);
            // the queue is otherwise left alone and 0xb8d2b0 runs the order at once (a unit with +0x3d & 8,
            // i8 +0x53 > 0 or +0x3b & 0x20 would push it in front: refused above).
            if let Some(head) = mover.order {
                let level = move_preempt_level(startup, mover.abil(), head.index)?;
                if level < order.params.preempt_level {
                    return Err(format!("{abil}: a Transient order above the head's PreemptLevel stops it (0xb8ccd0): not ported"));
                }
            }
            None
        } else {
            // A cast in the way hands the point on, unless its own end below forgets it (`cancel_cast`).
            let point = mover.order.map(|order| (order.target, order.target_z)).or_else(|| {
                mover.cast.as_ref()
                    .filter(|cast| !cast.params.has(flag::CLEAR_LAST_MOVE_TARGET))
                    .and_then(|cast| cast.held_move_point)
            });
            Self::cancel_move(mover, tag, &mut self.trigger_events);
            point
        };
        // 0xba9e10 -> 0xb18b60: the order serial.
        serial.allocate();
        sync_suppression(mover, unit);
        // 0xba9e10 (0xba9f3d..0xba9f5e): rec = 0xb6e740(unit, entry+0x238), 0xbf93b0(order+0xa0, rec).
        order.marker = effects.markers().hold(&marker_unit(startup, mover_link_bits(&self.movers, tag)?, tag, unit)?, &order.params.marker)?;
        // 0xba9f7d: 0xba9e10 ends in the tree build 0xbaebb0.
        if order.params.has(flag::IS_MOVE_EFFECT) {
            let mover = self.movers.get_mut(&tag).expect("mover above");
            order.move_point = super::move_location::build(&self.codec, startup, mover, abil, order.target.ok_or("move effect requires point")?)?;
        }
        // 0xba8290 -> 0xbab650: a placeholder for an order on a point (`+0x60` bit 4) whose `Placeholder` names a
        // unit type.
        if let Some(placeholder) = target.map(|p| placeholder(startup, unit, abil, p)).transpose()?.flatten() {
            order.placeholder = self.placeholders.allocate(placeholder)?;
        }
        if queue_behind {
            // 0xb8c340 found the head taking the command: the order's flags get `| 0x200002` (0xb18d90), and the
            // flags bit 1 branch appends it behind the head with `+0x20 |= 2` and 0xb18980: the trigger event
            // 0xb189b0(order, -2), then vt+0xf0 = 0xbab9b0 (0xbab650 places the placeholder, as above; 0xba16a0
            // hangs a marker only on a unit target). Its stage `+0x90` keeps the 0 of the new order: only the
            // start (vt+0xf8 = 0xba8290) writes -1 (sim-host, eternal 817: ArtanisPhasePrism behind
            // ArtanisBladeDash, `+0x3c` 0x5100 -> 0x205102, `+0x20` 3, stage 0 at its cancel).
            order.stage = 0;
            order.bits[0] |= 2;
            order.cmd_flags |= 0x20_0002;
            self.trigger_events.push((
                ScriptEvent::UnitAbility { unit: tag, target: target.map(Into::into), abil: abil.to_owned(), index, stage: -2 },
                format!("cast order queued behind the head of unit {tag:#x} (0xb18980)"),
            ));
            self.movers.get_mut(&tag).expect("mover above").queued_cast = Some(order);
            // 0xa547d0 -> 0xadd670.
            self.trigger_events.push((
                ScriptEvent::UnitOrder { unit: tag, abil: abil.to_owned(), index, target: target.map(Into::into) },
                format!("order of unit {tag:#x} (0xadd670)"),
            ));
            return Ok(());
        }
        if replace_cast {
            let mover = self.movers.get_mut(&tag).expect("mover above");
            let cast = mover.cast.take().expect("replace_cast checked above");
            let mut freed = Vec::new();
            let marker = Self::cancel_cast(startup, mover, tag, cast, true, &mut self.placeholders, &mut freed,
                &mut self.trigger_events)?;
            for id in freed {
                effects.free_channel_record(id)?;
            }
            effects.set_cast_head(tag, None);
            if let Some(slot) = marker {
                effects.markers().release(slot)?;
            }
        }
        effects.set_cast_head(tag, Some(abil));
        // 0xb185f0 -> 0xb189b0(order, -3 = c_unitAbilStageExecute), then vt+0xf8.
        self.trigger_events.push((
            ScriptEvent::UnitAbility { unit: tag, target: target.map(Into::into), abil: abil.to_owned(), index, stage: -3 },
            format!("cast order start of unit {tag:#x} (0xb189b0)"),
        ));
        let mover = self.movers.get_mut(&tag).expect("mover above");
        let mut events = Vec::new();
        effects.raise(&mut self.trigger_events);
        if approach(&self.codec, startup, mover, tag, &mut order, &mut events, effects)? {
            if transient {
                return Err(format!("{abil}: a Transient order still running after 0xb185f0 (0xb8d2b0 keeps it)"));
            }
            mover.cast = Some(order);
        } else {
            // 0xb8d2b0 / 0xb8bfb0: the started order is done: 0xb185b0 and the deferred deletion.
            self.finish_cast(startup, tag, order, &mut events, effects)?;
        }
        effects.raise(&mut events);
        self.trigger_events.append(&mut events);
        // 0xa547d0 -> 0xadd670.
        self.trigger_events.push((
            ScriptEvent::UnitOrder { unit: tag, abil: abil.to_owned(), index, target: target.map(Into::into) },
            format!("order of unit {tag:#x} (0xadd670)"),
        ));
        Ok(())
    }

    /// `0xb79f80` for a unit with a cast order (`0x9991ed`).
    pub(super) fn arrive_cast(&mut self, tag: u32) -> Result<(), String> {
        let Some(mover) = self.movers.get_mut(&tag) else { return Ok(()) };
        let Some(order) = mover.cast.as_ref().filter(|order| !order.fresh) else { return Ok(()) };
        let Some(point) = order.target else { return Ok(()) };
        for v in &mut mover.variants {
            arrive(&mut v.unit, &self.codec, point)?;
        }
        Ok(())
    }

    /// The order tick `0xb8c760` (`vt+0x100` = `0xbadac0`, `0x999240`) for a caster.
    pub(super) fn tick_cast(&mut self, startup: &StartupWorld, tag: u32, effects: &mut dyn CastEffects) -> Result<(), String> {
        let Some(mover) = self.movers.get_mut(&tag) else { return Ok(()) };
        let Some(mut order) = mover.cast.take() else { return Ok(()) };
        if std::mem::take(&mut order.fresh) {
            mover.cast = Some(order);
            return Ok(());
        }
        let mut events = Vec::new();
        let keep = order_tick(&self.codec, startup, mover, tag, &mut order, &mut events, effects)?;
        if keep {
            // 0xb8d890: a head kept by 0xb8b790 (+0x20 bit 3) that vt+0x60 no longer keeps is cancelled (0xb8d600,
            // 0xb18580) and the queue started.
            if order.bits[0] & 8 != 0
                && !effects.unit(tag).is_some_and(|u| u.modified("OrdersUninterruptible"))
                && !Self::cast_head_kept(mover, &order)?
            {
                return Err(format!("{}: a kept cast head cancelled by 0xb8d890 in stage {} is not ported", order.abil,
                    order.stage));
            }
            mover.cast = Some(order);
        } else {
            // 0xb8c760: a finished head -> 0xb8b280(unit, 1) -> 0xb185b0 and the deferred deletion.
            self.finish_cast(startup, tag, order, &mut events, effects)?;
            // 0xb8d890: with an order left, 0xb8bfb0(unit, 1) starts it.
            self.start_queued_move(startup, tag, &mut events, effects)?;
        }
        effects.raise(&mut events);
        self.trigger_events.append(&mut events);
        Ok(())
    }

    /// `CEffectCancelOrder` (`0xc51a40`) on `tag`, `Count` times (`+0xc`): with `Active` (flags `+0x158` bit 0)
    /// a matching head goes through `0xb8b280` (not ported); with `Queued` (bit 1) the orders behind the head are
    /// walked from index 1 and the first match is removed by `0xb8b5f0(unit, index, 0)` -> `0xb18580` (event -4,
    /// `vt+0x120` = `0xba2520`, see [`Motion::cancel_cast`]); the queue then deletes it (`vt+0x10`: the marker
    /// holder), whose marker slot is returned for the caller to release. `0xc52000` matches an order unless the
    /// effect is not `Uninterruptible` (bit 2) and the order is a kept head (`+0x20` bit 3); an empty `AbilCmd`,
    /// or one whose ability is not loaded (`0x5f11d0`), matches every order, otherwise the ability and the
    /// command index must be equal. `command` is that ability and index, `None` for a match of every order.
    pub(in super::super) fn cancel_order_effect(&mut self, startup: &StartupWorld, tag: u32,
        command: Option<(&str, u8)>, flags: u32, count: u32) -> Result<Vec<u32>, String> {
        let mut slots = Vec::new();
        for _ in 0..count {
            let Some(mover) = self.movers.get_mut(&tag) else { break };
            let matches = |abil: &str, index: u8, kept: bool| {
                (flags & 4 != 0 || !kept) && command.is_none_or(|(link, cmd)| link == abil && cmd == index)
            };
            // 0xf9b8860: the head; none ends the loop.
            let head = match (&mover.cast, &mover.order) {
                (Some(cast), _) => Some((cast.abil.clone(), cast.index, cast.bits[0] & 8 != 0)),
                (None, Some(order)) => Some((mover.abil().clone(), order.index, false)),
                (None, None) => None,
            };
            let Some((abil, index, kept)) = head else { break };
            if flags & 1 != 0 && matches(&abil, index, kept) {
                return Err(format!("{abil}: CEffectCancelOrder Active removes the head through 0xb8b280: not ported"));
            }
            if flags & 2 == 0 {
                break;
            }
            if mover.queued.is_some() {
                return Err("CEffectCancelOrder Queued over a move order queued behind a cast (0xb8b5f0)".into());
            }
            let Some(queued) = mover.queued_cast.as_ref() else { break };
            if !matches(&queued.abil, queued.index, queued.bits[0] & 8 != 0) {
                break;
            }
            let order = mover.queued_cast.take().expect("checked above");
            if let Some(slot) = Self::cancel_cast(startup, mover, tag, order, false, &mut self.placeholders,
                &mut self.freed_channels, &mut self.trigger_events)? {
                slots.push(slot);
            }
        }
        Ok(slots)
    }

    /// `0xb8bfb0(unit, 1)` on the move order a kept cast head had behind it (`Mover::queued`): `0xb185f0` ->
    /// `0xb189b0(order, -3)` and `vt+0xf8` = `0xb97d80` (the target through `0xb9a2d0` -> `0xb7ff30`), as a move
    /// order issued on an idle unit; its serial (`0xb18b60`) and event `0xadd670` came with the command.
    fn start_queued_move(&mut self, startup: &StartupWorld, tag: u32, events: &mut Events,
        effects: &mut dyn CastEffects) -> Result<(), String> {
        let Some(mover) = self.movers.get_mut(&tag) else { return Ok(()) };
        if let Some(cast) = &mover.queued_cast {
            return Err(format!("{}: 0xb8bfb0(unit, 1) starting a queued cast order is not ported", cast.abil));
        }
        let Some(queued) = mover.queued.take() else { return Ok(()) };
        if self.codec.get(mover.variants[0].unit.w(0x60)) == queued.target {
            return Err("0xb97d80: a queued move at the unit's own point completes immediately".into());
        }
        let unit = effects.unit(tag).ok_or("a queued move for a missing unit")?;
        sync_suppression(mover, unit);
        let token = issue(&self.codec, mover, queued.target, startup)?;
        mover.order = Some(MoveOrder { token, ..queued });
        events.push((
            ScriptEvent::UnitAbility { unit: tag, target: Some(queued.target.into()), abil: mover.abil().clone(), index: queued.index, stage: -3 },
            format!("queued order start of unit {tag:#x} (0xb189b0)"),
        ));
        Ok(())
    }
}

impl Motion {
    /// A finished order. `0xb185b0`: `0x953360(order+0x30, unit)` (a unit target's list for the player byte
    /// `[0x34ebe10]`; a point target has no unit, `+0x30` = 0, and it returns at once), the trigger event
    /// `0xb189b0(order, -6)`, then `vt+0x128` = `0xba2bf0`; the queue then deletes it (`vt+0x10` = `0xb473d0`) and
    /// `0x9b6430` gives every ability of the unit `vt+0x120` (as for the move order, not modelled: the effect
    /// abilities' `vt+0x120` is `0xb157e0`, `ret 0`).
    fn finish_cast(&mut self, startup: &StartupWorld, tag: u32, mut order: CastOrder, events: &mut Events,
        effects: &mut dyn CastEffects) -> Result<(), String> {
        events.push((
            ScriptEvent::UnitAbility { unit: tag, target: order.target.map(Into::into), abil: order.abil.clone(), index: order.index, stage: -6 },
            format!("cast order done of unit {tag:#x} (0xb185b0)"),
        ));
        effects.set_cast_head(tag, None);
        let mover = self.movers.get_mut(&tag).ok_or("finished cast order of a unit without a mover")?;
        // 0xba2bf0: 0xa3e610(+0xb0) the placeholder.
        if order.placeholder != 0 {
            self.placeholders.release(order.placeholder);
            order.placeholder = 0;
        }
        // A unit target's marker (+0xa0 with +0x60 bits 5 and 6, 0x63f2d0 -> 0x9962a0): a point target has none.
        // vt+0x158 (0xbad490, not Transient) with +0x22 bit 4: an actor message 0x1abcbe0; the port never sets it.
        if order.bits[2] & 0x10 != 0 {
            return Err("0xba2bf0: +0x22 bit 4 (0xbad490 -> 0x1abcbe0)".into());
        }
        // 0xba2c7c -> 0xbac060 (stage above Prep): DeferCooldown (0x179 & 0x80) spends the deferred cooldown once
        // (+0x21 bit 2).
        if order.stage > stage::PREP && order.params.has(flag::DEFER_COOLDOWN) && order.bits[1] & 4 == 0 {
            order.bits[1] |= 4;
            effects.spend_deferred_cooldown(tag, &order.abil)?;
        }
        // A stage above Approach with +0x21 bit 4 (the hold of 0xbad160 / 0xbae270): the bit cleared and 0xb884b0
        // when the unit still moves for the order's token.
        if order.stage > stage::APPROACH && order.bits[1] & 0x10 != 0 {
            order.bits[1] &= !0x10;
            release(mover, &order);
        }
        // Table 0xba3358: Approach 0xbad1d0, Channel 0xbad210, the others 0xbad280 (actor messages).
        match order.stage {
            stage::APPROACH => release(mover, &order),
            stage::CHANNEL => free_channel(&mut order, effects)?,
            _ => {}
        }
        // +0x20 bit 1 (0xb185f0 clears it) would end here.
        if order.bits[0] & 2 != 0 {
            return Err("0xba2bf0: +0x20 bit 1 on a finished order".into());
        }
        // 0xba2a20: ClearLastAttackTarget / ...OutOfRange (0x179 & 0x30) reset the target the attack ability (set
        // +0x60) keeps; the port gives no attack ability a target (its CRC payload is the empty one), so there is
        // nothing to clear. ClearLastMoveTarget (0x179 & 0x40): the move ability (set +0x61) vt+0x170 forgets its
        // point, which the port keeps in the order (`held_move_point`). A move order behind the cast starts next and
        // puts its own target there (vt+0x168 = 0xa528b0, `start_queued_move`).
        if order.held_move_point.is_some() && mover.queued.is_none() && !order.params.has(flag::CLEAR_LAST_MOVE_TARGET) {
            return Err(format!("{}: the move ability keeps its point past the cast (vt+0x170 not called)", order.abil));
        }
        // SetLastTarget (entry+0x390, -1 none): the unit type's PreferLastAttackTarget (+0xe2 bit 2) re-issues the
        // attack ability unless SetLastTarget is Move, ResumeLastMoveOrder (+0xe2 bit 3) the move ability unless it
        // is Attack.
        let unit_type = &order.caster_type;
        if order.params.set_last_target != -1 {
            for (name, skip) in [("PreferLastAttackTarget", 2), ("ResumeLastMoveOrder", 1)] {
                if order.params.set_last_target != skip && startup.unit_flag(unit_type, name)? {
                    return Err(format!("{}: {name} of {unit_type} re-issues an order after the cast (0xba2bf0): not ported", order.abil));
                }
            }
        }
        // 0xb473d0: the effect tree (+0xb8), the marker holder 0xbf93b0(+0xa0, 0).
        if let Some(slot) = order.marker.take() {
            effects.markers().detach(slot, tag);
            effects.markers().release(slot)?;
        }
        Ok(())
    }
}

impl Motion {
    /// `0xb8b790(unit, 1, 0)` on a cast order at the head of the queue, for a new order that replaces it. The head
    /// stays (`+0x20 |= 8`) when the unit's state bits hold it (refused by the caller) or `vt+0x60` = `0xbaaa90`
    /// says it may not be interrupted: `+0x21` bit 6, `UninterruptibleArray` (`entry+0x252`) of its stage, or in
    /// Approach a unit free to turn (`+0x4e` not above 0, `+0x3b` bit 7 and `+0x43` bit 1 clear) with
    /// `UninterruptibleTurn` (`entry+0x17c` bit 0; set for every `CAbilEffectTarget` by the heroes' defaults), the
    /// target visible (`0xba2400`: a point target without RequireTargetVision, refused when the order is made) and
    /// in range (`0xbaa850` -> `0xbaa090` with `+0x88`): turning to cast. An order with `+0x22`
    /// bit 0 (`vt+0x68` = `0xbaaa80`) would be dropped without a cancel. Otherwise `0xb18580`: the trigger event
    /// `0xb189b0(order, -4)` and `vt+0x120` = `0xba2520`, which ports here for the traced stage, Approach
    /// (sim-host, eternal 778: SgtHammerSpiderMines; calls `0xbad1d0`, `0xbad280`, `0xba2a20`):
    /// - `vt+0x158` (`0xbad490`) with `+0x22` bit 4: an actor message; the port never sets the bit;
    /// - a stage above Prep: `0xbac060`; `RefundArray` (`entry+0x17e`) of the stage: `0xbabbc0`, which only spends
    ///   from stage Channel on; `InterruptArray` (`entry+0x1a0`): `0xbabf60` spends `InterruptCost` (level
    ///   `+0x128`); `InterruptEffect` (`entry+0x428 + stage * 8`): `0xba37c0` launches it in the order's tree;
    /// - the placeholder `+0xb0` (`0xa3e610`); a unit target's marker (`+0xa0`, `+0x60` bits 5 and 6): a point
    ///   target has none; `+0x20` bit 1 ends here;
    /// - a stage above Approach with `+0x21` bit 4: the hold released (`0xb884b0`); the stage table (`0xba27ec`):
    ///   Approach `0xbad1d0`;
    /// - the trigger event `0xb189b0(order, 8 = Interrupt)`, two actor messages (`0xb15300`), then `0xba2a20`.
    /// The queue then deletes the order (`vt+0x10` = `0xb473d0`: the marker record holder `0xbf93b0`), whose slot
    /// is returned for the caller to release.
    /// `0xb8b790`'s test of a cast head: `vt+0x68` (`0xbaaa80`, `+0x22` bit 0) is refused, then `vt+0x60` =
    /// `0xbaaa90` (see [`Motion::cancel_cast`]): whether the head stays.
    pub(super) fn cast_head_kept(mover: &Mover, order: &CastOrder) -> Result<bool, String> {
        if order.bits[2] & 1 != 0 {
            return Err(format!("{}: a cast order with +0x22 bit 0 dropped without a cancel (0xbaaa80)", order.abil));
        }
        if order.bits[1] & 0x40 != 0 || order.params.uninterruptible & (1 << order.stage) != 0 {
            return Ok(true);
        }
        let u = &mover.variants[0].unit;
        if order.stage == stage::APPROACH && u.u8(0x4e) as i8 <= 0 && u.u8(0x3b) & 0x80 == 0 && u.u8(0x43) & 2 == 0
            && order.params.has(flag::UNINTERRUPTIBLE_TURN) {
            let here = probe_codec().get(agreed(mover, |u| u.w(0x60), "+0x60")?);
            return point_in_range(mover, order, here, order.range);
        }
        Ok(false)
    }

    /// `0xb8c340` -> the head's `vt+0x98` = `0xbad3d0(head, command)`: does the head take the new command behind
    /// it? An equal command (`0x202b5d0(head+0x30, command, 0, 0x41)`) first needs the head to stay (`vt+0x60` =
    /// `0xbaaa90`, [`Motion::cast_head_kept`]). Then a queued head takes it; otherwise the head's stage must be in
    /// its `AutoQueueArray` (record `+0x470`), and in stage 0 the head's target must be in range (`0xbaa090` with
    /// `+0x88`, `+0x21` bit 1, `+0x22` bit 3). A head that refuses is removed by `0xb8b280`.
    fn head_takes_queue(mover: &Mover, head: &CastOrder, new: &CastOrder) -> Result<bool, String> {
        let auto_queue = || -> Result<bool, String> {
            if head.bits[0] & 2 != 0 {
                return Ok(true);
            }
            let stage = u32::try_from(head.stage).map_err(|_| format!("{}: 0xbad3d0 on stage {}", head.abil, head.stage))?;
            if head.params.auto_queue >> stage & 1 == 0 {
                return Ok(false);
            }
            if stage > 0 {
                return Ok(true);
            }
            let here = probe_codec().get(agreed(mover, |u| u.w(0x60), "+0x60")?);
            point_in_range(mover, head, here, head.range)
        };
        if head.abil == new.abil && head.index == new.index {
            // 0x202b5d0 also compares flags & 0x15c29fd, `+9` and `+0x44`; when it finds the commands equal, an
            // interruptible head refuses at once. Both readings agree unless the head would take the command.
            let kept = Self::cast_head_kept(mover, head)?;
            let takes = auto_queue()?;
            if !kept && takes {
                return Err(format!("{}: 0xbad3d0 on an equal command needs 0x202b5d0's full comparison", head.abil));
            }
            return Ok(takes);
        }
        auto_queue()
    }

    pub(super) fn cancel_cast(startup: &StartupWorld, mover: &mut Mover, tag: u32, mut order: CastOrder,
        user_command: bool, placeholders: &mut super::super::placeholder_pool::PlaceholderPool,
        freed_channels: &mut Vec<u32>, events: &mut Events)
        -> Result<Option<u32>, String> {
        const STAGES: [&str; 9] = ["Approach", "Wait", "Prep", "Cast", "Channel", "Move", "Finish", "Bail", "Interrupt"];
        let abil = order.abil.clone();
        let name = usize::try_from(order.stage).ok().and_then(|stage| STAGES.get(stage))
            .ok_or_else(|| format!("{abil}: cancel of a cast order in stage {} (0xba2520)", order.stage))?;
        // A queued order (`+0x20` bit 1) is cancelled by 0xb8b5f0 without 0xb8b790's test.
        if order.bits[0] & 2 == 0 && Self::cast_head_kept(mover, &order)? {
            return Err(format!("{abil}: cancel of a cast order that 0xbaaa90 keeps (stage {name})"));
        }
        events.push((
            ScriptEvent::UnitAbility { unit: tag, target: order.target.map(Into::into), abil: abil.clone(), index: order.index, stage: -4 },
            format!("cast order cancel of unit {tag:#x} (0xb18580)"),
        ));
        if order.bits[2] & 0x10 != 0 {
            return Err("0xba2520: +0x22 bit 4 (0xbad490 -> 0x1abcbe0)".into());
        }
        let catalog = &startup.script_catalog;
        if order.stage > stage::PREP && order.params.has(flag::DEFER_COOLDOWN) && order.bits[1] & 4 == 0 {
            return Err(format!("{abil}: 0xbac060 needs the deferred cooldown at cancellation"));
        }
        // 0xba25a3 tests the refund bit for this stage before calling 0xbabbc0.
        if order.stage >= stage::CHANNEL
            && !matches!(catalog.get("abil", &abil, &format!("RefundArray[{name}]"))?, "" | "0")
        {
            return Err(format!("{abil}: 0xbabbc0 needs RefundArray[{name}]"));
        }
        match catalog.get("abil", &abil, &format!("InterruptArray[{name}]"))? {
            "" | "0" => {}
            _ => return Err(format!("{abil}: InterruptArray[{name}] spends InterruptCost (0xbabf60): not ported")),
        }
        let effect = catalog.get("abil", &abil, &format!("InterruptEffect[{name}]"))?;
        if !effect.is_empty() {
            return Err(format!("{abil}: InterruptEffect[{name}] {effect} (0xba37c0) is not ported"));
        }
        if order.placeholder != 0 {
            placeholders.release(order.placeholder);
            order.placeholder = 0;
        }
        // 0xba2520 ends here for a queued order (`+0x20` bit 1; a unit target's marker is not ported for it).
        if order.bits[0] & 2 != 0 {
            if order.target.is_none() {
                return Err(format!("{abil}: 0xba2520 on a queued order without a point target (0xa3e610 marker)"));
            }
            return Ok(order.marker.take());
        }
        if order.stage > stage::APPROACH && order.bits[1] & 0x10 != 0 {
            order.bits[1] &= !0x10;
            release(mover, &order);
        }
        // Table 0xba27ec over the stages 0..=6: Approach 0xbad1d0, Channel 0xbad210, the others 0xbad280 (actor
        // messages only); above Finish none is called.
        match order.stage {
            stage::APPROACH => release(mover, &order),
            // 0xbad210: the channel record back to the pool (the caller frees it: `Motion::freed_channels`).
            stage::CHANNEL => freed_channels.extend(take_channel(&mut order)?),
            _ => {}
        }
        events.push((
            ScriptEvent::UnitAbility { unit: tag, target: order.target.map(Into::into), abil: abil.clone(), index: order.index, stage: 8 },
            format!("cast order interrupt of unit {tag:#x} (0xb189b0)"),
        ));
        // 0xba2a20 as in `finish_cast`. The move ability keeps the point of the move order the cast removed unless
        // ClearLastMoveTarget forgets it (vt+0x170); a user command's move order sets the point again, a script
        // order's does not (`command_point`).
        if order.held_move_point.is_some() && !order.params.has(flag::CLEAR_LAST_MOVE_TARGET) && !user_command {
            return Err(format!("{abil}: the move ability keeps its point past the cancelled cast (vt+0x170)"));
        }
        Ok(order.marker.take())
    }
}

/// `0xbad210`: Chase (`+0x21` bit 5) would end its pursuit (`0xb97230`); the channel record back to the pool.
fn free_channel(order: &mut CastOrder, effects: &mut dyn CastEffects) -> Result<(), String> {
    if let Some(id) = take_channel(order)? {
        effects.free_channel_record(id)?;
    }
    Ok(())
}

/// `0xbad210` up to the pool: the id of the channel record to free.
fn take_channel(order: &mut CastOrder) -> Result<Option<u32>, String> {
    if order.bits[1] & 0x20 != 0 {
        return Err("0xbad210: +0x21 bit 5 (Chase, 0xb97230)".into());
    }
    let id = std::mem::take(&mut order.channel);
    Ok((id.wrapping_sub(1) <= 0xffff_fffd).then_some(id))
}

/// The PreemptLevel of the move order's command button (`CAbilMove` `CmdButtonArray[index]`, `SAbilCmdButton +0x30`).
fn move_preempt_level(startup: &StartupWorld, abil: &str, index: u8) -> Result<i32, String> {
    let entries = super::super::catalog_index_enums_generated::ENUM_ENTRIES;
    let start = entries.partition_point(|&(e, _, _)| e < "EAbilMoveCmd");
    let name = entries[start..]
        .iter()
        .take_while(|&&(e, _, _)| e == "EAbilMoveCmd")
        .find(|&&(_, i, _)| i == i32::from(index))
        .map(|&(_, _, name)| name)
        .ok_or_else(|| format!("EAbilMoveCmd {index}"))?;
    let text = startup.script_catalog.get("abil", abil, &format!("CmdButtonArray[{name}].PreemptLevel"))?;
    if text.is_empty() {
        return Ok(0);
    }
    text.parse().map_err(|_| format!("abil {abil} CmdButtonArray[{name}].PreemptLevel = {text:?}"))
}

pub(in super::super) type Events = Vec<(ScriptEvent, String)>;

/// `0xbad020(order, stage, time)`: the stage, its timer (`vt+0x68` Transient: 0; the cheat `0xba8fa0` is off) and
/// the trigger event `0xb189b0(order, stage)` when the stage changes. `0xbaf3c0` (see [`validate`]) between the stage
/// and the timer. In a stage of UseMarkerArray (`entry+0x248`) `0xba16a0` hangs the order's marker on the target unit
/// (`0x9961d0`): the caster for an order without a point; the end of the stage (`0xbad280` -> `0x9962a0`) takes it off.
fn set_stage(tag: u32, order: &mut CastOrder, stage: i32, time: i32, events: &mut Events, effects: &mut dyn CastEffects) -> Result<(), String> {
    let old = order.stage;
    if let (Some(slot), None) = (order.marker, order.target) {
        let marks = |stage: i32| (0..16).contains(&stage) && order.params.use_marker >> stage & 1 != 0;
        if marks(old) {
            effects.markers().detach(slot, tag);
        }
        if marks(stage) {
            effects.markers().attach(slot, tag)?;
        }
    }
    order.stage = stage;
    order.stage_time = 0;
    validate(order)?;
    order.timer = if order.bits[2] & 1 != 0 { 0 } else { time };
    if old != stage {
        events.push((
            ScriptEvent::UnitAbility { unit: tag, target: order.target.map(Into::into), abil: order.abil.clone(), index: order.index, stage },
            format!("cast stage {stage} of unit {tag:#x} (0xb189b0)"),
        ));
    }
    Ok(())
}

/// `0xbaf3c0`: for a stage in `ValidatedArray` (`entry+0x254`) `vt+0x148` = `0xbafec0`, the ability's command check
/// `0xba6820` on the order's target; a refusal bails the order (`0xba3920`), which the port does not reach.
fn validate(order: &CastOrder) -> Result<(), String> {
    if (0..16).contains(&order.stage) && order.params.validated >> order.stage & 1 != 0 {
        super::super::abil_effect_target::unported_order_check(&order.abil, order.index)?;
    }
    Ok(())
}

/// `0xba7bb0(target, unit, abil, 1)` for a point target: the result of the first failed test, 0 when the order can run
/// from where the unit stands. The unit off the point with Arc (`max(entry+0x1b8, 0x1c7)`) below a full turn must face
/// it ([`faces`], 0xc1). Then, unless `CursorRangeFlags` says the cursor was clamped, the point must not
/// lie within MinimumRange (`+0x1b4`, when positive and no more than Range; 0xc0) and must lie within Range (`+0x1b0`
/// below `0x16b000`, unit off the point; 0xbf), both by `0xbaa090` ([`point_in_range`]). RequireTargetVision
/// (`0x17a & 0x80`, 0x47) is refused when the order is made.
fn transient_check(mover: &Mover, order: &CastOrder) -> Result<u32, String> {
    let params = &order.params;
    let here = probe_codec().get(agreed(mover, |u| u.w(0x60), "+0x60")?);
    let Some(point) = order.target else { return Ok(0) };
    let on_point = here == point;
    let arc = params.arc.max(0x1c7);
    if arc < 0x8000 && !on_point && !faces(mover, here, point, arc)? {
        return Ok(0xc1);
    }
    if params.cursor_range_flags & 1 == 0
        && params.minimum_range > 0
        && params.minimum_range <= params.range
        && point_in_range(mover, order, here, params.minimum_range)?
    {
        return Ok(0xc0);
    }
    if params.cursor_range_flags & 2 == 0
        && params.range < HOLD_RANGE
        && !on_point
        && !point_in_range(mover, order, here, params.range)?
    {
        return Ok(0xbf);
    }
    if params.has(flag::REQUIRE_TARGET_VISION) {
        return Err(format!("{}: 0xba7bb0's target vision test 0x1331ab0", order.abil));
    }
    Ok(0)
}

/// `0xbad1d0`: a unit still moving for the order (its token is the unit's `+0xf1`) stops (`0xb884b0`).
fn release(mover: &mut Mover, order: &CastOrder) {
    if order.token == NO_TOKEN {
        return;
    }
    for v in &mut mover.variants {
        let u = &mut v.unit;
        if order.token == u.u8(0xf1) {
            u.set_u32(0xfc, 0);
            let state = u.u8(0xa3);
            u.set_u8(0xa3, if state < 7 { 0 } else { 7 });
        }
    }
}

/// `0xb7ff30` in every variant; the variants must agree on the token.
pub(super) fn issue_target(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, target: (i32, i32), abc: [i32; 3],
    flags: u32) -> Result<u8, String> {
    let rect = playable_rect(startup);
    let map = map_size(startup);
    let mut token = None;
    for v in &mut mover.variants {
        let got = point_target(codec, &mut v.unit, target, abc.map(|x| x as u32), flags, rect, map)
            .map_err(|Unported(reason)| reason.to_string())?
            .ok_or("0xb7ff30 refuses the cast target (+0x4d / +0x3b & 0x40)")?;
        if token.is_some_and(|t| t != got) {
            return Err("variants disagree on +0xf1".into());
        }
        token = Some(got);
    }
    mover.aim = target;
    token.ok_or_else(|| "a mover without variants".into())
}

/// `0xbac170`: stage Approach, then in range the cast stages, else the approach move `0xb7ff30(unit, target, a, a,
/// max(0x1c7, Arc), flags)` with `a = range - |push| * (CastIntroTime + PrepTime)`.
fn approach(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, tag: u32, order: &mut CastOrder,
    events: &mut Events, effects: &mut dyn CastEffects) -> Result<bool, String> {
    order.bits[2] &= 0xdf;
    set_stage(tag, order, stage::APPROACH, 0, events, effects)?;
    if order.bits[2] & 1 != 0 {
        // A Transient order (`vt+0x68`): `0xba7bb0(order+0x30, unit, abil, 1)`; 0 runs `0xbad1d0` (a Transient
        // order skips the unit's release; `0xbad280` sends the stage's actor messages) and `0xbad160`, and the
        // order goes on (1); any other result bails it (`0xba1760`, not ported).
        let result = transient_check(mover, order)?;
        if result != 0 {
            return Err(format!("{}: the bail 0xba1760 of a Transient order refused with {result:#x} is not ported", order.abil));
        }
        begin_cast(codec, startup, mover, tag, order, events, effects)?;
        return Ok(false);
    }
    if order.target.is_none() {
        return begin_cast(codec, startup, mover, tag, order, events, effects);
    }
    // 0xba2400: a point target without RequireTargetVision is visible.
    let visible = true;
    let state = agreed(mover, mover_state, "0xb7fe50")??;
    if order.params.has(flag::ALLOW_MOVEMENT) || state != 0 {
        let (inside, facing) = in_range(mover, order, false)?;
        if inside && facing && visible {
            release(mover, order);
            hold(codec, startup, mover, order)?;
            return begin_cast(codec, startup, mover, tag, order, events, effects);
        }
    }
    // vt+0x158 = 0xbad490 with +0x22 bit 4: an actor message (0x1abcc60), presentation.
    let u = &mover.variants[0].unit;
    let can_move = !(u.u8(0x4d) as i8 > 0 || u.u8(0x3b) & 0x40 != 0 || u.u8(0x39) & 1 != 0);
    order.bits[0] = if can_move { order.bits[0] | 0x80 } else { order.bits[0] & 0x7f };
    order.bits[1] = if visible { order.bits[1] | 1 } else { order.bits[1] & 0xfe };
    order.push = agreed(mover, push, "the push vector +0x120")?;
    let range = if order.bits[1] & 1 != 0 && order.bits[1] & 2 == 0 { order.range } else { 0 };
    let p = order.push;
    let speed = sqrt(((i64::from(p[1]) * i64::from(p[1])) >> 12) as u32 + ((i64::from(p[0]) * i64::from(p[0])) >> 12) as u32);
    let lead = ((i64::from(speed as i32) * i64::from(order.params.cast_intro.wrapping_add(order.params.prep_time))) >> 12) as i32;
    let arc = order.params.arc.max(0x1c7);
    let (a, flags) = if can_move {
        let f = order.params.flags;
        let flags = u32::from(order.bits[2] >> 1 & 4)
            | (f >> flag::NO_DECELERATION & 1) as u32
            | ((f >> flag::LINE_MOVEMENT & 1) as u32) << 1;
        (range.wrapping_sub(lead), flags)
    } else {
        (HOLD_RANGE, 4)
    };
    order.token = issue_target(codec, startup, mover, order.target.ok_or("move requires point")?, [a, a, arc], flags)?;
    order.number = effects.next_order_number();
    let state = agreed(mover, mover_state, "0xb7fe50")??;
    // The stage functions return 1 when the order is done; the port's `Ok(bool)` is whether it still runs. A
    // moving unit: 0, the order runs on.
    if state != 0 {
        return Ok(true);
    }
    approach_tick(codec, startup, mover, tag, order, events, effects)
}

/// `0xbaa090(unit, range, point target, +0x21 bit 1, +0x22 bit 3)` without RangeUsePathing (refused when the order
/// is made): `|here - target|² <= range²`; with RangeUseCasterRadius (`+0x22` bit 3) `0xb91bc0` -> `0x995260(unit,
/// range, point, 0)`: `r = radius + range` (`0x828f80`), out of range when `r < 0`, else `|here - target|² <= r²`; a
/// unit with a footprint (`+0x38 & 0x40`, `0x98acf0` over its shape) is not ported.
fn point_in_range(mover: &Mover, order: &CastOrder, here: (i32, i32), range: i32) -> Result<bool, String> {
    // Neither the point nor the unit bit of the target: 0xbaa090 leaves without a distance.
    let Some((tx, ty)) = order.target else { return Ok(true) };
    let d = [here.0.wrapping_sub(tx), here.1.wrapping_sub(ty)];
    if order.bits[2] & 8 == 0 {
        return Ok(len_sq(d) <= i64::from(range) * i64::from(range));
    }
    let u = &mover.variants[0].unit;
    if u.u8(0x38) & 0x40 != 0 {
        return Err("0x995260: the caster's footprint shape (0x98acf0)".into());
    }
    let r = radius(u).wrapping_add(range);
    Ok(r >= 0 && len_sq(d) <= i64::from(r) * i64::from(r))
}

/// `0xbad5a0(order, slop)`: (in range, facing). The range shrinks by the push vector's lead over the cast times; the
/// arc test is skipped for a full arc.
fn in_range(mover: &Mover, order: &CastOrder, slop: bool) -> Result<(bool, bool), String> {
    let codec = probe_codec();
    let u = &mover.variants[0].unit;
    let here = agreed(mover, |u| u.w(0x60), "+0x60")?;
    let here = codec.get(here);
    let Some(point) = order.target else { return Ok((true, true)) };
    let at_point = here == point;
    let p = order.push;
    let speed = sqrt(((i64::from(p[1]) * i64::from(p[1])) >> 12) as u32 + ((i64::from(p[0]) * i64::from(p[0])) >> 12) as u32);
    let lead = ((i64::from(speed as i32) * i64::from(order.params.cast_intro.wrapping_add(order.params.prep_time))) >> 12) as i32;
    let range = order.range.wrapping_sub(lead).wrapping_add(if slop { order.params.range_slop } else { 0 });
    let inside = if range >= HOLD_RANGE || at_point { true } else { point_in_range(mover, order, here, range)? };
    let arc = order.params.arc.wrapping_add(if slop { order.params.arc_slop } else { 0 }).max(0x1c7);
    if arc >= 0x8000 || at_point {
        return Ok((inside, true));
    }
    if order.params.has(flag::ALLOW_TURNING_SUPPRESSED) && (u.u8(0x4e) as i8 > 0 || u.u8(0x3b) & 0x80 != 0 || u.u8(0x43) & 2 != 0) {
        return Err("0xbad5a0: AllowTurningSuppressed of a unit that cannot turn (0x9b8450)".into());
    }
    Ok((inside, faces(mover, here, point, arc)?))
}

/// `0x994c50(unit, point, arc)`: twice the wrapped difference of the facing `+0x7c` and the direction to the point
/// (`0x30d620(dx, -dy)`) is within the arc. A unit that names another in `+0x28`, or whose squared distance is 0 in
/// 20.12, faces every point.
fn faces(mover: &Mover, here: (i32, i32), point: (i32, i32), arc: i32) -> Result<bool, String> {
    if agreed(mover, |u| u.i32(0x28), "+0x28")?.wrapping_add(1) & !1 != 0 {
        return Ok(true);
    }
    let d = [point.0.wrapping_sub(here.0), point.1.wrapping_sub(here.1)];
    let square = |c: i32| ((i64::from(c) * i64::from(c)) >> 12) as u32;
    if square(d[1]).wrapping_add(square(d[0])) == 0 {
        return Ok(true);
    }
    let toward = hots_replay_core::engine_math::atan2(d[0] as u32, 0u32.wrapping_sub(d[1] as u32)) as i32;
    let facing = agreed(mover, |u| u.i32(0x7c), "the facing +0x7c")?;
    Ok((toward.wrapping_sub(facing).wrapping_shl(17) >> 16).wrapping_abs() <= arc)
}

/// `0xbad0e0`: `+0x21 |= 0x10`, the unit holds (`0xb7ff30(unit, target, h, h, TrackingArc, 4)`, `h` = 0 with Chase).
fn hold(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, order: &mut CastOrder) -> Result<(), String> {
    order.bits[1] |= 0x10;
    let h = if order.params.has(flag::CHASE) { 0 } else { HOLD_RANGE };
    order.token = issue_target(codec, startup, mover, order.target.ok_or("move requires point")?, [h, h, order.params.tracking_arc], 4)?;
    Ok(())
}

/// `0xbad160`: Wait, `0xbb0220` (WaitToSpend is refused when the order is made), then `0xbacd40` (Prep).
fn begin_cast(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, tag: u32, order: &mut CastOrder, events: &mut Events, effects: &mut dyn CastEffects) -> Result<bool, String> {
    set_stage(tag, order, stage::WAIT, 0, events, effects)?;
    prep(codec, startup, mover, tag, order, events, effects)
}

/// `0xbacd40`: Prep with PrepTime (TargetVectorLock `+0xd4`, `entry+0x17d & 1`, saves the tree's target minus caster: its
/// `+0xf8`, the move point, when the MoveLocation projects (`+4` bit 6), else `+0xa8`, the order's target;
/// `vt+0x158` = `0xbad490` with `+0x22` bit 4 is an actor message). A PrepEffect (`entry+0x138`) that names a record
/// (`0x5f1510`) runs through `vt+0x150` = `0xbac6f0` with `+0x21` bit 6 set; a failed launch bails the order
/// (`0xbad280`, `0xba3920`, `0xba1760`; not ported). Then Cast when the timer has run out (`0xbad280` + `0xbac4d0`).
fn prep(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, tag: u32, order: &mut CastOrder, events: &mut Events, effects: &mut dyn CastEffects) -> Result<bool, String> {
    if order.params.has(flag::TARGET_VECTOR_LOCK) {
        let ([x, y], _) = effects.position_and_bounds(tag)?;
        let (tx, ty) = order.move_point.or(order.target).ok_or_else(|| format!("{} of unit {tag:#x}: a TargetVectorLock cast without a point (0xbacd40)", order.abil))?;
        order.locked_vector = Some([tx.wrapping_sub(x), ty.wrapping_sub(y)]);
    }
    let time = order.params.prep_time;
    set_stage(tag, order, stage::PREP, time, events, effects)?;
    if !order.params.prep_effect.is_empty() {
        order.bits[1] |= 0x40;
        let effect = order.params.prep_effect.clone();
        effects.raise(events);
        let result = launch(codec, startup, mover, tag, order, effects)?;
        if result != 0 {
            return Err(format!(
                "{}: PrepEffect {effect} of unit {tag:#x} fails with {result}: the bail 0xba3920 + 0xba1760 is not ported",
                order.abil
            ));
        }
        order.bits[1] &= !0x40;
    }
    if order.timer > 0 {
        return Ok(true);
    }
    cast(codec, startup, mover, tag, order, events, effects)
}

/// `0xbac6f0` (order `vt+0x150`). `0x201d1f0(abil+0x28, 1)` and the cost check `0xbaf510` (a copy of the level's
/// `Cost`, `+0x18`, checked by `0xaae400`, the same check as the command's `0xba6bb0`) are ported to the extent of
/// [`validate`]. `0xbaebb0` makes the order's effect tree (`+0xb8`): for a target without the vector bit (`+0x3c &
/// 0x800000`; `resolve` refuses vector commands) it reads VectorRange (`[entry+0x70][link & 0x1f] + 0x270`, min /
/// max) and uses it (`0x2f2dc00`, `0x13825e0`) when min <= max and either is not 0; the port refuses a non-zero
/// VectorRange in [`CastParams`]. In stage Channel `0xba8a20` applies PreEffectBehavior (`entry+0x148`) before and
/// PostEffectBehavior (`entry+0x160`) after a launch that succeeded (refused when set); TargetVectorLock
/// (`entry+0x17d & 1`) uses the displacement from Prep. `0xba8de0`: stage Prep runs the PrepEffect
/// (`entry+0x138`); stage Channel the Effect (`entry+0x140`), first spending the cost (`0xaacd60`, DeferCooldown
/// `0x179 & 0x80` zeroing the cooldown's TimeUse) when there is no Effect, it has no record (`0x5f1510`) or
/// `0xb30eb0` (the launch's checks on the tree with `+0x10 | 6`) passes. The port takes `0xb30eb0` as passing: a
/// launch that then fails bails the order, which is not ported. Then `0xb2f150` unless the effect is empty or has no
/// record (the catalog has it: [`CastParams`] keeps only present links). A non-zero result is a failure.
fn launch(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, tag: u32, order: &mut CastOrder, effects: &mut dyn CastEffects) -> Result<u32, String> {
    super::super::abil_effect_target::unported_order_check(&order.abil, order.index)?;
    // 0xbac82e: the order's effect tree is built anew (0xbaebb0), with the MoveLocation of IsMoveEffect.
    if order.params.has(flag::IS_MOVE_EFFECT) {
        order.move_point = super::move_location::build(codec, startup, mover, &order.abil, order.target.ok_or("move effect requires point")?)?;
    }
    // 0xbac991..0xbac9f4 rebuilds the point from the caster at launch via 0x980940.
    let target = if let Some([dx, dy]) = order.locked_vector {
        let ([x, y], [max_x, max_y]) = effects.position_and_bounds(tag)?;
        Some((x.wrapping_add(dx).clamp(0, max_x), y.wrapping_add(dy).clamp(0, max_y)))
    } else {
        order.target
    };
    let lock = order.locked_vector.is_some();
    let recorded = order.target.zip(order.target_z).filter(|_| !lock).map(|((x, y), z)| ([x, y], z));
    let outer = effects.command_point(recorded);
    let result = match order.stage {
        stage::PREP => effects.launch(&order.params.prep_effect, tag, target, 0, lock),
        stage::CHANNEL => {
            if !order.params.pre_effect_behavior.is_empty() {
                return Err(format!("{}: PreEffectBehavior {} (0xba8a20) is not ported", order.abil, order.params.pre_effect_behavior));
            }
            effects.spend_cost(tag, &order.abil, order.params.has(flag::DEFER_COOLDOWN))?;
            let result = if order.params.effect.is_empty() {
                0
            } else {
                effects.launch(&order.params.effect, tag, target, order.channel, lock)?
            };
            if result == 0 && !order.params.post_effect_behavior.is_empty() {
                return Err(format!("{}: PostEffectBehavior {} (0xba8a20) is not ported", order.abil, order.params.post_effect_behavior));
            }
            Ok(result)
        }
        other => Err(format!("0xbac6f0: the launch in stage {other} is not ported")),
    };
    effects.command_point(outer);
    // The effect may have turned the caster, or made it fly (0xb7e790).
    if let Some((facing, flying)) = effects.unit(tag).map(|unit| (unit.facing, unit.flying)) {
        super::take_facing(mover, facing);
        if flying && mover.flight.is_none() {
            let head = super::flight::attach(mover, Some(order))?;
            effects.suspended(tag, head);
        }
    }
    result
}

/// `0xbac4d0`: Cast with CastIntroTime; when it has run out (or a Transient order), `0xbac570` launches the effect.
fn cast(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, tag: u32, order: &mut CastOrder, events: &mut Events, effects: &mut dyn CastEffects) -> Result<bool, String> {
    let time = order.params.cast_intro;
    set_stage(tag, order, stage::CAST, time, events, effects)?;
    if order.bits[2] & 1 == 0 && order.timer > 0 {
        return Ok(true);
    }
    channel(codec, startup, mover, tag, order, events, effects)
}

/// `0xbac570`: Channel with the time of `0xba2840`: CastOutroTimeEffect's description time (`0xa8b190`,
/// [`CastEffects::effect_description_time`]) when it is set and its class describes, else CastOutroTime. A channel record (`0xb221d0`) goes to `+0x98`; `vt+0x150` = `0xbac6f0` runs with `+0x21` bit
/// 6 set; a failure bails the order (`0xbad210`, `0xba3920`, `0xba1760`; not ported). The order waits while the
/// timer runs, or (not Transient) while the record's count `+8` is positive: `0xc03940` / `0xc04210` count the
/// `CAbilAugment` abilities that hold the record, and no ported ability does, so the port's records keep 0. A
/// waiting Chase order (`entry+0x179 & 8`) also pursues its target (`+0x21 |= 0x20`, `0xb96f30`; refused). Otherwise
/// `0xbad210` and `0xbacbf0`.
fn channel(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, tag: u32, order: &mut CastOrder, events: &mut Events, effects: &mut dyn CastEffects) -> Result<bool, String> {
    let time = match order.params.cast_outro_effect.as_str() {
        "" => None,
        effect => effects.effect_description_time(tag, effect)?,
    };
    set_stage(tag, order, stage::CHANNEL, time.unwrap_or(order.params.cast_outro), events, effects)?;
    order.channel = effects.channel_record()?;
    order.bits[1] |= 0x40;
    effects.raise(events);
    let result = launch(codec, startup, mover, tag, order, effects)?;
    if result != 0 {
        return Err(format!(
            "{}: Effect {} of unit {tag:#x} fails with {result}: the bail 0xbad210 + 0xba3920 + 0xba1760 is not ported",
            order.abil, order.params.effect
        ));
    }
    order.bits[1] &= !0x40;
    if order.timer > 0 || (order.bits[2] & 1 == 0 && effects.channel_active(order.channel)) {
        if order.params.has(flag::CHASE) {
            return Err(format!("{}: a Chase order waiting in Channel (0xb96f30) is not ported", order.abil));
        }
        return Ok(true);
    }
    free_channel(order, effects)?;
    move_stage(codec, startup, mover, tag, order, events, effects)
}

/// `0xbacbf0`: Move with no time; a Transient order (`vt+0x68`), a unit with an external mover (`unit+0x1d0`) or one
/// without IsMoveEffect (`entry+0x17c & 8`) goes on to Finish (`0xbad280`, `0xbacb70`). Otherwise the MoveLocation
/// (`0x828a40` on the tree: the point the last build cached, `move_location.rs`) is the target of
/// `0xb7ff30(unit, point, 0, 0, TrackingArc, 4)` (token to `+0xc4`); a unit that does not move then (`0xb7fe50` != 0)
/// finishes at once, else the stage goes on as `0xbae5d0`.
fn move_stage(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, tag: u32, order: &mut CastOrder, events: &mut Events, effects: &mut dyn CastEffects) -> Result<bool, String> {
    set_stage(tag, order, stage::MOVE, 0, events, effects)?;
    if order.bits[2] & 1 != 0 || !order.params.has(flag::IS_MOVE_EFFECT)
        || agreed(mover, |u| u.u32(0x1d0) | u.u32(0x1d4), "+0x1d0")? != 0
    {
        return finish_stage(tag, order, events, effects);
    }
    let point = order.move_point.ok_or_else(|| {
        format!("{}: 0xbacbf0: a MoveLocation without a projection (0x828a40 -> 0xa20300) is not ported", order.abil)
    })?;
    order.token = issue_target(codec, startup, mover, point, [0, 0, order.params.tracking_arc], 4)?;
    if agreed(mover, mover_state, "0xb7fe50")?? != 0 {
        return finish_stage(tag, order, events, effects);
    }
    move_tick(mover, tag, order, events, effects)
}

/// `0xbae5d0`: one tick of stage Move. `0xba2970` reports the move done for mover state 2 (`0xb7fe50`), or for
/// states 1 / 6 when the caster is in range and facing (`0xbad5a0`, slop for 6); a moving caster (0) only with
/// AllowMovement (`entry+0x178 & 2`), unit state `+0xa3` 0xb or 6 and order `+0x21` bit 0. Not done: the stage goes
/// on unless the state is 6. Done: Finish (`0xbad280`, `0xbacb70`).
fn move_tick(mover: &mut Mover, tag: u32, order: &mut CastOrder, events: &mut Events, effects: &mut dyn CastEffects) -> Result<bool, String> {
    let state = agreed(mover, mover_state, "0xb7fe50")??;
    let done = match state {
        2 => true,
        1 | 6 => {
            let (inside, facing) = in_range(mover, order, state != 1)?;
            inside && facing
        }
        0 => {
            let a3 = agreed(mover, |u| u.u8(0xa3), "+0xa3")?;
            if order.params.has(flag::ALLOW_MOVEMENT) && matches!(a3, 6 | 0xb) && order.bits[1] & 1 != 0 {
                let (inside, facing) = in_range(mover, order, true)?;
                inside && facing
            } else {
                false
            }
        }
        _ => false,
    };
    if !done && agreed(mover, mover_state, "0xb7fe50")?? != 6 {
        return Ok(true);
    }
    finish_stage(tag, order, events, effects)
}

/// `0xbacb70`: Finish with FinishTime (`+0x240`). The order is done when the timer has run out, or at once when it is
/// interruptible (`vt+0x60` = `0xbaaa90`: `+0x21` bit 6 or UninterruptibleArray (`entry+0x252`) of the stage make it
/// uninterruptible; stage 0 has more tests) and `0xb7da50` finds a second order in the unit's queue (`+0x130`). The
/// port's queue holds the cast order alone (a Transient order runs outside it, the cast removes the move order).
fn finish_stage(tag: u32, order: &mut CastOrder, events: &mut Events, effects: &mut dyn CastEffects) -> Result<bool, String> {
    set_stage(tag, order, stage::FINISH, order.params.finish_time, events, effects)?;
    Ok(order.timer > 0)
}

/// `0xbadac0`: the order's tick. Returns whether the order is still running.
fn order_tick(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, tag: u32, order: &mut CastOrder,
    events: &mut Events, effects: &mut dyn CastEffects) -> Result<bool, String> {
    // +0xc0 += (dt << 8) >> 12 with dt = 0x1000 from the unit's time scale +0x294 (0xb17a60); the port has no time
    // scale modifiers.
    let dt = 0x1000i32;
    order.stage_time = order.stage_time.saturating_add(((i64::from(dt) << 8) >> 12) as i32).max(0);
    if order.bits[1] & 0x80 != 0 {
        return Err("0xbadac0: +0x21 bit 7 (0xba1760)".into());
    }
    // An order that was suspended (0xbab410): a stage outside PauseableArray bails it.
    if order.bits[2] & 2 != 0 && order.params.pauseable >> order.stage & 1 == 0 {
        return Err(format!("{}: 0xbadac0: a suspended order outside its PauseableArray bails (0xba1760)", order.abil));
    }
    if order.bits[2] & 0x20 != 0 {
        return Err("0xbadac0: +0x22 bit 5 with UpdateTarget (0xbad390)".into());
    }
    if (1..=5).contains(&order.stage) {
        // 0xbaa090(unit, RangeSlop + +0x88, target, +0x21 bit 1, +0x22 bit 3).
        let codec = probe_codec();
        let here = codec.get(agreed(mover, |u| u.w(0x60), "+0x60")?);
        let range = order.params.range_slop.wrapping_add(order.range);
        if !point_in_range(mover, order, here, range)? {
            return Err("0xbadac0: the caster left the slop range during the cast (0xba1760 / 0xbac170)".into());
        }
    }
    // 0xbadd86: 0xbaf3c0 before the stage switch.
    validate(order)?;
    match order.stage {
        stage::APPROACH => approach_tick(codec, startup, mover, tag, order, events, effects),
        stage::PREP => {
            order.timer = order.timer.wrapping_sub(dt);
            if order.timer > 0 {
                return Ok(true);
            }
            cast(codec, startup, mover, tag, order, events, effects)
        }
        stage::CAST => {
            order.timer = order.timer.wrapping_sub(dt);
            // unit+0x30 bit 51 holds the cast: not modelled, refused below when set.
            if order.timer > 0 {
                return Ok(true);
            }
            if mover.variants[0].unit.u32(0x34) >> 19 & 1 != 0 {
                return Err("0xbadac0: unit+0x30 bit 51 holds the cast".into());
            }
            channel(codec, startup, mover, tag, order, events, effects)
        }
        stage::CHANNEL => {
            if order.timer > 0 { order.timer = order.timer.wrapping_sub(dt); }
            if order.timer > 0 || (order.bits[2] & 1 == 0 && effects.channel_active(order.channel)) {
                return Ok(true);
            }
            free_channel(order, effects)?;
            move_stage(codec, startup, mover, tag, order, events, effects)
        }
        stage::MOVE => move_tick(mover, tag, order, events, effects),
        other => Err(format!("0xbadac0: cast stage {other} is not ported")),
    }
}

/// `0xbae270`: one tick of Approach for a point target.
fn approach_tick(codec: &PointCodec, startup: &StartupWorld, mover: &mut Mover, tag: u32, order: &mut CastOrder,
    events: &mut Events, effects: &mut dyn CastEffects) -> Result<bool, String> {
    // 0xbaf000: only a unit target with an alive unit. 0xa3ef10 (order+0xb0): the placeholder slot.
    let u = &mover.variants[0].unit;
    let can_move = !(u.u8(0x4d) as i8 > 0 || u.u8(0x3b) & 0x40 != 0 || u.u8(0x39) & 1 != 0);
    let reissue = can_move != (order.bits[0] >> 7 != 0) || agreed(mover, push, "+0x120")? != order.push;
    if reissue {
        // vt+0x68 (Transient) is refused; 0xbad280 is an actor message.
        release(mover, order);
        return approach(codec, startup, mover, tag, order, events, effects);
    }
    // 0xba2400: visible (no RequireTargetVision); +0x21 bit 0 unchanged.
    if !can_move {
        return Err("0xbae270: a caster that cannot move (0xbaa850)".into());
    }
    let state = agreed(mover, mover_state, "0xb7fe50")??;
    // 0xba2970.
    let mut inside = false;
    let bail = match state {
        2 => {
            inside = true;
            false
        }
        1 | 6 | 0 => {
            let test = state != 0
                || (order.params.has(flag::ALLOW_MOVEMENT)
                    && matches!(mover.variants[0].unit.u8(0xa3), 0xb | 6)
                    && order.bits[1] & 1 != 0);
            if test {
                let (range_ok, facing) = in_range(mover, order, state != 1)?;
                inside = range_ok && facing;
            }
            false
        }
        _ => true,
    };
    if bail {
        return Err(format!("0xbae270: mover state {state} bails the cast (0xba1760)"));
    }
    if inside {
        release(mover, order);
        hold(codec, startup, mover, order)?;
        return begin_cast(codec, startup, mover, tag, order, events, effects);
    }
    if mover_state(&mover.variants[0].unit)? != 1 {
        return Ok(true);
    }
    Err("0xbae270: the caster stopped out of range: re-approach 0xbad1d0 + 0xbac170 is not ported".into())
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
