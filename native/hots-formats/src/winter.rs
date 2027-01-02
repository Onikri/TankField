//! Winter Veil art direction for the map compiler. The towns of the Frost Crown are models of their own under the names of the game's
//! (`tools/frostcrown`): the actors, clips and damage states stay the game's.
use std::fmt::Write;

pub(super) const SOCKET_RADIUS: f32 = 1.76;

pub(super) fn socket_angle(k: usize) -> f32 {
    // First fill an equilateral triangle, then its three gaps on six-gift maps.
    let slot = (k - 1) % 3 * 2 + (k - 1) / 3;
    std::f32::consts::TAU * slot as f32 / 6.0
}

const PARTS: &[(&str, &str, &str)] = &[
    ("Ruby", "WinterVeil2016_Ornament", "_00"),
    ("Gold", "WinterVeil2016_Ornament", "_01"),
    ("Ribbon", "WinterVeil2016_Bow", ""),
    ("Lights", "WinterVeil2016_Lights", "_00"),
    ("Frost", "Heaven_CrystalPatch", "_00"),
    ("Seal", "WCAV_CaptureCage_Base", ""),
    ("Pillar", "KingsCrest_RavenCourt_WatchTowerPillar", "_00"),
    ("Lantern", "WinterCrest_HangingLantern", "_00"),
];

pub(super) fn compose(models: &mut String, actors: &mut String, town: Option<&str>) {
    for &(id, family, suffix) in PARTS {
        let _ = writeln!(
            models,
            r#"    <CModel id="TFWinter{id}" parent="Unit">
        <Model value="Assets\Doodads\Storm_Doodad_{family}\Storm_Doodad_{family}{suffix}.m3"/>
    </CModel>"#
        );
    }
    actors.push_str(
        r#"    <CActorSiteOpLocalOffset id="TFWinterCrown">
        <LocalOffset Z="4.65"/>
    </CActorSiteOpLocalOffset>
"#,
    );
    let mut scene = Scene { actors, next: 0 };
    if town.is_none_or(|own| !own.contains("\"JungleGraveGolem\"")) {
        scene.fir(); // the boss of the set is dressed by itself
    }
    if town.is_none_or(|own| !own.contains(super::ALTAR)) {
        scene.altar(); // an altar in one piece needs no parts laid on it
    }
    if let Some(town) = town {
        join(models, rows(town));
    }
}

/// The set of a map beside the program, in the shape of the game's own mods: its catalogs are called `FrostCrown` and the kind of the game's.
/// What it defines anew takes the place of ours of the same class and name.
#[derive(Default)]
pub(crate) struct Set {
    catalogs: Vec<(String, String)>,
    strings: Vec<(String, Vec<u8>)>,
}
impl Set {
    pub(crate) fn of(files: &[crate::mpq_write::Member]) -> Self {
        let mut set = Self::default();
        for file in files {
            if let Some(kind) = file
                .name
                .strip_prefix("Base.StormData\\GameData\\FrostCrown")
                .and_then(|rest| rest.strip_suffix(".xml"))
            {
                set.catalogs.push((
                    kind.to_owned(),
                    String::from_utf8_lossy(&file.bytes).replace("\r\n", "\n"),
                ));
            } else if file.name.ends_with("GameStrings.txt") {
                set.strings.push((
                    file.name.clone(),
                    file.bytes
                        .strip_prefix(b"\xef\xbb\xbf")
                        .unwrap_or(&file.bytes)
                        .to_vec(),
                ));
            }
        }
        set
    }
    pub(crate) fn rows(&self, kind: &str) -> Option<&str> {
        self.catalogs
            .iter()
            .find(|one| one.0 == kind)
            .map(|one| one.1.as_str())
    }
    /// The models are there already (`compose`).
    pub(crate) fn merge(&self, all: &mut Vec<(String, String)>) {
        for (kind, text) in self.catalogs.iter().filter(|one| one.0 != "ModelData") {
            match all.iter_mut().find(|one| one.0 == *kind) {
                Some((_, own)) => join(own, rows(text)),
                None => all.push((kind.clone(), format!("{}\n", rows(text)))),
            }
        }
    }
    pub(crate) fn strings(&self, name: &str) -> &[u8] {
        self.strings
            .iter()
            .find(|one| one.0 == name)
            .map_or(&[], |one| one.1.as_slice())
    }
}

fn join(own: &mut String, new: &str) {
    for line in new.lines() {
        // a definition begins at the first step of the catalog
        let Some(head) = line.strip_prefix("    <C") else {
            continue;
        };
        let Some((class, id)) = head
            .split_once(" id=\"")
            .and_then(|(class, rest)| Some((class.split(' ').next()?, rest.split('"').next()?)))
        else {
            continue;
        };
        forget(own, class, id);
    }
    own.push_str(new);
    own.push('\n');
}

struct Scene<'a> {
    actors: &'a mut String,
    next: usize,
}

impl Scene<'_> {
    // Give each socket its own actor so identical models can coexist. An
    // orphaned addition is destroyed by StormModelAddition on despawn too.
    fn piece(&mut self, hosts: &[&str], model: &str, [x, y, z]: [f32; 3], scale: f32, tint: &str) {
        self.next += 1;
        let id = format!("TFWinter{model}{}", self.next);
        let out = &mut self.actors;
        let _ = writeln!(
            out,
            r#"    <CActorSiteOpLocalOffset id="{id}At">
        <LocalOffset X="{x:.3}" Y="{y:.3}" Z="{z:.3}"/>
    </CActorSiteOpLocalOffset>
    <CActorModel id="{id}" parent="StormModelAddition">"#
        );
        for host in hosts {
            let _ = writeln!(
                out,
                r#"        <On Terms="UnitBirth.{host}" Send="Create"/>"#
            );
        }
        if !tint.is_empty() {
            let _ = writeln!(
                out,
                r#"        <On Terms="ActorCreation" Send="SetTintColor {tint} 0.000000 OneShot BaseTint"/>"#
            );
        }
        let _ = writeln!(
            out,
            r#"        <On Terms="UnitDeath" Send="Destroy"/>
        <Host Subject="_Unit"/>
        <HostSiteOps Ops="SOpAttachOriginSoft {id}At"/>
        <Inherits index="BaseModelScale" value="0"/>
        <AcceptedHostedPropTransfers index="BaseModelScale" value="0"/>
        <Model value="TFWinter{model}"/>
        <Scale value="{scale:.3}"/>
    </CActorModel>"#
        );
    }

    fn fir(&mut self) {
        // The ball is 2.12 units above the pivot. Its string reaches 4.5.
        let hosts = &super::ENT;
        for (n, r, h, s, phase) in [
            (7, 2.38, 2.32, 0.72, 0.0),
            (5, 1.91, 4.04, 0.63, 0.47),
            (3, 1.12, 5.48, 0.52, 0.1),
        ] {
            for i in 0..n {
                let t = phase + std::f32::consts::TAU * i as f32 / n as f32;
                let model = if i % 2 == 0 { "Ruby" } else { "Gold" };
                self.piece(
                    hosts,
                    model,
                    [r * t.sin(), -r * t.cos(), h - 2.12 * s],
                    s,
                    "",
                );
            }
        }
        for side in [-1.0, 1.0] {
            self.piece(hosts, "Lights", [0.0, side * 2.28, -0.58], 1.04, "");
            self.piece(hosts, "Lights", [0.0, side * 1.55, 2.03], 0.82, "");
        }
        self.piece(hosts, "Ribbon", [0.0, -0.56, 4.04], 0.93, "");
        self.piece(hosts, "Frost", [0.0, 0.0, 7.24], 0.45, "255,224,116");
    }

    fn altar(&mut self) {
        let hosts = &[super::ALTAR];
        self.piece(hosts, "Seal", [0.0, 0.0, 0.06], 0.63, ICE);
        self.piece(hosts, "Frost", [0.0, 0.0, 0.49], 0.72, ICE);
        for k in 1..=3 {
            let (x, y) = socket_angle(k).sin_cos();
            self.piece(
                hosts,
                "Seal",
                [SOCKET_RADIUS * x, -SOCKET_RADIUS * y, 0.25],
                0.177,
                "",
            );
            self.piece(hosts, "Pillar", [-2.46 * x, 2.46 * y, 0.0], 0.43, ICE);
            self.piece(hosts, "Frost", [-2.46 * x, 2.46 * y, 2.37], 0.31, ICE);
        }
    }
}

/// Takes a definition out of a catalog, so that its name stands there once.
fn forget(all: &mut String, class: &str, id: &str) {
    let head = format!("    <C{class} id=\"{id}\"");
    let Some(from) = all.find(&head) else { return };
    let line = all[from..].find('\n').map_or(all.len(), |n| from + n + 1);
    let to = if all[from..line].trim_end().ends_with("/>") {
        line
    } else {
        let end = format!("</C{class}>\n");
        let Some(long) = all[from..].find(&end) else {
            return;
        };
        from + long + end.len()
    };
    all.replace_range(from..to, "");
}

/// What stands between the braces of a catalog.
fn rows(catalog: &str) -> &str {
    let from = catalog
        .find("<Catalog>")
        .map_or(0, |at| at + "<Catalog>".len());
    let to = catalog.rfind("</Catalog>").unwrap_or(catalog.len());
    catalog[from..to.max(from)].trim_matches(['\r', '\n'])
}

const ICE: &str = "144,220,255";

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalogs_resolve_and_keep_the_towns_local() {
        const TOWN: &str = "<?xml version=\"1.0\"?>\r\n<Catalog>\r\n    <CModel id=\"TownTownHallL2\">\r\n        <Model value=\"Assets\\Buildings\\Fort.m3\"/>\r\n    </CModel>\r\n    <CModel id=\"TankFieldAltar\">\r\n        <Model value=\"Assets\\Doodads\\Altar.m3\"/>\r\n    </CModel>\r\n</Catalog>\r\n";
        for town in [None, Some(TOWN)] {
            let catalogs = super::super::catalogs_for(town);
            for (name, body) in &catalogs {
                let text = format!("<Catalog>{body}</Catalog>");
                let doc =
                    roxmltree::Document::parse(&text).unwrap_or_else(|e| panic!("{name} {e}"));
                let mut ids = HashSet::new();
                for child in doc.root_element().children().filter(|n| n.is_element()) {
                    if let Some(id) = child.attribute("id") {
                        assert!(ids.insert(id), "duplicate {name} {id}");
                    }
                }
                if *name == "ActorData" {
                    for part in doc
                        .descendants()
                        .filter(|n| n.attribute("parent") == Some("StormModelAddition"))
                    {
                        let socket = part
                            .children()
                            .find(|n| n.has_tag_name("HostSiteOps"))
                            .unwrap();
                        let offset = socket
                            .attribute("Ops")
                            .unwrap()
                            .split_whitespace()
                            .last()
                            .unwrap();
                        assert!(ids.contains(offset), "missing {offset}");
                    }
                }
                if *name == "ModelData" {
                    assert_eq!(ids.contains("TownTownHallL2"), town.is_some());
                    assert_eq!(body.contains("Altar.m3"), town.is_some());
                    assert!(!body.contains("MalfurionTreant"));
                    assert!(body.contains("WCAV_SnowTree"));
                }
            }
        }
    }

    #[test]
    fn a_set_takes_the_place_of_ours() {
        let file = |name: &str, text: &str| crate::mpq_write::Member {
            name: name.into(),
            bytes: text.as_bytes().to_vec(),
        };
        let set = Set::of(&[
            file(
                "Base.StormData\\GameData\\FrostCrownUnitData.xml",
                "<Catalog>\r\n    <CUnit id=\"A\" parent=\"P\">\r\n        <Life value=\"2\"/>\r\n    </CUnit>\r\n    <CUnit id=\"C\"/>\r\n</Catalog>",
            ),
            file(
                "Base.StormData\\GameData\\FrostCrownSoundData.xml",
                "<Catalog>\n    <CSound id=\"S\"/>\n</Catalog>",
            ),
            file(
                "ruRU.StormData\\LocalizedData\\GameStrings.txt",
                "\u{feff}Unit/Name/A=А\r\n",
            ),
        ]);
        let mut all = vec![("UnitData".to_owned(), "    <CUnit id=\"A\">\n        <Life value=\"1\"/>\n    </CUnit>\n    <CUnit id=\"B\"/>\n    <CUnit id=\"C\" parent=\"B\"/>\n".to_owned())];
        set.merge(&mut all);
        assert_eq!(
            all[0].1,
            "    <CUnit id=\"B\"/>\n    <CUnit id=\"A\" parent=\"P\">\n        <Life value=\"2\"/>\n    </CUnit>\n    <CUnit id=\"C\"/>\n"
        );
        assert_eq!(
            all[1],
            (
                "SoundData".to_owned(),
                "    <CSound id=\"S\"/>\n".to_owned()
            )
        );
        assert_eq!(
            set.strings("ruRU.StormData\\LocalizedData\\GameStrings.txt"),
            "Unit/Name/A=А\r\n".as_bytes()
        );
    }

    #[test]
    fn toys_cover_ten_sectors_around_the_caster() {
        let xml = super::super::effects();
        let data = format!("<Catalog>{xml}</Catalog>");
        let doc = roxmltree::Document::parse(&data).unwrap();
        let cast = doc
            .descendants()
            .find(|n| n.attribute("id") == Some("TankFieldEntToysPersistent"))
            .unwrap();
        assert!(cast.children().any(
            |n| n.has_tag_name("WhichLocation") && n.attribute("Value") == Some("CasterPoint")
        ));
        let mut occupied = HashSet::new();
        for (i, p) in cast
            .children()
            .filter(|n| n.has_tag_name("PeriodicOffsetArray"))
            .enumerate()
        {
            let coord = |key| p.attribute(key).unwrap().parse::<f32>().unwrap();
            let (x, y) = (coord("X"), coord("Y"));
            assert!((x.hypot(y) - [3.1, 5.6][i % 2]).abs() < 0.01);
            occupied.insert(((y.atan2(x).to_degrees() / 36.0).round() as i32).rem_euclid(10));
        }
        assert_eq!(occupied.len(), 10);
        assert_eq!(
            cast.children()
                .filter(|n| n.has_tag_name("PeriodicEffectArray"))
                .count(),
            10
        );
    }

    #[test]
    fn gift_slots_fill_a_triangle_then_the_gaps() {
        let slots: Vec<_> = (1..=super::super::MOST_GIFTS)
            .map(|k| (socket_angle(k).to_degrees() / 60.0).round() as u8)
            .collect();
        assert_eq!(slots, [0, 2, 4, 1, 3, 5]);
    }

    #[test]
    fn sindragosa_uses_her_own_flight_cycle() {
        let entries = super::super::catalogs();
        let data = |name| {
            entries
                .iter()
                .find(|(kind, _)| *kind == name)
                .unwrap()
                .1
                .as_str()
        };
        assert!(data("ModelData").contains("Storm_Effect_Arthas_Base_Sindragosa.m3"));
        let actor = data("ActorData");
        for signal in [
            "TankFieldWakes",
            "TankFieldFlies",
            "TankFieldDescends",
            "TankFieldSleeps",
        ] {
            assert!(super::super::SCRIPT.contains(&format!("Signal {signal}")));
            assert!(actor.contains(&format!("Signal.*.{signal}")));
        }
        assert!(actor.contains("AnimPlay Fly Stand PlayForever"));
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
