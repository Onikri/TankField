//! The mods a StormMap runs on, in the order the engine loads them.
//!
//! A map's `DocumentInfo` names only its direct dependencies; every mod names its own in the `documentinfo` at its
//! root. The engine walks that graph depth first: the dependencies of a mod in the order they are declared, then the
//! mod itself, each mod once. The replay file records the result (`replay.details`, `m_cacheHandles`), and this walk
//! over the installed mods gives the same list for all 19 maps found in 434 replays.

use crate::{AssetPath, AssetStorage, Blob, CascAssetStorage, StormMapError, StormMapStorage};
use std::{collections::HashSet, fmt};

/// The packages under every map, first loaded first; [`included_mods`] and then the mods of [`map_mod_order`] come
/// after them.
///
/// Source: the engine's own table of loaded data mods (build 98785: count `0x2f3d318`, entries `0x2f3d328` of `0x588`
/// bytes, appended by the mod loader `0x97d7f0`), read from process snapshots of a match: Core, Heroes, HeroesData, the
/// mods of HeroesData's `Includes.xml`, the map's mods, the map. The replays' `m_cacheHandles` start with the same
/// three in the same order; the `Teams10` they name after Core has no file in the installation.
pub const BASE_MODS: [&str; 3] = ["mods/core.stormmod", "mods/heroes.stormmod", "mods/heroesdata.stormmod"];

const INCLUDES: &str = "mods/heroesdata.stormmod/base.stormdata/includes.xml";

/// Root folders of the mods HeroesData brings into every match (the hero mods are among them), first loaded first.
/// They load after [`BASE_MODS`] and before the mods of [`map_mod_order`].
///
/// Source: HeroesData's `Includes.xml`, in the order of its `Path` lines. The engine creates a catalog's links as the
/// mods load (`0x15facc0`), so the link arrays keep the order: in process snapshots of build 98785 the links of ids
/// that one hero mod alone defines lie in exactly this order in every catalog that has them.
pub fn included_mods(casc: &CascAssetStorage) -> Result<Vec<String>, ModOrderError> {
    let failed = |reason: String| ModOrderError::Document(INCLUDES.to_owned(), reason);
    let path = AssetPath::new(INCLUDES).map_err(|error| failed(error.to_string()))?;
    let document = casc.open(&path).map_err(|error| failed(error.to_string()))?;
    include_paths(&document).map_err(failed)
}

/// `<Includes id="Mods/HeroesData.StormMod"><Path value="Mods/HeroMods/Junkrat.StormMod" />`.
fn include_paths(document: &Blob) -> Result<Vec<String>, String> {
    let text = std::str::from_utf8(document.bytes()).map_err(|error| error.to_string())?;
    let xml = roxmltree::Document::parse(text.trim_start_matches('\u{feff}'))
        .map_err(|error| error.to_string())?;
    xml.root_element()
        .children()
        .filter(|node| node.has_tag_name("Path"))
        .map(|node| {
            let value = node.attribute("value").ok_or("Path without a value")?;
            AssetPath::new(value)
                .map(|path| path.as_str().to_owned())
                .map_err(|error| error.to_string())
        })
        .collect()
}

/// Root folders of the mods `map` depends on (`mods/….stormmod`), first loaded first, the map itself not included.
pub fn map_mod_order(
    casc: &CascAssetStorage,
    map: &StormMapStorage,
) -> Result<Vec<String>, ModOrderError> {
    let document = map.read_member("DocumentInfo").map_err(ModOrderError::Map)?;
    let direct = document_dependencies(&document)
        .map_err(|reason| ModOrderError::Document(map.path().display().to_string(), reason))?;
    dependency_order(direct, |package| {
        let name = format!("{package}/documentinfo");
        let failed = |reason: String| ModOrderError::Document(name.clone(), reason);
        let path = AssetPath::new(&name).map_err(|error| failed(error.to_string()))?;
        // The base data packages (Core, Heroes, HeroesData) are installed without a DocumentInfo.
        if casc.catalog().get(&path).is_none() {
            return Ok(Vec::new());
        }
        let document = casc.open(&path).map_err(|error| failed(error.to_string()))?;
        document_dependencies(&document).map_err(failed)
    })
}

fn dependency_order<E>(
    direct: Vec<String>,
    mut dependencies_of: impl FnMut(&str) -> Result<Vec<String>, E>,
) -> Result<Vec<String>, E> {
    fn visit<E>(
        package: String,
        dependencies_of: &mut impl FnMut(&str) -> Result<Vec<String>, E>,
        seen: &mut HashSet<String>,
        order: &mut Vec<String>,
    ) -> Result<(), E> {
        if !seen.insert(package.clone()) {
            return Ok(());
        }
        for dependency in dependencies_of(&package)? {
            visit(dependency, dependencies_of, seen, order)?;
        }
        order.push(package);
        Ok(())
    }

    let mut seen = HashSet::new();
    let mut order = Vec::new();
    for package in direct {
        visit(package, &mut dependencies_of, &mut seen, &mut order)?;
    }
    Ok(order)
}

/// `<DocInfo><Dependencies><Value>bnet:Starcraft (Mod)/0.0/1330,file:Mods\…\starcraft.stormmod</Value>`.
/// `ModifiableDependencies` next to it is not a dependency list: it names the mods the editor may write to.
fn document_dependencies(document: &Blob) -> Result<Vec<String>, String> {
    let text = std::str::from_utf8(document.bytes()).map_err(|error| error.to_string())?;
    let xml = roxmltree::Document::parse(text.trim_start_matches('\u{feff}'))
        .map_err(|error| error.to_string())?;
    xml.root_element()
        .children()
        .filter(|node| node.has_tag_name("Dependencies"))
        .flat_map(|node| node.children().filter(|value| value.has_tag_name("Value")))
        .map(|value| {
            let value = value.text().unwrap_or_default();
            let (_, file) = value
                .rsplit_once("file:")
                .ok_or_else(|| format!("dependency without a file: {value:?}"))?;
            AssetPath::new(file)
                .map(|path| path.as_str().to_owned())
                .map_err(|error| error.to_string())
        })
        .collect()
}

#[derive(Debug)]
pub enum ModOrderError {
    Map(StormMapError),
    /// The document that could not be used and why.
    Document(String, String),
}

impl fmt::Display for ModOrderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Map(error) => write!(formatter, "DocumentInfo карты: {error}"),
            Self::Document(name, reason) => write!(formatter, "зависимости {name}: {reason}"),
        }
    }
}

impl std::error::Error for ModOrderError {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Direct dependencies as the documents of build 98858 declare them.
    const DECLARED: &[(&str, &[&str])] = &[
        ("onelanemapshared", &["ingameheroselection", "heroesdata"]),
        ("ingameheroselection", &["heroesdata"]),
        ("starcraft", &["heroesdata"]),
        ("braxisholdoutdata", &["starcraft"]),
        ("braxisholdout", &["braxisholdoutdata"]),
        ("braxisoutpost", &["onelanemapshared", "braxisholdoutdata", "braxisholdout"]),
        ("overwatchdata", &["heroesdata"]),
        ("volskayadata", &["heroesdata", "overwatchdata"]),
        ("conveyorbelts", &["heroesdata"]),
        ("industrialdistrict", &["ingameheroselection", "onelanemapshared", "volskayadata", "conveyorbelts"]),
        ("heavenhell", &["heroesdata"]),
        ("silvercity", &["heavenhell", "onelanemapshared"]),
    ];

    fn order(direct: &[&str]) -> Vec<String> {
        let owned = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        dependency_order(owned(direct), |package| {
            let declared = DECLARED.iter().find(|(name, _)| *name == package);
            Ok::<_, ()>(declared.map(|(_, names)| owned(names)).unwrap_or_default())
        })
        .unwrap()
    }

    /// The expected lists are the replays' `m_cacheHandles`; the packages every match starts with come first there.
    #[test]
    fn order_is_the_one_the_game_records_in_replays() {
        assert_eq!(
            order(&["braxisoutpost", "ingameheroselection"]),
            [
                "heroesdata", "ingameheroselection", "onelanemapshared", "starcraft", "braxisholdoutdata",
                "braxisholdout", "braxisoutpost",
            ],
        );
        assert_eq!(
            order(&["industrialdistrict"]),
            [
                "heroesdata", "ingameheroselection", "onelanemapshared", "overwatchdata", "volskayadata",
                "conveyorbelts", "industrialdistrict",
            ],
        );
        assert_eq!(
            order(&["silvercity", "ingameheroselection"]),
            ["heroesdata", "heavenhell", "ingameheroselection", "onelanemapshared", "silvercity"],
        );
    }

    #[test]
    fn a_dependency_cycle_ends() {
        let result = dependency_order(vec!["a".to_owned()], |package| {
            Ok::<_, ()>(vec![if package == "a" { "b" } else { "a" }.to_owned()])
        });
        assert_eq!(result.unwrap(), ["b", "a"]);
    }

    /// The first lines of the file in builds 98785 and 98858: the order is the file's, not the alphabet's.
    #[test]
    fn included_mods_keep_the_order_of_the_file() {
        let document = Blob::from_vec(
            b"<?xml version=\"1.0\" encoding=\"us-ascii\"?>\
              <Includes id=\"Mods/HeroesData.StormMod\">\
              <Path value=\"Mods/HeroMods/Junkrat.StormMod\" />\
              <Path value=\"Mods/HeroMods/Firebat.StormMod\" />\
              <Path value=\"Mods/HeroMods/ChoGall.StormMod\" /></Includes>"
                .to_vec(),
        );
        assert_eq!(
            include_paths(&document).unwrap(),
            ["mods/heromods/junkrat.stormmod", "mods/heromods/firebat.stormmod", "mods/heromods/chogall.stormmod"],
        );
        assert!(include_paths(&Blob::from_vec(b"<Includes><Path /></Includes>".to_vec())).is_err());
    }

    #[test]
    fn reads_dependencies_and_not_the_editor_list() {
        let document = Blob::from_vec(
            b"\xef\xbb\xbf<?xml version=\"1.0\" encoding=\"utf-8\"?>\
              <DocInfo><Dependencies>\
              <Value>bnet:Braxis Holdout (Mod)/0.0/1419,file:Mods\\heroesmapmods/battlegroundmapmods/braxisholdout.stormmod</Value>\
              </Dependencies><ModifiableDependencies>\
              <Value>Mods/HeroesData.StormMod</Value></ModifiableDependencies></DocInfo>"
                .to_vec(),
        );
        assert_eq!(
            document_dependencies(&document).unwrap(),
            ["mods/heroesmapmods/battlegroundmapmods/braxisholdout.stormmod"],
        );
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
