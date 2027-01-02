//! The decorations of the game's other battlegrounds. Their models lie in one storage with all the others, but what makes a decoration of a model
//! (`CActorDoodad`, `CModel`, `CFootprint`) is written in the data of the battleground alone. A ground of our own takes those definitions out of the
//! installation into its own data; a model no definition is left of has one made for it, as the game's own common decorations are defined.
use crate::data::Data;
use hots_formats::stormmap::parse_catalog;
use hots_game_data::{Blob, CascAssetStorage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};

const FIELDS: &str = "mods/heroesmapmods/battlegroundmapmods/";
const MODELS: &str = "mods/heroes.stormmod/base.stormassets/assets/doodads/";
const MARK: &str = "storm_doodad_";
const CLASSES: [&str; 3] = ["CActorDoodad", "CModel", "CFootprint"];

/// What is written into the data of a map (`Base.StormData/GameData/...`), without the root element: actors, models, footprints.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Loan {
    pub actors: String,
    pub models: String,
    pub footprints: String,
}

struct Taken {
    class: &'static str,
    id: String,
    from: String,
    text: String,
    parent: Option<String>,
    fields: Vec<(String, String)>,
    is_template: bool,
}
type Key = (&'static str, String);

fn read(text: &str, from: &str) -> Vec<Taken> {
    let Ok(document) = roxmltree::Document::parse(text) else { return Vec::new() };
    document.root_element().children().filter_map(|node| {
        let class = CLASSES.into_iter().find(|class| node.has_tag_name(*class))?;
        Some(Taken {
            class,
            id: node.attribute("id")?.to_owned(),
            from: from.to_owned(),
            text: text[node.range()].to_owned(),
            parent: node.attribute("parent").map(str::to_owned),
            fields: node.children().filter_map(|field| Some((field.tag_name().name().to_owned(), field.attribute("value")?.to_owned()))).collect(),
            is_template: node.attribute("default") == Some("1"),
        })
    }).collect()
}
/// `…/storm_doodad_x_03.m3` is the fourth of `storm_doodad_x`.
fn family(path: &str) -> Option<(String, Option<usize>)> {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    let stem = path.rsplit('/').next()?.strip_suffix(".m3")?;
    Some(match stem.rsplit_once('_').filter(|(_, number)| number.len() == 2).and_then(|(name, number)| Some((name, number.parse().ok()?))) {
        Some((name, number)) => (name.to_owned(), Some(number)),
        None => (stem.to_owned(), None),
    })
}
/// `storm_doodad_wcav_snowtree` → `Storm_Doodad_Wcav_Snowtree`.
fn named(family: &str) -> String {
    family.split('_').map(|part| part.chars().enumerate().map(|(k, c)| if k == 0 { c.to_ascii_uppercase() } else { c }).collect::<String>()).collect::<Vec<_>>().join("_")
}
fn model_of(id: &str, said: Option<&str>) -> String {
    said.unwrap_or("##id##").replace("##id##", id)
}

/// All of them; they are among the data afterwards.
pub fn take(data: &mut Data, storage: &CascAssetStorage) -> Loan {
    let is_common = |data: &Data, class: &str, id: &str| data.records.contains_key(&(class.to_owned(), id.to_ascii_lowercase()));
    let mut files: Vec<&str> = storage.catalog().find_prefix(FIELDS).map(|entry| entry.path.as_str()).filter(|path| path.contains(".stormmod/base.stormdata/gamedata/") && path.ends_with(".xml")).collect();
    files.sort_unstable();
    let mut lent = BTreeMap::<Key, Vec<Taken>>::new();
    // what a battleground shows in place of a common decoration: the family of the model and the common one's name
    let mut instead = BTreeMap::<String, String>::new();
    for path in files {
        let Ok(blob) = storage.open_virtual(path) else { continue };
        let text = String::from_utf8_lossy(blob.bytes()).trim_start_matches('\u{feff}').to_owned();
        let from = &path[FIELDS.len()..path.find(".stormmod").unwrap_or(path.len())];
        for one in read(&text, from) {
            if is_common(data, one.class, &one.id) {
                let other = one.fields.iter().find(|field| one.class == "CModel" && field.0 == "Model").and_then(|field| family(&field.1));
                if let Some((family, _)) = other {
                    instead.entry(family).or_insert(one.id);
                }
                continue;
            }
            let all = lent.entry((one.class, one.id.to_ascii_lowercase())).or_default();
            if all.first().is_none_or(|first| first.from == one.from) {
                all.push(one);
            }
        }
    }
    // the models with a definition, and the numbers of those without
    let shown: HashSet<String> = data.records.iter().filter(|((class, _), _)| class == "CModel").flat_map(|(_, all)| all.iter().flat_map(|one| one.fields.iter()).filter(|field| field.0.as_ref() == "Model").filter_map(|field| Some(family(&field.1)?.0)).collect::<Vec<_>>())
        .chain(lent.iter().filter(|((class, _), _)| *class == "CModel").flat_map(|(_, all)| all.iter().flat_map(|one| one.fields.iter()).filter(|field| field.0 == "Model").filter_map(|field| Some(family(&field.1)?.0)).collect::<Vec<_>>())).collect();
    let mut models = BTreeMap::<String, usize>::new();
    for (name, number) in storage.catalog().find_prefix(MODELS).filter_map(|entry| family(entry.path.as_str())).filter(|(name, _)| name.starts_with(MARK)) {
        let many = models.entry(name).or_default();
        *many = (*many).max(number.map_or(0, |number| number + 1));
    }
    let mut wanted: Vec<Key> = lent.iter().filter(|((class, _), all)| *class == "CActorDoodad" && !all.iter().any(|one| one.is_template)).map(|(key, _)| key.clone()).collect();
    let mut made = BTreeMap::<Key, String>::new();
    let count = |many: usize| if many > 1 { format!("<VariationCount value=\"{many}\"/>") } else { String::new() };
    let model = |id: &str, many: usize| format!("<CModel id=\"{id}\" parent=\"Doodad\">{}</CModel>", count(many));
    for (name, &many) in &models {
        let (actor, look) = (("CActorDoodad", name.clone()), ("CModel", name.clone()));
        if shown.contains(name) || is_common(data, actor.0, name) || lent.contains_key(&actor) || is_common(data, look.0, name) {
            continue;
        }
        let id = named(name);
        let text = match instead.get(name).filter(|other| is_common(data, "CActorDoodad", other)) {
            Some(other) => format!("<CActorDoodad id=\"{id}\" parent=\"{other}\"><Model value=\"{id}\"/></CActorDoodad>"),
            None => format!("<CActorDoodad id=\"{id}\"><EditorFlags index=\"NoAutoRotate\" value=\"1\"/><RandomScaleRange value=\"1.000000,1.000000\"/></CActorDoodad>"),
        };
        made.insert(actor, text);
        if !lent.contains_key(&look) {
            made.insert(look, model(&id, many));
        }
    }
    // with each its model, its footprint and what it is made after
    let mut taken = BTreeSet::<Key>::new();
    while let Some(key) = wanted.pop() {
        let Some(all) = lent.get(&key) else {
            // a decoration of a battleground whose model is defined nowhere but lies there
            if let Some(many) = models.get(&key.1).filter(|_| key.0 == "CModel" && !is_common(data, "CModel", &key.1)) {
                made.entry(key.clone()).or_insert_with(|| model(&named(&key.1), *many));
            }
            continue;
        };
        if !taken.insert(key.clone()) {
            continue;
        }
        let said = |name: &str| all.iter().rev().flat_map(|one| one.fields.iter().rev()).find(|field| field.0 == name).map(|field| field.1.as_str());
        wanted.extend(all.iter().filter_map(|one| one.parent.as_ref()).map(|parent| (key.0, parent.to_ascii_lowercase())));
        if key.0 == "CActorDoodad" {
            wanted.push(("CModel", model_of(&key.1, said("Model")).to_ascii_lowercase()));
            wanted.extend(said("Footprint").map(|print| ("CFootprint", print.to_ascii_lowercase())));
        }
    }
    let of = |class: &str| -> String {
        // what others are made after goes first
        let templates = |first: bool| taken.iter().filter(move |key| key.0 == class).flat_map(|key| &lent[key]).filter(move |one| one.is_template == first).map(|one| one.text.as_str());
        templates(true).chain(templates(false)).chain(made.iter().filter(|(key, _)| key.0 == class).map(|(_, text)| text.as_str())).fold(String::new(), |all, one| all + "    " + one + "\n")
    };
    let loan = Loan { actors: of(CLASSES[0]), models: of(CLASSES[1]), footprints: of(CLASSES[2]) };
    for part in [&loan.footprints, &loan.models, &loan.actors] {
        match parse_catalog(&Blob::from_vec(format!("<Catalog>\n{part}</Catalog>").into_bytes())) {
            Ok(records) => data.learn(&records, "loan"),
            Err(why) => data.issues.push(format!("loan: {why}")),
        }
    }
    loan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_models() {
        assert_eq!(family("Assets\\Doodads\\Storm_Doodad_A_Tree\\Storm_Doodad_A_Tree_03.m3"), Some(("storm_doodad_a_tree".into(), Some(3))));
        assert_eq!(family("x/storm_doodad_a_tree.m3"), Some(("storm_doodad_a_tree".into(), None)));
        assert_eq!(named("storm_doodad_snowbrawl_jungle_a"), "Storm_Doodad_Snowbrawl_Jungle_A");
    }
    #[test]
    fn a_definition_is_taken_as_it_is_written() {
        let text = "<Catalog><CUnit id=\"No\"/><CActorDoodad id=\"A\" parent=\"B\"><Footprint value=\"C\"/></CActorDoodad></Catalog>";
        let all = read(text, "x");
        assert_eq!((all.len(), all[0].text.as_str()), (1, "<CActorDoodad id=\"A\" parent=\"B\"><Footprint value=\"C\"/></CActorDoodad>"));
        assert_eq!((all[0].parent.as_deref(), &all[0].fields[0]), (Some("B"), &("Footprint".to_owned(), "C".to_owned())));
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
