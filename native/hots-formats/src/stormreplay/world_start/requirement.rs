//! Tech requirement graphs (`CRequirement` / `CRequirementNode*`) and `CValidatorPlayerRequirement`.
//!
//! The engine compiles every `CRequirement` into a `CTechRequirementsGraph` at catalog load
//! (`0xa64ff0`): one node object per `CRequirementNode` record from the factory `0xa64080`, which
//! switches on the node class id (`EClassIdCRequirementNode`, names at `0x26dde30`: 1 GT, 2 LT, 3 GTE,
//! 4 LTE, 5 Eq, 6 NE, 7 And, 8 Or, 9 Xor, 10 Not, 11 Odd, 12 Div, 13 Mod, 14 Mul, 15 Sum, 16 Const,
//! 17..21 CountAbil / CountBehavior / CountEffect / CountUnit / CountUpgrade). The graph keeps the
//! nodes of `NodeArray` as its roots `+0x18 + index * 8`: index 0 is `Use`, 1 is `Show` (the root
//! slots of the 453 graphs in snapshot_07 split as the catalog's `Use` / `Show` links do: 83 / 250 /
//! 108 / 12). A node is evaluated by its virtual `+0x28` (node, player, unit, suppress):
//!
//! | class | `+0x28` | value |
//! |---|---|---|
//! | GT / LT / GTE / LTE / Eq / NE | `0xa64840` / `0xa649b0` / `0xa64790` / `0xa64900` / `0xa646e0` / `0xa64b80` | operands 0 and 1 compared (a null operand is 0) |
//! | And / Or | `0xa644e0` / `0xa64cb0` | every / any operand non-zero, short-circuit; a null operand is false |
//! | Xor | `0xa64e00` | operand 0 and 1 non-zero differ |
//! | Not / Odd | `0xa64c30` / `0xa64c70` | operand 0 present and zero / odd |
//! | Div | `0xa64620` | operand 0 divided by each later one; a null or zero divisor gives 0 |
//! | Mod | `0xa64a60` | operand 0 modulo operand 1; a null or zero divisor gives 0 |
//! | Mul / Sum | `0xa64af0` / `0xa64d70` | product / sum (a null operand is 0) |
//! | Const | `0xa648f0` | `Value` |
//! | Count* | `0xa645a0` | tech count, below |
//!
//! Every comparison, logic and count node first returns 1 when `suppress` is set and its `Flags`
//! bit 0 (`TechTreeCheat`, record `+0x94` copied to node `+0x10` by `0xa66930`) is set; the arithmetic
//! nodes do not.
//!
//! `0xa663c0(graph, player, unit, index, suppressible)` evaluates root `index` (none: true), caching the
//! result per player against the game's tech generation `+0x176c8`, which only saves work. `suppress`
//! is 0 unless `suppressible`; then it is 1 when the player's bit of the game's `+0x176c0` is set, or
//! `[0x363511c]` names a set bit of `[0x3635148]` (or is -1) and the player's bit of `[0x363516c]` is
//! set, and otherwise 1 when the player's bit of graph `+0x32` (all set by the builder) is clear. In
//! snapshot_07 `+0x176c0` holds only bit 16, `[0x363516c]` is 0, so for players 0..15 only graph
//! `+0x32` matters, which `TechTreeRequirementsEnable` / `TechTreeSpecificRequirementEnable` change.
//! This world runs neither native (the script VM refuses natives it lacks), so `suppress` is 0.
//!
//! `CRequirementCount*` (`0xa5c380` .. `0xa5cdc0`): kind 0 unit, 1 upgrade, 2 ability, 3 behavior,
//! 4 effect (the factory's argument per class); `Count.State` (`ERequirementState`, names at
//! `0x2bfdf40`) becomes the mask at node `+0x28`: bits 1 queued, 2 in progress, 4 complete, `0x4000`
//! player scope, `0x8000` at the unit. Without a unit or `0x8000` the count is the player's tech entry
//! (`0x9e7710` → `0x9e98c0` by kind and alias → its virtual `+0x20`); otherwise it is read from the unit.
use super::{
    galaxy_world::SearchView,
    script_field,
    unit_pool::Unit,
    CatalogRecord, ScriptCatalog,
};

/// The builder drops a node whose operands nest deeper than this (`0xa67070(child, 9)` in `0xa64ff0`).
const MAX_DEPTH: u32 = 9;

/// `ERequirementState` → the count node's mask (`0xa5c380`'s switch on record `+0xb0`).
fn state_mask(state: &str) -> Option<u16> {
    Some(match state {
        "QueuedOnly" => 0x4001,
        "QueuedOrBetter" => 0x4007,
        "QueuedOnlyAtUnit" => 0x8001,
        "QueuedOrBetterAtUnit" => 0x8007,
        "InProgressOnly" => 0x4002,
        "InProgressOrBetter" => 0x4006,
        "InProgressOnlyAtUnit" => 0x8002,
        "InProgressOrBetterAtUnit" => 0x8006,
        "CompleteOnly" => 0x4004,
        "CompleteOnlyAtUnit" => 0x8004,
        _ => return None,
    })
}

fn layer_field<'a>(layers: &[&'a CatalogRecord], path: &str) -> Option<&'a str> {
    layers
        .iter()
        .rev()
        .find_map(|record| script_field(record, path))
        .filter(|value| !value.is_empty())
}

fn slot_links<'a>(layers: &[&'a CatalogRecord], path: &str) -> Result<Vec<Option<&'a str>>, String> {
    let slots = ScriptCatalog::array_slots(layers, path)?;
    let count = slots.keys().next_back().map_or(0, |last| last + 1);
    Ok((0..count)
        .map(|slot| {
            slots
                .get(&slot)
                .and_then(|node| node.attribute("value"))
                .filter(|value| !value.is_empty())
        })
        .collect())
}

pub(super) struct Requirements<'a> {
    pub catalog: &'a ScriptCatalog,
    pub view: SearchView<'a>,
    pub units: &'a super::unit_pool::UnitPool,
}

impl Requirements<'_> {
    /// `0xc7ad90(graph, player, unit)`: root `Show` (index 1) without suppression, then root `Use`
    /// (index 0) suppressible; both must hold.
    pub fn met(&self, requirement: &str, player: u32, unit: Option<&Unit>) -> Result<bool, String> {
        let (_, layers) = self.catalog.record_layers("requirement", requirement)?;
        for index in ["Show", "Use"] {
            let Some(root) = layer_field(&layers, &format!("NodeArray[{index}].Link")) else {
                continue;
            };
            // `suppress` is 0 in this world (module docs).
            match self.node(root, player, unit, false, 0)? {
                Some(value) if value != 0 => {}
                // 0xa663c0 returns the cached value != 0; a node the builder could not make is a null root
                // only when its entry is missing, which `node` reports as None (true).
                None => {}
                Some(_) => return Ok(false),
            }
        }
        Ok(true)
    }

    /// A node's value; `None` for a link to no node record (the graph holds a null pointer there).
    fn node(&self, id: &str, player: u32, unit: Option<&Unit>, suppress: bool, depth: u32) -> Result<Option<i32>, String> {
        if self.catalog.contains("requirementnode", id) != Some(true) {
            return Ok(None);
        }
        if depth > MAX_DEPTH {
            return Err(format!("requirement node {id:?} nests deeper than the graph builder keeps (0xa67070)"));
        }
        let (class, layers) = self.catalog.record_layers("requirementnode", id)?;
        let flagged = || layer_field(&layers, "Flags[TechTreeCheat]") == Some("1");
        let operands = || slot_links(&layers, "OperandArray");
        let value = |link: Option<&str>| -> Result<Option<i32>, String> {
            match link {
                Some(link) => self.node(link, player, unit, suppress, depth + 1),
                None => Ok(None),
            }
        };
        let binary = || -> Result<(i32, i32), String> {
            let links = operands()?;
            // 0xa64080 makes a comparison / Xor node only from two operands that resolve; with fewer it logs
            // a data error and leaves the node out.
            if links.len() < 2 || links.iter().take(2).any(|link| link.is_none_or(|link| self.catalog.contains("requirementnode", link) != Some(true))) {
                return Err(format!("requirement node {id:?} ({class}) has fewer than two operands"));
            }
            Ok((value(links[0])?.unwrap_or(0), value(links[1])?.unwrap_or(0)))
        };
        let result = match class {
            "CRequirementGT" | "CRequirementLT" | "CRequirementGTE" | "CRequirementLTE" | "CRequirementEq"
            | "CRequirementNE" | "CRequirementXor" => {
                if suppress && flagged() {
                    return Ok(Some(1));
                }
                let (a, b) = binary()?;
                i32::from(match class {
                    "CRequirementGT" => a > b,
                    "CRequirementLT" => a < b,
                    "CRequirementGTE" => a >= b,
                    "CRequirementLTE" => a <= b,
                    "CRequirementEq" => a == b,
                    "CRequirementNE" => a != b,
                    _ => (a != 0) != (b != 0),
                })
            }
            "CRequirementAnd" | "CRequirementOr" => {
                if suppress && flagged() {
                    return Ok(Some(1));
                }
                let all = class == "CRequirementAnd";
                let mut result = all;
                for link in operands()? {
                    if result != all {
                        break;
                    }
                    result = value(link)?.is_some_and(|value| value != 0);
                }
                i32::from(result)
            }
            "CRequirementNot" | "CRequirementOdd" => {
                if suppress && flagged() {
                    return Ok(Some(1));
                }
                let first = operands()?.first().copied().flatten();
                i32::from(match value(first)? {
                    None => false,
                    Some(value) if class == "CRequirementNot" => value == 0,
                    Some(value) => value & 1 != 0,
                })
            }
            "CRequirementDiv" => {
                let links = operands()?;
                let mut result = value(links.first().copied().flatten())?.unwrap_or(0);
                for &link in links.iter().skip(1) {
                    match value(link)? {
                        Some(divisor) if divisor != 0 => result = (i64::from(result) / i64::from(divisor)) as i32,
                        _ => return Ok(Some(0)),
                    }
                }
                result
            }
            "CRequirementMod" => {
                let links = operands()?;
                let a = value(links.first().copied().flatten())?.unwrap_or(0);
                match value(links.get(1).copied().flatten())? {
                    Some(b) if b != 0 => (i64::from(a) % i64::from(b)) as i32,
                    _ => 0,
                }
            }
            "CRequirementMul" | "CRequirementSum" => {
                let mut result = i32::from(class == "CRequirementMul");
                for link in operands()? {
                    let operand = value(link)?.unwrap_or(0);
                    result = if class == "CRequirementMul" {
                        result.wrapping_mul(operand)
                    } else {
                        result.wrapping_add(operand)
                    };
                }
                result
            }
            "CRequirementConst" => self
                .catalog
                .get("requirementnode", id, "Value")?
                .parse()
                .map_err(|_| format!("invalid Value of requirement node {id:?}"))?,
            "CRequirementCountUnit" | "CRequirementCountUpgrade" | "CRequirementCountAbil"
            | "CRequirementCountBehavior" | "CRequirementCountEffect" => {
                if suppress && flagged() {
                    return Ok(Some(1));
                }
                self.count(id, class, &layers, player, unit)?
            }
            _ => return Err(format!("requirement node {id:?} has unknown class {class}")),
        };
        Ok(Some(result))
    }

    /// `0xa645a0`, a `CRequirementCount*` node.
    fn count(&self, id: &str, class: &str, layers: &[&CatalogRecord], player: u32, unit: Option<&Unit>) -> Result<i32, String> {
        let alias = layer_field(layers, "Count.Link").ok_or_else(|| format!("requirement node {id:?} has no Count.Link"))?;
        let state = layer_field(layers, "Count.State").ok_or_else(|| format!("requirement node {id:?} has no Count.State"))?;
        let mask = state_mask(state).ok_or_else(|| format!("requirement node {id:?} needs state {state}"))?;
        let unit = unit.filter(|_| mask & 0x8000 != 0);
        let Some(unit) = unit else {
            // The player's tech entry (0x9e98c0: kind 1 upgrades in the map at tech tree +0xa8). Its count
            // (0x9e76b0) adds the per-player u16 counters picked by the mask: +0xc queued, +0x2c in progress,
            // +0xcc complete, +0xec for 0x10. An entry exists once the upgrade was touched, and its complete
            // count is the level (snapshot_07: IsOnChaosTeam 1 for players 6..10); no entry counts 0.
            // Research is the only way to queue an upgrade or have one in progress, and no unit has an order
            // in this world (every order path refuses), so those counters are 0.
            return match class {
                "CRequirementCountUpgrade" => Ok(if mask & 4 != 0 {
                    i32::from(self.view.upgrade_level(player, alias))
                } else {
                    0
                }),
                // Kind 0 (0x9e98c0 on the units map): only the complete counter can be non-zero, as no creation
                // registers a unit in progress (see `UnitPool::unit_count`) and nothing queues one.
                "CRequirementCountUnit" => Ok(if mask & 4 != 0 {
                    let catalog = self.catalog;
                    i32::from(self.units.unit_count(player, alias, |kind| {
                        let (_, layers) = catalog.record_layers("unit", kind)?;
                        Ok(slot_links(&layers, "TechAliasArray")?.into_iter().flatten().map(str::to_owned).collect())
                    })?)
                } else {
                    0
                }),
                _ => Err(format!("requirement node {id:?} ({class}) needs the player's tech counts")),
            };
        };
        // At the unit: kind 0 (units) also counts the unit's magazine, morph and transport abilities
        // (types 4, 10, 0x12 in the unit's ability list +0x140), refused here. Every other kind counts the
        // matching items of the unit's CAbilQueue abilities (type 0xd, 0xbc9400 over the queue +0x68 /
        // +0x78): no unit has a queued item in this world (every order path refuses), so they add 0. Then
        // with the complete bit: abilities (kind 2) look up the unit's ability (0xaa5b60), refused here;
        // behaviors (kind 3) count the unit's behaviors carrying the alias (0xa5a470).
        Ok(match class {
            "CRequirementCountUnit" => {
                return Err(format!("requirement node {id:?} needs the unit's magazine, morph and cargo counts"))
            }
            "CRequirementCountAbil" if mask & 4 != 0 => {
                return Err(format!("requirement node {id:?} needs the unit's abilities"))
            }
            "CRequirementCountBehavior" if mask & 4 != 0 => self.behavior_count(unit, alias)?,
            _ => 0,
        })
    }

    /// `0xa5a470(unit + 0x148, alias)`: over the unit's behaviors, those whose link is the alias or whose
    /// `TechAliasArray` (record `+0x170`, `0x98cd50`) holds it add their virtual `+0xd8`. For `CBehaviorBuff`
    /// that is `0xc1c2e0`: the u16 `+0xf4`, the number of enabled stacks `0xc1bb60` keeps.
    fn behavior_count(&self, unit: &Unit, alias: &str) -> Result<i32, String> {
        let carries = |behavior: &str| -> Result<bool, String> {
            if behavior == alias {
                return Ok(true);
            }
            let (_, layers) = self.catalog.record_layers("behavior", behavior)?;
            Ok(slot_links(&layers, "TechAliasArray")?.into_iter().flatten().any(|link| link == alias))
        };
        let mut count = 0i32;
        for (behavior, stacks) in &unit.buffs {
            if carries(behavior)? {
                count += stacks.iter().filter(|stack| stack.state == 0).count() as i32;
            }
        }
        // The unit type's other behaviors are on the unit in the engine but not in this world.
        let (_, layers) = self.catalog.record_layers("unit", &unit.unit_type)?;
        let type_behaviors = ScriptCatalog::array_slots(&layers, "BehaviorArray")?;
        for behavior in type_behaviors.values().filter_map(|slot| slot.attribute("Link")).filter(|link| !link.is_empty()) {
            if unit.buffs.contains_key(behavior) || self.catalog.contains("behavior", behavior) != Some(true) {
                continue;
            }
            if self.catalog.record_layers("behavior", behavior)?.0 != "CBehaviorBuff" && carries(behavior)? {
                return Err(format!("behavior count of {alias:?} needs the unit's behavior {behavior}"));
            }
        }
        Ok(count)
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
