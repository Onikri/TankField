//! The skins of the heroes: which ones the game's data has, and the choice of one in the client's lists. What is chosen is put on at once, the
//! hero goes on where he stands (`Command::Skin`).

use crate::egui::{self, Align2, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use crate::engine_ui::{self, answers, hero_index, hero_of_player, in_the_background, HEROES};
use crate::engine_view::{Engine, Stage};
use crate::{ui::kit, NativeApp};
use egui_phosphor::regular as icons;
use hots_play::play::live::Command;
use hots_play::play::surface::{
    look::{Answer, Ask},
    Shared,
};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SKINS: u32 = 64; // c_gameCatalogSkin
/// The link the script has for a hero without a skin (heroeslib.galaxy, DataInitializeSkinData).
const PLAIN: &str = "Default";

#[derive(Clone, Debug)]
pub struct Skin {
    /// Its link in the data; empty: the plain one.
    pub id: String,
    pub name: String,
    /// The game's picture of its colour.
    swatch: String,
}
/// A skin and its colours, the skin itself first.
type Family = Vec<Skin>;

/// What a player's hero shall become.
#[derive(Clone, Debug)]
struct Wish {
    player: u8,
    /// The client's number of the hero.
    hero: usize,
    skin: String,
}
struct Change {
    wish: Wish,
    /// The hero that goes, and whether the camera went with him.
    old: Option<u32>,
    followed: bool,
    since: Instant,
    /// The loop the new one was seen at first.
    stood: Option<u32>,
}
/// So many loops after he stands he has his talents, his life and what his quests have counted: `arrive` of play/live.rs waits 7 and one for
/// every talent. The next change takes all that from him, so it comes after them.
const DRESSED: u32 = 16;
#[derive(Default)]
pub struct Wardrobe {
    /// By the hero's name in the data.
    known: HashMap<String, Arc<Vec<Family>>>,
    to_come: Option<(String, Receiver<Vec<Family>>)>,
    worn: [Option<String>; 11],
    asked: Option<(u64, u8)>,
    asked_at: Option<Instant>,
    /// One change at a time: a hero is made anew within some loops, and what is wished meanwhile comes after it.
    change: Option<Change>,
    next: Option<Wish>,
}
impl Wardrobe {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "worn": self.worn.iter().enumerate().filter_map(|(player, skin)| Some((player.to_string(), skin.clone()?))).collect::<HashMap<_, _>>(),
            "known": self.known.iter().map(|(hero, families)| (hero.clone(), families.iter().map(|family| family.iter().map(|skin| format!("{}={}", skin.id, skin.name)).collect::<Vec<_>>()).collect::<Vec<_>>())).collect::<HashMap<_, _>>(),
            "change": self.change.as_ref().map(|change| format!("{:?}", change.wish)),
        })
    }
}

/// The lists as the script goes through them (heroeslib.galaxy, DataHeroesAddHeroSkinIDToDataTable): the hero's `SkinArray`, of each skin the
/// `VariationArray` and so on; the colours of the plain skin are the hero's own `VariationArray`.
fn read(shared: &Shared, hero: &str) -> Option<Vec<Family>> {
    let field = |catalog: u32, entry: &str, name: &str| Ask::Field(catalog, entry.to_owned(), name.to_owned());
    let texts = |asks: Vec<Ask>| -> Option<Vec<String>> { answers(shared, asks)?.into_iter().map(|answer| if let Answer::Text(text) = answer { Some(text) } else { None }).collect() };
    let numbers = |asks: Vec<Ask>| -> Option<Vec<i32>> { answers(shared, asks)?.into_iter().map(|answer| if let Answer::Number(number) = answer { Some(number) } else { None }).collect() };
    let list = |catalog: u32, entry: &str, name: &str, count: i32| (0..count).map(|k| field(catalog, entry, &format!("{name}[{k}]"))).collect::<Vec<_>>();

    let counts = numbers(["VariationArray", "SkinArray"].map(|name| Ask::Count(HEROES, hero.to_owned(), name.to_owned())).into())?;
    let swatch = texts(vec![field(HEROES, hero, "VariationIcon")])?.remove(0);
    let mut families = vec![vec![Skin { id: String::new(), name: "Обычный облик".to_owned(), swatch }]];
    // what is still to be read, with its family
    let mut open: Vec<(usize, String)> = texts(list(HEROES, hero, "VariationArray", counts[0]))?.into_iter().map(|id| (0, id)).collect();
    for id in texts(list(HEROES, hero, "SkinArray", counts[1]))? {
        families.push(Vec::new());
        open.push((families.len() - 1, id));
    }
    // some lists name skins the data does not have
    let Answer::List(there) = answers(shared, vec![Ask::Entries(SKINS)])?.remove(0) else { return None };
    let there: HashSet<String> = there.into_iter().collect();
    let mut met = HashSet::new();
    while !open.is_empty() {
        open.retain(|(_, id)| there.contains(id) && met.insert(id.clone()));
        let told = texts(open.iter().flat_map(|(_, id)| [field(SKINS, id, "VariationIcon"), field(SKINS, id, "Name")]).collect())?;
        let names = texts(told.iter().skip(1).step_by(2).map(|key| Ask::Text(key.clone())).collect())?;
        let counts = numbers(open.iter().map(|(_, id)| Ask::Count(SKINS, id.clone(), "VariationArray".to_owned())).collect())?;
        for (((family, id), told), name) in open.iter().zip(told.chunks_exact(2)).zip(names) {
            let name = if name.is_empty() { id.clone() } else { name };
            families[*family].push(Skin { id: id.clone(), name, swatch: told[0].clone() });
        }
        let children = open.iter().zip(&counts).flat_map(|((_, id), count)| list(SKINS, id, "VariationArray", *count)).collect();
        let of = open.iter().zip(&counts).flat_map(|((family, _), count)| std::iter::repeat_n(*family, (*count).max(0) as usize));
        open = of.zip(texts(children)?).collect();
    }
    families.retain(|family| !family.is_empty());
    Some(families)
}

/// The name in the data of the hero with this number in the client's list.
fn name_of(engine: &Engine, hero: usize) -> Option<String> {
    engine_ui::in_the_data(engine, hero).map(|hero| hero.id.clone())
}
/// The skins of a hero, as soon as they are read.
fn skins(engine: &mut Engine, hero: usize) -> Option<Arc<Vec<Family>>> {
    let name = name_of(engine, hero)?;
    if let Some(known) = engine.tactics.wardrobe.known.get(&name) {
        return Some(known.clone());
    }
    if engine.tactics.wardrobe.to_come.is_none() {
        let of = name.clone();
        engine.tactics.wardrobe.to_come = Some((name, in_the_background(engine, move |shared| read(shared, &of))));
    }
    None
}
/// The skin this player's hero has on, or is to have.
fn worn(engine: &Engine, player: u8, hero: usize) -> Option<&str> {
    let wardrobe = &engine.tactics.wardrobe;
    let wish = wardrobe.next.as_ref().into_iter().chain(wardrobe.change.as_ref().map(|change| &change.wish)).find(|wish| wish.player == player);
    match wish {
        Some(wish) => (wish.hero == hero).then_some(&*wish.skin),
        None if hero_index(engine, player) == hero => wardrobe.worn.get(usize::from(player))?.as_deref(),
        None => None,
    }
}

pub fn wear(engine: &mut Engine, player: u8, hero: usize, skin: &str) {
    if engine.sandbox && engine.stage == Stage::Running {
        engine.tactics.wardrobe.next = Some(Wish { player, hero, skin: skin.to_owned() });
    }
}
fn begin(engine: &mut Engine, wish: Wish) {
    let old = hero_of_player(engine, wish.player);
    let followed = old.is_some() && engine.focus == old;
    if hero_index(engine, wish.player) != wish.hero {
        engine_ui::pick(engine, wish.player.into(), wish.hero, Some(&wish.skin));
    } else if engine.seen().units.iter().any(|unit| Some(unit.tag) == old && !unit.alive) {
        engine.refused = Some(("Герой погиб: облик можно сменить, когда он возродится".to_owned(), Instant::now()));
        return;
    } else {
        engine_ui::keep_the_ai_away(engine, wish.player);
        engine.send(Command::Skin { player: wish.player, skin: wish.skin.clone() });
    }
    engine.tactics.wardrobe.change = Some(Change { wish, old, followed, since: Instant::now(), stood: None });
}
pub fn go_on(engine: &mut Engine) {
    match engine.tactics.wardrobe.to_come.as_ref().map(|(_, families)| families.try_recv()) {
        Some(Ok(families)) => {
            if let Some((hero, _)) = engine.tactics.wardrobe.to_come.take() {
                engine.tactics.wardrobe.known.insert(hero, Arc::new(families));
            }
        }
        Some(Err(TryRecvError::Disconnected)) => engine.tactics.wardrobe.to_come = None,
        _ => {}
    }
    if let Some((ask, player)) = engine.tactics.wardrobe.asked {
        if let Some(answer) = engine.told(ask) {
            engine.tactics.wardrobe.asked = None;
            if let (Answer::List(told), Some(worn)) = (answer, engine.tactics.wardrobe.worn.get_mut(usize::from(player))) {
                *worn = told.into_iter().next().map(|skin| if skin == PLAIN { String::new() } else { skin });
            }
        }
    }
    let playing = engine.playing;
    if let Some(change) = &mut engine.tactics.wardrobe.change {
        if !playing {
            change.since = Instant::now(); // a new hero comes only as the match goes on
        }
        let (player, old, followed, stood, long) = (change.wish.player, change.old, change.followed, change.stood, change.since.elapsed() > Duration::from_secs(5));
        let (now, at) = (hero_of_player(engine, player), engine.seen().at);
        let stands = now.is_some() && now != old;
        if stands && stood.is_none() {
            if followed {
                engine.focus = now;
            }
            if let Some(change) = &mut engine.tactics.wardrobe.change {
                change.stood = Some(at);
            }
        }
        // before that loop: the match was taken back
        if stands && stood.is_some_and(|stood| at >= stood + DRESSED || at < stood) || long {
            engine.tactics.wardrobe.change = None;
            ask(engine, player);
        }
    }
    if engine.tactics.wardrobe.change.is_none() {
        if let Some(wish) = engine.tactics.wardrobe.next.take() {
            begin(engine, wish);
        }
    }
}
fn ask(engine: &mut Engine, player: u8) {
    let ask = engine.ask(Ask::Worn(player));
    (engine.tactics.wardrobe.asked, engine.tactics.wardrobe.asked_at) = (Some((ask, player)), Some(Instant::now()));
}

/// The skins of a hero to choose from, for this player. True: back to the heroes.
pub fn page(ui: &mut egui::Ui, app: &mut NativeApp, player: u32, hero: usize) -> bool {
    let p = kit::pal(ui);
    let player = player as u8;
    let mut back = false;
    ui.horizontal(|ui| {
        back = kit::icon_button_sized(ui, icons::ARROW_LEFT, 28.0, false, true, "К списку героев", None, None).clicked();
        let name = crate::hero_catalog::hero(hero).map(|hero| hero.name.as_str()).unwrap_or_default();
        ui.label(kit::semibold(name, 14.0));
    });
    let Some(engine) = &mut app.engine else { return back };
    let wardrobe = &engine.tactics.wardrobe;
    if wardrobe.asked.is_none() && wardrobe.asked_at.is_none_or(|at| at.elapsed() > Duration::from_millis(300)) {
        ask(engine, player);
    }
    let families = skins(engine, hero);
    let on = worn(engine, player, hero).map(str::to_owned);
    if !engine.playing && engine.tactics.wardrobe.change.is_some() {
        ui.label(RichText::new("Пауза: облик сменится, когда матч пойдёт").size(12.0).color(p.text_secondary));
    }
    ui.add_space(4.0);
    let Some(families) = families else {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(14.0));
            ui.label(RichText::new("Читаю облики…").color(p.text_secondary));
        });
        return back;
    };
    let mut chosen = None;
    egui::ScrollArea::vertical().max_height(400.0).min_scrolled_height(400.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for family in families.iter() {
            const SIDE: f32 = 18.0;
            const STEP: f32 = 24.0;
            let several = family.len() > 1;
            let here = on.as_ref().and_then(|on| family.iter().position(|skin| skin.id == *on));
            let (row, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), if several { 52.0 } else { 32.0 }), Sense::click());
            let place = |k: usize| Rect::from_min_size(Pos2::new(row.left() + 10.0 + STEP * k as f32, row.top() + 27.0), Vec2::splat(SIDE));
            let colours: Vec<_> = (0..if several { family.len() } else { 0 }).map(|k| ui.interact(place(k).expand(3.0), response.id.with(k), Sense::click())).collect();
            let over = colours.iter().position(|colour| colour.hovered());
            if here.is_some() || response.hovered() || over.is_some() {
                ui.painter().rect_filled(row, 5.0, if here.is_some() { p.accent_soft } else { p.control_hover });
            }
            // the name is that of the colour under the pointer, else of the one that is on
            let named = over.or(here).unwrap_or(0);
            kit::line(ui.painter(), Pos2::new(row.left() + 10.0, row.top() + if several { 14.0 } else { 16.0 }), &family[named].name, FontId::proportional(13.5), p.text, row.width() - 20.0);
            for (k, colour) in colours.iter().enumerate() {
                let spot = place(k);
                match app.runtime_ui_assets.texture(ui.ctx(), &family[k].swatch).filter(|_| !family[k].swatch.is_empty()) {
                    Some(texture) => egui::Image::from_texture((texture, spot.size())).corner_radius(SIDE / 2.0).paint_at(ui, spot),
                    // the data has no colour for the skins of the last years: these are told apart by their numbers and names
                    None => {
                        ui.painter().circle_filled(spot.center(), SIDE / 2.0, p.layer_raised);
                        ui.painter().text(spot.center(), Align2::CENTER_CENTER, (k + 1).to_string(), FontId::proportional(11.0), p.text_secondary);
                    }
                }
                let ring = if here == Some(k) { Some(Stroke::new(2.0, p.accent)) } else { colour.hovered().then(|| Stroke::new(1.5, p.text_secondary)) };
                ui.painter().circle_stroke(spot.center(), SIDE / 2.0 + if ring.is_some() { 2.0 } else { 0.0 }, ring.unwrap_or(Stroke::new(1.0, p.text_tertiary)));
                if colour.clicked() {
                    chosen = Some(family[k].id.clone());
                }
            }
            if response.clicked() {
                chosen = Some(family[0].id.clone());
            }
        }
    });
    if let Some(skin) = chosen.filter(|skin| on.as_ref() != Some(skin)) {
        if let Some(engine) = &mut app.engine {
            wear(engine, player, hero, &skin);
        }
    }
    ui.ctx().request_repaint_after(Duration::from_millis(100));
    back
}

/// `skin PLAYER [LINK]`: puts it on; `skins UNIT`: reads those of a hero for the state (`tactics.wardrobe.known`).
pub fn automation(engine: &mut Engine, word: &str, rest: &str) -> Result<(), String> {
    if word == "skins" {
        return match skins(engine, crate::hero_catalog::index_by_unit_type(rest)) {
            Some(_) => Ok(()),
            None if name_of(engine, crate::hero_catalog::index_by_unit_type(rest)).is_none() => Err(format!("no hero {rest}")),
            None => Ok(()),
        };
    }
    let (player, skin) = rest.split_once(' ').unwrap_or((rest, ""));
    let player: u8 = player.parse().map_err(|_| "a player's number")?;
    let hero = hero_index(engine, player);
    if hero == 0 {
        return Err(format!("no hero of {player}"));
    }
    wear(engine, player, hero, if skin.trim() == "-" { "" } else { skin.trim() });
    Ok(())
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
