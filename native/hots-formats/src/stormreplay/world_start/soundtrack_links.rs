//! Engine soundtrack link creation table (`CSoundtrackLink` / `[0x3388b18]+0x228`).
//!
//! Ported from Heroes of the Storm build `98785`:
//! - `0x97d7f0`: mod loading loop driving `0x321590` per active mod.
//! - `0x321590`: loads `GameData.xml` `<Includes><Catalog path="..."/></Includes>` first (`0x16082e0` /
//!   `0x16064f0`), then walks all 92 engine catalogs in fixed table order (`0x16075e0` / `0x31f3c0`,
//!   table at `0x2f31e20` / `0x2f33240`, stride `0x18`).
//! - Within those 92 catalogs, `CSoundtrackLink` fields (`0x63b759`) exist only on:
//!   - `#37` `GameData/GameUIData.xml` (`CGameUI`)
//!   - `#47` `GameData/MapData.xml` (`CMap`)
//!   - `#56` `GameData/RaceData.xml` (`CRace`)
//!   - `#68` `GameData/SoundtrackData.xml` (`CSoundtrack`: record `id` + `Next`)
//!   - `#74` `GameData/TerrainData.xml` (`CTerrain`)
//! - `0x16144df` / `0x1614fb0`: only `default="1"` parent records (`parent + 0x58 != 0`) supply raw
//!   XML templates (`##id##`) re-evaluated with the child's `id`; non-default parents copy their
//!   already-compiled struct fields and only explicit XML fields on the child create new links.
//! - `0x15facc0` / `0x1601e20`: assigns sequential indices (`link+0x40 = index`) on first mention
//!   of each non-empty link ID. For the soundtrack catalog (`0x5e1940`), `catalog+0xf8 == 0`, so
//!   un-substituted `##id##` templates on `default="1"` records (such as `MX_Draft_##id##_Intro`
//!   on `<CMap default="1">`) also allocate link entries.

// Unwired until the probe / `world_start` caller integrates this module.
#![allow(dead_code)]

use crate::stormmap::{CatalogRecord, StormMapFormatError};
use hots_game_data::Blob;
use roxmltree::{Document, Node};
use std::collections::{BTreeMap, HashSet};

/// One catalog slot in `0x31f3c0` / `0x2f31e20` that contains `CSoundtrackLink` references.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundtrackCatalogSlot {
    /// Index in the 92-entry engine catalog table (`0x16075e0`).
    pub table_index: usize,
    /// Relative asset path inside `<mod>/base.stormdata/`.
    pub relative_path: &'static str,
    /// Single catalog class loaded by this slot.
    pub class_name: &'static str,
}

const SOUNDTRACK_CATALOG_SLOTS: &[SoundtrackCatalogSlot] = &[
    SoundtrackCatalogSlot {
        table_index: 37,
        relative_path: "gamedata/gameuidata.xml",
        class_name: "CGameUI",
    },
    SoundtrackCatalogSlot {
        table_index: 47,
        relative_path: "gamedata/mapdata.xml",
        class_name: "CMap",
    },
    SoundtrackCatalogSlot {
        table_index: 56,
        relative_path: "gamedata/racedata.xml",
        class_name: "CRace",
    },
    SoundtrackCatalogSlot {
        table_index: 68,
        relative_path: "gamedata/soundtrackdata.xml",
        class_name: "CSoundtrack",
    },
    SoundtrackCatalogSlot {
        table_index: 74,
        relative_path: "gamedata/terraindata.xml",
        class_name: "CTerrain",
    },
];

/// Returns the fixed `0x16075e0` catalog slots that contribute `CSoundtrackLink` entries,
/// in exact engine load order.
pub fn soundtrack_catalog_slot_order() -> &'static [SoundtrackCatalogSlot] {
    SOUNDTRACK_CATALOG_SLOTS
}

/// Soundtrack-bearing XML catalogs belonging to a single mod (`0x321590`).
#[derive(Clone, Default)]
pub struct SoundtrackCatalogMod<'a> {
    /// `<Catalog path="..."/>` files listed in `GameData.xml` (`0x16082e0`), in manifest order.
    pub includes: &'a [&'a Blob],
    /// Slot `#37`: `GameData/GameUIData.xml` (`CGameUI`).
    pub game_ui: Option<&'a Blob>,
    /// Slot `#47`: `GameData/MapData.xml` (`CMap`).
    pub map: Option<&'a Blob>,
    /// Slot `#56`: `GameData/RaceData.xml` (`CRace`).
    pub race: Option<&'a Blob>,
    /// Slot `#68`: `GameData/SoundtrackData.xml` (`CSoundtrack`).
    pub soundtrack: Option<&'a Blob>,
    /// Slot `#74`: `GameData/TerrainData.xml` (`CTerrain`).
    pub terrain: Option<&'a Blob>,
}

/// Computes the engine's ordered `CSoundtrackLink` table from per-mod XML blobs (`0x97d7f0` ->
/// `0x321590`), matching `[0x3388b18]+0x228` creation indices (`0..len`).
pub fn collect_soundtrack_links_from_mods<'a, I>(
    mods: I,
) -> Result<Vec<String>, StormMapFormatError>
where
    I: IntoIterator<Item = SoundtrackCatalogMod<'a>>,
{
    let mut builder = SoundtrackLinkBuilder::default();
    for m in mods {
        for include in m.includes {
            builder.feed_xml_blob(include, None)?;
        }
        let fixed_slots: [(Option<&'a Blob>, &str); 5] = [
            (m.game_ui, "CGameUI"),
            (m.map, "CMap"),
            (m.race, "CRace"),
            (m.soundtrack, "CSoundtrack"),
            (m.terrain, "CTerrain"),
        ];
        for (blob, class_name) in fixed_slots {
            if let Some(blob) = blob {
                builder.feed_xml_blob(blob, Some(class_name))?;
            }
        }
    }
    Ok(builder.finish())
}

/// Computes the engine's ordered `CSoundtrackLink` table from pre-ordered raw catalog XML blobs.
///
/// Callers using this entry point must supply blobs in exact engine load order (`0x321590`:
/// per mod, `GameData.xml` `<Includes>` followed by `GameUIData.xml`, `MapData.xml`,
/// `RaceData.xml`, `SoundtrackData.xml`, `TerrainData.xml`).
pub fn collect_soundtrack_links_from_blobs<'a, I>(
    blobs: I,
) -> Result<Vec<String>, StormMapFormatError>
where
    I: IntoIterator<Item = &'a Blob>,
{
    let mut builder = SoundtrackLinkBuilder::default();
    for blob in blobs {
        builder.feed_xml_blob(blob, None)?;
    }
    Ok(builder.finish())
}

/// Computes the engine's ordered `CSoundtrackLink` table from already-parsed `CatalogRecord`
/// layers (such as `StartupWorld`'s `parse_catalog` layers), provided the layers and records are
/// in engine load order (`0x321590`).
pub fn collect_soundtrack_links_from_records<I, L>(layers: I) -> Vec<String>
where
    I: IntoIterator<Item = L>,
    L: AsRef<[CatalogRecord]>,
{
    let mut builder = SoundtrackLinkBuilder::default();
    for layer in layers {
        for record in layer.as_ref() {
            builder.feed_catalog_record(record);
        }
    }
    builder.finish()
}

#[derive(Clone, Default)]
struct RecordState {
    is_default: bool,
    parent: Option<String>,
    /// For `default="1"` records, stores raw XML field templates (`param_2 = 1` in `0x1614fb0`).
    /// For non-default records, stores resolved concrete values (`param_2 = 0` in `0x1614fb0`).
    fields: BTreeMap<&'static str, Vec<String>>,
}

#[derive(Default)]
struct SoundtrackLinkBuilder {
    catalog_records: BTreeMap<&'static str, BTreeMap<String, RecordState>>,
    seen: HashSet<String>,
    links: Vec<String>,
}

impl SoundtrackLinkBuilder {
    fn add_link(&mut self, link: String) {
        if !link.is_empty() && self.seen.insert(link.clone()) {
            self.links.push(link);
        }
    }

    fn feed_xml_blob(
        &mut self,
        blob: &Blob,
        allowed_class: Option<&str>,
    ) -> Result<(), StormMapFormatError> {
        let text = std::str::from_utf8(blob.bytes()).map_err(|_| StormMapFormatError::Utf8)?;
        let doc =
            Document::parse(text).map_err(|error| StormMapFormatError::Xml(error.to_string()))?;
        let root = doc.root_element();
        if !root.has_tag_name("Catalog") {
            return Ok(());
        }

        for node in root.children().filter(Node::is_element) {
            let tag = node.tag_name().name();
            let Some((class_key, field_order)) = soundtrack_class_spec(tag) else {
                continue;
            };
            if let Some(allowed) = allowed_class {
                if class_key != allowed {
                    continue;
                }
            }

            let is_default = node.attribute("default").is_some_and(|v| v != "0");
            let id = node
                .attribute("id")
                .map(str::to_owned)
                .unwrap_or_else(|| class_key.to_owned());
            let parent = node.attribute("parent").map(str::to_owned);

            let mut explicit_fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
            for child in node.children().filter(Node::is_element) {
                let cname = child.tag_name().name();
                if let Some(&field_key) = field_order.iter().find(|&&f| f == cname) {
                    if let Some(val) = child.attribute("value") {
                        explicit_fields
                            .entry(field_key)
                            .or_default()
                            .push(val.to_owned());
                    }
                }
            }

            self.apply_record(
                class_key,
                field_order,
                id,
                is_default,
                parent,
                explicit_fields,
            );
        }
        Ok(())
    }

    fn feed_catalog_record(&mut self, record: &CatalogRecord) {
        let Some((class_key, field_order)) = soundtrack_class_spec(record.class.as_ref()) else {
            return;
        };

        let is_default = record
            .nodes
            .first()
            .and_then(|root| root.attribute("default"))
            .is_some_and(|v| v != "0");

        let id = if record.id.starts_with("__default__:") {
            class_key.to_owned()
        } else {
            record.id.as_ref().to_owned()
        };
        let parent = record.parent.as_deref().map(str::to_owned);

        let mut explicit_fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
        for node in record.nodes.iter() {
            if node.parent != Some(0) {
                continue;
            }
            if let Some(&field_key) = field_order.iter().find(|&&f| f == node.path.as_ref()) {
                if let Some(val) = node.attribute("value") {
                    explicit_fields
                        .entry(field_key)
                        .or_default()
                        .push(val.to_owned());
                }
            }
        }

        self.apply_record(
            class_key,
            field_order,
            id,
            is_default,
            parent,
            explicit_fields,
        );
    }

    /// Ports `0x16144df` + `0x1614fb0` + `0x63b759` + `0x15facc0`.
    fn apply_record(
        &mut self,
        class_key: &'static str,
        field_order: &[&'static str],
        id: String,
        is_default: bool,
        parent: Option<String>,
        explicit_fields: BTreeMap<&'static str, Vec<String>>,
    ) {
        if class_key == "CSoundtrack" {
            self.add_link(id.clone());
        }

        {
            let map = self.catalog_records.entry(class_key).or_default();
            let entry = map.entry(id.clone()).or_default();
            if is_default {
                entry.is_default = true;
            }
            if let Some(parent_id) = parent {
                entry.parent = Some(parent_id);
            }
            for (&field, vals) in &explicit_fields {
                let stored = if entry.is_default {
                    vals.clone()
                } else {
                    vals.iter().map(|v| substitute_id(v, &id)).collect()
                };
                entry.fields.insert(field, stored);
            }
        }

        let mut pending_links = Vec::new();
        {
            let map = self
                .catalog_records
                .get(class_key)
                .expect("inserted above");
            for &field in field_order {
                let vals = if let Some(explicit) = explicit_fields.get(field) {
                    explicit
                        .iter()
                        .map(|val| {
                            if is_default {
                                val.clone()
                            } else {
                                substitute_id(val, &id)
                            }
                        })
                        .collect()
                } else {
                    resolve_inherited_field_values(map, class_key, &id, field)
                };
                pending_links.extend(vals);
            }
        }

        for link in pending_links {
            self.add_link(link);
        }
    }

    fn finish(self) -> Vec<String> {
        self.links
    }
}

fn soundtrack_class_spec(tag: &str) -> Option<(&'static str, &'static [&'static str])> {
    match tag {
        "CGameUI" => Some((
            "CGameUI",
            &[
                "MusicArray",
                "IntroMusic",
                "PostGameMusic",
                "CreditsMusic",
                "MatchmakingMusic",
                "BrawlMatchmakingMusic",
                "BrawlMatchFoundMusic",
                "LootScreenMusic",
                "LoopAmbience",
                "ObserverSoundtrack",
            ],
        )),
        "CMap" => Some((
            "CMap",
            &[
                "DraftIntroSoundtrack",
                "DraftCoinTossSoundtrack",
                "DraftCountdownSoundtrack",
            ],
        )),
        "CRace" => Some(("CRace", &["GameMusic"])),
        "CSoundtrack" => Some(("CSoundtrack", &["Next"])),
        "CTerrain" => Some(("CTerrain", &["Ambience"])),
        _ => None,
    }
}

fn substitute_id(template: &str, id: &str) -> String {
    template.replace("##id##", id)
}

/// Resolves inherited template fields following `0x16144df` / `0x1614fb0`:
/// - Direct or ancestor `default="1"` parents supply raw XML templates where `##id##` expands to
///   the child `id` (unless the child itself is `default="1"`).
/// - Non-default parents stop template expansion because the binary copies their already-compiled
///   struct fields (whose `CSoundtrackLink` entries were already registered when the parent loaded).
fn resolve_inherited_field_values(
    records: &BTreeMap<String, RecordState>,
    class_name: &str,
    id: &str,
    field: &'static str,
) -> Vec<String> {
    let mut cur = Some(id);
    let mut guard = 0;
    let is_self_default = records.get(id).is_some_and(|r| r.is_default);
    while let Some(name) = cur {
        if guard > 32 {
            break;
        }
        guard += 1;
        let Some(rec) = records.get(name) else {
            break;
        };
        if name != id {
            if let Some(vals) = rec.fields.get(field) {
                return if is_self_default || !rec.is_default {
                    vals.clone()
                } else {
                    vals.iter().map(|v| substitute_id(v, id)).collect()
                };
            }
        }
        let next = rec.parent.as_deref().or_else(|| {
            if name != class_name {
                Some(class_name)
            } else {
                None
            }
        });
        if let Some(next_name) = next {
            if let Some(parent_rec) = records.get(next_name) {
                if !parent_rec.is_default {
                    return parent_rec.fields.get(field).cloned().unwrap_or_default();
                }
            }
        }
        cur = next;
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormmap::parse_catalog;
    use hots_game_data::{discover_installation, AssetPath, AssetStorage, CascAssetStorage};
    use std::path::PathBuf;

    fn load_casc_mods_and_map_deps(
        casc: &CascAssetStorage,
    ) -> Option<Vec<(String, Vec<Blob>, [Option<Blob>; 5])>> {
        let mut heromods: Vec<String> = casc
            .catalog()
            .entries()
            .filter_map(|e| {
                let s = e.path.as_str();
                let rest = s.strip_prefix("mods/heromods/")?;
                let mod_name = rest.split('/').next()?;
                Some(format!("mods/heromods/{mod_name}/base.stormdata"))
            })
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        heromods.sort();

        let mut mod_roots = vec![
            "mods/core.stormmod/base.stormdata".to_owned(),
            "mods/heroesdata.stormmod/base.stormdata".to_owned(),
        ];
        mod_roots.extend(heromods);

        let mut loaded_mods = Vec::new();
        for mod_base in mod_roots {
            let mut includes = Vec::new();
            if let Ok(gd_path) = AssetPath::new(&format!("{mod_base}/gamedata.xml")) {
                if let Ok(gd_blob) = casc.open(&gd_path) {
                    if let Ok(gd_text) = std::str::from_utf8(gd_blob.bytes()) {
                        if let Ok(doc) = Document::parse(gd_text) {
                            for node in doc.root_element().children().filter(Node::is_element) {
                                if node.has_tag_name("Catalog") {
                                    if let Some(rel) = node.attribute("path") {
                                        let full = format!("{mod_base}/{}", rel.to_ascii_lowercase());
                                        if let Ok(p) = AssetPath::new(&full) {
                                            if let Ok(b) = casc.open(&p) {
                                                includes.push(b);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let mut slots: [Option<Blob>; 5] = Default::default();
            for (i, slot) in SOUNDTRACK_CATALOG_SLOTS.iter().enumerate() {
                let full = format!("{mod_base}/{}", slot.relative_path);
                if let Ok(p) = AssetPath::new(&full) {
                    if let Ok(b) = casc.open(&p) {
                        slots[i] = Some(b);
                    }
                }
            }
            loaded_mods.push((mod_base, includes, slots));
        }

        // Load map dependency stormmods (heavenhell -> battlefieldofeternity for Silver City).
        let dep_base = PathBuf::from(
            r".codex-local\tmp\terrain-hole-analysis\battlefield-catalogs\files\mods\heroesmapmods\battlegroundmapmods",
        );
        if !dep_base.exists() {
            return None;
        }
        for dep in [
            "heavenhell.stormmod/base.stormdata",
            "battlefieldofeternity.stormmod/base.stormdata",
        ] {
            let mut includes = Vec::new();
            let gd_file = dep_base.join(dep).join("gamedata.xml");
            if let Ok(gd_text) = std::fs::read_to_string(&gd_file) {
                if let Ok(doc) = Document::parse(&gd_text) {
                    for node in doc.root_element().children().filter(Node::is_element) {
                        if node.has_tag_name("Catalog") {
                            if let Some(rel) = node.attribute("path") {
                                let p = dep_base.join(dep).join(rel);
                                if let Ok(bytes) = std::fs::read(&p) {
                                    includes.push(Blob::from_vec(bytes));
                                }
                            }
                        }
                    }
                }
            }
            let mut slots: [Option<Blob>; 5] = Default::default();
            for (i, slot) in SOUNDTRACK_CATALOG_SLOTS.iter().enumerate() {
                let p = dep_base.join(dep).join(slot.relative_path);
                if let Ok(bytes) = std::fs::read(&p) {
                    slots[i] = Some(Blob::from_vec(bytes));
                }
            }
            loaded_mods.push((dep.to_owned(), includes, slots));
        }

        Some(loaded_mods)
    }

    #[test]
    fn soundtrack_links_match_snapshot07_if_present() {
        let snapshot_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(".codex-local/reports/soundtrack-links-snapshot07.txt");
        if !snapshot_path.exists() {
            eprintln!("skipping soundtrack_links_match_snapshot07_if_present: snapshot07 missing");
            return;
        }
        let Ok(install) = discover_installation() else {
            eprintln!("skipping soundtrack_links_match_snapshot07_if_present: no HotS install");
            return;
        };
        let cache_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(".codex-local/cache/casc-index");
        let Ok(casc) = CascAssetStorage::open(install.root(), &install.build().build_key, &cache_root) else {
            eprintln!("skipping soundtrack_links_match_snapshot07_if_present: CASC open failed");
            return;
        };
        let Some(loaded_mods) = load_casc_mods_and_map_deps(&casc) else {
            eprintln!("skipping soundtrack_links_match_snapshot07_if_present: map dependency catalogs missing");
            return;
        };

        let expected: Vec<String> = std::fs::read_to_string(&snapshot_path)
            .expect("snapshot07 readable")
            .lines()
            .map(str::to_owned)
            .collect();

        let mod_include_refs: Vec<Vec<&Blob>> = loaded_mods
            .iter()
            .map(|(_, includes, _)| includes.iter().collect())
            .collect();
        let computed = collect_soundtrack_links_from_mods(
            loaded_mods.iter().zip(mod_include_refs.iter()).map(
                |((_, _, slots), inc_refs)| SoundtrackCatalogMod {
                    includes: inc_refs.as_slice(),
                    game_ui: slots[0].as_ref(),
                    map: slots[1].as_ref(),
                    race: slots[2].as_ref(),
                    soundtrack: slots[3].as_ref(),
                    terrain: slots[4].as_ref(),
                },
            ),
        )
        .expect("soundtrack XML parsing succeeds");

        assert_eq!(computed.len(), 294);
        assert_eq!(computed, expected);

        // Also verify parity through `parse_catalog` -> `CatalogRecord` layers.
        let mut parsed_layers = Vec::new();
        for (_, includes, slots) in &loaded_mods {
            for inc in includes {
                let records = parse_catalog(inc).expect("include parse_catalog");
                parsed_layers.push(
                    records
                        .iter()
                        .filter(|r| soundtrack_class_spec(&r.class).is_some())
                        .cloned()
                        .collect::<Vec<_>>(),
                );
            }
            for (slot_opt, spec) in slots.iter().zip(SOUNDTRACK_CATALOG_SLOTS.iter()) {
                if let Some(blob) = slot_opt {
                    let records = parse_catalog(blob).expect("slot parse_catalog");
                    parsed_layers.push(
                        records
                            .iter()
                            .filter(|r| r.class.as_ref() == spec.class_name)
                            .cloned()
                            .collect::<Vec<_>>(),
                    );
                }
            }
        }
        let from_records = collect_soundtrack_links_from_records(&parsed_layers);
        assert_eq!(from_records, expected);
    }

    #[test]
    fn template_inheritance_follows_16144df_and_15facc0_rules() {
        let core = Blob::from_vec(
            br#"<Catalog>
                <CGameUI default="1">
                    <MusicArray value="MX_Default_1"/>
                    <MusicArray value="MX_Default_2"/>
                </CGameUI>
                <CMap default="1">
                    <DraftIntroSoundtrack value="MX_Draft_##id##_Intro"/>
                </CMap>
                <CSoundtrack default="1"/>
            </Catalog>"#
                .to_vec(),
        );
        let heroes = Blob::from_vec(
            br#"<Catalog>
                <CMap id="BlueMapTemplate"/>
                <CMap id="PullParty" parent="BlueMapTemplate"/>
                <CMap id="BoE" parent="BlueMapTemplate">
                    <DraftIntroSoundtrack value="MX_Draft_BoE_Intro"/>
                </CMap>
                <CMap id="SilverCity" parent="BoE"/>
                <CSoundtrack id="MX_Explicit">
                    <Next value="MX_Explicit_Loop"/>
                </CSoundtrack>
                <CSoundtrack id="MX_Explicit_Loop"/>
                <CTerrain id="Heaven">
                    <Ambience value="Ambience_Heaven"/>
                </CTerrain>
            </Catalog>"#
                .to_vec(),
        );

        let links = collect_soundtrack_links_from_mods([
            SoundtrackCatalogMod {
                game_ui: Some(&core),
                map: Some(&core),
                soundtrack: Some(&core),
                ..Default::default()
            },
            SoundtrackCatalogMod {
                map: Some(&heroes),
                soundtrack: Some(&heroes),
                terrain: Some(&heroes),
                ..Default::default()
            },
        ])
        .unwrap();

        assert_eq!(
            links,
            vec![
                // Mod 1: CGameUI (#37) -> CMap (#47) -> CSoundtrack (#68)
                "MX_Default_1",
                "MX_Default_2",
                "MX_Draft_##id##_Intro",
                "CSoundtrack",
                // Mod 2: CMap (#47): BlueMapTemplate expands default="1" template,
                // PullParty & SilverCity inherit non-default parent without synthesizing links,
                // BoE defines explicit override.
                "MX_Draft_BlueMapTemplate_Intro",
                "MX_Draft_BoE_Intro",
                // Mod 2: CSoundtrack (#68)
                "MX_Explicit",
                "MX_Explicit_Loop",
                // Mod 2: CTerrain (#74)
                "Ambience_Heaven",
            ]
        );

        let slot_names: Vec<&str> = soundtrack_catalog_slot_order()
            .iter()
            .map(|s| s.class_name)
            .collect();
        assert_eq!(
            slot_names,
            vec!["CGameUI", "CMap", "CRace", "CSoundtrack", "CTerrain"]
        );

        let blob_links = collect_soundtrack_links_from_blobs([&core, &heroes]).unwrap();
        assert_eq!(blob_links, links);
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
