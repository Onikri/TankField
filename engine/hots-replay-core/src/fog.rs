use crate::{Fixed, PathingGrid, Vec2Fixed};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, OnceLock},
};

pub const TEAM_BLUE: u8 = 0;
pub const TEAM_RED: u8 = 1;
pub const DEFAULT_TEAM_COUNT: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum FogCell {
    Unexplored = 0,
    Explored = 1,
    Visible = 2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SightSource {
    pub team: u8,
    pub position: Vec2Fixed,
    pub radius: Fixed,
    /// Radius of the source's own authored footprint. VBL inside this small
    /// origin area must not occlude the emitter itself.
    pub origin_clearance: Fixed,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
struct TeamFog {
    explored: Vec<u64>,
    visible: Vec<u64>,
    permanent: Vec<u64>,
    /// Cached vision from stationary structures. Rebuilding this requires the
    /// expensive VBL line-of-sight raster, so it is invalidated only when a
    /// structure or a vision-blocking obstacle changes.
    static_visible: Vec<u64>,
}

fn fog_word_count(cell_count: usize) -> usize {
    cell_count.div_ceil(u64::BITS as usize)
}

fn fog_bit(words: &[u64], index: usize) -> bool {
    words
        .get(index / u64::BITS as usize)
        .is_some_and(|word| word & (1_u64 << (index % u64::BITS as usize)) != 0)
}

fn set_fog_bit(words: &mut [u64], index: usize) {
    if let Some(word) = words.get_mut(index / u64::BITS as usize) {
        *word |= 1_u64 << (index % u64::BITS as usize);
    }
}

fn fog_texture_byte_lut() -> &'static [u64] {
    static LUT: OnceLock<Vec<u64>> = OnceLock::new();
    LUT.get_or_init(|| {
        (0_u32..=u16::MAX as u32)
            .map(|key| {
                let visible = (key >> 8) as u8;
                let explored = key as u8;
                let mut output = [0_u8; 8];
                for (bit, value) in output.iter_mut().enumerate() {
                    *value = if visible & (1 << bit) != 0 {
                        255
                    } else if explored & (1 << bit) != 0 {
                        128
                    } else {
                        0
                    };
                }
                u64::from_le_bytes(output)
            })
            .collect()
    })
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct DynamicVisibilityKey {
    team: u8,
    position_x: i32,
    position_y: i32,
    radius: i32,
    origin_clearance: i32,
    vision_state: u64,
}

/// Team-specific explored/visible state computed on the same 0.25-unit Vbl
/// lattice as pathing. This deliberately contains no renderer assumptions.
#[derive(Clone, Debug)]
pub struct FogOfWar {
    width: u16,
    height: u16,
    teams: Vec<TeamFog>,
    update_interval_loops: u32,
    last_update_loop: Option<u32>,
    revision: u64,
    /// Exact visible cell lists for current movable emitters.
    dynamic_visibility: BTreeMap<DynamicVisibilityKey, Arc<[u32]>>,
}

impl FogOfWar {
    pub fn new(pathing: &PathingGrid, team_count: usize) -> Self {
        let cell_count = pathing.width() as usize * pathing.height() as usize;
        let word_count = fog_word_count(cell_count);
        Self {
            width: pathing.width(),
            height: pathing.height(),
            teams: (0..team_count.max(1))
                .map(|_| TeamFog {
                    explored: vec![0; word_count],
                    visible: vec![0; word_count],
                    permanent: vec![0; word_count],
                    static_visible: vec![0; word_count],
                })
                .collect(),
            update_interval_loops: 1,
            last_update_loop: None,
            revision: 0,
            dynamic_visibility: BTreeMap::new(),
        }
    }

    pub const fn width(&self) -> u16 {
        self.width
    }

    pub const fn height(&self) -> u16 {
        self.height
    }

    pub fn set_update_interval_loops(&mut self, loops: u32) {
        self.update_interval_loops = loops.max(1);
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Permanently reveals authored base-visibility regions for a team.
    pub fn reveal_permanent_circle(
        &mut self,
        pathing: &PathingGrid,
        team: u8,
        center: Vec2Fixed,
        radius: Fixed,
    ) {
        let Some(state) = self.teams.get_mut(team as usize) else {
            return;
        };
        let (cx, cy) = pathing.world_to_cell(center);
        let cells =
            (radius.raw() + pathing.cell_size().raw() - 1).div_euclid(pathing.cell_size().raw());
        let radius_squared = radius.raw() as i64 * radius.raw() as i64;
        for y in (cy - cells)..=(cy + cells) {
            for x in (cx - cells)..=(cx + cells) {
                if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
                    continue;
                }
                let point = pathing.cell_center(x, y);
                let dx = point.x.raw() as i64 - center.x.raw() as i64;
                let dy = point.y.raw() as i64 - center.y.raw() as i64;
                if dx * dx + dy * dy <= radius_squared {
                    let index = y as usize * self.width as usize + x as usize;
                    set_fog_bit(&mut state.permanent, index);
                    set_fog_bit(&mut state.explored, index);
                    set_fog_bit(&mut state.visible, index);
                }
            }
        }
    }

    /// Permanently reveals an axis-aligned authored StormMap region.
    pub fn reveal_permanent_rect(
        &mut self,
        pathing: &PathingGrid,
        team: u8,
        minimum: Vec2Fixed,
        maximum: Vec2Fixed,
    ) {
        let min_x = minimum.x.min(maximum.x);
        let min_y = minimum.y.min(maximum.y);
        let max_x = minimum.x.max(maximum.x);
        let max_y = minimum.y.max(maximum.y);
        self.reveal_permanent_shape(
            pathing,
            team,
            Vec2Fixed { x: min_x, y: min_y },
            Vec2Fixed { x: max_x, y: max_y },
            |point| point.x >= min_x && point.x <= max_x && point.y >= min_y && point.y <= max_y,
        );
    }

    /// Permanently reveals a retail diamond region. Width and height are the
    /// complete authored diagonals, matching the StormMap `Regions` XML.
    pub fn reveal_permanent_diamond(
        &mut self,
        pathing: &PathingGrid,
        team: u8,
        center: Vec2Fixed,
        width: Fixed,
        height: Fixed,
    ) {
        let half_width = Fixed::from_raw(width.abs().raw() / 2).max(Fixed::from_raw(1));
        let half_height = Fixed::from_raw(height.abs().raw() / 2).max(Fixed::from_raw(1));
        let minimum = Vec2Fixed::from_raw(
            center.x.raw().saturating_sub(half_width.raw()),
            center.y.raw().saturating_sub(half_height.raw()),
        );
        let maximum = Vec2Fixed::from_raw(
            center.x.raw().saturating_add(half_width.raw()),
            center.y.raw().saturating_add(half_height.raw()),
        );
        let half_width_raw = half_width.raw() as i64;
        let half_height_raw = half_height.raw() as i64;
        self.reveal_permanent_shape(pathing, team, minimum, maximum, |point| {
            let dx = (point.x.raw() as i64 - center.x.raw() as i64).abs();
            let dy = (point.y.raw() as i64 - center.y.raw() as i64).abs();
            dx * half_height_raw + dy * half_width_raw <= half_width_raw * half_height_raw
        });
    }

    fn reveal_permanent_shape(
        &mut self,
        pathing: &PathingGrid,
        team: u8,
        minimum: Vec2Fixed,
        maximum: Vec2Fixed,
        contains: impl Fn(Vec2Fixed) -> bool,
    ) {
        let Some(state) = self.teams.get_mut(team as usize) else {
            return;
        };
        let (min_x, min_y) = pathing.world_to_cell(minimum);
        let (max_x, max_y) = pathing.world_to_cell(maximum);
        for y in min_y.max(0)..=max_y.min(self.height as i32 - 1) {
            for x in min_x.max(0)..=max_x.min(self.width as i32 - 1) {
                if !contains(pathing.cell_center(x, y)) {
                    continue;
                }
                let index = y as usize * self.width as usize + x as usize;
                set_fog_bit(&mut state.permanent, index);
                set_fog_bit(&mut state.explored, index);
                set_fog_bit(&mut state.visible, index);
            }
        }
    }

    pub fn update(
        &mut self,
        pathing: &PathingGrid,
        sources: &[SightSource],
        game_loop: u32,
    ) -> bool {
        if self
            .last_update_loop
            .is_some_and(|last| game_loop.wrapping_sub(last) < self.update_interval_loops)
        {
            return false;
        }
        self.last_update_loop = Some(game_loop);
        for team in &mut self.teams {
            for ((visible, permanent), static_visible) in team
                .visible
                .iter_mut()
                .zip(&team.permanent)
                .zip(&team.static_visible)
            {
                *visible = *permanent | *static_visible;
            }
        }
        let vision_state = pathing.vision_state_key(game_loop);
        let mut active_keys = BTreeSet::new();
        for source in sources
            .iter()
            .filter(|source| source.enabled && source.radius > Fixed::ZERO)
        {
            let key = DynamicVisibilityKey {
                team: source.team,
                position_x: source.position.x.raw(),
                position_y: source.position.y.raw(),
                radius: source.radius.raw(),
                origin_clearance: source.origin_clearance.raw(),
                vision_state,
            };
            active_keys.insert(key);
            let visible = self
                .dynamic_visibility
                .entry(key)
                .or_insert_with(|| {
                    Self::source_visible_cells(self.width, self.height, pathing, *source, game_loop)
                })
                .clone();
            let Some(state) = self.teams.get_mut(source.team as usize) else {
                continue;
            };
            for index in visible.iter().copied() {
                set_fog_bit(&mut state.visible, index as usize);
            }
        }
        self.dynamic_visibility
            .retain(|key, _| active_keys.contains(key));
        for team in &mut self.teams {
            for (explored, visible) in team.explored.iter_mut().zip(&team.visible) {
                *explored |= *visible;
            }
        }
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Rebuilds the cached stationary visibility layer. This is intentionally
    /// separate from `update`: a 1024x864 HotS fog grid plus dozens of towers
    /// otherwise performs millions of VBL line tests eight times per second.
    pub fn rebuild_static_visibility(
        &mut self,
        pathing: &PathingGrid,
        sources: &[SightSource],
        game_loop: u32,
    ) {
        for team in &mut self.teams {
            team.static_visible.fill(0);
        }
        for source in sources
            .iter()
            .filter(|source| source.enabled && source.radius > Fixed::ZERO)
        {
            self.reveal_static_source(pathing, *source, game_loop);
        }
    }

    fn reveal_static_source(&mut self, pathing: &PathingGrid, source: SightSource, game_loop: u32) {
        let Some(state) = self.teams.get_mut(source.team as usize) else {
            return;
        };
        let (cx, cy) = pathing.world_to_cell(source.position);
        let cells = (source.radius.raw() + pathing.cell_size().raw() - 1)
            .div_euclid(pathing.cell_size().raw());
        let radius_squared = source.radius.raw() as i64 * source.radius.raw() as i64;
        for y in (cy - cells)..=(cy + cells) {
            for x in (cx - cells)..=(cx + cells) {
                if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
                    continue;
                }
                let point = pathing.cell_center(x, y);
                let dx = point.x.raw() as i64 - source.position.x.raw() as i64;
                let dy = point.y.raw() as i64 - source.position.y.raw() as i64;
                if dx * dx + dy * dy > radius_squared
                    || !pathing.vision_line_clear_with_origin_clearance(
                        source.position,
                        point,
                        source.origin_clearance,
                        game_loop,
                    )
                {
                    continue;
                }
                set_fog_bit(
                    &mut state.static_visible,
                    y as usize * self.width as usize + x as usize,
                );
            }
        }
    }

    fn source_visible_cells(
        width: u16,
        height: u16,
        pathing: &PathingGrid,
        source: SightSource,
        game_loop: u32,
    ) -> Arc<[u32]> {
        let mut visible = Vec::new();
        let (cx, cy) = pathing.world_to_cell(source.position);
        let cells = (source.radius.raw() + pathing.cell_size().raw() - 1)
            .div_euclid(pathing.cell_size().raw());
        let radius_squared = source.radius.raw() as i64 * source.radius.raw() as i64;
        for y in (cy - cells)..=(cy + cells) {
            for x in (cx - cells)..=(cx + cells) {
                if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                    continue;
                }
                let point = pathing.cell_center(x, y);
                let dx = point.x.raw() as i64 - source.position.x.raw() as i64;
                let dy = point.y.raw() as i64 - source.position.y.raw() as i64;
                if dx * dx + dy * dy > radius_squared
                    || !pathing.vision_line_clear_with_origin_clearance(
                        source.position,
                        point,
                        source.origin_clearance,
                        game_loop,
                    )
                {
                    continue;
                }
                visible.push(y as u32 * u32::from(width) + x as u32);
            }
        }
        visible.into()
    }

    pub fn cell(&self, team: u8, x: i32, y: i32) -> FogCell {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return FogCell::Unexplored;
        }
        let Some(state) = self.teams.get(team as usize) else {
            return FogCell::Unexplored;
        };
        let index = y as usize * self.width as usize + x as usize;
        if fog_bit(&state.visible, index) {
            FogCell::Visible
        } else if fog_bit(&state.explored, index) {
            FogCell::Explored
        } else {
            FogCell::Unexplored
        }
    }

    /// R8 texture payload: 0=unexplored, 128=explored, 255=currently visible.
    pub fn texture_bytes(&self, team: u8) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write_texture_bytes(team, &mut bytes);
        bytes
    }

    /// Reuses renderer-owned storage for the R8 fog upload. The visibility
    /// values are identical to `texture_bytes`; only the per-frame allocation
    /// and zero-initialisation are avoided.
    pub fn write_texture_bytes(&self, team: u8, bytes: &mut Vec<u8>) {
        let cell_count = self.width as usize * self.height as usize;
        bytes.resize(cell_count, 0);
        let Some(state) = self.teams.get(team as usize) else {
            bytes.fill(0);
            return;
        };
        let lut = fog_texture_byte_lut();
        for (word_index, (&visible, &explored)) in
            state.visible.iter().zip(&state.explored).enumerate()
        {
            for byte_index in 0..8 {
                let shift = byte_index * 8;
                let visible_byte = ((visible >> shift) & 0xff) as usize;
                let explored_byte = ((explored >> shift) & 0xff) as usize;
                let packed = lut[(visible_byte << 8) | explored_byte].to_le_bytes();
                let start = word_index * 64 + byte_index * 8;
                if start >= cell_count {
                    break;
                }
                let end = (start + packed.len()).min(cell_count);
                bytes[start..end].copy_from_slice(&packed[..end - start]);
            }
        }
    }

    pub fn counts(&self, team: u8) -> [usize; 3] {
        let Some(state) = self.teams.get(team as usize) else {
            return [0; 3];
        };
        let visible = state
            .visible
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum::<usize>();
        let explored = state
            .explored
            .iter()
            .zip(&state.visible)
            .map(|(explored, visible)| (explored & !visible).count_ones() as usize)
            .sum::<usize>();
        let cell_count = self.width as usize * self.height as usize;
        [
            cell_count.saturating_sub(visible + explored),
            explored,
            visible,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visibility_becomes_explored_after_source_moves() {
        let pathing = PathingGrid::new(20, 10, vec![0; 200]);
        let mut fog = FogOfWar::new(&pathing, 2);
        fog.update(
            &pathing,
            &[SightSource {
                team: TEAM_BLUE,
                position: Vec2Fixed::from_ints(3, 5),
                radius: Fixed::from_int(3),
                origin_clearance: Fixed::ZERO,
                enabled: true,
            }],
            0,
        );
        assert_eq!(fog.cell(TEAM_BLUE, 3, 5), FogCell::Visible);
        fog.update(
            &pathing,
            &[SightSource {
                team: TEAM_BLUE,
                position: Vec2Fixed::from_ints(15, 5),
                radius: Fixed::from_int(2),
                origin_clearance: Fixed::ZERO,
                enabled: true,
            }],
            2,
        );
        assert_eq!(fog.cell(TEAM_BLUE, 3, 5), FogCell::Explored);
        assert_eq!(fog.cell(TEAM_RED, 3, 5), FogCell::Unexplored);
    }

    #[test]
    fn authored_vbl_occludes_sight() {
        let mut vision = vec![0; 12 * 8];
        for y in 0..8 {
            vision[y * 12 + 6] = 1;
        }
        let pathing = PathingGrid::from_layers(
            12,
            8,
            Vec2Fixed::ZERO,
            Fixed::from_int(1),
            vec![0; 12 * 8],
            vision,
        );
        let mut fog = FogOfWar::new(&pathing, 2);
        fog.update(
            &pathing,
            &[SightSource {
                team: TEAM_BLUE,
                position: Vec2Fixed::from_ints(3, 4),
                radius: Fixed::from_int(8),
                origin_clearance: Fixed::ZERO,
                enabled: true,
            }],
            0,
        );
        assert_eq!(fog.cell(TEAM_BLUE, 9, 4), FogCell::Unexplored);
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
