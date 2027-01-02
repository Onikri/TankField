//! What the terrain mesh builder `0xb63bc0` reads from the map, in the form `hots_replay_core::navmesh_build`
//! takes it: the map and playable sizes, `t3SyncHeightMap`, the `CellAttribute_<layer>` files, the
//! `BlockPathing` seed points and the doodad footprint entries of `0xb66970`.

use super::{scalar, MapDoodad, StartupUnit, StartupWorld, StartupWorldError};
use hots_replay_core::catalog_value::parse_fixed;
use hots_game_data::{StormMapError, StormMapStorage};
use hots_replay_core::navmesh::{NavShape, ShapeSegment};
use hots_replay_core::navmesh_build::{DoodadFootprint, TerrainSources, UnitFootprint, CELL_ATTRIBUTE_LAYERS};
use std::collections::BTreeSet;
use std::io::ErrorKind;

/// The map members of the terrain builder; a missing member is `None` (the engine's loaders then keep their
/// fill: cliff level 1 for every vertex, no attribute bits).
#[derive(Clone, Debug, Default)]
pub(super) struct MapFiles {
    pub(super) height_map: Option<Vec<u8>>,
    cell_attributes: Vec<Option<Vec<u8>>>,
    sync_cliff_level: Option<Vec<u8>>,
    /// The floor of the Ground grid (`[0x34f0590]+0x40828`): 0x9a6340 raises every vertex to the MapInfo base height
    /// `>> 4` when the MapInfo flags have bit 14.
    ground_floor: Option<i16>,
}

#[cfg(test)]
mod terrain_sample_tests {
    use super::MapFiles;

    #[test]
    fn four_signed_vertex_heights_are_interpolated_without_cliff_bytes() {
        let mut raw = vec![0;64];
        raw[4..8].copy_from_slice(&102u32.to_le_bytes());
        raw[8..12].copy_from_slice(&3u32.to_le_bytes());
        raw[12..16].copy_from_slice(&2u32.to_le_bytes());
        for v in [0i16, -100, 100, 0, 100, 300] {
            raw.extend(v.to_le_bytes());
            raw.extend([2,0]);
        }
        let mut map = MapFiles { height_map: Some(raw), ..Default::default() };
        assert_eq!(map.height_at([6144,2048]), Some(1600));
        // 0x9a5320 raises each vertex, not the interpolated height: called in the engine (engine_lab.py) with the floor 50
        // it turns -100, 100, 100, 300 into 50, 100, 100, 300.
        map.ground_floor = Some(50);
        assert_eq!(map.height_at([6144,2048]), Some(2200));
        map.height_map.as_mut().unwrap().truncate(84);
        assert_eq!(map.height_at([6144,2048]), None);
    }
}

impl MapFiles {
    /// 0x7e46b0 reads the signed 1/256 height at each corner. Copy only
    /// the four needed vertices, raised to the Ground grid's floor, and interpolate in cell-local coordinates.
    pub(super) fn height_at(&self, [x, y]: [i32; 2]) -> Option<i32> {
        use hots_replay_core::offset_point::{terrain_height, TerrainHeightGrid};
        let raw = self.height_map.as_deref()?;
        let word = |at| Some(u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?));
        let width = word(8)? as usize;
        let height = word(12)? as usize;
        if !(2..=257).contains(&width) || !(2..=257).contains(&height) {
            return None;
        }
        let stride = if word(4)? > 100 { 4 } else { 2 };
        let col = (x >> 12).clamp(0, width as i32 - 2);
        let row = (y >> 12).clamp(0, height as i32 - 2);
        let base = row as usize * width + col as usize;
        let mut heights = [0; 4];
        for (v, index) in heights.iter_mut().zip([base, base + 1, base + width, base + width + 1]) {
            let at = 64 + stride * index;
            *v = i16::from_le_bytes(raw.get(at..at + 2)?.try_into().ok()?);
            if let Some(floor) = self.ground_floor {
                *v = (*v).max(floor);
            }
        }
        let grid = TerrainHeightGrid { heights: &heights, stride: 2, width: 2, height: 2 };
        terrain_height(&grid, [x - (col << 12), y - (row << 12)]).ok()
    }

    pub(super) fn read(archive: &StormMapStorage) -> Result<Self, StartupWorldError> {
        let member = |name: &str| match archive.read_member(name) {
            Ok(blob) => Ok(Some(blob.bytes().to_vec())),
            Err(StormMapError::Mpq(error)) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(StartupWorldError::from(error)),
        };
        Ok(Self {
            height_map: member("t3SyncHeightMap")?,
            sync_cliff_level: member("t3SyncCliffLevel")?,
            ground_floor: {
                let info = crate::stormmap::parse_map_details(&archive.read_member("MapInfo")?)?;
                if info.flags >> 14 & 1 != 0 {
                    let height = info.base_height.ok_or_else(|| super::data("MapInfo without a base height"))?;
                    Some((height >> 4) as i16)
                } else {
                    None
                }
            },
            cell_attributes: CELL_ATTRIBUTE_LAYERS
                .iter()
                .map(|layer| member(&format!("CellAttribute_{layer}")))
                .collect::<Result<_, _>>()?,
        })
    }
}

/// The cell cliff levels `[0x2f5d650]` that `0x9ae420` fills at the map load: bounds `(x0, y0, x1, y1)` (the map
/// size, or a 256-cell window round its centre on a larger map), then one byte per cell at `+0x10`, rows 0x100 apart.
pub(super) struct CellCliffLevels {
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) cells: Vec<u8>,
}

impl CellCliffLevels {
    /// `0xb663d0(out, x, y)`: the byte of cell `(x, y)` (each clamped to `[0, size - 1]`) shifted left by 10.
    pub(super) fn level(&self, x: i32, y: i32) -> u32 {
        let x = ((x << 12) >> 12).min(self.width - 1).max(0);
        let y = ((y << 12) >> 12).min(self.height - 1).max(0);
        u32::from(self.cells[(y * 0x100 + x) as usize]) << 10
    }
}

/// `EFootprintShapeMode` (`SFootprintShape.Mode`, record `+0x160`, copied to the shape kind by `0x98ae80`).
const SHAPE_MODES: [&str; 3] = ["Regular", "Overlay", "Persist"];
/// Doodad flag bits read by `0xb66970` (`MAP_OBJECT_FLAGS`).
const NO_DOODAD_FOOTPRINT: u32 = 1 << 8;

impl StartupWorld {
    /// The inputs of `0xb63bc0` for this map. The reader rectangles are `MapInfo`'s: `0xb66450` gives
    /// (0, 0, width, height), `0xb66470` the playable bounds.
    pub fn navmesh_terrain_sources(&self) -> Result<TerrainSources, String> {
        let [x0, y0, x1, y1] = self.map.playable_bounds;
        let cell = |value: u32| i32::try_from(value).map_err(|_| format!("map size {value} out of range"));
        Ok(TerrainSources {
            map_size: (cell(self.map.width)?, cell(self.map.height)?),
            playable: [cell(x0)?, cell(y0)?, cell(x1)?, cell(y1)?],
            height_map: self.navmesh_files.height_map.clone(),
            cell_attributes: self.navmesh_files.cell_attributes.clone(),
            seeds: self.pathing_seeds.iter().map(|[x, y]| (*x, *y)).collect(),
            doodad_footprints: self.navmesh_doodad_footprints()?,
        })
    }

    /// [`CellCliffLevels`] as `0x9ae420` reads them: after the 32-byte header of `t3SyncCliffLevel`, one u16 per cell
    /// for every row of the map (`0x26ab40` size), each stored as `(max(raw, MinimumVisionCliffLevel << 6) + 8) >> 4`
    /// (`CTerrain` link `+0xb31`, record `+0xaa1`). A map without the member takes `0x9b0130` (the corner vertex
    /// levels), which is not ported; a map larger than 256 cells or a member of another size fails closed too.
    pub(super) fn cell_cliff_levels(&self) -> Result<CellCliffLevels, String> {
        let (width, height) = (self.map.width as i32, self.map.height as i32);
        if !(1..=0x100).contains(&width) || !(1..=0x100).contains(&height) {
            return Err(format!("0x9ae420: the {width}x{height} map needs the 256-cell cliff window"));
        }
        let raw = self
            .navmesh_files
            .sync_cliff_level
            .as_deref()
            .ok_or("0x9ae420: a map without t3SyncCliffLevel needs the vertex cliff sums (0x9b0130)")?;
        let word = |at: usize| raw.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        if word(8) != Some(width as u32) || word(12) != Some(height as u32) {
            return Err("0x9ae420: t3SyncCliffLevel has another size than the map".into());
        }
        let floor = (self.minimum_vision_cliff_level()? << 6) as u16;
        let mut cells = vec![0u8; 0x100 * height as usize];
        for y in 0..height as usize {
            for x in 0..width as usize {
                let at = 32 + 2 * (y * width as usize + x);
                // A short member reads 0 (the stream's end, 0x9ae420's failed reads).
                let value = raw.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
                cells[y * 0x100 + x] = ((floor.max(value).wrapping_add(8)) >> 4) as u8;
            }
        }
        Ok(CellCliffLevels { width, height, cells })
    }

    /// `CTerrain.MinimumVisionCliffLevel` of the map's terrain. Every loaded `CTerrain` entry must agree, since the
    /// map's terrain link (`0x98a200`) is not read here.
    fn minimum_vision_cliff_level(&self) -> Result<u32, String> {
        let ids: Vec<&str> = self
            .script_catalog
            .records
            .get("terrain")
            .ok_or("no CTerrain entries are loaded")?
            .keys()
            .map(|id| id.as_ref())
            .filter(|id| !id.starts_with("__"))
            .collect();
        let mut level = None;
        for id in ids {
            let text = self.script_catalog.get("terrain", id, "MinimumVisionCliffLevel")?;
            let value: u32 = text
                .parse()
                .map_err(|_| format!("CTerrain {id:?} MinimumVisionCliffLevel {text:?} does not parse"))?;
            if level.is_some_and(|level| level != value) {
                return Err("CTerrain entries differ in MinimumVisionCliffLevel; the map's terrain link is not read".into());
            }
            level = Some(value);
        }
        level.ok_or_else(|| "no CTerrain entries are loaded".into())
    }

    /// The doodad entries of the reader list `+0x1d0`, built by `0xb66970` for each map doodad in `Objects`
    /// order: the doodad `Type` names its actor, which must be a `CActorDoodad` (the class check `0x1a`); a doodad
    /// with `NoDoodadFootprint` has none; the footprint is the doodad's `Footprint` when the footprint catalog has
    /// it, else the actor's. The entry holds the position rounded to half cells (`(p + 0x400) & !0x7ff`), the
    /// rotation `(radians * 0x145f >> 12) - actor Facing`, the actor's `OccludeHeight`, the shape (`0x98ae80`) and
    /// the doodad's `BoostexCliffLevel`, else the actor's `BoostedCliffLevel`.
    pub fn navmesh_doodad_footprints(&self) -> Result<Vec<DoodadFootprint>, String> {
        let mut out = Vec::new();
        for doodad in &self.doodads {
            if let Some(entry) = self.doodad_entry(doodad)? {
                out.push(entry);
            }
        }
        Ok(out)
    }

    /// The no-fly circles `0xb66970` appends to the list `[0x2f73360]` that the crowd pass `0xb886c0` pushes units
    /// out of: one per map doodad (unless its flag bit 11) whose `CActorDoodad` has `NoFlyZoneSoftRadius` and
    /// `NoFlyZoneHardRadius` (record `+0x410` / `+0x414`, both 0 from the constructor `0x60a910` at `0x60a9d5`)
    /// above 0. Returns how many there are.
    pub fn navmesh_no_fly_zones(&self) -> Result<usize, String> {
        let mut count = 0;
        for doodad in &self.doodads {
            if doodad.flags & (1 << 11) != 0 || self.actor_class(&doodad.doodad_type)? != "CActorDoodad" {
                continue;
            }
            let radius = |name: &str| -> Result<i32, String> {
                Ok(match self.actor_scalar(&doodad.doodad_type, name)? {
                    Some(value) => parse_fixed(value).ok_or_else(|| format!("invalid {name} {value:?}"))?,
                    None => 0,
                })
            };
            if radius("NoFlyZoneSoftRadius")? > 0 && radius("NoFlyZoneHardRadius")? > 0 {
                count += 1;
            }
        }
        Ok(count)
    }

    /// The footprint `0xb66970` gives a map doodad: none with `NoDoodadFootprint`, else the doodad's `Footprint`
    /// when the footprint catalog has it, else the actor's.
    pub(super) fn doodad_footprint_link<'s>(&'s self, doodad: &'s MapDoodad) -> Result<Option<&'s str>, String> {
        let actor = &doodad.doodad_type;
        let class = self.actor_class(actor)?;
        if class != "CActorDoodad" {
            return Err(format!("doodad actor {actor} is a {class}: the class check 0x1a of 0xb66970 is resolved only for CActorDoodad"));
        }
        if doodad.flags & NO_DOODAD_FOOTPRINT != 0 {
            return Ok(None);
        }
        Ok(Some(match doodad.footprint.as_deref().filter(|link| self.footprints.records.contains_key(*link)) {
            Some(link) => link,
            None => match self.actor_scalar(actor, "Footprint")?.filter(|link| !link.is_empty()) {
                Some(link) if self.footprints.records.contains_key(link) => link,
                Some(link) => return Err(format!("doodad actor {actor}: footprint {link} is not in the loaded catalogs")),
                None => return Ok(None),
            },
        }))
    }

    fn doodad_entry(&self, doodad: &MapDoodad) -> Result<Option<DoodadFootprint>, String> {
        let actor = &doodad.doodad_type;
        let Some(link) = self.doodad_footprint_link(doodad)? else { return Ok(None) };
        if let Some(facing) = self.actor_scalar(actor, "Facing")? {
            return Err(format!("doodad actor {actor} authors Facing {facing:?}: the CFacing conversion is not ported"));
        }
        let occlude_height = match self.actor_scalar(actor, "OccludeHeight")? {
            Some(value) => parse_fixed(value).ok_or_else(|| format!("invalid OccludeHeight {value:?} of {actor}"))?,
            None => 0,
        };
        let boosted_cliff_level = match doodad.boosted_cliff_level {
            0 => match self.actor_scalar(actor, "BoostedCliffLevel")? {
                Some(value) => value.parse().map_err(|_| format!("invalid BoostedCliffLevel {value:?} of {actor}"))?,
                None => 0,
            },
            level => level,
        };
        let [x, y, _] = doodad.position;
        let half = |value: i32| ((value as u32).wrapping_add(0x400) & 0xffff_f800) as i32;
        Ok(Some(DoodadFootprint {
            position: (half(x), half(y)),
            rotation: ((i64::from(doodad.rotation) * 0x145f) >> 12) as i32,
            occlude_height,
            boosted_cliff_level,
            shape: self.footprint_shape(link)?,
        }))
    }

    /// The footprint's shape as `0x98ae80` copies it: kind = `Mode`, the `Offsets` points (20.12 cells, at most
    /// 0x60), the `Borders` segments (from, to, word; at most 0xc0), and the radius recomputed as the ceiling of
    /// the square root of the largest `x² + y²` of the points (`0xbfc490` and the loop after it).
    /// The footprint shape a unit's searches measure (`0x995260`): the object's override, else the type's
    /// `Footprint`.
    pub(super) fn unit_footprint_shape(&self, unit_type: &str, footprint: Option<&str>) -> Result<NavShape, String> {
        let link = match footprint {
            Some(link) => link.to_owned(),
            None => self
                .unit_catalog
                .lookup(unit_type, |record| scalar(record, "Footprint"))
                .map_err(|error| error.to_string())?
                .filter(|link| !link.is_empty())
                .ok_or_else(|| format!("unit {unit_type} has the footprint flag but no Footprint"))?
                .to_owned(),
        };
        if !self.footprints.records.contains_key(link.as_str()) {
            return Err(format!("unit {unit_type} footprint {link} is not in the loaded catalogs"));
        }
        self.footprint_shape(&link)
    }

    fn footprint_shape(&self, link: &str) -> Result<NavShape, String> {
        let field = |name: &str| {
            self.footprints
                .lookup(link, |record| scalar(record, name))
                .map_err(|error| error.to_string())
        };
        let kind = match field("Shape.Mode")? {
            Some(mode) => SHAPE_MODES
                .iter()
                .position(|known| *known == mode)
                .ok_or_else(|| format!("footprint {link}: unknown Shape.Mode {mode:?}"))? as i32,
            None => 0,
        };
        let mut points = Vec::new();
        for pair in field("Shape.Offsets")?.unwrap_or("").split(';').filter(|pair| !pair.trim().is_empty()) {
            let (x, y) = pair.split_once(',').ok_or_else(|| format!("footprint {link}: invalid offset {pair:?}"))?;
            let value = |text: &str| parse_fixed(text.trim()).ok_or_else(|| format!("footprint {link}: invalid offset {pair:?}"));
            points.push((value(x)?, value(y)?));
        }
        let mut segments = Vec::new();
        for triple in field("Shape.Borders")?.unwrap_or("").split(';').filter(|triple| !triple.trim().is_empty()) {
            let values: Vec<u32> = triple
                .split(',')
                .map(|value| value.trim().parse())
                .collect::<Result<_, _>>()
                .map_err(|_| format!("footprint {link}: invalid border {triple:?}"))?;
            let [from, to, word] = values[..] else {
                return Err(format!("footprint {link}: invalid border {triple:?}"));
            };
            segments.push(ShapeSegment { from, to, word });
        }
        if points.len() > 0x60 || segments.len() > 0xc0 {
            return Err(format!("footprint {link}: shape exceeds 0x60 points or 0xc0 borders"));
        }
        let squared = points
            .iter()
            .map(|&(x, y)| (i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y)) as u64)
            .max()
            .unwrap_or(0);
        let root = squared.isqrt();
        let radius = (root + u64::from(root * root < squared)) as i32;
        Ok(NavShape { kind, radius, points, segments })
    }

    /// The footprints the map placements put into the pathing mesh B, in unit index order (the placements are
    /// allocated in `Objects` Id order): a unit whose footprint `0x991520` accepts gets the placement `0x990d50`
    /// (flag `+0x38` bit 6, position aligned to the footprint area); `0xb66660` then inserts every such footprint
    /// whose shape kind is not 2 with the code `player + 4` (`player + 0x14` for kind 1). The footprint is the
    /// object's `Footprint` override (`unit+0x200`), else the unit type's `Footprint`.
    ///
    /// Not modelled, because a placement starts without them: the unit states `0x991520` and `0x990630` test
    /// (`+0x39` bit 2 with the type's other footprint, `+0x4c`, `+0x3c`, `+0x41`, `+0x3f`, `+0xa3`, `+0x46`, `+0x3d`,
    /// life `+0x6c` against the type's `+0x14c`), so code 0x24 and code 2 do not occur here. Kind-2 footprints
    /// (static, `0xa7b4c0` from `0xb66ea0`) are returned as an error.
    pub fn navmesh_unit_footprints(&self) -> Result<Vec<UnitFootprint>, String> {
        let mut out = Vec::new();
        for unit in &self.placed_units {
            out.extend(self.navmesh_unit_footprint(unit)?);
        }
        Ok(out)
    }

    /// The footprint one map placement puts into B ([`Self::navmesh_unit_footprints`]), `None` without one.
    pub(super) fn navmesh_unit_footprint(&self, unit: &StartupUnit) -> Result<Option<UnitFootprint>, String> {
        {
            let link = match unit.footprint.as_deref() {
                Some(link) => Some(link),
                None => self
                    .unit_catalog
                    .lookup(&unit.unit_type, |record| scalar(record, "Footprint"))
                    .map_err(|error| error.to_string())?
                    .filter(|link| !link.is_empty()),
            };
            let Some(link) = link else {
                return Ok(None);
            };
            if !self.footprints.records.contains_key(link) {
                return Err(format!("unit {} footprint {link} is not in the loaded catalogs", unit.unit_type));
            }
            let shape = self.footprint_shape(link)?;
            if shape.kind == 2 {
                return Err(format!("unit {} has the static footprint {link}: 0xa7b4c0 for units is not ported", unit.unit_type));
            }
            let [x, y, _] = unit.position;
            let position = match self.footprint_size(link)? {
                Some((width, height)) if width != 0 && height != 0 => {
                    let align = |value: i32, size: i32| {
                        let half = (size & 1) << 11;
                        ((value - half + 0x800) & !0xfff) | half
                    };
                    (align(x, width), align(y, height))
                }
                _ => (x, y),
            };
            let code = unit.player.wrapping_add(if shape.kind == 1 { 0x14 } else { 4 });
            Ok(Some(UnitFootprint { shape, position, code }))
        }
    }

    fn actor_class(&self, actor: &str) -> Result<&str, String> {
        let records = self
            .script_catalog
            .records
            .get("actor")
            .and_then(|actors| actors.get(actor))
            .ok_or_else(|| format!("doodad actor {actor} is not in the loaded catalogs"))?;
        records
            .last()
            .map(|record| record.class.as_ref())
            .ok_or_else(|| format!("doodad actor {actor} has no record"))
    }

    /// A scalar of the doodad's actor, through its parents and the `CActorDoodad` class default.
    pub(super) fn actor_scalar(&self, actor: &str, name: &str) -> Result<Option<&str>, String> {
        let actors = self.script_catalog.records.get("actor").ok_or("no actor catalog is loaded")?;
        let mut id = actor;
        let mut seen = BTreeSet::new();
        while seen.insert(id) {
            let records = actors.get(id).ok_or_else(|| format!("actor {id} (of doodad {actor}) is not loaded"))?;
            if let Some(value) = records.iter().rev().find_map(|record| scalar(record, name)) {
                return Ok(Some(value));
            }
            match records.iter().rev().find_map(|record| record.parent.as_deref()).filter(|parent| !parent.is_empty()) {
                Some(parent) => id = parent,
                None if id != "__default__:CActorDoodad" && actors.contains_key("__default__:CActorDoodad") => {
                    id = "__default__:CActorDoodad"
                }
                None => return Ok(None),
            }
        }
        Err(format!("actor parent cycle at {id}"))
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
