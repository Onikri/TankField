//! J. Buttons: what every press of an ability gave and what the moment for it was. Nothing here knows a hero or an ability by name. What an ability
//! can do is said by the data of the match (the effects it comes to, the behaviors it puts on, its reach and area), and only what it did to somebody
//! in this match counts as something it can do. What cannot be measured so (a buff, a jump, a creature that is called) is left unjudged: its
//! worth is found by playing the fight without it (the laboratory, bin/fight-lab.rs).
use crate::context::*;
use crate::recording::{index, Use, HEROIC};
use crate::report::*;
use crate::source::{Ability, Input};
use crate::telemetry::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const M: Module = Module::Buttons;
/// The buttons a hero has of its own.
const SLOTS: [&str; 5] = ["Ability1", "Ability2", "Ability3", HEROIC, "Trait"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict { #[default] Unjudged, Good, Fine, Few, Overlapped, Late, Empty }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gave {
    /// To heroes: what went into them, what was more than the last blow needed, blows that did nothing to a hero they reached.
    pub damage: f64, pub excess: f64, pub guarded: u32,
    /// Seconds of control on enemy heroes, and those of them another ally's control already held.
    pub control: f64, pub overlap: f64,
    pub healing: f64, pub overheal: f64,
    /// Enemies it hurt or held; those of them who died soon after.
    pub hit: Vec<u8>, pub fell: Vec<u8>,
    /// Allies it healed; those of them who were on the brink and lived.
    pub helped: Vec<u8>, #[serde(default)] pub saved: Vec<u8>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Press {
    pub at: u32, pub player: u8, pub slot: String, pub ability: String, pub heroic: bool,
    /// The number of the fight it was pressed in (`Report::fights`).
    pub fight: Option<u32>, pub gave: Gave,
    /// How many it could have reached when it was pressed, and at the best second near it.
    pub reach: u32, pub best: u32, pub best_at: u32,
    /// When it was ordered (`at` is when it was paid for), and at whom it would have been best pressed at `best_at`.
    #[serde(default)] pub ordered: u32, #[serde(default)] pub aim: Option<u8>,
    pub verdict: Verdict, pub why: String,
}
/// An ultimate that was ready, had its moment and was not pressed.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Missed { pub at: u32, pub player: u8, pub ability: String, pub fight: u32, pub reach: u32, pub saves: Option<u8>, #[serde(default)] pub aim: Option<u8>, pub why: String }

/// What an ability has been seen to do in this match.
#[derive(Clone, Copy, Debug, Default)]
struct Can { damage: bool, control: bool, heal: bool }
struct Judge<'a> { c: &'a Context<'a>, can: HashMap<(PlayerId, usize), Can>, effects: HashMap<usize, BTreeSet<u32>>, /// how far from the caster it has got anybody in this match
    got: HashMap<usize, f32>, /// how many it has got at once at most
    most: HashMap<usize, u32>, presses: Vec<(&'a Use, Tick, Tick)> }

impl<'a> Judge<'a> {
    fn new(c: &'a Context<'a>) -> Self {
        let rec = c.rec;
        let mut effects = HashMap::new();
        for u in rec.uses.iter().filter(|u| SLOTS.contains(&rec.ability(u).slot.as_str())) { effects.entry(u.ability).or_insert_with(|| rec.effects.iter().enumerate().filter(|e| rec.ability(u).effects.contains_key(e.1)).map(|e| e.0 as u32).collect::<BTreeSet<u32>>()); }
        // each press with the stretch in which what happens is its own: from the order to the next press
        let mut presses: Vec<(&Use, Tick, Tick)> = rec.uses.iter().filter(|u| effects.contains_key(&u.ability)).map(|u| (u, ordered(c, u), u.at + ticks(c.set.press_window))).collect();
        for k in 0..presses.len() {
            let own = (presses[k].0.player, presses[k].0.ability);
            if let Some(next) = presses[k + 1..].iter().find(|p| (p.0.player, p.0.ability) == own).map(|p| p.1) { presses[k].2 = presses[k].2.min(next.max(presses[k].0.at)) }
        }
        let mut j = Self { c, can: HashMap::new(), effects, got: HashMap::new(), most: HashMap::new(), presses };
        for (u, ..) in &j.presses {
            let key = (u.player, u.ability);
            if j.can.contains_key(&key) { continue }
            let (own, a) = (&j.effects[&u.ability], rec.ability(u));
            let can = Can {
                damage: rec.damage.iter().any(|d| d.player == u.player && d.hero && own.contains(&d.effect) && rec.team(d.victim_player) != rec.team(u.player)),
                control: rec.control.iter().any(|e| e.source == u.player && a.behaviors.contains_key(&e.behavior)),
                heal: rec.heals.iter().any(|h| h.player == u.player && h.hero && own.contains(&h.effect) && rec.own_heal(u.player, h.effect)),
            };
            j.can.insert(key, can);
        }
        // the data give many abilities a range of 500 (they are aimed, not limited): how far they get is taken from what they did get
        let mut got = HashMap::<usize, f32>::new();
        for (u, from, until) in &j.presses {
            let (own, a, me) = (&j.effects[&u.ability], rec.ability(u), rec.hero(u.player, *from).at);
            let blows = rec.damage[rec.damage.partition_point(|d| d.tick < *from)..].iter().take_while(|d| d.tick < *until).filter(|d| d.player == u.player && d.hero && own.contains(&d.effect) && index(d.victim_player).is_some() && rec.team(d.victim_player) != rec.team(u.player)).map(|d| (d.tick, d.victim_player));
            let holds = rec.control.iter().filter(|e| e.source == u.player && (*from..*until).contains(&e.start) && a.behaviors.contains_key(&e.behavior)).map(|e| (e.start, e.target));
            for (t, whom) in blows.chain(holds) { let far = far(rec.hero(whom, t).at, me); let most = got.entry(u.ability).or_insert(0.0); *most = most.max(far) }
        }
        j.got = got;
        let hits: Vec<(usize, u32)> = j.presses.iter().map(|(u, from, until)| (u.ability, j.gave(u, *from, *until).hit.len() as u32)).collect();
        for (ability, n) in hits { let most = j.most.entry(ability).or_insert(0); *most = n.max(*most) }
        j
    }
    fn gave(&self, u: &Use, from: Tick, until: Tick) -> Gave {
        let (rec, own, a) = (self.c.rec, &self.effects[&u.ability], self.c.rec.ability(u));
        let team = rec.team(u.player);
        let mut g = Gave::default();
        let (mut hit, mut helped) = (BTreeSet::new(), BTreeSet::new());
        for d in rec.damage[rec.damage.partition_point(|d| d.tick < from)..].iter().take_while(|d| d.tick < until).filter(|d| d.player == u.player && d.hero && own.contains(&d.effect) && index(d.victim_player).is_some() && rec.team(d.victim_player) != team) {
            let into = d.amount + d.absorbed;
            if into <= 0.0 { g.guarded += (d.attempted > 0.0) as u32; continue }
            hit.insert(d.victim_player);
            g.damage += into as f64;
            g.excess += excess(self.c, d) as f64;
        }
        for h in rec.heals[rec.heals.partition_point(|h| h.tick < from)..].iter().take_while(|h| h.tick < until).filter(|h| h.player == u.player && h.hero && own.contains(&h.effect) && index(h.target_player).is_some()) {
            g.healing += h.amount as f64;
            g.overheal += h.attempted.map_or(0.0, |x| (x - h.amount).max(0.0) as f64);
            if h.amount > 0.0 { helped.insert(h.target_player); }
        }
        // several behaviors of one press on one target hold it once
        let mut holds = BTreeMap::<PlayerId, Vec<(Tick, Tick)>>::new();
        for e in rec.control.iter().filter(|e| e.source == u.player && (from..until).contains(&e.start) && e.end > e.start && a.behaviors.contains_key(&e.behavior)) { holds.entry(e.target).or_default().push((e.start, e.end)) }
        for (target, spans) in &holds {
            hit.insert(*target);
            let own = union(spans.clone());
            let others = union(rec.control.iter().filter(|e| e.target == *target && e.source != u.player && index(e.source).is_some() && e.end > own[0].0 && e.start < own[0].0).map(|e| (e.start, e.end)).collect());
            g.control += own.iter().map(|s| seconds(s.1 - s.0)).sum::<f64>();
            g.overlap += own.iter().flat_map(|s| others.iter().map(move |o| seconds(s.1.min(o.1).saturating_sub(s.0.max(o.0))))).sum::<f64>();
        }
        let soon = until.min(u.at + ticks(self.c.set.press_window)) + ticks(self.c.set.kill_window);
        g.fell = rec.deaths().filter(|d| hit.contains(&d.1) && d.0 >= from && d.0 <= soon).map(|d| d.1).collect::<BTreeSet<_>>().into_iter().collect();
        g.saved = helped.iter().copied().filter(|p| { let h = rec.hero(*p, from); h.alive && h.life <= h.life_max * self.c.set.brink && !rec.deaths().any(|d| d.1 == *p && d.0 >= from && d.0 <= from + ticks(self.c.set.press_window)) }).collect();
        (g.hit, g.helped) = (hit.into_iter().collect(), helped.into_iter().collect());
        for v in [&mut g.damage, &mut g.excess, &mut g.healing, &mut g.overheal] { *v = v.round() }
        for v in [&mut g.control, &mut g.overlap] { *v = round(*v) }
        g
    }
    /// How many heroes an ability of a player would have reached at a loop: for one with an area as many as fit into it within its range, else one.
    fn reach(&self, player: PlayerId, ability: usize, can: Can, t: Tick) -> u32 { self.place(player, ability, can, t).0 }
    /// Whom to aim it at to get the most.
    fn aim(&self, player: PlayerId, ability: usize, can: Can, t: Tick) -> Option<u8> { self.place(player, ability, can, t).1 }
    fn place(&self, player: PlayerId, ability: usize, can: Can, t: Tick) -> (u32, Option<u8>) {
        let a = &self.c.rec.source.catalog.abilities[ability];
        let rec = self.c.rec;
        let me = rec.hero(player, t);
        if !me.alive { return (0, None) }
        let offence = can.damage || can.control;
        let body = |p: PlayerId| rec.unit_kind(p).map_or(0.0, |k| k.radius);
        let of: Vec<([f32; 2], f32, u8)> = (1..=10u8).filter(|p| {
            let h = rec.hero(*p, t);
            if !h.here || !h.alive { return false }
            if offence {
                rec.team(*p) != rec.team(player) && rec.sees_hero(*p, t)
                    // who is held already for longer than this moment gains nothing from another control
                    && (can.damage || !rec.control.iter().any(|e| e.target == *p && e.source != player && e.start <= t && e.end > t + SECOND / 2))
            } else { rec.team(*p) == rec.team(player) && h.life < h.life_max * (1.0 - self.c.set.hurt) }
        }).map(|p| (rec.hero(p, t).at, body(p), p)).collect();
        let (area, whole) = (if a.radius < 100.0 { a.radius } else { 0.0 }, a.range >= 100.0);
        // from one's own feet, or a range that says nothing (a weapon's reach is then the least)
        let range = match self.got.get(&ability) {
            // what gets nobody farther off than its own area goes out from the caster
            Some(got) if whole => if *got <= area + 1.5 { 0.0 } else { *got },
            _ => if whole || a.range <= 0.0 { 0.0 } else { a.range },
        };
        let near: Vec<&([f32; 2], f32, u8)> = of.iter().filter(|x| far(x.0, me.at) <= range + area + x.1 + if area == 0.0 { body(player) } else { 0.0 }).collect();
        let nearest = |at: [f32; 2]| near.iter().min_by(|x, y| far(x.0, at).total_cmp(&far(y.0, at))).map(|x| x.2);
        if near.is_empty() { return (0, None) }
        if area == 0.0 { return (1, nearest(me.at)) }
        let within = |at: [f32; 2]| near.iter().filter(|x| far(x.0, at) <= area + x.1).count() as u32;
        if range == 0.0 { return (within(me.at), nearest(me.at)) }
        // the best place is one of them, or between two or three of them
        let mut best = (0, me.at);
        let mut look = |at: [f32; 2]| if far(at, me.at) <= range + 0.5 { let n = within(at); if n > best.0 { best = (n, at) } };
        for (k, x) in near.iter().enumerate() {
            look(x.0);
            for (n, y) in near.iter().enumerate().skip(k + 1) {
                look([(x.0[0] + y.0[0]) / 2.0, (x.0[1] + y.0[1]) / 2.0]);
                for z in near.iter().skip(n + 1) { look([(x.0[0] + y.0[0] + z.0[0]) / 3.0, (x.0[1] + y.0[1] + z.0[1]) / 3.0]) }
            }
        }
        (best.0.max(1), nearest(best.1))
    }
    fn held(&self, player: PlayerId, t: Tick) -> bool { self.c.rec.control.iter().any(|e| e.target == player && e.start <= t && t < e.end) }

    fn judge(&self, u: &Use, from: Tick, until: Tick, out: &Report) -> Press {
        let (c, rec, a) = (self.c, self.c.rec, self.c.rec.ability(u));
        let can = self.can[&(u.player, u.ability)];
        let gave = self.gave(u, from, until);
        let fight = out.fights.iter().position(|f| f.from.saturating_sub(SECOND) <= u.at && u.at <= f.until && f.players.contains(&u.player));
        let mut p = Press { at: u.at, player: u.player, slot: a.slot.clone(), ability: a.ability.clone(), heroic: a.slot == HEROIC, fight: fight.map(|f| f as u32), best_at: from, ordered: from, ..Press::default() };
        let measured = can.damage || can.control || can.heal;
        if measured {
            p.reach = self.reach(u.player, u.ability, can, from);
            p.best = p.reach;
            let near = ticks(c.set.moment_window);
            for t in (from.saturating_sub(near)..=(from + near).min(rec.end() - 1)).step_by(4) {
                // before it was pressed only when it could have been
                if t < from && !rec.heroic_ready(u.player, u.ability, t) || self.held(u.player, t) { continue }
                let n = self.reach(u.player, u.ability, can, t);
                if n > p.best { (p.best, p.best_at) = (n, t) }
            }
        }
        // what has never got two at once in the match is not asked for more
        let could = p.best.min(self.most.get(&u.ability).copied().unwrap_or(0));
        let broken = rec.control.iter().any(|e| e.target == u.player && index(e.source).is_some_and(|_| rec.team(e.source) != rec.team(u.player)) && from < e.start && e.start <= u.at + 2 * SECOND);
        if measured { p.aim = self.aim(u.player, u.ability, can, p.best_at) }
        let offence = can.damage || can.control;
        let (hit, area) = (gave.hit.len() as u32, a.radius > 0.0 && a.radius < 100.0);
        let decided = fight.is_some_and(|f| {
            let (f, team) = (&out.fights[f], rec.team(u.player).unwrap_or(0));
            let fell = |t: u8, before: bool| c.clashes.iter().find(|x| x.from == f.from && x.until == f.until).map_or(0, |x| x.deaths.iter().filter(|d| rec.team(d.1) == Some(t) && (d.0 < u.at) == before).count());
            fell(1 - team, true) > fell(team, true) + 1 && fell(0, false) + fell(1, false) == 0
        });
        let nothing = hit == 0 && gave.healing == 0.0;
        (p.verdict, p.why) = if !measured { (Verdict::Unjudged, "за матч ни разу не задела и не вылечила героя: её цену покажет прогон без неё".into()) }
            else if nothing && a.lasts > seconds(until.saturating_sub(from)) as f32 { (Verdict::Unjudged, "лежит на карте дольше, чем до следующего нажатия: чьё действие, по записи не разделить".into()) }
            else if nothing && offence { (Verdict::Empty, if gave.guarded > 0 { "попала в неуязвимых".into() } else if broken { "её сорвал контроль врага".into() } else if p.reach == 0 { "в её досягаемости никого не было".into() } else { "никого не задела".into() }) }
            else if nothing { (Verdict::Empty, "никого не вылечила".into()) }
            else if !gave.saved.is_empty() { (Verdict::Good, format!("вытащила с порога смерти: {}", gave.saved.iter().map(|p| c.name(*p)).collect::<Vec<_>>().join(", "))) }
            else if hit == 0 && gave.healing <= gave.overheal { (Verdict::Few, "больше половины лечения ушло в полное здоровье".into()) }
            else if decided && p.heroic { (Verdict::Late, "бой был уже решён".into()) }
            else if gave.control > 0.0 && 2.0 * gave.overlap >= gave.control && gave.fell.is_empty() { (Verdict::Overlapped, format!("{:.1} с из {:.1} с контроля легли поверх чужого", gave.overlap, gave.control).replace('.', ",")) }
            else if offence && area && could >= 2 && 2 * hit <= could { (Verdict::Few, if p.best_at == from { format!("задела {hit}, в досягаемости было {}", p.best) } else { format!("задела {hit}, а за {:.1} с {} можно было {}", seconds(p.best_at.abs_diff(from)), if p.best_at < from { "до этого" } else { "после этого" }, p.best).replace('.', ",") }) }
            else if !gave.fell.is_empty() { (Verdict::Good, format!("вскоре погибли: {}", gave.fell.iter().map(|p| c.name(*p)).collect::<Vec<_>>().join(", "))) }
            else if offence && hit >= 2 && hit >= could { (Verdict::Good, format!("задела {hit}, больше рядом не было")) }
            else { (Verdict::Fine, String::new()) };
        p.gave = gave;
        p
    }
}
/// When the order for a press came: the cooldown may begin later than what it does.
fn ordered(c: &Context, u: &Use) -> Tick {
    let rec = c.rec;
    let from = rec.commands.partition_point(|x| x.0 + 3 * SECOND < u.at);
    rec.commands[from..].iter().take_while(|x| x.0 <= u.at).filter(|x| x.1 == u.player && matches!(&x.2, Input::Order { ability: Some((link, _)), .. } if rec.abilities.get(*link as usize).is_some_and(|a| *a == rec.ability(u).ability))).last().map_or(u.at, |x| x.0)
}
fn union(mut all: Vec<(Tick, Tick)>) -> Vec<(Tick, Tick)> {
    all.sort_unstable();
    let mut out: Vec<(Tick, Tick)> = Vec::new();
    for s in all { match out.last_mut() { Some(l) if s.0 <= l.1 => l.1 = l.1.max(s.1), _ => out.push(s) } }
    out
}
/// What a blow that killed had more than was needed: `attempted` is told before the victim's armor, so its share that went in is taken from what
/// remained in full of the same blow's own numbers when it did not kill.
pub fn excess(c: &Context, d: &DamageEvent) -> f32 {
    if !d.killed { return 0.0 }
    let rec = c.rec;
    let from = rec.damage.partition_point(|x| x.tick + ticks(c.set.armor_window) < d.tick);
    let share = rec.damage[from..].iter().take_while(|x| x.tick <= d.tick).filter(|x| x.victim == d.victim && !x.killed && x.attempted > 0.0 && x.amount + x.absorbed > 0.0).last().map_or(1.0, |x| (x.amount + x.absorbed) / x.attempted);
    (d.attempted * share - d.amount - d.absorbed).max(0.0)
}

pub fn tell(c: &Context, out: &mut Report) {
    let (rec, judge) = (c.rec, Judge::new(c));
    let presses: Vec<Press> = judge.presses.iter().map(|(u, from, until)| judge.judge(u, *from, *until, out)).collect();
    // another command at the place of one that has just been pressed, which does nothing by itself (its cancelling), is no press of its own
    let more: Vec<bool> = presses.iter().map(|x| x.verdict == Verdict::Unjudged && presses.iter().any(|y| y.player == x.player && y.slot == x.slot && y.ability != x.ability && y.at < x.at && x.at - y.at <= ticks(c.set.press_window))).collect();
    let mut k = 0;
    let presses: Vec<Press> = presses.into_iter().filter(|_| { k += 1; !more[k - 1] }).collect();
    let missed = missed(&judge, &presses, out);

    let mut damage = [[0.0f64; 2]; 10];
    for d in rec.damage.iter().filter(|d| d.hero && index(d.victim_player).is_some() && rec.team(d.player) != rec.team(d.victim_player)) { if let Some(k) = index(d.player) { let more = excess(c, d) as f64; damage[k][0] += more; damage[k][1] += more + (d.amount + d.absorbed) as f64 } }
    // control during which nobody of the side did anything to who was held
    let mut idle = [[0.0f64; 2]; 10];
    for e in rec.control.iter().filter(|e| e.end > e.start) { if let Some(k) = index(e.source) {
        let long = seconds(e.end - e.start);
        idle[k][1] += long;
        let used = rec.damage[rec.damage.partition_point(|d| d.tick < e.start)..].iter().take_while(|d| d.tick <= e.end + SECOND / 2).any(|d| d.hero && d.victim_player == e.target && index(d.player).is_some() && rec.team(d.player) == rec.team(e.source) && d.player != e.source);
        if !used { idle[k][0] += long }
    } }
    let of = |p: u8| presses.iter().filter(move |x| x.player == p && x.fight.is_some() && x.verdict != Verdict::Unjudged);
    let share = |p: u8, what: &dyn Fn(&Press) -> bool| (of(p).count() >= 5).then(|| percent(of(p).filter(|x| what(x)).count() as f64, of(p).count() as f64)).flatten();
    out.players(M, Outline { id: "excess_damage", title: "Лишний урон", about: "Доля урона героям сверх того, что было нужно для убийства последним ударом.", unit: Unit::Percent, better: Better::Less, main: false }, |p| percent(damage[p as usize - 1][0], damage[p as usize - 1][1]));
    out.players(M, Outline { id: "control_unused", title: "Контроль без продолжения", about: "Доля секунд контроля, за которые никто из союзников не ударил удержанную цель.", unit: Unit::Percent, better: Better::Less, main: true }, |p| (idle[p as usize - 1][1] >= 5.0).then(|| percent(idle[p as usize - 1][0], idle[p as usize - 1][1])).flatten());
    out.players(M, Outline { id: "presses_empty", title: "Кнопки впустую", about: "Доля способностей в боях, которые никого не задели и никого не вылечили. Считаются только те, чьё действие видно по записи.", unit: Unit::Percent, better: Better::Less, main: true }, |p| share(p, &|x| x.verdict == Verdict::Empty));
    out.players(M, Outline { id: "presses_few", title: "Кнопки не в свой момент", about: "Доля способностей по площади, которые задели вдвое меньше врагов, чем можно было за несколько секунд до или после, и лечения, ушедшие больше чем наполовину в полное здоровье.", unit: Unit::Percent, better: Better::Less, main: false }, |p| share(p, &|x| x.verdict == Verdict::Few));
    out.players(M, Outline { id: "ultimates_good", title: "Удачных героических", about: "Доля героических, после которых задетые погибли, раненый союзник выжил или задето было столько, сколько вообще было рядом.", unit: Unit::Percent, better: Better::More, main: true }, |p| { let all: Vec<_> = presses.iter().filter(|x| x.player == p && x.heroic && x.verdict != Verdict::Unjudged).collect(); (!all.is_empty()).then(|| percent(all.iter().filter(|x| x.verdict == Verdict::Good).count() as f64, all.len() as f64)).flatten() });
    out.players(M, Outline { id: "ultimates_missed", title: "Упущено героических", about: "Сколько раз в проигранном бою героическая была готова, для неё был хороший момент, а её не нажали.", unit: Unit::Count, better: Better::Less, main: true }, |p| rec.heroic(p).map(|_| missed.iter().filter(|x| x.player == p).count() as f64));

    for x in presses.iter().filter(|x| x.heroic && matches!(x.verdict, Verdict::Empty | Verdict::Overlapped | Verdict::Few)) {
        let title = match x.verdict { Verdict::Empty => "Героическая впустую", Verdict::Overlapped => "Героическая поверх чужого контроля", _ => "Героическая не в свой момент" };
        let team = rec.team(x.player).unwrap_or(0) + 1;
        out.moments.push(Moment { id: "ultimate_wasted".into(), module: M, at: x.at, until: x.at, team, players: vec![x.player], place: Some(rec.hero(x.player, x.at).at), title: title.into(), detail: format!("{}: {}.", c.name(x.player), x.why), weight: if x.verdict == Verdict::Empty { 3.0 } else { 2.0 }, values: [("hit".to_owned(), x.gave.hit.len() as f64), ("best".to_owned(), x.best as f64)].into() });
    }
    for x in &missed {
        let team = rec.team(x.player).unwrap_or(0) + 1;
        out.moments.push(Moment { id: "ultimate_missed".into(), module: M, at: x.at, until: x.at, team, players: vec![x.player], place: Some(rec.hero(x.player, x.at).at), title: "Здесь была героическая".into(), detail: format!("{}: {}.", c.name(x.player), x.why), weight: 1.0 + x.reach as f64, values: [("reach".to_owned(), x.reach as f64)].into() });
    }
    // all of the ultimates, of the others what went wrong
    out.presses = presses.into_iter().filter(|x| x.heroic || x.fight.is_some() && matches!(x.verdict, Verdict::Empty | Verdict::Overlapped | Verdict::Few)).collect();
    out.missed_presses = missed;
}

fn missed(judge: &Judge, presses: &[Press], out: &Report) -> Vec<Missed> {
    let (c, rec) = (judge.c, judge.c.rec);
    let mut all = Vec::new();
    for player in 1..=10u8 {
        let Some((since, ability)) = rec.heroic(player) else { continue };
        let Some(can) = judge.can.get(&(player, ability)).copied().filter(|c| c.damage || c.control || c.heal) else { continue };
        let (a, team) = (&rec.source.catalog.abilities[ability], rec.team(player).unwrap_or(0) as usize);
        // as many as it usually hits when this player does press it; an area is worth it from two on
        let mut usual: Vec<f64> = presses.iter().filter(|p| p.player == player && p.heroic && !p.gave.hit.is_empty()).map(|p| p.gave.hit.len() as f64).collect();
        usual.sort_by(f64::total_cmp);
        let wanted = (median(&usual).unwrap_or(1.0).ceil() as u32).max(if a.radius > 0.0 && a.radius < 100.0 { 2 } else { 1 });
        for (k, f) in out.fights.iter().enumerate().filter(|(_, f)| f.large && f.until > since && f.players.contains(&player)) {
            // a fight won without it: it was kept, not missed
            if f.deaths[team] <= f.deaths[1 - team] || presses.iter().any(|p| p.player == player && p.heroic && p.fight == Some(k as u32)) { continue }
            let ready = |t: Tick| t >= since && rec.hero(player, t).alive && rec.heroic_ready(player, ability, t) && !judge.held(player, t);
            let mut found: Option<Missed> = None;
            if can.heal {
                for d in rec.deaths().filter(|d| (f.from..=f.until + ticks(c.set.fight_pause)).contains(&d.0) && d.1 != player && rec.team(d.1) == rec.team(player)) {
                    let t = d.0.saturating_sub(ticks(1.5)).max(f.from);
                    let reach = if a.range >= 100.0 || a.range <= 0.0 { a.radius.min(100.0) } else { a.range + if a.radius < 100.0 { a.radius } else { 0.0 } };
                    if reach > 0.0 && ready(t) && far(rec.hero(player, t).at, rec.hero(d.1, t).at) <= reach { found = Some(Missed { at: t, player, ability: a.ability.clone(), fight: k as u32, reach: 1, saves: Some(d.1), aim: Some(d.1), why: format!("готовой героической мог лечить: {} погиб(ла) в её досягаемости", c.name(d.1)) }); break }
                }
            }
            if can.damage || can.control {
                // the moment lasted: one that is there and gone in the same second nobody would have used
                let mut run = (0u32, 0u32);
                for t in (f.from..=f.until).step_by(4) {
                    let n = if ready(t) { judge.reach(player, ability, can, t) } else { 0 };
                    run = if n >= wanted { (run.0 + 1, run.1.max(n)) } else { (0, 0) };
                    if run.0 >= SECOND / 4 && found.as_ref().is_none_or(|m| m.saves.is_none() && m.reach < run.1) {
                        found = Some(Missed { at: t + 4 - 4 * run.0, player, ability: a.ability.clone(), fight: k as u32, reach: run.1, saves: None, aim: judge.aim(player, ability, can, t), why: if a.radius > 0.0 && a.radius < 100.0 { format!("героическая была готова и накрывала врагов: {}", run.1) } else { "героическая была готова, враг стоял в её досягаемости".into() } });
                    }
                }
            }
            all.extend(found);
        }
    }
    all.sort_by_key(|m| (m.at, m.player));
    all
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
