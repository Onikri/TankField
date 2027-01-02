//! The `CAbilMorph` ability (`0x26af8a8`) and its order (`0x26ea750`, 0x1c0 bytes, made by `0xbbf800`). Ported: the
//! automatic issue of a `Flags[Automatic]` ability in the first part of the unit walk (`0x9b6860` -> `0xaa6420` ->
//! `vt+0xb0` = `0xbc4d30`), the command check `0xbbf9b0`, the construction `0xbc1720`, the start `0xbc05a0` for an
//! order without a target, stage Wait `0xbc5540` on the spot, the start of the morph `0xbc3f10` and its units
//! (`0xbc36b0`) with the section timers `0xbc3280`. What a section does to the unit fails closed, with its address.

use super::cast::{agreed, CastEffects, Events};
use super::*;
use hots_replay_core::random::EngineRandom;

/// `EAbilMorphSection`.
const SECTIONS: [&str; 6] = ["Abils", "Actor", "Collide", "Facing", "Mover", "Stats"];
/// `EAbilMorphStage` of the trigger events `0xb189b0(order, stage)`.
const STAGE_WAIT: i32 = 1;
const STAGE_UNIT_START: i32 = 14;
const STAGE_UNIT_END: i32 = 15;

/// One `SAbilMorphInfo` (0xe0 bytes).
struct MorphInfo {
    /// `+8` Unit.
    unit: String,
    /// `+0x10` CollideRange.
    collide_range: i32,
    /// `+0xd8`, `+0xdc` RandomDelayMin / RandomDelayMax (`CGameTime`).
    random_delay: [i32; 2],
    /// `+0x18 + 0x20 * section`: DurationArray Delay / Duration (`CGameTime`).
    durations: [[i32; 2]; 6],
    /// `+0x20 + 0x20 * section`: EffectArray Start / Finish (Cancel is the order's cancel), which `0xbc0970` runs at
    /// the start and the end of the section's Duration.
    effects: [[String; 2]; 6],
}

/// The state of a `CAbilMorph` order the port keeps (offsets of the engine order).
pub(super) struct MorphOrder {
    abil: String,
    infos: Vec<MorphInfo>,
    /// `+0xe4` is 2: the morph runs; before it the order waits (stage 1).
    started: bool,
    /// `Flags[WaitUntilStopped]`, `Flags[SuppressMovement]`.
    wait_until_stopped: bool,
    suppress_movement: bool,
    /// `Flags[IgnorePlacement]`: the morph starts where the unit stands, without a search.
    ignore_placement: bool,
    /// `+0x118` the order's own generator, seeded from stream 1.
    random: EngineRandom,
    /// `+0xe0` the current info, -1 before the first.
    info: i32,
    /// `+0x108` the random delay left before the sections run.
    delay: i32,
    /// `+0xf0 + 4 * section` the timers, `+0xe7 + section` the phases (0 Delay, 1 Duration, 2 done).
    timers: [i32; 6],
    phases: [u8; 6],
    /// The Abils section ran this tick: the unit leaves and rejoins the region tracker (`0xb4b980`).
    retyped: bool,
    /// `+0x1c`: the loop from which the queue ticks the order, `0x989880` at its creation (`0xb18390`); `0xb8d890`
    /// leaves the order while it is after the loop (`0x980420`), so an order issued in the ability tick waits for
    /// the next loop's queue tick (sim-host, eternal: issued in loop 769 with `+0x1c` 770, `0xbc4e70` from 770).
    start_loop: u32,
    /// The Collide section ran this tick: the unit's crowd mover takes its bits ([`Motion::after_morph_tick`]).
    collided: bool,
}

/// `Flags[name]` of `abil`.
fn flag(startup: &StartupWorld, abil: &str, name: &str) -> Result<bool, String> {
    match startup.script_catalog.get("abil", abil, &format!("Flags[{name}]"))? {
        "0" => Ok(false),
        "1" => Ok(true),
        other => Err(format!("abil {abil} Flags[{name}] = {other:?}")),
    }
}

/// The abilities of `unit_type` that `0xbc1600` sets `+0x18 |= 0x100` for: `CAbilMorph` with `Flags[Automatic]`.
pub(in super::super) fn automatic_abils(startup: &StartupWorld, unit_type: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for abil in startup.unit_type_abilities(unit_type)? {
        if is_automatic(startup, &abil)? {
            out.push(abil);
        }
    }
    Ok(out)
}

/// Whether `abil` is a `CAbilMorph` with `Flags[Automatic]`.
pub(in super::super) fn is_automatic(startup: &StartupWorld, abil: &str) -> Result<bool, String> {
    Ok(startup.script_catalog.record_class("abil", abil) == Ok("CAbilMorph") && flag(startup, abil, "Automatic")?)
}

/// `0xbc3f10` over the 0x13 classes of AbilClassEnableArray (`0x9b7150` -> `0xb13090`) and AbilClassDisableArray
/// (`0x9b6e50` -> `0xb12ef0`): the count `+0x31` of each of the unit's abilities with exactly that class (`0xaa5440`).
/// An ability whose count changes also gets its enable / disable method (`vt+0x1a0` / `vt+0x198`), which is not
/// ported, so a unit that has one is refused; without one both loops do nothing.
fn unchanged_classes(startup: &StartupWorld, abil: &str, unit_type: &str) -> Result<(), String> {
    let catalog = &startup.script_catalog;
    for other in startup.unit_type_abilities(unit_type)? {
        let class = catalog.record_class("abil", &other)?;
        for (array, method) in [("AbilClassEnableArray", "0xb13090"), ("AbilClassDisableArray", "0xb12ef0")] {
            match catalog.get("abil", abil, &format!("{array}[{class}]"))? {
                "0" => {}
                "1" => return Err(format!("{abil}: {array}[{class}] changes {other} of {unit_type} ({method}): not ported")),
                value => return Err(format!("abil {abil} {array}[{class}] = {value:?}")),
            }
        }
    }
    Ok(())
}

fn infos(startup: &StartupWorld, abil: &str) -> Result<Vec<MorphInfo>, String> {
    use hots_replay_core::catalog_value::{fixed, game_time};
    let catalog = &startup.script_catalog;
    let (_, layers) = catalog.record_layers("abil", abil)?;
    let count = super::super::ScriptCatalog::array_slots(&layers, "InfoArray")?.len();
    (0..count)
        .map(|index| {
            let get = |path: &str| catalog.get("abil", abil, &format!("InfoArray[{index}].{path}"));
            let time = |path: &str| -> Result<i32, String> {
                let text = get(path)?;
                game_time(text).ok_or_else(|| format!("abil {abil} InfoArray[{index}].{path} = {text:?}"))
            };
            // 0xbc3f10 / 0xbc49d0 register an info's Score with the player's unit statistics.
            if get("Score")? != "0" {
                return Err(format!("{abil}: 0xbc3f10 registers a morph with Score (0x98d920): not ported"));
            }
            let range = get("CollideRange")?;
            let mut durations = [[0; 2]; 6];
            let mut effects: [[String; 2]; 6] = Default::default();
            for ((section, durations), effects) in SECTIONS.iter().zip(&mut durations).zip(&mut effects) {
                for (phase, value) in ["Delay", "Duration"].iter().zip(durations) {
                    *value = time(&format!("SectionArray[{section}].DurationArray[{phase}]"))?;
                }
                for (which, link) in ["Start", "Finish"].iter().zip(effects) {
                    *link = get(&format!("SectionArray[{section}].EffectArray[{which}]"))?.to_owned();
                }
            }
            Ok(MorphInfo {
                unit: get("Unit")?.to_owned(),
                collide_range: fixed(range).ok_or_else(|| format!("abil {abil} CollideRange = {range:?}"))?,
                random_delay: [time("RandomDelayMin")?, time("RandomDelayMax")?],
                durations,
                effects,
            })
        })
        .collect()
}

impl Motion {
    /// `0x9b6860` -> `0xaa6420`: the abilities whose tick bit is set. Of the modelled ones only an automatic morph
    /// acts: `0xbc4d30` makes its command again as long as the unit has no order of the ability at the head.
    pub(super) fn tick_abilities(&mut self, startup: &StartupWorld, tag: u32, effects: &mut dyn CastEffects,
        serial: &mut hots_replay_core::sync_checksum::subsystems::OrderSerial) -> Result<(), String> {
        let Some(kind) = effects.unit(tag).map(|unit| unit.unit_type.clone()) else { return Ok(()) };
        if !self.automatic_abils.contains_key(&kind) {
            let abils = automatic_abils(startup, &kind)?;
            self.automatic_abils.insert(kind.clone(), abils);
        }
        for abil in self.automatic_abils[&kind].clone() {
            // 0xbc12f0: the head of the queue is this ability's order.
            if self.morphs.get(&tag).is_some_and(|order| order.abil == abil) {
                continue;
            }
            self.issue_morph(startup, tag, &abil, effects, serial)?;
        }
        Ok(())
    }

    /// `vt+0xd0` = `0xbbf9b0` and, when it passes, `vt+0xf8` = `0xbc0830`: the order `0xbbf800` queued by `0xb8a850`.
    fn issue_morph(&mut self, startup: &StartupWorld, tag: u32, abil: &str, effects: &mut dyn CastEffects,
        serial: &mut hots_replay_core::sync_checksum::subsystems::OrderSerial) -> Result<(), String> {
        let catalog = &startup.script_catalog;
        if self.morphs.contains_key(&tag) || self.movers.get(&tag).is_some_and(|m| m.order.is_some() || m.cast.is_some()) {
            return Err(format!("{abil}: an automatic morph behind another order (0xb8a850) is not ported"));
        }
        for name in ["Interruptible", "Transient", "BestUnit", "Birth", "AutoCast",
            "ShowPlaceholder", "MoveBlockers", "Produce", "DisableAbils", "DisableCollision"] {
            if flag(startup, abil, name)? {
                return Err(format!("{abil}: CAbilMorph Flags[{name}] is not ported"));
            }
        }
        let (_, layers) = catalog.record_layers("abil", abil)?;
        for array in ["ValidatorArray", "AbilLinkEnableArray", "AbilLinkDisableArray"] {
            if layers.iter().any(|layer| layer.nodes.iter().any(|node| node.path.as_ref() == array)) {
                return Err(format!("{abil}: CAbilMorph {array} is not ported"));
            }
        }
        let unit_type = effects.unit(tag).ok_or("an automatic morph of a removed unit")?.unit_type.clone();
        unchanged_classes(startup, abil, &unit_type)?;
        // 0xb13580: the command's Requirements.
        // The link is null when no layer sets it.
        let requirements = layers.iter().flat_map(|layer| layer.nodes.iter()).find_map(|node| match node.path.as_ref() {
            "CmdButtonArray" => node.attribute("Requirements"),
            "CmdButtonArray.Requirements" => node.attribute("value"),
            _ => None,
        }.filter(|link| !link.is_empty()));
        if let Some(requirements) = requirements {
            return Err(format!("{abil}: 0xb13580 asks the requirements {requirements}: not ported"));
        }
        let unit = effects.unit(tag).ok_or("an automatic morph of a removed unit")?;
        // 0xb131c0: a dead unit refuses (0x4a); +0x31 of the ability or +0x4f of the unit above 0 disables it.
        if !unit.is_alive() {
            return Ok(());
        }
        let abil_class = startup.script_catalog.record_class("abil", abil)?;
        if unit.ability_suppression(abil, abil_class) != 0 {
            return Err(format!("{abil}: the check of a disabled automatic morph (0xb131c0) is not ported"));
        }
        if unit.buffs.values().flatten().any(|s| s.state == 0 && s.flags.get("TransientMorph") == Some(&true)) {
            return Err(format!("{abil}: 0xbc5d40 makes the morph Transient (behavior state TransientMorph): not ported"));
        }
        let position = unit.position;
        let infos = infos(startup, abil)?;
        // 0xbbf9b0: without infos the result is 1; the last info's unit must exist and find a place on the spot.
        let Some(last) = infos.last() else { return Ok(()) };
        if last.unit.is_empty() {
            return Ok(());
        }
        effects.require_free_cost(abil)?;
        let ignore_placement = flag(startup, abil, "IgnorePlacement")?;
        if !ignore_placement && effects.morph_place(tag, &last.unit, last.collide_range)?.is_none() {
            return Ok(());
        }
        // 0xbc1720: the serial (0xb18b60) and the generator +0x118 from one draw of stream 1. The progress total
        // (+0x10c, +0x110) reads a copy of the generator; nothing modelled shows it.
        serial.allocate();
        let mut order = MorphOrder {
            abil: abil.to_owned(),
            infos,
            started: false,
            ignore_placement,
            wait_until_stopped: flag(startup, abil, "WaitUntilStopped")?,
            suppress_movement: flag(startup, abil, "SuppressMovement")?,
            random: EngineRandom::seeded(effects.random(1)),
            info: -1,
            delay: 0,
            timers: [0; 6],
            phases: [0; 6],
            retyped: false,
            start_loop: effects.order_start_loop(),
            collided: false,
        };
        // 0xb185f0 for an order without a target: stage -3, then vt+0xf8 = 0xbc05a0. The cost (0xaacd60) is free.
        let mut events = vec![event(tag, abil, -3)];
        // 0xbc43c0 (skipped with IgnorePlacement): the place of the first unit must be the unit's own point, else the
        // order moves there (0xbc4240).
        let first = &order.infos[0];
        if !ignore_placement && effects.morph_place(tag, &first.unit, first.collide_range)? != Some(position) {
            return Err(format!("{abil}: 0xbc4240 moves the unit to the place of {}: not ported", first.unit));
        }
        events.push(event(tag, abil, STAGE_WAIT));
        // 0xbc5540's test of the facing is skipped with IgnoreFacing.
        if !flag(startup, abil, "IgnoreFacing")? {
            return Err(format!("{abil}: 0xbc5540's test of the morph's facing is not ported"));
        }
        let done = self.wait_morph(&mut order, tag, &mut events, effects)?;
        self.trigger_events.append(&mut events);
        effects.raise(&mut self.trigger_events);
        self.after_morph_tick(tag, &mut order, effects)?;
        if done {
            effects.finish_morph(tag, &order.abil)?;
            if let Some(mover) = self.movers.get_mut(&tag) {
                for variant in &mut mover.variants {
                    let unit = &mut variant.unit;
                    unit.set_u8(0x39, unit.u8(0x39) & 0x1f);
                    unit.set_u8(0x3a, unit.u8(0x3a) & 0xf8);
                }
            }
            return Ok(());
        }
        self.morphs.insert(tag, order);
        Ok(())
    }

    /// `0xbc5540` in stage Wait: with WaitUntilStopped the order waits for the mover state `+0xa3` 0; then the place of
    /// the first unit must still be the spot, and `0xbc3f10` starts the morph.
    fn wait_morph(&mut self, order: &mut MorphOrder, tag: u32, events: &mut Events, effects: &mut dyn CastEffects)
        -> Result<bool, String> {
        if order.wait_until_stopped {
            if let Some(mover) = self.movers.get(&tag) {
                if agreed(mover, |u| u.u8(0xa3), "+0xa3")? != 0 {
                    return Ok(false);
                }
            }
        }
        let position = effects.unit(tag).ok_or("a morph of a removed unit")?.position;
        let first = &order.infos[0];
        if !order.ignore_placement && effects.morph_place(tag, &first.unit, first.collide_range)? != Some(position) {
            return Err(format!("{}: 0xbc5540 retries the place of {} (+0xc4): not ported", order.abil, first.unit));
        }
        order.started = true;
        if order.suppress_movement {
            effects.suppress_movement(tag, 1)?;
            if let Some(mover) = self.movers.get_mut(&tag) {
                for variant in &mut mover.variants {
                    let u = &mut variant.unit;
                    // 0x9b98c0(1): the velocity stops when nothing suppressed the movement before.
                    if u.u8(0x4d) as i8 <= 0 && u.u8(0x3b) & 0x40 == 0 {
                        u.set_w(0x74, [0, 0]);
                    }
                    u.set_u8(0x4d, u.u8(0x4d).wrapping_add(1));
                    u.set_u8(0x4e, u.u8(0x4e).wrapping_add(1));
                }
            }
        }
        next_unit(order, tag, events, effects)
    }

    /// What a tick of a morph order left for the motion state: the region tracker's moved units after the Abils
    /// section (`0xb4b980`), and after the Collide section (`0x9b9fe0`) the crowd's copy of the unit: `+0x39 |= 0x80`
    /// (the crowd pass refuses a unit whose type link +0x20 it would read), `+0x3b |= 2` (the push-out request) and
    /// the radius of the Collide aspect's type (record `+0xf0`, read through `0x828f80`), as
    /// `type_change::aspect_section` set it on the unit.
    fn after_morph_tick(&mut self, tag: u32, order: &mut MorphOrder, effects: &mut dyn CastEffects)
        -> Result<(), String> {
        if std::mem::take(&mut order.retyped) {
            self.moved_units.push((tag, true));
        }
        if std::mem::take(&mut order.collided) {
            if let Some(mover) = self.movers.get_mut(&tag) {
                let radius = effects.unit(tag).ok_or("0x9b9fe0: the unit is gone")?.radius() as i32;
                mover.kind.record[0xf0..0xf4].copy_from_slice(&radius.to_le_bytes());
                for variant in &mut mover.variants {
                    variant.unit.type_obj[0xf0..0xf4].copy_from_slice(&radius.to_le_bytes());
                    variant.unit.set_u8(0x39, variant.unit.u8(0x39) | 0x80);
                    variant.unit.set_u8(0x3b, variant.unit.u8(0x3b) | 2);
                }
            }
        }
        Ok(())
    }

    /// The queue tick `0xb8c760` -> `0xbc4e70` in stage 2: the validators (refused at the issue), then `0xbc3280`.
    pub(super) fn tick_morph(&mut self, tag: u32, effects: &mut dyn CastEffects) -> Result<(), String> {
        let Some(mut order) = self.morphs.remove(&tag) else { return Ok(()) };
        let mut events = Vec::new();
        // 0x989880 is the loop + 1 while the game steps, so `+0x1c > loop` is `+0x1c >= 0x989880` now.
        if order.start_loop >= effects.order_start_loop() {
            self.morphs.insert(tag, order);
            return Ok(());
        }
        let done = if order.started {
            sections(&mut order, tag, true, &mut events, effects)?
        } else {
            self.wait_morph(&mut order, tag, &mut events, effects)?
        };
        self.trigger_events.append(&mut events);
        effects.raise(&mut self.trigger_events);
        self.after_morph_tick(tag, &mut order, effects)?;
        if done {
            effects.finish_morph(tag, &order.abil)?;
            if let Some(mover) = self.movers.get_mut(&tag) {
                for variant in &mut mover.variants {
                    let unit = &mut variant.unit;
                    unit.set_u8(0x39, unit.u8(0x39) & 0x1f);
                    unit.set_u8(0x3a, unit.u8(0x3a) & 0xf8);
                }
            }
            return Ok(());
        }
        self.morphs.insert(tag, order);
        Ok(())
    }
}

fn event(tag: u32, abil: &str, stage: i32) -> (ScriptEvent, String) {
    (
        ScriptEvent::UnitAbility { unit: tag, target: None, abil: abil.to_owned(), index: 0, stage },
        format!("morph stage {stage} of unit {tag:#x} (0xb189b0)"),
    )
}

/// `0xbc36b0`: the next info, its unit as the unit's pending type (`0x9b9470`: `unit+0x20`), its random delay
/// (`0x1f22b70`: `min + ((draw & 0xfff) * (max - min) >> 12)`) and the sections from their Delay. Returns whether the
/// order is done.
fn next_unit(order: &mut MorphOrder, tag: u32, events: &mut Events, effects: &mut dyn CastEffects) -> Result<bool, String> {
    let next = (order.info + 1) as usize;
    let Some(info) = order.infos.get(next) else { return Ok(true) };
    order.info = next as i32;
    if info.unit.is_empty() {
        return Ok(true);
    }
    if next > 0 {
        return Err(format!("{}: 0x9b9550 completes the unit {} before the next one: not ported", order.abil, order.infos[next - 1].unit));
    }
    effects.morph_pending(tag, &info.unit)?;
    events.push(event(tag, &order.abil, STAGE_UNIT_START));
    let [min, max] = info.random_delay;
    let draw = effects.draw(&mut order.random);
    order.delay = order.delay.wrapping_add(
        ((i64::from(draw & 0xfff) * i64::from(max.wrapping_sub(min))) >> 12) as i32 + min,
    );
    // 0xbc45b0 in phase 0: the timer gains the Delay; the Actor section sends an actor message.
    for (section, durations) in info.durations.iter().enumerate() {
        order.phases[section] = 0;
        order.timers[section] = order.timers[section].wrapping_add(durations[0]);
    }
    sections(order, tag, false, events, effects)
}

/// `0xbc3280(order, tick)`: the random delay, then each section's phases. The step is 0x1000 scaled by the time rate
/// `unit+0x294` and the behaviors' query 0x16 (neither modelled, as for the cooldowns). A section's timer loses a step
/// each time it is looked at, also at the start of the unit. Returns whether the order is done.
fn sections(order: &mut MorphOrder, tag: u32, tick: bool, events: &mut Events, effects: &mut dyn CastEffects)
    -> Result<bool, String> {
    const STEP: i32 = 0x1000;
    if tick && order.delay > 0 {
        order.delay -= STEP;
    }
    if order.delay > 0 {
        return Ok(false);
    }
    let mut running = false;
    for section in 0..SECTIONS.len() {
        while order.phases[section] != 2 {
            order.timers[section] -= STEP;
            if order.timers[section] > 0 {
                break;
            }
            finish_phase(order, tag, section, events, effects)?;
            // 0xbc3280 after fbc45b0: `if (vt+0x68 == 0 && timer > 0) break` (the duration just added is not
            // counted down in the same loop tick; 0xbf4b0 / 0xbc1ed0: vt+0x68 is false for a non-instant morph).
            if order.timers[section] > 0 {
                break;
            }
        }
        running |= order.phases[section] != 2;
    }
    if running {
        return Ok(false);
    }
    events.push(event(tag, &order.abil, STAGE_UNIT_END));
    next_unit(order, tag, events, effects)
}

/// The end of a section's phase in `0xbc3280`, then `0xbc45b0` for the next one. At the end of the Duration the
/// section's Finish effect runs (`0xbc0970(order, 1, section)`) and the order raises the section's end stage; the
/// timer is set to 0 and `0xbc45b0` adds the next phase's duration. A section that enters its Duration runs its Start
/// effect (`0xbc0970(order, 0, section)`), raises its start stage and changes the unit (the jump table at 0xbc4988).
fn finish_phase(order: &mut MorphOrder, tag: u32, section: usize, events: &mut Events, effects: &mut dyn CastEffects)
    -> Result<(), String> {
    let ended = order.phases[section];
    if ended == 1 {
        section_effect(order, section, 1)?;
    }
    order.phases[section] = ended + 1;
    if ended == 1 {
        // 0xbc3280's switch on the section after the phase byte is raised.
        events.push(event(tag, &order.abil, 2 * section as i32 + 3));
        if matches!(section, 3 | 4) {
            effects.morph_section(tag, section, &order.abil, true)?;
        }
    }
    order.timers[section] = 0;
    // 0xbc45b0: the order's vt+0x68 is false for a morph that is not instant (0xbc1ed0).
    let phase = order.phases[section];
    if phase == 2 {
        return Ok(());
    }
    order.timers[section] = order.timers[section].wrapping_add(order.infos[order.info as usize].durations[section][1]);
    section_effect(order, section, 0)?;
    events.push(event(tag, &order.abil, 2 * section as i32 + 2));
    section_action(order, tag, section, effects)
}

/// `0xbc0970(order, which, section)`: the section's Start (0) or Finish (1) effect of the current info.
fn section_effect(order: &MorphOrder, section: usize, which: usize) -> Result<(), String> {
    let link = &order.infos[order.info as usize].effects[section][which];
    if link.is_empty() {
        return Ok(());
    }
    Err(format!("{}: SectionArray[{}].EffectArray[{}] = {link} (0xbc0970) is not ported", order.abil, SECTIONS[section],
        ["Start", "Finish"][which]))
}

/// What a section does to the unit when its Duration starts (`0xbc45b0`, jump table at 0xbc4988).
fn section_action(order: &mut MorphOrder, tag: u32, section: usize, effects: &mut dyn CastEffects)
    -> Result<(), String> {
    match section {
        0 => {
            let old = effects.unit(tag).ok_or("0x9b9cb0: the unit is gone")?.unit_type.clone();
            let new = order.infos[order.info as usize].unit.clone();
            effects.morph_abilities(tag, &old, &new)?;
            order.retyped = true;
            Ok(())
        }
        1 | 3 | 4 => effects.morph_section(tag, section, &order.abil, false),
        2 => {
            effects.morph_section(tag, section, &order.abil, false)?;
            order.collided = true;
            Ok(())
        }
        5 => effects.morph_section(tag, section, &order.abil, false),
        _ => Err(format!("{}: section {} of the morph to {}: is not ported", order.abil, SECTIONS[section],
            order.infos[order.info as usize].unit)),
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
