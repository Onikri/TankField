//! The vision layers that the line of sight (`0x9ab6b0` / `0x9ac000`) reads, as the map load and the footprint
//! placements write them (Base98785, image base `0x7ff6f08f0000`; docs/handover/vision-los.md):
//!
//! - the map object `0x2f3d630`: cliff bytes `+0x10`, occlusion heights `+0x10020`, vision heights `+0x20030`, the
//!   shrub bitmap `+0x30030`;
//! - the vision object (pointer decoded as in `0x9b1dc0`): per-player reveal bitmaps `+0xd0 + p * 0x2000` and their
//!   mask `+4`, the level sets A `+0x400d0` and B `+0x500d0` (8 levels of 256 x 256 bits).
//!
//! Writers, in the order the map load runs them:
//! 1. `0x9ae420` copies the cliff bytes into `+0x10020` and `+0x20030`; `0x9b09b0` sets B level k of a cell iff
//!    `k < min((cliff + 1) >> 2, 8)` and A = !B, for the rows of the map.
//! 2. `0xb63bc0` (`0xb65008`..`0xb650bd`): every cell of the reader area (`0, 0, width, height`) with any bit of the cell
//!    attribute `Vbl` (layer 7) occludes, else with `Vsh` (layer 8) is a shrub, both through `0xb63b10` at the height
//!    `(cliff + 0x28) << 10`. `Vur` (layer 9) sets the cell in the vision object's `+0x600d0` through the reader's
//!    slot `+0x70` (`0xb66de0` → `0x9b0e00`): the mask `0x9b2530` clears from every active slot's visibility.
//! 3. The doodad footprints (`0xb65874` → `0xb66e70` → `0xa47d60`), then the units' (`0x9941c0` → `0xa47d60`).
//!
//! `0xa47d60(position, layer, r8 = OccludeHeight, r9 = boosted cliff level, owner)` reads the `Place` layer that
//! `0x98ae80` builds (`+0x2068` area, `+0x2078` cells, `+0x4090` the OR of the cells): per cell of the area, clipped to
//! the map bounds, the height is `cliff << 10` (`max` with `r9 << 12` for `BoostCliff`) plus `r8` for `BlockVision` or
//! `ShrubVision`; `BlockVision` → `0x9ae0e0` and `0x9ade40(owner)`, `BoostCliff` → `0x9ae1f0` (refused),
//! `ShrubVision` → `0x9b0780`. No rotation is applied.
//!
//! Checked against sim-host at loop 621 of `replay_eternal` (`snapshot_06`): the level sets, the occlusion heights,
//! the shrub bitmap and the reveal bitmaps (see the test in `vision.rs`' dump, `TANK_DBG_LOS_HEIGHTS`).

use std::collections::BTreeMap;

use super::{parse_fixed, scalar, unit_pool::UnitPool, vision_los::Bitmap, StartupWorld};

/// `EPath` bits of a footprint cell.
const BLOCK_VISION: u32 = 1 << 8;
const BOOST_CLIFF: u32 = 1 << 9;
const SHRUB_VISION: u32 = 1 << 11;

fn sets_entry(sets: &mut Vec<(Option<u8>, u32)>, index: Option<&str>, link: &str) -> Result<usize, String> {
    Ok(match index {
        Some(index) => {
            let index: usize = index.parse().map_err(|_| format!("footprint {link}: array index {index:?}"))?;
            if sets.len() <= index {
                sets.resize(index + 1, (None, 0));
            }
            index
        }
        None => {
            sets.push((None, 0));
            sets.len() - 1
        }
    })
}

/// The `Place` layer of a footprint as `0x98ae80` builds it.
#[derive(Clone, Debug)]
pub(super) struct PlaceLayer {
    /// `+0x2068`: `[x0, y0, x1, y1]` in cells relative to the footprint position's cell.
    pub(super) area: [i32; 4],
    /// `+0x2078`: the `Positive` flags of each cell, `(y - y0) * width + (x - x0)`.
    pub(super) cells: Vec<u32>,
    /// `+0x4090`: the OR of the cells.
    flags: u32,
    /// `+0x3088`: per cell `!Negative` (`0xffffffff` where no set applies), on the same area (`0x98ae80`, layer 1).
    pub(super) keep: Vec<u32>,
}

impl PlaceLayer {
    /// `0xa43930(position, A = +0x2068, B = +0x3078)`: the cells of the area around the position's cell, clipped to
    /// `bounds`, with the word of `B` and the word of `A`: `(cell, !Negative, Positive)`, low 16 bits.
    pub(super) fn terrain_masks(&self, position: [i32; 2], bounds: [i32; 4]) -> Vec<([i32; 2], u16, u16)> {
        let [ax0, ay0, ax1, ay1] = self.area;
        let width = ax1 - ax0;
        let (cx, cy) = (position[0] >> 12, position[1] >> 12);
        let mut out = Vec::new();
        for y in (cy + ay0).max(bounds[1])..(cy + ay1).min(bounds[3]) {
            for x in (cx + ax0).max(bounds[0])..(cx + ax1).min(bounds[2]) {
                let i = ((y - cy - ay0) * width + (x - cx - ax0)) as usize;
                out.push(([x, y], self.keep[i] as u16, self.cells[i] as u16));
            }
        }
        out
    }
}

impl StartupWorld {
    /// `0x98ae80` for the layer `Place` (EFootprintLayer 1) of a footprint, from the catalog records merged from the
    /// class default to the footprint itself: `Area` takes the nearest value; `Rows` and `Sets` are arrays whose
    /// element with `index` replaces (a set: its `Character` and each `Positive` flag) and whose element without one
    /// is appended (`Footprint2x2ContourBlockLOSBlackheartsBayCustomized22` over `Footprint2x2ContourBlockLOS` over
    /// the class default's set `x`). At most 8 characters; a repeated character takes the later flags. The first row
    /// is the top one: row `i` of `n = min(rows, height)` fills grid row `n - 1 - i`, at most `width` characters; a
    /// cell whose character is not in the sets has no flags.
    /// Refused: an area span above 0x20 or below 0 (the re-centring of `0x98ae80` is not ported) and `removed`
    /// elements.
    pub(super) fn footprint_place_layer(&self, link: &str) -> Result<PlaceLayer, String> {
        let chain = self.footprints.chain(link).map_err(|error| error.to_string())?;
        let default = format!("__default__:{}", self.footprints.class);
        let defaults: Vec<_> = self.footprints.records.get(default.as_str()).into_iter().flatten().collect();
        let is_place = |name: &str| name == "Place" || name == "1";
        let mut area: Option<&str> = None;
        let mut rows: Vec<String> = Vec::new();
        let mut sets: Vec<(Option<u8>, u32)> = Vec::new();
        let mut negatives: Vec<u32> = Vec::new();
        let place = |slot: &mut Vec<_>, index: Option<&str>, empty| -> Result<usize, String> {
            Ok(match index {
                Some(index) => {
                    let index: usize = index.parse().map_err(|_| format!("footprint {link}: array index {index:?}"))?;
                    if slot.len() <= index {
                        slot.resize(index + 1, empty);
                    }
                    index
                }
                None => {
                    slot.push(empty);
                    slot.len() - 1
                }
            })
        };
        for record in defaults.into_iter().chain(chain.iter().rev().copied()) {
            for (layer_index, layer) in record.nodes.iter().enumerate() {
                if layer.path.as_ref() != "Layers" || !layer.attribute("index").is_some_and(is_place) {
                    continue;
                }
                if let Some(value) = layer.attribute("Area") {
                    area = Some(value);
                }
                for (index, node) in record.nodes.iter().enumerate() {
                    if node.parent != Some(layer_index as u32) {
                        continue;
                    }
                    if node.attribute("removed").is_some() {
                        return Err(format!("footprint {link}: removed Place element (catalog merge not read)"));
                    }
                    match node.path.as_ref() {
                        "Layers.Area" => area = node.attribute("value").or(area),
                        "Layers.Rows" => {
                            let at = place(&mut rows, node.attribute("index"), String::new())?;
                            rows[at] = node.attribute("value").unwrap_or_default().to_owned();
                        }
                        "Layers.Sets" => {
                            let entry = sets_entry(&mut sets, node.attribute("index"), link)?;
                            if let Some(&character) = node.attribute("Character").and_then(|text| text.as_bytes().first()) {
                                sets[entry].0 = Some(character);
                            }
                            if negatives.len() < sets.len() {
                                negatives.resize(sets.len(), 0);
                            }
                            for flag in record.nodes.iter().filter(|flag| {
                                flag.parent == Some(index as u32)
                                    && matches!(flag.path.as_ref(), "Layers.Sets.Positive" | "Layers.Sets.Negative")
                            }) {
                                let field = if flag.path.as_ref() == "Layers.Sets.Positive" { "Positive" } else { "Negative" };
                                let name =
                                    flag.attribute("index").ok_or_else(|| format!("footprint {link}: {field} without index"))?;
                                let bit = super::catalog_enum_value("EPath", name)
                                    .ok_or_else(|| format!("footprint {link}: unknown EPath {name:?}"))?;
                                let word = if field == "Positive" { &mut sets[entry].1 } else { &mut negatives[entry] };
                                match flag.attribute("value") {
                                    Some("1") | None => *word |= 1 << bit,
                                    Some("0") => *word &= !(1 << bit),
                                    Some(other) => return Err(format!("footprint {link}: {field} {name} value {other:?}")),
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        // 0x98ae80: a later set with the same character replaces the earlier flags; 8 characters at most.
        negatives.resize(sets.len(), 0);
        let mut table: Vec<(u8, u32, u32)> = Vec::new();
        for ((character, positive), negative) in sets.into_iter().zip(negatives) {
            let Some(character) = character else { continue };
            match table.iter_mut().find(|(known, _, _)| *known == character) {
                Some(entry) => (entry.1, entry.2) = (positive, negative),
                None => table.push((character, positive, negative)),
            }
        }
        if table.len() > 8 {
            return Err(format!("footprint {link}: more than 8 Place characters (0x98ae80 keeps 8)"));
        }
        let sets = table;
        let area = area.ok_or_else(|| format!("footprint {link}: no Place area"))?;
        let values: Vec<i32> = area
            .split(',')
            .map(|value| value.trim().parse())
            .collect::<Result<_, _>>()
            .map_err(|_| format!("footprint {link}: invalid area {area:?}"))?;
        let [x0, y0, x1, y1] = values[..] else { return Err(format!("footprint {link}: invalid area {area:?}")) };
        let (width, height) = (x1 - x0, y1 - y0);
        if !(0..=0x20).contains(&width) || !(0..=0x20).contains(&height) {
            return Err(format!("footprint {link}: area {area:?} needs the 0x98ae80 clamp"));
        }
        let mut cells = vec![0u32; (width * height) as usize];
        let mut keep = vec![u32::MAX; (width * height) as usize];
        let count = (rows.len() as i32).min(height);
        let mut flags = 0;
        for (i, row) in rows.iter().take(count as usize).enumerate() {
            let grid_row = count - 1 - i as i32;
            for (column, character) in row.bytes().take(width as usize).enumerate() {
                let (positive, negative) =
                    sets.iter().find(|(known, _, _)| *known == character).map_or((0, 0), |(_, p, n)| (*p, *n));
                cells[(grid_row * width) as usize + column] = positive;
                keep[(grid_row * width) as usize + column] &= !negative;
                flags |= positive;
            }
        }
        Ok(PlaceLayer { area: [x0, y0, x1, y1], cells, flags, keep })
    }
}

/// The map object's and the vision object's layers (see the module documentation).
#[derive(Clone)]
pub(super) struct VisionLayers {
    bounds: [i32; 4],
    cliff: Vec<u8>,
    /// `+0x20030`.
    pub heights: Vec<u8>,
    /// `+0x10020`.
    occlusion: Vec<u8>,
    /// `+0x30030`.
    pub shrub: Box<Bitmap>,
    /// Set A, `+0x400d0`.
    pub open: Box<[Bitmap; 8]>,
    /// Set B, `+0x500d0`.
    blocked: Box<[Bitmap; 8]>,
    /// `+0xd0 + p * 0x2000`.
    reveal: Box<[Bitmap; 16]>,
    /// `+4`.
    reveal_mask: u32,
    /// `+0x600d0`, from the cell attribute `Vur`.
    pub no_can_see: Box<Bitmap>,
    /// The placed units already looked at, and those whose footprint wrote the layers.
    seen_units: std::collections::BTreeSet<u32>,
    written_units: Vec<u32>,
    /// The first unit footprint that could not be applied: the layers are unknown from then on.
    failed: Option<String>,
}

impl std::fmt::Debug for VisionLayers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VisionLayers").field("written_units", &self.written_units).finish_non_exhaustive()
    }
}

fn set_bit(bitmap: &mut Bitmap, x: i32, y: i32, on: bool) {
    let word = &mut bitmap[(y as usize) << 3 | (x as usize) >> 5];
    if on {
        *word |= 1 << (x & 31);
    } else {
        *word &= !(1 << (x & 31));
    }
}

fn bit(bitmap: &Bitmap, x: i32, y: i32) -> bool {
    bitmap[(y as usize) << 3 | (x as usize) >> 5] >> (x & 31) & 1 != 0
}

impl VisionLayers {
    /// Steps 1 to 3 of the module documentation without the units.
    pub(super) fn new(startup: &StartupWorld, bounds: [i32; 4]) -> Result<Self, String> {
        if bounds[0] != 0 || bounds[1] != 0 {
            return Err(format!("vision bounds {bounds:?}: 0xa47d60 with a non-zero origin is not ported"));
        }
        let cliffs = startup.cell_cliff_levels()?;
        // The cliff bytes are already laid out as the map object's `+0x10` (`y << 8 | x`).
        let mut cliff = vec![0u8; 0x10000];
        let count = cliffs.cells.len().min(0x10000);
        cliff[..count].copy_from_slice(&cliffs.cells[..count]);
        let mut blocked = Box::new([[0u32; 0x800]; 8]);
        let mut open = Box::new([[0u32; 0x800]; 8]);
        for y in 0..cliffs.height.min(256) {
            for x in 0..256 {
                let levels = ((u32::from(cliff[(y as usize) << 8 | x as usize]) + 1) >> 2).min(8) as usize;
                for k in 0..8 {
                    set_bit(&mut blocked[k], x, y, k < levels);
                    set_bit(&mut open[k], x, y, k >= levels);
                }
            }
        }
        let mut layers = Self {
            bounds,
            heights: cliff.clone(),
            occlusion: cliff.clone(),
            cliff,
            shrub: Box::new([0; 0x800]),
            open,
            blocked,
            reveal: Box::new([[0; 0x800]; 16]),
            reveal_mask: 0,
            no_can_see: Box::new([0; 0x800]),
            seen_units: Default::default(),
            written_units: Vec::new(),
            failed: None,
        };
        layers.cell_attributes(startup)?;
        layers.doodads(startup)?;
        Ok(layers)
    }

    /// Flat layers for tests: cliff level 0 everywhere, every level open, no shrubs, footprints or attributes.
    #[cfg(test)]
    pub(super) fn flat(bounds: [i32; 4]) -> Self {
        Self {
            bounds,
            heights: vec![0; 0x10000],
            occlusion: vec![0; 0x10000],
            cliff: vec![0; 0x10000],
            shrub: Box::new([0; 0x800]),
            open: Box::new([[u32::MAX; 0x800]; 8]),
            blocked: Box::new([[0; 0x800]; 8]),
            reveal: Box::new([[0; 0x800]; 16]),
            reveal_mask: 0,
            no_can_see: Box::new([0; 0x800]),
            seen_units: Default::default(),
            written_units: Vec::new(),
            failed: None,
        }
    }

    fn cliff_at(&self, x: i32, y: i32) -> u32 {
        let x = x.min(self.bounds[2] - self.bounds[0] - 1).max(0);
        let y = y.min(self.bounds[3] - self.bounds[1] - 1).max(0);
        u32::from(self.cliff[(y as usize) << 8 | x as usize])
    }

    fn cell_attributes(&mut self, startup: &StartupWorld) -> Result<(), String> {
        let sources = startup.navmesh_terrain_sources()?;
        let (w, h) = sources.map_size;
        let files: Vec<Option<&[u8]>> = sources.cell_attributes.iter().map(Option::as_deref).collect();
        let attributes = hots_replay_core::navmesh_build::CellAttributes::load(w, h, &files);
        // 0x2034dd0: any of the cell's 8 bits.
        let any = |layer: usize, x: i32, y: i32| (0..4).any(|id| (0..2).any(|sub| attributes.test(layer, x, y, id, sub)));
        for y in 0..h {
            for x in 0..w {
                let occlude = any(7, x, y);
                if occlude || any(8, x, y) {
                    // 0xb63b10: the cell's centre, the cliff byte clamped to the bounds, plus 0x28.
                    let height = (self.cliff_at(x, y) + 0x28) << 10;
                    if occlude {
                        self.occlude(x, y, height);
                    } else {
                        self.shrub_cell(x, y, height);
                    }
                }
                if any(9, x, y) && (0..256).contains(&x) && (0..256).contains(&y) {
                    set_bit(&mut self.no_can_see, x, y, true);
                }
            }
        }
        Ok(())
    }

    fn doodads(&mut self, startup: &StartupWorld) -> Result<(), String> {
        let sources = startup.footprints_with_flags(&["BlockVision", "BoostCliff", "ShrubVision"])?;
        for doodad in &startup.doodads {
            let Some(link) = startup.doodad_footprint_link(doodad)? else { continue };
            if !sources.contains_key(link) {
                continue;
            }
            let layer = startup.footprint_place_layer(link)?;
            let actor = &doodad.doodad_type;
            let occlude = match startup.actor_scalar(actor, "OccludeHeight")? {
                Some(value) => parse_fixed(value).ok_or_else(|| format!("invalid OccludeHeight {value:?} of {actor}"))?,
                None => 0,
            };
            // The entry of 0xb66970: the position rounded to half cells.
            let half = |value: i32| ((value as u32).wrapping_add(0x400) & 0xffff_f800) as i32;
            let position = [half(doodad.position[0]), half(doodad.position[1])];
            self.apply(&layer, position, occlude, None, &format!("doodad {actor} with {link}"))?;
        }
        Ok(())
    }

    /// The footprints of the placed units not looked at yet, in tag order. A unit that left the pathing after its
    /// footprint wrote the layers is refused: `0xa480e0` (and the footprints applied again by `0x9976a0`) are not
    /// ported.
    pub(super) fn units<'a>(
        &mut self,
        startup: &StartupWorld,
        units: &UnitPool,
        placed: impl Iterator<Item = &'a u32>,
    ) -> Result<(), String> {
        if let Some(reason) = &self.failed {
            return Err(reason.clone());
        }
        let result = self.units_inner(startup, units, placed);
        if let Err(reason) = &result {
            self.failed = Some(reason.clone());
        }
        result
    }

    /// The unit footprints of `units` are all written (read only, for a reader between vision passes): every unit
    /// not seen by [`Self::units`] has no vision footprint, and every written unit still exists.
    pub(super) fn units_current(&self, startup: &StartupWorld, units: &UnitPool) -> Result<(), String> {
        if let Some(reason) = &self.failed {
            return Err(reason.clone());
        }
        if let Some(tag) = self.written_units.iter().find(|&&tag| units.get(tag).is_none()) {
            return Err(format!("unit {tag:#x} is gone: removing its vision footprint (0xa480e0) is not ported"));
        }
        let mut sources = None;
        for (tag, unit) in units.iter() {
            if self.seen_units.contains(&tag) {
                continue;
            }
            let link = match unit.footprint.as_deref() {
                Some(link) => Some(link.to_owned()),
                None => startup
                    .unit_catalog
                    .lookup(&unit.unit_type, |record| scalar(record, "Footprint"))
                    .map_err(|error| error.to_string())?
                    .filter(|link| !link.is_empty())
                    .map(str::to_owned),
            };
            let Some(link) = link else { continue };
            if sources.is_none() {
                sources = Some(startup.footprints_with_flags(&["BlockVision", "BoostCliff", "ShrubVision"])?);
            }
            if sources.as_ref().expect("set above").contains_key(link.as_str()) {
                return Err(format!(
                    "unit {tag:#x} ({}) with vision footprint {link} came after the last vision pass",
                    unit.unit_type
                ));
            }
        }
        Ok(())
    }

    fn units_inner<'a>(
        &mut self,
        startup: &StartupWorld,
        units: &UnitPool,
        placed: impl Iterator<Item = &'a u32>,
    ) -> Result<(), String> {
        let placed: Vec<u32> = placed.copied().collect();
        if let Some(tag) = self.written_units.iter().find(|tag| !placed.contains(tag)) {
            return Err(format!("unit {tag:#x} left the pathing: removing its vision footprint (0xa480e0) is not ported"));
        }
        let sources = startup.footprints_with_flags(&["BlockVision", "BoostCliff", "ShrubVision"])?;
        for tag in placed {
            if !self.seen_units.insert(tag) {
                continue;
            }
            let Some(unit) = units.get(tag) else { continue };
            let link = match unit.footprint.as_deref() {
                Some(link) => Some(link.to_owned()),
                None => startup
                    .unit_catalog
                    .lookup(&unit.unit_type, |record| scalar(record, "Footprint"))
                    .map_err(|error| error.to_string())?
                    .filter(|link| !link.is_empty())
                    .map(str::to_owned),
            };
            let Some(link) = link.filter(|link| sources.contains_key(link.as_str())) else { continue };
            let layer = startup.footprint_place_layer(&link)?;
            // 0x9941c0: r8 = the type's OccludeHeight (record +0x150), the owner (+0x44); r9 (+0xa0) is read only by
            // BoostCliff, which apply refuses.
            let raw = startup
                .unit_catalog
                .lookup(&unit.unit_type, |record| scalar(record, "OccludeHeight"))
                .map_err(|error| error.to_string())?
                .unwrap_or("0");
            let occlude = parse_fixed(raw).ok_or_else(|| format!("invalid OccludeHeight {raw:?} of {}", unit.unit_type))?;
            if self.apply(&layer, unit.position, occlude, Some(unit.owner), &format!("unit {} with {link}", unit.unit_type))? {
                self.written_units.push(tag);
            }
        }
        Ok(())
    }

    /// `0xa47d60`. Returns whether a layer was written.
    fn apply(
        &mut self,
        layer: &PlaceLayer,
        position: [i32; 2],
        occlude: i32,
        owner: Option<u8>,
        what: &str,
    ) -> Result<bool, String> {
        let block = layer.flags & BLOCK_VISION != 0 && occlude > 0;
        let shrub = layer.flags & SHRUB_VISION != 0 && occlude > 0;
        if layer.flags & BOOST_CLIFF != 0 {
            return Err(format!("{what}: BoostCliff (0x9ae1f0, the boosted level +0xa0) is not ported"));
        }
        if !block && !shrub {
            return Ok(false);
        }
        let [ax0, ay0, ax1, ay1] = layer.area;
        let width = ax1 - ax0;
        let (cx, cy) = (position[0] >> 12, position[1] >> 12);
        let (left, bottom) = (cx + ax0, cy + ay0);
        let [bx0, by0, bx1, by1] = self.bounds;
        let mask = if block { BLOCK_VISION } else { 0 } | SHRUB_VISION;
        for y in bottom.max(by0)..(cy + ay1).min(by1) {
            for x in left.max(bx0)..(cx + ax1).min(bx1) {
                let word = layer.cells[((y - bottom) * width + (x - left)) as usize];
                if word & mask == 0 {
                    continue;
                }
                let blocks = block && word & BLOCK_VISION != 0;
                let shrubs = shrub && word & SHRUB_VISION != 0;
                let height = (self.cliff_at(x, y) << 10).wrapping_add(if blocks || shrubs { occlude as u32 } else { 0 });
                if blocks {
                    let owner = owner.ok_or_else(|| format!("{what}: BlockVision needs the owner slot of 0xb66e70"))?;
                    self.occlude(x, y, height);
                    // 0x9ade40.
                    let player = owner as usize & 0x1f;
                    if player >= 16 {
                        return Err(format!("{what}: owner {owner} outside the reveal bitmaps"));
                    }
                    self.reveal_mask |= 1 << player;
                    set_bit(&mut self.reveal[player], x, y, true);
                }
                if shrubs {
                    self.shrub_cell(x, y, height);
                }
            }
        }
        Ok(true)
    }

    /// `0x9ae0e0`.
    fn occlude(&mut self, x: i32, y: i32, height: u32) {
        let index = (y as usize) << 8 | x as usize;
        let value = height >> 10;
        self.occlusion[index] = value as u8;
        let raised = if value > u32::from(self.cliff[index]) { value + 3 } else { value };
        let levels = (raised >> 2).min(8) as usize;
        for k in 0..8 {
            set_bit(&mut self.blocked[k], x, y, k < levels);
        }
    }

    /// `0x9b0780`.
    fn shrub_cell(&mut self, x: i32, y: i32, height: u32) {
        let index = (y as usize) << 8 | x as usize;
        let value = height >> 10;
        let above = value > u32::from(self.cliff[index]);
        set_bit(&mut self.shrub, x, y, above);
        let levels = ((if above { value + 3 } else { value }) >> 2).min(8) as usize;
        for k in 0..8 {
            set_bit(&mut self.blocked[k], x, y, k < levels);
            set_bit(&mut self.open[k], x, y, k >= levels);
        }
    }

    /// `0x9b1dc0`, 4th argument: the level base of a slot, B without the reveal bitmaps of the slot's players.
    pub(super) fn slot_base(&self, players: u32) -> Box<[Bitmap; 8]> {
        let mut base = self.blocked.clone();
        let revealing = players & self.reveal_mask;
        if revealing != 0 {
            let mut merged = [0u32; 0x800];
            for player in (0..16).filter(|p| revealing >> p & 1 != 0) {
                for (m, r) in merged.iter_mut().zip(self.reveal[player].iter()) {
                    *m |= r;
                }
            }
            for level in base.iter_mut() {
                for (b, m) in level.iter_mut().zip(merged.iter()) {
                    *b &= !m;
                }
            }
        }
        base
    }

    /// `0x9b0e60` for a viewer at `position`: in a shrub when its cell is (`+0x30030`). Otherwise the point's
    /// quarter of the cell, split by its diagonals (`fy > fx`, `fx + fy < 0x1000` of the fractions), names the
    /// neighbour across the nearest edge, which must be a shrub, and the two neighbours along that edge, one of
    /// which must be a shrub (`0x641b20`; every test is false off the map).
    pub(super) fn in_shrub(&self, position: [i32; 2]) -> Result<bool, String> {
        let (x, y) = (position[0] >> 12, position[1] >> 12);
        let shrub = |cx: i32, cy: i32| (cx as u32) < 0x100 && (cy as u32) < 0x100 && bit(&self.shrub, cx, cy);
        if shrub(x, y) {
            return Ok(true);
        }
        let (fx, fy) = ((position[0] & 0xfff) as u32, (position[1] & 0xfff) as u32);
        let low = fx + fy < 0x1000;
        let (edge, a, b) = match (fy > fx, low) {
            (true, true) => ((x - 1, y), (x, y - 1), (x, y + 1)),
            (true, false) => ((x, y + 1), (x - 1, y), (x + 1, y)),
            (false, true) => ((x, y - 1), (x - 1, y), (x + 1, y)),
            (false, false) => ((x + 1, y), (x, y - 1), (x, y + 1)),
        };
        Ok(shrub(edge.0, edge.1) && (shrub(a.0, a.1) || shrub(b.0, b.1)))
    }

    /// The raw layers in the engine's layout, for comparison with a sim-host dump: A and B (`+0x400d0`, 0x20000
    /// bytes), the reveal bitmaps (`+0xd0`, 0x20000), the occlusion heights (`+0x10020`), the shrub bitmap.
    /// Whether `0x9b2530` clears the cell.
    pub(super) fn hidden(&self, x: i32, y: i32) -> bool {
        (0..256).contains(&x) && (0..256).contains(&y) && bit(&self.no_can_see, x, y)
    }

    pub(super) fn dump(&self) -> BTreeMap<&'static str, Vec<u8>> {
        let words = |maps: &[Bitmap]| maps.iter().flatten().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        let mut out = BTreeMap::new();
        let mut sets = words(&self.open[..]);
        sets.extend(words(&self.blocked[..]));
        out.insert("sets", sets);
        out.insert("reveal", words(&self.reveal[..]));
        out.insert("occlusion", self.occlusion.clone());
        out.insert("shrub", words(std::slice::from_ref(&*self.shrub)));
        out.insert("mask", self.reveal_mask.to_le_bytes().to_vec());
        out.insert("nocansee", words(std::slice::from_ref(&*self.no_can_see)));
        out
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
