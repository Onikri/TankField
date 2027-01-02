//! Which abilities protect the hero that uses them, by the game's data alone: the effects an ability sets off are followed to what they do
//! to the hero itself. No list of names: what heals, shields, hides, moves or makes untouchable is told by the fields of the data
//! (classes: c_classIdC... of galaxy-abi-98785.json; fields: the game's own gamedata XML).
//!
//! What only a talent brings has that talent in `needs`: the talents an effect's validators ask for (CValidatorPlayerTalent).
use super::data::{Data, ABILITIES, BEHAVIORS, EFFECTS, VALIDATORS};

pub const HEAL: &str = "лечение";
pub const SHIELD: &str = "щит";
pub const ARMOR: &str = "броня";
pub const UNTOUCHED: &str = "неуязвимость";
pub const HIDDEN: &str = "невидимость";
pub const UNSTOPPED: &str = "неудержимость";
pub const MOVE: &str = "рывок";

#[derive(Clone, Debug, PartialEq)]
pub struct Guard {
    pub what: &'static str,
    /// The talents without which it does not do so.
    pub needs: Vec<String>,
}

/// c_classIdC...
mod class {
    pub const ABILITY_AUGMENT: i32 = 6;
    pub const ABILITY_BEHAVIOR: i32 = 7;
    pub const ABILITY_INSTANT: i32 = 8;
    pub const ABILITY_TARGET: i32 = 9;
    pub const BUFF: i32 = 3;
    pub const APPLY_BEHAVIOR: i32 = 8;
    pub const APPLY_FORCE: i32 = 9;
    pub const CREATE_HEALER: i32 = 12;
    pub const PERSISTENT: i32 = 13;
    pub const ENUM_AREA: i32 = 18;
    pub const MISSILE: i32 = 23;
    pub const MISSILE_ADVANCED: i32 = 24;
    pub const MODIFY_PLAYER: i32 = 26;
    pub const MODIFY_UNIT: i32 = 28;
    pub const SET: i32 = 34;
    pub const SWITCH: i32 = 35;
    pub const TELEPORT: i32 = 36;
    pub const VALIDATOR_COMBINE: i32 = 1;
    pub const VALIDATOR_TALENT: i32 = 34;
}
/// Deeper than any chain of the data goes; it ends those that come back to themselves.
const DEEPEST: usize = 14;

pub struct Walk<'a> {
    pub data: &'a Data<'a>,
    pub found: Vec<Guard>,
    path: Vec<String>,
}
fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| (*word).to_owned()).collect()
}
fn is_self(unit: &str) -> bool {
    matches!(unit, "Caster" | "Source" | "Origin" | "Outer")
}
fn more_than_nothing(number: &str) -> bool {
    number.parse::<f32>().is_ok_and(|number| number > 0.0)
}
/// "what must be;what must not": does it leave the enemies out?
fn is_for_friends(filters: &str) -> bool {
    filters.split_once(';').is_some_and(|(_, not)| not.split(',').any(|word| word == "Enemy"))
}

/// Whether using it does anything. The buttons of passives have an instant ability of their own only to show a cooldown or a count: it has no
/// effect, or an effect that is an empty set. None: the engine did not answer.
pub fn does_something(data: &Data, ability: &str) -> Option<bool> {
    let first = data.ask(ABILITIES, ability, &words(&["class", "Effect[0]"]))?;
    if first[0].parse() != Ok(class::ABILITY_INSTANT) {
        return Some(true);
    }
    if first[1].is_empty() {
        return Some(false);
    }
    let is_set = data.ask(EFFECTS, &first[1], &words(&["class"]))?[0].parse() == Ok(class::SET);
    Some(!is_set || !data.lists(EFFECTS, &first[1], &[("EffectArray", "")])?.concat().is_empty())
}
/// What protects the hero when it uses this ability. None: the engine did not answer.
pub fn of(data: &Data, ability: &str) -> Option<Vec<Guard>> {
    let mut walk = Walk { data, found: Vec::new(), path: Vec::new() };
    let first = data.ask(ABILITIES, ability, &words(&["class", "AbilityCategories[Escape]", "TargetFilters[0]", "Effect[0]"]))?;
    if first[1] == "1" {
        walk.add(MOVE, &[]);
    }
    match first[0].parse().unwrap_or(-1) {
        kind @ (class::ABILITY_INSTANT | class::ABILITY_AUGMENT | class::ABILITY_TARGET) => {
            let not_itself = first[2].split_once(';').is_some_and(|(_, not)| not.split(',').any(|word| word == "Self"));
            let on_itself = !not_itself && (kind != class::ABILITY_TARGET || is_for_friends(&first[2]));
            walk.effect(&first[3], on_itself, &[])?; // one for each level of the ability; a hero's have one
        }
        class::ABILITY_BEHAVIOR => {
            for behavior in data.lists(ABILITIES, ability, &[("BehaviorArray", "")])?.concat() {
                walk.behavior(&behavior, &[])?;
            }
        }
        _ => {}
    }
    Some(walk.found)
}

impl Walk<'_> {
    fn add(&mut self, what: &'static str, needs: &[String]) {
        let guard = Guard { what, needs: needs.to_vec() };
        if !self.found.contains(&guard) {
            self.found.push(guard);
        }
    }
    /// The talents a validator asks for.
    fn talents(&self, validator: &str, depth: usize) -> Option<Vec<String>> {
        if validator.is_empty() || depth > 4 {
            return Some(Vec::new());
        }
        let told = self.data.ask(VALIDATORS, validator, &words(&["class", "Value", "Find", "Type", "Negate"]))?;
        Some(match told[0].parse().unwrap_or(-1) {
            // Find 0: it is the talent's absence that is asked for; the ability alone does it then
            class::VALIDATOR_TALENT if told[2] == "1" => vec![told[1].clone()],
            class::VALIDATOR_COMBINE if told[3] == "And" && told[4] != "1" => {
                let mut all = Vec::new();
                for part in self.data.lists(VALIDATORS, validator, &[("CombineArray", "")])?.concat() {
                    all.extend(self.talents(&part, depth + 1)?);
                }
                all
            }
            _ => Vec::new(),
        })
    }
    /// `on_itself`: the unit the effect is for is the hero, or a friend the hero may choose itself for.
    fn effect(&mut self, effect: &str, on_itself: bool, needs: &[String]) -> Option<()> {
        if effect.is_empty() || self.path.len() > DEEPEST || self.path.iter().any(|before| before == effect) {
            return Some(());
        }
        let first = self.data.ask(EFFECTS, effect, &words(&["class", "ValidatorArray#"]))?;
        let kind: i32 = first[0].parse().unwrap_or(-1);
        let mut needs = needs.to_vec();
        for validator in self.data.lists(EFFECTS, effect, &[("ValidatorArray", "")])?.concat() {
            for talent in self.talents(&validator, 0)? {
                if !needs.contains(&talent) {
                    needs.push(talent);
                }
            }
        }
        self.path.push(effect.to_owned());
        let done = self.follow(effect, kind, on_itself, &needs);
        self.path.pop();
        done
    }
    fn follow(&mut self, effect: &str, kind: i32, on_itself: bool, needs: &[String]) -> Option<()> {
        let data = self.data;
        let ask = |fields: &[&str]| data.ask(EFFECTS, effect, &words(fields));
        match kind {
            class::SET | class::MODIFY_PLAYER => {
                for next in data.lists(EFFECTS, effect, &[("EffectArray", "")])?.concat() {
                    self.effect(&next, on_itself, needs)?;
                }
            }
            class::SWITCH => {
                let cases = data.lists(EFFECTS, effect, &[("CaseArray", ".Validator"), ("CaseArray", ".Effect")])?;
                for (validator, next) in cases[0].iter().zip(&cases[1]) {
                    let mut needs = needs.to_vec();
                    needs.extend(self.talents(validator, 0)?);
                    self.effect(next, on_itself, &needs)?;
                }
                self.effect(&ask(&["CaseDefault"])?[0], on_itself, needs)?;
            }
            class::PERSISTENT => {
                let mut next = ask(&["InitialEffect", "FinalEffect", "ExpireEffect"])?;
                next.extend(data.lists(EFFECTS, effect, &[("PeriodicEffectArray", "")])?.concat());
                for next in next {
                    self.effect(&next, on_itself, needs)?;
                }
            }
            class::MISSILE | class::MISSILE_ADVANCED => {
                for next in ask(&["ImpactEffect", "LaunchEffect", "FinishEffect"])? {
                    self.effect(&next, on_itself, needs)?;
                }
            }
            class::ENUM_AREA => {
                let friends = is_for_friends(&ask(&["SearchFilters"])?[0]);
                for next in data.lists(EFFECTS, effect, &[("AreaArray", ".Effect")])?.concat() {
                    self.effect(&next, friends, needs)?;
                }
            }
            class::APPLY_BEHAVIOR => {
                let told = ask(&["WhichUnit.Value", "Behavior"])?;
                if is_self(&told[0]) || on_itself {
                    self.behavior(&told[1], needs)?;
                }
            }
            class::CREATE_HEALER => {
                let told = ask(&["ImpactUnit.Value", "RechargeVital"])?;
                if (is_self(&told[0]) || on_itself) && told[1] == "Life" {
                    self.add(HEAL, needs);
                }
            }
            class::MODIFY_UNIT => {
                let told = ask(&["ImpactUnit.Value", "VitalArray[Life].Change", "VitalArray[Life].ChangeFraction"])?;
                if (is_self(&told[0]) || on_itself) && told[1..].iter().any(|change| more_than_nothing(change)) {
                    self.add(HEAL, needs);
                }
            }
            class::TELEPORT => {
                if is_self(&ask(&["WhichUnit.Value"])?[0]) || on_itself {
                    self.add(MOVE, needs);
                }
            }
            class::APPLY_FORCE => {
                if is_self(&ask(&["WhichUnit.Value"])?[0]) {
                    self.add(MOVE, needs);
                }
            }
            _ => {}
        }
        Some(())
    }
    /// What a behavior is good for, for the unit that has it.
    fn behavior(&mut self, behavior: &str, needs: &[String]) -> Option<()> {
        const FIELDS: [(&str, &str); 14] = [
            ("Modification.StateFlags[Invulnerable]", UNTOUCHED), ("Modification.StateFlags[Stasis]", UNTOUCHED), ("Modification.StateFlags[Untargetable]", UNTOUCHED),
            ("BehaviorCategories[Invulnerable]", UNTOUCHED), ("BehaviorCategories[Unkillable]", UNTOUCHED),
            ("Modification.StateFlags[Cloak]", HIDDEN), ("BehaviorCategories[TemporaryCloak]", HIDDEN),
            ("Modification.StateFlags[Unstoppable]", UNSTOPPED), ("BehaviorCategories[BuffUnstoppable]", UNSTOPPED),
            ("BehaviorCategories[BuffResistant]", ARMOR), ("BehaviorCategories[Protected]", ARMOR), ("BehaviorCategories[Evasion]", ARMOR),
            ("DamageResponse.ModifyLimit", SHIELD), ("Modification.VitalMaxArray[Shields]", SHIELD),
        ];
        const ARMORS: [&str; 3] = ["ArmorModification.AllArmorBonus", "ArmorModification.ArmorSet[Hero].ArmorMitigationTable[Basic]", "ArmorModification.ArmorSet[Hero].ArmorMitigationTable[Ability]"];
        const REST: [&str; 8] = ["Modification.VitalRegenArray[Life]", "DamageResponse.ModifyFraction", "DamageResponse.Location", "DamageResponse.Chance", "InitialEffect", "PeriodicEffect", "FinalEffect", "ExpireEffect"];
        if behavior.is_empty() || self.path.len() > DEEPEST || self.path.iter().any(|before| before == behavior) {
            return Some(());
        }
        if self.data.ask(BEHAVIORS, behavior, &words(&["class"]))?[0].parse() != Ok(class::BUFF) {
            return Some(());
        }
        let fields: Vec<&str> = FIELDS.iter().map(|field| field.0).chain(ARMORS).chain(REST).collect();
        let told = self.data.ask(BEHAVIORS, behavior, &words(&fields))?;
        let rest = &told[FIELDS.len() + ARMORS.len()..];
        let hit = rest[2] != "Attacker"; // the unit that has it is the one that is hit
        for ((_, what), value) in FIELDS.iter().zip(&told) {
            if more_than_nothing(value) && (hit || *what != SHIELD) {
                self.add(what, needs);
            }
        }
        if told[FIELDS.len()..][..ARMORS.len()].iter().any(|value| more_than_nothing(value)) {
            self.add(ARMOR, needs);
        }
        if more_than_nothing(&rest[0]) {
            self.add(HEAL, needs);
        }
        // with a limit it is a shield: the whole damage goes into it
        let limited = more_than_nothing(&told[FIELDS.len() - 2]);
        if hit && !limited && more_than_nothing(&rest[3]) && rest[1].parse::<f32>().is_ok_and(|part| part < 1.0) {
            self.add(ARMOR, needs);
        }
        self.path.push(behavior.to_owned());
        for next in &rest[4..] {
            self.effect(next, true, needs)?;
        }
        self.path.pop();
        Some(())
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
