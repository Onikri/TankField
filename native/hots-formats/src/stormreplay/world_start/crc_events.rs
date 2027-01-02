//! The bytes of a trigger's event registrations in the sync words `+0xb4` and `+0xac`.
//!
//! `0xabe290` runs `0xa362f0` over the trigger's array `+0x138`: the low byte of the event type (vtable `+0x20`),
//! then the body (`+0x18`). The classes come from the factory `0xa38ab0`, which sets the defaults; the natives
//! `TriggerAddEvent*` named below fill the rest. A body is a function of the call, so it is made once, when the
//! native registers the event.
use super::{data_table::key_hash, StartupWorld};
use hots_replay_core::galaxy_runtime::{Object, Objects, Subscription};

struct Body<'a> {
    out: Vec<u8>,
    world: &'a StartupWorld,
    event: &'a Subscription<'a>,
    objects: &'a Objects,
}

/// The serializer of a type this module does not know.
const UNKNOWN: u32 = 0xa362f0;

impl Body<'_> {
    fn arg(&self, index: usize) -> Result<u32, u32> {
        self.event.args.get(index).copied().ok_or(UNKNOWN)
    }
    fn byte(&mut self, value: u32) {
        self.out.push(value as u8);
    }
    fn word(&mut self, value: u32) {
        self.out.extend(value.to_le_bytes());
    }
    fn words(&mut self, values: &[u32]) {
        values.iter().for_each(|&value| self.word(value));
    }
    fn text(&self, index: usize) -> Result<&str, u32> {
        match self.arg(index)? {
            0 => Ok(""),
            handle => self.objects.string(handle).map_err(|_| 0x1ff6c20),
        }
    }
    /// `0x2d2fa0`: a script string, null for the empty one.
    fn string(&mut self, index: usize) -> Result<(), u32> {
        let hash = match self.text(index)? {
            "" => None,
            text => Some(key_hash(text.as_bytes())),
        };
        self.byte(u32::from(hash.is_some()));
        if let Some(hash) = hash {
            self.word(hash);
        }
        Ok(())
    }
    /// `0x5ec1d0` and its copies: the index of a catalog link, `0xffff` for null.
    fn link(&mut self, family: &str, id: &str) -> Result<(), u32> {
        let index = if id.is_empty() {
            u16::MAX
        } else {
            let order = self.world.script_catalog.link_order.as_ref().ok_or(0x5ec1d0u32)?;
            let index = order.probe_index(family, id).ok_or(0x5ec1d0u32)?;
            u16::try_from(index).map_err(|_| 0x5ec1d0u32)?
        };
        self.out.extend(index.to_le_bytes());
        Ok(())
    }
    fn link_arg(&mut self, family: &str, index: usize) -> Result<(), u32> {
        let id = self.text(index)?.to_owned();
        self.link(family, &id)
    }
    /// A unit event's first fields: the unit handle `+0x20` (`0xadeac0`) and `+0x24`.
    fn unit(&mut self, index: usize) -> Result<(), u32> {
        let handle = self.arg(index)?;
        self.words(&[handle, 0]);
        Ok(())
    }
    /// `0x686820` over the empty location the constructors leave (`0x63d3c0`).
    fn no_location(&mut self) {
        super::xray_words::write_location(&mut self.out, [0; 3], None, false);
    }
    /// An ability command argument: its link and command index (`+0x10`, `+0x18`), or null and `[0x26a8718]` = 0xff.
    fn command(&self, index: usize) -> Result<(String, u32), u32> {
        match self.event.copies.get(index).and_then(Option::as_ref) {
            Some(Object::AbilityCommand { catalog, index }) => Ok((catalog.to_string(), *index as u32)),
            None if self.arg(index)? == 0 => Ok((String::new(), 0xff)),
            _ => Err(0x2043890),
        }
    }
    /// `0xad2f50`, the damage event 0x29.
    fn damage(&mut self, unit: u32, at_28: u32, at_2c: u32, at_78: u32, effect: Option<usize>, types: [Option<usize>; 2])
        -> Result<(), u32> {
        self.words(&[unit, 0]);
        self.byte(at_28);
        self.byte(at_2c);
        self.words(&[0; 8]);
        self.no_location();
        // 0xad331b..0xad3384 also feeds the four bytes at +0x80 before
        // 0xb68270 and the three catalog links. Registrations have no hit payload.
        self.words(&[at_78, u32::MAX, 0]);
        for (family, index) in [("Effect", effect), ("Unit", types[0]), ("Unit", types[1])] {
            match index {
                Some(index) => self.link_arg(family, index)?,
                None => self.link(family, "")?,
            }
        }
        Ok(())
    }
}

/// The registration's type byte and body, or the RVA of what it needs.
pub(super) fn registration(world: &StartupWorld, event: &Subscription<'_>, objects: &Objects) -> Result<Vec<u8>, u32> {
    let mut b = Body { out: Vec::new(), world, event, objects };
    match event.native {
        // 0xacf220: type 0, the default class; 0xa3c8f0 hashes the byte of its type +0x20.
        "TriggerAddEventMapInit" => {
            b.byte(0);
            b.byte(0);
        }
        // 0x20dc490, 0xbfabb0. The table +0x28 takes the entries of 0x35ba5a0+0x2630, which nothing here fills.
        "TriggerAddEventGeneric" => {
            b.byte(4);
            b.string(0)?;
            b.word(0);
        }
        // 0xaced00, 0xab2530: player, "not exact" +0x28, the text +0x30.
        "TriggerAddEventChatMessage" => {
            b.byte(7);
            let (player, exact) = (b.arg(0)?, b.arg(2)?);
            b.byte(player);
            b.byte(exact as u8 as u32 ^ 1);
            let hash = key_hash(b.text(1)?.as_bytes());
            b.word(hash);
        }
        // 0x20b8610, 0xab2650.
        "TriggerAddEventPing" => {
            b.byte(8);
            let player = b.arg(0)?;
            b.byte(player);
            b.byte(0x10);
            b.words(&[0; 5]);
        }
        // 0x20a5540, 0xab3000.
        "TriggerAddEventCustomDialogDismissed" => {
            b.byte(0xc);
            let (player, result) = (b.arg(0)?, b.arg(1)?);
            b.byte(player);
            b.word(result);
        }
        // 0x20c50e0, 0xa35500.
        "TriggerAddEventPlayerJoin" => {
            b.byte(0xf);
            let player = b.arg(0)?;
            b.byte(player);
        }
        // 0x20c5230, 0xb9d5e0.
        "TriggerAddEventPlayerLeft" => {
            b.byte(0x10);
            let (player, result) = (b.arg(0)?, b.arg(1)?);
            b.byte(player);
            b.word(result);
        }
        // 0x2099380, 0xb0d710.
        "TriggerAddEventDialogControl" => {
            b.byte(0x11);
            let (player, control, kind) = (b.arg(0)?, b.arg(1)?, b.arg(2)?);
            b.byte(player);
            b.words(&[control, kind]);
            b.byte(0);
            b.word(0);
        }
        // 0x20a5ab0, 0xab3180: the key, the required (1) and the refused (2) modifiers.
        "TriggerAddEventKeyPressed" => {
            b.byte(0x15);
            let (player, key, down) = (b.arg(0)?, b.arg(1)?, b.arg(2)? as u8);
            let modifiers = [b.arg(3)?, b.arg(4)?, b.arg(5)?];
            let mask = |wanted: u32| {
                modifiers.iter().zip([1u8, 2, 4]).fold(0, |m, (&v, bit)| if v == wanted { m | bit } else { m })
            };
            b.byte(player);
            b.byte(key);
            b.out.extend([mask(1) | down << 3, mask(2) | (down ^ 1) << 3, 0]);
        }
        // 0x20a6150, 0xab3440.
        "TriggerAddEventTargetModeUpdate" => {
            b.byte(0x1e);
            let (player, state) = (b.arg(0)?, b.arg(2)?);
            let (link, index) = b.command(1)?;
            b.byte(player);
            b.link("Abil", &link)?;
            b.byte(index);
            b.byte(state);
        }
        // 0x20c4a40, 0xb9d470.
        "TriggerAddEventPlayerEffectUsed" => {
            b.byte(0x1f);
            let player = b.arg(0)?;
            b.byte(player);
            b.link_arg("Effect", 1)?;
        }
        // 0x20c4d40, 0xb9d4b0: a null effect and the name of the scope.
        "TriggerAddEventPlayerEffectUsedFromScope" => {
            b.byte(0x20);
            let player = b.arg(0)?;
            b.byte(player);
            b.link("Effect", "")?;
            let hash = key_hash(b.text(1)?.as_bytes());
            b.word(hash);
        }
        // 0x208ac80, 0xbf9840: any player, the cutscene, the bookmark.
        "TriggerAddEventCutsceneBookmarkFired" => {
            b.byte(0x21);
            b.byte(0x10);
            let cutscene = b.arg(0)?;
            b.word(cutscene);
            let hash = key_hash(b.text(1)?.as_bytes());
            b.word(hash);
        }
        // 0x20b9de0 / 0x20b9f30, 0xbfa330: whether the panel is shown.
        "TriggerAddEventHeroTalentTreeSelectionPanelHidden" | "TriggerAddEventHeroTalentTreeSelectionPanelShown" => {
            b.byte(0x25);
            let player = b.arg(0)?;
            b.byte(player);
            b.byte(u32::from(event.native.ends_with("Shown")));
        }
        // 0x20b9c90, 0xbfa320.
        "TriggerAddEventHeroTalentTreeSelected" => {
            b.byte(0x24);
            let player = b.arg(0)?;
            b.byte(player);
        }
        // 0xc2aa30, 0xbfa590.
        "TriggerAddEventTimer" => {
            b.byte(0x28);
            let timer = b.arg(0)?;
            b.words(&[timer, 1]);
        }
        // 0x2045b60 -> 0x205da90(2): +0x28 is the fatal kind 2.
        "TriggerAddEventUnitDied" => {
            b.byte(0x29);
            let unit = b.arg(0)?;
            b.damage(unit, 2, 0, u32::MAX, None, [None; 2])?;
        }
        // 0x2045580, 0x2045870: damage type +0x78, fatal option +0x2c, effect +0x90.
        "TriggerAddEventUnitDamaged" | "TriggerAddEventUnitDealsDamage" => {
            b.byte(0x29);
            let (unit, kind, fatal) = (b.arg(0)?, b.arg(1)?, b.arg(2)?);
            b.damage(unit, 0, fatal, kind, Some(3), [None; 2])?;
        }
        // 0x2043570: the two unit types +0x98, +0xa0 (0x203f700).
        "TriggerAddDamageEvent" => {
            b.byte(0x29);
            let (kind, fatal) = (b.arg(2)?, b.arg(3)?);
            b.damage(0, 0, fatal, kind, Some(4), [Some(0), Some(1)])?;
        }
        // 0x2045bc0, 0xad33e0.
        "TriggerAddEventUnitHealed" => {
            b.byte(0x2a);
            b.unit(0)?;
            b.no_location();
            let kind = b.arg(1)?;
            b.words(&[kind, 0, 0]);
            b.link_arg("Effect", 2)?;
        }
        // 0x2047610, 0xad4390.
        "TriggerAddEventUnitStartedAttack2" => {
            b.byte(0x2c);
            b.unit(0)?;
            b.word(0);
            b.link_arg("Weapon", 1)?;
        }
        // 0x2043ce0, 0xad23c0.
        "TriggerAddEventUnitAttacked2" => {
            b.byte(0x2d);
            b.unit(0)?;
            b.word(0);
            b.link_arg("Weapon", 1)?;
        }
        // 0x2044fe0, 0xad2ab0.
        "TriggerAddEventUnitCreated" => {
            b.byte(0x2e);
            b.unit(0)?;
            b.word(0);
            b.link_arg("Abil", 1)?;
            b.link_arg("Behavior", 2)?;
        }
        // 0x2047190 -> 0x205da90(6), 0xad20a0.
        "TriggerAddEventUnitRemoved" => {
            b.byte(0x2f);
            b.unit(0)?;
        }
        // 0x2045b80 / 0x2045ba0 -> 0x205da90(7 / 8), 0xad46f0.
        "TriggerAddEventUnitGainExperience" | "TriggerAddEventUnitGainLevel" => {
            b.byte(0x30);
            b.unit(0)?;
            b.byte(if event.native.ends_with("Level") { 8 } else { 7 });
            b.byte(0x10);
            b.link("Behavior", "")?;
            b.words(&[0, 0xffff_f000, u32::MAX, 0]);
            b.link("Behavior", "")?;
        }
        // 0x2046820, 0xad3af0.
        "TriggerAddEventUnitProperty" => {
            b.byte(0x32);
            b.unit(0)?;
            b.words(&[0, 0]);
            let property = b.arg(1)?;
            b.byte(property);
            b.out.extend([0; 4]);
            b.link("Effect", "")?;
            b.no_location();
        }
        // 0x2046fb0, 0xad4050.
        "TriggerAddEventUnitRegion" => {
            b.byte(0x33);
            b.unit(0)?;
            let (region, enters) = (b.arg(1)?, b.arg(2)?);
            b.words(&[region, u32::from(enters as u8), 1]);
        }
        // 0x2044a70, 0xad27d0.
        "TriggerAddEventUnitCargo" => {
            b.byte(0x36);
            b.unit(0)?;
            let enters = b.arg(1)?;
            b.words(&[u32::from(enters as u8), 0]);
        }
        // 0x20441e0, 0xad2520.
        "TriggerAddEventUnitBecomesIdle" => {
            b.byte(0x37);
            b.unit(0)?;
            let idle = b.arg(1)?;
            b.word(u32::from(idle as u8));
        }
        // 0x20471e0, 0xad41d0.
        "TriggerAddEventUnitRevive" => {
            b.byte(0x42);
            b.unit(0)?;
        }
        // 0x2047390, 0xad4280.
        "TriggerAddEventUnitSelected" => {
            b.byte(0x38);
            b.unit(0)?;
            let (player, selected) = (b.arg(1)?, b.arg(2)?);
            b.byte(player);
            b.word(u32::from(selected as u8));
        }
        // 0x2044d80, 0xad29f0.
        "TriggerAddEventUnitClick" => {
            b.byte(0x39);
            b.unit(0)?;
            let player = b.arg(1)?;
            b.byte(player);
        }
        // 0x20464b0, 0xad3780 -> 0x202a150 over the command 0x202a770 makes.
        "TriggerAddEventUnitOrder" => {
            b.byte(0x3b);
            b.unit(0)?;
            let (link, index) = b.command(1)?;
            b.link("Abil", &link)?;
            b.byte(index);
            b.out.extend([0, 0x10, 0x10]);
            b.word(if link.is_empty() && index != 0xff { 8 } else { 0 });
            b.no_location();
            b.words(&[0; 6]);
        }
        // 0x2043890, 0xad2340.
        "TriggerAddEventUnitAbility" => {
            b.byte(0x3c);
            b.unit(0)?;
            let (link, index) = b.command(1)?;
            let (stage, shared) = (b.arg(2)?, b.arg(3)?);
            b.byte(0x10);
            b.link("Abil", &link)?;
            b.byte(index);
            b.words(&[u32::from(shared as u8 != 0), 0, stage]);
            b.no_location();
        }
        // 0x2044380, 0xad2610.
        "TriggerAddEventUnitBehaviorChange" => {
            b.byte(0x3e);
            b.unit(0)?;
            let change = b.arg(2)?;
            b.byte(change);
            b.link_arg("Behavior", 1)?;
            b.words(&[0, 0]);
        }
        // 0x2044790, 0xad2780.
        "TriggerAddEventUnitBehaviorChangeFromCategory" => {
            b.byte(0x3f);
            b.unit(0)?;
            let (category, change) = (b.arg(1)?, b.arg(2)?);
            b.byte(change);
            b.link("Behavior", "")?;
            b.words(&[0, 0]);
            b.byte(category);
        }
        // 0x2045200, 0xad2bc0.
        "TriggerAddEventUnitDamageAbsorbed" => {
            b.byte(0x44);
            b.unit(0)?;
            b.link_arg("Behavior", 1)?;
            b.word(0);
            b.no_location();
            b.word(0);
        }
        // 0x20462f0, 0xad36d0.
        "TriggerAddEventUnitNextWaypointUpdated" => {
            b.byte(0x46);
            b.unit(0)?;
        }
        // 0x2047980 (token, unit, behavior), 0xad44b0.
        "TriggerAddEventUnitToken" => {
            b.byte(0x47);
            b.unit(1)?;
            b.string(0)?;
            b.link_arg("Behavior", 2)?;
            b.words(&[0; 5]);
        }
        _ => return Err(UNKNOWN),
    }
    Ok(b.out)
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
