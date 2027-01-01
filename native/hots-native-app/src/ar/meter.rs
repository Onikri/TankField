use super::{egui, Color32, Engine, View};
use hots_play::play::{combat, live::Command};
use std::collections::BTreeMap;

// Effects can carry extra suffixes (e.g. RighteousnessExpirationDamage)
// and omit the hero prefix used by the button catalog.
fn effect_label(id: &str, hero: &str) -> &'static str {
    if id.starts_with("RegenGlobe") {
        return "Сфера регенерации";
    }
    if id.contains("BasicAttack") || id.ends_with("WeaponDamage") || id.ends_with("BasicAttackDamage") {
        return "Автоатака";
    }
    let mut stem = id;
    while stem.len() >= 4 {
        for key in [stem.to_owned(), format!("{hero}{stem}")] {
            if let Some(name) = crate::game_ui_catalog::ability_name(&key)
                .or_else(|| crate::game_ui_catalog::talent(&key).map(|t| t.name.as_str()))
                .filter(|name| !name.is_empty())
            {
                return name;
            }
        }
        let Some((end, _)) = stem
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_ascii_uppercase())
        else {
            break;
        };
        stem = &stem[..end];
    }
    if id.starts_with("ElDruinsMight") {
        "Мощь Эл’друина"
    } else if id.starts_with("Righteousness") {
        "Праведность"
    } else if id.contains("DivineStar") {
        "Божественная звезда"
    } else if id.is_empty() {
        "Без эффекта"
    } else {
        "Прочий эффект"
    }
}

#[derive(Default, Clone)]
struct Score {
    start: u32,
    end: u32,
    totals: [f32; 5],
    effects: BTreeMap<String, [f32; 2]>,
    targets: BTreeMap<u32, [f32; 2]>,
}
impl Score {
    fn seconds(&self) -> f32 {
        self.end.saturating_sub(self.start) as f32 / 16.
    }
    fn rate(&self, i: usize) -> f32 {
        self.totals[i] / self.seconds().max(1. / 16.)
    }
    fn count(&mut self, h: &combat::Hit, out: bool, incoming: bool) {
        if out {
            self.totals[if h.heal { 2 } else { 0 }] += h.amount;
            if self.effects.len() < 128 || self.effects.contains_key(&h.effect) {
                self.effects.entry(h.effect.clone()).or_default()[h.heal as usize] += h.amount;
            }
            if self.targets.len() < 256 || self.targets.contains_key(&h.victim) {
                self.targets.entry(h.victim).or_default()[h.heal as usize] += h.amount;
            }
        }
        if incoming {
            self.totals[if h.heal { 3 } else { 1 }] += h.amount;
            self.totals[4] += h.absorbed;
        }
    }
}
#[derive(Default)]
pub(super) struct Meter {
    open: bool,
    running: bool,
    player: u8,
    tag: u32,
    hero: String,
    icons:BTreeMap<&'static str,egui::TextureId>,
    labels: BTreeMap<String, &'static str>,
    last: u32,
    score: Score,
    previous: Option<Score>,
    dummies: BTreeMap<u32, Score>,
    owner: u8,
    armor: i32,
    hp: i32,
    reset: u32,
    pub request: bool,
}
impl Meter {
    pub(super) fn load_icons(&mut self,ctx:&egui::Context,assets:&mut crate::runtime_ui_assets::RuntimeUiAssets){
        if !self.open{return}
        for &name in self.labels.values(){
            if self.icons.contains_key(name){continue}
            if let Some(id)=crate::game_ui_catalog::icon_by_label(name).and_then(|path|assets.texture(ctx,path)){
                self.icons.insert(name,id);
            }
        }
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"icons":self.icons.len(),"effects":self.score.effects,"running":self.running,"player":self.player,"seconds":self.score.seconds(),"totals":self.score.totals,"dummies":self.dummies.iter().map(|(tag,s)|(*tag,s.totals)).collect::<Vec<_>>()})
    }
}
pub(super) fn show(ui: &mut egui::Ui, engine: &mut Engine, v: &View) {
    let ctx = ui.ctx();
    let seen = engine.seen();
    let tick = seen.at;
    let can_place = engine.sandbox && !crate::engine_room::is_in(engine);
    let mut m = std::mem::take(&mut engine.ar.meter);
    let mut toggle=std::mem::take(&mut m.request) || (!ctx.wants_keyboard_input() && ctx.input(|i|i.events.iter().any(|e|matches!(e,egui::Event::Key{key:egui::Key::F9,pressed:true,repeat:false,modifiers,..} if modifiers.is_none()))));
    if m.reset == 0 {
        m.reset = 5;
        m.hp = 5000;
    }
    let selected = engine
        .tactics
        .unit
        .map(|u| u.0)
        .and_then(|tag| {
            seen.units
                .iter()
                .find(|u| u.tag == tag && (1..=10).contains(&u.player))
        })
        .or_else(|| {
            seen.units
                .iter()
                .find(|u| u.tag == seen.heroes[1] && u.tag != 0)
        });
    let selected = selected.or_else(|| {
        let tag = crate::engine_ui::hero_of_player(engine, 1)?;
        seen.units.iter().find(|u| u.tag == tag)
    });
    let dummy = |u: &&hots_play::play::surface::look::Unit| {
        u.alive
            && seen
                .kinds
                .get(&u.kind)
                .is_some_and(|k| k == "TargetHeroDummy")
    };
    let targets: Vec<_> = seen.units.iter().filter(dummy).collect();
    let rewind = tick < m.last || engine.seeking.is_some();
    m.last = tick;
    if rewind {
        m.running = false;
        m.dummies.clear();
    }
    let owner = if m.running {
        m.player
    } else {
        selected.map_or(0, |u| u.player)
    };
    if m.owner != owner {
        m.dummies.clear();
        m.owner = owner;
    }
    m.dummies
        .retain(|tag, _| targets.iter().any(|u| u.tag == *tag));
    for u in &targets {
        m.dummies.entry(u.tag).or_default();
    }
    let hits = combat::meter(m.running || !targets.is_empty());
    if !rewind {
        for h in hits {
            if m.running && h.tick >= m.score.start {
                m.score.count(
                    &h,
                    h.source == m.tag || h.player == m.player,
                    h.victim == m.tag,
                );
            }
            if (h.player == owner
                || selected.is_some_and(|u| u.player == owner && u.tag == h.source))
                && owner != 0
                && targets.iter().any(|u| u.tag == h.victim)
            {
                let s = m.dummies.entry(h.victim).or_default();
                if s.end == 0 || h.tick.saturating_sub(s.end) > m.reset * 16 {
                    *s = Score {
                        start: h.tick,
                        ..Default::default()
                    };
                }
                s.end = h.tick;
                s.count(&h, false, true);
            }
        }
    }
    if m.running {
        m.score.end = tick;
    }
    for u in &targets {
        let Some(mut pos) = v.at(u.at) else { continue };
        pos.y -= if v.pose.view().pitch>1.56 { 30. } else { (v.whole.height() * 0.27).clamp(78., 178.) };
        if !v.shown.contains(pos) {
            continue;
        }
        let mut text = "Манекен".to_owned();
        if let Some(s) = m.dummies.get(&u.tag).filter(|s| s.end != 0) {
            let t = s.seconds().max(1.);
            let d = s.totals[1];
            let h = s.totals[3];
            text = format!("{d:.0} урона  ·  {:.0} DPS  ·  {:.1} с", d / t, s.seconds());
            if h > 0. {
                text += &format!("\n{h:.0} лечения  ·  {:.0} HPS", h / t);
            }
            if m.armor != 0 || m.hp != 5000 {
                text += &format!(
                    "\nРасчёт HP  {:.0}",
                    (m.hp as f32 - d * (1. - m.armor as f32 / 100.) + h).clamp(0., m.hp as f32)
                );
            }
        }
        let p = ui.painter().with_clip_rect(v.shown);
        let g = p.layout_no_wrap(text, egui::FontId::proportional(13.), Color32::WHITE);
        let r = egui::Rect::from_center_size(pos, g.size());
        p.rect_filled(
            r.expand2(egui::vec2(7., 4.)),
            5.,
            Color32::from_black_alpha(212),
        );
        p.galley(r.min, g, Color32::WHITE);
    }
    if m.open {
        let mut open = true;
        egui::Window::new("Боевой счётчик")
            .id(egui::Id::new("combat-meter"))
            .order(egui::Order::Foreground)
            .open(&mut open)
            .default_pos(egui::pos2(
                ctx.content_rect().right() - 326.,
                v.shown.top() + 74.,
            ))
            .default_width(302.)
            .resizable(false)
            .show(ctx, |ui| {
                let s = &m.score;
                ui.horizontal(|ui| {
                    if ui
                        .button(if m.running {
                            "Стоп  F9"
                        } else {
                            "Начать  F9"
                        })
                        .clicked()
                    {
                        toggle = true;
                    }
                    ui.strong(format!("{:.1} с", s.seconds()));
                    if m.player != 0 {
                        ui.label(format!("Игрок {}", m.player));
                    }
                });
                if selected.is_none() && !m.running {
                    ui.label("Выберите героя для замера");
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .max_height((ctx.content_rect().height() - 148.).clamp(96., 460.))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::Grid::new("meter-values")
                            .min_col_width(46.)
                            .striped(true)
                            .show(ui, |ui| {
                                ui.weak("Показатель");
                                ui.weak("Всего");
                                ui.weak("В сек.");
                                ui.end_row();
                                for (i, label) in [
                                    "Урон нанесён",
                                    "Урон получен",
                                    "Лечение выдано",
                                    "Лечение получено",
                                    "Поглощено",
                                ]
                                .iter()
                                .enumerate()
                                {
                                    ui.label(*label);
                                    ui.monospace(format!("{:.0}", s.totals[i]));
                                    ui.monospace(format!("{:.1}", s.rate(i)));
                                    ui.end_row();
                                }
                            });
                        if let Some(old) = &m.previous {
                            ui.separator();
                            ui.strong(format!("Прошлый замер · {:.1} с", old.seconds()));
                            ui.label(format!(
                                "Урон   {:.0}   ·   {:.1} в сек.",
                                old.totals[0],
                                old.rate(0)
                            ));
                            ui.label(format!(
                                "Лечение   {:.0}   ·   {:.1} в сек.",
                                old.totals[2],
                                old.rate(2)
                            ));
                        }
                        ui.collapsing("По способностям и целям", |ui| {
                            let totals = |n: &[f32; 2]| match (n[0] > 0., n[1] > 0.) {
                                (true, true) => format!("{:.0} урона / {:.0} лечения", n[0], n[1]),
                                (_, true) => format!("{:.0} лечения", n[1]),
                                _ => format!("{:.0} урона", n[0]),
                            };
                            let mut rows = BTreeMap::<&str,([f32;2],Vec<&str>)>::new();
                            for (k,n) in &s.effects {
                                let label=*m.labels.entry(k.clone()).or_insert_with(||effect_label(k,&m.hero));
                                let row=rows.entry(label).or_default();
                                row.0[0]+=n[0];row.0[1]+=n[1];row.1.push(k);
                            }
                            let mut rows=rows.into_iter().collect::<Vec<_>>();
                            rows.sort_by(|(_, (a,_)),(_, (b,_))|(b[0]+b[1]).total_cmp(&(a[0]+a[1])));
                            for (label,(n,keys)) in rows {
                                ui.horizontal(|ui|{
                                    if let Some(id)=m.icons.get(label){
                                        ui.add(egui::Image::new((*id,egui::Vec2::splat(30.))).corner_radius(5.));
                                    }else{
                                        let (r,_)=ui.allocate_exact_size(egui::Vec2::splat(30.),egui::Sense::hover());
                                        let healing=n[1]>n[0];
                                        let col=if healing {Color32::from_rgb(35,139,103)}else{Color32::from_rgb(170,64,53)};
                                        ui.painter().rect_filled(r,5.,col);
                                        ui.painter().text(r.center(),egui::Align2::CENTER_CENTER,if healing{"+"}else{"↗"},egui::FontId::proportional(21.),Color32::WHITE);
                                    }
                                    ui.vertical(|ui|{
                                        ui.strong(label);
                                        ui.small(totals(&n));
                                    });
                                }).response.on_hover_text(keys.join("\n"));
                            }
                            ui.separator();
                            ui.strong("Цели");
                            for (tag, n) in &s.targets {
                                let n = totals(n);
                                let name = seen
                                    .units
                                    .iter()
                                    .find(|u| u.tag == *tag)
                                    .and_then(|u| seen.kinds.get(&u.kind))
                                    .map_or("Цель", String::as_str);
                                ui.label(format!("{name} #{tag}   {n}"));
                            }
                        });
                        if can_place {
                            ui.collapsing("Манекены", |ui| {
                                ui.label("Выберите тип и нажмите на карту");
                                ui.small(
                            "Учитываются попадания выбранного игрока. ПКМ завершает расстановку.",
                        );
                                let blue = selected.is_none_or(|u| u.player <= 5);
                                ui.horizontal(|ui| {
                                    for (label, ally) in [("Противник", false), ("Союзник", true)]
                                    {
                                        if ui.button(label).clicked() {
                                            engine.tactics.placing =
                                                Some(crate::engine_ui::Aim::Unit {
                                                    kind: "TargetHeroDummy".into(),
                                                    player: if blue == ally { 11 } else { 12 },
                                                });
                                        }
                                    }
                                });
                                if ui.button("Снизить HP союзных до 20%").clicked()
                                {
                                    for u in &targets {
                                        if (u.player == 11 && blue) || (u.player == 12 && !blue) {
                                            engine.send(Command::Vitals {
                                                unit: u.tag,
                                                life: u.life_max * 0.2,
                                                energy: u.energy,
                                            });
                                        }
                                    }
                                }
                                ui.add(egui::Slider::new(&mut m.reset, 2..=20).text("Пауза, с"));
                                ui.small("Новая серия с первого попадания после паузы");
                                ui.separator();
                                ui.label("Модель цели");
                                ui.add(egui::Slider::new(&mut m.hp, 500..=30000).text("HP"));
                                ui.add(egui::Slider::new(&mut m.armor, -25..=75).text("Броня"));
                                ui.small(
                            "Оценка остатка HP при постоянной броне. На игровой урон не влияет.",
                        );
                                if ui.button("Сбросить серии").clicked() {
                                    m.dummies.clear();
                                }
                            });
                        }
                    });
            });
        m.open = open;
        if !open {
            m.running = false;
        }
    }
    if toggle {
        m.open = true;
        if m.running {
            m.running = false;
        } else if let Some(u) = selected {
            if m.score.seconds() > 0. {
                m.previous = Some(m.score.clone());
            }
            m.score = Score {
                start: tick,
                end: tick,
                ..Default::default()
            };
            m.dummies.clear();
            let kind = seen.kinds.get(&u.kind);
            m.hero = engine
                .tactics
                .hero_of(kind)
                .or(kind)
                .cloned()
                .unwrap_or_default();
            m.labels.clear();
            m.tag = u.tag;
            m.player = u.player;
            m.running = true;
            drop(combat::meter(true));
        }
    }
    engine.ar.meter = m;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn russian_effects() {
        for (id, hero) in [
            ("ElDruinsMightDamage", "Tyrael"),
            ("RighteousnessExpirationDamage", "Tyrael"),
            ("AnduinDivineStarHeal", "Anduin"),
            ("RegenGlobePickupPercentModifyCreateHealer", ""),
        ] {
            let name = effect_label(id, hero);
            assert_ne!(name, "Прочий эффект");
            assert!(name.chars().any(|c| ('А'..='я').contains(&c)));
        }
    }

    #[test]
    fn previous_keeps_damage_and_healing() {
        let mut score = Score {
            end: 32,
            ..Default::default()
        };
        for (heal, amount) in [(true, 20.), (false, 60.)] {
            score.count(
                &combat::Hit {
                    tick: 16,
                    victim: 1,
                    source: 2,
                    player: 1,
                    heal,
                    amount,
                    absorbed: 0.,
                    effect: "AnduinDivineStar".into(),
                },
                true,
                false,
            );
        }
        let old = std::mem::take(&mut score);
        assert_eq!((old.rate(0), old.rate(2)), (30., 10.));
        assert_eq!(old.effects["AnduinDivineStar"], [60., 20.]);
        assert_eq!(score.totals, [0.; 5]);
    }
}
