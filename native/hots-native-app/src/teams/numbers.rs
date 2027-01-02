//! What the matches of a player say about him: means, how the last ones differ from those before, his heroes and maps, and what the deep reports of
//! his matches have found.
use super::base::Key;
use hots_replay_card::{Card, Player};
use replay_analytics::report::{Better, Report, Unit};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Metric {
    Kda,
    Takedowns,
    Deaths,
    Dead,
    Damage,
    Siege,
    Healing,
    Taken,
    Experience,
}
impl Metric {
    pub const ALL: [Metric; 9] = [Metric::Kda, Metric::Takedowns, Metric::Deaths, Metric::Dead, Metric::Damage, Metric::Siege, Metric::Healing, Metric::Taken, Metric::Experience];
    pub fn title(self) -> &'static str {
        match self {
            Self::Kda => "КДА",
            Self::Takedowns => "Участие в убийствах",
            Self::Deaths => "Смерти",
            Self::Dead => "Время в смерти, %",
            Self::Damage => "Урон по героям в минуту",
            Self::Siege => "Осадный урон в минуту",
            Self::Healing => "Лечение в минуту",
            Self::Taken => "Принятый урон в минуту",
            Self::Experience => "Опыт в минуту",
        }
    }
    pub fn less_is_better(self) -> bool {
        matches!(self, Self::Deaths | Self::Dead)
    }
    pub fn of(self, card: &Card, player: &Player) -> Option<f64> {
        let s = &player.stats;
        let minutes = f64::from(card.seconds) / 60.0;
        let each_minute = |all: Option<i64>| all.filter(|_| minutes > 0.0).map(|all| all as f64 / minutes);
        let takedowns = s.takedowns.or_else(|| Some(s.kills? + s.assists?));
        match self {
            Self::Kda => Some(takedowns? as f64 / s.deaths?.max(1) as f64),
            Self::Takedowns => takedowns.map(|all| all as f64),
            Self::Deaths => s.deaths.map(|all| all as f64),
            Self::Dead => s.time_dead.filter(|_| card.seconds > 0).map(|all| 100.0 * all as f64 / f64::from(card.seconds)),
            Self::Damage => each_minute(s.hero_damage),
            Self::Siege => each_minute(s.siege_damage),
            // a hero without healing has none, not zero of it
            Self::Healing => each_minute(s.healing.filter(|all| *all > 0)),
            Self::Taken => each_minute(s.damage_taken.filter(|all| *all > 0)),
            Self::Experience => each_minute(s.experience),
        }
    }
    pub fn text(self, value: f64) -> String {
        match self {
            Self::Kda | Self::Deaths | Self::Takedowns => format!("{value:.1}").replace('.', ","),
            Self::Dead => format!("{value:.0} %"),
            _ => thousands(value),
        }
    }
}
pub fn thousands(value: f64) -> String {
    let digits = format!("{:.0}", value.abs());
    let mut text = String::new();
    for (k, digit) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            text.push('\u{a0}');
        }
        text.push(digit);
    }
    if value <= -0.5 { format!("−{text}") } else { text }
}
/// One match of one player.
#[derive(Clone)]
pub struct Game {
    pub key: Key,
    pub card: Arc<Card>,
    /// His place among the players of the card.
    pub at: usize,
}
impl Game {
    pub fn player(&self) -> &Player {
        &self.card.players[self.at]
    }
    pub fn won(&self) -> Option<bool> {
        self.player().won.or_else(|| self.card.winner.map(|side| side == self.player().side))
    }
    pub fn value(&self, metric: Metric) -> Option<f64> {
        metric.of(&self.card, self.player())
    }
}
pub fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, many) = values.fold((0.0, 0), |(sum, many), value| (sum + value, many + 1));
    (many > 0).then(|| sum / f64::from(many))
}
#[derive(Clone, Default)]
pub struct Sum {
    pub games: usize,
    pub wins: usize,
    /// Matches whose end is known.
    pub ended: usize,
    pub last: Option<i64>,
    pub means: HashMap<Metric, f64>,
}
impl Sum {
    pub fn of<'a>(games: impl Iterator<Item = &'a Game> + Clone) -> Self {
        Self {
            games: games.clone().count(),
            wins: games.clone().filter(|game| game.won() == Some(true)).count(),
            ended: games.clone().filter(|game| game.won().is_some()).count(),
            last: games.clone().filter_map(|game| game.card.time_utc).max(),
            means: Metric::ALL.into_iter().filter_map(|metric| Some((metric, mean(games.clone().filter_map(|game| game.value(metric)))?))).collect(),
        }
    }
    pub fn share(&self) -> Option<f64> {
        (self.ended > 0).then(|| 100.0 * self.wins as f64 / self.ended as f64)
    }
}
/// The newest first.
pub fn sort(games: &mut [Game]) {
    games.sort_by(|a, b| b.card.time_utc.cmp(&a.card.time_utc).then_with(|| a.key.cmp(&b.key)));
}
/// By hero, by map: the most played first.
pub fn split(games: &[Game], by: impl Fn(&Game) -> String) -> Vec<(String, Vec<Game>)> {
    let mut parts: HashMap<String, Vec<Game>> = HashMap::new();
    for game in games {
        parts.entry(by(game)).or_default().push(game.clone());
    }
    let mut parts: Vec<_> = parts.into_iter().collect();
    parts.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
    parts
}

// ---- the deep reports
#[derive(Clone, Debug)]
pub struct Measured {
    pub id: String,
    pub title: String,
    pub about: String,
    pub unit: Unit,
    pub value: f64,
    /// What part of the others in the match he was better than, 0..=1.
    pub among: f64,
}
#[derive(Clone, Debug)]
pub struct Mistake {
    pub title: String,
    pub detail: String,
    pub clock: String,
    pub weight: f64,
}
/// What one report says of one player.
#[derive(Clone, Debug, Default)]
pub struct Digest {
    pub measured: Vec<Measured>,
    pub mistakes: Vec<Mistake>,
}
impl Digest {
    pub fn of(report: &Report, player: &Player) -> Option<Self> {
        let unit = player.unit.as_deref();
        let is_he = |one: &&replay_analytics::report::Player| one.team == player.side + 1 && unit.map_or(one.place == player.slot, |unit| one.unit.eq_ignore_ascii_case(unit));
        let place = report.players.iter().find(is_he)?.place;
        let mut digest = Self::default();
        for metric in report.metrics.iter().filter(|metric| metric.better != Better::Neither) {
            let Some(value) = metric.players.get(usize::from(place).wrapping_sub(1)).copied().flatten() else { continue };
            let others: Vec<f64> = metric.players.iter().enumerate().filter(|(k, _)| k + 1 != usize::from(place)).filter_map(|(_, one)| *one).collect();
            if others.len() < 4 {
                continue;
            }
            let worse = |one: &f64| if (metric.better == Better::More) == (*one < value) && *one != value { 1.0 } else if *one == value { 0.5 } else { 0.0 };
            let among = others.iter().map(worse).sum::<f64>() / others.len() as f64;
            digest.measured.push(Measured { id: metric.id.clone(), title: metric.title.clone(), about: metric.about.clone(), unit: metric.unit, value, among });
        }
        for moment in report.moments.iter().filter(|moment| moment.id == "mistake" && moment.players.contains(&place)) {
            digest.mistakes.push(Mistake { title: moment.title.clone(), detail: moment.detail.clone(), clock: report.clock(moment.at), weight: moment.weight });
        }
        Some(digest)
    }
}
/// One number over several matches: its means, and in how many of them it could be told.
pub struct Over {
    pub one: Measured,
    pub matches: usize,
}
pub fn over(digests: &[&Digest]) -> Vec<Over> {
    let mut all: HashMap<&str, Vec<&Measured>> = HashMap::new();
    for one in digests.iter().flat_map(|digest| &digest.measured) {
        all.entry(&one.id).or_default().push(one);
    }
    let mut found: Vec<Over> = all
        .into_values()
        .map(|all| {
            let part = |of: fn(&Measured) -> f64| mean(all.iter().map(|one| of(one))).unwrap_or(0.0);
            Over { one: Measured { value: part(|one| one.value), among: part(|one| one.among), ..all[0].clone() }, matches: all.len() }
        })
        .collect();
    found.sort_by(|a, b| b.one.among.total_cmp(&a.one.among).then_with(|| a.one.id.cmp(&b.one.id)));
    found
}
pub fn unit_text(unit: Unit, value: f64) -> String {
    let short = |value: f64| if value.abs() >= 100.0 { thousands(value) } else { format!("{value:.1}").trim_end_matches(".0").replace('.', ",") };
    match unit {
        Unit::Count | Unit::Points => short(value),
        Unit::Percent => format!("{value:.0} %"),
        Unit::Seconds => format!("{} с", short(value)),
        Unit::Milliseconds => format!("{value:.0} мс"),
        Unit::PerMinute => format!("{} в мин", short(value)),
        Unit::Cells => format!("{} кл.", short(value)),
        Unit::Degrees => format!("{value:.0}°"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hots_replay_card::Stats;

    fn game(seconds: u32, side: u8, winner: Option<u8>, takedowns: i64, deaths: i64, damage: i64) -> Game {
        let stats = Stats { takedowns: Some(takedowns), deaths: Some(deaths), hero_damage: Some(damage), healing: Some(0), ..Default::default() };
        let player = Player { slot: 1, nick: "Lunar".into(), side, hero: "Джайна".into(), stats, ..Default::default() };
        Game { key: [0; 16], card: Arc::new(Card { seconds, winner, time_utc: Some(i64::from(seconds)), players: vec![player], ..Default::default() }), at: 0 }
    }
    #[test]
    fn means_of_matches() {
        let games = [game(600, 0, Some(0), 10, 0, 20_000), game(1200, 1, Some(0), 6, 3, 20_000), game(900, 1, None, 4, 4, 30_000)];
        let sum = Sum::of(games.iter());
        assert_eq!((sum.games, sum.wins, sum.ended, sum.last), (3, 1, 2, Some(1200)));
        assert_eq!(sum.share(), Some(50.0));
        assert_eq!(sum.means[&Metric::Kda], (10.0 + 2.0 + 1.0) / 3.0); // without a death as with one
        assert_eq!(sum.means[&Metric::Damage], (2000.0 + 1000.0 + 2000.0) / 3.0);
        assert!(!sum.means.contains_key(&Metric::Healing));
        assert_eq!(Sum::of([].iter()).share(), None);
    }
    #[test]
    fn numbers_as_they_are_read() {
        assert_eq!(thousands(1_234_567.0), "1\u{a0}234\u{a0}567");
        assert_eq!(thousands(999.6), "1\u{a0}000");
        assert_eq!(thousands(-0.2), "0");
        assert_eq!(Metric::Kda.text(3.25), "3,2");
    }
    #[test]
    fn a_report_about_one_player() {
        use replay_analytics::report as r;
        let players = (1..=10).map(|place| r::Player { place, team: if place <= 5 { 1 } else { 2 }, unit: format!("Hero{}", place % 5), ..Default::default() }).collect();
        let metric = |id: &str, better| r::Metric { id: id.into(), better, players: (1..=10).map(|k| Some(f64::from(k))).collect(), ..Default::default() };
        let mistake = r::Moment { id: "mistake".into(), players: vec![7], weight: 9.0, ..Default::default() };
        let report = Report { players, metrics: vec![metric("a", Better::More), metric("b", Better::Less), metric("c", Better::Neither)], moments: vec![mistake], ..Default::default() };
        // the same hero stands on both sides: the side decides
        let player = Player { slot: 2, side: 1, unit: Some("Hero2".into()), ..Default::default() };
        let digest = Digest::of(&report, &player).unwrap();
        assert_eq!((digest.measured.len(), digest.measured[0].value, digest.mistakes.len()), (2, 7.0, 1));
        assert!((digest.measured[0].among - 6.0 / 9.0).abs() < 1e-9 && (digest.measured[1].among - 3.0 / 9.0).abs() < 1e-9);
        let all = over(&[&digest, &digest]);
        assert_eq!((all.len(), all[0].matches, &all[0].one.id[..]), (2, 2, "a"));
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
