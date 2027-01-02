//! The engine shows what the model says: wishes become its commands, its units become things of the map again after every opening and every way back.
use super::book::Sort;
use super::{Editor, Going};
use crate::engine_view::Engine;
use hots_map_project::{wishes, Angle, At, Camp, Change, Hero, Id, Project, Stand, Thing, What, Wish, MOST_CAMPS, ONE, PARTS};
use hots_play::play::live::{Command, Event, Word};
use std::time::{Duration, Instant};

/// A hero stands some loops after he was asked for (`arrive` of play/live.rs: 7 and one for every talent), and the light he comes in goes out
/// in the next three seconds: a match that stands still would keep it.
const LOOPS_OF_A_HERO: u32 = 7 + ARRIVES;
/// The guards of the camps are not to be seen before that: they leap down, or come out of the ground (measured 27.12.2026: at 32 loops they are
/// still at it, at 48 they stand).
const ARRIVES: u32 = 48;
/// What has not come by then does not come.
const PATIENCE: Duration = Duration::from_secs(4);

fn real(at: At) -> [f32; 2] {
    at.real().map(|x| x as f32)
}
/// The name a thing goes by: a hero by its own, not by its unit's.
fn name_of(engine: &Engine, kind: Option<&String>) -> String {
    engine.tactics.hero_of(kind).or(kind).cloned().unwrap_or_default()
}
fn vitals(unit: &hots_play::play::surface::look::Unit, thing: &Thing) -> Command {
    let part = |share: Option<hots_map_project::Fixed>, most: f32| share.map_or(most, |share| share.real() as f32 * most);
    Command::Vitals { unit: unit.tag, life: part(thing.life, unit.life_max), energy: part(thing.energy, unit.energy_max) }
}
fn hero(player: u8, thing: &Thing, hero: &Hero) -> [Command; 3] {
    [
        // the match began with computers whose heroes the game's own AI takes (engine_ui.rs, `pick`)
        Command::Ai { player, on: false, difficulty: 13 },
        Command::Look { player, skin: hero.skin.clone(), mount: hero.mount.clone() },
        Command::Hero { player, hero: hero.name.clone(), at: real(thing.at), level: hero.level.clamp(1, 30), talents: hero.talents.clone() },
    ]
}

/// The guards of a camp as figures, while the map is edited: the camp itself comes with the trial. No thing of a map has a number like theirs.
pub(super) fn figures(id: Id) -> impl Iterator<Item = u32> {
    (0..16).map(move |k| 0x4000_0000 | id.0 << 4 | k)
}
fn show_guards(engine: &mut Engine, id: Id, camp: &Camp, at: At, facing: Angle, anew: bool) {
    let posts = camp.posts(at, facing);
    let many = posts.len();
    for (figure, guard) in figures(id).zip(posts) {
        let kind = if anew { format!("figure:{}", guard.unit) } else { String::new() };
        engine.send(Command::Decor { id: figure, kind, variation: 0, at: real(guard.at), facing: guard.facing.degrees() as f32, scale: 1.0, height: 0.0 });
    }
    if anew {
        // there may have been more of them
        figures(id).skip(many).for_each(|figure| engine.send(Command::Undecor(figure)));
    }
}
/// What makes a battlefield of the map, told to the engine when it is played: fog, towns, camps.
pub fn field(project: &Project) -> Vec<Command> {
    let asks = |what: &str, with: Vec<Word>| Command::Asks { what: what.into(), with };
    let mut commands = Vec::new();
    if project.fog {
        commands.push(asks("TankField_Fog", Vec::new()));
    }
    if let (Some(day), true) = (&project.day, project.own.is_some()) {
        commands.push(asks("TankField_DayAndNight", vec![Word::Name(day.night.clone()), Word::Part(day.day.real() as f32), Word::Part(day.long.real() as f32), Word::Part(day.dusk.real() as f32)]));
    }
    let towns = project.towns();
    for (k, town) in towns.iter().enumerate() {
        let number = Word::Whole(k as i32 + 1);
        let head = [number.clone(), Word::Whole(town.lane as i32), Word::Whole(i32::from(town.player))];
        let area = town.area.map(|x| Word::Part(x as f32));
        commands.push(asks("TankField_Town", head.into_iter().chain(area).chain([Word::Whole(i32::from(town.is_last))]).collect()));
        commands.extend(town.buildings.iter().map(|at| asks("TankField_TownPart", std::iter::once(number.clone()).chain(real(*at).map(Word::Part)).collect())));
    }
    if !towns.is_empty() {
        commands.push(asks("TankField_TownsStand", Vec::new()));
    }
    commands.extend(camps(project));
    commands.extend(super::scene_panel::told(project));
    commands
}
/// The camps of a map, as the engine is told of them when the map is played.
fn camps(project: &Project) -> Vec<Command> {
    let real_of = |x: hots_map_project::Fixed| x.real() as f32;
    let all = project.things().filter_map(|(_, thing)| if let What::Camp(camp) = &thing.what { Some((thing, camp)) } else { None });
    let mut commands = Vec::new();
    for (k, (thing, camp)) in all.take(MOST_CAMPS).enumerate() {
        let (number, posts) = (k as i32 + 1, camp.posts(thing.at, thing.facing));
        let place = |at: At| real(at).map(Word::Part);
        let facing = thing.facing.degrees() as f32;
        if camp.is_told() {
            commands.push(Command::Asks { what: "TankField_CampKind".into(), with: vec![Word::Name(camp.kind.name().into())] });
        }
        if let Some(at) = camp.chest(thing.at, thing.facing) {
            commands.push(Command::Asks { what: "TankField_CampChest".into(), with: place(at).into_iter().chain([Word::Part(facing)]).collect() });
        }
        commands.push(Command::Camp {
            number: number as u8,
            kinds: camp.kind.numbers(),
            at: real(thing.at),
            facing,
            first: real_of(camp.first),
            again: real_of(camp.again),
            capture: real_of(camp.capture),
            radius: real_of(camp.radius),
            leash: real_of(camp.leash),
            flag: real(camp.flag(thing.at, thing.facing)),
            posts: posts.iter().map(|guard| real(guard.at)).collect(),
        });
        if !camp.is_told() {
            continue;
        }
        let count = posts.len() as i32;
        commands.extend(posts.into_iter().enumerate().map(|(k, guard)| Command::Asks {
            what: "TankField_CampGuard".into(),
            with: [Word::Whole(number), Word::Whole(count), Word::Whole(k as i32 + 1), Word::Name(guard.unit)].into_iter().chain(place(guard.at)).chain([Word::Part(guard.facing.degrees() as f32)]).collect(),
        }));
        let mercs = camp.mercs();
        let merc = |count: usize, k: usize, unit: String| Command::Asks { what: "TankField_CampMerc".into(), with: vec![Word::Whole(number), Word::Whole(count as i32), Word::Whole(k as i32 + 1), Word::Name(unit)] };
        if mercs.is_empty() {
            commands.push(merc(0, 0, "-".into()));
        }
        let count = mercs.len();
        commands.extend(mercs.into_iter().enumerate().map(|(k, unit)| merc(count, k, unit)));
    }
    commands
}

impl Editor {
    /// True: the wish was about a decoration or a camp, and is done.
    fn decorated(&self, engine: &mut Engine, wish: &Wish) -> bool {
        let now = |id: &Id| self.project.get(*id).filter(|thing| !thing.is_unit());
        // what is hidden is not shown before its layer is
        let hidden = match wish {
            Wish::Make(id, thing) if !thing.is_unit() => self.layers.is_hidden(self.layer_of(*id, thing)),
            Wish::Move { id, .. } => now(id).is_some_and(|thing| self.layers.is_hidden(self.layer_of(*id, thing))),
            _ => false,
        };
        if hidden {
            return true;
        }
        match wish {
            Wish::Make(id, Thing { what: What::Camp(camp), at, facing, .. }) => show_guards(engine, *id, camp, *at, *facing, true),
            Wish::Move { id, at, facing } if now(id).is_some_and(Thing::is_camp) => {
                if let Some(What::Camp(camp)) = now(id).map(|thing| &thing.what) {
                    show_guards(engine, *id, camp, *at, *facing, false);
                }
            }
            Wish::Make(id, Thing { what: What::Decor(decor), at, facing, .. }) => {
                let (kind, scale) = (decor.name.clone(), decor.scale.real() as f32);
                engine.send(Command::Decor { id: id.0, kind, variation: decor.variation, at: real(*at), facing: facing.degrees() as f32, scale, height: decor.height.real() as f32 });
            }
            Wish::Move { id, at, facing } if now(id).is_some() => {
                let [scale, height] = now(id).map_or([1.0, 0.0], |thing| if let What::Decor(decor) = &thing.what { [decor.scale, decor.height].map(|x| x.real() as f32) } else { [1.0, 0.0] });
                engine.send(Command::Decor { id: id.0, kind: String::new(), variation: 0, at: real(*at), facing: facing.degrees() as f32, scale, height });
            }
            Wish::Owner { id, .. } | Wish::Vitals { id, .. } if now(id).is_some() => {}
            Wish::Remove(id) if self.stand.unit(*id).is_none() && !self.stand.waits_for(*id) => {
                std::iter::once(id.0).chain(figures(*id)).for_each(|id| engine.send(Command::Undecor(id)));
            }
            _ => return false,
        }
        true
    }
    pub(super) fn changed(&mut self, changes: Vec<Change>) {
        if !changes.is_empty() {
            self.gather_the_packs();
            self.touched();
            self.wishes.extend(wishes(&changes));
            self.grown_over = true;
            let project = &self.project;
            self.chosen.retain(|id| project.get(*id).is_some());
        }
    }
    /// Everything of the map is asked for: nothing of it stands.
    pub(super) fn build(&mut self) {
        self.stand = Stand::default();
        self.wishes = self.project.all_things().map(|(id, thing)| Wish::Make(id, thing.clone())).collect();
    }
    fn loops(&mut self, engine: &mut Engine, many: u32) {
        self.ahead = self.ahead.max(engine.seen().at) + many;
        engine.send(Command::Seek(self.ahead));
        self.settle = true;
    }
    /// All that can be told to the engine now. A wish about a thing that is not there yet waits, and those after it with it.
    fn tell(&mut self, engine: &mut Engine) {
        if self.light_told != self.project.light {
            self.light_told.clone_from(&self.project.light);
            engine.send(Command::Light(self.light_told.clone()));
        }
        let seen = engine.seen();
        let mut arrives = 0;
        while let Some(wish) = self.wishes.front() {
            let id = match wish {
                Wish::Make(id, _) | Wish::Remove(id) | Wish::Move { id, .. } | Wish::Owner { id, .. } | Wish::Vitals { id, .. } => Some(*id),
                Wish::Level { player, .. } => self.project.things().find(|(_, t)| matches!(t.what, What::Hero(_)) && t.player == *player).map(|(id, _)| id),
            };
            // a decoration goes by the thing's own number; one that has gone is not in the map any more, so what was asked for is asked for all the same
            if self.decorated(engine, wish) {
                self.wishes.pop_front();
                continue;
            }
            let unit = id.and_then(|id| self.stand.unit(id));
            let is_new = matches!(wish, Wish::Make(..));
            if unit.is_none() && !is_new {
                if id.is_some_and(|id| self.stand.waits_for(id)) {
                    break;
                }
                self.wishes.pop_front(); // it could not be made, there is nothing to change
                continue;
            }
            let there = unit.and_then(|tag| seen.units.iter().find(|unit| unit.tag == tag));
            match self.wishes.pop_front().expect("looked at just now") {
                Wish::Make(id, thing) => {
                    self.stand.asked(id, &thing);
                    self.asked_at = Some(Instant::now());
                    match &thing.what {
                        What::Unit(kind) => {
                            if self.book.as_ref().is_some_and(|book| book.sort(kind) == Some(Sort::Creatures)) {
                                arrives = arrives.max(ARRIVES);
                            }
                            engine.send(Command::Unit { kind: kind.clone(), player: thing.player, at: real(thing.at) });
                        }
                        What::Decor(_) | What::Camp(_) => {}
                        What::Hero(his) => {
                            arrives = arrives.max(LOOPS_OF_A_HERO + his.talents.len() as u32);
                            hero(thing.player, &thing, his).into_iter().for_each(|command| engine.send(command));
                        }
                    }
                }
                Wish::Remove(id) => {
                    if let Some(unit) = unit {
                        engine.send(Command::Remove(unit));
                    }
                    self.stand.forget(id);
                }
                Wish::Move { id, at, facing } => {
                    let facing = self.project.get(id).map_or(facing, |thing| if hots_map_project::role::belt(thing.what.name()).is_some() { thing.faces() } else { facing });
                    engine.send(Command::Move { unit: unit.unwrap_or(0), at: real(at), facing: facing.degrees() as f32 });
                }
                Wish::Owner { player, .. } => engine.send(Command::Owner { unit: unit.unwrap_or(0), player }),
                Wish::Vitals { id, .. } => {
                    if let (Some(unit), Some(thing)) = (there, self.project.get(id)) {
                        engine.send(vitals(unit, thing));
                    }
                }
                Wish::Level { player, level } => engine.send(Command::Level { player, level: level.clamp(1, 30) }),
            }
        }
        if arrives > 0 {
            self.loops(engine, arrives);
        }
    }
    /// The units the engine has told of are looked up: which things they are, and what they need besides.
    fn meet(&mut self, engine: &mut Engine) {
        let seen = engine.seen();
        if self.stand.coming() > 0 && self.asked_at.is_some_and(|at| at.elapsed() > PATIENCE) {
            // the engine began anew meanwhile (another ground, another script) and told of nobody: they are known by what they are
            self.placed.extend(seen.units.iter().filter(|unit| unit.alive && self.stand.thing(unit.tag).is_none()).map(|unit| unit.tag));
        }
        for tag in std::mem::take(&mut self.placed) {
            let Some(unit) = seen.units.iter().find(|unit| unit.tag == tag).copied() else {
                if self.asked_at.is_some_and(|at| at.elapsed() < PATIENCE) {
                    self.placed.push(tag);
                }
                continue;
            };
            let name = name_of(engine, seen.kinds.get(&unit.kind));
            let at = At::of(unit.at[0].into(), unit.at[1].into());
            let Some(thing) = self.stand.made(tag, &name, unit.player, at).and_then(|id| self.project.get(id)) else { continue };
            // a belt has no facing in the data: what is told of it is the way it carries
            let new = self.book.as_ref().and_then(|book| book.kinds.get(&name)).filter(|_| hots_map_project::role::belt(&name).is_none()).map_or(Angle::of(270.0), |kind| kind.facing);
            if thing.faces().to(new) > ONE / 64 || matches!(thing.what, What::Hero(_)) {
                engine.send(Command::Move { unit: tag, at: real(thing.at), facing: thing.faces().degrees() as f32 });
            }
            if thing.life.is_some() || thing.energy.is_some() {
                engine.send(vitals(&unit, thing));
            }
            if let What::Hero(his) = &thing.what {
                let player = thing.player;
                for (quest, count) in &his.quests {
                    engine.send(Command::Stacks { player, quest: quest.clone(), count: *count });
                }
            }
        }
        if self.stand.coming() > 0 && self.asked_at.is_some_and(|at| at.elapsed() > PATIENCE) {
            for id in self.stand.missing(&self.project, |_| true) {
                self.stand.forget(id);
            }
        }
    }
    /// After loops have gone by: what walked away, was hurt or fell stands as the map has it.
    fn put_right(&mut self, engine: &mut Engine) {
        let seen = engine.seen();
        let stands = |tag: u32| seen.units.iter().find(|unit| unit.tag == tag);
        for id in self.stand.missing(&self.project, |tag| stands(tag).is_some_and(|unit| unit.alive)) {
            let Some(thing) = self.project.get(id) else { continue };
            if self.stand.unit(id).is_some() || !self.failed.contains(&id) {
                self.stand.forget(id);
                self.wishes.push_back(Wish::Make(id, thing.clone()));
            }
        }
        for (id, thing) in self.project.all_things() {
            let Some(unit) = self.stand.unit(id).and_then(stands) else { continue };
            let at = real(thing.at);
            if (unit.at[0] - at[0]).abs().max((unit.at[1] - at[1]).abs()) > 1.0 / 64.0 {
                engine.send(Command::Move { unit: unit.tag, at, facing: thing.faces().degrees() as f32 });
            }
            if unit.player != thing.player {
                engine.send(Command::Owner { unit: unit.tag, player: thing.player });
            }
            let whole = thing.life.map_or(1.0, |share| share.real() as f32) * unit.life_max;
            if unit.life < whole - 1.0 {
                engine.send(vitals(unit, thing));
            }
        }
    }
    /// The engine's units are other ones now, or have other numbers: found again by what they are.
    fn find_again(&mut self, engine: &Engine) {
        self.stand = Stand::default();
        self.placed.clear();
        self.project.all_things().for_each(|(id, thing)| self.stand.asked(id, thing));
        let seen = engine.seen();
        for unit in seen.units.iter() {
            self.stand.made(unit.tag, &name_of(engine, seen.kinds.get(&unit.kind)), unit.player, At::of(unit.at[0].into(), unit.at[1].into()));
        }
        self.project.all_things().map(|(id, _)| id).filter(|id| self.stand.unit(*id).is_none()).collect::<Vec<Id>>().into_iter().for_each(|id| self.stand.forget(id));
    }

    pub(super) fn go_on(&mut self, engine: &mut Engine) {
        self.read_the_book(engine);
        // what was asked for while the engine opens a map, or does a long row of commands and draws nothing meanwhile, is not late
        let pictures = engine.shared.made.load(std::sync::atomic::Ordering::Relaxed);
        if matches!(engine.stage, crate::engine_view::Stage::Opening(_)) || self.pictures.1.elapsed() > Duration::from_millis(500) {
            self.asked_at = self.asked_at.map(|_| Instant::now());
        }
        if self.pictures.0 != pictures {
            self.pictures = (pictures, Instant::now());
        }
        if let Some(told) = self.probing.as_ref().and_then(|(ask, _)| engine.told(*ask)) {
            println!("PROBE {} = {told:?}", self.probing.take().map(|(_, line)| line).unwrap_or_default());
        }
        let was_known = self.land.is_known();
        self.land.go_on(engine);
        if self.land.is_known() && !was_known {
            if let Some(bed) = crate::engine_training::bed_of(&self.project.ground) {
                let ([wide, high], built) = (bed.0, &self.lining.built);
                let on = |x: i32, y: i32| (0..wide).contains(&x) && (0..high).contains(&y);
                self.land.lie_down(|x, y| on(x, y).then(|| (bed.1[(y * wide + x) as usize] + built.height(x, y)) as f32 / PARTS as f32));
            }
        }
        self.go_on_with_the_land(engine);
        if self.going == Going::Tried && self.camps_to_come && engine.seen().at > self.back_to {
            self.camps_to_come = false;
            self.camps(engine);
            self.walls(engine);
            self.shrubs(engine);
            if !self.project.lanes().is_empty() {
                engine.send(Command::Waves(true));
            }
        }
        self.ask_for_the_script(engine);
        self.roam(engine);
        if self.do_the_duties(engine) {
            self.go_by_the_rules(engine);
        }
        if self.going == Going::Tried && self.moved_at != engine.seen().at {
            self.moved_at = engine.seen().at;
            self.go_on_with_the_moves(engine);
        }
        if self.going == Going::Tried || self.book.is_none() {
            return;
        }
        let still = engine.seeking.is_none_or(|(to, percent)| percent >= 100 && engine.seen().at >= to);
        if !still {
            return;
        }
        if let Going::Back(to) = self.going {
            // later than it is the picture of the trial still: in it units are missing that stand here
            if engine.seen().at != to && self.asked_at.is_some_and(|at| at.elapsed() < PATIENCE) {
                return;
            }
            self.going = Going::Edited;
            self.ahead = engine.seen().at;
            self.find_again(engine);
            self.settle = true;
        }
        self.tell_of_the_layers(engine);
        if std::mem::take(&mut self.grown_over) {
            self.grow();
        }
        self.meet(engine);
        self.tell(engine);
        if self.settle && self.stand.coming() == 0 && self.wishes.is_empty() && self.placed.is_empty() && engine.seen().at >= self.ahead {
            self.settle = false;
            self.put_right(engine);
        }
        if self.stand.coming() == 0 && self.wishes.is_empty() {
            self.failed = self.stand.missing(&self.project, |_| true);
        }
    }

    /// All that was put on the map is there.
    pub(super) fn stands(&self, engine: &Engine) -> bool {
        self.wishes.is_empty() && self.stand.coming() == 0 && !self.settle && engine.seeking.is_none()
    }
    /// The map is played as it is. The way back goes to the loop after this one: with it come all the orders given while the match stood.
    /// False: something is still on its way.
    pub(super) fn begin_trial(&mut self, engine: &mut Engine) -> bool {
        if self.show_all_layers() || !self.stands(engine) {
            return false;
        }
        self.back_to = self.ahead.max(engine.seen().at) + 1;
        (self.going, self.camps_to_come) = (Going::Tried, true);
        // what was ordered in the last trial would come again at its loops (`again` of play/live.rs); a command that changes the match ends that
        engine.send(Command::Undecor(0));
        if !self.begins_in_a_room(engine) && !self.begins_with_a_film() {
            engine.send(Command::Play);
        }
        true
    }
    /// They come after the loop the way back goes to: with it they are gone again.
    fn camps(&self, engine: &mut Engine) {
        for (id, _) in self.project.things().filter(|(_, thing)| thing.is_camp()).take(MOST_CAMPS) {
            figures(id).for_each(|figure| engine.send(Command::Undecor(figure)));
        }
        field(&self.as_played()).into_iter().for_each(|command| engine.send(command));
    }
    pub(super) fn end_trial(&mut self, engine: &mut Engine) {
        self.film = None;
        self.telling = Default::default();
        if self.going == Going::Tried {
            if !self.project.sounds.is_empty() {
                engine.send(Command::Asks { what: "TankField_Quiet".into(), with: Vec::new() });
            }
            engine.send(Command::Pause);
            engine.send(Command::Seek(self.back_to));
            (self.going, self.asked_at) = (Going::Back(self.back_to), Some(Instant::now()));
        }
    }
    pub(super) fn event(&mut self, event: &Event) {
        if self.going == Going::Tried {
            self.duties.event(event);
        }
        match event {
            Event::Placed { unit } if self.going == Going::Edited => self.placed.push(*unit),
            // there is no way back: what stands is put right
            Event::Error { code: "seek", .. } if matches!(self.going, Going::Back(_)) => {
                (self.going, self.settle) = (Going::Edited, true);
            }
            Event::Refused { text } => self.refused(text),
            Event::Seeking { .. } => {
                self.alive.went_back();
                self.asked_at = Some(Instant::now());
            }
            _ => {}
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
