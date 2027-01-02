use super::{fixed_mul, CreepEvent, CreepWorld, Point, Rect, STREAM};
use hots_replay_core::sync_checksum::crc32;

const STRIDE: usize = 0x100;
const CELLS: usize = STRIDE * STRIDE;
const LEVEL: u8 = 0xf;
const SUPPORTED: u8 = 0x10;
const BLOCKED: u8 = 0x80;

/// 0x97a2db and 0x9858fa. CGame time values use game loops in 20.12.
#[derive(Clone, Copy, Debug)]
pub struct CreepGame {
    pub blend_time: i32,
    pub decay_time: i32,
    pub decay_limit: u32,
    pub decay_weight_multiplier: u32,
    pub decay_weight_bonus: u32,
    pub density_decay_time: i32,
    pub density_persistent: bool,
}

/// 0xaa0df0 and 0xaa3010. The independent grids have a 256-cell physical row stride.
pub struct CreepMap {
    bounds: Rect,
    cells: Vec<u8>,
    support: Vec<u16>,
    blocker: [Vec<u16>; 2],
    terrain: Vec<u16>,
    density: Vec<u16>,
    density_rows: [u32; STRIDE],
    density_flags: u32,
    // Object +0, +4, +8. All start at 1.0 at 0xaa0920.
    pub time_scales: [i32; 3],
    decay_timer: i32,
    column_order: [u8; 16],
    row_order: [u8; 16],
    shuffle_index: usize,
    scan_row: usize,
    rows_per_loop: i32,
    blend_rows: [u32; STRIDE],
    active_flags: u32,
    game: CreepGame,
}

impl CreepMap {
    /// 0x979630 -> 0xaa3010 / 0xaa0920 -> 0xa9d740 / 0xa9ee50.
    /// Supply the low-level terrain words from the grid returned by 0xa43920, in compact row order.
    pub fn from_terrain(bounds: Rect, terrain: &[u16], game: CreepGame) -> Result<Self, String> {
        let [width, height] = bounds.max;
        if bounds.min != [0, 0] || !(1..=256).contains(&width) || !(1..=256).contains(&height) {
            return Err("Creep map bounds: needs 0xaa0920 centered grid addressing".into());
        }
        if terrain.len() != (width * height) as usize {
            return Err("Creep map terrain cells: needs 0xa43920 map-loader grid".into());
        }
        if game.decay_time <= 0 {
            return Err("CGame.CreepDecayTime: needs 0xaa0920 positive decay time".into());
        }
        let mut map = Self {
            bounds,
            cells: vec![0; CELLS],
            support: vec![0; CELLS],
            blocker: [vec![0; CELLS], vec![0; CELLS]],
            terrain: vec![0; CELLS],
            density: vec![0; CELLS],
            density_rows: [0; STRIDE],
            density_flags: 0,
            time_scales: [0x1000; 3],
            decay_timer: 0,
            column_order: std::array::from_fn(|i| i as u8),
            row_order: std::array::from_fn(|i| i as u8),
            shuffle_index: 15,
            scan_row: 0,
            rows_per_loop: (((i64::from((height + 15) << 12) << 12) / i64::from(game.decay_time))
                as i32)
                .wrapping_shl(4),
            blend_rows: [0; STRIDE],
            active_flags: 0,
            game,
        };
        for cell in bounds.cells() {
            let [x, y] = cell;
            let raw = terrain[(y * width + x) as usize];
            let index = Self::index(cell);
            map.terrain[index] = raw;
            if raw & 0x20 != 0 {
                map.cells[index] = BLOCKED;
            } else if raw & 0x10 != 0 {
                map.cells[index] = SUPPORTED;
                map.support[index] = 0x8000;
                map.set_level(cell, LEVEL);
            }
        }
        Ok(map)
    }

    /// 0x993680 and 0xaa0400 use the allocation with a physical stride of 0x100.
    fn index([x, y]: Point) -> usize {
        y as usize * STRIDE + x as usize
    }

    /// 0x993680 radius-zero branch and 0xa44010 direct gate.
    pub fn has_cell(&self, cell: Point) -> Result<bool, String> {
        if cell.into_iter().any(|axis| !(0..256).contains(&axis)) {
            return Err(format!(
                "Creep cell {cell:?}: needs 0x993680 direct grid address"
            ));
        }
        Ok(self.cells[Self::index(cell)] & LEVEL != 0)
    }

    /// Whether any cell of the map has creep (a low nibble, as `0x993680` / `0xaa0bf0` test it).
    pub fn any_creep(&self) -> bool {
        self.bounds.cells().any(|cell| self.cells[Self::index(cell)] & LEVEL != 0)
    }

    /// 0x993680 clamps only the nonzero-radius branch and scans a square.
    pub fn under_radius(&self, point: Point, radius: i32) -> Result<bool, String> {
        if radius == 0 {
            return self.has_cell(point.map(|axis| axis >> 12));
        }
        let square = Rect {
            min: point.map(|axis| axis.wrapping_sub(radius) >> 12),
            max: point.map(|axis| axis.wrapping_add(radius).wrapping_add(0x1000) >> 12),
        };
        Ok(square
            .intersect(self.bounds)
            .cells()
            .any(|cell| self.cells[Self::index(cell)] & LEVEL != 0))
    }

    /// 0xaa0400. Bits 5 and 6 cache creep in the two vertically adjacent cells.
    pub fn neighbors(&self, [x, y]: Point) -> u32 {
        if !self.bounds.contains([x, y]) {
            return 0;
        }
        let index = Self::index([x, y]);
        let mut count = 0;
        for nx in (x - 1).max(self.bounds.min[0])..(x + 2).min(self.bounds.max[0]) {
            let cell = self.cells[index - x as usize + nx as usize];
            count += u32::from(cell & 0x20 != 0) + u32::from(cell & 0x40 != 0);
            count += u32::from(nx != x && cell & LEVEL != 0);
        }
        count
    }

    /// 0xaa2040. Levels 1..14 enter the blend scan, and the first visible creep starts the global tick.
    pub(super) fn set_level(&mut self, cell: Point, level: u8) {
        let index = Self::index(cell);
        let was_present = self.cells[index] & LEVEL != 0;
        self.cells[index] = (self.cells[index] & !LEVEL) | level;
        let y = cell[1] as usize;
        if (1..LEVEL).contains(&level) {
            self.blend_rows[y] = self.blend_rows[y].wrapping_add(1);
        }
        if was_present == (level != 0) {
            return;
        }
        if level != 0 {
            self.active_flags |= 1;
            if self.density[index] & 0x900 != 0 && self.density[index] as u8 == 0 {
                self.density[index] |= 0xff;
                self.density_rows[y] = self.density_rows[y].wrapping_add(1);
            }
        }
        self.set_neighbor_bits(cell, level != 0);
    }

    /// 0xaa2040, 0xa9ee50, 0xa9eb80 and 0xaa04d0 update the same neighbor cache.
    fn set_neighbor_bits(&mut self, [x, y]: Point, present: bool) {
        for (ny, bit) in [(y - 1, 0x20), (y + 1, 0x40)] {
            if self.bounds.contains([x, ny]) {
                let cell = &mut self.cells[Self::index([x, ny])];
                *cell = (*cell & !bit) | if present { bit } else { 0 };
            }
        }
    }

    /// 0xa9e6e0 / 0xa9eb80. Saturating 15-bit source count and independent permanent bit.
    pub(super) fn change_support(&mut self, cell: Point, add: bool) {
        let index = Self::index(cell);
        let old = self.support[index];
        let count = old & 0x7fff;
        let updated = if add {
            count.saturating_add(1).min(0x7fff)
        } else {
            count.saturating_sub(1)
        };
        let new = (old & 0x8000) | updated;
        self.support[index] = new;
        if (old != 0) != (new != 0) {
            self.cells[index] =
                (self.cells[index] & !SUPPORTED) | if new != 0 { SUPPORTED } else { 0 };
        }
    }

    /// 0xa9e100 / 0xa9e320 / 0xa9df00 footprint clipping and presence predicates.
    pub(super) fn growth_cell(&self, cell: Point) -> bool {
        self.bounds.contains(cell) && self.cells[Self::index(cell)] & (LEVEL | BLOCKED) == 0
    }

    /// 0xa9d520 exits before the seed and fill when this bit is set.
    pub(super) fn blocked(&self, cell: Point) -> bool {
        self.cells[Self::index(cell)] & BLOCKED != 0
    }

    /// 0xa9e6e0 and 0xa9eb80 clip the footprint against the grid rectangle.
    pub(super) fn contains(&self, cell: Point) -> bool {
        self.bounds.contains(cell)
    }

    /// 0x990d50 -> 0xaa14d0 -> 0xa9f250 / 0xa9f0a0. Pass transformed cells:
    /// set bit 5 from +0x2068 when +0x4090 bit 5 is set, and clear bit 5
    /// from +0x3078 when +0x4094 bit 5 is clear, respectively.
    pub fn add_footprint_blockers(&mut self, blocks: &[Point], permits: &[Point]) {
        for &cell in blocks {
            if self.bounds.contains(cell) {
                let i = Self::index(cell);
                let old = self.blocker[0][i];
                self.blocker[0][i] = old.wrapping_add(1);
                if old == 0 {
                    self.cells[i] |= BLOCKED;
                    self.set_level(cell, 0);
                }
            }
        }
        for &cell in permits {
            if self.bounds.contains(cell) {
                let i = Self::index(cell);
                let old = self.blocker[1][i];
                self.blocker[1][i] = old.wrapping_add(1);
                if old == 0 && self.blocker[0][i] == 0 {
                    self.cells[i] &= !BLOCKED;
                }
            }
        }
    }

    /// 0x9976a0 -> 0xaa1b80 -> 0xa9f660 / 0xa9f910. Visit the old
    /// footprint's permitting cells first, then its blocking cells.
    pub fn remove_footprint_blockers(&mut self, blocks: &[Point], permits: &[Point]) {
        for &cell in permits {
            if self.bounds.contains(cell) {
                let i = Self::index(cell);
                let old = self.blocker[1][i];
                self.blocker[1][i] = old.wrapping_sub(1);
                if old == 1 && self.cells[i] & BLOCKED == 0 && self.terrain[i] & 0x20 != 0 {
                    self.cells[i] |= BLOCKED;
                    self.set_level(cell, 0);
                }
            }
        }
        for &cell in blocks {
            if self.bounds.contains(cell) {
                let i = Self::index(cell);
                let old = self.blocker[0][i];
                self.blocker[0][i] = old.wrapping_sub(1);
                if old == 1 && self.blocker[1][i] == 0 {
                    self.cells[i] =
                        (self.cells[i] & !BLOCKED) | (((self.terrain[i] & 0x20) << 2) as u8);
                }
            }
        }
    }

    /// 0xaa3100 -> 0xaa2b90 and 0xaa3280 -> 0xaa2d60. Pass transformed
    /// +0x2068 footprint cells with bit 12 set when +0x4090 bit 12 is set.
    pub fn update_density_footprint(&mut self, cells: &[Point], add: bool, alternate: bool) {
        let bit = if alternate { 0x400 } else { 0x200 };
        let retain_mask = if alternate { 0x1200 } else { 0x2400 };
        for &cell in cells {
            if !self.bounds.contains(cell) {
                continue;
            }
            let i = Self::index(cell);
            let row = &mut self.density_rows[cell[1] as usize];
            let old = self.density[i];
            if add {
                *row = row.wrapping_sub(u32::from(old as u8 != 0));
                self.density[i] = (old & 0xf600) | bit;
                if old & 0x3fff == 0 {
                    self.density_flags |= 1;
                }
                continue;
            }
            let mut value = old & !bit;
            if value & 0x700 == 0 {
                value |= 0x100;
            }
            if value & retain_mask == 0 {
                if !self.game.density_persistent {
                    value &= 0xf600;
                } else if self.cells[i] & LEVEL != 0 && value & 0x900 != 0 && value as u8 == 0 {
                    value |= 0xff;
                    *row = row.wrapping_add(1);
                }
            }
            self.density[i] = value;
        }
    }

    /// 0xa42010 / 0xa43930. Supply the transformed, clipped cell/word pairs
    /// from the two terrain footprint masks. The engine intersects before ORing.
    pub fn update_terrain_footprint(&mut self, intersect: &[(Point, u16)], union: &[(Point, u16)]) {
        for &(cell, mask) in intersect {
            if self.bounds.contains(cell) {
                self.terrain[Self::index(cell)] &= mask;
            }
        }
        for &(cell, mask) in union {
            if self.bounds.contains(cell) {
                self.terrain[Self::index(cell)] |= mask;
            }
        }
    }

    /// 0xb66e40 -> 0xaa3170. Rewrite one density cell using the engine's mode and variant.
    pub fn set_density_cell(&mut self, cell: Point, alternate: bool, mode: u32) {
        if !self.bounds.contains(cell) {
            return;
        }
        let i = Self::index(cell);
        let old = self.density[i];
        let row = &mut self.density_rows[cell[1] as usize];
        *row = row.wrapping_sub(u32::from(old as u8 != 0));
        let variant = u16::from(alternate);
        let flag = match mode {
            0 => 0x4000 << variant,
            1 => 0x200 * (variant + 1),
            2 => 0x1000 << variant,
            _ => 0,
        };
        let value = (old & 0xf600) | flag;
        self.density[i] = value;
        if old & 0x3fff == 0 && value & 0x3fff != 0 {
            self.density_flags |= 1;
        }
    }

    /// 0x209ad50 calls the independent radius writer with either 0xaa10f0 or 0xaa1830.
    pub fn galaxy_set_creep(&mut self) -> Result<(), String> {
        Err("Galaxy CreepSet: needs 0x209ad50 radius and permanent support writer (0xaa10f0 / 0xaa1830)".into())
    }

    /// 0x9858fa then 0x985906. Call after the unit/persistent passes and before phase-1 triggers.
    pub fn tick(&mut self, world: &mut impl CreepWorld) -> Result<(), String> {
        if self.active_flags & 1 != 0 {
            let elapsed = fixed_mul(self.time_scales[0], world.global_time_step()?);
            let remaining = self.decay_timer.wrapping_sub(elapsed);
            let steps = if remaining > 0 {
                self.decay_timer = remaining;
                0
            } else {
                let period = self.game.blend_time / 16;
                if period <= 0 {
                    return Err(
                        "CGame.CreepBlendTime: needs 0xaa23c0 positive blend subperiod".into(),
                    );
                }
                let steps = 1 - i64::from(remaining) / i64::from(period);
                self.decay_timer = (i64::from(remaining) + steps * i64::from(period)) as i32;
                steps.min(15) as u8
            };
            self.blend(steps, world);
            self.scan_recession(world);
        }
        self.tick_density();
        Ok(())
    }

    /// 0xaa04d0. Age only rows with a nonzero blend count.
    fn blend(&mut self, steps: u8, world: &mut impl CreepWorld) {
        if steps == 0 {
            return;
        }
        for cell in self.bounds.cells() {
            let y = cell[1] as usize;
            if self.blend_rows[y] == 0 {
                continue;
            }
            let index = Self::index(cell);
            let old = self.cells[index];
            let level = old & LEVEL;
            let new = match old & (SUPPORTED | LEVEL) {
                0 | LEVEL | 0x10 | 0x1f => level,
                1..=14 => level.saturating_sub(steps),
                _ => level.saturating_add(steps).min(LEVEL),
            };
            if new == level {
                continue;
            }
            self.cells[index] = (old & !LEVEL) | new;
            if new == 0 || new == LEVEL {
                self.blend_rows[y] = self.blend_rows[y].wrapping_sub(1);
            }
            if new == 0 {
                self.set_neighbor_bits(cell, false);
                world.creep_event(CreepEvent::Receded(cell));
            }
        }
    }

    /// 0xaa23c0. Shuffle the column table before the row table, then scan the selected column
    /// modulo 16 in each scheduled row. Only fully grown unsupported cells draw for recession.
    fn scan_recession(&mut self, world: &mut impl CreepWorld) {
        self.shuffle_index += 1;
        if self.shuffle_index == 16 {
            for order in [&mut self.column_order, &mut self.row_order] {
                for i in 1..order.len() {
                    let j =
                        ((u64::from(world.random_word(STREAM)) * (i as u64 + 1)) >> 32) as usize;
                    order.swap(i, j);
                }
            }
            self.shuffle_index = 0;
        }
        let height = self.bounds.max[1] as usize;
        let rows = fixed_mul(self.rows_per_loop, self.time_scales[1])
            .max(0)
            .wrapping_add(0xfff)
            >> 12;
        let end = (self.scan_row + rows.max(1) as usize).min(height);
        for y in self.scan_row..end {
            let first =
                self.column_order[(usize::from(self.row_order[y & 15]) + self.shuffle_index) & 15];
            for x in (i32::from(first)..self.bounds.max[0]).step_by(16) {
                let cell = [x, y as i32];
                if self.cells[Self::index(cell)] & 0x1f != LEVEL {
                    continue;
                }
                let neighbors = self.neighbors(cell);
                let weight = self
                    .game
                    .decay_weight_multiplier
                    .wrapping_mul(neighbors)
                    .wrapping_add(self.game.decay_weight_bonus);
                if neighbors <= self.game.decay_limit
                    && (weight <= 1
                        || (u64::from(world.random_word(STREAM)) * u64::from(weight)) >> 32 == 0)
                {
                    self.set_level(cell, LEVEL - 1);
                    world.creep_event(CreepEvent::RecessionStarted(cell));
                }
            }
        }
        self.scan_row = if end == height { 0 } else { end };
    }

    /// 0xaa3360. Only live density rows are visited, and fading clears 0x100 and 0x800.
    fn tick_density(&mut self) {
        if !self.game.density_persistent || self.density_flags & 1 == 0 {
            return;
        }
        let step = (255 / ((self.game.density_decay_time as u32 >> 12).clamp(1, 255))) as u8;
        for cell in self.bounds.cells() {
            let index = Self::index(cell);
            let y = cell[1] as usize;
            let old = self.density[index];
            if self.density_rows[y] != 0 && old as u8 != 0 {
                let density = (old as u8).saturating_sub(step);
                self.density[index] = (old & 0xff00) | u16::from(density);
                if density == 0 {
                    self.density[index] &= 0xf6ff;
                    self.density_rows[y] = self.density_rows[y].wrapping_sub(1);
                }
            }
        }
    }

    /// 0x9708a0 calls 0xa9cc10 (+0x30), 0xaa2910 (+0x34) and 0xa40c50 (+0x44).
    /// Set `enabled` from the hash context +4. The engine contributes zero when it is clear.
    pub fn crc_words(&self, enabled: bool) -> [(u32, u32); 3] {
        [0x30, 0x34, 0x44].map(|offset| {
            (
                offset,
                if enabled {
                    crc32(&self.crc_input(offset).expect("known creep CRC offset"))
                } else {
                    0
                },
            )
        })
    }

    /// 0xa9cc10 / 0xaa2910 / 0xa40c50. The four-word bounds and all 65536 physical cells
    /// are little endian, including stride padding. The serializers omit pointers and alignment.
    pub fn crc_input(&self, offset: u32) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let bounds = [
            self.bounds.min[0],
            self.bounds.min[1],
            self.bounds.max[0],
            self.bounds.max[1],
        ];
        match offset {
            0x30 => {
                bytes.extend(self.time_scales.into_iter().flat_map(i32::to_le_bytes));
                bytes.extend(bounds.into_iter().flat_map(i32::to_le_bytes));
                bytes.extend_from_slice(&self.cells);
                for plane in [&self.support, &self.blocker[0], &self.blocker[1]] {
                    bytes.extend(bounds.into_iter().flat_map(i32::to_le_bytes));
                    bytes.extend(plane.iter().flat_map(|cell| cell.to_le_bytes()));
                }
                bytes.extend(self.decay_timer.to_le_bytes());
                bytes.extend(self.column_order);
                bytes.extend(self.row_order);
                let counters = [
                    self.shuffle_index as u32,
                    self.scan_row as u32,
                    self.rows_per_loop as u32,
                ];
                bytes.extend(counters.into_iter().flat_map(u32::to_le_bytes));
                bytes.extend(self.blend_rows.into_iter().flat_map(u32::to_le_bytes));
                bytes.extend(self.active_flags.to_le_bytes());
            }
            0x34 => {
                bytes.extend(self.density_flags.to_le_bytes());
                bytes.extend(bounds.into_iter().flat_map(i32::to_le_bytes));
                bytes.extend(self.density.iter().flat_map(|cell| cell.to_le_bytes()));
                bytes.extend(self.density_rows.into_iter().flat_map(u32::to_le_bytes));
            }
            0x44 => {
                bytes.extend(bounds.into_iter().flat_map(i32::to_le_bytes));
                bytes.extend(self.terrain.iter().flat_map(|cell| cell.to_le_bytes()));
            }
            _ => {
                return Err(format!(
                    "Creep CRC word {offset:#x}: needs 0x9708a0 serializer"
                ))
            }
        }
        Ok(bytes)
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
