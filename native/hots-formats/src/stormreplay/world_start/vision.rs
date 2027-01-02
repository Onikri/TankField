//! Per-slot 256x256 vision grid (`+0x200d0` of the Base98785 vision object `[0x35c7980]`).
//!
//! Mirrors Base98785 (image base `0x7ff6f08f0000`):
//! - Initialization / bounds clamping (`0x9ae420`): playable grid bounds clamped/centered to 256x256.
//! - Slot mapping & zeroing (`0x9b1dc0`): groups players sharing identical incoming `kind 1` vision
//!   alliance masks (`0x35a1ee0`) into shared 256x256 bitmaps, zeroing active slots each pass.
//! - Unit sight update (`0x99a190`, called at the end of `0x999550` and at startup `0x986d57`):
//!   evaluates effective sight radius (`0x99ecf0`), owner + `ShareSight` casters (`0x99eb60` ->
//!   `0xc177d0` case `0x19`), unobstructed cell circles (`0x9b1260` -> `0x9aec80`), and tracks
//!   unmodeled `UseLineOfSight` (`0x9b1160` -> `0x9ab6b0` / `0x9ac000`) uncertainty boxes.
//! - Map revealers (`0xaedb50` -> `0xaed960`): fills enabled revealer rectangles (`0x9b1320`) or
//!   non-rect cell regions, tracking detector/cliff-check (`+0x5a & 8`) revealers as uncertain.
//! - Queries: single-cell visibility (`0x9b1cb0`) and square visibility (`0x9b1770`), failing closed
//!   if a queried unlit cell overlaps an unmodeled LOS source or a lit cell overlaps an active
//!   `EPath::NoCanSee` blocker (`0x9b2530`).

use std::collections::{BTreeMap, HashMap};

use super::{
    catalog_enum_name, parse_fixed, region::Region, scalar, unit_pool::UnitPool, StartupWorld,
};

const GRID_DIM: usize = 256;
const SLOT_WORDS: usize = GRID_DIM * (GRID_DIM / 32); // 2048 u32 words per slot
const PLAYER_COUNT: usize = 16;
const MAX_SIGHT: i32 = 0x20000; // 32.0 in 20.12 fixed point
const CELL_CENTER_OFFSET: i32 = 2048; // 0.5 cell in 20.12 fixed point

/// Per-slot 256x256 visibility grid matching Base98785 `[0x35c7980]`.
#[derive(Clone, Debug)]
pub(super) struct VisionGrid {
    map_bounds: [i32; 4],
    slots: [[u32; SLOT_WORDS]; PLAYER_COUNT],
    player_slot: [u8; PLAYER_COUNT],
    active_slots: u32,
    los_uncertain: Vec<(u32, [i32; 4], String)>,
    no_can_see_uncertain: Vec<[i32; 4]>,
    no_can_see_global_reason: Option<String>,
    /// The vision layers (`vision_layers.rs`), built on the first `UseLineOfSight` unit; the placed units of the
    /// current pass and whether their footprints were looked at.
    layers: Option<Result<Box<super::vision_layers::VisionLayers>, String>>,
    placed: Vec<u32>,
    layers_synced: bool,
    los_reason: Option<String>,
}

impl VisionGrid {
    /// Initializes an empty vision grid sized to `startup.map` (`0x9ae420`).
    pub(super) fn new(startup: &StartupWorld) -> Self {
        Self {
            map_bounds: compute_map_bounds(startup.map.width as i32, startup.map.height as i32),
            slots: [[0; SLOT_WORDS]; PLAYER_COUNT],
            player_slot: std::array::from_fn(|p| p as u8),
            active_slots: 0,
            los_uncertain: Vec::new(),
            no_can_see_uncertain: Vec::new(),
            no_can_see_global_reason: None,
            layers: None,
            placed: Vec::new(),
            layers_synced: false,
            los_reason: None,
        }
    }

    /// Rebuilds the vision grid for the current world tick (`0x9b1dc0` + `0x99a190` + `0xaedb50`).
    pub(super) fn update<'a>(
        &mut self,
        startup: &StartupWorld,
        units: &UnitPool,
        alliances: &BTreeMap<(u32, u32, u32), bool>,
        revealers: impl Iterator<Item = (u8, &'a Region, Option<([i32; 2], i32)>, bool, bool)>,
        placed: impl Iterator<Item = u32>,
    ) -> Result<(), String> {
        self.placed = placed.collect();
        self.layers_synced = false;
        if self.layers.is_none() {
            self.layers = Some(super::vision_layers::VisionLayers::new(startup, self.map_bounds).map(Box::new));
            if let Ok(path) = std::env::var("TANK_DBG_LOS_HEIGHTS") {
                std::env::set_var("TANK_DBG_LOS_HEIGHTS_PENDING", path);
            }
        }
        let write_slots = self.reset_and_map_slots(startup, alliances);
        let sight_range_dead = cgame_sight_range_dead(startup)?;
        let sight_bonus_key = catalog_enum_name("EGameTimeEvent", 0);

        let no_can_see = collect_no_can_see_footprints(startup)?;
        if !no_can_see.is_empty() {
            for super::MapDoodad { doodad_type: doodad, position: pos, .. } in &startup.doodads {
                if let Some((footprint, reach)) =
                    doodad_no_can_see_footprint(startup, doodad, &no_can_see)?
                {
                    let cx = pos[0] >> 12;
                    let cy = pos[1] >> 12;
                    self.no_can_see_uncertain.push([
                        cx - reach,
                        cy - reach,
                        cx + reach + 1,
                        cy + reach + 1,
                    ]);
                    let _ = footprint;
                }
            }
        }

        let mut unit_specs: HashMap<&str, (i32, bool, Option<[i32; 4]>)> = HashMap::new();
        for tag in units.tags_in_list_order() {
            let Some(unit) = units.get(tag) else {
                continue;
            };
            // `0x99a190` line 83: skip hidden/transported/unlinked units (`grid_flags & 8`).
            if unit.grid_flags() & 8 != 0 {
                continue;
            }
            let (base_sight, use_los, no_can_see_rel) = match unit_specs.get(unit.unit_type.as_str())
            {
                Some(spec) => *spec,
                None => {
                    let base = unit_base_sight(startup, &unit.unit_type, sight_bonus_key)?;
                    let los = startup.unit_flag(&unit.unit_type, "UseLineOfSight")?;
                    let ncs = unit_no_can_see_bounds(startup, &unit.unit_type, &no_can_see)?;
                    unit_specs.insert(unit.unit_type.as_str(), (base, los, ncs));
                    (base, los, ncs)
                }
            };
            if let Some([rx0, ry0, rx1, ry1]) = no_can_see_rel {
                let cx = unit.position[0] >> 12;
                let cy = unit.position[1] >> 12;
                self.no_can_see_uncertain
                    .push([cx + rx0, cy + ry0, cx + rx1 + 1, cy + ry1 + 1]);
            }

            let mut sight = base_sight.clamp(0, MAX_SIGHT);
            if !unit.is_alive() {
                sight = sight.min(sight_range_dead);
            }
            if sight <= 0 {
                continue;
            }

            let mut players_mask = if (unit.owner as usize) < PLAYER_COUNT {
                1u32 << unit.owner
            } else {
                0
            };
            // `0x99eb60` -> `0xc177d0` case `0x19`: active `ShareSight` buff stacks.
            for stack in unit.buffs.values().flatten() {
                if stack.state == 0 && stack.shares_sight && (stack.caster_player as usize) < PLAYER_COUNT
                {
                    players_mask |= 1u32 << stack.caster_player;
                }
            }
            if players_mask == 0 {
                continue;
            }

            let mut target_slots = 0u32;
            for (player, &slots) in write_slots.iter().enumerate() {
                if (players_mask >> player) & 1 != 0 {
                    target_slots |= slots;
                }
            }
            if target_slots == 0 {
                continue;
            }

            // `0x99a190`: the line of sight unless the behavior state 67 `SuppressUnitUseLineOfSight` (`+0x150 & 0x10`).
            let use_los = use_los
                && !unit.buffs.values().flatten().any(|stack| {
                    stack.state == 0 && stack.flags.get("SuppressUnitUseLineOfSight") == Some(&true)
                });
            if use_los {
                match self.line_of_sight(startup, units, unit, sight, target_slots) {
                    Ok(()) => continue,
                    // Kept as an uncertain box below: only a reader of those cells fails.
                    Err(reason) => self.los_reason = Some(format!("{} at {:?}: {reason}", unit.unit_type, [unit.position[0] >> 12, unit.position[1] >> 12])),
                }
            }
            if !use_los {
                self.circle_fill(target_slots, unit.position, sight);
            } else {
                // `0x9b1160` (`0x9ab6b0` / `0x9ac000`): line-of-sight clamped to radius 31 cells.
                let r_cells = (sight >> 12).min(31);
                let cx = unit.position[0] >> 12;
                let cy = unit.position[1] >> 12;
                let bx0 = self.map_bounds[0].max(0);
                let by0 = self.map_bounds[1].max(0);
                let bx1 = self.map_bounds[2].min(GRID_DIM as i32);
                let by1 = self.map_bounds[3].min(GRID_DIM as i32);
                let box_cells = [
                    (cx - r_cells).max(bx0),
                    (cy - r_cells).max(by0),
                    (cx + r_cells + 1).min(bx1),
                    (cy + r_cells + 1).min(by1),
                ];
                if box_cells[0] < box_cells[2] && box_cells[1] < box_cells[3] {
                    let reason = self.los_reason.take().unwrap_or_else(|| "line of sight".into());
                    self.los_uncertain.push((target_slots, box_cells, reason));
                }
            }
        }

        // Map revealers (`0xaedb50` -> `0xaed960`).
        for (player, area, circle, enabled, check_cliff) in revealers {
            if !enabled || (player as usize) >= PLAYER_COUNT {
                continue;
            }
            let target_slots = write_slots[player as usize];
            if target_slots == 0 {
                continue;
            }
            // 0xaed960: a record without polygon and region is the 0x9b1260 circle of its place.
            if let Some((center, radius)) = circle {
                self.circle_fill(target_slots, center, radius);
                continue;
            }
            let [bx0, by0, bx1, by1] = area.bounds()?;
            let cell_bounds = [
                (bx0 >> 12).max(self.map_bounds[0]).max(0),
                (by0 >> 12).max(self.map_bounds[1]).max(0),
                (bx1 >> 12).min(self.map_bounds[2]).min(GRID_DIM as i32),
                (by1 >> 12).min(self.map_bounds[3]).min(GRID_DIM as i32),
            ];
            if check_cliff {
                if cell_bounds[0] < cell_bounds[2] && cell_bounds[1] < cell_bounds[3] {
                    self.los_uncertain.push((target_slots, cell_bounds, "cliff-checked revealer".into()));
                }
                continue;
            }
            match area.fog_rectangles() {
                Ok(rects) => {
                    for [x0, y0, x1, y1] in rects {
                        // 0x9b1320: whole cells, which `fog_rectangles` gives.
                        let min_x = x0.max(self.map_bounds[0]).max(0);
                        let min_y = y0.max(self.map_bounds[1]).max(0);
                        let max_x = x1.min(self.map_bounds[2]).min(GRID_DIM as i32);
                        let max_y = y1.min(self.map_bounds[3]).min(GRID_DIM as i32);
                        self.rect_fill(target_slots, [min_x, min_y, max_x, max_y]);
                    }
                }
                Err(_) => {
                    for y in cell_bounds[1]..cell_bounds[3] {
                        let cy = (y << 12) + CELL_CENTER_OFFSET;
                        for x in cell_bounds[0]..cell_bounds[2] {
                            let cx = (x << 12) + CELL_CENTER_OFFSET;
                            if area.contains([cx, cy])? {
                                self.set_cell_slots(target_slots, x as usize, y as usize);
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// `0x9b1160` → `0x9ab6b0` / `0x9ac000` for one unit, on the vision layers of `vision_layers.rs`: the level
    /// base of the owner's slot (`0x9b1dc0`), set A, the shrub bitmap when `0x9b0e60` puts the viewer in a shrub.
    fn line_of_sight(
        &mut self,
        startup: &StartupWorld,
        units: &UnitPool,
        unit: &super::unit_pool::Unit,
        sight: i32,
        slots: u32,
    ) -> Result<(), String> {
        let radius = ((sight >> 12).min(31)) as u32;
        let [cx, cy] = [unit.position[0] >> 12, unit.position[1] >> 12];
        let [bx0, by0, bx1, by1] = self.map_bounds;
        // 0x9ab6b0: a viewer outside the bounds sees nothing.
        if cx < 0 || cx >= bx1 - bx0 || cy < 0 || cy >= by1 - by0 {
            return Ok(());
        }
        let layers = match self.layers.as_mut().expect("built by update") {
            Ok(layers) => layers,
            Err(reason) => return Err(reason.clone()),
        };
        if !self.layers_synced {
            layers.units(startup, units, self.placed.iter())?;
            self.layers_synced = true;
            if let Ok(path) = std::env::var("TANK_DBG_LOS_HEIGHTS_PENDING") {
                std::env::remove_var("TANK_DBG_LOS_HEIGHTS_PENDING");
                let _ = std::fs::write(&path, &layers.heights);
                for (name, bytes) in layers.dump() {
                    let _ = std::fs::write(format!("{path}.{name}"), bytes);
                }
            }
        }
        let Some(Ok(layers)) = self.layers.as_ref() else { unreachable!("checked above") };
        // 0x99a190: the level base of the owner's slot (0x9afe70), from 0x9b1dc0.
        let owner_slot = self.player_slot[unit.owner as usize & 15];
        let slot_players = (0..PLAYER_COUNT)
            .filter(|&p| self.player_slot[p] == owner_slot)
            .fold(0u32, |mask, p| mask | 1 << p);
        let base = layers.slot_base(slot_players);
        let in_shrub = layers.in_shrub(unit.position)?;
        let height = vision_height(startup, &unit.unit_type)?;
        let ground = layers.heights[(cy as usize) << 8 | cx as usize];
        let level = ground.wrapping_add((((height as i64 * 4) >> 12) as u8).wrapping_add(2)) >> 2;
        let viewer = super::vision_los::Viewer {
            cell: [cx, cy],
            radius,
            level,
            blockers: &base,
            open: &layers.open,
            shrub: in_shrub.then_some(&*layers.shrub),
        };
        let (x0, first, rows) = super::vision_los::visible_rows(&viewer)?;
        for slot in 0..PLAYER_COUNT {
            if slots >> slot & 1 != 0 {
                super::vision_los::write_rows(&mut self.slots[slot], radius, x0, first, &rows)?;
                self.active_slots |= 1 << slot;
            }
        }
        Ok(())
    }

    /// `0x9b1dc0`: computes canonical vision slots from incoming `kind 1` alliances and clears active grids.
    fn reset_and_map_slots(
        &mut self,
        startup: &StartupWorld,
        alliances: &BTreeMap<(u32, u32, u32), bool>,
    ) -> [u32; PLAYER_COUNT] {
        // Clear any slots written in the previous pass (preserve_mask = 0).
        for slot in 0..PLAYER_COUNT {
            if (self.active_slots >> slot) & 1 != 0 {
                self.slots[slot].fill(0);
            }
        }
        self.active_slots = 0;
        self.los_uncertain.clear();
        self.no_can_see_uncertain.clear();
        self.no_can_see_global_reason = None;

        let mut fwd = [0u32; PLAYER_COUNT];
        for p in 0..PLAYER_COUNT {
            let start = startup.alliance_start[1][p];
            fwd[p] = alliances
                .range((p as u32, 1, 0)..=(p as u32, 1, 15))
                .fold(start, |mask, (&(_, _, target), &enabled)| {
                    if enabled {
                        mask | (1 << target)
                    } else {
                        mask & !(1 << target)
                    }
                });
        }

        // Reverse `kind 1` vision sharing mask (`0x35a1ee0[p]`).
        let mut rev = [0u32; PLAYER_COUNT];
        for p in 0..PLAYER_COUNT {
            let mut r = 0u32;
            for q in 0..PLAYER_COUNT {
                if (fwd[q] >> p) & 1 != 0 {
                    r |= 1 << q;
                }
            }
            rev[p] = r;
        }

        let mut slot_mask = 0u32;
        for p in 0..PLAYER_COUNT {
            let canonical = (0..=p).find(|&q| rev[q] == rev[p]).unwrap_or(p);
            self.player_slot[p] = canonical as u8;
            slot_mask |= 1 << canonical;
        }

        let mut write_slots = [0u32; PLAYER_COUNT];
        for p in 0..PLAYER_COUNT {
            write_slots[p] = fwd[p] & slot_mask;
        }
        write_slots
    }

    fn set_cell_slots(&mut self, slots: u32, x: usize, y: usize) {
        if x >= GRID_DIM || y >= GRID_DIM {
            return;
        }
        let word_idx = (x >> 5) + (y << 3);
        let bit = 1u32 << (x & 31);
        let mut remaining = slots;
        while remaining != 0 {
            let slot = remaining.trailing_zeros() as usize;
            remaining &= remaining - 1;
            self.slots[slot][word_idx] |= bit;
        }
        self.active_slots |= slots;
    }

    /// `0x9aec80`: fills cells inside `[map_bounds]` whose centers are within `radius` (20.12) of `pos`.
    fn circle_fill(&mut self, slots: u32, pos: [i32; 2], radius: i32) {
        let r_sq = ((i64::from(radius) * i64::from(radius)) >> 12) as i32;
        let r_cells = (radius.min(MAX_SIGHT)) >> 12;
        let cx = pos[0] >> 12;
        let cy = pos[1] >> 12;
        let min_x = (cx - r_cells).max(self.map_bounds[0]).max(0);
        let max_x = (cx + 1 + r_cells)
            .min(self.map_bounds[2])
            .min(GRID_DIM as i32);
        let min_y = (cy - r_cells).max(self.map_bounds[1]).max(0);
        let max_y = (cy + 1 + r_cells)
            .min(self.map_bounds[3])
            .min(GRID_DIM as i32);
        for y in min_y..max_y {
            let dy = (y << 12) + CELL_CENTER_OFFSET - pos[1];
            let dy_sq = ((i64::from(dy) * i64::from(dy)) >> 12) as i32;
            for x in min_x..max_x {
                let dx = (x << 12) + CELL_CENTER_OFFSET - pos[0];
                let dx_sq = ((i64::from(dx) * i64::from(dx)) >> 12) as i32;
                if dx_sq + dy_sq - r_sq <= 0 {
                    self.set_cell_slots(slots, x as usize, y as usize);
                }
            }
        }
    }

    /// `0x9b1320`: fills half-open cell rectangle `[min_x..max_x, min_y..max_y)`.
    fn rect_fill(&mut self, slots: u32, rect: [i32; 4]) {
        let [min_x, min_y, max_x, max_y] = rect;
        if min_x >= max_x || min_y >= max_y {
            return;
        }
        let start_word = (min_x as usize) >> 5;
        let end_word = ((max_x as usize) - 1) >> 5;
        let mut remaining = slots;
        while remaining != 0 {
            let slot = remaining.trailing_zeros() as usize;
            remaining &= remaining - 1;
            for y in (min_y as usize)..(max_y as usize) {
                let row_base = y << 3;
                for word in start_word..=end_word {
                    let lo = if word == start_word {
                        (min_x as usize) & 31
                    } else {
                        0
                    };
                    let hi = if word == end_word {
                        ((max_x as usize) - 1) & 31
                    } else {
                        31
                    };
                    let mask = (((1u64 << (hi - lo + 1)) - 1) as u32) << lo;
                    self.slots[slot][row_base + word] |= mask;
                }
            }
        }
        self.active_slots |= slots;
    }

    /// Test grids: flat vision layers instead of the map's.
    #[cfg(test)]
    pub(super) fn with_flat_layers(mut self) -> Self {
        self.layers = Some(Ok(Box::new(super::vision_layers::VisionLayers::flat(self.map_bounds))));
        self
    }

    /// `0x9b0e60` on the shrub map `[0x2f3d630] + 0x30030` at `point`, as `CValidatorLocationShrub` reads it.
    pub(super) fn shrub_at(&self, startup: &StartupWorld, units: &UnitPool, point: [i32; 2]) -> Result<bool, String> {
        let layers = match &self.layers {
            Some(Ok(layers)) => layers,
            Some(Err(reason)) => return Err(format!("0x9b0e60 needs the vision layers: {reason}")),
            None => return Err("0x9b0e60: the vision layers are not built".into()),
        };
        layers.units_current(startup, units)?;
        layers.in_shrub(point)
    }

    /// `0x9b1cb0`: returns whether cell `(x, y)` is currently visible to `player`.
    pub(super) fn cell_visible(&self, player: u32, x: i32, y: i32) -> Result<bool, String> {
        if player as usize >= PLAYER_COUNT || x < 0 || y < 0 || x >= 256 || y >= 256 {
            return Ok(false);
        }
        let slot = self.player_slot[player as usize] as usize;
        let word_idx = ((x as usize) >> 5) + ((y as usize) << 3);
        let lit = (self.slots[slot][word_idx] >> ((x as usize) & 31)) & 1 != 0;
        if lit {
            // 0x9b2530 clears the cells of +0x600d0 (cell attribute Vur) from every active slot.
            match &self.layers {
                Some(Ok(layers)) if layers.hidden(x, y) => return Ok(false),
                Some(Ok(_)) => {}
                Some(Err(reason)) => return Err(format!("0x9b2530 needs the vision layers: {reason}")),
                None => return Err("0x9b2530: the vision layers are not built".into()),
            }
            if let Some(reason) = &self.no_can_see_global_reason {
                return Err(reason.clone());
            }
            if self
                .no_can_see_uncertain
                .iter()
                .any(|&[x0, y0, x1, y1]| x >= x0 && x < x1 && y >= y0 && y < y1)
            {
                return Err(format!(
                    "0x9b2530 EPath::NoCanSee blocker overlaps visible cell [{x}, {y}] for player {player}"
                ));
            }
            return Ok(true);
        }
        if let Some((_, _, reason)) = self.los_uncertain.iter().find(|&&(mask, [x0, y0, x1, y1], _)| {
            ((mask >> slot) & 1 != 0) && x >= x0 && x < x1 && y >= y0 && y < y1
        }) {
            return Err(format!(
                "0x9b1160 / 0x9ab6b0 / 0x9ac000 UseLineOfSight vision for player {player} is indeterminate at cell [{x}, {y}] ({reason})"
            ));
        }
        Ok(false)
    }

    /// `0x9b1770`: returns whether any cell in `[min_x..max_x, min_y..max_y)` clamped to `0..=255`
    /// is visible to `player`.
    pub(super) fn rect_visible(&self, rect: [i32; 4], player: u32) -> Result<bool, String> {
        if player as usize >= PLAYER_COUNT {
            return Ok(false);
        }
        let slot = self.player_slot[player as usize] as usize;
        let min_x = rect[0].clamp(0, 255);
        let min_y = rect[1].clamp(0, 255);
        let max_x = rect[2].clamp(0, 255);
        let max_y = rect[3].clamp(0, 255);
        if min_x >= max_x || min_y >= max_y {
            return Ok(false);
        }
        let mut uncertain = None;
        for y in min_y..max_y {
            for x in min_x..max_x {
                match self.cell_visible(player, x, y) {
                    Ok(true) => return Ok(true),
                    Ok(false) => {}
                    Err(reason) => uncertain = uncertain.or(Some(reason)),
                }
            }
        }
        if let Some(reason) = uncertain {
            return Err(format!(
                "0x9b1160 / 0x9b2530 vision for player {player} in slot {slot} is indeterminate over cells [{min_x}..{max_x}, {min_y}..{max_y}] (first: {reason})"
            ));
        }
        Ok(false)
    }
}

/// `CUnit.VisionHeight` (type record `+0xc4`, CFixed, schema default 0), read by `0x99a190` at `0x99a526`.
fn vision_height(startup: &StartupWorld, unit_type: &str) -> Result<i32, String> {
    let raw = startup
        .unit_catalog
        .lookup(unit_type, |record| scalar(record, "VisionHeight"))
        .map_err(|error| error.to_string())?
        .unwrap_or("0");
    parse_fixed(raw).ok_or_else(|| format!("invalid CUnit.VisionHeight {raw:?} for {unit_type:?}"))
}

fn compute_map_bounds(width: i32, height: i32) -> [i32; 4] {
    let bx0 = if width > 256 { width / 2 - 128 } else { 0 };
    let bx1 = if width > 256 { width / 2 + 128 } else { width };
    let by0 = if height > 256 { height / 2 - 128 } else { 0 };
    let by1 = if height > 256 { height / 2 + 128 } else { height };
    [bx0, by0, bx1, by1]
}

fn cgame_sight_range_dead(startup: &StartupWorld) -> Result<i32, String> {
    let from_catalog = startup
        .script_catalog
        .records
        .get("game")
        .and_then(|records| records.keys().next().map(AsRef::as_ref))
        .and_then(|id| {
            startup
                .script_catalog
                .get("CGame", id, "UnitSightRangeDead")
                .ok()
        });
    let raw = match from_catalog {
        Some(value) if !value.is_empty() => value,
        _ => startup
            .script_catalog
            .constructor_default("CGame", "UnitSightRangeDead")
            .unwrap_or("0"),
    };
    parse_fixed(raw).ok_or_else(|| format!("invalid CGame.UnitSightRangeDead value {raw:?}"))
}

fn unit_base_sight(
    startup: &StartupWorld,
    unit_type: &str,
    sight_bonus_key: Option<&'static str>,
) -> Result<i32, String> {
    let sight_raw = startup
        .unit_catalog
        .lookup(unit_type, |record| scalar(record, "Sight"))
        .map_err(|error| error.to_string())?
        .unwrap_or("0");
    let sight = parse_fixed(sight_raw)
        .ok_or_else(|| format!("invalid CUnit.Sight {sight_raw:?} for {unit_type:?}"))?;

    let bonus_raw = startup
        .unit_catalog
        .lookup(unit_type, |record| {
            record
                .nodes
                .iter()
                .rev()
                .find(|node| {
                    node.path.as_ref() == "SightBonus"
                        && node.attribute("index").is_some_and(|idx| {
                            idx == "0" || sight_bonus_key == Some(idx)
                        })
                })
                .and_then(|node| node.attribute("value"))
                .or_else(|| scalar(record, "SightBonus[0]"))
        })
        .map_err(|error| error.to_string())?
        .unwrap_or("0");
    let bonus = parse_fixed(bonus_raw)
        .ok_or_else(|| format!("invalid CUnit.SightBonus[0] {bonus_raw:?} for {unit_type:?}"))?;
    Ok(sight + bonus)
}

fn collect_no_can_see_footprints(startup: &StartupWorld) -> Result<BTreeMap<String, i32>, String> {
    let default = format!("__default__:{}", startup.footprints.class);
    let has_flag = |records: &[&super::CatalogRecord]| {
        records
            .iter()
            .flat_map(|record| record.nodes.iter())
            .any(|node| {
                node.attribute("index")
                    .is_some_and(|index| index.eq_ignore_ascii_case("NoCanSee"))
                    && node.attribute("value") != Some("0")
            })
    };
    let default_records: Vec<&super::CatalogRecord> = startup
        .footprints
        .records
        .get(default.as_str())
        .into_iter()
        .flatten()
        .collect();
    let all = has_flag(&default_records);
    let mut result = BTreeMap::new();
    for id in startup.footprints.records.keys() {
        if id.as_ref() == default {
            continue;
        }
        let chain = startup
            .footprints
            .chain(id)
            .map_err(|error| error.to_string())?;
        if !all && !has_flag(&chain) {
            continue;
        }
        let mut reach = 1i32;
        for (key, value) in chain
            .iter()
            .copied()
            .chain(default_records.iter().copied())
            .flat_map(|record| record.fields.iter())
        {
            if key
                .strip_prefix("Layers.")
                .is_some_and(|rest| rest.ends_with(".Area"))
            {
                for part in value.split(',') {
                    let part: i32 = part
                        .trim()
                        .parse()
                        .map_err(|_| format!("invalid footprint area {id}: {value:?}"))?;
                    reach = reach.max(part.abs());
                }
            }
        }
        result.insert(id.to_string(), reach);
    }
    Ok(result)
}

fn doodad_no_can_see_footprint<'a>(
    startup: &StartupWorld,
    doodad: &str,
    no_can_see: &'a BTreeMap<String, i32>,
) -> Result<Option<(&'a str, i32)>, String> {
    let Some(actors) = startup.script_catalog.records.get("actor") else {
        return Ok(None);
    };
    let Some(records) = actors.get(doodad) else {
        return Ok(None);
    };
    for record in records.iter().rev() {
        if let Some(link) = scalar(record, "Footprint") {
            if let Some(&reach) = no_can_see.get(link) {
                return Ok(Some((no_can_see.get_key_value(link).unwrap().0.as_str(), reach)));
            }
        }
    }
    Ok(None)
}

fn unit_no_can_see_bounds(
    startup: &StartupWorld,
    unit_type: &str,
    no_can_see: &BTreeMap<String, i32>,
) -> Result<Option<[i32; 4]>, String> {
    if no_can_see.is_empty() {
        return Ok(None);
    }
    let Some(link) = startup
        .unit_catalog
        .lookup(unit_type, |record| scalar(record, "Footprint"))
        .map_err(|error| error.to_string())?
    else {
        return Ok(None);
    };
    let Some(&reach) = no_can_see.get(link) else {
        return Ok(None);
    };
    Ok(Some([-reach, -reach, reach, reach]))
}

#[cfg(test)]
mod tests {
    use super::super::unit_pool::{BuffStack, Unit, UnitPool};
    use super::super::UnitCatalogVitals;
    use super::*;
    use crate::stormmap::CatalogNode;
    use std::sync::Arc;

    fn make_unit_record(id: &str, sight: &str, use_los: bool) -> super::super::CatalogRecord {
        let mut nodes = Vec::new();
        if use_los {
            nodes.push(CatalogNode {
                path: Arc::from("FlagArray"),
                parent: None,
                attributes: Arc::from([
                    (Arc::from("index"), Arc::from("UseLineOfSight")),
                    (Arc::from("value"), Arc::from("1")),
                ]),
            });
        }
        super::super::CatalogRecord {
            class: Arc::from("CUnit"),
            id: Arc::from(id),
            parent: None,
            unit_name: None,
            fields: Arc::from([(Arc::from("Sight"), Arc::from(sight))]),
            actions: Arc::from([]),
            nodes: Arc::from(nodes),
        }
    }

    fn test_unit(owner: u8, pos: [i32; 2], unit_type: &str) -> Unit {
        Unit::new(
            unit_type.to_owned(),
            owner,
            pos,
            0,
            UnitCatalogVitals::default(),
            (4096, 0),
        )
    }

    #[test]
    fn unit_sight_fills_fixed_point_circle_and_alliance_slots() {
        let mut startup = StartupWorld::empty_for_test();
        startup.map.width = 64;
        startup.map.height = 64;
        // Player 1 and Player 2 share vision with each other and themselves.
        startup.alliance_start[1][1] = (1 << 1) | (1 << 2);
        startup.alliance_start[1][2] = (1 << 1) | (1 << 2);
        // Synthetic unit type with Sight = 2.0 (8192).
        startup
            .unit_catalog
            .records
            .insert(Arc::from("Scout"), vec![make_unit_record("Scout", "2", false)]);

        let mut units = UnitPool::new();
        // Unit center at (10.5, 10.5) => cell (10, 10).
        units
            .allocate(test_unit(1, [10 * 4096 + 2048, 10 * 4096 + 2048], "Scout"))
            .expect("allocate scout");

        let mut grid = VisionGrid::new(&startup).with_flat_layers();
        grid.update(&startup, &units, &BTreeMap::new(), std::iter::empty(), std::iter::empty())
            .expect("vision update");

        // Distance 2 cells along axis (12, 10) is visible; diagonal corner (12, 12) has dx^2+dy^2 = 8 > 4.
        assert_eq!(grid.cell_visible(1, 10, 10), Ok(true));
        assert_eq!(grid.cell_visible(2, 12, 10), Ok(true));
        assert_eq!(grid.cell_visible(1, 12, 12), Ok(false));
        assert_eq!(grid.cell_visible(3, 10, 10), Ok(false));

        // 2x2 rect check overlapping (10, 10) and non-overlapping rect.
        assert_eq!(grid.rect_visible([9, 9, 11, 11], 2), Ok(true));
        assert_eq!(grid.rect_visible([0, 0, 2, 2], 1), Ok(false));
    }

    #[test]
    fn share_sight_buff_and_los_uncertainty() {
        let mut startup = StartupWorld::empty_for_test();
        startup.map.width = 64;
        startup.map.height = 64;
        for p in 0..16 {
            startup.alliance_start[1][p] = 1 << p;
        }
        startup
            .unit_catalog
            .records
            .insert(Arc::from("Scout"), vec![make_unit_record("Scout", "1", false)]);
        startup
            .unit_catalog
            .records
            .insert(Arc::from("Tower"), vec![make_unit_record("Tower", "3", true)]);

        let mut units = UnitPool::new();
        let mut shared_unit = test_unit(1, [5 * 4096 + 2048, 5 * 4096 + 2048], "Scout");
        shared_unit.buffs.insert(
            "Share".into(),
            vec![BuffStack {
                behavior_id: 1,
                update_from: 0,
                id: 1,
                caster: 0,
                caster_player: 4,
                duration: 0,
                remaining: 0,
                permanent: true,
                enabled_while_dead: false,
                shares_sight: true,
                move_speed_factor: 0x1000,
                basic_damage_fraction: 0,
                basic_damage_scaled: 0,
                heal_dealt_additive: [0; 3],
                ability_damage_fraction: 0,
                sort_index: 0,
                categories: BTreeMap::new(),
                flags: BTreeMap::new(),
                state: 0,
                buff_flags: 0,
                damage_response: false,
                shield: [0; 2],
                armor_modification: false,
                death_response: false,
                ability_link_disables: Vec::new(),
                ability_link_enables: Vec::new(),
                ability_class_disables: Vec::new(),
                ability_class_enables: Vec::new(),
                vital_modifications: Default::default(),
                enable_effect: None,
                disable_effect: None,
                cancel_effect: None,
                final_effect: None,
                expire_effect: None,
                periodic: None,
                remove_validators: Vec::new(),
                disable_validators: Vec::new(),
                node_chain: Vec::new(),
                channel: 0,
                node_lives: Vec::new(), context: None,
            node_chain_rooted: true,
            }],
        );
        units.allocate(shared_unit).expect("allocate shared unit");
        units
            .allocate(test_unit(2, [20 * 4096 + 2048, 20 * 4096 + 2048], "Tower"))
            .expect("allocate tower");

        let mut grid = VisionGrid::new(&startup).with_flat_layers();
        grid.update(&startup, &units, &BTreeMap::new(), std::iter::empty(), std::iter::empty())
            .expect("vision update");

        // Player 4 gets vision from ShareSight buff on player 1's unit.
        assert_eq!(grid.cell_visible(4, 5, 5), Ok(true));
        // Player 2's UseLineOfSight unit at (20, 20) sees its own cell over flat ground.
        assert_eq!(grid.cell_visible(2, 20, 20), Ok(true));
        assert_eq!(grid.cell_visible(2, 5, 5), Ok(false));

        // Without vision layers (none can be built on this startup) the line of sight fails closed inside its box.
        let mut bare = VisionGrid::new(&startup);
        bare.update(&startup, &units, &BTreeMap::new(), std::iter::empty(), std::iter::empty())
            .expect("vision update");
        assert!(bare.cell_visible(2, 20, 20).is_err());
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
