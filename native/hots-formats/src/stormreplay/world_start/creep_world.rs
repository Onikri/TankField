//! The world's side of the creep map (`creep.rs`, Base98785 `[0x3653728]`): the terrain words it is seeded from.
//!
//! `[0x35e2a80]` (bounds) / `[0x35e2a90]` (256 x 256 u16, `0xa43920` returns the pair) is zeroed over the map
//! rectangle by `0xa41f20` (from `0x979630` at `0x97a225`; `0x97ab40` = `[0, 0, width, height]`, re-centred on 256
//! cells when larger) and written by the terrain builder `0xb63bc0` through its reader (vtable `0x26ec428`, built by
//! `0xb65cb0`), before `0x97a2db` seeds the creep map from it (`0xaa0920` -> `0xa9d740`):
//! 1. bit 2 where `0x11e5610` accepts a cell (`0xb6483f` -> `0xa42010`) and bit 2 for `Pnb` quarters
//!    (reader slot `+0x40`, `0xb66e20` -> `0xa42010`);
//! 2. bit 0x20 for every cell of the reader area (`0xb66450`: `0, 0, width, height`) whose four subcells of the cliff
//!    grid (right after the cliff pass, before `clear_outside`) are not all `0x01010101` (slot `+0x40`), with a
//!    density write (slot `+0x50`, `0xb66e40` -> `0xaa3170`);
//! 3. per cell of the same area: any bit of the cell attribute `Cda` (layer 6) -> 0x20, else any bit of `Cpl` (layer 5)
//!    -> 0x10 (`0x2034dd0` tests the 8 bits of the cell);
//! 4. per entry of the doodad footprint list, in list order (slot `+0x58`, `0xb66e50` -> `0xa43930`): the cells of the
//!    footprint's `Place` area around the entry's cell, clipped to the bounds, `&= !Negative`, then `|= Positive`
//!    (low 16 bits; layer words `+0x3088` / `+0x2078` of `0x98ae80`).
//!
//! The creep map reads bits 0x10 and 0x20 (`0xa9d740` seeds; `0xa9f250` / `0xa9f910` the blockers); the other bits
//! (1, 2, 0x800) are hashed only into CRC word `+0x44` (`0xa40c50`), which a replay does not hash (`0x987bd0` passes
//! flag 0 in mode 4). Only the bits 0x10 and 0x20 are built here; the rebuild `0xb66ea0` repeats the same OR / AND-OR
//! writes, which leave these bits as they are.
//! The density writes of step 2 go to the density plane (`+0x34`), which nothing of the creep spread reads and the
//! replay does not hash; they are not made.
//!
//! Checked against sim-host (`snapshot_06`, `[0x35e2a90]` at loop 2): the bits 0x10 and 0x20 of every cell.

use super::creep::Rect;
use super::StartupWorld;
use hots_replay_core::navmesh_build::{CellAttributes, CliffLevels, QuarterGrid, GRID_SIDE};

/// The bits of `[0x35e2a90]` this module builds.
pub(super) const CREEP_TERRAIN_BITS: u16 = 0x30;

impl StartupWorld {
    /// The terrain words the creep map is seeded from (bits [`CREEP_TERRAIN_BITS`]), rows of the map rectangle.
    pub(super) fn creep_terrain_cells(&self) -> Result<(Rect, Vec<u16>), String> {
        let sources = self.navmesh_terrain_sources()?;
        let (width, height) = sources.map_size;
        if !(1..=0x100).contains(&width) || !(1..=0x100).contains(&height) {
            return Err(format!("0xa41f20: the {width}x{height} map needs the re-centred 256-cell terrain window"));
        }
        let mut cells = vec![0u16; (width * height) as usize];
        let at = |x: i32, y: i32| (y * width + x) as usize;
        let area = [0, 0, width, height];
        // 2.
        let cliffs = CliffLevels::from_height_map(sources.height_map.as_deref(), width, height);
        let mut grid = QuarterGrid::new();
        grid.bounds = QuarterGrid::bounds_for(area);
        grid.fill_cliffs(area, &cliffs);
        let subcell = |x: i32, y: i32| grid.cells[y as usize * GRID_SIDE + x as usize];
        for y in 0..height {
            for x in 0..width {
                let (sx, sy) = (2 * x, 2 * y);
                if [subcell(sx, sy), subcell(sx + 1, sy), subcell(sx, sy + 1), subcell(sx + 1, sy + 1)]
                    .iter()
                    .any(|&quarters| quarters != 0x0101_0101)
                {
                    cells[at(x, y)] |= 0x20;
                }
            }
        }
        // 3.
        let files: Vec<Option<&[u8]>> = sources.cell_attributes.iter().map(Option::as_deref).collect();
        let attributes = CellAttributes::load(width, height, &files);
        let any = |layer: usize, x: i32, y: i32| {
            (0..4).any(|id| (0..2).any(|sub| attributes.test(layer, x, y, id, sub)))
        };
        for y in 0..height {
            for x in 0..width {
                if any(6, x, y) {
                    cells[at(x, y)] |= 0x20;
                } else if any(5, x, y) {
                    cells[at(x, y)] |= 0x10;
                }
            }
        }
        // 4. The entries of 0xb66970: the position rounded to half cells.
        let half = |value: i32| ((value as u32).wrapping_add(0x400) & 0xffff_f800) as i32;
        for doodad in &self.doodads {
            let Some(link) = self.doodad_footprint_link(doodad)? else { continue };
            let layer = self.footprint_place_layer(link)?;
            let position = [half(doodad.position[0]), half(doodad.position[1])];
            for ([x, y], keep, set) in layer.terrain_masks(position, area) {
                let cell = &mut cells[at(x, y)];
                *cell = (*cell & keep) | set;
            }
        }
        for cell in &mut cells {
            *cell &= CREEP_TERRAIN_BITS;
        }
        Ok((Rect { min: [0, 0], max: [width, height] }, cells))
    }
}

use super::creep::{CreepEvent, CreepFootprint, CreepGame, CreepMap, CreepSource, CreepWorld, SourceCatalog, SourceUnit};
use super::replay_effects::{Context, Effects};
use hots_replay_core::catalog_value::game_time;

/// A `CBehaviorCreepSource` (class 6, constructor `0xb1ccc0`, vtable `0x26e7a40`) of a unit.
#[derive(Clone, Debug)]
pub(super) struct CreepSourceSlot {
    /// Place in the unit's behavior update list (`0xa5a570` order), from the counter the buffs use.
    pub id: u64,
    pub link: String,
    pub source: CreepSource,
    /// The behavior's update time `+0x18`: the base constructor (`0xa953c0` -> `0x989880`) sets the creation loop
    /// plus one while the game steps, and `0xc34920` never moves it, so `0xa5a570` first runs a source made during
    /// a loop's walk in the next loop (sim-host, eternal: the tumor's two sources attached at 774, `0xc34920` with
    /// timer `+0xbc` 0x3000 at 775, the install `0xc33dd0` at 777).
    pub due_from: u32,
}

impl StartupWorld {
    /// `0x97a2db` -> `0xaa0920`: the creep map of the map load. The `CGame` fields are those of the game entry
    /// (`Dflt`, as the other readers of `CGame` in this world take it): `CreepBlendTime` `+0xbc`,
    /// `CreepDecayLimit` `+0xc0`, `CreepDecayTime` `+0xd0`, `CreepDecayWeightMultiplier` / `UnscaledBonus`
    /// `+0xd4` / `+0xd8`, `DensityDecayTime` `+0xe8`, `DensityPersistent` `+0xec`.
    pub(super) fn creep_map(&self) -> Result<CreepMap, String> {
        let (rect, cells) = self.creep_terrain_cells()?;
        let catalog = &self.script_catalog;
        let field = |name: &str| catalog.get("game", "Dflt", name).map_err(|why| format!("CGame.{name}: {why}"));
        let time = |name: &str| {
            let value = field(name)?;
            game_time(value).ok_or_else(|| format!("CGame.{name}: invalid CGameTime {value:?}"))
        };
        let count = |name: &str| {
            let value = field(name)?;
            value.parse::<u32>().map_err(|_| format!("CGame.{name}: invalid count {value:?}"))
        };
        let game = CreepGame {
            blend_time: time("CreepBlendTime")?,
            decay_time: time("CreepDecayTime")?,
            decay_limit: count("CreepDecayLimit")?,
            decay_weight_multiplier: count("CreepDecayWeightMultiplier")?,
            decay_weight_bonus: count("CreepDecayWeightUnscaledBonus")?,
            density_decay_time: time("DensityDecayTime")?,
            density_persistent: field("DensityPersistent")? != "0",
        };
        CreepMap::from_terrain(rect, &cells, game)
    }

    /// `0xc33a80`: the cells of a footprint's `Place` layer with `EPath` bit 4 (`+0x2078`, relative to the cell of
    /// the source's position), and the layer's area (`+0x2068`).
    fn creep_footprint(&self, link: &str) -> Result<CreepFootprint, String> {
        let layer = self.footprint_place_layer(link)?;
        let [x0, y0, x1, y1] = layer.area;
        let mut cells = Vec::new();
        for y in y0..y1 {
            for x in x0..x1 {
                if layer.cells[((y - y0) * (x1 - x0) + (x - x0)) as usize] & 0x10 != 0 {
                    cells.push([x, y]);
                }
            }
        }
        Ok(CreepFootprint { bounds: Rect { min: [x0, y0], max: [x1, y1] }, cells })
    }
}

/// The world as the creep module reads it (`CreepWorld`): the effects engine of the current pass.
struct CreepHost<'e, 'w> {
    effects: &'e mut Effects<'w>,
    game_loop: u32,
    /// `0xb17a60([0x2f72968])`: one game loop (20.12).
    step: i32,
}

impl CreepWorld for CreepHost<'_, '_> {
    fn catalog_field(&self, behavior: &str, field: &str) -> Result<Option<String>, String> {
        Ok(Some(self.effects.catalog.get("behavior", behavior, field)?.to_owned()))
    }

    fn validator_links(&self, behavior: &str, field: &str) -> Result<Vec<String>, String> {
        let (_, layers) = self.effects.catalog.record_layers("behavior", behavior)?;
        Ok(super::ScriptCatalog::array_slots(&layers, field)?
            .values()
            .filter_map(|slot| slot.attribute("value"))
            .filter(|link| !link.is_empty())
            .map(str::to_owned)
            .collect())
    }

    fn footprint_cells(&self, link: &str) -> Result<Option<CreepFootprint>, String> {
        self.effects.view.startup.creep_footprint(link).map(Some)
    }

    /// `0xc352d0` / `0xc34920`:
    /// - eligibility: the unit's `+0x4c > 0`, `+0x3c & 0x10` or `+0x41 & 0x10` (`grid_flags() & 8`) or `+0x39 & 6`
    ///   (dying) make the source ineligible; the slot's disable count `+0x49` stays 0 (no ported writer reaches a
    ///   class-6 slot) and its requirements (`0xa9bcb0`, entry `+0x70`) are refused when the behavior names any;
    /// - building: `0x9bbd70` (`+0x38 & 8`, under construction), which no unit of this world is;
    /// - the clock `0xb17a60(unit + 0x294)` and the creep rate (`0xa58e90` query 5, gated by `+0x156 & 2`): 1.0,
    ///   since a buff with `Modification.TimeScale` or a rate multiplier is refused (`simple_buff`, `unit_speed`);
    /// - loop 0 needs `+0x3a & 8` (birth), not modelled: refused.
    fn source_unit(&self, tag: u32) -> Result<SourceUnit, String> {
        let unit = self.effects.units.get(tag).ok_or("the unit is gone")?;
        if self.game_loop == 0 {
            return Err("loop 0: the birth flag +0x3a & 8 (0xc33dd0) is not modelled".into());
        }
        Ok(SourceUnit {
            position: unit.position,
            owner: unit.owner,
            eligible: unit.grid_flags() & 8 == 0 && unit.is_alive(),
            building: false,
            birth_at_loop_zero: false,
            time_step: self.step,
            creep_rate: 0x1000,
        })
    }

    fn validate_source(&self, link: &str, tag: u32, _owner: u8, _map: &CreepMap) -> Result<bool, String> {
        // 0xc352d0 sets the context flag +0x10 & 2; only the location validators read it.
        if self.effects.catalog.record_layers("validator", link).is_ok_and(|(class, _)| class.starts_with("CValidatorLocation")) {
            return Err(format!("{link}: a location validator with the context flag +0x10 & 2 is not ported"));
        }
        let ctx = Context { caster: tag, source: tag, target: tag, node: 0 };
        self.effects.validate(link, ctx, &mut Default::default())
    }

    fn global_time_step(&self) -> Result<i32, String> {
        Ok(self.step)
    }

    fn random_word(&mut self, stream: usize) -> u32 {
        self.effects.streams[stream].next(self.effects.table)
    }

    /// `0xa9ba20` (a message to the unit's actor, `unit+0x210` -> `0x23aa6d0`) and `0xc33b40` / `0xaa00c0` /
    /// `0xaa23c0` (growth and recession visuals and sounds): presentation only.
    fn creep_event(&mut self, _event: CreepEvent) {}
}

impl Effects<'_> {
    /// Runs `body` with the creep map taken out of the unit pool (the module borrows it beside the world).
    fn with_creep_map<T>(
        &mut self,
        game_loop: u32,
        step: i32,
        body: impl FnOnce(&mut CreepMap, &mut CreepHost<'_, '_>) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut map = std::mem::replace(&mut self.units.creep, Err("the creep map is in use".into()))?;
        let mut host = CreepHost { effects: self, game_loop, step };
        let result = body(&mut map, &mut host);
        self.units.creep = Ok(map);
        result
    }

    /// `0xa57ad0` -> `0xa57760` -> `0xa9ac10` for a `CBehaviorCreepSource`: the class-6 slot (`0xb1ccc0`), its
    /// catalog (`0xc33d10`) and the first tick of the new tail before the attached flag (`0xc34920`).
    pub(super) fn attach_creep_source(&mut self, tag: u32, link: &str, count: u32, game_loop: u32, step: i32)
        -> Result<(), String> {
        if count != 1 || self.units.get(tag).is_some_and(|unit| unit.creep_sources.iter().any(|slot| slot.link == link)) {
            return Err(format!("CBehaviorCreepSource {link:?}: several instances on one unit need 0xa963d0 ordering"));
        }
        let requirements = self.catalog.get("behavior", link, "Requirements").unwrap_or_default();
        if !requirements.is_empty() {
            return Err(format!("CBehaviorCreepSource {link:?}: requirements {requirements:?} (0xa9bcb0) are not ported"));
        }
        let id = self.units.next_buff_id();
        let source = self.with_creep_map(game_loop, step, |map, host| {
            let catalog = SourceCatalog::load(host, link)?;
            CreepSource::attach(tag, catalog, game_loop, map, host)
        })?;
        self.units.get_mut(tag).ok_or("the creep source unit is gone")?.creep_sources.push(CreepSourceSlot {
            id,
            link: link.to_owned(),
            source,
            due_from: self.persistents_start_loop,
        });
        Ok(())
    }

    /// `0xa5a570` -> vt+0x130 (`0xc34920`) of the creep source `id` of `tag`. A pending removal (`+0x78` bit 6, from
    /// `RemoveValidatorArray`) goes through the second walk (`0xc33b00`), which is not ported.
    pub(super) fn tick_creep_source(&mut self, tag: u32, id: u64, game_loop: u32, step: i32) -> Result<(), String> {
        let unit = self.units.get_mut(tag).ok_or("the creep source unit is gone")?;
        let index = unit.creep_sources.iter().position(|slot| slot.id == id).ok_or("the creep source is gone")?;
        let mut slot = unit.creep_sources[index].clone();
        self.with_creep_map(game_loop, step, |map, host| slot.source.tick(game_loop, map, host))?;
        if slot.source.remove_pending {
            return Err(format!("CBehaviorCreepSource {:?}: removal (0xc33b00 / 0xc348a0) is not ported", slot.link));
        }
        self.units.get_mut(tag).ok_or("the creep source unit is gone")?.creep_sources[index] = slot;
        Ok(())
    }

    /// `0x9858fa`: the creep map's tick after the unit and persistent passes (`0xaa23c0`, `0xaa3360`).
    pub(super) fn tick_creep_map(&mut self, game_loop: u32, step: i32) -> Result<(), String> {
        if self.units.creep.is_err() {
            // A map whose creep map could not be built has no creep source either (attaching one needs it).
            return Ok(());
        }
        self.with_creep_map(game_loop, step, |map, host| map.tick(host))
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
