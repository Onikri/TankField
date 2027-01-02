//! What a computed match tells about its play. `telemetry` goes over the match and tells a sink; `recording` is the sink the modules ask;
//! each module (A to J) is a file of its own and writes its numbers and moments into the `report`.
mod a_macro;
mod b_vision;
mod c_fights;
pub mod camps;
pub mod context;
mod d_mechanics;
mod e_space;
mod f_tempo;
mod g_mind;
mod h_verdict;
pub mod i_after;
pub mod j_buttons;
pub mod lab;
pub mod land;
pub mod lived;
pub mod holo;
pub mod model;
pub mod parquet;
pub mod patches;
pub mod picture;
pub mod prices;
pub mod recording;
pub mod report;
pub mod rounds;
pub mod source;
pub mod telemetry;

pub use context::{is_common, Context, Settings};
pub use h_verdict::{zones, Zone};
use recording::Recording;
use report::*;
use telemetry::*;

/// The sink of an analysis: what the modules need of every loop, and after the last one their judgement.
pub struct AnalyticsPipeline<'a> { pub recording: Recording<'a>, pub settings: Settings, pub modules: Vec<Module> }
impl<'a> AnalyticsPipeline<'a> {
    pub fn new(source: &'a Source) -> Self { Self { recording: Recording::new(source), settings: Settings::default(), modules: Module::ALL.to_vec() } }
    pub fn finish(self) -> (Report, Recording<'a>) {
        let rec = self.recording;
        let game = &rec.source.game;
        let mut out = Report {
            version: VERSION, map: game.map.clone(), gates: game.gates, end: rec.end(), winner: game.winner.map_or(0, |w| w + 1), settings: self.settings.told(),
            players: game.heroes.iter().map(|h| Player { place: h.place, team: h.team + 1, hero: h.name.clone(), unit: h.unit.clone(), role: rec.role(h.place).to_owned() }).collect(), ..Report::default()
        };
        {
            let c = Context::new(&rec, self.settings);
            out.objectives = c.objectives.clone();
            if !c.begins && !c.objectives.is_empty() { out.miss(Module::Macro, "Начало событий карты", "Эта карта записывает в реплей только конец своего события, поэтому время до события отсчитано от него.") }
            let has = |m: Module| self.modules.contains(&m);
            let (shots, dodges) = if has(Module::Mechanics) || has(Module::Mind) { (d_mechanics::shots(&c), d_mechanics::dodges(&c)) } else { Default::default() };
            if has(Module::Macro) { a_macro::tell(&c, &mut out) }
            if has(Module::Vision) { b_vision::tell(&c, &mut out) }
            if has(Module::Fights) { c_fights::tell(&c, &mut out) }
            if has(Module::Mechanics) { d_mechanics::tell(&c, &mut out, &shots, &dodges) }
            if has(Module::Space) { e_space::tell(&c, &mut out) }
            if has(Module::Tempo) { f_tempo::tell(&c, &mut out) }
            if has(Module::Mind) { g_mind::tell(&c, &mut out, &shots, &dodges) }
            // both ask for the fights and speak of them once more
            if has(Module::After) { i_after::tell(&c, &mut out) }
            if has(Module::Buttons) { j_buttons::tell(&c, &mut out) }
            // last: it looks for the causes among what the others found
            if has(Module::Verdict) { h_verdict::tell(&c, &mut out) }
        }
        out.moments.sort_by(|a, b| (a.at, &a.id, a.team, &a.players).cmp(&(b.at, &b.id, b.team, &b.players)));
        (out, rec)
    }
}
impl TelemetrySink for AnalyticsPipeline<'_> {
    fn on_tick_start(&mut self, tick: Tick, world: &WorldState) { self.recording.on_tick_start(tick, world) }
    fn on_command(&mut self, tick: Tick, player: PlayerId, cmd: &GameCommand) { self.recording.on_command(tick, player, cmd) }
    fn on_damage(&mut self, event: &DamageEvent) { self.recording.on_damage(event) }
    fn on_heal(&mut self, event: &HealEvent) { self.recording.on_heal(event) }
    fn on_cc_applied(&mut self, event: &CrowdControlEvent) { self.recording.on_cc_applied(event) }
    fn on_xp_orb_expired(&mut self, event: &XpExpiredEvent) { self.recording.on_xp_orb_expired(event) }
    fn on_talent_effect(&mut self, event: &TalentAttributionEvent) { self.recording.on_talent_effect(event) }
    fn on_tick_end(&mut self, tick: Tick, world: &WorldState) { self.recording.on_tick_end(tick, world) }
}
/// The report of a computed match.
pub fn analyze(source: &Source) -> source::Result<Report> {
    let mut pipeline = AnalyticsPipeline::new(source);
    drive(source, &mut pipeline, None)?;
    Ok(pipeline.finish().0)
}

/// What a client keeps of a match: TO.report.json, TO.picture.json and TO.holo.json; the report last, so where there is one, all is there.
pub fn keep(source: &Source, to: &std::path::Path) -> source::Result<()> {
    let mut pipeline = AnalyticsPipeline::new(source);
    drive(source, &mut pipeline, None)?;
    let (report, rec) = pipeline.finish();
    let picture = picture::picture(&rec, &report);
    let put = |end: &str, what: Vec<u8>| {
        let named = |end: &str| { let mut p = to.as_os_str().to_owned(); p.push(end); std::path::PathBuf::from(p) };
        std::fs::write(named(".new"), what).and_then(|_| std::fs::rename(named(".new"), named(end))).map_err(|e| format!("{}: {e}", to.display()))
    };
    let holo = holo::holo(&rec, Settings::default());
    put(".holo.json", serde_json::to_vec(&holo).map_err(|e| e.to_string())?)?;
    put(".picture.json", serde_json::to_vec(&picture).map_err(|e| e.to_string())?)?;
    put(".report.json", serde_json::to_vec(&report).map_err(|e| e.to_string())?)
}

/// The series of every loop and all events as two tables: NAME.heroes.parquet and NAME.events.parquet.
pub fn export(rec: &Recording, report: &Report, to: &std::path::Path) -> std::io::Result<()> {
    use parquet::Column::*;
    let rows = || rec.heroes.iter().enumerate().flat_map(|(k, all)| all.iter().enumerate().map(move |(p, h)| (rec.first + k as Tick, p as i32 + 1, h))).filter(|r| r.2.here);
    let float = |f: &dyn Fn(&HeroState) -> f32| Float(rows().map(|r| f(r.2)).collect());
    parquet::write(&to.with_extension("heroes.parquet"), &[
        ("loop", Int(rows().map(|r| r.0 as i32).collect())), ("place", Int(rows().map(|r| r.1).collect())), ("x", float(&|h| h.at[0])), ("y", float(&|h| h.at[1])), ("vx", float(&|h| h.v[0])), ("vy", float(&|h| h.v[1])),
        ("life", float(&|h| h.life)), ("life_max", float(&|h| h.life_max)), ("shield", float(&|h| h.shield)), ("energy", float(&|h| h.energy)), ("speed", float(&|h| h.arms.speed)),
        ("level", Int(rows().map(|r| r.2.level as i32).collect())), ("alive", Int(rows().map(|r| r.2.alive as i32).collect())), ("seen", Int(rows().map(|r| r.2.seen as i32).collect())),
    ])?;
    let mut events: Vec<(u32, u32, &str, i32, i32, f32, f32, f32, String)> = Vec::new();
    let effect = |e: u32| rec.effects.get(e as usize).cloned().unwrap_or_default();
    events.extend(rec.damage.iter().map(|d| (d.tick, d.tick, "damage", d.player as i32, d.victim_player as i32 + if d.hero || d.victim_player > 10 { 0 } else { 20 }, d.amount + d.absorbed, d.place[0], d.place[1], effect(d.effect))));
    events.extend(rec.heals.iter().map(|d| (d.tick, d.tick, "heal", d.player as i32, d.target_player as i32 + if d.hero || d.target_player > 10 { 0 } else { 20 }, d.amount, d.place[0], d.place[1], effect(d.effect))));
    events.extend(rec.control.iter().map(|d| { let at = rec.hero(d.target, d.start).at; (d.start, d.end, "control", d.source as i32, d.target as i32, (d.end - d.start) as f32 / SECOND as f32, at[0], at[1], d.behavior.clone()) }));
    events.extend(rec.uses.iter().map(|d| { let at = rec.hero(d.player, d.at).at; (d.at, d.at, "ability", d.player as i32, 0, 1.0, at[0], at[1], rec.ability(d).ability.clone()) }));
    events.extend(rec.lost.iter().map(|d| (d.tick, d.tick, "globe_lost", 11 + d.team as i32, 0, 1.0, d.place[0], d.place[1], String::new())));
    events.extend(rec.deaths().map(|d| (d.0, d.0, "death", d.2.first().copied().unwrap_or(0) as i32, d.1 as i32, 1.0, d.3[0], d.3[1], String::new())));
    events.extend(report.moments.iter().map(|m| (m.at, m.until, "moment", m.players.first().copied().unwrap_or(0) as i32, 10 + m.team as i32, m.weight as f32, m.place.map_or(0.0, |p| p[0]), m.place.map_or(0.0, |p| p[1]), m.id.clone())));
    events.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(b.2)).then(a.3.cmp(&b.3)));
    parquet::write(&to.with_extension("events.parquet"), &[
        ("loop", Int(events.iter().map(|e| e.0 as i32).collect())), ("until", Int(events.iter().map(|e| e.1 as i32).collect())), ("kind", Text(events.iter().map(|e| e.2.to_owned()).collect())), ("player", Int(events.iter().map(|e| e.3).collect())),
        ("other", Int(events.iter().map(|e| e.4).collect())), ("value", Float(events.iter().map(|e| e.5).collect())), ("x", Float(events.iter().map(|e| e.6).collect())), ("y", Float(events.iter().map(|e| e.7).collect())), ("name", Text(events.iter().map(|e| e.8.clone()).collect())),
    ])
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
