//! The window of the key F9: how much damage and healing a group of heroes does and takes, by heroes, abilities and targets.
//!
//! All ten heroes are counted from the start to the end of a measure. Who is shown is only a choice, so a hero who joins the group later brings
//! everything he has done since the start. In a replay the group follows the heroes chosen in the picture (moment.rs); in the sandbox, where the
//! left button leads, Shift and the left button put a hero in or take him out.
use super::{egui, moment, ring_at, Color32, Engine, Layer, Place, Shape, View};
use crate::{engine_ui, game_ui_catalog, hero_catalog, theme::Palette, ui::kit, NativeApp};
use egui::{Align, Align2, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use egui_phosphor::regular as icons;
use hots_play::play::{combat, live::Command};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod reasons;

const DAMAGE: usize = 0;
const HEALING: usize = 1;
const TAKEN: usize = 2;
const LOOPS: f32 = 16.0;
const GLOBE: &str = "Assets/Textures/storm_ui_icon_talent_regenerationmaster.dds";
const MINION: &str = "Assets/Textures/storm_ui_temp_icon_controlminion.dds";
const WIDTH: f32 = 440.0;

/// The name of an effect in Russian and its icon in the game's files.
fn of_effect(id: &str, hero: &str) -> (&'static str, Option<&'static str>) {
    if id.contains("RegenGlobe") {
        return ("Сфера регенерации", Some(GLOBE));
    }
    if let Some(known) = game_ui_catalog::of_effect(id, hero) {
        return known;
    }
    // a hero or an effect that is newer than the table: by the longest beginning of its name that is a button
    let mut stem = id;
    while stem.len() >= 4 {
        for key in [stem.to_owned(), format!("{hero}{stem}")] {
            let found = game_ui_catalog::button(&key).map(|one| (one.name.as_str(), one.icon_source.as_deref())).or_else(|| game_ui_catalog::talent(&key).map(|one| (one.name.as_str(), one.icon_source.as_deref())));
            if let Some(found) = found.filter(|found| found.0.chars().any(|c| ('А'..='я').contains(&c))) {
                return found;
            }
        }
        let Some((end, _)) = stem.char_indices().rev().find(|(_, c)| c.is_ascii_uppercase()) else { break };
        stem = &stem[..end];
    }
    if id.contains("Weapon") {
        ("Автоатака", Some("Assets/Textures/storm_ui_icon_talent_autoattack_base.dds"))
    } else {
        ("Прочее", None)
    }
}

/// What one ability did.
#[derive(Clone, Default)]
struct Line {
    sum: f32,
    most: f32,
    count: u32,
    icon: Option<&'static str>,
    /// What struck, where it was no hero (reasons.rs).
    giver: u8,
    effects: BTreeSet<String>,
    /// By who took it (reasons.rs: a hero or a sort of units).
    targets: BTreeMap<u8, reasons::Target>,
}
impl Line {
    fn join(&mut self, other: &Line) {
        self.sum += other.sum;
        self.most = self.most.max(other.most);
        self.count += other.count;
        self.icon = self.icon.or(other.icon);
        self.giver = self.giver.max(other.giver);
        self.effects.extend(other.effects.iter().cloned());
        for (side, target) in &other.targets {
            self.targets.entry(*side).or_default().join(target);
        }
    }
}
/// What one hero did and took.
#[derive(Clone, Default)]
struct Score {
    sums: [f32; 3],
    absorbed: f32,
    /// By whose ability it is (0: nobody's of the ten) and its name.
    lines: [BTreeMap<(u8, &'static str), Line>; 3],
    /// By who was on the other side of it (reasons.rs: a hero or a sort of units).
    others: [BTreeMap<u8, f32>; 3],
    seconds: Vec<[f32; 3]>,
}
impl Score {
    fn count(&mut self, what: usize, second: usize, (whose, other, to): (u8, u8, u8), name: &'static str, icon: Option<&'static str>, hit: &combat::Hit, hero: &str) {
        self.sums[what] += hit.amount;
        let line = self.lines[what].entry((whose, name)).or_default();
        line.sum += hit.amount;
        line.most = line.most.max(hit.amount);
        line.count += 1;
        line.icon = line.icon.or(icon);
        line.giver = other;
        if line.effects.len() < 24 && !line.effects.contains(&hit.effect) {
            line.effects.insert(hit.effect.clone());
        }
        line.targets.entry(to).or_default().add(hit, hero);
        *self.others[what].entry(other).or_default() += hit.amount;
        if second < 4 * 3600 {
            if self.seconds.len() <= second {
                self.seconds.resize(second + 1, [0.0; 3]);
            }
            self.seconds[second][what] += hit.amount;
        }
    }
}
/// Everything one measure has counted: by player, of everything and of what is between him and heroes, units, buildings only (reasons::SCOPES).
#[derive(Clone, Default)]
struct Measure {
    start: u32,
    end: u32,
    scores: [[Score; 11]; 4],
}
impl Measure {
    fn seconds(&self) -> f32 {
        self.end.saturating_sub(self.start) as f32 / LOOPS
    }
    fn count(&mut self, hit: &combat::Hit, bodies: &HashMap<u32, u8>, names: &mut HashMap<(String, u8), (&'static str, Option<&'static str>)>, heroes: &[String; 11]) {
        let from = if (1..=10).contains(&hit.player) { hit.player } else { bodies.get(&hit.source).copied().unwrap_or(0) };
        let to = bodies.get(&hit.victim).copied().unwrap_or(0);
        if from == 0 && to == 0 {
            return;
        }
        let (giver, taker) = (reasons::side_of(from, hit.by), reasons::side_of(to, hit.of));
        let (name, icon) = if from == 0 && !hit.heal {
            (reasons::label(giver), Some(MINION).filter(|_| giver == reasons::MINIONS))
        } else {
            *names.entry((hit.effect.clone(), from)).or_insert_with(|| of_effect(&hit.effect, &heroes[usize::from(from)]))
        };
        let hero = &heroes[usize::from(from)];
        let second = (hit.tick.saturating_sub(self.start) as f32 / LOOPS) as usize;
        for (scope, scores) in self.scores.iter_mut().enumerate() {
            if from != 0 && (scope == 0 || scope == reasons::scope_of(taker)) {
                scores[usize::from(from)].count(if hit.heal { HEALING } else { DAMAGE }, second, (from, taker, taker), name, icon, hit, hero);
            }
            if to != 0 && !hit.heal && (scope == 0 || scope == reasons::scope_of(giver)) {
                scores[usize::from(to)].count(TAKEN, second, (from, giver, to), name, icon, hit, hero);
                scores[usize::from(to)].absorbed += hit.absorbed;
            }
        }
    }
    fn sum(&self, scope: usize, group: u16, what: usize) -> f32 {
        players(group).map(|player| self.scores[scope][player].sums[what]).sum()
    }
}
fn players(bits: u16) -> impl Iterator<Item = usize> {
    (1..=10usize).filter(move |player| bits >> player & 1 == 1)
}

/// A series of blows at one dummy.
#[derive(Default, Clone)]
struct Series {
    start: u32,
    end: u32,
    damage: f32,
    healing: f32,
}
impl Series {
    fn seconds(&self) -> f32 {
        self.end.saturating_sub(self.start) as f32 / LOOPS
    }
}

pub(super) struct Meter {
    open: bool,
    running: bool,
    /// Who is shown, a bit for each player, and the one of them whose abilities alone are.
    group: u16,
    /// Nobody has been chosen yet and all are shown: the first choice begins a group of its own.
    everybody: bool,
    alone: Option<u8>,
    /// What was chosen in the picture of the replay a picture ago.
    chosen: u16,
    what: usize,
    /// Who the other side is: reasons::SCOPES.
    scope: usize,
    /// The abilities whose targets are shown.
    unfolded: BTreeSet<(usize, u8, &'static str)>,
    now: Measure,
    before: Option<Measure>,
    /// The seeking of the replay ended the measure; the next one begins when it is over.
    cut: bool,
    waits: bool,
    last: u32,
    heroes: [String; 11],
    bodies: HashMap<u32, u8>,
    names: HashMap<(String, u8), (&'static str, Option<&'static str>)>,
    shown_icons: usize,
    shown_rows: Vec<(u8, &'static str, f32, bool)>,
    dummies: BTreeMap<u32, Series>,
    owner: u8,
    armor: i32,
    hp: i32,
    reset: u32,
    pub request: bool,
}
impl Default for Meter {
    fn default() -> Self {
        Self {
            open: false, running: false, group: 0, everybody: false, alone: None, chosen: 0, what: DAMAGE, scope: 1, unfolded: BTreeSet::new(), now: Measure::default(), before: None, cut: false, waits: false, last: 0, heroes: Default::default(),
            bodies: HashMap::new(), names: HashMap::new(), shown_icons: 0, shown_rows: Vec::new(), dummies: BTreeMap::new(), owner: 0, armor: 0, hp: 5000, reset: 5, request: false,
        }
    }
}
impl Meter {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "open": self.open, "running": self.running, "waits": self.waits, "everybody": self.everybody, "seconds": self.now.seconds(), "group": players(self.group).collect::<Vec<_>>(), "alone": self.alone, "what": self.what, "only_heroes": self.scope == 1,
            "sums": (1..=10usize).map(|player| self.now.scores[0][player].sums).collect::<Vec<_>>(), "icons": self.shown_icons,
            "rows": self.shown_rows.iter().map(|(player, name, sum, icon)| serde_json::json!([player, name, sum, icon])).collect::<Vec<_>>(),
            "scope": self.scope, "parted": hots_play::play::why::PARTED.load(std::sync::atomic::Ordering::Relaxed),
            "unfolded": self.unfolded.iter().flat_map(|(what, whose, name)| {
                let group = self.alone.map_or(self.group, |player| 1 << player);
                players(group).filter_map(move |player| self.now.scores[self.scope][player].lines[*what].get(&(*whose, *name)).map(|line| serde_json::json!([player, whose, name, reasons::report(line, &self.heroes, *whose)])))
            }).collect::<Vec<_>>(),
            "unnamed": self.names.iter().filter(|(_, name)| name.0 == "Прочее").map(|(key, _)| key.0.clone()).collect::<Vec<_>>(),
            "dummies": self.dummies.iter().map(|(tag, one)| (*tag, one.damage, one.healing)).collect::<Vec<_>>(),
        })
    }
}
/// The group is this one now; the picture of a replay shows the same heroes chosen.
fn choose(engine: &mut Engine, m: &mut Meter, group: u16) {
    m.group = group;
    m.everybody = false;
    m.alone = m.alone.filter(|player| group >> player & 1 == 1);
    if moment::is_on(engine) {
        engine.ar.moment.chosen = group;
        m.chosen = group;
    }
}
/// Whom the measure is about before anybody has been chosen; none: about everybody.
fn first(engine: &Engine) -> Option<u16> {
    let led = || {
        let tag = engine.tactics.unit?.0;
        engine.seen().units.iter().find(|unit| unit.tag == tag && (1..=10).contains(&unit.player)).map(|unit| 1u16 << unit.player)
    };
    if moment::is_on(engine) {
        Some(engine.ar.moment.chosen).filter(|chosen| *chosen != 0)
    } else {
        led().or_else(|| engine_ui::hero_of_player(engine, 1).map(|_| 2))
    }
}

/// Counts what came since the last picture, and writes over the dummies. True: the press was for the group.
pub(super) fn in_the_picture(ui: &mut egui::Ui, response: &egui::Response, engine: &mut Engine, v: &View) -> bool {
    let ctx = ui.ctx().clone();
    let mut m = std::mem::take(&mut engine.ar.meter);
    let pressed = !ctx.wants_keyboard_input() && ctx.input(|input| input.events.iter().any(|event| matches!(event, egui::Event::Key { key: egui::Key::F9, pressed: true, repeat: false, modifiers, .. } if modifiers.is_none())));
    let mut toggle = std::mem::take(&mut m.request) || pressed;
    let seen = engine.seen();
    let tick = seen.at;
    let back = tick < m.last || engine.seeking.is_some();
    m.last = tick;
    if back {
        m.cut |= m.running;
        m.running = false;
        m.dummies.clear();
    }
    if toggle && m.group == 0 {
        match first(engine) {
            Some(group) => choose(engine, &mut m, group),
            None => (m.group, m.everybody) = (0x7fe, true),
        }
    }
    if engine.seeking.is_some() {
        if std::mem::take(&mut toggle) {
            m.open = true;
            m.waits ^= true;
        }
    } else {
        toggle |= std::mem::take(&mut m.waits);
    }
    let dummies: Vec<_> = seen.units.iter().filter(|unit| unit.alive && seen.kinds.get(&unit.kind).is_some_and(|kind| kind == "TargetHeroDummy")).collect();

    // the heroes chosen in the picture of a replay are the group
    if moment::is_on(engine) {
        let chosen = engine.ar.moment.chosen;
        if m.open && chosen != m.chosen {
            let more = ui.input(|input| input.modifiers.shift || input.modifiers.command);
            if more && !m.everybody {
                let group = m.group ^ (m.chosen ^ chosen);
                choose(engine, &mut m, group);
            } else if chosen != 0 {
                choose(engine, &mut m, chosen);
            }
        }
        m.chosen = engine.ar.moment.chosen;
    }
    let mut taken = false;
    let aims = engine.tactics.aiming.is_some() || engine.tactics.placing.is_some() || engine.tactics.drawing.is_some();
    if m.open && engine.sandbox && !aims && !engine.tactics.walk.leads && response.hovered() && ui.input(|input| input.modifiers.shift && input.pointer.primary_pressed()) {
        if let Some(player) = response.hover_pos().and_then(|at| moment::hero_at(engine, v, at)) {
            let group = if m.everybody { 0 } else { m.group } ^ 1 << player;
            choose(engine, &mut m, group);
            taken = true;
        }
    }

    let hits = combat::meter(m.running || !dummies.is_empty());
    if m.running {
        for player in 1..=10u8 {
            let Some(tag) = engine_ui::hero_of_player(engine, player) else { continue };
            m.bodies.insert(tag, player);
            if let Some(other) = seen.heroes.get(usize::from(player)).filter(|tag| **tag != 0) {
                m.bodies.insert(*other, player);
            }
            let kind = seen.units.iter().find(|unit| unit.tag == tag).and_then(|unit| seen.kinds.get(&unit.kind));
            if let Some(hero) = engine.tactics.hero_of(kind).filter(|hero| **hero != m.heroes[usize::from(player)]) {
                m.heroes[usize::from(player)] = hero.clone();
            }
        }
    }
    let owner = players(m.group).next().unwrap_or(0) as u8;
    if m.owner != owner {
        m.dummies.clear();
        m.owner = owner;
    }
    m.dummies.retain(|tag, _| dummies.iter().any(|unit| unit.tag == *tag));
    if !back {
        for hit in &hits {
            if m.running && hit.tick >= m.now.start {
                let Meter { now, bodies, names, heroes, .. } = &mut m;
                now.count(hit, bodies, names, heroes);
            }
            let ours = m.group >> hit.player.min(15) & 1 == 1 && (1..=10).contains(&hit.player);
            if ours && dummies.iter().any(|unit| unit.tag == hit.victim) {
                let pause = m.reset * LOOPS as u32;
                let one = m.dummies.entry(hit.victim).or_default();
                if one.end == 0 || hit.tick.saturating_sub(one.end) > pause {
                    *one = Series { start: hit.tick, ..Series::default() };
                }
                one.end = hit.tick;
                *(if hit.heal { &mut one.healing } else { &mut one.damage }) += hit.amount;
            }
        }
    }
    if m.running {
        m.now.end = tick;
    }
    for unit in &dummies {
        over_a_dummy(ui, &m, v, unit.tag, unit.at);
    }
    if toggle {
        m.open = true;
        if m.running {
            m.running = false;
        } else {
            if m.now.seconds() > 1.0 {
                m.before = Some(std::mem::take(&mut m.now));
            }
            m.now = Measure { start: tick, end: tick, ..Measure::default() };
            m.bodies.clear();
            m.names.clear();
            m.dummies.clear();
            m.cut = false;
            m.running = true;
            drop(combat::meter(true));
        }
    }
    engine.ar.meter = m;
    taken
}
/// Rings under the heroes of the group, where the selection of the replay does not draw them already.
pub(super) fn rings(engine: &Engine, layer: &mut Layer) {
    let m = &engine.ar.meter;
    if !m.open || m.everybody {
        return;
    }
    let drawn = if moment::is_on(engine) { engine.ar.moment.chosen } else { 0 };
    for player in players(m.group & !drawn) {
        if let Some(tag) = engine_ui::hero_of_player(engine, player as u8).filter(|tag| engine.seen().units.iter().any(|unit| unit.tag == *tag && unit.alive)) {
            layer.shapes.push(Shape::new(ring_at(Place::unit(tag, 0.0), 1.35), [0.45, 1.0, 0.55, 1.0]).width(0.10).glow(1.1));
        }
    }
}
fn over_a_dummy(ui: &egui::Ui, m: &Meter, v: &View, tag: u32, at: [f32; 2]) {
    let Some(mut pos) = v.at(at) else { return };
    pos.y -= if v.pose.view().pitch > 1.56 { 30. } else { (v.whole.height() * 0.27).clamp(78., 178.) };
    if !v.shown.contains(pos) {
        return;
    }
    let mut text = "Манекен".to_owned();
    if let Some(one) = m.dummies.get(&tag).filter(|one| one.end != 0) {
        let seconds = one.seconds().max(1.);
        text = format!("{} урона  ·  {}/с  ·  {} с", number(one.damage), number(one.damage / seconds), tenth(one.seconds()));
        if one.healing > 0. {
            text += &format!("\n{} лечения  ·  {}/с", number(one.healing), number(one.healing / seconds));
        }
        if m.armor != 0 || m.hp != 5000 {
            text += &format!("\nОсталось бы здоровья: {}", number((m.hp as f32 - one.damage * (1. - m.armor as f32 / 100.) + one.healing).clamp(0., m.hp as f32)));
        }
    }
    let painter = ui.painter().with_clip_rect(v.shown);
    let galley = painter.layout_no_wrap(text, FontId::proportional(13.), Color32::WHITE);
    let rect = Rect::from_center_size(pos, galley.size());
    painter.rect_filled(rect.expand2(Vec2::new(7., 4.)), 5., Color32::from_black_alpha(212));
    painter.galley(rect.min, galley, Color32::WHITE);
}

/// 12 345.
fn number(value: f32) -> String {
    let digits = format!("{:.0}", value.max(0.0));
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}
fn tenth(value: f32) -> String {
    format!("{value:.1}").replace('.', ",")
}
fn clock(seconds: f32) -> String {
    format!("{}:{:02}", seconds as u32 / 60, seconds as u32 % 60)
}
fn color_of(what: usize) -> Color32 {
    [Color32::from_rgb(240, 120, 72), Color32::from_rgb(70, 196, 128), Color32::from_rgb(128, 140, 246)][what]
}
fn side(p: &Palette, player: u8) -> Color32 {
    match player {
        1..=5 => p.team_blue,
        6..=10 => p.team_red,
        _ => p.text_tertiary,
    }
}

struct Face {
    player: u8,
    name: String,
    nick: Option<String>,
    picture: Option<egui::TextureId>,
}
/// A round face with a ring of its side; without a picture the first letter.
fn face(painter: &egui::Painter, at: Pos2, radius: f32, one: &Face, ring: Color32, shown: f32) {
    painter.circle_filled(at, radius, kit::mix(ring, Color32::BLACK, 0.65).gamma_multiply(shown));
    if let Some(texture) = one.picture {
        painter.add(egui::epaint::RectShape::filled(Rect::from_center_size(at, Vec2::splat(radius * 2.0)), egui::CornerRadius::same(radius.min(255.0) as u8), Color32::WHITE.gamma_multiply(shown)).with_texture(texture, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
    } else {
        painter.text(at, Align2::CENTER_CENTER, one.name.chars().take(1).collect::<String>(), FontId::proportional(radius), Color32::WHITE.gamma_multiply(shown));
    }
    painter.circle_stroke(at, radius, Stroke::new(2.0_f32, ring.gamma_multiply(shown)));
}
/// How far something that came just now has come, 0 to 1.
fn birth(ctx: &egui::Context, id: egui::Id) -> f32 {
    let now = ctx.input(|input| input.time);
    let born = ctx.data_mut(|data| *data.get_temp_mut_or_insert_with(id.with("born"), || now));
    let shown = ((now - born) / 0.22).clamp(0.0, 1.0) as f32;
    if shown < 1.0 {
        ctx.request_repaint();
    }
    shown * (2.0 - shown)
}

/// A row with a bar that grows, at its place among the others.
struct Row<'a> {
    id: egui::Id,
    title: &'a str,
    under: String,
    value: String,
    rate: String,
    /// Of the largest row, and of the whole.
    length: f32,
    share: f32,
    color: Color32,
    /// How far what is below the row is unfolded; `None`: there is nothing below it.
    open: Option<f32>,
}
fn row(ui: &mut egui::Ui, place: Rect, row: &Row, clickable: bool, picture: impl FnOnce(&egui::Painter, Rect, f32)) -> egui::Response {
    let p = kit::pal(ui);
    let shown = birth(ui.ctx(), row.id);
    let response = ui.interact(place, row.id.with("row"), if clickable { Sense::click() } else { Sense::hover() });
    let painter = ui.painter().clone();
    let hovered = ui.ctx().animate_bool_with_time(row.id.with("over"), response.hovered(), 0.12);
    painter.rect_filled(place.shrink2(Vec2::new(0.0, 1.0)), 7.0, p.control_hover.gamma_multiply(hovered * 0.8));
    let side = place.height() - 10.0;
    let pic = Rect::from_min_size(place.min + Vec2::splat(5.0), Vec2::splat(side));
    picture(&painter, pic, shown);
    let left = pic.right() + 10.0;
    let right = place.right() - if row.open.is_some() { 24.0 } else { 8.0 };
    let length = ui.ctx().animate_value_with_time(row.id.with("length"), row.length.clamp(0.0, 1.0), 0.28);
    let track = Rect::from_min_max(Pos2::new(left, place.bottom() - 8.0), Pos2::new(right, place.bottom() - 4.0));
    painter.rect_filled(track, 2.0, p.control_hover.gamma_multiply(shown));
    let full = Rect::from_min_size(track.min, Vec2::new((track.width() * length * shown).max(2.0), track.height()));
    painter.rect_filled(full, 2.0, row.color.gamma_multiply(shown));
    if let Some(open) = row.open {
        let turn = egui::emath::Rot2::from_angle(open * std::f32::consts::FRAC_PI_2);
        let corners = [Vec2::new(-2.5, -4.5), Vec2::new(2.0, 0.0), Vec2::new(-2.5, 4.5)].map(|corner| Pos2::new(place.right() - 10.0, place.center().y) + turn * corner);
        painter.add(egui::Shape::line(corners.to_vec(), Stroke::new(1.6_f32, kit::mix(p.text_tertiary, p.text, hovered.max(open)).gamma_multiply(shown))));
    }
    let text = |color: Color32| color.gamma_multiply(shown);
    let value = painter.layout_no_wrap(row.value.clone(), FontId::new(14.0, crate::theme::semibold()), text(p.text));
    let middle = place.top() + 12.0;
    painter.galley(Pos2::new(right - value.size().x, middle - value.size().y / 2.0), value.clone(), p.text);
    let share = painter.layout_no_wrap(format!("{}  ·  {:.0} %", row.rate, row.share * 100.0), FontId::proportional(11.5), text(p.text_secondary));
    painter.galley(Pos2::new(right - share.size().x, middle + 16.0 - share.size().y / 2.0), share.clone(), p.text_secondary);
    kit::line(&painter, Pos2::new(left, middle), row.title, FontId::new(13.5, crate::theme::semibold()), text(p.text), right - left - value.size().x - 10.0);
    kit::line(&painter, Pos2::new(left, middle + 16.0), &row.under, FontId::proportional(11.5), text(p.text_tertiary), right - left - share.size().x - 10.0);
    response
}

/// The window. Its icons and faces come from the installed game.
pub fn window(ctx: &egui::Context, app: &mut NativeApp) {
    if !app.engine.as_ref().is_some_and(|engine| engine.ar.meter.open && engine.stage == crate::engine_view::Stage::Running) {
        return;
    }
    let faces: Vec<Face> = (1..=10u8)
        .filter_map(|player| {
            let hero = engine_ui::hero(app, u32::from(player))?;
            let known = hero_catalog::hero(hero_catalog::index_by_id(&hero.id)).filter(|_| hero_catalog::index_by_id(&hero.id) != 0);
            let name = known.map_or(hero.name.clone(), |known| known.name.clone());
            Some(Face { player, name, nick: engine_ui::nick(app, u32::from(player)).filter(|nick| !nick.is_empty()), picture: engine_ui::picture(ctx, app, u32::from(player), false) })
        })
        .collect();
    let Some(engine) = &mut app.engine else { return };
    let mut m = std::mem::take(&mut engine.ar.meter);
    let assets = &mut app.runtime_ui_assets;
    let mut open = true;
    let right = ctx.content_rect().right() - WIDTH - 50.0;
    kit::window(icons::CHART_BAR, "Урон и лечение", "combat-meter").open(&mut open).resizable(false).default_width(WIDTH).default_pos(Pos2::new(right, 96.0)).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing.y = 8.0;
        head(ui, &mut m);
        group(ui, engine, &mut m, &faces);
        numbers(ui, &mut m);
        let most = (ctx.content_rect().height() - 468.0).clamp(150.0, 430.0);
        egui::ScrollArea::vertical().id_salt("meter rows").max_height(most).min_scrolled_height(most).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            rows(ui, ctx, &mut m, &faces, assets);
            if engine.sandbox && !crate::engine_room::is_in(engine) {
                dummies(ui, engine, &mut m);
            }
        });
    });
    m.open &= open;
    if !open {
        m.running = false;
    }
    if m.running {
        ctx.request_repaint();
    }
    engine.ar.meter = m;
}
/// Start and stop, how long it goes, and what is counted.
fn head(ui: &mut egui::Ui, m: &mut Meter) {
    let p = kit::pal(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (icon, label) = if m.waits { (icons::X, "Отменить") } else if m.running { (icons::STOP, "Стоп") } else if m.now.seconds() > 0.0 { (icons::ARROW_CLOCKWISE, "Заново") } else { (icons::PLAY, "Начать") };
        if kit::button(ui, Some(icon), label, !m.running).clicked() {
            m.request = true;
        }
        kit::keycap(ui, "F9");
        let (dot, _) = ui.allocate_exact_size(Vec2::new(12.0, 32.0), Sense::hover());
        if m.running {
            let beat = (ui.input(|input| input.time) * 3.2).sin() as f32 * 0.5 + 0.5;
            ui.painter().circle_filled(dot.center(), 4.0 + 4.0 * beat, p.danger.gamma_multiply(0.28 * (1.0 - beat)));
            ui.painter().circle_filled(dot.center(), 4.0, p.danger);
        } else {
            ui.painter().circle_filled(dot.center(), 4.0, p.text_tertiary);
        }
        let seconds = m.now.seconds();
        ui.label(kit::semibold(if seconds < 60.0 { format!("{} с", tenth(seconds)) } else { clock(seconds) }, 16.0).color(p.text));
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(RichText::new("Цели").size(13.0).color(p.text_secondary));
        kit::segmented(ui, "meter-scope", &mut m.scope, &reasons::SCOPES.map(|(scope, label)| (scope, label, None)));
    });
    if m.waits || m.cut && !m.running {
        ui.label(RichText::new(if m.waits { "Замер начнётся сразу после перемотки" } else { "Перемотка остановила замер. F9 начнёт новый." }).size(12.0).color(p.warning));
    }
}
/// The heroes that are shown, and the plus that adds more.
fn group(ui: &mut egui::Ui, engine: &mut Engine, m: &mut Meter, faces: &[Face]) {
    const SIDE: f32 = 54.0;
    let p = kit::pal(ui);
    let mut wanted = m.group;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
        for one in faces.iter().filter(|one| m.group >> one.player & 1 == 1) {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(SIDE, SIDE + 14.0), Sense::click());
            let id = egui::Id::new(("meter face", one.player));
            let shown = birth(ui.ctx(), id);
            let over = ui.rect_contains_pointer(rect);
            let near = ui.ctx().animate_bool_with_time(id.with("near"), over, 0.12);
            let dim = if m.alone.is_some_and(|alone| alone != one.player) { 0.38 } else { 1.0 };
            let at = Pos2::new(rect.center().x, rect.top() + SIDE / 2.0);
            let painter = ui.painter().clone();
            if m.alone == Some(one.player) {
                painter.circle_stroke(at, 26.0, Stroke::new(2.0_f32, p.accent));
            }
            face(&painter, at, (20.0 + 1.5 * near) * (0.6 + 0.4 * shown), one, side(&p, one.player), dim * shown);
            let name = painter.layout_no_wrap(short(&one.name), FontId::proportional(11.0), p.text_secondary.gamma_multiply(dim * shown));
            painter.with_clip_rect(rect.expand(2.0)).galley(Pos2::new(rect.center().x - (name.size().x / 2.0).min(SIDE / 2.0), rect.bottom() - 14.0), name, p.text_secondary);
            let cross = Rect::from_center_size(at + Vec2::new(17.0, -17.0), Vec2::splat(18.0));
            let off = ui.interact(cross, id.with("off"), if over { Sense::click() } else { Sense::hover() });
            if near > 0.01 {
                painter.circle_filled(cross.center(), 8.5 * near, if off.hovered() { p.danger } else { p.layer_raised });
                painter.text(cross.center(), Align2::CENTER_CENTER, icons::X, FontId::proportional(10.5 * near), p.text);
            }
            if off.clicked() {
                wanted &= !(1 << one.player);
            } else if response.clicked() && !off.hovered() {
                m.alone = if m.alone == Some(one.player) { None } else { Some(one.player) };
            }
            let nick = one.nick.clone().unwrap_or_default();
            kit::tip(response, &one.name, None, Some(format!("{nick}{}Щелчок: только его умения. Крестик убирает из замера.", if nick.is_empty() { "" } else { "\n" }).as_str()));
        }
        let (rect, plus) = ui.allocate_exact_size(Vec2::new(SIDE, SIDE + 14.0), Sense::click());
        let at = Pos2::new(rect.center().x, rect.top() + SIDE / 2.0);
        let over = ui.ctx().animate_bool_with_time(plus.id.with("over"), plus.hovered(), 0.12);
        ui.painter().circle_filled(at, 20.0 + over, kit::mix(p.control, p.accent_soft, over));
        let circle: Vec<Pos2> = (0..=48).map(|k| at + Vec2::angled(k as f32 / 48.0 * std::f32::consts::TAU) * (20.0 + over)).collect();
        ui.painter().extend(egui::Shape::dashed_line(&circle, Stroke::new(1.5_f32, kit::mix(p.text_tertiary, p.accent, over)), 5.0, 4.0));
        ui.painter().text(at, Align2::CENTER_CENTER, icons::PLUS, FontId::proportional(18.0), kit::mix(p.text_secondary, p.accent, over));
        ui.painter().text(Pos2::new(rect.center().x, rect.bottom() - 7.0), Align2::CENTER_CENTER, "Добавить", FontId::proportional(11.0), p.text_secondary);
        egui::Popup::menu(&plus).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).width(300.0).show(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for (title, from) in [("Синие", 1u8), ("Красные", 6)] {
                let of: Vec<&Face> = faces.iter().filter(|one| (from..from + 5).contains(&one.player)).collect();
                if of.is_empty() {
                    continue;
                }
                let all = of.iter().fold(0u16, |all, one| all | 1 << one.player);
                ui.horizontal(|ui| {
                    ui.label(kit::semibold(title, 13.0).color(side(&p, from)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let has = wanted & all == all;
                        if ui.add(egui::Button::new(RichText::new(if has { "Убрать всех" } else { "Взять всех" }).size(12.0)).frame(false)).clicked() {
                            wanted = if has { wanted & !all } else { wanted | all };
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for one in of {
                        let (rect, response) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::click());
                        let is = wanted >> one.player & 1 == 1;
                        let t = ui.ctx().animate_bool_with_time(egui::Id::new(("meter add", one.player)), is, 0.15);
                        face(ui.painter(), rect.center(), 19.0 + if response.hovered() { 1.5 } else { 0.0 }, one, side(&p, one.player), 0.55 + 0.45 * t.max(if response.hovered() { 0.7 } else { 0.0 }));
                        if t > 0.01 {
                            let mark = rect.center() + Vec2::new(15.0, 15.0);
                            ui.painter().circle_filled(mark, 8.0 * t, p.accent_fill);
                            ui.painter().text(mark, Align2::CENTER_CENTER, icons::CHECK, FontId::proportional(10.0 * t), p.on_accent);
                        }
                        if response.clicked() {
                            wanted ^= 1 << one.player;
                        }
                        kit::tip(response, &one.name, None, one.nick.as_deref());
                    }
                });
            }
        });
    });
    if wanted != m.group {
        choose(engine, m, wanted);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        kit::keycap(ui, "Shift");
        ui.label(RichText::new("+ левая кнопка мыши по герою на карте: добавить или убрать").size(12.0).color(p.text_tertiary));
    });
}
fn short(name: &str) -> String {
    if name.chars().count() <= 9 { name.to_owned() } else { name.chars().take(8).chain(['…']).collect() }
}
/// Three numbers of the whole group, which choose what the rows below are about, and its course over the last minute.
fn numbers(ui: &mut egui::Ui, m: &mut Meter) {
    let p = kit::pal(ui);
    let shown = m.alone.map_or(m.group, |player| 1 << player);
    let scope = m.scope;
    let seconds = m.now.seconds().max(1.0 / LOOPS);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let wide = (WIDTH - 16.0) / 3.0;
        for (what, icon, title) in [(DAMAGE, icons::SWORD, "Урон"), (HEALING, icons::HEART, "Лечение"), (TAKEN, icons::SHIELD, "Получено")] {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(wide, 74.0), Sense::click());
            let is = ui.ctx().animate_bool_with_time(egui::Id::new(("meter tile", what)), m.what == what, 0.16);
            let over = ui.ctx().animate_bool_with_time(egui::Id::new(("meter tile over", what)), response.hovered(), 0.12);
            let color = color_of(what);
            let painter = ui.painter();
            painter.rect(rect, 9.0, kit::mix(kit::mix(p.control, p.control_hover, over), kit::with_alpha(color, 0.20), is), Stroke::new(1.0_f32, kit::mix(p.stroke, color, is * 0.7)), StrokeKind::Inside);
            let sum = m.now.sum(scope, shown, what);
            let sum = ui.ctx().animate_value_with_time(egui::Id::new(("meter sum", what)), sum, 0.25);
            painter.text(rect.min + Vec2::new(10.0, 13.0), Align2::LEFT_CENTER, icon, FontId::proportional(14.0), color);
            painter.text(rect.min + Vec2::new(29.0, 13.0), Align2::LEFT_CENTER, title, FontId::proportional(12.0), p.text_secondary);
            painter.text(rect.min + Vec2::new(10.0, 35.0), Align2::LEFT_CENTER, number(sum), FontId::new(20.0, crate::theme::semibold()), p.text);
            painter.text(rect.min + Vec2::new(10.0, 58.0), Align2::LEFT_CENTER, format!("{}/с", number(sum / seconds)), FontId::proportional(12.5), color);
            if let Some(before) = m.before.as_ref().filter(|before| before.sum(scope, shown, what) > 0.0) {
                let was = before.sum(scope, shown, what) / before.seconds().max(1.0);
                painter.text(Pos2::new(rect.right() - 9.0, rect.top() + 58.0), Align2::RIGHT_CENTER, format!("было {}/с", number(was)), FontId::proportional(11.0), p.text_tertiary);
            }
            if response.clicked() {
                m.what = what;
            }
            if what == TAKEN {
                let absorbed: f32 = players(shown).map(|player| m.now.scores[scope][player].absorbed).sum();
                kit::tip(response, "Полученный урон", None, Some(&format!("Ещё {} поглотили щиты", number(absorbed))));
            }
        }
    });
    // the last minute, a second a step, each the mean of three
    const LONG: usize = 60;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(WIDTH, 44.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 7.0, p.control);
    let end = m.now.seconds() as usize + 1;
    let from = end.saturating_sub(LONG);
    let at = |second: usize| players(shown).map(|player| m.now.scores[scope][player].seconds.get(second).map_or(0.0, |one| one[m.what])).sum::<f32>();
    let course: Vec<f32> = (from..end).map(|second| (second.saturating_sub(1)..=second + 1).map(at).sum::<f32>() / 3.0).collect();
    let most = ui.ctx().animate_value_with_time(egui::Id::new("meter most"), course.iter().copied().fold(0.0, f32::max), 0.3);
    if most > 0.0 && course.len() > 1 {
        let inside = rect.shrink2(Vec2::new(8.0, 6.0));
        let color = color_of(m.what);
        let points: Vec<Pos2> = course.iter().enumerate().map(|(k, value)| Pos2::new(inside.left() + inside.width() * k as f32 / (course.len() - 1) as f32, inside.bottom() - inside.height() * (value / most).clamp(0.0, 1.0))).collect();
        let mut mesh = egui::Mesh::default();
        for (k, point) in points.iter().enumerate() {
            mesh.colored_vertex(*point, color.gamma_multiply(0.42));
            mesh.colored_vertex(Pos2::new(point.x, inside.bottom()), color.gamma_multiply(0.04));
            if k > 0 {
                let n = 2 * k as u32;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
        }
        painter.add(mesh);
        painter.add(egui::Shape::line(points, Stroke::new(1.8_f32, color)));
        painter.text(rect.right_top() + Vec2::new(-8.0, 9.0), Align2::RIGHT_CENTER, format!("пик {}/с", number(most)), FontId::proportional(10.5), p.text_tertiary);
    } else {
        painter.text(rect.center(), Align2::CENTER_CENTER, if m.waits { "Ждём конца перемотки" } else if m.running { "Пока без попаданий" } else { "F9 начинает замер" }, FontId::proportional(12.0), p.text_tertiary);
    }
}
fn rows(ui: &mut egui::Ui, ctx: &egui::Context, m: &mut Meter, faces: &[Face], assets: &mut crate::runtime_ui_assets::RuntimeUiAssets) {
    let p = kit::pal(ui);
    let scope = m.scope;
    let what = m.what;
    let color = color_of(what);
    let seconds = m.now.seconds().max(1.0 / LOOPS);
    let scores = &m.now.scores[scope];
    let heroes = m.heroes.clone();
    let of = |player: u8| faces.iter().find(|one| one.player == player);
    let wide = ui.available_width() - 10.0;
    // one below the other; when the order changes they go to their new places
    let mut list = |ui: &mut egui::Ui, count: usize, high: f32| ui.allocate_exact_size(Vec2::new(wide, high * count as f32), Sense::hover()).0;
    let place = |all: Rect, id: egui::Id, k: usize, high: f32| {
        let y = ctx.animate_value_with_time(id.with("place"), k as f32, 0.25);
        Rect::from_min_size(all.min + Vec2::new(0.0, y * high), Vec2::new(all.width(), high))
    };

    if m.group.count_ones() > 1 {
        let mut heroes: Vec<(u8, f32)> = players(m.group).map(|player| (player as u8, scores[player].sums[what])).collect();
        heroes.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let (most, whole) = (heroes.iter().map(|one| one.1).fold(1.0, f32::max), heroes.iter().map(|one| one.1).sum::<f32>().max(1.0));
        ui.label(kit::semibold("Герои", 12.5).color(p.text_secondary));
        let all = list(ui, heroes.len(), 46.0);
        for (k, (player, sum)) in heroes.into_iter().enumerate() {
            let Some(one) = of(player) else { continue };
            let id = egui::Id::new(("meter hero", player));
            let told = Row { id, title: &one.name, under: one.nick.clone().unwrap_or_default(), value: number(sum), rate: format!("{}/с", number(sum / seconds)), length: sum / most, share: sum / whole, color: side(&p, player), open: None };
            let response = row(ui, place(all, id, k, 46.0), &told, true, |painter, rect, shown| face(painter, rect.center(), rect.width() / 2.0, one, side(&p, player), shown));
            if response.clicked() {
                m.alone = if m.alone == Some(player) { None } else { Some(player) };
            }
        }
        ui.add_space(4.0);
    }

    let shown = m.alone.map_or(m.group, |player| 1 << player);
    let mut lines: BTreeMap<(u8, &'static str), Line> = BTreeMap::new();
    let mut others: BTreeMap<u8, f32> = BTreeMap::new();
    for player in players(shown) {
        for (key, line) in &scores[player].lines[what] {
            lines.entry(*key).or_default().join(line);
        }
        for (other, sum) in &scores[player].others[what] {
            *others.entry(*other).or_default() += sum;
        }
    }
    let mut lines: Vec<_> = lines.into_iter().collect();
    lines.sort_by(|a, b| b.1.sum.total_cmp(&a.1.sum).then(a.0.cmp(&b.0)));
    let whole = lines.iter().map(|line| line.1.sum).sum::<f32>().max(1.0);
    let most = lines.first().map_or(1.0, |line| line.1.sum).max(1.0);
    let badges = shown.count_ones() > 1 || what == TAKEN;
    m.shown_icons = 0;
    m.shown_rows.clear();
    if !lines.is_empty() {
        ui.label(kit::semibold(if what == TAKEN { "От чего" } else { "Умения" }, 12.5).color(p.text_secondary));
        // where each row begins: below the rows before it and all they have unfolded
        const HIGH: f32 = 46.0;
        let mut tops = vec![0.0_f32];
        let mut below = Vec::new();
        for ((player, name), line) in &lines {
            let id = egui::Id::new(("meter line", what, *player, *name));
            let t = ctx.animate_bool_with_time(id.with("open"), m.unfolded.contains(&(what, *player, *name)), 0.2);
            let high = ctx.data(|data| data.get_temp::<f32>(id.with("high"))).unwrap_or(line.targets.len() as f32 * 54.0);
            below.push((t, high));
            tops.push(tops[tops.len() - 1] + HIGH + (t * high).round());
        }
        let all = ui.allocate_exact_size(Vec2::new(wide, tops[lines.len()]), Sense::hover()).0;
        let mut pressed = None;
        for (k, ((player, name), line)) in lines.iter().enumerate() {
            let id = egui::Id::new(("meter line", what, *player, *name));
            let at = ctx.animate_value_with_time(id.with("place"), k as f32, 0.25).clamp(0.0, k.max(lines.len() - 1) as f32);
            let top = all.top() + egui::lerp(tops[at.floor() as usize]..=tops[at.ceil() as usize], at.fract());
            let (t, high) = below[k];
            if t > 0.0 {
                let under = Rect::from_min_size(Pos2::new(all.left(), top + HIGH), Vec2::new(wide, high.max(60.0)));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(under).id_salt(id.with("below")));
                child.set_clip_rect(Rect::from_min_size(under.min, Vec2::new(wide, t * high)).intersect(ui.clip_rect()));
                reasons::unfolded(&mut child, id, line, &heroes, *player, what, faces, assets, t);
                let high = child.min_rect().height();
                ctx.data_mut(|data| data.insert_temp(id.with("high"), high));
            }
            let texture = line.icon.and_then(|path| assets.texture(ctx, path));
            m.shown_icons += usize::from(texture.is_some());
            m.shown_rows.push((*player, name, line.sum, texture.is_some()));
            let hits = format!("{} {}  ·  сильнейшее {}", line.count, times(line.count), number(line.most));
            let under = match of(*player).filter(|_| badges) {
                Some(one) => format!("{}  ·  {hits}", one.name),
                None => hits,
            };
            let told = Row { id, title: name, under, value: number(line.sum), rate: format!("{}/с", number(line.sum / seconds)), length: line.sum / most, share: line.sum / whole, color, open: Some(t) };
            let response = row(ui, Rect::from_min_size(Pos2::new(all.left(), top), Vec2::new(wide, HIGH)), &told, true, |painter, rect, shown| {
                painter.rect_filled(rect, 7.0, kit::mix(color, Color32::BLACK, 0.7).gamma_multiply(shown));
                match texture {
                    Some(texture) => {
                        painter.add(egui::epaint::RectShape::filled(rect, egui::CornerRadius::same(7), Color32::WHITE.gamma_multiply(shown)).with_texture(texture, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
                    }
                    None => {
                        let glyph = if *player == 0 { reasons::glyph(line.giver) } else if what == HEALING { icons::HEART } else { icons::SPARKLE };
                        painter.text(rect.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(18.0), color.gamma_multiply(shown));
                    }
                }
                painter.rect_stroke(rect, 7.0, Stroke::new(1.0_f32, p.stroke_strong.gamma_multiply(shown)), StrokeKind::Inside);
                if let Some(one) = of(*player).filter(|_| badges) {
                    face(painter, rect.right_bottom() - Vec2::splat(5.0), 9.0, one, side(&p, *player), shown);
                }
            });
            let mean = line.sum / line.count.max(1) as f32;
            if response.clicked() {
                pressed = Some((what, *player, *name));
            }
            kit::tip(response, name, None, Some(&format!("В среднем {} за раз, сильнейшее {}\nЩелчок: по кому пришлось и почему урон разный", number(mean), number(line.most))));
        }
        if let Some(one) = pressed {
            if !m.unfolded.remove(&one) {
                m.unfolded.insert(one);
            }
        }
    }

    let mut others: Vec<_> = others.into_iter().filter(|one| one.1 > 0.0).collect();
    others.sort_by(|a, b| b.1.total_cmp(&a.1));
    if !others.is_empty() {
        ui.add_space(6.0);
        ui.label(kit::semibold(["По кому", "Кого лечили", "От кого"][what], 12.5).color(p.text_secondary));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
            for (player, sum) in others {
                let name = of(player).map_or(reasons::label(player), |one| one.name.as_str());
                let text = ui.painter().layout_no_wrap(number(sum), FontId::new(13.0, crate::theme::semibold()), p.text);
                let (rect, response) = ui.allocate_exact_size(Vec2::new(text.size().x + 46.0, 30.0), Sense::hover());
                ui.painter().rect_filled(rect, 15.0, if response.hovered() { p.control_hover } else { p.control });
                let at = Pos2::new(rect.left() + 15.0, rect.center().y);
                match of(player) {
                    Some(one) => face(ui.painter(), at, 12.0, one, side(&p, player), 1.0),
                    None => {
                        ui.painter().text(at, Align2::CENTER_CENTER, reasons::glyph(player), FontId::proportional(15.0), p.text_tertiary);
                    }
                }
                ui.painter().galley(Pos2::new(rect.left() + 32.0, rect.center().y - text.size().y / 2.0), text, p.text);
                kit::tip(response, name, None, None);
            }
        });
    }
}
fn times(count: u32) -> &'static str {
    match (count % 10, count % 100) {
        (_, 11..=14) => "раз",
        (2..=4, _) => "раза",
        _ => "раз",
    }
}
/// The dummies of the sandbox.
fn dummies(ui: &mut egui::Ui, engine: &mut Engine, m: &mut Meter) {
    ui.add_space(4.0);
    ui.collapsing("Манекены", |ui| {
        ui.label("Выберите тип и нажмите на карту. Правая кнопка заканчивает расстановку.");
        ui.small("Считаются попадания героев замера");
        let blue = m.owner <= 5;
        ui.horizontal(|ui| {
            for (label, ally) in [("Противник", false), ("Союзник", true)] {
                if kit::button(ui, Some(icons::PLUS), label, false).clicked() {
                    engine.tactics.placing = Some(engine_ui::Aim::Unit { kind: "TargetHeroDummy".into(), player: if blue == ally { 11 } else { 12 } });
                }
            }
        });
        if ui.button("Снизить здоровье союзных до 20 %").clicked() {
            let seen = engine.seen();
            for unit in seen.units.iter().filter(|unit| unit.alive && seen.kinds.get(&unit.kind).is_some_and(|kind| kind == "TargetHeroDummy") && unit.player == if blue { 11 } else { 12 }) {
                engine.send(Command::Vitals { unit: unit.tag, life: unit.life_max * 0.2, energy: unit.energy });
            }
        }
        ui.add(egui::Slider::new(&mut m.reset, 2..=20).text("пауза, с"));
        ui.small("Новая серия начинается с первого попадания после паузы");
        ui.add(egui::Slider::new(&mut m.hp, 500..=30000).text("здоровье цели"));
        ui.add(egui::Slider::new(&mut m.armor, -25..=75).text("броня"));
        ui.small("Оценка остатка здоровья при постоянной броне. На игровой урон не влияет.");
        if ui.button("Сбросить серии").clicked() {
            m.dummies.clear();
        }
    });
}

/// `engine ar meter ...` of TANK_FIELD_AUTOMATION: toggle | close | group PLAYER... | add PLAYER... | remove PLAYER... | alone PLAYER|- | show damage|healing|taken | scope all|heroes|units|buildings | unfold ROWS|-
pub(super) fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    let bits = |words: &[&str]| words.iter().try_fold(0u16, |all, word| word.parse::<u16>().ok().filter(|player| (1..=10).contains(player)).map(|player| all | 1 << player)).ok_or("players go from 1 to 10".to_owned());
    let mut m = std::mem::take(&mut engine.ar.meter);
    let done = (|| {
        match words {
            ["toggle"] => m.request = true,
            ["close"] => (m.open, m.running) = (false, false),
            ["group", who @ ..] => choose(engine, &mut m, bits(who)?),
            ["add", who @ ..] => { let group = m.group | bits(who)?; choose(engine, &mut m, group) }
            ["remove", who @ ..] => { let group = m.group & !bits(who)?; choose(engine, &mut m, group) }
            ["alone", "-"] => m.alone = None,
            ["alone", player] => m.alone = Some(player.parse().map_err(|_| "a player's number")?),
            ["show", what] => m.what = ["damage", "healing", "taken"].iter().position(|one| one == what).ok_or("damage, healing or taken")?,
            ["scope", what] => m.scope = ["all", "heroes", "units", "buildings"].iter().position(|one| one == what).ok_or("all, heroes, units or buildings")?,
            ["unfold", "-"] => m.unfolded.clear(),
            ["unfold", rows] => {
                let rows: usize = rows.parse().map_err(|_| "how many of the upper rows")?;
                m.unfolded = m.shown_rows.iter().take(rows).map(|row| (m.what, row.0, row.1)).collect();
            }
            _ => return Err(format!("meter: no command {words:?}")),
        }
        Ok(())
    })();
    engine.ar.meter = m;
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The units of these tests: 101 and 106 heroes, 900 a minion, 901 a building.
    fn hit(player: u8, source: u32, victim: u32, heal: bool, amount: f32, effect: &str) -> combat::Hit {
        let sort = |tag| match tag { 900 => 5, 901 => 3, _ => 1 };
        combat::Hit { tick: 32, victim, source, player, heal, amount, absorbed: if heal { 0.0 } else { 5.0 }, effect: effect.into(), of: sort(victim), by: sort(source), why: None }
    }

    #[test]
    fn effects_have_russian_names_and_icons() {
        for (id, hero, name) in [
            ("ElDruinsMightDamage", "Tyrael", "Мощь Эл’друина"),
            ("AnduinDivineStarHeal", "Anduin", "Божественная звезда"),
            ("JainaFrostboltDamage", "Jaina", "Ледяная стрела"),
            ("JainaWeaponDamage", "Jaina", "Автоатака"),
            ("CloudSerpentWeaponDamage", "LiLi", "Облачный змей"),
            ("RegenGlobePickupPercentModifyCreateHealer", "", "Сфера регенерации"),
        ] {
            let found = of_effect(id, hero);
            assert_eq!(found.0.replace('\'', "’"), name, "{id}");
            assert!(found.1.is_some(), "{id} has no icon");
        }
    }

    #[test]
    fn every_hero_is_counted_whoever_is_shown() {
        let bodies = HashMap::from([(101, 1), (106, 6)]);
        let (mut names, heroes) = (HashMap::new(), std::array::from_fn(|_| String::new()));
        let mut one = Measure { start: 16, end: 48, ..Measure::default() };
        one.count(&hit(1, 101, 106, false, 60.0, "JainaFrostboltDamage"), &bodies, &mut names, &heroes);
        one.count(&hit(1, 101, 900, false, 40.0, "JainaFrostboltDamage"), &bodies, &mut names, &heroes); // a minion
        one.count(&hit(6, 106, 106, true, 20.0, "AnduinFlashHealHeal"), &bodies, &mut names, &heroes);
        one.count(&hit(16, 900, 101, false, 7.0, "MinionWeaponDamage"), &bodies, &mut names, &heroes);
        assert_eq!(one.scores[0][1].sums, [100.0, 0.0, 7.0]);
        assert_eq!(one.scores[1][1].sums, [60.0, 0.0, 0.0], "between heroes only");
        assert_eq!(one.scores[0][6].sums, [0.0, 20.0, 60.0]);
        assert_eq!(one.sum(0, 1 << 1 | 1 << 6, DAMAGE), 100.0);
        assert_eq!(one.scores[0][1].lines[DAMAGE].values().next().map(|line| (line.count, line.most)), Some((2, 60.0)));
        assert_eq!(one.scores[0][1].seconds[1][DAMAGE], 100.0);
        assert_eq!(one.seconds(), 2.0);
    }

    #[test]
    fn the_filter_parts_heroes_units_and_buildings() {
        let bodies = HashMap::from([(101, 1), (106, 6)]);
        let (mut names, heroes) = (HashMap::new(), std::array::from_fn(|_| String::new()));
        let mut one = Measure { start: 16, end: 48, ..Measure::default() };
        for (victim, amount) in [(106, 60.0), (900, 40.0), (901, 25.0)] {
            one.count(&hit(1, 101, victim, false, amount, "JainaBlizzardDamage"), &bodies, &mut names, &heroes);
        }
        one.count(&hit(15, 901, 101, false, 9.0, "TowerDamage"), &bodies, &mut names, &heroes);
        assert_eq!(std::array::from_fn::<_, 4, _>(|scope| one.sum(scope, 1 << 1, DAMAGE)), [125.0, 60.0, 40.0, 25.0]);
        assert_eq!(std::array::from_fn::<_, 4, _>(|scope| one.sum(scope, 1 << 1, TAKEN)), [9.0, 0.0, 0.0, 9.0]);
        let line = one.scores[0][1].lines[DAMAGE].values().next().unwrap();
        assert_eq!(line.targets.iter().map(|one| (*one.0, one.1.sum)).collect::<Vec<_>>(), [(6, 60.0), (11, 40.0), (14, 25.0)]);
    }

    #[test]
    fn the_reasons_of_a_hit_add_up_to_it() {
        // 200 and a half more for a chilled target, a tenth more from a talent of the one who strikes, 20 armor less, and a shield
        let why = hots_play::play::why::Why {
            given: 320.0, flat: 0.0, launcher: 1.1, dealt: 1.1, added: 0.0, more: 0.5, conditions: vec![("JainaTargetHasChilledDamageBonus".into(), 0.5, true)], came: 320.0, left: 320.0, his: Vec::new(),
            armor: -20.0, own_armor: 0.0, armors: vec![("TassadarBlackHoleKugelblitzArmorDebuff".into(), -20.0)], passes: 0, after: 384.0, bound: 0.0, changes: Vec::new(), shields: Vec::new(), over: 0.0, upon: vec!["JainaArcaneIntellectSpellPower".into(), "JainaFrostboltPierceCounter".into()],
        };
        let mut one = hit(1, 101, 106, false, 334.0, "JainaConeOfColdDamage");
        (one.absorbed, one.why) = (50.0, Some(Box::new(why)));
        let (plain, all) = reasons::of(&one, "Jaina").unwrap();
        assert!((plain - 200.0).abs() < 0.01);
        assert!((plain + all.iter().map(|one| one.1).sum::<f32>() - 334.0).abs() < 0.01);
        let told: Vec<_> = all.iter().map(|(reason, by)| (reason.kind, reason.name.as_str(), reason.value, by.round() as i32)).collect();
        assert_eq!(told, [
            (reasons::Kind::Launcher, "JainaArcaneIntellectSpellPower", 10, 20),
            (reasons::Kind::Condition, "JainaTargetHasChilledDamageBonus", 50, 100),
            (reasons::Kind::Armor, "TassadarBlackHoleKugelblitzArmorDebuff", -20, 64),
            (reasons::Kind::Shield, "", 0, -50),
        ]);
        for (id, name) in [("JainaArcaneIntellectSpellPower", "Чародейский интеллект"), ("JainaTargetHasChilledDamageBonus", "Обморожение"), ("TassadarBlackHoleKugelblitzArmorDebuff", "Черная дыра")] {
            let found = game_ui_catalog::of_upon(id, &["Jaina"]);
            assert_eq!(found.name, Some(name), "{id}");
            assert!(found.icon.is_some(), "{id} has no icon");
        }
    }

    #[test]
    fn numbers_are_read_easily() {
        assert_eq!(number(1234567.4), "1\u{202f}234\u{202f}567");
        assert_eq!(number(999.0), "999");
        assert_eq!((times(1), times(3), times(12), times(22)), ("раз", "раза", "раз", "раза"));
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
