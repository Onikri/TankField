//! The map in a room (engine_room). Its coach has it in the editor and tries it there: his program orders the map's units about. The others get the
//! map itself, their engine opens its ground, and what is said and shown they show by themselves.
use super::{obstacle, with, Editor, Going};
use crate::engine_view::Engine;
use hots_map_project::Project;
use hots_play::play::live::Command;
use hots_room::wire::Mode;

/// What is open in the editor becomes a room as soon as it stands at its beginning.
pub fn to_a_room(engine: &mut Engine, mode: Mode) {
    engine.editor.room_wanted = Some(mode);
}
/// The coach's map has come: what makes its ground. For the coach it is the one he has.
pub fn shape_for_a_room(engine: &mut Engine, bytes: &[u8], is_coach: bool, ground: &str) -> Result<Option<crate::engine_training::Shape>, String> {
    let project = Project::unpacked(bytes).map_err(|why| format!("Карта тренера не читается. {why}"))?;
    if project.ground != ground {
        return Err("Карта тренера сделана на другой земле".to_owned());
    }
    let shape = super::shape_of(&project);
    if !is_coach {
        with(engine, |editor, _| {
            // one's own map is written down and waits on the shelf
            editor.write_now();
            *editor = Editor::default();
            (editor.guest, editor.project) = (true, project);
        });
    }
    Ok(shape)
}
/// Out of the room: the map was another one's.
pub fn no_guest(engine: &mut Engine) {
    if engine.editor.guest {
        engine.editor = Editor::default();
        engine.editor.strangers = true;
        engine.send_panels();
    }
}

impl Editor {
    /// The map stands: it is packed and the room opened. Later: it is not there yet.
    pub(super) fn open_the_room(&mut self, engine: &mut Engine) {
        let Some(mode) = self.room_wanted else { return };
        if !self.on || obstacle(engine).is_some() {
            self.room_wanted = None;
        } else if self.going == Going::Tried {
            self.trial_wanted = Some(false);
        } else if self.going == Going::Edited && self.is_off {
            self.build_wanted = true;
        } else if self.going == Going::Edited && self.stands(engine) && self.project.own.is_some() && self.lining.built_picture != super::fresh::sum_of(&super::fresh::minimap_of(&self.project)) {
            // the others make the file of the map as it is now, and theirs has to be the same as the one that is open here
            self.ground_wanted = true;
        } else if self.going == Going::Edited && self.stands(engine) {
            self.room_wanted = None;
            self.tries_in_a_room = true;
            self.trial_wanted = Some(true);
            let context = engine.context();
            let packed = self.as_played().packed().map_err(|why| why.to_string());
            if let Err(why) = packed.and_then(|land| crate::engine_room::host_on(engine, mode, Some(land), &context)) {
                (self.tries_in_a_room, self.trial_wanted) = (false, None);
                self.say(why);
            }
        }
    }
    /// Every picture of one who has come into a room on another one's map.
    pub(super) fn be_a_guest(&mut self, engine: &mut Engine) {
        let round = crate::engine_room::round(engine);
        if round != self.guest_round {
            self.guest_round = round;
            self.telling = Default::default();
        }
        let now = engine.seen().at;
        if now < crate::engine_view::FIRST || engine.stage != crate::engine_view::Stage::Running {
            return;
        }
        if !std::mem::replace(&mut self.film_shown, true) && !self.project.intro.is_empty() {
            self.show_the_film(false);
        }
        for (at, id) in crate::engine_room::happened(engine, now) {
            if let Some(rule) = self.project.rules.iter().find(|rule| rule.id == id).cloned() {
                self.show_what_it_says(&rule, at, now);
            }
        }
    }
    /// The trial begins in a room: the match goes when its coach says so.
    pub(super) fn begins_in_a_room(&mut self, engine: &mut Engine) -> bool {
        if !std::mem::take(&mut self.tries_in_a_room) {
            return false;
        }
        if !self.project.intro.is_empty() {
            self.show_the_film(false);
        }
        engine.rooms.open = true;
        true
    }
    pub(super) fn sights(&mut self, engine: &mut Engine) {
        // who makes a map sees all of it, who plays it only what his side sees
        let all = self.film.is_some() || self.on && self.going != Going::Tried;
        if std::mem::replace(&mut self.sees_all, all) != all {
            engine.send(Command::BothSights(all));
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
