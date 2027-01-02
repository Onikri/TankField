//! Catalog link order: the index the engine gives each catalog entry id (`link + 0x40`), which is the order
//! `CatalogEntryCount` / `CatalogEntryGet` list a catalog's entries in.
//!
//! [wave 11, 2026-12-08] Ported from Heroes of the Storm build 98785:
//! - `0x15facc0` finds an id in the catalog's link map (`+0xa8`) or creates it with the next index (`+0xc8`), appending
//!   it to the link array (`+0x90`) and the entry array (`+0x38` / `+0x48`). Field values create links while the
//!   catalog XML loads: a field's parse handler (descriptor `+0x88`) goes through `0x5ebe50` to `0x15facc0`. Only
//!   `catalog + 0xf8` (set by `0x15fa410`, which preloads `GameData/Hashes/*.hash`) limits creation to values with
//!   `##`; no supported install has such a file ([`CatalogLinkBuilder::load_mod`] refuses one).
//! - `0x20831d0` / `0x20830c0` (`CatalogEntryGet` `0x207f6c0`, `CatalogEntryCount` `0x207f5e0`): the script's list
//!   is the entry array in index order, without empty entries and entries whose record has the default bit.
//! - File order: `0x31f3c0` registers the 92 default catalog files (`0x2f33240`) in the file table first
//!   (`0x16064f0` appends to its list); for each mod `0x321590` -> `0x16082e0` appends the mod's `GameData.xml`
//!   `<Catalog path>` files, and `0x16075e0` loads the list in order: the default files (mod 0, loaded for every
//!   mod), then the mod's own files.
//! - A record creates its id first. A record that is not `default="1"` takes, before its own fields, the fields of
//!   its `default="1"` ancestors (the `parent` attribute, or the class default `<CX default="1">` whose id is the
//!   class name), root first, with its tokens replaced (`##id##` by its id, `##name##` by the value of the
//!   record's attribute `name`, as `heroid="AI"`); a field it authors itself replaces the template
//!   field of the same name. Default records create their raw values (`##id##` included).
//!
//! Checked against the engine's link arrays of a process snapshot (`snapshot_07`, the `replay_join` game) for
//! every catalog the snapshot holds: the four catalogs the scripts list (`Skin`, `Spray`, `Banner`,
//! `AnnouncerPack`) match link for link. Values this port does not parse (composite link types, `$` constants,
//! structure defaults) mark their catalog uncertain, and [`CatalogLinkOrder::entries`] refuses it.

use super::catalog_link_arrays_generated::ARRAY_FIELDS;
use super::catalog_links_generated::{CATALOG_FILES, LINK_FIELDS, LINK_TYPES, RECORD_CATALOGS};
use super::catalog_struct_generated::RECORD_PARENTS;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

const REFERENCE_CATALOG: u8 = 255;

/// An owned XML element (default records keep theirs for the template fields of later records).
#[derive(Clone, Debug)]
struct Element {
    tag: String,
    attributes: Vec<(String, String)>,
    children: Vec<Element>,
    /// `<?token id="heroid" type="CHeroLink" value="Bogus"?>`: the tokens the element declares with a value.
    declared: Vec<(String, String)>,
}

impl Element {
    fn remove_overridden_members(&mut self, other: &Self) {
        let overridden = |key: &str| other.attribute(key).is_some()
            || other.children.iter().any(|child| child.tag == key);
        self.attributes.retain(|(name, _)| name == "index" || !overridden(name));
        self.children.retain(|child| !overridden(&child.tag));
    }

    fn from_node(node: roxmltree::Node) -> Self {
        Self {
            tag: node.tag_name().name().to_owned(),
            attributes: node
                .attributes()
                .map(|attribute| (attribute.name().to_owned(), attribute.value().to_owned()))
                .collect(),
            children: node.children().filter(roxmltree::Node::is_element).map(Self::from_node).collect(),
            declared: node
                .children()
                .filter_map(|child| child.pi())
                .filter(|pi| pi.target == "token")
                .filter_map(|pi| {
                    let text = pi.value.unwrap_or_default();
                    Some((pi_attribute(text, "id")?, pi_attribute(text, "value")?))
                })
                .collect(),
        }
    }

    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    /// A copy with every `##name##` token of `tokens` replaced by its value.
    fn substituted(&self, tokens: &[(String, String)]) -> Self {
        Self {
            tag: self.tag.clone(),
            attributes: self
                .attributes
                .iter()
                .map(|(key, value)| (key.clone(), substitute(value, tokens)))
                .collect(),
            children: self.children.iter().map(|child| child.substituted(tokens)).collect(),
            declared: self.declared.clone(),
        }
    }
}

/// `value` with every `##name##` of `tokens` replaced by its value.
pub(super) fn substitute(value: &str, tokens: &[(String, String)]) -> String {
    let mut value = value.to_owned();
    if value.contains("##") {
        for (name, token) in tokens {
            value = value.replace(&format!("##{name}##"), token);
        }
    }
    value
}

/// Attribute `name` of a processing instruction's text (`id="heroid" type="CHeroLink" value="Bogus"`).
fn pi_attribute(text: &str, name: &str) -> Option<String> {
    let mut rest = text;
    while let Some(at) = rest.find('=') {
        let key = rest[..at].trim();
        let after = rest[at + 1..].trim_start();
        let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let end = after[1..].find(quote)?;
        if key == name {
            return Some(after[1..1 + end].to_owned());
        }
        rest = &after[end + 2..];
    }
    None
}

/// What a record contributes to the token values of the records that inherit from it.
#[derive(Clone, Debug, Default)]
struct RecordTokens {
    class: String,
    parent: Option<String>,
    /// The record element's attributes other than `id`, `parent` and `default` (`heroid="AI"`).
    attributes: Vec<(String, String)>,
    /// `<?token id=".." value=".."?>` declarations.
    declared: Vec<(String, String)>,
}

fn merge_tokens(stored: &mut Vec<(String, String)>, new: impl Iterator<Item = (String, String)>) {
    for (name, value) in new {
        match stored.iter_mut().find(|(stored, _)| *stored == name) {
            Some((_, stored)) => *stored = value,
            None => stored.push((name, value)),
        }
    }
}

fn catalog_index(name: &str) -> Option<u8> {
    CATALOG_FILES
        .iter()
        .position(|(catalog, _)| catalog.eq_ignore_ascii_case(name))
        .map(|index| index as u8)
}

fn record_catalog(class: &str) -> Option<u8> {
    RECORD_CATALOGS
        .binary_search_by(|(record, _)| (*record).cmp(class))
        .ok()
        .map(|index| RECORD_CATALOGS[index].1)
}

fn field_type(owner: &str, field: &str) -> Option<&'static str> {
    LINK_FIELDS
        .binary_search_by(|(o, f, _)| (*o, *f).cmp(&(owner, field)))
        .ok()
        .map(|index| LINK_FIELDS[index].2)
}

fn link_type(name: &str) -> Option<(u8, u8)> {
    LINK_TYPES.iter().find(|(type_name, _, _)| *type_name == name).map(|(_, catalog, kind)| (*catalog, *kind))
}

fn is_structure(name: &str) -> bool {
    let start = LINK_FIELDS.partition_point(|(owner, _, _)| *owner < name);
    LINK_FIELDS.get(start).is_some_and(|(owner, _, _)| *owner == name)
}

fn is_array_field(owner: &str, field: &str) -> bool {
    ARRAY_FIELDS
        .binary_search_by(|(o, f)| (*o, *f).cmp(&(owner, field)))
        .is_ok()
}

fn record_parent_class(class: &str) -> Option<&'static str> {
    RECORD_PARENTS
        .binary_search_by(|(child, _)| child.cmp(&class))
        .ok()
        .map(|index| RECORD_PARENTS[index].1)
}

/// The override slot of each element: explicit `index`, the next slot of a dynamic array, or `None` for a scalar.
fn assign_slots(owner: &str, fields: &[Element], next_implicit: &mut HashMap<String, u64>) -> Vec<Option<String>> {
    fields
        .iter()
        .map(|field| {
            if let Some(index) = field.attribute("index") {
                if let Ok(number) = index.parse::<u64>() {
                    let next = next_implicit.entry(field.tag.clone()).or_insert(0);
                    *next = (*next).max(number + 1);
                }
                Some(index.to_owned())
            } else if is_array_field(owner, &field.tag) {
                let next = next_implicit.entry(field.tag.clone()).or_insert(0);
                let slot = next.to_string();
                *next += 1;
                Some(slot)
            } else {
                None
            }
        })
        .collect()
}

/// The engine's link order per catalog (index of [`CATALOG_FILES`]).
#[derive(Clone, Debug, Default)]
pub struct CatalogLinkOrder {
    links: BTreeMap<u8, Vec<Arc<str>>>,
    uncertain: BTreeMap<u8, String>,
    known_lengths: BTreeMap<u8, usize>,
    /// Token sources of every record, by catalog and id (later definitions add to them).
    tokens: BTreeMap<(u8, String), RecordTokens>,
}

impl CatalogLinkOrder {
    pub(super) fn known_prefix(&self, catalog: u8) -> &[Arc<str>] {
        let links = self.links.get(&catalog).map(Vec::as_slice).unwrap_or_default();
        &links[..self.known_lengths.get(&catalog).copied().unwrap_or(links.len())]
    }

    #[cfg(test)]
    pub(super) fn for_test(family: &str, ids: &[&str]) -> Self {
        let links = BTreeMap::from([(catalog_index(family).unwrap(), ids.iter().map(|&id| Arc::from(id)).collect())]);
        Self { links, ..Default::default() }
    }

    /// The links of catalog `index` in index order, or why their order is not known.
    pub fn links(&self, index: u32) -> Result<&[Arc<str>], String> {
        let catalog = u8::try_from(index)
            .ok()
            .filter(|&catalog| usize::from(catalog) < CATALOG_FILES.len())
            .ok_or_else(|| format!("catalog {index} is not one of the engine's catalogs"))?;
        if let Some(reason) = self.uncertain.get(&catalog) {
            return Err(format!(
                "link order of catalog {} is not derived: {reason}",
                CATALOG_FILES[usize::from(catalog)].0
            ));
        }
        Ok(self.links.get(&catalog).map(Vec::as_slice).unwrap_or_default())
    }

    /// The tokens entry `id` of the catalog named `catalog` (case ignored) substitutes in the values it inherits,
    /// `id` first.
    pub fn tokens(&self, catalog: &str, id: &str) -> Vec<(String, String)> {
        match CATALOG_FILES.iter().position(|(name, _)| name.eq_ignore_ascii_case(catalog)) {
            Some(index) => self.resolve_tokens(index as u8, id),
            None => vec![("id".to_owned(), id.to_owned())],
        }
    }

    /// The token values of `id`, nearest definition first: `id`, then from the record up its ancestors (its
    /// `parent`, else the class default whose id is the class name) each record's attributes, then its
    /// `<?token?>` declarations.
    fn resolve_tokens(&self, catalog: u8, id: &str) -> Vec<(String, String)> {
        let mut tokens = vec![("id".to_owned(), id.to_owned())];
        let mut current = id.to_owned();
        let mut visited = BTreeSet::new();
        while visited.insert(current.clone()) {
            let Some(record) = self.tokens.get(&(catalog, current.clone())) else { break };
            for (name, value) in record.attributes.iter().chain(&record.declared) {
                if !tokens.iter().any(|(known, _)| known == name) {
                    tokens.push((name.clone(), value.clone()));
                }
            }
            current = match &record.parent {
                Some(parent) => parent.clone(),
                None if current != record.class => record.class.clone(),
                None => break,
            };
        }
        tokens
    }

    pub(super) fn known_index(&self, family: &str, id: &str) -> Option<u32> {
        let links = self.known_prefix(catalog_index(family)?);
        links.iter().position(|name| name.as_ref() == id)?.try_into().ok()
    }

    pub(super) fn known_link(&self, family: &str, index: u32) -> Option<&str> {
        self.known_prefix(catalog_index(family)?).get(index as usize).map(AsRef::as_ref)
    }

    /// Lookup in the loaded order, including any map links appended after the mods.
    /// The partial CRC probe checks this order against the event tables independently.
    pub(super) fn probe_index(&self, family: &str, id: &str) -> Option<u32> {
        let links = self.links.get(&catalog_index(family)?)?;
        links.iter().position(|name| name.as_ref() == id).map(|i| i as u32)
    }

    /// The engine name of catalog `index` (`Skin`, ...).
    pub fn catalog_name(index: u32) -> Option<&'static str> {
        CATALOG_FILES.get(index as usize).map(|(name, _)| *name)
    }

    /// Diagnostic: every catalog's links (`TANK_DUMP_CATALOG_LINKS`), uncertain ones with their reason.
    pub fn dump(&self) -> Vec<(&'static str, Vec<Arc<str>>, Option<String>)> {
        CATALOG_FILES
            .iter()
            .enumerate()
            .map(|(index, (name, _))| {
                let index = index as u8;
                (
                    *name,
                    self.links.get(&index).cloned().unwrap_or_default(),
                    self.uncertain.get(&index).cloned(),
                )
            })
            .collect()
    }

    /// Serialize the derived link order for a local asset cache.
    pub fn encode_json(&self) -> String {
        use serde_json::{json, Map, Value};
        let mut links = Map::new();
        for (catalog, entries) in &self.links {
            links.insert(
                catalog.to_string(),
                Value::Array(entries.iter().map(|id| json!(id.as_ref())).collect()),
            );
        }
        let uncertain: Map<String, Value> = self
            .uncertain
            .iter()
            .map(|(catalog, reason)| (catalog.to_string(), json!(reason)))
            .collect();
        let known_lengths: Map<String, Value> = self
            .known_lengths
            .iter()
            .map(|(catalog, length)| (catalog.to_string(), json!(length)))
            .collect();
        let tokens: Vec<Value> = self
            .tokens
            .iter()
            .map(|((catalog, id), record)| {
                json!([
                    catalog,
                    id,
                    record.class,
                    record.parent,
                    record.attributes,
                    record.declared,
                ])
            })
            .collect();
        json!({
            "links": links,
            "uncertain": uncertain,
            "known_lengths": known_lengths,
            "tokens": tokens,
        })
        .to_string()
    }

    /// Restore a link order written by [`CatalogLinkOrder::encode_json`].
    pub fn decode_json(text: &str) -> Result<Self, String> {
        use serde_json::Value;
        let value: Value = serde_json::from_str(text).map_err(|error| format!("link order JSON: {error}"))?;
        let mut order = CatalogLinkOrder::default();
        let links = value["links"]
            .as_object()
            .ok_or("link order JSON: missing links")?;
        for (catalog, entries) in links {
            let catalog: u8 = catalog.parse().map_err(|_| "link order JSON: catalog index")?;
            let list = entries.as_array().ok_or("link order JSON: links array")?;
            let list = list
                .iter()
                .map(|entry| entry.as_str().map(Arc::from).ok_or("link order JSON: link string"))
                .collect::<Result<Vec<Arc<str>>, _>>()?;
            order.links.insert(catalog, list);
        }
        if let Some(uncertain) = value["uncertain"].as_object() {
            for (catalog, reason) in uncertain {
                let catalog: u8 = catalog.parse().map_err(|_| "link order JSON: uncertain catalog")?;
                order.uncertain.insert(
                    catalog,
                    reason.as_str().ok_or("link order JSON: uncertain reason")?.to_owned(),
                );
            }
        }
        if let Some(lengths) = value["known_lengths"].as_object() {
            for (catalog, length) in lengths {
                let catalog: u8 = catalog.parse().map_err(|_| "link order JSON: known catalog")?;
                order.known_lengths.insert(
                    catalog,
                    length.as_u64().ok_or("link order JSON: known length")? as usize,
                );
            }
        }
        if let Some(tokens) = value["tokens"].as_array() {
            for row in tokens {
                let fields = row.as_array().ok_or("link order JSON: token row")?;
                if fields.len() != 6 {
                    return Err("link order JSON: token row width".into());
                }
                let catalog: u8 = fields[0]
                    .as_u64()
                    .and_then(|v| u8::try_from(v).ok())
                    .ok_or("link order JSON: token catalog")?;
                let id = fields[1].as_str().ok_or("link order JSON: token id")?.to_owned();
                let class = fields[2].as_str().ok_or("link order JSON: token class")?.to_owned();
                let parent = fields[3].as_str().map(str::to_owned);
                let mut attributes = Vec::new();
                for pair in fields[4].as_array().ok_or("link order JSON: token attributes")? {
                    let pair = pair.as_array().ok_or("link order JSON: token attribute")?;
                    if pair.len() != 2 {
                        return Err("link order JSON: token attribute width".into());
                    }
                    attributes.push((
                        pair[0].as_str().ok_or("link order JSON: token attribute name")?.to_owned(),
                        pair[1].as_str().ok_or("link order JSON: token attribute value")?.to_owned(),
                    ));
                }
                let mut declared = Vec::new();
                for pair in fields[5].as_array().ok_or("link order JSON: token declared")? {
                    let pair = pair.as_array().ok_or("link order JSON: token declared row")?;
                    if pair.len() != 2 {
                        return Err("link order JSON: token declared width".into());
                    }
                    declared.push((
                        pair[0].as_str().ok_or("link order JSON: declared name")?.to_owned(),
                        pair[1].as_str().ok_or("link order JSON: declared value")?.to_owned(),
                    ));
                }
                order.tokens.insert(
                    (catalog, id),
                    RecordTokens {
                        class,
                        parent,
                        attributes,
                        declared,
                    },
                );
            }
        }
        Ok(order)
    }
}

/// Builds [`CatalogLinkOrder`] from the mods' catalog XML in the engine's load order.
#[derive(Default)]
pub struct CatalogLinkBuilder {
    order: CatalogLinkOrder,
    seen: HashMap<u8, HashSet<Arc<str>>>,
    /// `default="1"` records by (catalog, id): class, parent, element.
    defaults: HashMap<(u8, String), (String, Option<String>, Element)>,
    /// Set while loading a layer whose file order is not the engine's: a new link makes its catalog uncertain.
    unordered: Option<&'static str>,
}

impl CatalogLinkBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// One mod (`0x321590`): `files` maps paths relative to `base.stormdata/` (lower case, `/`) to their XML.
    /// The default catalog files load first, in catalog order, then the mod's `GameData.xml` catalogs.
    pub fn load_mod(&mut self, files: &BTreeMap<String, &str>) -> Result<(), String> {
        if let Some(hash) = files.keys().find(|path| path.starts_with("gamedata/hashes/")) {
            return Err(format!("{hash}: catalog hash files (0x15fa410) are not ported"));
        }
        let mut paths: Vec<String> = Vec::new();
        for (_, default) in CATALOG_FILES.iter() {
            let path = default.to_ascii_lowercase();
            if files.contains_key(&path) {
                paths.push(path);
            }
        }
        if let Some(includes) = files.get("gamedata.xml") {
            let document = roxmltree::Document::parse(includes).map_err(|error| format!("GameData.xml: {error}"))?;
            for node in document.root_element().children().filter(|node| node.has_tag_name("Catalog")) {
                let Some(path) = node.attribute("path") else { continue };
                let path = path.replace('\\', "/").to_ascii_lowercase();
                if files.contains_key(&path) && !paths.contains(&path) {
                    paths.push(path);
                }
            }
        }
        for path in paths {
            self.load_xml(&path, files[&path])?;
        }
        Ok(())
    }

    /// Catalog XML of a later layer (map dependency, map) in an order that is not the engine's: its records are
    /// read like the others, and a link created there makes its catalog uncertain.
    pub fn load_unordered(&mut self, name: &'static str, xml: &str) -> Result<(), String> {
        self.unordered = Some(name);
        let result = self.load_xml(name, xml);
        self.unordered = None;
        result
    }

    pub fn finish(self) -> CatalogLinkOrder {
        self.order
    }

    fn load_xml(&mut self, path: &str, xml: &str) -> Result<(), String> {
        let document = roxmltree::Document::parse(xml).map_err(|error| format!("{path}: {error}"))?;
        let root = document.root_element();
        if !root.has_tag_name("Catalog") {
            return Ok(());
        }
        for node in root.children().filter(roxmltree::Node::is_element) {
            let element = Element::from_node(node);
            if let Some(catalog) = record_catalog(&element.tag) {
                self.record(catalog, &element);
            } else if element.tag.starts_with('S') && element.attribute("id").is_none() && is_structure(&element.tag) {
                // A structure default (`<SCost ...>`): applied to every instance of the structure. Where its links
                // are created is not ported; one that carries a link makes the link's catalog uncertain.
                let mut probe = Probe::default();
                probe.structure(&element.tag, &element);
                for catalog in probe.catalogs {
                    self.uncertain(catalog, format!("{path}: structure default <{}> carries a link", element.tag));
                }
            }
        }
        Ok(())
    }

    fn uncertain(&mut self, catalog: u8, reason: String) {
        // A later unordered map layer can append new links, but cannot
        // change indices assigned before the first uncertain insertion.
        let len = self.order.links.get(&catalog).map_or(0, Vec::len);
        self.order.known_lengths.entry(catalog).or_insert(len);
        self.order.uncertain.entry(catalog).or_insert(reason);
    }

    fn add(&mut self, catalog: u8, value: &str) {
        if value.is_empty() {
            return;
        }
        if value.starts_with('$') {
            self.uncertain(catalog, format!("link value {value} is a catalog constant"));
            return;
        }
        let seen = self.seen.entry(catalog).or_default();
        if seen.contains(value) {
            return;
        }
        let value: Arc<str> = Arc::from(value);
        seen.insert(value.clone());
        if let Some(layer) = self.unordered {
            self.uncertain(catalog, format!("{layer} creates link {value} in a file order that is not ported"));
        }
        self.order.links.entry(catalog).or_default().push(value);
    }

    fn record(&mut self, catalog: u8, element: &Element) {
        let class = element.tag.as_str();
        let is_default = element.attribute("default") == Some("1");
        // A record without an id is the class's own record (`<CDSPLimiter>` creates link `CDSPLimiter`).
        let id = element.attribute("id").unwrap_or(class).to_owned();
        self.add(catalog, &id);
        let stored = self.order.tokens.entry((catalog, id.clone())).or_default();
        let first = stored.class.is_empty();
        stored.class = class.to_owned();
        if let Some(parent) = element.attribute("parent") {
            stored.parent = Some(parent.to_owned());
        }
        merge_tokens(
            &mut stored.attributes,
            element
                .attributes
                .iter()
                .filter(|(name, _)| !matches!(name.as_str(), "id" | "parent" | "default"))
                .cloned(),
        );
        merge_tokens(&mut stored.declared, element.declared.iter().cloned());
        let tokens = self.order.resolve_tokens(catalog, &id);
        let templates = if !is_default && first {
            self.templates(catalog, class, &id, element.attribute("parent"))
        } else {
            Vec::new()
        };
        // A field with an explicit `index` replaces that slot; an unindexed dynamic-array
        // element appends to the inherited slots, while a scalar replaces the one slot.
        let mut next_implicit = HashMap::new();
        for (_, field, slot) in &templates {
            if let Some(index) = slot {
                if let Ok(number) = index.parse::<u64>() {
                    let next = next_implicit.entry(field.tag.clone()).or_insert(0);
                    *next = (*next).max(number + 1);
                }
            }
        }
        let own_slots = assign_slots(class, &element.children, &mut next_implicit);
        for field in &element.children {
            self.record_field(class, field);
        }
        if !is_default && first {
            for (i, (owner, field, slot)) in templates.iter().enumerate() {
                let mut inherited = field.substituted(&tokens);
                // Actor assets merge per index and member. A Sound override keeps the
                // inherited Model, and an attribute can replace a child element.
                if class.starts_with("CActor")
                    && matches!(field_type(owner, &field.tag), Some("SActorAVCluster" | "SActorAVPair" | "SActorDeathData"))
                {
                    for (other, other_slot) in templates[i + 1..]
                        .iter()
                        .map(|(_, f, s)| (f, s))
                        .chain(element.children.iter().zip(&own_slots))
                        .filter(|(f, s)| f.tag == field.tag && *s == slot)
                    {
                        inherited.remove_overridden_members(other);
                    }
                } else if element
                    .children
                    .iter()
                    .zip(&own_slots)
                    .any(|(own, own_slot)| own.tag == field.tag && own_slot == slot)
                {
                    continue;
                }
                self.record_field(owner, &inherited);
            }
        }
        if is_default {
            // A later definition of the same default record extends it: a field with the same tag and index
            // replaces the earlier one, others are appended (core `<CCliff default="1">` keeps its `CliffMesh`
            // when heroesdata redefines it with `CliffMaterial` only).
            let parent = element.attribute("parent").map(str::to_owned);
            match self.defaults.get_mut(&(catalog, id.clone())) {
                Some((stored_class, stored_parent, stored)) => {
                    *stored_class = class.to_owned();
                    if parent.is_some() {
                        *stored_parent = parent;
                    }
                    for field in &element.children {
                        let index = field.attribute("index");
                        match stored.children.iter_mut().find(|old| old.tag == field.tag && old.attribute("index") == index) {
                            Some(old) => *old = field.clone(),
                            None => stored.children.push(field.clone()),
                        }
                    }
                }
                None => {
                    self.defaults.insert((catalog, id), (class.to_owned(), parent, element.clone()));
                }
            }
        }
    }

    /// The effective fields of the record's `default="1"` ancestors, root first:
    /// (owner class, field element, override slot). Class defaults come from the record
    /// class chain (`RECORD_PARENTS`), so a `CRewardSkin` also inherits `CRewardHero`'s
    /// `<Hero value="##id##"/>` template.
    fn templates(&self, catalog: u8, class: &str, id: &str, parent: Option<&str>) -> Vec<(String, Element, Option<String>)> {
        let mut chain: Vec<(String, Element)> = Vec::new();
        let mut visited = BTreeSet::new();
        self.collect_templates(catalog, class, id, parent, &mut visited, &mut chain);
        let mut next_implicit = HashMap::new();
        let mut raw: Vec<(String, Element, Option<String>)> = Vec::new();
        for (owner, ancestor) in chain {
            let slots = assign_slots(&owner, &ancestor.children, &mut next_implicit);
            for (field, slot) in ancestor.children.into_iter().zip(slots) {
                raw.push((owner.clone(), field, slot));
            }
        }
        // A nearer ancestor overrides the earlier field in the same slot; actor asset
        // structures instead merge their members, so both entries stay for emission.
        let mut keep = vec![true; raw.len()];
        for i in 0..raw.len() {
            let (owner, field, slot) = &raw[i];
            let actor_structure = field_type(owner, &field.tag)
                .is_some_and(|ty| matches!(ty, "SActorAVCluster" | "SActorAVPair" | "SActorDeathData"));
            if actor_structure {
                continue;
            }
            if raw[i + 1..].iter().any(|(_, later, later_slot)| later.tag == field.tag && later_slot == slot) {
                keep[i] = false;
            }
        }
        raw.into_iter()
            .zip(keep)
            .filter_map(|(entry, keep)| keep.then_some(entry))
            .collect()
    }

    fn collect_templates(
        &self,
        catalog: u8,
        class: &str,
        id: &str,
        parent: Option<&str>,
        visited: &mut BTreeSet<String>,
        out: &mut Vec<(String, Element)>,
    ) {
        if let Some(parent) = parent {
            self.visit_template(catalog, parent, visited, out);
        } else if id != class && self.defaults.contains_key(&(catalog, class.to_owned())) {
            self.visit_template(catalog, class, visited, out);
        } else {
            let mut ancestor = record_parent_class(class);
            while let Some(parent_class) = ancestor {
                if self.defaults.contains_key(&(catalog, parent_class.to_owned())) {
                    self.visit_template(catalog, parent_class, visited, out);
                    break;
                }
                ancestor = record_parent_class(parent_class);
            }
        }
    }

    fn visit_template(
        &self,
        catalog: u8,
        key: &str,
        visited: &mut BTreeSet<String>,
        out: &mut Vec<(String, Element)>,
    ) {
        if !visited.insert(key.to_owned()) {
            return;
        }
        let Some((class, parent, element)) = self.defaults.get(&(catalog, key.to_owned())) else {
            return;
        };
        if let Some(parent) = parent {
            if self.defaults.contains_key(&(catalog, parent.clone())) {
                self.visit_template(catalog, parent, visited, out);
            }
        } else if key != class.as_str() && self.defaults.contains_key(&(catalog, class.clone())) {
            self.visit_template(catalog, class, visited, out);
        } else {
            let mut ancestor = record_parent_class(class);
            while let Some(parent_class) = ancestor {
                if self.defaults.contains_key(&(catalog, parent_class.to_owned())) {
                    self.visit_template(catalog, parent_class, visited, out);
                    break;
                }
                ancestor = record_parent_class(parent_class);
            }
        }
        out.push((class.clone(), element.clone()));
    }

    fn record_field(&mut self, owner: &str, element: &Element) {
        if owner.starts_with("CActor") && matches!(element.tag.as_str(), "On" | "Subject") {
            if let Some(send) = element.attribute("Send") {
                let mut words = send.split_ascii_whitespace();
                match words.next() {
                    Some("ModelSwap") => {
                        if let Some(model) = words.next() {
                            self.add(catalog_index("Model").unwrap(), model);
                        }
                    }
                    // `RefSetFromRequest ::actor.HeroStukov _Hero Caster Implicit StukovMassiveShoveLaunchMissile`:
                    // the effect after the request kind (engine Effect order, snapshot catalog 29).
                    Some("RefSetFromRequest") => {
                        if let Some(effect) = words.nth(4) {
                            self.add(catalog_index("Effect").unwrap(), effect);
                        }
                    }
                    _ => {}
                }
            }
            if let Some(terms) = element.attribute("Terms") {
                for term in terms.split(';') {
                    let mut tokens = term.trim().trim_start_matches('!').split_whitespace();
                    let unit = match tokens.next() {
                        Some("MorphTo" | "MorphFrom") => tokens.next(),
                        Some("ValidateUnit") if tokens.nth(1) == Some("IncludeDerivedSnapshot") => tokens.next(),
                        _ => None,
                    };
                    if let Some(id) = unit {
                        self.add(catalog_index("Unit").unwrap(), id);
                    }
                    // `EffectParent MaievFanOfKnivesLeftKnife1Persistent` (engine Effect order, snapshot catalog 29).
                    if let Some(effect) = term.trim().trim_start_matches('!').strip_prefix("EffectParent ") {
                        self.add(29, effect.trim());
                    }
                    if let Some(links) = term.trim().trim_start_matches('!').strip_prefix("KilledByEffect ") {
                        self.value(29, 1, "CEffectLinks", links.trim().trim_matches(['{','}']));
                    }
                }
            }
        }
        if let Some(field) = field_type(owner, &element.tag) {
            self.field(field, element);
        }
    }

    fn field(&mut self, field: &str, element: &Element) {
        if let Some((catalog, kind)) = link_type(field) {
            let value = element.attribute("value").unwrap_or_default();
            self.value(catalog, kind, field, value);
        } else if is_structure(field) {
            for (name, value) in &element.attributes {
                if matches!(name.as_str(), "index" | "removed" | "value") {
                    continue;
                }
                if let Some(ty) = field_type(field, name) {
                    if let Some((catalog, kind)) = link_type(ty) {
                        self.value(catalog, kind, ty, value);
                    }
                }
            }
            for child in &element.children {
                if let Some(child_type) = field_type(field, &child.tag) {
                    self.field(child_type, child);
                }
            }
        }
    }

    fn value(&mut self, catalog: u8, kind: u8, field: &str, value: &str) {
        if value.is_empty() {
            return;
        }
        if kind == 0 {
            self.add(catalog, value);
            return;
        }
        match field {
            // 0x3349b0 -> 0x6368b0: result and text precede the optional
            // sound. Only the suffix after the second comma goes to 0x5eaab0.
            "CCmdResult" | "TCmdResult" => {
                if let Some(sound) = value.splitn(3, ',').nth(2) {
                    self.add(catalog, sound);
                }
                return;
            }
            "CAbilCommand" => {
                self.add(catalog, value.split(',').next().unwrap_or_default());
                return;
            }
            "CBehaviorLinkArray" | "CEffectLinks" => {
                for link in value.split_ascii_whitespace() {
                    self.add(catalog, link);
                }
                return;
            }
            _ => {}
        }
        let catalog = if catalog == REFERENCE_CATALOG {
            match value.split(',').next().and_then(catalog_index) {
                Some(catalog) => catalog,
                None => {
                    for catalog in 0..CATALOG_FILES.len() as u8 {
                        self.uncertain(catalog, format!("{field} value {value} names no catalog"));
                    }
                    return;
                }
            }
        } else {
            catalog
        };
        if field == "CCatalogReference" {
            if let Some(id) = value.split(',').nth(1) {
                self.add(catalog,id);
                return;
            }
        }
        self.uncertain(catalog, format!("composite {field} value {value} is not ported"));
    }
}

/// Catalogs a structure default would create links in.
#[derive(Default)]
struct Probe {
    catalogs: BTreeSet<u8>,
}

impl Probe {
    fn structure(&mut self, structure: &str, element: &Element) {
        for (name, value) in &element.attributes {
            if let Some((catalog, _)) = field_type(structure, name).and_then(link_type) {
                if !value.is_empty() {
                    self.catalogs.insert(catalog);
                }
            }
        }
        for child in &element.children {
            if let Some(child_type) = field_type(structure, &child.tag) {
                if let Some((catalog, _)) = link_type(child_type) {
                    if !child.attribute("value").unwrap_or_default().is_empty() {
                        self.catalogs.insert(catalog);
                    }
                } else {
                    self.structure(child_type, child);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog(name: &str) -> u32 {
        u32::from(catalog_index(name).unwrap())
    }

    fn ids(order: &CatalogLinkOrder, name: &str) -> Vec<String> {
        order.links(catalog(name)).unwrap().iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn hero_voice_override_keeps_other_inherited_indices() {
        let mut builder = CatalogLinkBuilder::new();
        builder.load_xml("test", r###"<Catalog>
            <CHero default="1" id="Parent">
                <VOArray index="UILockin" value="##id##_Lockin"/>
                <VOArray index="PingEnemyMissing" value="##id##_Ping"/>
            </CHero>
            <CHero id="Child" parent="Parent">
                <VOArray index="PingEnemyMissing" value="Custom"/>
            </CHero>
        </Catalog>"###).unwrap();
        let order = builder.finish();
        assert_eq!(order.known_index("Sound", "Child_Ping"), None);
        assert!(order.known_index("Sound", "Child_Lockin").is_some());
        assert!(order.known_index("Sound", "Custom").is_some());
    }

    #[test]
    fn sound_overrides_shadow_only_the_same_actor_array_slot() {
        let mut builder = CatalogLinkBuilder::new();
        builder.load_xml("test", r###"<Catalog>
            <CActorUnit default="1" id="Base">
                <SoundArray index="Birth" value="##unitName##_Birth"/>
                <SoundArray index="Help" value="##unitName##_Help"/>
                <SoundArray index="Ready" value="##unitName##_Ready"/>
            </CActorUnit>
            <CActorUnit default="1" id="Quiet" parent="Base">
                <SoundArray index="Birth" value=""/>
            </CActorUnit>
            <CActorUnit id="A" parent="Quiet" unitName="Hero">
                <SoundArray index="Help" value="Override"/>
            </CActorUnit>
        </Catalog>"###).unwrap();
        let order = builder.finish();
        assert_eq!(order.known_index("Sound", "Hero_Birth"), None);
        assert_eq!(order.known_index("Sound", "Hero_Help"), None);
        assert!(order.known_index("Sound", "Hero_Ready").is_some());
        assert!(order.known_index("Sound", "Override").is_some());
    }

    #[test]
    fn command_result_only_interns_the_optional_sound() {
        let mut builder = CatalogLinkBuilder::new();
        let sound = catalog_index("Sound").unwrap();
        for (ty, value) in [
            ("CCmdResult", "MustTargetUnit"),
            ("TCmdResult", "Error,Text"),
            ("CCmdResult", "Error,Text,"),
            ("TCmdResult", "Error,,Alert"),
            ("CCmdResult", "Error,Text,Alert"),
            ("CCmdResult", "Error,Text,Other"),
        ] {
            builder.value(sound, 1, ty, value);
        }
        assert_eq!(ids(&builder.finish(), "Sound"), ["Alert", "Other"]);
    }

    #[test]
    fn actor_terms_reserve_unit_links_in_expression_order() {
        let mut builder = CatalogLinkBuilder::new();
        builder.load_xml("test", r###"<Catalog>
            <CActorUnit id="Unit">
                <On Terms="AbilMorph.*.Start; MorphTo ##unitName##Burrowed"/>
                <On Terms="!MorphFrom Base"/>
                <Subject Terms="ValidateUnit Visible IncludeDerivedSnapshot Dummy"/>
            </CActorUnit>
            <CUnit id="Base"/>
        </Catalog>"###).unwrap();
        assert_eq!(ids(&builder.finish(), "Unit"), ["##unitName##Burrowed", "Base", "Dummy"]);
    }

    #[test]
    fn inherited_effects_and_composite_references_create_links_once() {
        let mut builder = CatalogLinkBuilder::new();
        builder.load_xml("test",r###"<Catalog>
            <CAbilEffect default="1"><Effect value="##id##"/></CAbilEffect>
            <CAbilEffectTarget id="Base"/>
            <CAbilEffectTarget id="Other"><Effect value="Explicit"/></CAbilEffectTarget>
            <CAbilEffectTarget id="Other"/>
            <CActorUnit id="Unit"><On Terms="UnitDeathCustomize; KilledByEffect {A B}"/></CActorUnit>
            <CUpgrade id="Up"><EffectArray Reference="Effect,Damage,Amount"/></CUpgrade>
        </Catalog>"###).unwrap();
        let order = builder.finish();
        assert_eq!(ids(&order, "Effect"), ["##id##","Base","Explicit","A","B","Damage"]);
    }

    /// The engine's Effect order (snapshot catalog 29) has these at the actor: Stukov's `StukovMassiveShoveLaunchMissile`,
    /// Witch Doctor's `WitchDoctorGargantuanWeaponImpactDummy`, Maiev's `MaievFanOfKnivesLeftKnife1Persistent`. An
    /// event's own effect (`Effect.X.Start`) is not one.
    #[test]
    fn actor_event_requests_and_effect_parents_create_effect_links() {
        let mut builder = CatalogLinkBuilder::new();
        builder.load_xml("test", r###"<Catalog>
            <CActorModel id="Model">
                <On Terms="UnitBirth.Missile" Send="RefSetFromRequest ::actor.Hero _Hero Caster Implicit Launch"/>
                <On Terms="Effect.Started.Start; EffectParent Parent" Send="AnimPlay Stand"/>
                <On Terms="ActorCreation" Send="RefSetFromRequest ::actor.propshost _Unit Caster Find Impact"/>
            </CActorModel>
        </Catalog>"###).unwrap();
        assert_eq!(ids(&builder.finish(), "Effect"), ["Launch", "Parent", "Impact"]);
    }

    #[test]
    fn default_files_load_before_listed_files_and_references_create_links() {
        let bundle = r#"<Catalog><CBundle id="B"><SkinArray Hero="H" Skin="SkinB"/></CBundle></Catalog>"#;
        let hero = r#"<Catalog><CHero id="H"><SkinArray value="SkinA"/></CHero>
            <CSkin id="SkinA"/><CSkin id="SkinB"/><CSkin id="SkinC"/></Catalog>"#;
        let includes = r#"<Includes><Catalog path="GameData/Heroes/HData.xml"/></Includes>"#;
        let files = BTreeMap::from([
            ("gamedata/bundledata.xml".to_owned(), bundle),
            ("gamedata/heroes/hdata.xml".to_owned(), hero),
            ("gamedata.xml".to_owned(), includes),
        ]);
        let mut builder = CatalogLinkBuilder::new();
        builder.load_mod(&files).unwrap();
        let order = builder.finish();
        assert_eq!(ids(&order, "Skin"), ["SkinB", "SkinA", "SkinC"]);
        assert_eq!(ids(&order, "Hero"), ["H"]);
        assert_eq!(ids(&order, "Bundle"), ["B"]);
    }

    #[test]
    fn default_ancestors_supply_templates_unless_the_record_authors_the_field() {
        let reward = r###"<Catalog>
            <CRewardSkin default="1"><Skin value="##id##"/></CRewardSkin>
            <CRewardBanner default="1"><Banner value="##id##"/></CRewardBanner>
            <CRewardBanner default="1" id="StormBanner"/>
            <CRewardSkin id="RewardOnly"/>
            <CRewardBanner id="Own" parent="StormBanner"><Banner value="Authored"/></CRewardBanner>
            <CRewardBanner id="Inherited" parent="StormBanner"/>
        </Catalog>"###;
        let files = BTreeMap::from([("gamedata/rewarddata.xml".to_owned(), reward)]);
        let mut builder = CatalogLinkBuilder::new();
        builder.load_mod(&files).unwrap();
        let order = builder.finish();
        assert_eq!(ids(&order, "Skin"), ["##id##", "RewardOnly"]);
        assert_eq!(ids(&order, "Banner"), ["##id##", "Authored", "Inherited"]);
        assert_eq!(
            ids(&order, "Reward"),
            ["CRewardSkin", "CRewardBanner", "StormBanner", "RewardOnly", "Own", "Inherited"]
        );
    }

    #[test]
    fn late_unordered_links_do_not_invalidate_earlier_ability_indices() {
        let mut builder = CatalogLinkBuilder::new();
        builder.load_xml("base", r#"<Catalog><CAbilMove id="Move"/></Catalog>"#).unwrap();
        builder.load_unordered("map", r#"<Catalog><CAbilMove id="Extra"/></Catalog>"#).unwrap();
        let order = builder.finish();
        assert!(order.links(0).is_err());
        let prefix: Vec<_> = order.known_prefix(0).iter().map(|s| s.as_ref()).collect();
        assert_eq!(prefix, ["Move"]);
    }

    #[test]
    fn unported_values_and_unordered_layers_make_the_catalog_uncertain() {
        let actor = r#"<Catalog><CActorAction id="A"><LaunchAttachQuery Methods="AMFilter"/></CActorAction></Catalog>"#;
        let files = BTreeMap::from([("gamedata/actordata.xml".to_owned(), actor)]);
        let mut builder = CatalogLinkBuilder::new();
        builder.load_mod(&files).unwrap();
        builder.load_unordered("map", r#"<Catalog><CSkin id="MapSkin"/></Catalog>"#).unwrap();
        let order = builder.finish();
        assert!(order.links(catalog("AttachMethod")).is_err());
        assert!(order.links(catalog("Skin")).unwrap_err().contains("MapSkin"));
        assert_eq!(ids(&order, "Actor"), ["A"]);
    }
    #[test]
    fn actor_models_inherit_only_unmodified_members() {
        let mut builder = CatalogLinkBuilder::new();
        builder.load_xml("actors", r###"<Catalog>
            <CActorModel default="1"><Model value="##id##"/></CActorModel>
            <CActorDoodad id="Tree"/>
            <CActorDoodad id="Bush"><Model value="Shrub"/></CActorDoodad>
            <CActorAction default="1" id="Base">
                <ImpactMap index="None" Model="##id##Hit" ModelReaction="##id##React"/>
                <ImpactMap index="Shield" Model="##id##Shield"/>
            </CActorAction>
            <CActorAction id="Arrow" parent="Base">
                <ImpactMap index="None" Model="Spark"/>
                <On Terms="ActorCreation" Send="ModelSwap Alternate"/>
            </CActorAction>
        </Catalog>"###).unwrap();
        let order = builder.finish();
        for model in ["Tree", "Shrub", "ArrowReact", "ArrowShield", "Spark", "Alternate"] {
            assert!(order.known_index("Model", model).is_some(), "{model}");
        }
        for model in ["Bush", "ArrowHit"] {
            assert_eq!(order.known_index("Model", model), None);
        }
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
