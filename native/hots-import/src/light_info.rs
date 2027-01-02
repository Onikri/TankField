//! The `SLightInfo` a catalog `CLight` holds, resolved as the game resolves it.
//!
//! Light XML writes only what differs from the inherited value, down to one
//! vector component: `<Color Z="0.756863"/>` keeps the inherited X and Y.
//! What is inherited comes, in this order, from
//!
//! 1. the constructors `0x624f70` (`SLightInfo`) and `0x624f40`
//!    (`SDirectionalLight`): zeroes, except `AmbientEnvironmentMultiplier` = 1
//!    and `OperatorHDR` = 1;
//! 2. the structure default `<SLightInfo>` at the catalog root of
//!    `core.stormmod` `LightData.xml` (Key `Color` 1,1,1 x 0.8 and
//!    `SpecularColor` 1,1,1 x 1.02, `Back` without a `Color`, ...);
//! 3. the record's parents, then the record itself in every mod layer and in
//!    the map, each layer over the previous one.
//!
//! Checked on Base98785: the `CLight` entries in the game's memory hold these
//! values, and the colours computed this way are the ones in the constant
//! buffers of the captured frames.
//!
//! `LightRegions` change the light in parts of the map: each of the four
//! channels of the map's `LightingMap.tga` weighs one light setup, see
//! [`LightInfo::setups`].

use crate::color_map::{ColorMapParameters, ColorVariation, VARIATION_COMMANDS};
use crate::{CatalogResolver, LightSetupParameters};
use hots_formats::stormmap::{CatalogNode, CatalogRecord};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

/// Seconds in a game day, `CLight.TimePerDay` of the class default.
const TIME_PER_DAY: i32 = 86_400;
/// `CLight.TimeStart` of the class default, 06:00:00. `gamelib.galaxy` pauses
/// the time of day when a match starts, so a match keeps this time.
const TIME_START: i32 = 21_600;

/// `SLightInfo.DirectionalLight` slots.
const DIRECTIONAL_LIGHTS: [&str; 3] = ["Key", "Fill", "Back"];

/// `0x80f950` loads this light when the requested link has no entry.
const FALLBACK_LIGHT: &str = "DefaultLight";

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct DirectionalLight {
    pub color: [f32; 3],
    pub color_multiplier: f32,
    pub specular_color: [f32; 3],
    pub specular_multiplier: f32,
    /// Direction of light travel, HotS X/Y/Z (Z up).
    pub direction: [f32; 3],
}

/// `SLightRegionInfo`: the light one channel of the map's light region texture
/// gives. `AmbientEnvironmentMultiplier` is left out, the engine stores it with
/// the setup but no lighting constant takes it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LightRegion {
    /// Set: the region has the light of the whole map, whatever else it writes.
    use_default: bool,
    ambient_color: [f32; 3],
    specular_color: [f32; 3],
    specular_multiplier: f32,
    /// Key, Fill, Back.
    diffuse_colors: [[f32; 3]; 3],
    diffuse_multipliers: [f32; 3],
    fog_color: [f32; 3],
}

impl Default for LightRegion {
    /// The constructor `0x624f70`; a negative value means "not written".
    fn default() -> Self {
        Self {
            use_default: true,
            ambient_color: [-1.0; 3],
            specular_color: [-1.0; 3],
            specular_multiplier: -1.0,
            diffuse_colors: [[-1.0; 3]; 3],
            diffuse_multipliers: [-1.0; 3],
            fog_color: [-1.0; 3],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LightInfo {
    time_of_day: i32,
    pub ambient_color: [f32; 3],
    pub ambient_environment_multiplier: f32,
    pub operator_hdr: u32,
    colorize: bool,
    variations: Vec<ColorVariation>,
    /// `Param` values by lower-case index name; an absent one is 0.
    params: BTreeMap<String, f32>,
    /// Key, Fill, Back.
    pub directional: [DirectionalLight; 3],
    regions: [LightRegion; 4],
}

impl Default for LightInfo {
    fn default() -> Self {
        Self {
            time_of_day: 0,
            ambient_color: [0.0; 3],
            ambient_environment_multiplier: 1.0,
            operator_hdr: 1,
            colorize: false,
            variations: Vec::new(),
            params: BTreeMap::new(),
            directional: [DirectionalLight::default(); 3],
            regions: [LightRegion::default(); 4],
        }
    }
}

impl LightInfo {
    pub fn param(&self, name: &str) -> f32 {
        self.params
            .get(&name.to_ascii_lowercase())
            .copied()
            .unwrap_or(0.0)
    }

    /// The colour grading of the light, `0x6c9130`.
    pub fn color_map(&self) -> ColorMapParameters {
        ColorMapParameters {
            input_low: self.param("ColorizationInputLow"),
            input_high: self.param("ColorizationInputHigh"),
            input_gamma: self.param("ColorizationInputGamma"),
            output_low: self.param("ColorizationOutputLow"),
            output_high: self.param("ColorizationOutputHigh"),
            brightness: self.param("ColorizationBrightness"),
            contrast: self.param("ColorizationContrast"),
            hue: self.param("ColorizationHue"),
            saturation: self.param("ColorizationSaturation"),
            lightness: self.param("ColorizationLightness"),
            blend: self.param("ColorizationBlend"),
            colorize: self.colorize,
            variations: self.variations.clone(),
        }
    }

    /// The four light setups the light region texture blends, `0x8118e0`.
    /// `scene_fog` is the fog colour of the terrain.
    pub fn setups(&self, scene_fog: [f32; 3]) -> [LightSetupParameters; 4] {
        let own = LightRegion::of_light(self, scene_fog);
        let mut setups = [own; 4];
        for (index, region) in self.regions.iter().enumerate() {
            if !region.use_default {
                // Setup 0 as it is now: region 0 has already changed it for the others.
                setups[index] = region.over(&setups[0]);
            }
        }
        setups.map(|setup| {
            let with_multiplier = |[r, g, b]: [f32; 3], multiplier| [r, g, b, multiplier];
            LightSetupParameters {
                ambient_color: setup.ambient_color,
                specular: with_multiplier(setup.specular_color, setup.specular_multiplier),
                directional: std::array::from_fn(|light| {
                    with_multiplier(setup.diffuse_colors[light], setup.diffuse_multipliers[light])
                }),
                fog_color: setup.fog_color,
            }
        })
    }

    /// Writes over `self` what the XML node `node_id` of `record` authors: its
    /// attributes and its child elements hold the same fields.
    fn apply(&mut self, record: &CatalogRecord, node_id: u32) {
        let Some(node) = record.nodes.get(node_id as usize) else {
            return;
        };
        for (name, value) in node.attributes.iter() {
            self.apply_scalar(name, value);
            if name.eq_ignore_ascii_case("AmbientColor") {
                write_vector_text(&mut self.ambient_color, value);
            }
        }
        for (child_id, child) in children(record, node_id) {
            let name = element_name(child);
            if name == "AmbientColor" {
                write_vector(&mut self.ambient_color, child);
            } else if name == "Param" {
                if let (Some(index), Some(value)) =
                    (child.attribute("index"), child.attribute("value").and_then(number))
                {
                    self.params.insert(index.to_ascii_lowercase(), value);
                }
            } else if name == "DirectionalLight" {
                if let Some(slot) = child.attribute("index").and_then(directional_slot) {
                    self.directional[slot].apply(record, child_id);
                }
            } else if name == "LightRegions" {
                let region = child
                    .attribute("index")
                    .and_then(|index| index.trim().parse::<usize>().ok())
                    .and_then(|index| self.regions.get_mut(index));
                if let Some(region) = region {
                    region.apply(record, child_id);
                }
            } else if name == "Variations" {
                let command = child.attribute("Command").and_then(|command| {
                    VARIATION_COMMANDS.iter().position(|name| name.eq_ignore_ascii_case(command.trim()))
                });
                if let Some(command) = command {
                    self.variations.push(ColorVariation {
                        command: command as u32,
                        sensitivity: child
                            .attribute("Sensitivity")
                            .and_then(|value| value.trim().parse().ok())
                            .unwrap_or(0),
                        region: 0,
                    });
                }
            } else if let Some(value) = child.attribute("value") {
                self.apply_scalar(name, value);
            }
        }
    }

    fn apply_scalar(&mut self, name: &str, value: &str) {
        if name.eq_ignore_ascii_case("AmbientEnvironmentMultiplier") {
            write_number(&mut self.ambient_environment_multiplier, value);
        } else if name.eq_ignore_ascii_case("OperatorHDR") {
            if let Ok(operator) = value.trim().parse() {
                self.operator_hdr = operator;
            }
        } else if name.eq_ignore_ascii_case("Colorize") {
            if let Ok(flag) = value.trim().parse::<i32>() {
                self.colorize = flag != 0;
            }
        } else if name.eq_ignore_ascii_case("TimeOfDay") {
            if let Some(time) = time_of_day(value) {
                self.time_of_day = time;
            }
        }
    }

    /// `0x80fef0`: every float is interpolated on its own, a value without a
    /// middle comes from the nearer side.
    fn blend(from: &Self, to: &Self, weight: f32, scene_fog: [f32; 3]) -> Self {
        let scalar = |a: f32, b: f32| (b - a) * weight + a;
        let vector = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| scalar(a[i], b[i]));
        let names = from.params.keys().chain(to.params.keys());
        Self {
            time_of_day: from.time_of_day,
            ambient_color: vector(from.ambient_color, to.ambient_color),
            ambient_environment_multiplier: scalar(
                from.ambient_environment_multiplier,
                to.ambient_environment_multiplier,
            ),
            operator_hdr: if weight < 0.5 {
                from.operator_hdr
            } else {
                to.operator_hdr
            },
            colorize: if weight < 0.5 { from.colorize } else { to.colorize },
            variations: if weight < 0.5 { from.variations.clone() } else { to.variations.clone() },
            params: names
                .map(|name| (name.clone(), scalar(from.param(name), to.param(name))))
                .collect(),
            directional: std::array::from_fn(|slot| {
                let (a, b) = (&from.directional[slot], &to.directional[slot]);
                DirectionalLight {
                    color: vector(a.color, b.color),
                    color_multiplier: scalar(a.color_multiplier, b.color_multiplier),
                    specular_color: vector(a.specular_color, b.specular_color),
                    specular_multiplier: scalar(a.specular_multiplier, b.specular_multiplier),
                    direction: vector(a.direction, b.direction),
                }
            }),
            regions: std::array::from_fn(|index| {
                // A region with the light of the whole map takes part with those values.
                let side = |light: &Self| match light.regions[index] {
                    region if region.use_default => LightRegion::of_light(light, scene_fog),
                    region => region,
                };
                let (a, b) = (side(from), side(to));
                LightRegion {
                    use_default: false,
                    ambient_color: vector(a.ambient_color, b.ambient_color),
                    specular_color: vector(a.specular_color, b.specular_color),
                    specular_multiplier: scalar(a.specular_multiplier, b.specular_multiplier),
                    diffuse_colors: std::array::from_fn(|light| {
                        vector(a.diffuse_colors[light], b.diffuse_colors[light])
                    }),
                    diffuse_multipliers: vector(a.diffuse_multipliers, b.diffuse_multipliers),
                    fog_color: vector(a.fog_color, b.fog_color),
                }
            }),
        }
    }
}

impl LightRegion {
    /// `0x812670`: the light of the whole map as a region.
    fn of_light(light: &LightInfo, scene_fog: [f32; 3]) -> Self {
        Self {
            use_default: false,
            ambient_color: light.ambient_color,
            specular_color: light.directional[0].specular_color,
            specular_multiplier: light.directional[0].specular_multiplier,
            diffuse_colors: light.directional.map(|directional| directional.color),
            diffuse_multipliers: light.directional.map(|directional| directional.color_multiplier),
            fog_color: scene_fog,
        }
    }

    /// The region with `base` where it has no value of its own. A colour
    /// counts as missing when its first component is negative.
    fn over(&self, base: &Self) -> Self {
        let color = |own: [f32; 3], base: [f32; 3]| if own[0] < 0.0 { base } else { own };
        let scalar = |own: f32, base: f32| if own < 0.0 { base } else { own };
        Self {
            use_default: false,
            ambient_color: color(self.ambient_color, base.ambient_color),
            specular_color: color(self.specular_color, base.specular_color),
            specular_multiplier: scalar(self.specular_multiplier, base.specular_multiplier),
            diffuse_colors: std::array::from_fn(|light| {
                color(self.diffuse_colors[light], base.diffuse_colors[light])
            }),
            diffuse_multipliers: std::array::from_fn(|light| {
                scalar(self.diffuse_multipliers[light], base.diffuse_multipliers[light])
            }),
            fog_color: color(self.fog_color, base.fog_color),
        }
    }

    fn apply(&mut self, record: &CatalogRecord, node_id: u32) {
        let node = &record.nodes[node_id as usize];
        for (name, value) in node.attributes.iter() {
            self.apply_scalar(name, value);
            if let Some(vector) = self.vector_mut(name) {
                write_vector_text(vector, value);
            }
        }
        for (_, child) in children(record, node_id) {
            let name = element_name(child);
            let light = child.attribute("index").and_then(directional_slot);
            if name == "DiffuseColor" {
                if let Some(light) = light {
                    write_vector(&mut self.diffuse_colors[light], child);
                }
            } else if name == "DiffuseMultiplier" {
                if let (Some(light), Some(value)) = (light, child.attribute("value")) {
                    write_number(&mut self.diffuse_multipliers[light], value);
                }
            } else if let Some(vector) = self.vector_mut(name) {
                write_vector(vector, child);
            } else if let Some(value) = child.attribute("value") {
                self.apply_scalar(name, value);
            }
        }
    }

    fn apply_scalar(&mut self, name: &str, value: &str) {
        if name.eq_ignore_ascii_case("UseDefault") {
            if let Ok(flag) = value.trim().parse::<i32>() {
                self.use_default = flag != 0;
            }
        } else if name.eq_ignore_ascii_case("SpecularMultiplier") {
            write_number(&mut self.specular_multiplier, value);
        }
    }

    fn vector_mut(&mut self, name: &str) -> Option<&mut [f32; 3]> {
        if name.eq_ignore_ascii_case("AmbientColor") {
            Some(&mut self.ambient_color)
        } else if name.eq_ignore_ascii_case("SpecularColor") {
            Some(&mut self.specular_color)
        } else if name.eq_ignore_ascii_case("FogColor") {
            Some(&mut self.fog_color)
        } else {
            None
        }
    }
}

impl DirectionalLight {
    fn apply(&mut self, record: &CatalogRecord, node_id: u32) {
        let node = &record.nodes[node_id as usize];
        for (name, value) in node.attributes.iter() {
            if let Some(vector) = self.vector_mut(name) {
                write_vector_text(vector, value);
            } else if let Some(scalar) = self.scalar_mut(name) {
                write_number(scalar, value);
            }
        }
        for (_, child) in children(record, node_id) {
            let name = element_name(child);
            if let Some(vector) = self.vector_mut(name) {
                write_vector(vector, child);
            } else if let (Some(scalar), Some(value)) =
                (self.scalar_mut(name), child.attribute("value"))
            {
                write_number(scalar, value);
            }
        }
    }

    fn vector_mut(&mut self, name: &str) -> Option<&mut [f32; 3]> {
        if name.eq_ignore_ascii_case("Color") {
            Some(&mut self.color)
        } else if name.eq_ignore_ascii_case("SpecularColor") {
            Some(&mut self.specular_color)
        } else if name.eq_ignore_ascii_case("Direction") {
            Some(&mut self.direction)
        } else {
            None
        }
    }

    fn scalar_mut(&mut self, name: &str) -> Option<&mut f32> {
        if name.eq_ignore_ascii_case("ColorMultiplier") {
            Some(&mut self.color_multiplier)
        } else if name.eq_ignore_ascii_case("SpecColorMultiplier") {
            Some(&mut self.specular_multiplier)
        } else {
            None
        }
    }
}

fn children(
    record: &CatalogRecord,
    parent: u32,
) -> impl Iterator<Item = (u32, &CatalogNode)> + '_ {
    record
        .nodes
        .iter()
        .enumerate()
        .filter(move |(_, node)| node.parent == Some(parent))
        .map(|(id, node)| (id as u32, node))
}

fn directional_slot(index: &str) -> Option<usize> {
    DIRECTIONAL_LIGHTS
        .iter()
        .position(|light| light.eq_ignore_ascii_case(index))
}

fn element_name(node: &CatalogNode) -> &str {
    node.path.rsplit('.').next().unwrap_or_default()
}

fn number(value: &str) -> Option<f32> {
    value.trim().parse().ok().filter(|value: &f32| value.is_finite())
}

fn write_number(target: &mut f32, value: &str) {
    if let Some(value) = number(value) {
        *target = value;
    }
}

/// `value="x,y,z"`, or the X/Y/Z attributes: a component that is not written
/// keeps the inherited value.
fn write_vector(target: &mut [f32; 3], node: &CatalogNode) {
    if let Some(value) = node.attribute("value") {
        write_vector_text(target, value);
    }
    for (component, axis) in target.iter_mut().zip(["X", "Y", "Z"]) {
        if let Some(value) = node.attribute(axis) {
            write_number(component, value);
        }
    }
}

fn write_vector_text(target: &mut [f32; 3], value: &str) {
    if let Some(value) = crate::parse_float_components::<3>(value) {
        *target = value;
    }
}

/// `HH:MM:SS` in seconds.
fn time_of_day(value: &str) -> Option<i32> {
    value
        .trim()
        .split(':')
        .try_fold(0, |time, part| Some(time * 60 + part.trim().parse::<i32>().ok()?))
}

/// The light of one moment out of a `ToDInfoArray`, `0x80f950`.
fn light_at(mut elements: Vec<LightInfo>, time: i32, scene_fog: [f32; 3]) -> Option<LightInfo> {
    if elements.len() < 2 {
        return elements.pop();
    }
    // The engine's insertion pass by `TimeOfDay`: an element also moves in
    // front of its predecessor when both have the same time.
    for index in 1..elements.len() {
        let mut at = index;
        while at > 0 {
            let order = elements[at - 1].time_of_day - elements[at].time_of_day;
            if order < 0 || (order == 0 && at != index) {
                break;
            }
            elements.swap(at - 1, at);
            at -= 1;
        }
    }
    // Without an element on the wanted side both searches take the first one
    // with the smallest time.
    let first = (0..elements.len()).min_by_key(|&index| elements[index].time_of_day)?;
    // `0x80f850`: the last element before `time`.
    let from = (0..elements.len())
        .filter(|&index| elements[index].time_of_day < time)
        .max_by_key(|&index| elements[index].time_of_day)
        .unwrap_or(first);
    // `0x80f720`: the last of the nearest elements from `time` on.
    let to = (0..elements.len())
        .rev()
        .filter(|&index| elements[index].time_of_day >= time)
        .min_by_key(|&index| elements[index].time_of_day)
        .unwrap_or(first);
    // `0x80f490`.
    let mut remaining = elements[to].time_of_day - time;
    if remaining < 0 {
        remaining += TIME_PER_DAY;
    }
    let mut span = elements[to].time_of_day - elements[from].time_of_day;
    if span <= 0 {
        span += TIME_PER_DAY;
    }
    let weight = 1.0 - (remaining as f32 / span as f32).clamp(0.0, 1.0);
    Some(LightInfo::blend(&elements[from], &elements[to], weight, scene_fog))
}

impl CatalogResolver {
    /// The light `id` gives a match, or the engine's fallback light when the
    /// catalogs have no such entry. `scene_fog` is the fog colour of the terrain.
    pub(crate) fn light_info(&self, id: &str, scene_fog: [f32; 3]) -> Option<LightInfo> {
        let mut layers = self.light_layers(id);
        if layers.is_empty() {
            layers = self.light_layers(FALLBACK_LIGHT);
        }
        light_at(self.light_elements(&layers), TIME_START, scene_fog)
    }

    /// Every record that contributes to the entry `id`, the most inherited
    /// first: the parents, then the entry's own layers in load order.
    fn light_layers(&self, id: &str) -> Vec<&CatalogRecord> {
        let mut layers = Vec::new();
        let mut visited = HashSet::new();
        let mut current: Option<Arc<str>> = Some(Arc::from(id));
        while let Some(id) = current.take() {
            let Some(id) = self.canonical_catalog_id(&self.lights, &id) else {
                break;
            };
            if !visited.insert(id.clone()) {
                break;
            }
            let records = &self.lights[&id];
            layers.extend(records.iter().rev());
            current = records
                .iter()
                .rev()
                .find_map(|record| record.parent.clone())
                .filter(|parent| !parent.is_empty());
        }
        layers.reverse();
        layers
    }

    /// The `ToDInfoArray` of an entry. An element without `index` is appended,
    /// one with `index` is written over the inherited element.
    fn light_elements(&self, layers: &[&CatalogRecord]) -> Vec<LightInfo> {
        let mut default = LightInfo::default();
        for record in &self.light_structure_defaults {
            default.apply(record, 0);
        }
        let mut elements = Vec::<LightInfo>::new();
        for record in layers {
            for (node_id, node) in children(record, 0) {
                if element_name(node) != "ToDInfoArray" {
                    continue;
                }
                let index = match node.attribute("index") {
                    Some(index) => match index.trim().parse::<usize>() {
                        Ok(index) if index < 256 => index,
                        _ => continue,
                    },
                    None => elements.len(),
                };
                if elements.len() <= index {
                    elements.resize(index + 1, default.clone());
                }
                elements[index].apply(record, node_id);
            }
        }
        elements
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hots_formats::stormmap::parse_catalog;
    use hots_game_data::Blob;

    /// `core.stormmod` `LightData.xml`, shortened.
    const CORE: &str = r#"<Catalog>
        <SLightInfo>
            <AmbientColor value="0.156863,0.003922,0.003922"/>
            <Param index="HDRExposure" value="2.35"/>
            <Param index="HDRWhitePoint" value="2"/>
            <DirectionalLight index="Key" Color="1,1,1" ColorMultiplier="0.8" SpecularColor="1,1,1" SpecColorMultiplier="1.02" Direction="-0.56,0.49,-0.66"/>
            <DirectionalLight index="Fill" Color="0.992157,0.921569,0.666667" ColorMultiplier="0.7" SpecularColor="1,1,1" SpecColorMultiplier="1" Direction="0.771629,-0.243442,-0.587644"/>
            <DirectionalLight index="Back" ColorMultiplier="0.7" SpecularColor="1,1,1" SpecColorMultiplier="1" Direction="0.771629,-0.243442,-0.587644"/>
        </SLightInfo>
        <CLight default="1" id="default"><ToDInfoArray/></CLight>
        <CLight id="DefaultLight"><ToDInfoArray><AmbientColor value="0.5,0.25,0.75"/></ToDInfoArray></CLight>
    </Catalog>"#;

    const HEAVEN: &str = r#"<Catalog><CLight id="StormHeaven" parent="default">
        <ToDInfoArray index="0" OperatorHDR="4">
            <AmbientColor X="0.529412" Y="0.423529" Z="0.584314"/>
            <Param index="HDRExposure" value="1.5"/>
            <DirectionalLight index="Key" SpecColorMultiplier="1.25">
                <Color Z="0.756863"/>
                <SpecularColor X="0.956863" Y="0.956863"/>
                <Direction X="0.59098" Y="0.086004" Z="-0.802088"/>
            </DirectionalLight>
            <DirectionalLight index="Fill" ColorMultiplier="0.25"><Color Y="0.72549" Z="0.541176"/></DirectionalLight>
        </ToDInfoArray>
    </CLight></Catalog>"#;

    const FOG: [f32; 3] = [0.1, 0.2, 0.3];

    fn resolver(layers: &[&str]) -> CatalogResolver {
        let mut resolver = CatalogResolver::default();
        for layer in layers {
            resolver.push(&parse_catalog(&Blob::from_vec(layer.as_bytes().to_vec())).unwrap());
        }
        resolver
    }

    #[test]
    fn unwritten_components_and_multipliers_keep_the_structure_default() {
        let light = resolver(&[CORE, HEAVEN]).light_info("StormHeaven", FOG).unwrap();
        // Key: the values of the entry in the game's memory.
        let [key, fill, back] = light.directional;
        assert_eq!((key.color, key.color_multiplier), ([1.0, 1.0, 0.756863], 0.8));
        assert_eq!(key.specular_color, [0.956863, 0.956863, 1.0]);
        assert_eq!(key.specular_multiplier, 1.25);
        // X comes from the default Fill, which is not white.
        assert_eq!((fill.color, fill.color_multiplier), ([0.992157, 0.72549, 0.541176], 0.25));
        // Nothing writes the Back colour: the constructor's zero stays.
        assert_eq!((back.color, back.color_multiplier), ([0.0; 3], 0.7));
        assert_eq!(back.direction, [0.771629, -0.243442, -0.587644]);
        assert_eq!((light.param("HDRExposure"), light.param("HDRWhitePoint")), (1.5, 2.0));
        assert_eq!((light.operator_hdr, light.ambient_environment_multiplier), (4, 1.0));
    }

    #[test]
    fn a_later_layer_overwrites_only_what_it_writes() {
        // Battlefield of Eternity: the map changes colours of a HeroesData light.
        let map = r#"<Catalog><CLight id="StormHeaven"><ToDInfoArray index="0">
            <DirectionalLight index="Key"><Color Z="0.784314"/></DirectionalLight>
            <DirectionalLight index="Fill"><Color X="0.501961"/></DirectionalLight>
        </ToDInfoArray></CLight></Catalog>"#;
        let light = resolver(&[CORE, HEAVEN, map]).light_info("stormheaven", FOG).unwrap();
        let [key, fill, _] = light.directional;
        assert_eq!((key.color, key.color_multiplier), ([1.0, 1.0, 0.784314], 0.8));
        assert_eq!((fill.color, fill.color_multiplier), ([0.501961, 0.72549, 0.541176], 0.25));
        assert_eq!(light.param("HDRExposure"), 1.5);
        assert_eq!(light.ambient_color, [0.529412, 0.423529, 0.584314]);
    }

    #[test]
    fn a_missing_light_is_the_default_light() {
        // The element without an index is the first one of a record without a parent.
        let light = resolver(&[CORE]).light_info("NoSuchLight", FOG).unwrap();
        assert_eq!(light.ambient_color, [0.5, 0.25, 0.75]);
        assert_eq!(light.directional[0].color, [1.0; 3]);
        assert!(CatalogResolver::default().light_info("NoSuchLight", FOG).is_none());
    }

    #[test]
    fn two_elements_blend_by_the_time_of_day() {
        let two = |first: &str, second: &str| {
            let xml = format!(
                r#"<Catalog><CLight id="Two" parent="default">
                <ToDInfoArray index="0" TimeOfDay="{first}" OperatorHDR="3"><AmbientColor value="0,0,0"/></ToDInfoArray>
                <ToDInfoArray TimeOfDay="{second}" OperatorHDR="4"><AmbientColor value="1,1,1"/></ToDInfoArray>
                </CLight></Catalog>"#
            );
            let light = resolver(&[CORE, &xml]).light_info("Two", FOG).unwrap();
            (light.ambient_color[0], light.operator_hdr)
        };
        // Equal times span the whole day: 6 of 24 hours have passed.
        assert_eq!(two("00:00:00", "00:00:00"), (0.25, 3));
        assert_eq!(two("00:00:00", "08:00:00"), (0.75, 4));
        assert_eq!(two("06:00:00", "12:00:00"), (0.0, 3));
    }

    #[test]
    fn terrain_lighting_takes_the_light_its_terrain_names() {
        let terrain = r###"<Catalog>
            <CTerrain default="1"><Lighting value="##id##"/></CTerrain>
            <CTerrain id="StormHeaven"/>
        </Catalog>"###;
        let style = resolver(&[CORE, HEAVEN, terrain]).terrain_lighting_parameters("StormHeaven");
        assert_eq!(style.directional_colors[0], [1.0, 1.0, 0.756863]);
        assert_eq!(style.directional_multipliers, [0.8, 0.25, 0.7]);
        assert_eq!(style.light_setups[0].directional[0], [1.0, 1.0, 0.756863, 0.8]);
        assert_eq!(style.light_setups[0].specular, [0.956863, 0.956863, 1.0, 1.25]);
        assert_eq!(style.light_setups[0], style.light_setups[3]);
        assert_eq!(style.key_specular_color, [0.956863 * 1.25, 0.956863 * 1.25, 1.25]);
    }

    /// Battlefield of Eternity: the map's own regions of a HeroesData light.
    const ETERNITY: &str = r#"<Catalog><CLight id="StormHeaven"><ToDInfoArray index="0">
        <LightRegions index="1" UseDefault="0" SpecularMultiplier="1.5">
            <AmbientColor value="0.2,0.3,0.4"/>
            <DiffuseColor index="Key" X="1" Y="0.5" Z="0.25"/>
            <DiffuseMultiplier index="Fill" value="0.6"/>
        </LightRegions>
        <LightRegions index="2"><UseDefault value="0"/><FogColor value="0.7,0.8,0.9"/></LightRegions>
        <LightRegions index="3"><AmbientColor value="0,0,0"/></LightRegions>
    </ToDInfoArray></CLight></Catalog>"#;

    #[test]
    fn light_regions_change_only_what_they_write() {
        let light = resolver(&[CORE, HEAVEN, ETERNITY]).light_info("StormHeaven", FOG).unwrap();
        let [own, first, second, third] = light.setups(FOG);
        assert_eq!(own.directional[0], [1.0, 1.0, 0.756863, 0.8]);
        assert_eq!((own.ambient_color, own.fog_color), ([0.529412, 0.423529, 0.584314], FOG));
        assert_eq!(first.ambient_color, [0.2, 0.3, 0.4]);
        assert_eq!(first.directional[0], [1.0, 0.5, 0.25, 0.8]);
        assert_eq!(first.directional[1], [0.992157, 0.72549, 0.541176, 0.6]);
        assert_eq!(first.specular, [0.956863, 0.956863, 1.0, 1.5]);
        assert_eq!(first.fog_color, FOG);
        assert_eq!((second.fog_color, second.directional), ([0.7, 0.8, 0.9], own.directional));
        // Without UseDefault="0" a region stays off, whatever else it writes.
        assert_eq!(third, own);
    }

    #[test]
    fn region_zero_is_the_base_of_the_regions_after_it() {
        let map = r#"<Catalog><CLight id="StormHeaven"><ToDInfoArray index="0">
            <LightRegions index="0" UseDefault="0"><AmbientColor value="0.1,0.1,0.1"/></LightRegions>
            <LightRegions index="1" UseDefault="0" SpecularMultiplier="2"/>
        </ToDInfoArray></CLight></Catalog>"#;
        let light = resolver(&[CORE, HEAVEN, map]).light_info("StormHeaven", FOG).unwrap();
        let [base, first, second, _] = light.setups(FOG);
        assert_eq!(base.ambient_color, [0.1; 3]);
        assert_eq!((first.ambient_color, first.specular[3]), ([0.1; 3], 2.0));
        // A region that is off has the light of the map, not of region 0.
        assert_eq!(second.ambient_color, [0.529412, 0.423529, 0.584314]);
    }

    #[test]
    fn regions_blend_with_the_light_of_the_other_time() {
        let two = r#"<Catalog><CLight id="Two" parent="default">
            <ToDInfoArray index="0" TimeOfDay="00:00:00"><AmbientColor value="0,0,0"/></ToDInfoArray>
            <ToDInfoArray TimeOfDay="12:00:00"><AmbientColor value="1,1,1"/>
                <LightRegions index="1" UseDefault="0"><AmbientColor value="0.5,0.5,0.5"/></LightRegions>
                <LightRegions index="2" UseDefault="0"><FogColor value="0.3,0.4,0.5"/></LightRegions>
            </ToDInfoArray></CLight></Catalog>"#;
        let light = resolver(&[CORE, two]).light_info("Two", FOG).unwrap();
        // Half of the way from 0 (the light of the first time) to the region.
        assert_eq!(light.setups(FOG)[1].ambient_color, [0.25; 3]);
        for (value, middle) in light.setups(FOG)[2].fog_color.into_iter().zip([0.2, 0.3, 0.4]) {
            assert!((value - middle).abs() < 1e-6, "{value} {middle}");
        }
        assert_eq!(light.setups(FOG)[3].ambient_color, [0.5; 3]);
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
