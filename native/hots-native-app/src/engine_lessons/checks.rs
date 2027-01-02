//! What a scenario still needs before it can be played, each with the place where it is put right; and what is allowed but is hardly meant.
use super::plan::Act;
use super::scenario::{Does, Goal, Scenario, Step, When};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    /// The name in the window itself.
    Title,
    Heroes,
    /// The plan, and its node if it is one.
    Plan(Option<u32>),
    Mission(usize),
    Goals,
    Steps,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Gap {
    pub words: String,
    pub at: Where,
    /// It can be played without it.
    pub may: bool,
}
/// `there`: the heroes that stand on the field now, with their names.
pub fn of(draft: &Scenario, there: &[(u8, String)]) -> Vec<Gap> {
    let mut all = Vec::new();
    let mut needs = |words: &str, at: Where| all.push(Gap { words: words.to_owned(), at, may: false });
    if there.is_empty() {
        needs("Поставьте на поле героев", Where::Heroes);
    } else if !there.iter().any(|one| one.0 == draft.you) {
        needs("Выберите, за кого играет игрок", Where::Heroes);
    }
    if draft.goals.is_empty() && draft.missions.is_empty() && draft.plan.is_empty() {
        needs("Задайте, что должен сделать игрок: возьмите заготовку плана", Where::Plan(None));
    }
    let mut seen = Vec::new();
    for node in &draft.plan.nodes {
        let step = match &node.what {
            Act::Do { does } => Step { when: When::Time { seconds: 0.0 }, does: does.clone() },
            Act::Wait { when } => Step { when: when.clone(), does: Does::Waves { on: true } },
            Act::Task { goals, .. } => {
                // that there is no time for them is told by the plan
                let goals: Vec<Goal> = goals.iter().filter(|goal| !goal.is_a_limit()).cloned().collect();
                if let Some(why) = draft.part_lacks(&goals, 0, &[]) {
                    needs(why, Where::Plan(Some(node.id)));
                    seen.push(node.id);
                }
                continue;
            }
            _ => continue,
        };
        if let Some(why) = draft.part_lacks(&[], 0, &[step]) {
            needs(why, Where::Plan(Some(node.id)));
            seen.push(node.id);
        }
    }
    if let Some((id, why)) = draft.plan.lacks().filter(|one| !seen.contains(&one.0)) {
        needs(why, Where::Plan((id > 0).then_some(id)));
    }
    for (k, one) in draft.missions.iter().enumerate() {
        let alone = Scenario { missions: vec![one.clone()], you: draft.you, ..Scenario::default() };
        if let Some(why) = alone.lacks_to_play() {
            needs(why, Where::Mission(k));
        }
    }
    for (k, step) in draft.steps.iter().enumerate() {
        if let Some(why) = draft.part_lacks(&[], 0, std::slice::from_ref(step)) {
            needs(&format!("{why} (событие {})", k + 1), Where::Steps);
        }
    }
    if let Some(why) = draft.part_lacks(&draft.goals, draft.seconds, &[]) {
        needs(why, Where::Goals);
    }
    // nothing above has found it, but it cannot be played
    if let Some(why) = draft.lacks_to_play().filter(|_| all.is_empty()) {
        all.push(Gap { words: why.to_owned(), at: if draft.plan.is_empty() { Where::Goals } else { Where::Plan(None) }, may: false });
    }
    if draft.title.trim().is_empty() {
        all.push(Gap { words: "Назовите сценарий, чтобы сохранить его".to_owned(), at: Where::Title, may: false });
    }
    for (player, name) in there.iter().filter(|one| one.0 != draft.you && (one.0 <= 5) != (draft.you <= 5)) {
        if !is_led(draft, *player) {
            all.push(Gap { words: format!("{name} ничего не делает: добавьте в план «Повадка героя» или отдайте его ИИ"), at: Where::Heroes, may: true });
        }
    }
    all
}
/// Somebody or something tells this hero what to do.
fn is_led(draft: &Scenario, player: u8) -> bool {
    draft.leaders.iter().any(|led| led.player == player) || is_told(draft, player)
}
/// The plan or an event does.
pub fn is_told(draft: &Scenario, player: u8) -> bool {
    let steps = draft.missions.iter().flat_map(|one| &one.steps).chain(&draft.steps).map(|step| &step.does);
    draft.plan.does().chain(steps).any(|does| leads(does, player))
}
fn leads(does: &Does, player: u8) -> bool {
    matches!(does, Does::Behave { player: one, .. } | Does::Ai { player: one, on: true, .. } | Does::Hunt { player: one, .. } | Does::Go { player: one, .. } if *one == player)
}

#[cfg(test)]
mod tests {
    use super::super::habit::{Habit, Moves};
    use super::*;
    fn there() -> Vec<(u8, String)> {
        vec![(1, "Рейнор".to_owned()), (6, "Стежок".to_owned())]
    }
    #[test]
    fn the_ready_one_lacks_nothing() {
        assert_eq!(of(&super::super::trainings::blank(), &there()), []);
    }
    #[test]
    fn what_is_wrong_is_found_where_it_is() {
        let mut draft = super::super::trainings::blank();
        let node = draft.plan.nodes.iter_mut().find(|node| matches!(node.what, Act::Do { .. })).unwrap();
        let id = node.id;
        node.what = Act::Do { does: Does::Behave { player: 6, habit: Habit { moves: Moves::Wander { zone: [0.0; 3] }, ..Habit::default() } } };
        let all = of(&draft, &there());
        assert!(all.len() == 1 && all[0].at == Where::Plan(Some(id)) && !all[0].may, "{all:?}");
        assert_eq!(of(&draft, &[]).first().map(|gap| gap.at), Some(Where::Heroes));
        draft.title.clear();
        assert!(of(&draft, &there()).iter().any(|gap| gap.at == Where::Title));
    }
    /// It is silent only when the scenario itself has nothing to say.
    #[test]
    fn it_says_what_the_scenario_says() {
        let empty = Scenario { title: "x".to_owned(), you: 1, ..Scenario::default() };
        let long = Scenario { goals: vec![Goal::Survive], ..empty.clone() };
        for draft in [empty, long] {
            assert!(draft.lacks().is_some() && of(&draft, &there()).iter().any(|gap| !gap.may), "{draft:?}");
        }
    }
    #[test]
    fn an_idle_enemy_is_only_told() {
        let draft = Scenario { title: "x".to_owned(), you: 1, goals: vec![Goal::Kill { player: 6 }], ..Scenario::default() };
        let all = of(&draft, &there());
        assert!(draft.lacks().is_none() && all.len() == 1 && all[0].may, "{all:?}");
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
