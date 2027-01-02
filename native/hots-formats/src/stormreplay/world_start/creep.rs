//! Base98785, image base 0x7ff6f08f0000. Addresses below are RVAs.
//!
//! Integration order
//! - 0x136f850:0x136f95b -> 0xaa0df0 allocates 0x70480 bytes for [0x3653728].
//!   0x979630 initializes [0x35e2a80] via 0xa41f20 at 0x97a225, the density bounds
//!   via 0xaa3010 at 0x97a257, runs 0xb62810, then seeds the creep map via 0xaa0920 at
//!   0x97a2db. Call CreepMap::from_terrain with the post-load 0xa43920 terrain cells.
//!   This terrain input is a separate 256-stride u16 raster. Its writers include
//!   0xb63bc0:0xb6483f -> 0xa42010 (OR 2), 0xb66e20 -> 0xa42010 (OR authored bits),
//!   0xb66e50 -> 0xa43930 (first AND then OR footprint masks), and full-state
//!   restore 0x970ff0:0x9714ae -> 0xa40ca0. After initialization, forward the
//!   terrain mutations to update_terrain_footprint and 0xb66e40 -> 0xaa3170
//!   density writes to set_density_cell.
//!   0xa9d740 copies terrain bit 5 to creep bit 7 and terrain bit 4 to creep bit 4
//!   only when bit 7 is clear. 0xa9ee50 gives these supported cells permanent support
//!   and creep level 15. 0x97b010 -> 0xaa0f20 / 0xaa3090 clear the map, and
//!   0x986ed0 -> 0xaa2170 frees it. Drop the Rust map at teardown.
//! - At 0xa57ad0 -> 0xa57760 -> 0xa9ac10, allocate the generic behavior slot with class
//!   6's constructor 0xb1ccc0 (dispatch 0xb1d190, vtable 0x26e7a40). Resolve type behavior
//!   deduplication and attach through the holder first. Load SourceCatalog and call
//!   CreepSource::attach in vtable +0x68 (0xc33d10) after base initialization. Bind
//!   holder events 5 and 10 (0xa95650). Existing-slot refresh at vtable
//!   +0x70 (0xa9b720) has an empty class-6 body. Run the creep tick synchronously on attach,
//!   then set behavior +0x78 bit 5. Class tail: +0xb8 installed stage, +0xb9 requested
//!   stage, +0xbc signed timer, +0xc0/0xc4 fixed XY of the installed footprint.
//!   Generic fields include unit +0x38, disable count +0x49, catalog link +0x70 and
//!   flags +0x78 (bit 6 pending remove, bit 0 removing, bit 1 remove from holder).
//! - In unit-list order at 0x9858e3 -> 0x999550 (walk 2) -> 0x999160, call
//!   update_on_creep at 0x9991f7 before orders/behavior updates. Also do this with
//!   force at 0x9ba20c (0x9ba160). At 0x99921b, 0xa5a570 first walks due behaviors
//!   (+0x18 <= loop) and calls vtable +0x130 (0xc34920). Call CreepSource::tick there.
//!   The second walk invokes +0x90 (0xc33b00), which uninstalls flagged sources via
//!   +0x78 (0xc348a0) before unlinking/finalizing the slot. Call detach there and on
//!   explicit holder removal. At event 5 or 10, call unit_event (vtable +0x168,
//!   0xc33d60 takes the immediate stage path). Evaluate RemoveValidatorArray first
//!   and stop at its first failure; then evaluate DisableValidatorArray in array order.
//!   0xc352d0 uses 0xa25bf0 with the unit as caster/target and validator context bit 1.
//! - At 0x9858fa call CreepMap::tick after the unit and persistent passes, before
//!   0xaed480 and phase 1 (0x98594d). It executes 0xaa23c0 before 0xaa3360. Generic
//!   pool recycling 0xa9b400 follows phase 1 at 0x9859ab, then 0x987bd0 at 0x985a0b.
//! - At 0xc75ef0 (class 0x11, 0xc751c0 resolves WhichLocation) call validate_location
//!   with the resolved location and vision query. At 0xa486b0 resolve mover Flags.Creep
//!   and use mover_allows for the point check at 0xa44010 and the creep bit merged
//!   into the per-cell path flags by 0xa41590 (called at 0xa44ad2 in 0xa44200).
//! - Call add_footprint_blockers at 0x990d50:0x9910eb (0xaa14d0) and
//!   remove_footprint_blockers at 0x9976a0:0x997897 (0xaa1b80), with the
//!   resolved old/new transformed masks. 0x9941c0:0x99431b (0xaa3100)
//!   adds the density footprint and 0x9976a0 (0xaa3280) removes it before
//!   removing blockers. Call update_density_footprint at those sites.
//!
//! Catalog and runtime inputs
//! - catalog-schema-98785.json class offsets +0x90 and core BehaviorData.xml:
//!   Delay +0xa0 and Period +0xa4 default 0 CGameTime (20.12 loops, seconds * 16),
//!   Build +0x1c0, Start +0x1c8, Birth +0x1d0 and Grown +0x1d8 default empty links,
//!   DisableValidatorArray +0x1e0 and RemoveValidatorArray +0x1f8 default empty arrays.
//!   zagaradata.xml resolves the tumor's Delay to 0.25, Period to 0.125, its Start/Birth
//!   to Footprint1x1ZagaraCreepSourceStart, its Grown to Footprint1x1ZagaraCreepSourceGrown,
//!   and its removal validator to ZagaraDoesNotHaveNydusNetwork. Build is empty.
//!   Give the module the compiled creep/place mask (0xc33dd0 and 0xc34920 read
//!   footprint +0x2068 bounds and +0x2078 DWORDs, stride 32, bit 4). The engine
//!   catalog footprint loader/row orientation remains a host input.
//! - 0xc352d0 reads unit +0x4c (signed >0), +0x3c & 0x10, +0x41 & 0x10,
//!   +0x39 & 6, and the generic behavior eligibility check 0xa9bcb0/0xa9bd50.
//!   Unit +0x3a bit 3 selects Birth at loop zero. 0x9bbd70 selects stage 1
//!   from unit +0x38 bit 3. For the timer, supply the already evaluated
//!   0xb17a60 unit clock (+0x294 or [0x2f3d450] under +0x3b bit 5) and
//!   the type-5 Creep rate from 0xa58e90 (default 1.0, gate unit +0x156 bit 1).
//!   The global clock input is 0xb17a60([0x2f72968]).
//! - CGame schema and core GameData.xml: BlendTime +0xbc default 0, stock 1.
//!   DecayLimit +0xc0 defaults to 5. DecaySound +0xc8 and GrowSound +0xe0
//!   default empty. DecayTime +0xd0 has no schema default, stock 1.05. Weights
//!   +0xd4/+0xd8 default 0/0, stock 2/2. DensityDecayTime +0xe8 and
//!   DensityPersistent +0xec default 0. The host resolves these values for CreepGame.
//! - 0x99a660 selects Radius or DeadRadius (CUnit +0x180/+0x184, cache +0xf0/+0xf4,
//!   default 0) according to unit +0x39 & 6. The eligibility byte comes from
//!   0x99fd40 on the unit type selected by unit +0x3a bit 2. Loop staggering is
//!   (loop - (unit +0x10 tag >> 22)) & 3. OnCreep is unit +0x40 & 8.
//!   Cache +0xa0 AttackSpeedMultiplierCreep (CUnit +0x130, default 1) feeds
//!   0xb92440. Cache +0x5c/+0x70/+0x84 (CUnit +0xec/+0x100/+0x114, default
//!   0) feed 0xaa7e10/+0xaa7d00/0xaa7f20 in that order. These update vital
//!   regen, via unit +0x25c/+0x264/+0x260 then 0xadd810 channels 3/7/11.
//!   Movement uses SpeedBonusCreep and SpeedMultiplierCreep (CUnit +0x128/+0x12c,
//!   cache +0x98/+0x9c, defaults 0/1) in unit_speed at its existing fixed-point
//!   multiply and add sites. CMover.Flags.Creep is cached +0xa0 bit 4, default 0.
//! - 0xc75ef0: WhichPlayer +0x120 (SEffectWhichPlayer.Value defaults to 0/Origin),
//!   Find +0x130 constructor default 0, overridden to 1 in core ValidatorData.xml.
//!   RadiusBonus +0x134 defaults to 0. WhichLocation +0xb8 inherits TargetPoint
//!   from core ValidatorData.xml. The caller owns location resolution, result
//!   code +0x98, and 0xa41ab0 / 0x9b1770 visibility including shrub and footprint.
//!
//! Writers, draw order and CRC
//! - Creep byte +0x1c: low nibble level, 0x10 has support, 0x20/0x40 have
//!   creep below/above in storage row order, 0x80 blocks spreading. The support
//!   u16 plane +0x1002c uses the low 15 bits for overlapping sources and bit 15
//!   for permanent support. Auxiliary u16 planes at +0x3003c/+0x5004c track
//!   blocking and permitting footprint counts (0xa9f250 / 0xa9f0a0 add,
//!   0xa9f910 / 0xa9f660 remove).
//! - 0xc33dd0 -> 0xa9d690 -> 0xa9eb80 drops old support, then
//!   0xa9d520 -> 0xa9e6e0 adds new support and seeds the center through
//!   0xaa2040. Start is the initial growth mask and Birth substitutes at loop
//!   zero. The low nibble marks the cells that have actually grown.
//! - 0xaa00c0 draws stream 6 (0xb61e60 -> 0x1f1cf40) for the selection branch.
//!   Bit 0 clear uses most neighbors (0xa9e320); set uses nearest to the mask
//!   bounds midpoint (0xa9e100). Both scan y then x and draw for each new best
//!   and tie, including count 1. A successful primary cell is written first,
//!   then 0xa9df00 picks a second cell with the fewest neighbors (minimum 2),
//!   drawing for each new best and tie. Initial seed fill repeats this entire
//!   call through its final failed selection and has fractional level 1 unless
//!   it is the loop-zero Birth branch. 0xc34920 issues one call per elapsed
//!   Period (at most one per tick), using Build in stage 1 or Grown in stage 2.
//! - 0xaa23c0 first blends via 0xaa04d0, then every 16 active ticks shuffles
//!   columns and rows (15 draws each, 0x1f1d800), then scans for recession.
//!   It draws only for a fully grown unsupported cell below the neighbor
//!   limit (inclusive) with weight >1. One or more overlapping live sources
//!   supply support until the last contribution is dropped. It then fades
//!   once the global scan selects it. Galaxy write 0x209ad50 invokes 0xaa10f0
//!   or 0xaa1830 and also has an RNG-bearing growth path. Its independent
//!   radius and permanent-support operations fail via CreepMap::galaxy_set_creep.
//! - 0x9708a0 at 0x9709a1 hashes +0x30 via 0xa9cc10: three u32 scales, four
//!   i32 bounds, 65536 u8 cells, then three copies of four i32 bounds and
//!   65536 u16 cells each, i32 blend timer, two 16-byte permutations, three
//!   u32 (permutation step, scan row, scan rate), 256 u32 blend counts, u32 flags.
//!   +0x34 at 0x9709bd / 0xaa2910: u32 flags, four i32 bounds, 65536 u16
//!   density cells and 256 u32 row counts. +0x44 at 0x970a34 / 0xa40c50:
//!   four i32 bounds and 65536 u16 terrain words including row padding.
//!   All little endian, CRC-32 initial register all ones, complement on store.
//!   CreepMap::crc_words covers these three calls. Two shared words also
//!   carry creep state:
//!   - +0x1c, 0x970934 -> 0xb61c40: two u32 header words followed by the two
//!     15-stream banks of {u32 accumulator, u32 packed indices}. Stream 6
//!     begins 56 bytes into the input, or 176 in the backup bank. Use the
//!     host's RngSync serializer and update the bank selected by 0xb61e60.
//!   - +0x68, 0x970c11 -> 0xa94bd0 -> 0xa93b30 / 0xa94e10: two u32
//!     pool header words [0x364f670]/[0x364f674], then each slot's
//!     u32 +0x10, u16 +0x14, u16 +0x16 in index order. Occupied slots add
//!     u16 catalog index (0x5edb50), then +0x118 virtual hash (class 6 is
//!     0xb1dab0 -> 0xc33730). Its common prefix via 0xa93f90 is u32 +0x18,
//!     u8 +0x49, 17 u16 from +0x4a, resolved catalog u16 and 5-bit selector
//!     as u8 (0x201d4c0), 4 bytes +0x78, u32 +0x7c, u8 +0x80 and common
//!     +0x88 list serializer (0xb770f0). Append CreepSource::crc_tail there.
//!     The class-tail bytes are +0xb8 u8, +0xb9 u8, +0xbc i32, +0xc0 i32,
//!     +0xc4 i32. Shared bookkeeping follows the slots: pool u16 +0,
//!     u32 +8, seven u16 +0xc/+2/+0xe/+4/+0x10/+6/+0x12, then 0xa94e10
//!     hashes the u32 behavior-index group count. Each group has 16 buckets.
//!     Each bucket contributes its slot tags (u32 per node in chain order)
//!     and one u32 zero after the chain.
//!   - The RNG and pool serializers belong to the host. A missing pool
//!     prefix must fail with `CBehaviorCreepSource CRC +0x68: needs 0xa93b30 behavior pool`.
//!   - The shared unit word +0x8c (0xb6db80 -> 0xb683a0 -> 0xb687d0) reads
//!     12 raw bytes at unit +0x38, including the OnCreep bit at byte 8 in
//!     that span, then reads the regen accumulators +0x25c/+0x260/+0x264
//!     as three successive u32s later in the unit serializer. The rest of
//!     that serializer requires the host's whole unit and pool state.
//!     Use `CUnit.OnCreep CRC +0x8c: needs 0xb687d0 full unit serializer`
//!     when the other unit inputs are unavailable.
//!
//! Evidence: all calls, fields, branches and write order above come from the
//! Base98785 image (Zword and instruction disassembly, including partial
//! c34920/c33dd0) unless attributed to schema/XML. The X-ray w31longe has
//! unchanged stream 6 through loop 776, then 41 draws at loop 777 and 10 at
//! loop 779 measured with the image RNG table. The isolated growth case
//! matches stream consumption through loop 781 with the XML mask and the
//! observed starting stream. The X-ray reports +0x30/+0x34 as
//! zero and +0x44 as dde35888 throughout these loops, with no raw spans for
//! those keys in crc_inputs. Tests cover local behavior; reader outputs and
//! the map serializers have no direct live differential comparison here.

#[path = "creep_grid.rs"]
mod grid;
#[path = "creep_readers.rs"]
mod readers;
#[cfg(test)]
#[path = "creep_tests.rs"]
mod tests;

pub use grid::{CreepGame, CreepMap};
pub use readers::*;

use hots_replay_core::catalog_value::game_time;

pub type Point = [i32; 2];
const STREAM: usize = 6;

/// 0x993680 / 0xc33a80. Cell coordinates, with exclusive maxima.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub min: Point,
    pub max: Point,
}

impl Rect {
    /// 0x993680 / 0xa9e100 clip before any cells are enumerated.
    fn intersect(self, other: Self) -> Self {
        Self {
            min: std::array::from_fn(|i| self.min[i].max(other.min[i])),
            max: std::array::from_fn(|i| self.max[i].min(other.max[i])),
        }
    }

    /// 0xaa0400 checks both min and exclusive max.
    fn contains(self, point: Point) -> bool {
        (0..2).all(|axis| self.min[axis] <= point[axis] && point[axis] < self.max[axis])
    }

    /// 0xa9e100 / 0xaa04d0 iterate x inside y.
    fn cells(self) -> impl Iterator<Item = Point> {
        (self.min[1]..self.max[1])
            .flat_map(move |y| (self.min[0]..self.max[0]).map(move |x| [x, y]))
    }
}

/// 0xc33a80 and 0xaa00c0. Resolved footprint bounds and set bit-4 cells,
/// relative to the source's floor(position). Preserve the engine bounds even for sparse masks.
#[derive(Clone, Debug)]
pub struct CreepFootprint {
    pub bounds: Rect,
    pub cells: Vec<Point>,
}

impl CreepFootprint {
    /// 0xc33a80 reads a 32 x 32 mask at footprint +0x2078. Index safety and engine order.
    fn prepare(&mut self, field: &str) -> Result<(), String> {
        let Rect { min, max } = self.bounds;
        if (0..2).any(|axis| !(0..=32).contains(&max[axis].wrapping_sub(min[axis])))
            || self.cells.iter().any(|&cell| !self.bounds.contains(cell))
        {
            return Err(format!(
                "CBehaviorCreepSource.{field}: needs 0xc33a80 compiled footprint bounds/cells"
            ));
        }
        self.cells.sort_unstable_by_key(|&[x, y]| (y, x));
        self.cells.dedup();
        Ok(())
    }
}

/// 0xc33dd0, 0xc34920, 0xc348a0 and 0xaa23c0 callbacks. These carry the engine
/// signal order to the host. A cell coordinate describes the tile, without terrain height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreepEvent {
    Requested { unit: u32, active: bool },
    Installed { unit: u32, active: bool },
    GrowthVisual { cell: Point, already_attached: bool },
    GrowthSound(Point),
    RecessionStarted(Point),
    Receded(Point),
}

/// 0xc352d0 / 0xc34920 resolved per-unit inputs. Clock values are 20.12.
#[derive(Clone, Copy, Debug)]
pub struct SourceUnit {
    pub position: Point,
    pub owner: u8,
    pub eligible: bool,
    pub building: bool,
    pub birth_at_loop_zero: bool,
    pub time_step: i32,
    pub creep_rate: i32,
}

/// Host inputs read by 0xc352d0, 0xc33dd0, 0xc34920, and 0xaa23c0.
pub trait CreepWorld {
    /// 0xa57760 resolves the inherited behavior catalog link before class dispatch.
    /// None means an explicitly absent inherited value after resolving the record.
    fn catalog_field(&self, behavior: &str, field: &str) -> Result<Option<String>, String>;

    /// 0xa25bf0 reads the resolved link array in catalog order, skipping null entries.
    fn validator_links(&self, behavior: &str, field: &str) -> Result<Vec<String>, String>;

    /// 0xc33dd0 uses the compiled footprint cache (0x98c460). None means a resolved null link.
    fn footprint_cells(&self, link: &str) -> Result<Option<CreepFootprint>, String>;

    /// 0xc352d0 and 0xc34920 resolve the holder (+0x38), position, build state and clock.
    fn source_unit(&self, tag: u32) -> Result<SourceUnit, String>;

    /// 0xc352d0 -> 0xa25bf0. Evaluate with the holder unit as caster and target and
    /// validation context +0x10 bit 1 set, even for an authored WhichPlayer.
    fn validate_source(
        &self,
        link: &str,
        tag: u32,
        owner: u8,
        map: &CreepMap,
    ) -> Result<bool, String>;

    /// 0xb17a60([0x2f72968]), read only once the grid has been activated.
    fn global_time_step(&self) -> Result<i32, String>;

    /// 0xb61e60 -> 0x1f1cf40. Use the actual synchronized stream shared by the world.
    fn random_word(&mut self, stream: usize) -> u32;

    /// 0xa9ba20, 0xc33b40, 0xaa00c0, 0xaa23c0 and 0xaa04d0 event sites.
    fn creep_event(&mut self, event: CreepEvent);
}

/// 0xc34920 fields at entry+0xa0/+0xa4 and 0xc33dd0 links at entry+0x1c0..+0x1f8.
#[derive(Clone, Debug)]
pub struct SourceCatalog {
    delay: i32,
    period: i32,
    build: Option<CreepFootprint>,
    start: Option<CreepFootprint>,
    birth: Option<CreepFootprint>,
    grown: Option<CreepFootprint>,
    disable: Vec<String>,
    remove: Vec<String>,
}

impl SourceCatalog {
    /// 0xa57760 / 0xc33dd0 / 0xc34920. Resolve once before allocating a live class-6 slot.
    pub fn load(world: &impl CreepWorld, id: &str) -> Result<Self, String> {
        let field = |name| {
            world.catalog_field(id, name).map_err(|why| {
                format!("CBehaviorCreepSource {id}.{name}: needs 0xc34920 catalog field ({why})")
            })
        };
        let time = |name| {
            let value = field(name)?.unwrap_or_else(|| "0".into());
            game_time(&value).ok_or_else(|| {
                format!("CBehaviorCreepSource {id}.{name}: needs 0xc34920 CGameTime ({value:?})")
            })
        };
        let footprint = |name| {
            let Some(link) = field(name)?.filter(|link| !link.is_empty()) else {
                return Ok(None);
            };
            let mut mask = world.footprint_cells(&link).map_err(|why| {
                format!(
                    "CBehaviorCreepSource {id}.{name}: needs 0xc33dd0 footprint {link:?} ({why})"
                )
            })?;
            if let Some(mask) = mask.as_mut() {
                mask.prepare(name)?;
            }
            Ok::<_, String>(mask)
        };
        let validators = |name| {
            world.validator_links(id, name).map_err(|why| {
                format!("CBehaviorCreepSource {id}.{name}: needs 0xc352d0 validator array ({why})")
            })
        };
        Ok(Self {
            delay: time("Delay")?,
            period: time("Period")?,
            build: footprint("Build")?,
            start: footprint("Start")?,
            birth: footprint("Birth")?,
            grown: footprint("Grown")?,
            disable: validators("DisableValidatorArray")?,
            remove: validators("RemoveValidatorArray")?,
        })
    }
}

/// 0xc33dd0 stores the installed stage at +0xb8 and 0xc34920 stores the pending one at +0xb9.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SourceStage {
    Inactive = 0,
    Build = 1,
    Grown = 2,
}

/// 0xb1ccc0 / 0xc34920. The generic behavior slot, holder order and pool are host-owned.
#[derive(Clone, Debug)]
pub struct CreepSource {
    pub unit: u32,
    pub installed: SourceStage,
    pub requested: SourceStage,
    pub timer: i32,
    pub position: Point,
    pub remove_pending: bool,
    catalog: SourceCatalog,
    attached: bool,
}

impl CreepSource {
    /// 0xb1ccc0 then 0xc33d10. Tick the new tail before setting the attached flag.
    pub fn attach(
        unit: u32,
        catalog: SourceCatalog,
        game_loop: u32,
        map: &mut CreepMap,
        world: &mut impl CreepWorld,
    ) -> Result<Self, String> {
        let mut source = Self {
            unit,
            installed: SourceStage::Inactive,
            requested: SourceStage::Inactive,
            timer: 0,
            position: [0; 2],
            remove_pending: false,
            catalog,
            attached: false,
        };
        source.tick(game_loop, map, world)?;
        source.attached = true;
        Ok(source)
    }

    /// 0xc352d0. Returns the requested stage and the deferred removal decision.
    fn eligibility(
        &self,
        unit: SourceUnit,
        map: &CreepMap,
        world: &impl CreepWorld,
    ) -> Result<(SourceStage, bool), String> {
        if !unit.eligible {
            return Ok((SourceStage::Inactive, false));
        }
        for (validators, field, remove) in [
            (&self.catalog.remove, "RemoveValidatorArray", true),
            (&self.catalog.disable, "DisableValidatorArray", false),
        ] {
            for link in validators.iter().filter(|link| !link.is_empty()) {
                if !world.validate_source(link, self.unit, unit.owner, map).map_err(|why| {
                    format!("CBehaviorCreepSource.{field} {link:?}: needs 0xc352d0 validator result ({why})")
                })? {
                    return Ok((SourceStage::Inactive, remove));
                }
            }
        }
        Ok((
            if unit.building {
                SourceStage::Build
            } else {
                SourceStage::Grown
            },
            false,
        ))
    }

    /// 0xc34920. One call for this behavior in 0xa5a570's due-behavior walk.
    pub fn tick(
        &mut self,
        game_loop: u32,
        map: &mut CreepMap,
        world: &mut impl CreepWorld,
    ) -> Result<(), String> {
        let unit = world.source_unit(self.unit).map_err(|why| {
            format!(
                "CBehaviorCreepSource unit {}: needs 0xc34920 unit state ({why})",
                self.unit
            )
        })?;
        let (stage, remove) = self.eligibility(unit, map, world)?;
        self.check_position(unit, map)?;
        self.remove_pending |= remove;
        if self.requested != stage {
            let active = stage != SourceStage::Inactive;
            if active || self.installed == SourceStage::Inactive {
                world.creep_event(CreepEvent::Requested {
                    unit: self.unit,
                    active,
                });
            }
            if active {
                self.timer = self.timer.wrapping_add(self.catalog.delay);
            }
            self.requested = stage;
        }
        if self.position != unit.position {
            self.install(SourceStage::Inactive, unit, game_loop, map, world);
        }
        self.position = unit.position;
        if self.timer > 0 {
            let rate = if self.installed == SourceStage::Inactive {
                unit.creep_rate
            } else {
                fixed_mul(map.time_scales[2], unit.creep_rate)
            };
            self.timer = self.timer.wrapping_sub(fixed_mul(rate, unit.time_step));
        }
        if self.timer <= 0 {
            self.install(stage, unit, game_loop, map, world);
            if self.installed != SourceStage::Inactive {
                self.timer = self.timer.wrapping_add(self.catalog.period);
                if let Some(mask) = self.installed_mask() {
                    let mut changed = Vec::new();
                    grow(map, world, self.position, mask, 1, true, &mut changed);
                    if self.installed == SourceStage::Grown {
                        changed.sort_unstable_by_key(|&[x, y]| (y, x));
                        for cell in changed {
                            world.creep_event(CreepEvent::GrowthVisual {
                                cell,
                                already_attached: true,
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// 0xc33d60. Events 5 and 10 force an immediate installed-stage update.
    pub fn unit_event(
        &mut self,
        event: u32,
        game_loop: u32,
        map: &mut CreepMap,
        world: &mut impl CreepWorld,
    ) -> Result<(), String> {
        if !matches!(event, 5 | 10) {
            return Ok(());
        }
        let unit = world.source_unit(self.unit).map_err(|why| {
            format!(
                "CBehaviorCreepSource unit {}: needs 0xc33d60 unit state ({why})",
                self.unit
            )
        })?;
        let (stage, _) = self.eligibility(unit, map, world)?;
        self.check_position(unit, map)?;
        self.install(stage, unit, game_loop, map, world);
        Ok(())
    }

    /// 0xc33b00 -> 0xc348a0. Call before deleting the generic slot, including explicit removal.
    pub fn detach(&mut self, map: &mut CreepMap, world: &mut impl CreepWorld) {
        if self.installed == SourceStage::Inactive && self.requested != SourceStage::Inactive {
            world.creep_event(CreepEvent::Requested {
                unit: self.unit,
                active: false,
            });
        }
        if self.installed != SourceStage::Inactive {
            self.drop_support(map);
            self.installed = SourceStage::Inactive;
            self.requested = SourceStage::Inactive;
            self.timer = 0;
            world.creep_event(CreepEvent::Installed {
                unit: self.unit,
                active: false,
            });
        }
    }

    /// 0xa94bd0 -> 0xa93b30 -> vtable +0x118 -> 0xc33730 at CRC word +0x68.
    /// Append to the base behavior bytes produced by 0xa93f90.
    pub fn crc_tail(&self) -> [u8; 14] {
        let mut bytes = [0; 14];
        bytes[0] = self.installed as u8;
        bytes[1] = self.requested as u8;
        bytes[2..6].copy_from_slice(&self.timer.to_le_bytes());
        bytes[6..10].copy_from_slice(&self.position[0].to_le_bytes());
        bytes[10..14].copy_from_slice(&self.position[1].to_le_bytes());
        bytes
    }

    /// 0xa9d520 / 0xaa2040 directly address the seed cell. Check before changing state or drawing.
    fn check_position(&self, unit: SourceUnit, map: &CreepMap) -> Result<(), String> {
        let cell = unit.position.map(|axis| axis >> 12);
        if !map.contains(cell) {
            return Err(format!(
                "CBehaviorCreepSource position {cell:?}: needs 0xa9d520 seed outside active map"
            ));
        }
        Ok(())
    }

    /// 0xc33dd0 selects Build for stage 1 and Grown for stage 2.
    fn installed_mask(&self) -> Option<&CreepFootprint> {
        match self.installed {
            SourceStage::Inactive => None,
            SourceStage::Build => self.catalog.build.as_ref(),
            SourceStage::Grown => self.catalog.grown.as_ref(),
        }
    }

    /// 0xc33dd0 -> 0xa9d690 -> 0xa9eb80 drops one reference per old footprint cell.
    fn drop_support(&self, map: &mut CreepMap) {
        if let Some(mask) = self.installed_mask() {
            let origin = self.position.map(|axis| axis >> 12);
            for &relative in &mask.cells {
                let cell = translate(relative, origin);
                if map.contains(cell) {
                    map.change_support(cell, false);
                }
            }
        }
    }

    /// 0xc33dd0. Install support, seed the center, then fill the initial mask.
    fn install(
        &mut self,
        stage: SourceStage,
        unit: SourceUnit,
        game_loop: u32,
        map: &mut CreepMap,
        world: &mut impl CreepWorld,
    ) {
        if self.installed == stage {
            return;
        }
        if self.installed == SourceStage::Inactive {
            world.creep_event(CreepEvent::Installed {
                unit: self.unit,
                active: true,
            });
        } else {
            self.drop_support(map);
        }
        self.installed = stage;
        if stage == SourceStage::Inactive {
            self.requested = stage;
            self.timer = 0;
            world.creep_event(CreepEvent::Installed {
                unit: self.unit,
                active: false,
            });
            return;
        }
        self.position = unit.position;
        let birth = stage == SourceStage::Grown && game_loop == 0 && unit.birth_at_loop_zero;
        let masks = if stage == SourceStage::Build {
            self.catalog.build.as_ref().map(|mask| (mask, mask))
        } else {
            match (
                &self.catalog.grown,
                &self.catalog.start,
                &self.catalog.birth,
            ) {
                (Some(grown), Some(start), Some(birth_mask)) => {
                    Some((grown, if birth { birth_mask } else { start }))
                }
                _ => None,
            }
        };
        let Some((support, initial)) = masks else {
            return;
        };
        let origin = self.position.map(|axis| axis >> 12);
        for &relative in &support.cells {
            let cell = translate(relative, origin);
            if map.contains(cell) {
                map.change_support(cell, true);
            }
        }
        if map.blocked(origin) {
            return;
        }
        let level = if birth { 15 } else { 1 };
        let mut changed = Vec::new();
        if map.growth_cell(origin) {
            map.set_level(origin, level);
            changed.push(origin);
        }
        while grow(
            map,
            world,
            self.position,
            initial,
            level,
            false,
            &mut changed,
        ) {}
        changed.sort_unstable_by_key(|&[x, y]| (y, x));
        let changed_bounds = Rect {
            min: translate(support.bounds.min, origin),
            max: translate(support.bounds.max, origin),
        };
        for cell in changed
            .into_iter()
            .filter(|&cell| changed_bounds.contains(cell))
        {
            world.creep_event(CreepEvent::GrowthVisual {
                cell,
                already_attached: self.attached,
            });
        }
    }
}

/// 0xc33a80 / 0xaa00c0 add the fixed position's integer part to the mask coordinates.
fn translate([x, y]: Point, [dx, dy]: Point) -> Point {
    [x.wrapping_add(dx), y.wrapping_add(dy)]
}

/// 0xc34920 / 0xaa23c0 multiply signed 20.12 values before shifting.
fn fixed_mul(a: i32, b: i32) -> i32 {
    ((i64::from(a) * i64::from(b)) >> 12) as i32
}

/// 0xaa00c0 with 0xa9e100 / 0xa9e320 and 0xa9df00. The second scan sees the first write.
fn grow(
    map: &mut CreepMap,
    world: &mut impl CreepWorld,
    position: Point,
    mask: &CreepFootprint,
    level: u8,
    play_sound: bool,
    changed: &mut Vec<Point>,
) -> bool {
    let nearest = world.random_word(STREAM) & 1 != 0;
    let origin = position.map(|axis| axis >> 12);
    let center = [
        origin[0]
            .wrapping_mul(2)
            .wrapping_add(mask.bounds.min[0])
            .wrapping_add(mask.bounds.max[0])
            / 2,
        origin[1]
            .wrapping_mul(2)
            .wrapping_add(mask.bounds.min[1])
            .wrapping_add(mask.bounds.max[1])
            / 2,
    ];
    let Some(primary) = select_growth(map, world, origin, mask, |cell, neighbors| {
        if nearest {
            if neighbors == 0 {
                return None;
            }
            let dx = center[0].wrapping_sub(cell[0]);
            let dy = center[1].wrapping_sub(cell[1]);
            Some(dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)))
        } else {
            (neighbors > 0).then_some(-(neighbors as i32))
        }
    }) else {
        return false;
    };
    map.set_level(primary, level);
    changed.push(primary);
    if play_sound {
        world.creep_event(CreepEvent::GrowthSound(primary));
    }
    if let Some(secondary) = select_growth(map, world, origin, mask, |_, neighbors| {
        (neighbors >= 2).then_some(neighbors as i32)
    }) {
        map.set_level(secondary, level);
        changed.push(secondary);
    }
    true
}

/// 0xa9e100 / 0xa9e320 / 0xa9df00. Reservoir draw for every accepted best or tied candidate.
fn select_growth(
    map: &CreepMap,
    world: &mut impl CreepWorld,
    origin: Point,
    mask: &CreepFootprint,
    score: impl Fn(Point, u32) -> Option<i32>,
) -> Option<Point> {
    let mut best = i32::MAX;
    let mut count = 0;
    let mut chosen = None;
    for cell in mask.cells.iter().map(|&cell| translate(cell, origin)) {
        if !map.growth_cell(cell) {
            continue;
        }
        let Some(score) = score(cell, map.neighbors(cell)).filter(|&score| score <= best) else {
            continue;
        };
        if score < best {
            best = score;
            count = 0;
        }
        count += 1;
        if (u64::from(world.random_word(STREAM)) * count) >> 32 == 0 {
            chosen = Some(cell);
        }
    }
    chosen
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
