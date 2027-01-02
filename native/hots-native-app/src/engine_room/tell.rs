//! What is done in a match, as the engine says it and as it goes over the net. Numbers go in the engine's own unit, 1/4096, and come out as the same.
use hots_play::play::live::{Command, Target, Word as Said};
use hots_room::wire::{fixed, real, Action, Aim, Done, Word, SLOTS};

pub enum Told {
    Done(Done),
    /// An order for units of nobody who plays.
    NotOurs,
    Unknown,
}
/// "TIER:BUTTON"
fn talent(text: &str) -> Option<(u8, u8)> {
    let (tier, button) = text.split_once(':')?;
    Some((tier.parse().ok()?, button.parse().ok()?))
}
fn aim(target: &Target) -> Aim {
    match *target {
        Target::None => Aim::None,
        Target::Point(at) => Aim::Flat(at.map(fixed)),
        Target::Place(at) => Aim::Place(at.map(fixed)),
        Target::Vector(a, b) => Aim::FlatDrawn(a.map(fixed), b.map(fixed)),
        Target::VectorPlace(a, b) => Aim::Drawn(a.map(fixed), b.map(fixed)),
        Target::Unit(tag) => Aim::Unit(tag),
    }
}
fn target(aim: &Aim) -> Target {
    match *aim {
        Aim::None => Target::None,
        Aim::Flat(at) => Target::Point(at.map(real)),
        Aim::Place(at) => Target::Place(at.map(real)),
        Aim::FlatDrawn(a, b) => Target::Vector(a.map(real), b.map(real)),
        Aim::Drawn(a, b) => Target::VectorPlace(a.map(real), b.map(real)),
        Aim::Unit(tag) => Target::Unit(tag),
    }
}
/// In the place of a mount: not for the next hero, the one who stands there puts the skin on (`Command::Skin`). The rooms' server knows the action
/// `Look` and lets a player do it for his own place.
const AT_ONCE: &str = "@";
/// A change of the world. None: an order of a player, or nothing that goes over the net.
/// What is upon a hero and his cooldowns are not known on the net: a placement goes without them.
fn is_a_condition(command: &Command) -> bool {
    matches!(command, Command::Buff { .. } | Command::Strike { .. } | Command::Cooldown { .. } | Command::Charge { .. })
}
fn of_the_world(command: &Command) -> Option<Action> {
    Some(match command {
        Command::Hero { player, hero, at, level, talents } => Action::Hero { player: *player, hero: hero.clone(), at: at.map(fixed), level: *level, talents: talents.iter().map(|t| talent(t)).collect::<Option<_>>()? },
        Command::Look { player, skin, mount } => Action::Look { player: *player, skin: skin.clone(), mount: mount.clone() },
        Command::Skin { player, skin } => Action::Look { player: *player, skin: skin.clone(), mount: AT_ONCE.to_owned() },
        Command::Unit { kind, player, at } => Action::Unit { kind: kind.clone(), player: *player, at: at.map(fixed) },
        Command::Remove(unit) => Action::Remove { unit: *unit },
        Command::Clear => Action::Clear,
        Command::Move { unit, at, facing } => Action::Move { unit: *unit, at: at.map(fixed), facing: fixed(*facing) },
        Command::Owner { unit, player } => Action::Owner { unit: *unit, player: *player },
        Command::Vitals { unit, life, energy } => Action::Vitals { unit: *unit, life: fixed(*life), energy: fixed(*energy) },
        Command::Level { player, level } => Action::Level { player: *player, level: *level },
        Command::Talent { player, talent: t, on } => {
            let (tier, column) = talent(t)?;
            Action::TalentOf { player: *player, tier, column, on: *on }
        }
        Command::Stacks { player, quest, count } => Action::Stacks { player: *player, quest: quest.clone(), count: *count },
        Command::Ai { player, on, difficulty } => Action::Ai { player: *player, on: *on, difficulty: *difficulty },
        Command::Refresh { player } => Action::Refresh { player: *player },
        Command::Waves(on) => Action::Waves { on: *on },
        Command::Seed(seed) => Action::Seed { seed: *seed },
        Command::Arrange(all) => Action::Arrange(all.iter().filter(|one| !is_a_condition(one)).map(of_the_world).collect::<Option<_>>()?),
        Command::Lead { units, to } => Action::Lead { units: units.clone(), to: to.map(fixed) },
        Command::Unhook(unit) => Action::Unhook { unit: *unit },
        Command::Asks { what, with } => Action::Asks {
            what: what.clone(),
            with: with.iter().map(|word| match word { Said::Whole(x) => Word::Whole(*x), Said::Part(x) => Word::Part(fixed(*x)), Said::Name(x) => Word::Name(x.clone()), Said::Unit(x) => Word::Unit(*x) }).collect(),
        },
        Command::Decor { id, kind, variation, at, facing, scale, height } => Action::Decor { id: *id, kind: kind.clone(), variation: *variation, at: at.map(fixed), facing: fixed(*facing), scale: fixed(*scale), height: fixed(*height) },
        Command::Undecor(id) => Action::Undecor { id: *id },
        Command::Light(light) => Action::Light { light: light.clone() },
        Command::Camp { number, kinds, at, facing, first, again, capture, radius, leash, flag, posts } => Action::Camp {
            number: *number, kinds: *kinds, at: at.map(fixed), facing: fixed(*facing), first: fixed(*first), again: fixed(*again), capture: fixed(*capture),
            radius: fixed(*radius), leash: fixed(*leash), flag: flag.map(fixed), posts: posts.iter().map(|at| at.map(fixed)).collect(),
        },
        _ => return None,
    })
}
/// An order, without saying whose it is.
fn of_a_player(command: &Command) -> Option<(Option<u8>, Option<u32>, Action)> {
    Some(match command {
        Command::Order { units, ability, index, target, queued } => (None, units.first().copied(), Action::Order { units: units.clone(), ability: ability.clone(), index: *index, aim: aim(target), queued: *queued }),
        Command::Held { player, at } => (Some(*player), None, Action::Held { at: at.map(|at| at.map(fixed)) }),
        Command::Jump(unit) => (None, Some(*unit), Action::Jump { unit: *unit }),
        Command::Run { unit, on } => (None, Some(*unit), Action::Run { unit: *unit, on: *on }),
        _ => return None,
    })
}
/// What was done before the room was opened.
pub fn of_before(command: &Command) -> Option<Done> {
    match of_a_player(command) {
        Some((player, _, action)) => Some(Done { slot: player.unwrap_or(0), action }),
        None => of_the_world(command).map(|action| Done { slot: 0, action }),
    }
}
/// `only`: the place of one who does not lead the room.
pub fn of_a_wish(command: &Command, owner: impl Fn(u32) -> Option<u8>, only: Option<u8>) -> Told {
    if let Some((player, unit, action)) = of_a_player(command) {
        let Some(slot) = player.or_else(|| owner(unit?)).filter(|slot| (1..=SLOTS).contains(slot)) else {
            // the units of the map itself obey its rules, which the coach's program carries out
            return match (command, only) {
                (Command::Order { units, ability, target: Target::Point(to), queued: false, .. }, None) if matches!(ability.as_str(), "attack" | "move") => {
                    Told::Done(Done { slot: 0, action: Action::Send { units: units.clone(), attack: ability == "attack", to: to.map(fixed) } })
                }
                _ => Told::NotOurs,
            };
        };
        return Told::Done(Done { slot, action });
    }
    match (of_the_world(command), only) {
        (Some(Action::TalentOf { player, tier, column, on }), Some(me)) if player == me => Told::Done(Done { slot: me, action: Action::Talent { tier, column, on } }),
        (Some(action), _) => Told::Done(Done { slot: 0, action }),
        (None, _) => Told::Unknown,
    }
}
fn world(action: &Action) -> Option<Command> {
    let named = |(tier, column): &(u8, u8)| format!("{tier}:{column}");
    Some(match action {
        Action::Hero { player, hero, at, level, talents } => Command::Hero { player: *player, hero: hero.clone(), at: at.map(real), level: *level, talents: talents.iter().map(named).collect() },
        Action::Look { player, skin, mount } if mount == AT_ONCE => Command::Skin { player: *player, skin: skin.clone() },
        Action::Look { player, skin, mount } => Command::Look { player: *player, skin: skin.clone(), mount: mount.clone() },
        Action::Unit { kind, player, at } => Command::Unit { kind: kind.clone(), player: *player, at: at.map(real) },
        Action::Remove { unit } => Command::Remove(*unit),
        Action::Clear => Command::Clear,
        Action::Move { unit, at, facing } => Command::Move { unit: *unit, at: at.map(real), facing: real(*facing) },
        Action::Owner { unit, player } => Command::Owner { unit: *unit, player: *player },
        Action::Vitals { unit, life, energy } => Command::Vitals { unit: *unit, life: real(*life), energy: real(*energy) },
        Action::Level { player, level } => Command::Level { player: *player, level: *level },
        Action::TalentOf { player, tier, column, on } => Command::Talent { player: *player, talent: named(&(*tier, *column)), on: *on },
        Action::Stacks { player, quest, count } => Command::Stacks { player: *player, quest: quest.clone(), count: *count },
        Action::Ai { player, on, difficulty } => Command::Ai { player: *player, on: *on, difficulty: *difficulty },
        Action::Refresh { player } => Command::Refresh { player: *player },
        Action::Waves { on } => Command::Waves(*on),
        Action::Seed { seed } => Command::Seed(*seed),
        Action::Arrange(all) => Command::Arrange(all.iter().filter_map(world).collect()),
        Action::Send { units, attack, to } => Command::Order { units: units.clone(), ability: if *attack { "attack" } else { "move" }.to_owned(), index: 0, target: Target::Point(to.map(real)), queued: false },
        Action::Lead { units, to } => Command::Lead { units: units.clone(), to: to.map(real) },
        Action::Unhook { unit } => Command::Unhook(*unit),
        Action::Asks { what, with } => Command::Asks {
            what: what.clone(),
            with: with.iter().map(|word| match word { Word::Whole(x) => Said::Whole(*x), Word::Part(x) => Said::Part(real(*x)), Word::Name(x) => Said::Name(x.clone()), Word::Unit(x) => Said::Unit(*x) }).collect(),
        },
        Action::Decor { id, kind, variation, at, facing, scale, height } => Command::Decor { id: *id, kind: kind.clone(), variation: *variation, at: at.map(real), facing: real(*facing), scale: real(*scale), height: real(*height) },
        Action::Undecor { id } => Command::Undecor(*id),
        Action::Light { light } => Command::Light(light.clone()),
        Action::Camp { number, kinds, at, facing, first, again, capture, radius, leash, flag, posts } => Command::Camp {
            number: *number, kinds: *kinds, at: at.map(real), facing: real(*facing), first: real(*first), again: real(*again), capture: real(*capture),
            radius: real(*radius), leash: real(*leash), flag: flag.map(real), posts: posts.iter().map(|at| at.map(real)).collect(),
        },
        _ => return None,
    })
}
pub fn command_of(done: &Done) -> Option<Command> {
    Some(match &done.action {
        Action::Order { units, ability, index, aim, queued } => Command::Order { units: units.clone(), ability: ability.clone(), index: *index, target: target(aim), queued: *queued },
        Action::Held { at } => Command::Held { player: done.slot, at: at.map(|at| at.map(real)) },
        Action::Jump { unit } => Command::Jump(*unit),
        Action::Run { unit, on } => Command::Run { unit: *unit, on: *on },
        Action::Talent { tier, column, on } => Command::Talent { player: done.slot, talent: format!("{tier}:{column}"), on: *on },
        action => return world(action),
    })
}
/// The command's name alone, for a message.
pub fn name_of(command: &Command) -> String {
    let all = format!("{command:?}");
    all.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hots_play::play::aim::PING;
    #[test]
    fn a_sign_goes_through_a_room() {
        // the plain one, those of the wheel and an emote; on the ground, on the small map and on a unit
        for (index, target, queued) in [(0, Target::Point([75.5, 80.25]), true), (6, Target::Place([75.5, 80.25, 8.0]), false), (101, Target::Unit(0x40001), false)] {
            let sign = Command::Order { units: vec![0x80001], ability: PING.to_owned(), index, target, queued };
            let of = |tag: u32| (tag == 0x80001).then_some(3);
            let Told::Done(done) = of_a_wish(&sign, of, Some(3)) else { panic!("{sign:?}") };
            assert!(done.slot == 3 && done.action.is_sound() && done.action.is_of_a_player());
            assert!(matches!(command_of(&done), Some(Command::Order { units, ability, index: i, target: t, queued: q }) if units == [0x80001] && ability == PING && (i, t, q) == (index, target, queued)));
            assert!(matches!(of_a_wish(&sign, |_| None, Some(3)), Told::NotOurs));
        }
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
