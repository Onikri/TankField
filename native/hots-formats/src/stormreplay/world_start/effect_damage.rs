//! `CEffectDamage` (`0xc41270` -> `0xc40990` -> `0xa89d60`): one hit on the impact unit.
//!
//! Ported: the amount (`0xa86b70`, `0xa873b0`: accumulators, attribute bonuses and factors, flat and multiplicative
//! modifiers), the armor (`0xa884a0`), the shield / life split (`0xa8a020`), the scores (`0x9dfea0`, `0x9e0450`), the player and unit damage
//! timers, the damage trigger event (`0xadd520`) and the property events (`0xaaaa50`). Splash areas (`0xc43570`),
//! vital fractions (`0xa87fe0`), buffs that change dealt damage (`0xa862f0`), a damage response
//! that runs (`0xc20130`), armor accumulators and cap overrides (`0xc14ef0`), leech (`0xa88e80`), the reveal of the attacker (`0xc1e8f0`) and death (`0xaa90f0`) fail
//! closed under those addresses.
//!
//! Reference: eternal, loops 786-824 (host call trace of the engine functions above).

use super::{
    accumulator::{self, AccumulatorHost, ApplicationRule},
    replay_effects::{field, fixed, query_token_count_with, Context, Effects},
    unit_pool::{DamageHit, Unit},
    ScriptCatalog,
};
use crate::stormmap::{CatalogNode, CatalogRecord};
use hots_replay_core::{
    catalog_value::parse_fixed,
    galaxy_runtime::{DamageInput, WorldEvent},
};
use std::collections::{BTreeMap, BTreeSet};

const ONE: i32 = 0x1000;
/// Slots of `UnitPool::damage_scores`.
const SCORE_LIFE_DEALT: usize = 0;
const SCORE_SHIELDS_DEALT: usize = 1;
const SCORE_LIFE_TAKEN: usize = 2;
const SCORE_SHIELDS_TAKEN: usize = 3;

fn scale(value: i32, factor: i32) -> i32 {
    ((i64::from(value) * i64::from(factor)) >> 12) as i32
}

/// `EDamageKind`.
const DAMAGE_KINDS: [&str; 3] = ["Splash", "Basic", "Ability"];

/// `0xa86820`, `0xa884a0`: an armor inside its caps, a hundredth of which (towards zero) is taken off the amount.
fn mitigate(amount: i32, armor: i32, [lowest, highest]: [i32; 2]) -> i32 {
    let armor = if armor < lowest { lowest } else { armor.min(highest) };
    let part = armor / 100;
    if part <= 0 { amount.wrapping_add(scale(amount, -part)) } else { amount.wrapping_sub(scale(amount, part)) }
}

/// `0xa87980`: half the sum of the smallest and the largest non-zero factor, towards zero.
fn attribute_factor(factors: &[i32]) -> i32 {
    let low = factors.iter().copied().filter(|&v| v != 0).min();
    let high = factors.iter().copied().filter(|&v| v != 0).max();
    low.zip(high)
        .map_or(0, |(low, high)| ((i64::from(low) + i64::from(high)) / 2) as i32)
}

/// `0xa171f0`: a score's own unit from a 20.12 amount.
fn score_amount(kind: &str, value: i32) -> Result<i32, String> {
    match kind {
        "Integer" | "0" => Ok(value >> 12),
        "Fixed" | "1" => Ok(value),
        "Time" | "2" => Ok(value.wrapping_shl(4) >> 12),
        other => Err(format!("0xa171f0: score type {other:?}")),
    }
}

/// `SEffectModifier` entries of a string-indexed array, later layers over earlier ones by index.
fn modifiers<'a>(
    layers: &[&'a CatalogRecord],
    array: &str,
) -> Result<Vec<BTreeMap<String, &'a str>>, String> {
    let mut entries: BTreeMap<String, BTreeMap<String, &'a str>> = BTreeMap::new();
    let mut count = 0usize;
    for record in layers {
        for (id, node) in record.nodes.iter().enumerate().filter(|(_, node)| node.path.as_ref() == array) {
            let key = node.attribute("index").map_or_else(|| count.to_string(), str::to_owned);
            count += 1;
            if node.attribute("removed") == Some("1") {
                entries.remove(&key);
                continue;
            }
            let entry = entries.entry(key).or_default();
            for (name, value) in node.attributes.iter().filter(|(name, _)| !name.eq_ignore_ascii_case("index")) {
                entry.insert(name.to_ascii_lowercase(), value);
            }
            for child in record.nodes.iter().filter(|child| child.parent == Some(id as u32)) {
                let name = child.path.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
                entry.insert(name, child.attribute("value").unwrap_or_default());
            }
        }
    }
    let known = ["validator", "accumulator", "modifier", "crit"];
    match entries.values().flat_map(BTreeMap::keys).find(|name| !known.contains(&name.as_str())) {
        Some(name) => Err(format!("{array}.{name}: not a field of SEffectModifier")),
        None => Ok(entries.into_values().collect()),
    }
}

/// Every authored node of `path` and below it, base layer first.
fn authored<'a>(layers: &[&'a CatalogRecord], path: &str) -> Vec<&'a CatalogNode> {
    layers
        .iter()
        .flat_map(|record| record.nodes.iter())
        .filter(|node| node.path.strip_prefix(path).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')))
        .collect()
}

fn nonzero(value: Option<&str>) -> bool {
    value.is_some_and(|text| !text.is_empty() && parse_fixed(text) != Some(0))
}

struct Accumulated<'a, 'w> {
    effects: &'a Effects<'w>,
    ctx: Context,
}

impl AccumulatorHost for Accumulated<'_, '_> {
    fn resolve_unit(&self, value: Option<&str>, effect: Option<&str>, history: Option<&str>) -> Result<u32, String> {
        if history.is_some() {
            return Err("accumulator UnitSource.History needs effect history selection".into());
        }
        let Some(ctx) = self.effects.selector_node(effect, self.ctx)? else { return Ok(0) };
        match value.unwrap_or("Caster") {
            "Caster" => Ok(ctx.caster),
            "Source" => Ok(ctx.source),
            "Target" => Ok(ctx.target),
            other => Err(format!("accumulator UnitSource {other:?}")),
        }
    }
    fn token_count(&self, unit: u32, token: &str) -> Result<i32, String> {
        self.effects.units.get(unit).map_or(Ok(0), |unit| {
            query_token_count_with(self.effects.catalog, unit, token).map(|(count, _)| count)
        })
    }
    fn vital(&self, unit: u32, vital: &str) -> Result<(i32, i32), String> {
        let slot = ["Life", "Shields", "Energy"].iter().position(|name| *name == vital).ok_or("accumulator vital")?;
        let unit = self.effects.units.get(unit).ok_or("accumulator vital of a removed unit")?;
        Ok((unit.current_vitals[slot], unit.max_vitals[slot]))
    }
    fn max_vital_for_fractional_damage(&self, _: &str) -> Result<Option<i32>, String> {
        Err("0xc2efad: CGame.MaxVitalForFractionalDamage in a damage accumulator".into())
    }
    fn game_time_and_loop(&self) -> Result<(i32, u32), String> {
        Err("0xc2e1f0: a timed damage accumulator".into())
    }
    fn behavior_timestamp_elapsed(&self, _: u32, _: &str) -> Result<Option<i32>, String> {
        Err("0xc3b4f0: a timed damage accumulator".into())
    }
    fn effect_start_game_time(&self, _: &str) -> Result<Option<i32>, String> {
        Err("0xc2e970: a timed damage accumulator".into())
    }
    fn resolve_location_point(&self, _: Option<&str>, _: Option<&str>, _: Option<&str>) -> Result<[i32; 2], String> {
        Err("0xc2d150: a distance damage accumulator".into())
    }
    fn unit_position(&self, unit: u32) -> Result<[i32; 2], String> {
        self.effects.units.get(unit).map(|unit| unit.position).ok_or_else(|| "accumulator position".into())
    }
    fn behavior_timestamp_anchor(&self, _: u32, _: &str) -> Result<Option<[i32; 2]>, String> {
        Err("0xc2d2b0: a traveled distance damage accumulator".into())
    }
    fn tracked_units(&self, _: u32, _: &str) -> Result<Vec<u32>, String> {
        Err("0xc307f0: a tracked unit damage accumulator".into())
    }
    fn parse_unit_filter(&self, _: &str) -> Result<[u64; 2], String> {
        Err("0xc30486: a tracked unit damage accumulator".into())
    }
    fn tracked_unit_passes_filter(&self, _: u32, _: u32, _: [u64; 2]) -> Result<bool, String> {
        Err("0xc30486: a tracked unit damage accumulator".into())
    }
    fn validate_tracked_unit(&self, _: u32, _: u32, _: &[&str]) -> Result<bool, String> {
        Err("0xc3058b: a tracked unit damage accumulator".into())
    }
}

/// The side of a damage event (`0x26eecb0`, event 8) a buff is on.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Attacker,
    Defender,
}

/// What a damage response tests of the hit.
#[derive(Clone, Copy)]
struct Blow<'a> {
    effect: &'a str,
    ctx: Context,
    side: Side,
    amount: i32,
    /// `1 << EDamageKind`.
    kind: u8,
}

fn damage_flag(layers: &[&CatalogRecord], name: &str) -> bool {
    field(layers, &format!("Flags[{name}]")) == Some("1")
}

impl Effects<'_> {
    /// `0xc41270`. A hit takes one number of the game's effect counter, whether its unit is there or not
    /// (`0xc41270` at its end), and a second one once the unit takes it (`0xc40990`).
    pub(super) fn damage(&mut self, id: &str, layers: &[&CatalogRecord], ctx: Context) -> Result<(), String> {
        for (path, needs) in [
            ("AreaArray", "0xc43570"),
            ("IncludeArray", "0xc43570"),
            ("VitalFractionMax", "0xa87fe0"),
            ("AmountArray", "0xa86b70"),
            ("LeechFraction", "0xa88e80"),
            ("LeechFlatModifierArray", "0xa88e80"),
            ("LeechMultiplicativeModifierArray", "0xa88e80"),
        ] {
            let used = authored(layers, path).iter().any(|node| {
                node.attributes.iter().any(|(name, value)| !name.eq_ignore_ascii_case("index") && nonzero(Some(value)))
            });
            if used {
                return Err(format!("{needs}: effect {id:?} {path}"));
            }
        }
        let location = field(layers, "ImpactLocation").or_else(|| field(layers, "ImpactLocation.Value"));
        let Some(node) = self.selector_node(field(layers, "ImpactLocation.Effect"), ctx)? else {
            self.units.next_effect_number();
            return Ok(());
        };
        let target = match location {
            None | Some("TargetUnitOrPoint" | "TargetUnit") => node.target,
            Some("SourceUnit") => node.source,
            Some("CasterUnit") => node.caster,
            _ => return Err(format!("0x828a40: effect {id:?} ImpactLocation {location:?}")),
        };
        let hit = Context { target, ..ctx };
        let history = self.open_history(layers, "ImpactLocation.History", target)?;
        let accepted = self.units.get(hit.target).is_some()
            && match field(layers, "ImpactUnitValidator").filter(|link| !link.is_empty()) {
                Some(validator) => self.validate(validator, hit, &mut BTreeSet::new())?,
                None => true,
            };
        self.units.next_effect_number();
        if accepted {
            // 0xc40990 -> 0x9961d0, before it looks at the unit's state.
            if let Some(marker) = self.inherited_marker(ctx.node) {
                self.units.markers.attach(marker, hit.target)?;
            }
            if self.units.get(hit.target).is_some_and(Unit::is_alive) {
                self.hit(id, layers, hit)?;
            }
        }
        self.close_history(history, ctx)
    }

    /// `0x71beb0` plus the modifiers of `0xa873b0`.
    fn damage_amount(&self, id: &str, layers: &[&CatalogRecord], ctx: Context, target: &Unit) -> Result<i32, String> {
        let accumulator = |name: &str| -> Result<Option<(ApplicationRule, i32)>, String> {
            if name.is_empty() {
                return Ok(None);
            }
            let (_, fields) = self.catalog.record_layers("accumulator", name)?;
            accumulator::evaluate_rule(name, &fields, &Accumulated { effects: self, ctx }).map(Some)
        };
        let (mut add, mut multiply) = (0i32, 0i32);
        for node in authored(layers, "Amount.AccumulatorArray") {
            if node.attribute("index").is_some() || node.attribute("removed").is_some() {
                return Err(format!("0x71beb0: effect {id:?} indexed Amount.AccumulatorArray"));
            }
            match accumulator(node.attribute("value").unwrap_or_default())? {
                Some((ApplicationRule::Add, value)) => add = add.wrapping_add(value),
                Some((ApplicationRule::Multiply, value)) => multiply = multiply.wrapping_add(value),
                None => {}
            }
        }
        let mut amount = scale(fixed(layers, "Amount", 0)?, multiply.wrapping_add(ONE)).wrapping_add(add);
        let modifier_sum = |array: &str| -> Result<i32, String> {
            let mut sum = 0i32;
            for entry in modifiers(layers, array)? {
                let link = |name: &str| entry.get(name).copied().unwrap_or_default();
                if !link("validator").is_empty() && !self.validate(link("validator"), ctx, &mut BTreeSet::new())? {
                    continue;
                }
                // 0xc1f6c0 adds the value of an accumulator under either rule.
                if let Some((_, value)) = accumulator(link("accumulator"))? {
                    sum = sum.wrapping_add(value);
                }
                let value = link("modifier");
                if !value.is_empty() {
                    let value = parse_fixed(value).ok_or_else(|| format!("{id}: {array} {value:?}"))?;
                    sum = sum.wrapping_add(value);
                }
            }
            Ok(sum)
        };
        let attributes = |array: &str| -> Result<Vec<i32>, String> {
            let names: BTreeSet<_> =
                authored(layers, array).into_iter().filter_map(|node| node.attribute("index")).collect();
            let mut values = Vec::new();
            for name in names {
                if self.view.startup.unit_attribute(&target.unit_type, name)? {
                    values.push(fixed(layers, &format!("{array}[{name}]"), 0)?);
                }
            }
            Ok(values)
        };
        if damage_flag(layers, "NoScaledDealtBonus") {
            // The rule of an accumulator matters here (0xc1f6c0 `+0x16`).
            if modifiers(layers, "MultiplicativeModifierArray")?.iter().any(|entry| entry.contains_key("accumulator")) {
                return Err(format!("0xc1f6c0: effect {id:?} accumulates under NoScaledDealtBonus"));
            }
        } else {
            amount = attributes("AttributeBonus")?.into_iter().fold(amount, i32::wrapping_add);
            amount = amount.wrapping_add(modifier_sum("FlatModifierArray")?);
        }
        let factor = if damage_flag(layers, "NoFractionDealtBonus") {
            ONE
        } else {
            attribute_factor(&attributes("AttributeFactor")?).wrapping_add(ONE)
        };
        let factor = factor.wrapping_add(modifier_sum("MultiplicativeModifierArray")?);
        if factor < 0 {
            return Err(format!("0xa873b0: effect {id:?} multiplier {factor} needs the floor [0x2f714b4]"));
        }
        Ok(scale(amount, factor))
    }

    /// `0xc40990` and `0xa89d60` on a live unit.
    fn hit(&mut self, id: &str, layers: &[&CatalogRecord], ctx: Context) -> Result<(), String> {
        let target = self.units.get(ctx.target).ok_or("0xc40990: a hit without its unit")?;
        let source = self.units.get(ctx.caster).ok_or_else(|| {
            format!("0xa89d60: effect {id:?} needs the player and type stored with a removed caster")
        })?;
        let kind = field(layers, "Kind").unwrap_or("0");
        let kind = DAMAGE_KINDS.iter().position(|name| *name == kind).map(|kind| kind as u8)
            .or_else(|| kind.parse().ok().filter(|&kind| usize::from(kind) < DAMAGE_KINDS.len()))
            .ok_or_else(|| format!("effect {id:?} Kind {kind:?}"))?;
        if self.units.damage_modified.get(&ctx.caster).is_some_and(|kinds| kinds >> kind & 1 != 0) {
            return Err(format!("0xa862f0: effect {id:?} of a unit whose buffs change its dealt damage"));
        }
        if field(layers, "ResponseFlags[Flee]") == Some("1") {
            return Err(format!("0x9b91e0: effect {id:?} makes its target flee"));
        }
        if damage_flag(layers, "Live") {
            return Err(format!("0xa8a020: effect {id:?} Flags Live"));
        }
        let kill = damage_flag(layers, "Kill");
        for array in ["CritValidatorArray"] {
            for node in authored(layers, array) {
                let Some(link) = node.attribute("value").filter(|link| !link.is_empty()) else { continue };
                if self.validate(link, ctx, &mut BTreeSet::new())? {
                    return Err(format!("0xa873b0: effect {id:?} is a critical hit ({link})"));
                }
            }
        }
        let amount = self.damage_amount(id, layers, ctx, target)?;
        if amount < 0 {
            return Err(format!("0xa8a020: effect {id:?} negative amount {amount}"));
        }
        let (owner, attacker) = (u32::from(target.owner), u32::from(source.owner));
        let allied = owner < 16 && self.view.alliance_mask(0, owner) >> attacker & 1 != 0;

        // 0xa85b10: Visibility Visible reveals the attacker to the player it hits, when he cannot see its cell.
        if matches!(field(layers, "Visibility"), Some("Visible" | "2")) && !allied && owner < 16 {
            self.require_seen(id, source, owner)?;
        }
        let blow = Blow { effect: id, ctx, side: Side::Attacker, amount, kind: 1 << kind };
        if !damage_flag(layers, "NoBehaviorResponse") {
            self.require_no_response(blow)?;
        }
        let amount = self.armored(id, layers, ctx, kind, amount)?;
        if !damage_flag(layers, "NoBehaviorResponse") {
            self.require_no_response(Blow { side: Side::Defender, amount, ..blow })?;
        }
        self.require_no_leech(id, source)?;

        let (source_type, unit_type) = (source.unit_type.clone(), target.unit_type.clone());
        let kill_xp = match self.catalog.get("unit", &unit_type, "KillXP") {
            Ok(text) => text.parse().map_err(|_| format!("{unit_type}: KillXP {text:?}"))?,
            Err(_) => 0,
        };

        self.units.next_effect_number();
        let minimum = fixed(layers, "Minimum", i32::MIN)?;
        let maximum = fixed(layers, "Maximum", i32::MAX)?;
        let mut left = if amount < minimum { minimum } else { amount.min(maximum) };
        let whole = left;
        // The sums of the context: 7.. what was taken, 18 and 20 what was asked for (`0xa1daf0`, `0xa1dac0`).
        let mut sums = [0i32; 21];
        let mut dealt = 0i32;
        let struck = self.units.get(ctx.target).ok_or("0xa8a020: a hit without its unit")?;
        let (vitals, life_max) = (struck.current_vitals, struck.max_vitals[0]);
        // 0xa8a020: the shields first, when at least one whole point is left (0xaac060).
        if vitals[1] >= ONE && !damage_flag(layers, "DontDamageShields") {
            // Kill takes all shields (0xaaa720).
            let taken = if kill { vitals[1] } else { left.min(vitals[1]) };
            (sums[20], sums[8]) = (left, taken);
            self.change_vital(ctx.target, 1, taken);
            self.score_damage(allied, attacker, owner, [SCORE_SHIELDS_DEALT, SCORE_SHIELDS_TAKEN], taken);
            left -= taken;
            dealt = taken;
        }
        let mut attempted = dealt;
        if kill && !damage_flag(layers, "DontDamageLife") {
            // 0xa8a020 takes the maximum (+0x220), 0xaab460 what there is: then the death 0xaa90f0.
            attempted = dealt.wrapping_add(life_max);
            self.change_vital(ctx.target, 0, vitals[0]);
            self.score_damage(allied, attacker, owner, [SCORE_LIFE_DEALT, SCORE_LIFE_TAKEN], vitals[0]);
            dealt = dealt.wrapping_add(vitals[0]);
            (sums[7], sums[18]) = (vitals[0], attempted);
            let death = match field(layers, "Death").unwrap_or("0") {
                text => text.parse().ok().or_else(|| super::catalog_enum_int("EDeathType", text))
                    .ok_or_else(|| format!("effect {id:?} Death {text:?}"))?,
            };
            self.kill_unit(ctx.target, death)?;
        } else if !damage_flag(layers, "DontDamageLife") && !(left == 0 && dealt != 0) {
            if left >= vitals[0] {
                return Err(format!(
                    "0xaa90f0: effect {id:?} kills unit {:#x} ({left} of {})",
                    ctx.target, vitals[0]
                ));
            }
            self.change_vital(ctx.target, 0, left);
            self.score_damage(allied, attacker, owner, [SCORE_LIFE_DEALT, SCORE_LIFE_TAKEN], left);
            dealt = dealt.wrapping_add(left);
            attempted = dealt;
            (sums[7], sums[18]) = (left, attempted);
        }
        sums[17] = sums[18].wrapping_add(sums[20]);
        // 0xa85df0: the amount it was called with (`0xa1d7d0`).
        sums[1] = whole;
        self.nodes.borrow()[ctx.node as usize - 1].life.note(|notes| {
            for (sum, more) in notes.sums.iter_mut().zip(sums) {
                *sum = sum.wrapping_add(more as u32);
            }
        });
        if !allied {
            let now = self.persistents_start_loop.wrapping_sub(1);
            for (player, slot) in [(attacker, 0), (owner, 1)] {
                if let Some(times) = self.units.damage_times.get_mut(player as usize) {
                    times[slot] = now as i32;
                }
            }
            if dealt != 0 {
                self.score_values(layers, ctx, attacker, dealt)?;
            }
        }
        // 0xa8a990 -> 0xadd520: trigger event 0x29 with fatal 0.
        self.units.behavior_events.push(WorldEvent::UnitDamaged(DamageInput {
            unit: ctx.target,
            source: ctx.caster,
            effect: id.to_owned(),
            kind: u32::from(kind),
            attempted,
            amount: dealt,
            source_player: attacker as u8,
            source_type,
            unit_type,
            kill_xp,
        }));
        if field(layers, "ResponseFlags[Acquire]") == Some("1") {
            self.units.damage_hits.push(DamageHit { target: ctx.target, source: ctx.caster, effect: id.to_owned() });
        }
        if dealt > 0 && !damage_flag(layers, "NoDamageTimerReset") {
            if let Some(source) = self.units.get_mut(ctx.caster) {
                source.damage_dealt_time = Some(0);
            }
            if let Some(target) = self.units.get_mut(ctx.target) {
                target.damage_taken_time = Some(0);
            }
        }
        Ok(())
    }

    /// `0xaab460` / `0xaa8640` without a death, then `0xaaaa50` for a changed value.
    fn change_vital(&mut self, tag: u32, slot: usize, taken: i32) {
        if taken == 0 {
            return;
        }
        if let Some(unit) = self.units.get_mut(tag) {
            unit.current_vitals[slot] -= taken;
            super::regen::notify(self.units, tag, slot);
        }
    }

    /// `0x9dfea0`: builtin scores 0x1b / 0x1c of the attacker's player, 0x1e / 0x1f of the damaged one's.
    fn score_damage(&mut self, allied: bool, attacker: u32, owner: u32, [dealt, taken]: [usize; 2], amount: i32) {
        if allied {
            return;
        }
        for (player, slot) in [(attacker, dealt), (owner, taken)] {
            if let Some(scores) = self.units.damage_scores.get_mut(player as usize) {
                scores[slot] = scores[slot].wrapping_add(i64::from(amount));
            }
        }
    }

    /// `0x9e0450` over `AmountScoreArray` with the damaged unit as the target.
    fn score_values(&mut self, layers: &[&CatalogRecord], ctx: Context, player: u32, amount: i32) -> Result<(), String> {
        if player >= 16 {
            return Ok(());
        }
        for entry in ScriptCatalog::array_slots(layers, "AmountScoreArray")?.into_values() {
            let id = entry.attribute("Value").unwrap_or_default();
            let validator = entry.attribute("Validator").unwrap_or_default();
            if id.is_empty() || (!validator.is_empty() && !self.validate(validator, ctx, &mut BTreeSet::new())?) {
                continue;
            }
            let (class, fields) = self.catalog.record_layers("scorevalue", id)?;
            if class != "CScoreValueCustom" {
                return Err(format!("0xa17700: damage score {id:?} is a {class}"));
            }
            let value = score_amount(field(&fields, "Type").unwrap_or("0"), amount)?;
            self.units.score_updates.push((player, id.to_owned(), value));
        }
        Ok(())
    }

    /// `0xc1eca0` -> `0xc1e8f0`: nothing happens while the damaged unit's player sees the attacker's cell and, at a
    /// shrub boundary, its neighbour in the triangle of the position (`0x640b50`).
    fn require_seen(&self, id: &str, source: &Unit, player: u32) -> Result<(), String> {
        let grid = self.view.vision()?;
        let [x, y] = source.position;
        let (cx, cy, u, v) = (x >> 12, y >> 12, x & 0xfff, y & 0xfff);
        let (dx, dy) = match (v > u, u + v < 4096) {
            (false, false) => (1, 0),
            (false, true) => (0, -1),
            (true, false) => (0, 1),
            (true, true) => (-1, 0),
        };
        if grid.cell_visible(player, cx, cy)? && grid.cell_visible(player, cx + dx, cy + dy)? {
            return Ok(());
        }
        Err(format!("0xc1e8f0: effect {id:?} reveals its attacker at [{cx}, {cy}] to player {player}"))
    }

    /// `0xa884a0`: the armor of the damaged unit against the attacker's `UnitDamageType` and the effect's `Kind`,
    /// applied to the amount. The unit's own armor (`0xa861b0`: `ArmorLink`, `AllArmorBonus` and
    /// `ArmorSet[type].ArmorMitigationTable[kind]`) and the buffs' (query 0x5c, `0xc177d0` case 0: of all behaviors the
    /// highest bonus and the lowest penalty) are added and kept inside the caps (`0xa86820`).
    fn armored(&self, id: &str, layers: &[&CatalogRecord], ctx: Context, kind: u8, amount: i32) -> Result<i32, String> {
        let rule = |text: Option<&str>| -> Result<Option<u8>, String> {
            let text = text.filter(|text| !text.is_empty()).unwrap_or("-1");
            let value = text.parse().ok().or_else(|| super::catalog_enum_int("EArmorMitigationRule", text));
            match value {
                Some(value @ 0..=3) => Ok(Some(value as u8)),
                Some(_) => Ok(None),
                None => Err(format!("0xa884a0: effect {id:?} armor rule {text:?}")),
            }
        };
        let own = rule(field(layers, "ArmorMitigationRule"))?;
        if amount == 0 || own == Some(0) {
            return Ok(amount);
        }
        let (Some(source), Some(target)) = (self.units.get(ctx.caster), self.units.get(ctx.target)) else {
            return Err(format!("0xa884a0: effect {id:?} needs the type stored with a removed caster"));
        };
        let class = self.catalog.get("unit", &source.unit_type, "UnitDamageType").unwrap_or_default();
        if matches!(class, "" | "Unknown" | "-1") {
            return Ok(amount);
        }
        let kind = DAMAGE_KINDS[usize::from(kind)];
        let entry = |set: &str| format!("ArmorSet[{class}].{set}[{kind}]");
        let number = |family: &str, name: &str, path: &str| -> Result<i32, String> {
            match self.catalog.get(family, name, path) {
                Ok(text) if !text.is_empty() => parse_fixed(text).ok_or_else(|| format!("{family} {name:?} {path}: {text:?}")),
                _ => Ok(0),
            }
        };
        // The rules met: bit 0 no armor at all, bit 1 no bonus, bit 2 no penalty.
        let mut rules = own.map_or(0u8, |rule| 1 << rule);
        let live = |unit: &Unit| -> Vec<(String, usize)> {
            unit.buffs.iter().filter_map(|(name, stacks)| {
                let on = stacks.iter().filter(|stack| stack.state == 0 && stack.armor_modification).count();
                (on != 0).then(|| (name.clone(), on))
            }).collect()
        };
        for (name, _) in live(source) {
            let path = "ArmorModification.OffensiveArmorMitigationOverride";
            rules |= rule(self.catalog.get("behavior", &name, path).ok())?.map_or(0, |rule| 1 << rule);
        }
        let (mut bonus, mut penalty) = (0i32, 0i32);
        for (name, stacks) in live(target) {
            let (_, buff) = self.catalog.record_layers("behavior", &name)?;
            let get = |path: &str| field(&buff, &format!("ArmorModification.{path}"));
            // `StackCount` (-1 adds nothing): so many stacks count, by their time left (0xc11e90).
            let limit: i32 = get("StackCount").unwrap_or("-1").parse().map_err(|_| format!("{name}: armor StackCount"))?;
            if limit < 1 {
                continue;
            }
            rules |= rule(get("DefensiveArmorMitigationOverride"))?.map_or(0, |rule| 1 << rule);
            let accumulated = buff.iter().flat_map(|record| record.nodes.iter())
                .any(|node| node.path.starts_with("ArmorModification.") && node.path.ends_with("AccumulatorArray"));
            if accumulated {
                return Err(format!("0x71beb0: armor accumulators of behavior {name:?} against effect {id:?}"));
            }
            for cap in ["OverrideMaxCap", "OverrideMinCap"] {
                if nonzero(get(&entry(cap))) {
                    return Err(format!("0xc14ef0: behavior {name:?} {cap} against effect {id:?}"));
                }
            }
            let value = fixed(&buff, "ArmorModification.AllArmorBonus", 0)?
                .wrapping_add(fixed(&buff, &format!("ArmorModification.{}", entry("ArmorMitigationTable")), 0)?)
                .wrapping_mul(stacks.min(limit as usize) as i32);
            bonus = bonus.max(value);
            penalty = penalty.min(value);
        }
        if let Some(link) = self.catalog.get("unit", &target.unit_type, "ArmorLink").ok().filter(|link| !link.is_empty()) {
            let value = number("armor", link, "AllArmorBonus")?.wrapping_add(number("armor", link, &entry("ArmorMitigationTable"))?);
            if value <= 0 { penalty = penalty.wrapping_add(value) } else { bonus = bonus.wrapping_add(value) }
        }
        if rules & 1 != 0 {
            return Ok(amount);
        }
        let cap = |path: &str| -> Result<i32, String> {
            let text = self.catalog.get("game", "Dflt", path)?;
            parse_fixed(text).ok_or_else(|| format!("0xa86820: {path} {text:?}"))
        };
        let highest = if rules & 2 != 0 { 0 } else { cap("MaxArmorCap")? };
        let lowest = if rules & 4 != 0 { 0 } else { cap("MinArmorCap")? };
        Ok(mitigate(amount, bonus.wrapping_add(penalty), [lowest, highest]))
    }

    /// `0xa88e80` on the caster (the class default recipient): its unit type's leech fields.
    fn require_no_leech(&self, id: &str, source: &Unit) -> Result<(), String> {
        let (_, unit) = self.catalog.record_layers("unit", &source.unit_type)?;
        let leeches = unit
            .iter()
            .flat_map(|record| record.nodes.iter())
            .any(|node| node.path.contains("Leech") && nonzero(node.attribute("value")));
        if leeches {
            return Err(format!("0xa88e80: effect {id:?} leeches for {}", source.unit_type));
        }
        Ok(())
    }

    /// Event 8 on the buffs of one side (`0xa8a760`, `0xa8a020` -> `0xa58ab0` -> `0xc161d0`): no response may run.
    fn require_no_response(&self, blow: Blow) -> Result<(), String> {
        let tag = if blow.side == Side::Attacker { blow.ctx.caster } else { blow.ctx.target };
        let Some(unit) = self.units.get(tag) else { return Ok(()) };
        for (name, stacks) in &unit.buffs {
            let live = stacks.iter().any(|stack| stack.state == 0 && stack.damage_response);
            if live && self.response_runs(blow, name, tag)? {
                return Err(format!("0xc20130: effect {:?} runs the damage response of behavior {name:?}", blow.effect));
            }
        }
        Ok(())
    }

    /// `0xc20dd0` (the subscription) and `0xc20290` (the test) of an `SDamageResponse`. The filters that only refuse
    /// more here (`TargetFilters`, aliases, `UnitDamageType`, categories) count as passed.
    fn response_runs(&self, blow: Blow, name: &str, tag: u32) -> Result<bool, String> {
        let (_, buff) = self.catalog.record_layers("behavior", name)?;
        let get = |path: &str| field(&buff, &format!("DamageResponse.{path}"));
        let number = |path: &str, default: i32| fixed(&buff, &format!("DamageResponse.{path}"), default);
        let chance = number("Chance", 0)?;
        let own = match get("Location").unwrap_or("Attacker") {
            "Attacker" | "0" => Side::Attacker,
            "Defender" | "1" => Side::Defender,
            "Unknown" | "-1" => return Ok(false),
            other => return Err(format!("{name}: DamageResponse.Location {other:?}")),
        };
        if chance <= 0 {
            return Ok(false);
        }
        // Chance is rolled before every other test (0xc20770, stream 3).
        if chance != ONE {
            return Err(format!(
                "0xc209b0: effect {:?} rolls the damage response chance of behavior {name:?}",
                blow.effect
            ));
        }
        let accepts = DAMAGE_KINDS
            .iter()
            .enumerate()
            .any(|(bit, kinds)| blow.kind == 1 << bit && get(&format!("Kind[{kinds}]")) != Some("0"));
        if own != blow.side
            || !accepts
            || nonzero(get("Fatal"))
            || number("Minimum", i32::MIN)? > blow.amount
            || number("Maximum", i32::MAX)? < blow.amount
        {
            return Ok(false);
        }
        let links = |path: &str| -> Vec<&str> {
            authored(&buff, &format!("DamageResponse.{path}"))
                .into_iter()
                .filter_map(|node| node.attribute("value"))
                .filter(|link| !link.is_empty())
                .collect()
        };
        let require = links("RequireEffectArray");
        if (!require.is_empty() && !require.contains(&blow.effect)) || links("ExcludeEffectArray").contains(&blow.effect) {
            return Ok(false);
        }
        let other = if blow.side == Side::Attacker { blow.ctx.target } else { blow.ctx.caster };
        let check = Context { caster: tag, source: tag, target: other, ..blow.ctx };
        for validator in links("ValidatorArray") {
            if !self.validate(validator, check, &mut BTreeSet::new())? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

#[test]
fn damage_arithmetic() {
    // 280 at level scaling 4260 / 4096 and five static charge tokens (eternal, loops 786 and 788).
    assert_eq!(280 * 4260, 1_192_800);
    assert_eq!(scale(1_192_800 + 5 * ONE, ONE), 1_213_280);
    assert_eq!(attribute_factor(&[]), 0);
    assert_eq!(attribute_factor(&[0, -2048, 1025]), -511);
    assert_eq!(score_amount("Integer", -1), Ok(-1));
    assert_eq!(score_amount("Fixed", 5000), Ok(5000));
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
