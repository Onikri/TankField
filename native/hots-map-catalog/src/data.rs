use hots_formats::stormmap::{parse_catalog, parse_catalog_includes, CatalogRecord};
use hots_game_data::{included_mods, AssetStorage, CascAssetStorage, BASE_MODS};
use hots_import::CatalogResolver;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

#[derive(Default)]
pub struct Data {
    pub resolver: CatalogResolver,
    pub records: BTreeMap<(String, String), Vec<CatalogRecord>>,
    pub strings: HashMap<String, String>,
    pub issues: Vec<String>,
    seen: HashSet<String>,
}

impl Data {
    pub fn read(storage: &mut CascAssetStorage) -> Result<Self, String> {
        let mut data = Self::default();
        let mut packages = BASE_MODS.map(str::to_owned).to_vec();
        packages.extend(included_mods(storage).map_err(|why| why.to_string())?);
        storage.set_virtual_mounts(packages.iter().map(|p| format!("{p}/base.stormassets")));
        for package in packages {
            let root = format!("{package}/base.stormdata/");
            let prefix = format!("{root}gamedata/");
            let manifest = format!("{root}gamedata.xml");
            let has_manifest = storage.resolve_virtual(&manifest).is_some();
            let mut paths: Vec<_> = storage
                .catalog()
                .find_prefix(&prefix)
                .map(|entry| entry.path.as_str())
                .filter(|path| {
                    path.ends_with(".xml") && (!has_manifest || !path[prefix.len()..].contains('/'))
                })
                .collect();
            paths.sort_unstable();
            for path in paths {
                data.document(storage, &root, path);
            }
            if has_manifest {
                data.document(storage, &root, &manifest);
            }
            for locale in ["enus", "ruru"] {
                let path = format!("{package}/{locale}.stormdata/localizeddata/gamestrings.txt");
                let Some(entry) = storage.resolve_virtual(&path) else {
                    continue;
                };
                match storage.open(&entry.path) {
                    Ok(blob) => {
                        for line in String::from_utf8_lossy(blob.bytes())
                            .trim_start_matches('\u{feff}')
                            .lines()
                        {
                            if let Some((key, value)) = line.split_once('=') {
                                if key.contains("/Name/") && !value.is_empty() {
                                    data.strings.insert(
                                        format!("{locale}/{}", key.to_ascii_lowercase()),
                                        value.to_owned(),
                                    );
                                }
                            }
                        }
                    }
                    Err(why) => data.issues.push(format!("{path}: {why}")),
                }
            }
        }
        Ok(data)
    }

    fn document(&mut self, storage: &CascAssetStorage, root: &str, path: &str) {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        if !self.seen.insert(path.clone()) {
            return;
        }
        let blob = match storage.open_virtual(&path) {
            Ok(blob) => blob,
            Err(why) => {
                self.issues.push(format!("{path}: {why}"));
                return;
            }
        };
        if let Ok(includes) = parse_catalog_includes(&blob) {
            for include in includes.iter() {
                let child = if include.to_ascii_lowercase().starts_with("mods/") {
                    include.to_string()
                } else {
                    format!("{root}{include}")
                };
                self.document(storage, root, &child);
            }
        }
        let records = match parse_catalog(&blob) {
            Ok(records) => records,
            Err(why) => {
                self.issues.push(format!("{path}: {why}"));
                return;
            }
        };
        self.learn(&records, &path);
    }

    pub fn learn(&mut self, records: &[CatalogRecord], path: &str) {
        for record in records.iter() {
            if matches!(
                record.class.as_ref(),
                "CActorDoodad" | "CActorUnit" | "CUnit" | "CHero" | "CModel" | "CFootprint"
            ) {
                self.records
                    .entry((record.class.to_string(), record.id.to_ascii_lowercase()))
                    .or_default()
                    .push(record.clone());
            }
        }
        let relevant: Vec<_> = records
            .iter()
            .filter(|r| {
                r.class.starts_with("CActor")
                    || matches!(
                        r.class.as_ref(),
                        "CUnit" | "CHero" | "CModel" | "CFootprint" | "const"
                    )
            })
            .cloned()
            .collect();
        self.resolver.push_with_source(&relevant, Some(path));
    }

    pub fn field(&self, class: &str, id: &str, field: &str) -> Option<&str> {
        let mut id = id;
        let mut seen = HashSet::new();
        while seen.insert(id) {
            let records = self
                .records
                .get(&(class.to_owned(), id.to_ascii_lowercase()))?;
            if let Some(value) = records
                .iter()
                .rev()
                .flat_map(|r| r.fields.iter().rev())
                .find_map(|(name, value)| (name.as_ref() == field).then_some(value.as_ref()))
            {
                return Some(value);
            }
            id = records.iter().rev().find_map(|r| r.parent.as_deref())?;
        }
        None
    }

    /// Whether the thing's own records (not its parent's) carry this value of a repeated field.
    pub fn has(&self, class: &str, id: &str, field: &str, value: &str) -> bool {
        self.records
            .get(&(class.to_owned(), id.to_ascii_lowercase()))
            .is_some_and(|records| {
                records
                    .iter()
                    .flat_map(|r| r.fields.iter())
                    .any(|(name, is)| name.as_ref() == field && is.as_ref() == value)
            })
    }

    pub fn title(&self, locale: &str, family: &str, id: &str) -> Option<String> {
        let key = format!("{family}/Name/{id}");
        let lookup = |key: &str| {
            self.strings
                .get(&format!("{locale}/{}", key.to_ascii_lowercase()))
        };
        let raw =
            lookup(&key).or_else(|| lookup(self.field(&format!("C{family}"), id, "Name")?))?;
        let mut title = String::new();
        let mut tag = false;
        for c in raw.chars() {
            match c {
                '<' => tag = true,
                '>' => tag = false,
                _ if !tag => title.push(c),
                _ => {}
            }
        }
        let title = title.trim().replace("&amp;", "&");
        (!title.is_empty() && !title.contains("##")).then_some(title)
    }
}

pub fn variants(storage: &CascAssetStorage, path: &str, count: usize) -> Vec<(u16, Arc<str>)> {
    let path = path.replace('\\', "/");
    let (stem, ext) = path.rsplit_once('.').unwrap_or((&path, "m3"));
    let family = stem
        .rsplit_once('_')
        .filter(|(_, suffix)| suffix.len() == 2 && suffix.parse::<u8>().is_ok())
        .map_or(stem, |(family, _)| family);
    let mut variants = Vec::new();
    if storage.resolve_virtual(&path).is_some() {
        variants.push((0, Arc::from(path.as_str())));
    }
    for i in 0..count.max(100).min(u16::MAX as usize) {
        let file = format!("{family}_{i:02}.{ext}");
        if (i != 0 || variants.is_empty()) && storage.resolve_virtual(&file).is_some() {
            variants.push((i as u16, Arc::from(file)));
        }
    }
    variants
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
