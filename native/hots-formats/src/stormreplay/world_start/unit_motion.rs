//! Ground movement of the probe world (wave 9): the navigation manager `[0x3c9ae68]` with its mesh B, and the
//! check of that mesh against an engine recording.
//!
//! The order chain (`SCmdEvent` -> `0xb7ff30`), the ground mover `0xb816f0` (`hots_replay_core::ground_mover`) and
//! the crowd pass `0xb855b0` plug in here.

use super::galaxy_world::SearchView;
use super::unit_pool::{Unit, UnitPool};
use super::unit_speed::{unit_speed, UnitSpeed};
use hots_replay_core::engine_math::{mul, normalize, sqrt};
use hots_replay_core::galaxy_runtime::ScriptEvent;
use hots_replay_core::ground_mover::{ground_move_with_contacts, point_target, AvoidanceSearch, MoverInfo, MoverWorld};
use hots_replay_core::navmesh_query::NavLayer;
use hots_replay_core::navmesh_slide::{crowd_slide, SlideResult};
use hots_replay_core::unit_facing::step_facing;
use hots_replay_core::navmesh_layer::LayerDesc;
use hots_replay_core::navmesh_path::PathStats;
use hots_replay_core::navmesh_planner::Unported;
use hots_replay_core::unit_grid::{CircleSearch, SEARCH_LIMIT};
use super::{catalog_enum_name, scalar, StartupWorld};
use hots_replay_core::catalog_value::{fangle, fangle_rate, game_acceleration, game_speed, game_time, parse_fixed};
use hots_replay_core::navmesh::NavMesh;
use hots_replay_core::navmesh_build::{NavManager, UnitFootprint};
use hots_replay_core::navmesh_layer::LayerTable;
use hots_replay_core::navmesh_path::Ring;
use hots_replay_core::navmesh_planner::{PlannerUnit, PointCodec};
use std::collections::{BTreeMap, BTreeSet};

/// The `CUnit` record fields the ground mover, the repath and the crowd pass read, at their offsets in the record
/// (`catalog-schema-98785.json`, the registration code of `0x15fe200`). The unit's type link object
/// (`[unit + 0x18] & ~0x1f`) holds the same record at `+0x90`: its `+0xdc` / `+0xdf` are `FlagArray` (`+0x4c`) bytes 0
/// and 3, its `+0x5dc` is `InnerRadiusSafetyMultiplier` (`+0x54c`).
pub struct MoverType {
    /// `[[link & ~0x1f] + 0x70][link & 0x1f]`, the first 0x2b0 bytes (`PlannerUnit::type_obj`).
    pub record: Vec<u8>,
    /// `InnerRadiusSafetyMultiplier` (record `+0x54c`, link `+0x5dc`): the path request scale.
    pub path_scale: u32,
    /// `FlagArray[Movable]` (EUnitFlag 2, link `+0xdc & 4`).
    pub movable: bool,
    /// `FlagArray[TurnBeforeMove]` (EUnitFlag 31, link `+0xdf & 0x80`).
    pub turn_before_move: bool,
    /// `CMover.PathMode` of `CUnit.Mover` (`EPathMode`; the mover link `+0x1d8` object `+0x9c` = record `+0xc`).
    pub path_mode: i32,
}

impl StartupWorld {
    fn collision_mask(&self, unit_type: &str) -> Result<u32, String> {
        let mut collide = 0u32;
        for bit in 0..32 {
            let Some(name) = catalog_enum_name("EUnitCollide", bit) else { break };
            if self.unit_indexed_flag(unit_type, "Collide", name)? {
                collide |= 1 << bit;
            }
        }
        Ok(collide)
    }

    fn overlap_kind(&self, unit: &super::unit_pool::Unit) -> Result<u32, String> {
        // 0xa7a360 reads CUnit.OverlapIndex only with collision on.
        if suppresses_collision(unit) { return Ok(0); }
        let name = self.unit_catalog.lookup(&unit.unit_type, |r| scalar(r, "OverlapIndex"))
            .map_err(|e| e.to_string())?.unwrap_or("None");
        super::catalog_enum_value("EOverlapKind", name)
            .ok_or_else(|| format!("unknown CUnit.OverlapIndex {name}"))
    }

    /// [`MoverType`] of a unit type. Radii other than `Radius` must be whole multiples of 1/16 (the rounding of the
    /// catalog validation `0x9a2af0` is ported for `Radius` only, see `validated_radius`), else fail closed.
    pub(super) fn mover_type(&self, unit_type: &str, radius: u32) -> Result<MoverType, String> {
        let (record, path_scale) = self.mover_record(unit_type, radius)?;
        let mover = self
            .unit_catalog
            .lookup(unit_type, |record| scalar(record, "Mover"))
            .map_err(|error| error.to_string())?
            .ok_or("unit has no mover catalog link")?;
        Ok(MoverType {
            record,
            path_scale,
            movable: self.unit_flag(unit_type, "Movable")?,
            turn_before_move: self.unit_flag(unit_type, "TurnBeforeMove")?,
            path_mode: self.mover_path_mode(mover)?,
        })
    }

    /// The record bytes and the path scale of [`MoverType`].
    fn mover_record(&self, unit_type: &str, radius: u32) -> Result<(Vec<u8>, u32), String> {
        let field = |name: &'static str, default: &'static str| -> Result<String, String> {
            Ok(self
                .unit_catalog
                .lookup(unit_type, |record| scalar(record, name))
                .map_err(|error| error.to_string())?
                .unwrap_or(default)
                .to_owned())
        };
        let parsed = |name: &'static str, default: &'static str, parse: fn(&str) -> Option<i32>| {
            let text = field(name, default)?;
            parse(&text).ok_or_else(|| format!("CUnit {unit_type:?} {name} {text:?} does not parse"))
        };
        let mut record = vec![0u8; 0x2b0];
        let mut put = |offset: usize, value: i32| record[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        // Defaults: the CUnit constructor values of catalog_defaults_generated.rs.
        let collide = self.collision_mask(unit_type)?;
        put(0x48, collide as i32);
        let speed = parsed("Speed", "0", game_speed)?;
        put(0x90, speed);
        put(0x98, parsed("SpeedBonusCreep", "0", game_speed)?);
        put(0x9c, parsed("SpeedMultiplierCreep", "1", parse_fixed)?);
        let acceleration = parsed("Acceleration", "0", game_acceleration)?;
        put(0xa4, acceleration);
        // 0x9a2af0 (0x9a2b7a..0x9a2b8c): Deceleration <= 0 takes Acceleration.
        let deceleration = parsed("Deceleration", "0", game_acceleration)?;
        put(0xa8, if deceleration <= 0 { acceleration } else { deceleration });
        put(0xac, parsed("LateralAcceleration", "0", game_acceleration)?);
        put(0xb0, parsed("StationaryTurningRate", "0", fangle_rate)?);
        put(0xb4, parsed("TurningRate", "0", fangle_rate)?);
        put(0xf0, radius as i32);
        // CUnit constructor 0x618f6b initializes the slide override to fixed -1.
        // 0xc89c29 then selects the live or dead inner radius. Zero would
        // switch to a point query even on movers with a collision volume.
        put(0x100, parsed("MeshCollisionRadius", "-1", parse_fixed)?);
        for (offset, name) in [(0xf4, "DeadRadius"), (0xf8, "InnerRadius"), (0xfc, "DeadInnerRadius")] {
            let value = parsed(name, "0", parse_fixed)?;
            if value & 0xff != 0 {
                return Err(format!("CUnit {unit_type:?} {name} {value:#x}: needs the radius rounding of 0x9a2af0"));
            }
            put(offset, value);
        }
        // StationaryStepAngle (+0x2a8, CFangle, constructor 0) and StationaryStepTime (+0x2ac, CGameTime, no
        // constructor value in the schema): 0x999360 reads the time only when the angle is positive.
        let step_angle = parsed("StationaryStepAngle", "0", fangle)?;
        put(0x2a8, step_angle);
        if step_angle > 0 {
            let time = self
                .unit_catalog
                .lookup(unit_type, |record| scalar(record, "StationaryStepTime"))
                .map_err(|error| error.to_string())?
                .ok_or_else(|| format!("CUnit {unit_type:?} StationaryStepTime: needs the CUnit constructor value (0x588960)"))?;
            put(0x2ac, game_time(time).ok_or_else(|| format!("CUnit {unit_type:?} StationaryStepTime {time:?}"))?);
        }
        let path_scale = parsed("InnerRadiusSafetyMultiplier", "0", parse_fixed)? as u32;
        Ok((record, path_scale))
    }

    /// `CMover.PathMode` (`EPathMode`, record `+0xc`) of a mover link, through the catalog defaults.
    fn mover_path_mode(&self, mover: &str) -> Result<i32, String> {
        // An omitted PathMode is the record constructor's 0 (`0x626190` CMover, `0x6260d0` CMoverAvoid, ... write
        // qword 0 at +0xc), which `catalog_defaults_generated` carries.
        let name = self.script_catalog.get("mover", mover, "PathMode")?;
        self.script_catalog
            .field_int("mover", mover, "PathMode", name)
            .filter(|value| (0..6).contains(value))
            .ok_or_else(|| format!("CMover {mover:?} PathMode {name:?} is not an EPathMode value"))
    }

    /// The navigation manager after the map load: the terrain mesh `0xa845a0` (A, regions copied from B), then each
    /// placed unit's dynamic footprint into B (`0xa7c430`, unit index order; `navmesh_build`'s
    /// `manager_rebuild_replay_bit_exact` proves this load bit-exact; after the first manager tick
    /// [`NavManager::tick`] mesh B and the counter equal replay_join's recording before loop 68, `navq/meshB_68.bin`,
    /// `--navmesh-b-check`). Static unit footprints (`0xa7b4c0`)
    /// fail closed in [`Self::navmesh_unit_footprints`].
    pub fn navmesh_manager(&self) -> Result<NavManager, String> {
        let sources = self.navmesh_terrain_sources()?;
        let footprints = self.navmesh_unit_footprints()?;
        let mut manager = NavManager::new();
        manager.reset_terrain(&sources);
        for footprint in &footprints {
            manager.insert_dynamic(footprint);
        }
        Ok(manager)
    }
}

/// Compares mesh B of [`StartupWorld::navmesh_manager`] with an engine mesh in [`NavMesh::load_live_bytes`] form;
/// returns the manager's change counter and the first differing byte, if any.
pub fn mesh_b_matches(manager: &NavManager, recorded: &[u8]) -> Result<Option<usize>, String> {
    let mut engine = NavMesh::new();
    if !engine.load_live_bytes(recorded) {
        return Err("recorded mesh does not load".into());
    }
    let ours = manager.dynamic_mesh.live_bytes();
    let theirs = engine.live_bytes();
    Ok(if ours == theirs {
        None
    } else {
        Some(ours.iter().zip(&theirs).position(|(a, b)| a != b).unwrap_or(ours.len().min(theirs.len())))
    })
}

/// The point codec of the probe: variant 14 with key 0 and a zero table. The engine seeds `[[0x3388ae0]]` and the
/// table `0x32c1c90` from the time at start-up (`0x2d4b10`, `0x30a3a0`), and every sync hasher and every decision
/// of `0xb83810` / `0xb7ff30` / `0xb816f0` reads decoded points only (brief 15 C, `.codex-local/briefs/15/codec.md`),
/// so any self-consistent codec gives the same simulation.
pub fn probe_codec() -> PointCodec {
    PointCodec { variant: 14, key: 0, table: vec![0; 4096] }
}

/// `0xa41d80(query, type, null)` with `0xa47ba0`'s flags (`+0x34`), for a unit type without a footprint: bit 0
/// the mover's `PlacementArray` (`0xa486b0`), bit 6 `FlagArray[Buried]`, bits 4 and 5 when the type has no mover or
/// a Ground one (`PathMode` 0); `+0x30` = `0x16b000`, the other points and the ignored unit unset.
pub(super) struct PlacementQuery {
    pub point: [i32; 2],
    pub flags: u16,
    pub range: i32,
    /// `+0x10`: the point whose island and cliff level a candidate must share; the searched point when unset
    /// (0x7fffffff) or outside the map.
    pub anchor: Option<[i32; 2]>,
    /// `+0x28`: the unit the search does not look at.
    pub ignore: Option<u32>,
}

impl PlacementQuery {
    pub(super) fn for_type(world: &StartupWorld, unit_type: &str, point: [i32; 2]) -> Result<Self, String> {
        let kind = world.mover_type(unit_type, world.unit_grid_shape(unit_type)?.0)?;
        let mut flags = 0u16;
        if world.mover_requires_creep(unit_type)? {
            flags |= 1;
        }
        if world.unit_flag(unit_type, "Buried")? {
            flags |= 0x40;
        }
        if kind.path_mode == 0 {
            flags |= 0x30;
        }
        Ok(Self { point, flags, range: 0x16b000, anchor: None, ignore: None })
    }

    /// `0xa41d80` with a unit: the type's flags, where `0xa47a50` keeps the island and cliff tests (0x30) only
    /// when the unit's mover walks too.
    pub(super) fn for_type_at(world: &StartupWorld, unit_type: &str, unit: &str, point: [i32; 2]) -> Result<Self, String> {
        let mut query = Self::for_type(world, unit_type, point)?;
        if world.mover_type(unit, world.unit_grid_shape(unit)?.0)?.path_mode != 0 {
            query.flags &= !0x30;
        }
        Ok(query)
    }
}

/// `0xa42030`: the offsets `[0x35d64b0]` of the placement search, `(b0, b1, b0^2 + b1^2)` for every `x <= y` with
/// `x^2 + y^2 <= 0x3f01` as `(y, x)` and, when `x != y` and both are non-zero, `(x, y)`, then sorted by the
/// squared length, `b1`, `b0`.
fn placement_offsets() -> &'static [(u8, u8)] {
    static OFFSETS: std::sync::OnceLock<Vec<(u8, u8)>> = std::sync::OnceLock::new();
    OFFSETS.get_or_init(|| {
        let mut entries = Vec::new();
        for x in 0u32.. {
            if 2 * x * x > 0x3f01 {
                break;
            }
            for y in x.. {
                let d = x * x + y * y;
                if d > 0x3f01 {
                    break;
                }
                entries.push((d, y as u8, x as u8));
                if y != x && y != 0 && x != 0 {
                    entries.push((d, x as u8, y as u8));
                }
            }
        }
        entries.sort_by_key(|&(d, b0, b1)| (d, b1, b0));
        entries.into_iter().map(|(_, b0, b1)| (b0, b1)).collect()
    })
}

/// `0xa427f0(&point, radius, mask, 0x10, null, null)`: the units of a circle search round the point (`0x9a8450`,
/// ordered by `0x9a9bd0`, `+0x44` = 1 dropping zero radii) that collide (`mask & (record +0x48)`), are not placed
/// (`+0x38 & 0x40`), not quiet (`0xb7df30`) nor gone (`+0x39 & 8`); the first one closer than its radius (`+0xf4`
/// while dying, `0x828f80`) `- 0x100 + radius` moves the point to its edge plus 4 (`0xa42430` with its facing when
/// they coincide). `None`: no unit in the way.
fn place_among_units(world: &StartupWorld, units: &UnitPool, p: [i32; 2], radius: i32, mask: u32, ignore: Option<u32>)
    -> Result<Option<[i32; 2]>, String> {
    if mask == 0 || radius < 0x100 {
        return Ok(None);
    }
    let search = CircleSearch::new(p, radius, units.grid_max_radius());
    let mut candidates = units.circle_candidates(&search, map_size(world), SEARCH_LIMIT);
    candidates.sort_unstable_by_key(|(_, e)| (search.distance_key(*e), std::cmp::Reverse(e.unit_index())));
    for (other, element) in candidates {
        if element.radius == 0 || ignore == Some(other) {
            continue;
        }
        let body = units.get(other).ok_or("stale placement body")?;
        if mask & world.collision_mask(&body.unit_type)? == 0 || body.grid_flags() & 2 != 0
            || suppresses_collision(body) || body.lifecycle_flags & 8 != 0 {
            continue;
        }
        let distance = body.grid_radius() as i32 - 0x100 + radius;
        let mut offset = delta(p, body.position);
        if len_sq(offset) >= i64::from(distance).pow(2) {
            continue;
        }
        if normalize(&mut offset) == 0 {
            offset = super::polar_offset(world.sin_table.as_ref().ok_or("no placement sine table")?,
                body.facing as u32, 4096);
        }
        return Ok(Some(std::array::from_fn(|i| body.position[i] + mul(offset[i], distance + 4))));
    }
    Ok(None)
}

/// The inputs of the ground layer `0xa84f50` and the slide mask `0xc89b60` that come from the world, not from the
/// mover (`.codex-local/briefs/w9state/unit_state.md`, Q1 and Q2), read again before every crowd pass:
/// - `alliance`: `[0x35a2060 + 4 * owner]`, row 7 of the alliance table B that `0x9a6bc0` keeps as the transpose of
///   table A (`[0x35a1c50 + 0x40 * kind + 4 * player]`): the players whose kind 7 has the owner;
/// - `player_blocks`: `0xa84f50` on the owner's record `0x9bad60`: type (`+0x1d`) 2, or type 1 with the unit type's
///   `FlagArray[AIForceTactical]` (`+0xe1 & 4`) and the record's bit 0 clear or bit 9 set (`None`: bit 9 has no
///   source in this world);
/// - `hostile_bit`: unit `+0x30` bit 16, the type's `Attributes[Heroic]` (`0x99bde0`, `0x99c120`);
/// - `flags_14f`: unit `+0x14f` bits 2 and 3, the behavior states `SuppressGateAccess` (57) and
///   `SuppressGateEnforcement` (58) of the enabled stacks (`+0x148` bits 58 and 59).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Hypothesis {
    pub alliance: u32,
    pub player_blocks: Option<bool>,
    pub hostile_bit: bool,
    pub flags_14f: u8,
}

impl Hypothesis {
    /// `+0x14f` bits 2 and 3 of a unit.
    pub(super) fn gate_flags(unit: &Unit) -> u8 {
        let state = |name: &str| unit.buffs.values().flatten().any(|s| s.state == 0 && s.flags.get(name) == Some(&true));
        (if state("SuppressGateAccess") { 4 } else { 0 }) | (if state("SuppressGateEnforcement") { 8 } else { 0 })
    }
}

/// One run of a mover under a [`Hypothesis`], with its own copy of the state the run writes: the manager (meshes),
/// the layer slots and the query ring.
#[derive(Clone)]
struct Variant {
    hypothesis: Hypothesis,
    layer: LayerDesc,
    manager: NavManager,
    layers: LayerTable,
    ring: Ring,
    unit: PlannerUnit,
}


/// A running move order (`order` object, vtable `0x26ea890`): its command sequence (`+0x78`), its target (`+0x40`)
/// and the byte `0xb7ff30` returned (`+0x89`).
#[derive(Clone, Copy, Debug)]
struct MoveOrder {
    /// Only user commands have a command manager for target updates.
    command: Option<(u8, u32)>,
    /// The command index `+0x38` (`cmd+8`): 0 Move, 3 the AI's acquiring move (`0x1d75490`). The smart and
    /// script paths give 0; `0xb98300` builds class `0x26ea890` for both.
    index: u8,
    // User orders preserve the transmitted point, including its height.
    target_z: Option<i32>,
    target: (i32, i32),
    token: u8,
}

/// The head of a unit's order queue (`unit + 0x130`, `0xb18e50` walks it).
pub(in super::super) enum QueueHead<'a> {
    Move(&'a str),
    Cast(&'a cast::CastOrder),
    Morph,
}

/// The state of one walk over the movers ([`Motion::begin_walk`]).
pub(super) struct Walk {
    map: [i32; 2],
    max_radius: u32,
    rects: [[i32; 4]; 2],
    /// Units of a type with ForceCollisionCheck.
    forced: BTreeSet<u32>,
    neighbours: BTreeMap<u32, Neighbour>,
}

impl Walk {
    fn other_forced(&self, tag: u32) -> bool {
        self.forced.iter().any(|&other| other != tag)
    }
}

/// One unit's ground-mover state.
pub(super) struct Mover {
    kind: MoverType,
    variants: Vec<Variant>,
    order: Option<MoveOrder>,
    /// A `CAbilEffectTarget` order (`cast.rs`); exclusive with `order`.
    cast: Option<cast::CastOrder>,
    /// A move order behind a cast head that `0xb8b790` kept (`+0x20 |= 8`, see `Motion::cast_head_kept`): made
    /// (`0xb18b60`) and queued (`0xb8d030`) but not started, so its `token` is unset; `0xb8bfb0(unit, 1)` starts it
    /// when the cast leaves the head (`Motion::start_queued_move`).
    queued: Option<MoveOrder>,
    /// A cast order behind the cast head (`+0x20` bit 1): the head took its command (`Motion::head_takes_queue`).
    /// Made (`0xba9e10`) and queued (`0xb18980`) but not started.
    queued_cast: Option<cast::CastOrder>,
    /// The target of the last `0xb7ff30` (`+0xa8`).
    aim: (i32, i32),
    /// The unit flies as a missile (`unit_motion/flight.rs`): the move it was making.
    flight: Option<flight::SavedMove>,
    /// The link of the unit's `CAbilMove` (`0xb976d0` puts its `+0x28` into the smart command, index 0). A
    /// Movable unit without that ability (a summoned structure) still moves in the crowd, but takes no move order.
    abil: Option<String>,
    /// The facing the unit got from the last move pass (or its creation): another one was set by an effect.
    facing: i32,
}

impl Mover {
    /// The move ability of a mover that has (or had) a move order.
    fn abil(&self) -> &String {
        self.abil.as_ref().expect("move orders are refused without a CAbilMove")
    }
}

/// A command manager (`0xbf5790`, vtable `0x26edd30`) of a user's command sequence: its target (`+0x18`) and the
/// active byte `+0x58`.
struct CommandManager {
    target: (i32, i32),
    target_z: i32,
    player: u8,
    active: bool,
}

/// The navigation manager `[0x33aae68]`, which the crowd pass and the effects' location tests share.
pub(super) type Pathing = std::rc::Rc<std::cell::RefCell<NavManager>>;

/// `0xa79f10(manager, id, &point)` with the manager's own layer id `+0x388` (`0xa780e0`): the region of the point's
/// triangle in mesh B (`0xa7cfe0`, hinted) through the classes of the special layer (`+0x390 +0x14`), an `EPathingType`.
pub(super) fn pathing_type(pathing: &Pathing, [x, y]: [i32; 2]) -> u8 {
    use hots_replay_core::navmesh_layer::{build_layer, default_layer, LayerMesh};
    let mut layer = default_layer();
    build_layer(&mut layer, &LayerDesc { kind: 0, mesh: LayerMesh::Dynamic, ..LayerDesc::new() });
    let mesh = &mut pathing.borrow_mut().dynamic_mesh;
    let triangle = mesh.locate_hinted(x, y);
    layer.bytes[0x14 + usize::from(mesh.region(triangle))]
}

/// The ground-movement state of the probe world, built at the first order.
pub(super) struct Motion {
    /// The manager after the map load and its first tick: each new variant starts from a copy.
    manager: Pathing,
    codec: PointCodec,
    movers: BTreeMap<u32, Mover>,
    managers: BTreeMap<(u8, u32), CommandManager>,
    /// The users that sent an `SCmdEvent` this loop (`0x1326750` drops a second one).
    commanded: BTreeSet<u8>,
    /// Trigger events raised since the runtime last looked: (registering native, what raised it). The engine builds
    /// each only when a script listens (`0xa3b000`; the event ids of the natives: 0x37 `UnitBecomesIdle`, 0x3b
    /// `UnitOrder`, 0x3c `UnitAbility`, 0x11 `DialogControl`, read from their `0xa38ab0` calls).
    pub trigger_events: Vec<(ScriptEvent, String)>,
    /// The units whose position the pass wrote, in its order (each then joins the region tracker's candidates
    /// through `0xb4bad0`, as `0x998810` / `0x9962c0` do after the position write `0x99b360`); `true` for a unit
    /// whose morph changed its abilities (`0x9b9cb0` -> `0xb4b980`), which leaves the region lists first.
    pub moved_units: Vec<(u32, bool)>,
    /// The placement placeholders of the cast orders (CRC word `+0x100`).
    pub(super) placeholders: super::placeholder_pool::PlaceholderPool,
    /// The channel records `0xbad210` gave back in a cancel that ran without the effect pools: freed by the world
    /// right after the command.
    pub(super) freed_channels: Vec<u32>,
    /// The running `CAbilMorph` orders (`morph.rs`) by unit.
    morphs: BTreeMap<u32, morph::MorphOrder>,
    /// The automatic morph abilities of the unit types seen so far.
    automatic_abils: BTreeMap<String, Vec<String>>,
}

impl Motion {
    /// 0x20660b0 -> 0xa780e0 -> 0xa73a10. The manager's +0x388
    /// selects its special layer at +0x390, built by 0xa73780 on mesh B.
    pub(super) fn pathing_passable(&mut self, point: (i32, i32)) -> bool {
        use hots_replay_core::navmesh_layer::{build_layer, default_layer, LayerMesh};
        let desc = LayerDesc { kind: 0, mesh: LayerMesh::Dynamic, ..LayerDesc::new() };
        let mut layer = default_layer();
        build_layer(&mut layer, &desc);
        hots_replay_core::navmesh_query::point_passable(&mut self.manager.borrow_mut().dynamic_mesh, &layer, point)
    }

    /// `0xa43bd0(&point, query)`: the placement search of a unit type without a footprint (`0xa44200` without
    /// `0x99fd40`). Candidates: the point, then for each offset of [`placement_offsets`] (`[0x35d64b0]`, scaled
    /// by the type's `Radius`, `x = b1 * r`, `y = -b0 * r`) its four quarter turns `(x, y) -> (-y, x)`, at most
    /// `0x316f` offsets and never farther than `query.range` from the point. A candidate inside the area
    /// (`0x980ca0`), on the same cliff level (flag 0x20, `0xb663d0`) and island (flag 0x10, `0xa7a020`) is tested
    /// by the clearance on mesh B (`0xa426f0`, unless the mover flies) and by the units (`0xa427f0`); a unit in
    /// the way moves it, at most 10 times and within `Radius` of the candidate. `None`: no place (result 0x1d).
    pub(super) fn search_placement(&self, world: &StartupWorld, units: &UnitPool, unit_type: &str,
        query: &PlacementQuery) -> Result<Option<[i32; 2]>, String> {
        search_placement(&self.manager, world, units, unit_type, query)
    }
}

/// The search of [`Motion::search_placement`] on the navigation manager.
pub(super) fn search_placement(pathing: &Pathing, world: &StartupWorld, units: &UnitPool, unit_type: &str,
    query: &PlacementQuery) -> Result<Option<[i32; 2]>, String> {
    use hots_replay_core::navmesh_layer::{build_layer, default_layer, LayerMesh};
    let kind = world.mover_type(unit_type, world.unit_grid_shape(unit_type)?.0)?;
    let radius = i32_at(&kind.record, 0xf0);
    let inner = i32_at(&kind.record, 0xf8);
    // 0xa43c5b: the collision mask, none with query flag 4.
    let mask = if query.flags & 4 == 0 { i32_at(&kind.record, 0x48) as u32 } else { 0 };
    if query.flags & 0xa != 0 {
        return Err(format!("0xa43bd0: placement flags {:#x} need the player checks (0x9b1cb0, 0x640b50)", query.flags));
    }
    // 0xa43f80: the type's FlagArray[Buried] (link +0xdf & 0x10) tests the cell map [0x3653754]; 0xa43f20: a
    // mover requiring Creep (0xa486b0) tests the cell nibbles of [0x3653728].
    if world.unit_flag(unit_type, "Buried")? {
        return Err("0xa43bd0: Buried placement needs the cell map [0x3653754]".into());
    }
    if world.mover_requires_creep(unit_type)? {
        return Err("0xa43bd0: a mover requiring Creep needs the creep cell map [0x3653728]".into());
    }
    let [width, height] = map_size(world);
    let inside = |p: [i32; 2]| (p[0] as u32) < (width as u32) << 12 && (p[1] as u32) < (height as u32) << 12;
    let start = query.point;
    let range_sq = i64::from(query.range).pow(2);
    let offsets = placement_offsets();
    let mut layer = default_layer();
    build_layer(&mut layer, &LayerDesc { kind: 0, mesh: LayerMesh::Dynamic, ..LayerDesc::new() });
    // 0xa43c90: the island of the start (flag 0x10, 0 skips the test), 0xa43cb6: its cliff level (flag 0x20).
    let anchor = query.anchor.filter(|&anchor| inside(anchor)).unwrap_or(start);
    let island = if query.flags & 0x10 != 0 { island_at(pathing, anchor) } else { 0 };
    let cliffs = if query.flags & 0x20 != 0 { Some(world.cell_cliff_levels()?) } else { None };
    let start_level = cliffs.as_ref().map(|c| c.level(anchor[0] >> 12, anchor[1] >> 12));
    let mut offset = [0i32, 0];
    let mut step = 2u32;
    loop {
        step += 1;
        if step >> 2 >= 0x316f {
            return Ok(None);
        }
        offset = if step & 3 == 0 {
            let (b0, b1) = offsets[(step >> 2) as usize];
            [i32::from(b1) * radius, -i32::from(b0) * radius]
        } else {
            [-offset[1], offset[0]]
        };
        let candidate = [start[0] + offset[0], start[1] + offset[1]];
        if len_sq(delta(candidate, start)) > range_sq {
            return Ok(None);
        }
        let mut p = candidate;
        let mut retries = 10;
        loop {
            if !inside(p) {
                break;
            }
            if let (Some(cliffs), Some(level)) = (&cliffs, start_level) {
                if level != 0 && (level as i32) < 0x7fffffff
                    && (cliffs.level(p[0] >> 12, p[1] >> 12) as i32 - level as i32).abs() >= 0x1000 {
                    break;
                }
            }
            if island != 0 && island_at(pathing, p) != island {
                break;
            }
            if kind.path_mode != 4 && !placement_clearance(pathing, &layer, &mut p, inner) {
                break;
            }
            match place_among_units(world, units, p, radius, mask, query.ignore)? {
                None => return Ok(Some(p)),
                Some(next) => p = next,
            }
            if retries == 0 {
                break;
            }
            retries -= 1;
            if len_sq(delta(p, candidate)) >= i64::from(radius).pow(2) {
                break;
            }
        }
    }
}

/// `0xa7a020(mgr, &point)`: the island of the point, the component label (`+0x48c42`) of its triangle in mesh A
/// (`0xa7cfe0`, hinted) through the identity table `+0x4cc42`.
fn island_at(pathing: &Pathing, p: [i32; 2]) -> u16 {
    let mut manager = pathing.borrow_mut();
    let tri = manager.static_mesh.locate_hinted(p[0], p[1]);
    manager.labels[tri as usize]
}

/// `0xa426f0(&point, radius, layer id)` on the manager's `+0x388` layer: the point's triangle is passable;
/// with a radius above 1/16 the point must be pushable to the radius (`0xa78a30`) and to
/// `max(radius + 0x100, 0x700)`, each push that succeeds without moving refusing; the first push's point is
/// kept.
fn placement_clearance(pathing: &Pathing, layer: &NavLayer, p: &mut [i32; 2], radius: i32) -> bool {
    use hots_replay_core::navmesh_query::{point_passable, push_to_clearance};
    let mesh = &mut pathing.borrow_mut().dynamic_mesh;
    let at = (p[0], p[1]);
    if !point_passable(mesh, layer, at) {
        return false;
    }
    if radius <= 0x100 {
        return true;
    }
    let (moved, first) = push_to_clearance(mesh, layer, at, radius);
    if moved && first == at {
        return false;
    }
    let (moved, wider) = push_to_clearance(mesh, layer, at, (radius + 0x100).max(0x700));
    if moved && wider == at {
        return false;
    }
    *p = [first.0, first.1];
    true
}

impl Motion {
    /// Ground placement for 0x1cf81f0. Check the center, then quarter-turns
    /// of the shortest grid offsets in 0xa43bd0, scaled by the unit radius.
    pub(super) fn pace_destination(&mut self, world: &StartupWorld, units: &UnitPool, tag: u32,
        point: [i32; 2]) -> Result<[i32; 2], String> {
        use hots_replay_core::navmesh_layer::{build_layer, default_layer, LayerMesh};
        use hots_replay_core::navmesh_query::{point_passable, push_to_clearance};
        let unit = units.get(tag).ok_or("missing pacing unit")?;
        let radius = unit.radius() as i32;
        let mask = world.collision_mask(&unit.unit_type)?;
        let mut layer = default_layer();
        build_layer(&mut layer, &LayerDesc { kind: 0, mesh: LayerMesh::Dynamic, ..LayerDesc::new() });
        let mesh = &mut self.manager.borrow_mut().dynamic_mesh;
        let origin = (point[0], point[1]);
        if point_passable(mesh, &layer, origin) { return Ok(point); }
        let mut retries = 10;
        for (x, y) in [(0, -1), (1, -1), (0, -2), (1, -2), (2, -1), (2, -2)] {
            for (dx, dy) in [(x, y), (-y, x), (-x, -y), (y, -x)] {
                let candidate = [origin.0 + dx * radius, origin.1 + dy * radius];
                let mut p = (candidate[0], candidate[1]);
                loop {
                    if !point_passable(mesh, &layer, p) { break; }
                    // 0xa426f0 accepts a pushed point only if the second,
                    // wider clearance query can also find room.
                    let (changed, q) = push_to_clearance(mesh, &layer, p, radius);
                    if changed && q == p { break; }
                    let (changed, wider) = push_to_clearance(mesh, &layer, p, (radius + 0x100).max(0x700));
                    if changed && wider == p { break; }
                    // 0xa427f0 tests the first overlapping body in grid order,
                    // including the pacing unit itself. A full-radius push
                    // abandons this candidate instead of following it farther.
                    let search = CircleSearch::new([q.0, q.1], radius, units.grid_max_radius());
                    let mut correction = None;
                    for (other, _) in units.circle_candidates(&search, map_size(world), SEARCH_LIMIT) {
                        let body = units.get(other).ok_or("stale placement body")?;
                        let distance = radius + body.radius() as i32 - 0x100;
                        let mut offset = delta([q.0, q.1], body.position);
                        if body.grid_flags() & 2 != 0 || !body.is_alive() || suppresses_collision(body)
                            || len_sq(offset) >= i64::from(distance).pow(2)
                            || mask & world.collision_mask(&body.unit_type)? == 0 { continue; }
                        if normalize(&mut offset) == 0 {
                            // 0xa42430 uses the overlapping body's facing at zero distance.
                            offset = super::polar_offset(world.sin_table.as_ref().ok_or("no placement sine table")?,
                                body.facing as u32, 4096);
                        }
                        correction = Some(std::array::from_fn(|i| body.position[i] + mul(offset[i], distance + 4)));
                        break;
                    }
                    let Some(next) = correction else { return Ok([q.0, q.1]) };
                    if retries == 0 { break; }
                    retries -= 1;
                    if len_sq(delta(next, candidate)) >= i64::from(radius).pow(2) { break; }
                    p = (next[0], next[1]);
                }
            }
        }
        Err("0xa43bd0: wider placement search required".into())
    }

    /// `0x9976a0` -> `0xb66170` -> `0xa82f80`: a placed unit leaves the pathing. Every copy of the manager (each
    /// mover variant keeps one) takes the same removal.
    pub(super) fn remove_footprint(&mut self, footprint: &UnitFootprint) {
        self.manager.borrow_mut().remove_dynamic(footprint);
        for variant in self.movers.values_mut().flat_map(|m| m.variants.iter_mut()) {
            variant.manager.remove_dynamic(footprint);
        }
    }

    /// `0xb855b0` -> `0xa847e0`: the manager's tick at the start of the crowd pass. `footprints` are the units with
    /// `+0x38 & 0x40` in unit-list order (`0xb66660`).
    fn tick_managers(&mut self, footprints: &[UnitFootprint]) {
        self.manager.borrow_mut().tick(footprints);
        for variant in self.movers.values_mut().flat_map(|m| m.variants.iter_mut()) {
            variant.manager.tick(footprints);
        }
    }

    /// 0xb62060 exits after the manager generation and layer id in replay mode.
    pub(super) fn navigation_input(&self) -> hots_replay_core::sync_checksum::subsystems::Input<'_> {
        let manager = self.manager.borrow();
        hots_replay_core::sync_checksum::subsystems::Input::Navigation(manager.counter, manager.word_388)
    }

    /// Final movement after all crowd rounds, for offline comparison with the next tick.
    pub(super) fn velocity(&self, tag: u32) -> Option<[i32; 2]> {
        self.movers.get(&tag).map(|m| vel(&m.variants[0].unit))
    }

    /// Movement state `+0xa3` and velocity `+0x74` from the mover bytes kept for
    /// the hsim snapshot. Units without mover bytes report state 0 / zero velocity.
    pub(super) fn state_velocity(&self, tag: u32) -> Option<(u8, [i32; 2])> {
        self.movers.get(&tag).map(|m| {
            let unit = &m.variants[0].unit;
            (unit.u8(0xa3), vel(unit))
        })
    }

    pub(super) fn velocities(&self) -> BTreeMap<u32, [i32; 2]> {
        self.movers.iter().map(|(&tag, m)| (tag, vel(&m.variants[0].unit))).collect()
    }

    /// 0x2054380: copy the current smart move, including a retargeted point.
    pub(super) fn script_order(&self, tag: u32, slot: u32) -> Option<(&str, u8, Option<[i32; 2]>)> {
        let mover = self.movers.get(&tag)?;
        if let Some(cast) = &mover.cast {
            if slot == 0 {
                return Some((&cast.abil, cast.index, cast.target.map(Into::into)));
            }
        }
        let order = match slot {
            0 => mover.order?,
            1 if mover.cast.is_some() => mover.queued?,
            _ => return None,
        };
        Some((mover.abil(), order.index, Some(order.target.into())))
    }

    pub(super) fn point_order(&self, tag: u32) -> Option<(&str, [i32; 2])> {
        let mover = self.movers.get(&tag)?;
        let (x, y) = mover.order?.target;
        Some((mover.abil(), [x, y]))
    }

    // Only command-manager targets populate the move ability's location.
    /// While a cast runs, the point of the move order it removed (`CastOrder::held_move_point`).
    pub(super) fn command_point(&self, tag: u32) -> Option<(&str, [i32; 3])> {
        let mover = self.movers.get(&tag)?;
        let ((x, y), z) = match (mover.order, &mover.cast) {
            (Some(order), _) => (order.target, order.target_z),
            (None, Some(cast)) => cast.held_move_point?,
            (None, None) => return None,
        };
        Some((mover.abil(), [x, y, z?]))
    }

    /// `0x1d75490`'s view of the single order (`0xa54790` = 1, `0x9b8860`): ability, command index (`+0x38`),
    /// `cmd+9` (`+0x39`: 1 for a smart move, 0 for script and AI commands) and target.
    pub(super) fn move_command(&self, tag: u32) -> Option<(&str, u8, u8, [i32; 2])> {
        let mover = self.movers.get(&tag)?;
        let order = mover.order?;
        let (x, y) = order.target;
        Some((mover.abil(), order.index, u8::from(order.command.is_some()), [x, y]))
    }

    /// The head of the unit's queue `+0x130` (`None`: an empty queue): `Ok` the ability of its running move order,
    /// `Err` a cast or morph order, whose `AutoQueueId` handling (`0xb8c340`) is not ported; only a reader of the head
    /// ([`order_validator_links`] with an `AutoQueueId`) refuses it.
    /// `None`: an empty queue; `Move`: its running move order; `Cast`: a cast head (`0xb8c340` checks its
    /// [`AutoQueueId`] against a new order); `Morph`: a morph order (`0xbbf370`).
    pub(in super::super) fn queue_head(&self, tag: u32) -> Option<QueueHead<'_>> {
        if self.morphs.contains_key(&tag) {
            return Some(QueueHead::Morph);
        }
        let mover = self.movers.get(&tag)?;
        if let Some(cast) = &mover.cast {
            return Some(QueueHead::Cast(cast));
        }
        mover.order.map(|_| QueueHead::Move(mover.abil()))
    }

    /// `0x9b5370(unit, head, ..)`: the acquire level of the head of the queue `+0x130`, its `vt+0x48`, or with an
    /// empty queue the type's DefaultAcquireLevel (`+0xf4`, `EAcquireLevel`); 0 (None) scans nothing. A move or morph
    /// order (`0xb18480`) asks for 1. A cast order (`0xba0780`) asks for its `+0x25` once a scan has set `+0x24` (only with
    /// a found target, which the port does not reach), else for 1, except in Finish (`+0x90` = 6) with no order
    /// behind it in the queue (`0xbb0360`), where it asks for the type's level.
    pub(super) fn acquire_level(&self, startup: &StartupWorld, tag: u32, unit_type: &str) -> Result<i32, String> {
        let default = || {
            let value = startup.script_catalog.get("unit", unit_type, "DefaultAcquireLevel")?;
            value.parse::<i32>().ok().or_else(|| super::catalog_enum_int("EAcquireLevel", value))
                .ok_or_else(|| format!("{unit_type}: DefaultAcquireLevel {value:?}"))
        };
        match self.queue_head(tag) {
            None => default(),
            Some(QueueHead::Move(_)) => Ok(1),
            Some(QueueHead::Cast(cast)) => {
                let mover = &self.movers[&tag];
                if cast.stage == 6 && mover.queued.is_none() && mover.queued_cast.is_none() { default() } else { Ok(1) }
            }
            // The morph order (vtable 0x26ea750, vt+0x120 = 0xbbf370) shares vt+0x48 = 0xb18480.
            Some(QueueHead::Morph) => Ok(1),
        }
    }

    pub(super) fn has_order(&self, tag: u32) -> bool {
        self.morphs.contains_key(&tag) || self.movers.get(&tag).is_some_and(|m| m.order.is_some() || m.cast.is_some())
    }

    /// Diagnostic (`TANK_DBG_MOVER=<tag hex>`): the mover's unit bytes after the motion pass.
    pub(super) fn debug_raw(&self, tag: u32, game_loop: u32) {
        if let Some(mover) = self.movers.get(&tag) {
            let u = &mover.variants[0].unit;
            let c = &self.codec;
            eprintln!("MOVER {game_loop} {tag:x} 60={:?} d0={:?} d8={:?} e0={:?} e8={:?} b8={:?} a3={} v={:?} {}", c.get(u.w(0x60)), c.get(u.w(0xd0)),
                c.pair_decode(u.w(0xd8)), c.pair_decode(u.w(0xe0)), c.get(u.w(0xe8)), c.get(u.w(0xb8)), u.u8(0xa3), vel(u),
                u.raw[..0x2f0.min(u.raw.len())].iter().map(|b| format!("{b:02x}")).collect::<String>());
        }
    }

    /// `0xb806c0` for a unit without a mover object (`+0x1d0`; the point orders here have none): its goal `+0xd0`.
    pub(super) fn goal(&self, tag: u32) -> Result<Option<[i32; 2]>, String> {
        let Some(mover) = self.movers.get(&tag) else { return Ok(None) };
        let goal = mover.variants[0].unit.w(0xd0);
        if mover.variants.iter().any(|v| v.unit.w(0xd0) != goal) {
            return Err(format!("0xb806c0: the goal of {tag:#x} depends on unsourced mover bytes"));
        }
        let (x, y) = self.codec.get(goal);
        Ok(Some([x, y]))
    }

    pub(super) fn pathing(&self) -> Pathing {
        self.manager.clone()
    }

    pub(super) fn has_mover(&self, tag: u32) -> bool {
        self.movers.contains_key(&tag)
    }

    /// The manager after the map load and its first tick ([`NavManager::tick`] in the first crowd pass): mesh B and
    /// the counter equal the engine's before loop 68 of replay_join (`--navmesh-b-check`).
    pub fn new(startup: &StartupWorld) -> Result<Self, String> {
        let mut manager = startup.navmesh_manager()?;
        manager.tick(&startup.navmesh_unit_footprints()?);
        // 0xb886c0 after phase 3 of every crowd pass: a no-op while the list [0x2f73360] is empty (w9state Q7; its
        // other writer, the actor message sub kind 5 of 0xb66970, is not traced).
        let zones = startup.navmesh_no_fly_zones()?;
        if zones != 0 {
            return Err(format!("{zones} doodads add no-fly circles: the crowd push-out 0xb886c0 is not ported"));
        }
        Ok(Self {
            manager: std::rc::Rc::new(manager.into()),
            codec: probe_codec(),
            movers: BTreeMap::new(),
            managers: BTreeMap::new(),
            commanded: BTreeSet::new(),
            trigger_events: Vec::new(),
            moved_units: Vec::new(),
            placeholders: Default::default(),
            freed_channels: Vec::new(),
            morphs: BTreeMap::new(),
            automatic_abils: BTreeMap::new(),
        })
    }

    /// The mover bytes a unit has from its creation (`0x98fee0`) while it has no order. Each mover owns its route,
    /// layer and scratch mesh; only velocities common to all variants may be read by subsequent neighbours.
    fn idle_mover(&self, startup: &StartupWorld, tag: u32, unit: &Unit, kind: MoverType) -> Result<Mover, String> {
        let speed = unit_speed(tag, unit, startup)?;
        let raw = idle_unit_bytes(
            &self.codec, &kind, tag, unit.owner, unit.lifecycle_flags, unit.position, unit.facing, speed,
        );
        let variants = self.variants(&kind, &raw, unit.owner)?;
        let abil = move_abils(startup, &unit.unit_type)?;
        let abil = if abil.is_empty() { None } else { Some(move_abil(startup, &unit.unit_type)?) };
        Ok(Mover { kind, variants, order: None, cast: None, queued: None, queued_cast: None, aim: (0, 0), flight: None, abil, facing: unit.facing })
    }

    /// Every live `Movable` unit has mover bytes from its creation and takes part in the crowd pass `0xb855b0`
    /// (its list holds idle units too, `crowd_start`), not only the units that received an order. The units the
    /// pass does not know yet get their creation bytes here, before the loop's motion. A unit placed into the pathing
    /// (`+0x38 & 0x40`, `placed`) never enters that list.
    pub(super) fn adopt_idle_units(
        &mut self, startup: &StartupWorld, units: &UnitPool, placed: impl Fn(u32) -> bool,
    ) -> Result<(), String> {
        for tag in units.tags_in_list_order().collect::<Vec<_>>() {
            if self.movers.contains_key(&tag) || placed(tag) {
                continue;
            }
            let unit = units.get(tag).ok_or("listed unit is missing")?;
            if !unit.is_alive() || !startup.unit_flag(&unit.unit_type, "Movable")? {
                continue;
            }
            let kind = startup.mover_type(&unit.unit_type, unit.radius())?;
            // `crowd_start`: a unit whose collision mask (type `+0x48`; the unit's `+0x2e4` / `+0x2e8` are 0 at
            // creation) is empty stays off the list and keeps its creation bytes.
            if i32_at(&kind.record, 0x48) & 0xff_ffff == 0 {
                continue;
            }
            let mover = self.idle_mover(startup, tag, unit, kind)?;
            self.movers.insert(tag, mover);
        }
        Ok(())
    }

    /// The run of a new mover. Its layer inputs ([`Hypothesis`]) are set from the world before every crowd pass
    /// ([`Self::advance`]).
    fn variants(&self, kind: &MoverType, unit: &PlannerUnit, owner: u8) -> Result<Vec<Variant>, String> {
        let hypothesis = Hypothesis { alliance: 0, player_blocks: Some(false), hostile_bit: false, flags_14f: 0 };
        Ok(vec![Variant {
            hypothesis,
            layer: LayerDesc::for_unit(kind.path_mode, owner, false, false, None)?,
            manager: self.manager.borrow().clone(),
            layers: LayerTable::new(),
            ring: Ring::from_bytes(&[]),
            unit: unit.clone(),
        }])
    }

    pub(super) fn begin_command(&mut self, user: u8) -> Result<(), String> {
        if !self.commanded.insert(user) {
            return Err("a second SCmdEvent of one user in one loop (0x1326750)".into());
        }
        Ok(())
    }

    /// The start of a loop's events.
    pub fn begin_loop(&mut self) {
        self.commanded.clear();
    }

    /// `SCmdEvent` (message 0x3001b) of `user` (player `player`) with a point target, through `0xb603c0` ->
    /// `0x97a6a0` -> `0xa930c0` -> `0xa547d0` -> `0xb98300` -> `0xb8a850` -> `0xb8bfb0` -> `0xb97d80` -> `0xb9a2d0`
    /// -> `0xb7ff30(unit, target, 0, 0, 0, 4)` (`.codex-local/briefs/w9order/order_chain.md`). Everything outside the
    /// traced case fails closed.
    pub(super) fn command(
        &mut self,
        startup: &StartupWorld,
        units: &mut UnitPool,
        selection: &BTreeSet<u32>,
        user: u8,
        player: u8,
        payload: &serde_json::Value,
        serial: &mut hots_replay_core::sync_checksum::subsystems::OrderSerial,
    ) -> Result<(), String> {
        let flags = payload["m_cmdFlags"].as_u64().ok_or("SCmdEvent has no flags")?;
        let sequence = payload["m_sequence"].as_u64().ok_or("SCmdEvent has no sequence")? as u32;
        let point = &payload["m_data"]["TargetPoint"];
        // 0x202b0e2 gates bit 15 on target kind. A point with no
        // explicit ability still enters the single-unit smart move path.
        if !matches!(flags, 0x80108 | 0x88108)
            || !payload["m_abil"].is_null()
            || !payload["m_otherUnit"].is_null()
            || !payload["m_unitGroup"].is_null()
            || !payload["m_vector"].is_null()
            || !point.is_object()
        {
            let ability = payload["m_abil"]["m_abilLink"].as_u64()
                .and_then(|index| startup.script_catalog.link_order.as_ref()?.known_link("Abil", index as u32));
            return Err(format!("SCmdEvent outside smart move (ability {ability:?}, selection {selection:?}): {payload}"));
        }
        let target = (
            point["x"].as_i64().ok_or("target point x")? as i32,
            point["y"].as_i64().ok_or("target point y")? as i32,
        );
        // 0x202aff0: m_sequence != 0 and the point inside [0, +0xc8) x [0, +0xcc) (the map size), else the message
        // is dropped.
        let map = map_size(startup);
        if sequence == 0 || target.0 < 0 || target.1 < 0 || target.0 >= map[0] || target.1 >= map[1] {
            return Ok(());
        }
        // 0x1326750 drops a second equal command of the user in one loop: not ported.
        self.begin_command(user)?;
        // 0x2031680: the manager of the sequence, created active with the command's target.
        if self.managers.contains_key(&(user, sequence)) {
            return Err(format!("SCmdEvent repeats sequence {sequence} of user {user} (0x2031940)"));
        }
        let z = point["z"].as_i64().ok_or("target point z")? as i32;
        self.managers.insert((user, sequence), CommandManager { target, target_z: z, player, active: true });
        // 0xbf5fe0: the selection of the player; 0xa91a50 forms a group from two units on.
        let [tag] = selection.iter().copied().collect::<Vec<_>>()[..] else {
            return Err(format!("SCmdEvent for {} selected units needs the formation 0xa91a50", selection.len()));
        };
        let unit = units.get(tag).ok_or("selected unit is gone")?;
        if unit.owner != player {
            return Err("SCmdEvent for a unit of another player needs the control table 0xa27800".into());
        }
        self.replace_move(startup, units, tag, target, Some((user, sequence, z)), serial)
    }

    pub(super) fn stop(&mut self, tag: u32) -> Result<(), String> {
        if self.morphs.contains_key(&tag) {
            return Err(format!("stop of unit {tag:#x} during a morph: vt+0x120 = 0xbbf370 is not ported"));
        }
        if self.movers.get(&tag).is_some_and(|m| m.cast.is_some()) {
            return Err(format!("stop of unit {tag:#x} during a cast: vt+0x120 = 0xba2520 is not ported"));
        }
        if let Some(mover) = self.movers.get_mut(&tag) {
            Self::cancel_move(mover, tag, &mut self.trigger_events);
        }
        Ok(())
    }

    fn cancel_move(mover: &mut Mover, tag: u32, events: &mut Vec<(ScriptEvent, String)>) {
        // 0xb8a850 with the running order as head, on an idle unit (the bits above), new flags bit 1 and 2 clear:
        // 0xb8b790(unit, 1, 0) removes every order. Per removed order 0xb18580 -> 0xb189b0(order, -4 =
        // c_unitAbilStageCancel) and vt+0x120 = 0xb95c70: a started order whose token (+0x89) is the unit's +0xf1
        // stops the unit (+0xfc = 0, +0xa3 = 0 below state 7, else 7; +0x1d0 is 0, `point_target` refuses otherwise).
        // Then the queue is empty and the new order starts as on an idle unit
        // (`.codex-local/briefs/w9state/unit_state.md` Q8).
        if let Some(old) = mover.order.take() {
            for variant in &mut mover.variants {
                let unit = &mut variant.unit;
                if old.token != 0 && old.token == unit.u8(0xf1) {
                    unit.set_u32(0xfc, 0);
                    let state = unit.u8(0xa3);
                    unit.set_u8(0xa3, if state < 7 { 0 } else { 7 });
                }
            }
            events.push((
                ScriptEvent::UnitAbility { unit: tag, target: Some(old.target.into()), abil: mover.abil().clone(), index: old.index, stage: -4 },
                format!("order cancel of unit {tag:#x} (0xb18580)"),
            ));
        }
    }

    /// Shared point order after selection or the single-unit dispatch of 0xa53180.
    pub(super) fn replace_move(
        &mut self, startup: &StartupWorld, units: &mut UnitPool, tag: u32, target: (i32, i32),
        user_command: Option<(u8, u32, i32)>,
        serial: &mut hots_replay_core::sync_checksum::subsystems::OrderSerial,
    ) -> Result<(), String> {
        self.replace_move_command(startup, units, tag, target, 0, user_command, serial)
    }

    /// [`Self::replace_move`] with the `CAbilMove` command index (`cmd+8`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn replace_move_command(
        &mut self, startup: &StartupWorld, units: &mut UnitPool, tag: u32, target: (i32, i32), index: u8,
        user_command: Option<(u8, u32, i32)>,
        serial: &mut hots_replay_core::sync_checksum::subsystems::OrderSerial,
    ) -> Result<(), String> {
        if !matches!(index, 0 | 2 | 3) || (index != 0 && user_command.is_some()) {
            return Err(format!("0xb98300: move command index {index}"));
        }
        let command = user_command.map(|(user, sequence, _)| (user, sequence));
        let target_z = user_command.map(|(_, _, z)| z);
        let unit = units.get(tag).ok_or("move order for a missing unit")?;
        if !self.movers.contains_key(&tag) {
            let kind = startup.mover_type(&unit.unit_type, unit.radius())?;
            if !kind.movable {
                return Err(format!("{} is not Movable (0x9b8340)", unit.unit_type));
            }
            let mover = self.idle_mover(startup, tag, unit, kind)?;
            self.movers.insert(tag, mover);
        }
        if self.morphs.contains_key(&tag) {
            return Err(format!("move of unit {tag:#x} during a morph: vt+0x120 = 0xbbf370 is not ported"));
        }
        let mover = self.movers.get_mut(&tag).expect("mover inserted above");
        // 0xa547d0 step 5 with a cast order at the head: its vt+0x40 (0xbaa920) gives the command the order's target
        // when it has none and asks the base 0xb18ca0, whose 0x202b5d0 first compares the abilities (link +0x40):
        // a move command never merges into a cast order.
        if mover.cast.as_ref().is_some_and(|cast| Some(&cast.abil) == mover.abil.as_ref()) {
            return Err(format!("0xbaa920: a move command for the cast ability of unit {tag:#x}"));
        }
        // 0xa547d0 step 5: the head's vt+0x40 (0xb18ca0) merges a command to the same point into it (only
        // head+0x78 changes, then 0xb8b790(unit, 0, 0)). Its mask 0xc3 compares the command index too.
        if let Some(head) = mover.order.as_mut().filter(|o| o.target == target && o.index == index) {
            if head.command.is_some() != command.is_some() {
                return Err("0xb18ca0: comparing user and script command flags".into());
            }
            head.command = command;
            head.target_z = target_z;
            for v in &mut mover.variants {
                v.unit.set_u8(0x3b, v.unit.u8(0x3b) & !4);
                v.unit.set_u8(0x3d, v.unit.u8(0x3d) & !4);
            }
            return Ok(());
        }
        let raw = &mover.variants[0].unit;
        // 0x9b8340: Movable, a speed, an acceleration.
        if raw.u32(0x10c) == 0 || i32_at(&mover.kind.record, 0xa4) == 0 {
            return Err("0x9b8340: order for a unit that cannot move".into());
        }
        // 0xa547d0 / 0xb8a850 / 0xb8d030: the unit bits that refuse or only queue the order.
        if raw.u8(0x33) & 1 != 0
            || raw.u8(0x3d) & 0xa != 0
            || raw.u8(0x53) as i8 > 0
            || raw.u8(0x54) as i8 > 0
            || raw.u8(0x3b) & 0x20 != 0
            || raw.u8(0x39) & 6 != 0
            || raw.u8(0x38) & 6 != 0
        {
            return Err("0xa547d0: unit state bits refuse or queue the order".into());
        }
        let abil = mover.abil.clone().ok_or_else(|| format!("0xa53650: a move order for {} without CAbilMove", unit.unit_type))?;
        // 0xb8a850 -> 0xb8b790(unit, 1, 0) removes every order but a cast head that 0xbaaa90 keeps; then 0xb8d030 puts
        // the new order behind it, where 0xb8bfb0(unit, 0) leaves it unstarted (sim-host, eternal 782-795: Tassadar's
        // moves behind TassadarShockRay, each removing the one before with event -4, the last started at 795).
        let kept = match &mover.cast {
            Some(cast) => unit.modified("OrdersUninterruptible") || Self::cast_head_kept(mover, cast)?,
            None => false,
        };
        if kept {
            mover.cast.as_mut().expect("kept cast head").bits[0] |= 8;
            if let Some(old) = mover.queued.take() {
                // 0xb18580: event -4, then vt+0x120 = 0xb95c70, which stops the unit only for a started order.
                self.trigger_events.push((
                    ScriptEvent::UnitAbility { unit: tag, target: Some(old.target.into()), abil: abil.clone(), index: old.index, stage: -4 },
                    format!("queued order cancel of unit {tag:#x} (0xb18580)"),
                ));
            }
            serial.allocate();
            mover.queued = Some(MoveOrder { command, index, target, target_z, token: 0 });
            self.trigger_events
                .push((ScriptEvent::UnitOrder { unit: tag, abil, index, target: Some(target.into()) }, format!("order of unit {tag:#x} (0xadd670)")));
            return Ok(());
        }
        // 0xb97d80: a unit already at the target completes a move at once. For HoldPos (index 2) the order is
        // kept in the holder state at the current point (no point target is issued); the engine's exact event
        // pair of this order is not traced yet.
        let hold_pos = index == 2;
        if !hold_pos && self.codec.get(raw.w(0x60)) == target {
            return Err("0xb97d80: move at the unit's own point completes immediately".into());
        }
        // 0xb8b790(unit, 1, 0): a cast order goes through 0xb18580 -> vt+0x120 = 0xba2520 (`Motion::cancel_cast`),
        // then the order behind it.
        let released_marker = match mover.cast.take() {
            Some(cast) => Self::cancel_cast(startup, mover, tag, cast, command.is_some(), &mut self.placeholders,
                &mut self.freed_channels, &mut self.trigger_events)?,
            None => None,
        };
        if let Some(old) = mover.queued.take() {
            self.trigger_events.push((
                ScriptEvent::UnitAbility { unit: tag, target: Some(old.target.into()), abil: abil.clone(), index: old.index, stage: -4 },
                format!("queued order cancel of unit {tag:#x} (0xb18580)"),
            ));
        }
        Self::cancel_move(mover, tag, &mut self.trigger_events);
        // vt+0x40 merged orders above never reach the constructor 0xb18b60.
        serial.allocate();
        sync_suppression(mover, unit);
        let token = if hold_pos {
            0
        } else {
            issue(&self.codec, mover, target, startup)?
        };
        mover.order = Some(MoveOrder { command, index, target, target_z, token });
        // 0xb8bfb0 -> 0xb189b0(order, -3 = c_unitAbilStageExecute), then 0xa547d0 -> 0xadd670.
        self.trigger_events.push((
            ScriptEvent::UnitAbility { unit: tag, target: Some(target.into()), abil: abil.clone(), index, stage: -3 },
            format!("order start of unit {tag:#x} (0xb189b0)"),
        ));
        self.trigger_events
            .push((ScriptEvent::UnitOrder { unit: tag, abil, index, target: Some(target.into()) }, format!("order of unit {tag:#x} (0xadd670)")));
        // The cancelled cast order's marker record (0xb473d0 -> 0xbf93b0 when the queue deletes it); the new move
        // order holds none, so the release may follow it.
        units.active_casts.remove(&tag);
        if let Some(slot) = released_marker {
            units.markers.detach(slot, tag);
            units.markers.release(slot)?;
        }
        Ok(())
    }

    /// `SCmdUpdateTargetPointEvent` (0x30068) -> `0xb60520` -> `0xbf59c0`: the manager of the sequence takes the
    /// point unless it is within `[0x2fac298]` = 0x100 of its target (`0x2032100`, `0x63e790`); then for every
    /// selected unit with an order of that sequence `0xb9a710` (`0xb18e50`) moves the order's target and, when it
    /// differs from the unit's (`+0xa8`), calls `0xb9a2d0` -> `0xb7ff30` again.
    pub(super) fn update_target(
        &mut self,
        startup: &StartupWorld,
        units: &mut UnitPool,
        selection: &BTreeSet<u32>,
        serial: &mut hots_replay_core::sync_checksum::subsystems::OrderSerial,
        user: u8,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let sequence = payload["m_sequence"].as_u64().ok_or("target update has no sequence")? as u32;
        let target = (
            payload["m_target"]["x"].as_i64().ok_or("target update x")? as i32,
            payload["m_target"]["y"].as_i64().ok_or("target update y")? as i32,
        );
        // 0x2031c30: no manager of the sequence, nothing.
        let Some(manager) = self.managers.get_mut(&(user, sequence)) else { return Ok(()) };
        let (dx, dy) = (i64::from(manager.target.0 - target.0), i64::from(manager.target.1 - target.1));
        if dx * dx + dy * dy > 0x100 * 0x100 {
            manager.target = target;
            manager.target_z = payload["m_target"]["z"].as_i64().ok_or("target update z")? as i32;
        }
        let mut matched = 0;
        for tag in selection {
            let Some(mover) = self.movers.get_mut(tag) else { continue };
            if mover.queued.is_some_and(|o| o.command == Some((user, sequence))) {
                return Err(format!("target update of a queued move order of unit {tag:#x} (0xb9a710 on the queue)"));
            }
            let Some(order) = mover.order.filter(|o| o.command == Some((user, sequence))) else { continue };
            matched += 1;
            // 0xb18e50: the order's target; started and different from the unit's target: 0xb9a2d0.
            if order.target != target {
                sync_suppression(mover, units.get(*tag).ok_or("target update of a removed unit")?);
                let token = issue(&self.codec, mover, target, startup)?;
                let z = payload["m_target"]["z"].as_i64().ok_or("target update z")? as i32;
                mover.order = Some(MoveOrder { target, target_z: Some(z), token, ..order });
            }
            // 0xb18e50 returns 1 either way: 0xadd670.
            self.trigger_events.push((
                ScriptEvent::UnitOrder { unit: *tag, abil: mover.abil().clone(), index: 0, target: Some(target.into()) },
                format!("target update of unit {tag:#x}"),
            ));
        }
        // 0xbf59c0 removes matching orders from the dispatch list. The active
        // manager reissues its stored command to the remaining selection
        // (0xbf5560), even when the previous move has already completed.
        if manager.active && matched != selection.len() {
            if selection.len() != 1 {
                return Err("target update needs multi-unit formation dispatch".into());
            }
            let tag = *selection.first().unwrap();
            let unit = units.get(tag).ok_or("target update for a missing unit")?;
            if unit.owner != manager.player {
                return Err("target update needs the control table 0xa27800".into());
            }
            let (point, z) = (manager.target, manager.target_z);
            self.replace_move(startup, units, tag, point, Some((user, sequence, z)), serial)?;
        }
        Ok(())
    }

    /// 0xbf5d40 walks active managers even without a new target message.
    /// Both supported smart-move flag sets include bit 19. A selected
    /// unit with the sequence in its queue is removed at 0xbf5f68.
    pub(super) fn repeat_active_moves(
        &mut self,
        startup: &StartupWorld,
        units: &mut UnitPool,
        selections: &[BTreeSet<u32>; 16],
        serial: &mut hots_replay_core::sync_checksum::subsystems::OrderSerial,
    ) -> Result<(), String> {
        let mut pending = Vec::new();
        for (&(user, sequence), manager) in &self.managers {
            if !manager.active {
                continue;
            }
            let selected = &selections[usize::from(user)];
            if selected.len() > 1 {
                return Err("active command needs multi-unit formation dispatch".into());
            }
            for &tag in selected {
                // 0xbf5f68: the sequence anywhere in the unit's queue, a queued move behind a cast included.
                let in_queue = self.movers.get(&tag).is_some_and(|m| {
                    [m.order, m.queued].into_iter().flatten().any(|o| o.command == Some((user, sequence)))
                });
                if in_queue {
                    continue;
                }
                // A smart move to the unit's own point is already complete.
                if units.get(tag).is_some_and(|u| u.owner == manager.player
                    && (u.position[0], u.position[1]) != manager.target) {
                    pending.push((tag, manager.target, (user, sequence, manager.target_z)));
                }
            }
        }
        for (tag, point, command) in pending {
            self.replace_move(startup, units, tag, point, Some(command), serial)?;
        }
        Ok(())
    }

    /// `SCommandManagerStateEvent` (0x30067) -> `0xb606a0`: state 0 deactivates the sequence's manager
    /// (`+0x58 = 0`, `+0x68 = 0`, `+0x61 = 1`); no unit, order or counter changes.
    pub(super) fn has_manager(&self, user: u8) -> bool {
        self.managers.keys().any(|&(owner, _)| owner == user)
    }

    pub(super) fn manager_state(&mut self, user: u8, payload: &serde_json::Value) -> Result<(), String> {
        let sequence = payload["m_sequence"].as_u64().ok_or("manager state has no sequence")? as u32;
        if payload["m_state"].as_u64() != Some(0) {
            return Err(format!(
                "SCommandManagerStateEvent state {}: re-executes the command (0xbf5700)",
                payload["m_state"]
            ));
        }
        if let Some(manager) = self.managers.get_mut(&(user, sequence)) {
            manager.active = false;
        }
        Ok(())
    }
}

/// The map size in fixed point (game `+0xc8` / `+0xcc`; snapshot_07: the map's cells << 12).
fn map_size(startup: &StartupWorld) -> [i32; 2] {
    [(startup.map.width as i32) << 12, (startup.map.height as i32) << 12]
}

/// The rectangle `0x980710` clamps to for every player (game `+0xe0 + k * 0x10`; snapshot_07 at loop 256: each of
/// the 17 equals the playable bounds << 12).
fn playable_rect(startup: &StartupWorld) -> [i32; 4] {
    startup.map.playable_bounds.map(|v| (v as i32) << 12)
}

/// `0xb9a2d0` -> `0xb7ff30(unit, target, 0, 0, 0, 4)` in every variant (flag 4: no next order). The byte the
/// variants agree on (`+0xf1`) is the order's `+0x89`.
/// `0xb8a850`: a non-empty `AllowAddOrderValidatorArray` of the ability (CAbil `+0x120`) is evaluated on a node
/// whose Source (`+0x58`) and Target (`+0xa8`) are the unit (`0xa22f20`, `0xa245b0`, `0xa234e0`, `0xa23630`) by
/// `0xa25bf0`, and an order it fails is dropped. Returns the links.
///
/// Then (a non-Transient order with flags bit 8, `& 6 == 0` and a sequence `+0x78`) `0xb127a0(abil, &q, order)` asks
/// the per-class command table (`0xa51930(class)`, `0x3604290 + class * 0x2a48`, entry `index * 0xa8`, built by
/// `0xa51ea0`) for slot `+0x10`: the default `0xa93010` (`0xa273f0`) calls slot `+0x18` on the command and keeps the
/// pointer it returns (`0x47c3e0`); `q` is null when its `+0x18` is below 4. Only the builder `0xb91820` (3 commands,
/// `0xb8f510` reads `+0x230` = `ExecuteUnitAutoQueueId`: `CAbilAttack`) replaces `+0x10`. Slot `+0x18` returns the
/// command's button, whose `+0` is `AutoQueueId` (`SAbilCmdButton`, `catalog-schema-refresh.json`), and only reads:
/// `0xba5190` (`CAbilEffectTarget`, builder `0xba9540`: `entry + 0x480 + index * 0x38`) and `0xb99810` (`CAbilMove`,
/// builder `0xb991c0`, 5 commands: `entry + 0x138 + index * 0x38`).
///
/// The block walks only the unit's order queue `+0x130`, so with an empty queue it changes nothing. With `q` set,
/// `0xb8bba0(unit, 0xb8c540)` removes the first order with `+0x20` bit 1 (started) and no flags bit 21 through
/// `0xb8b280(unit, 0)`: `0xb18580` per order, `+0x138` dropped, as `0xb8b790` does (`Motion::cancel_move`); then
/// `0xb8bba0(unit, 0xb8c340)` re-issues (`0xb18d90`) only orders whose own `q` is the same, and with the head gone
/// `0xb8d030(unit, order, 0)` starts the order. The port's running move orders started at once (`0xb8d030` path
/// `0xb8d09c`, no bit 21). `queued` is the unit's queue head ([`Motion::queue_head`]): `None`, `Some(Ok(ability))`
/// of its running move order, or `Some(Err(_))` for an order whose re-issue is not ported, refused only here.
/// Refused ([`auto_queue_id`]): an `AutoQueueId` of another class or shorter than 4 characters, and a queued move
/// whose button carries the same id.
pub(super) fn order_validator_links(
    startup: &StartupWorld,
    abil: &str,
    index: Option<u8>,
    queued: Option<QueueHead<'_>>,
) -> Result<Vec<String>, String> {
    let (_, layers) = abil_layers(startup, abil)?;
    if let Some(id) = auto_queue_id(startup, abil, index)? {
        if let Some(head) = queued {
            match head {
                QueueHead::Move(head) => {
                    if auto_queue_id(startup, head, None)?.is_some_and(|shared| shared == id) {
                        return Err(format!("{abil}: the queued {head} shares AutoQueueId {id:?}: 0xb8c340 re-issues it"));
                    }
                }
                QueueHead::Cast(cast) => {
                    // 0xb8c340: the existing order's own AutoQueueId equals the incoming one and its
                    // vt+0x98 accepts the command; the queue then removes it (0xb8b280 -> 0xb18580 ->
                    // 0xba2520) before the new order starts.
                    if auto_queue_id(startup, &cast.abil, Some(cast.index))? != Some(id) {
                        return Err(format!("{abil}: AutoQueueId with a queued {} order of another id (0xb8c340)", cast.abil));
                    }
                }
                QueueHead::Morph => {
                    return Err(format!("{abil}: AutoQueueId with a queued morph order (0xb8c340 / vt+0x120 = 0xbbf370)"));
                }
            }
        }
    }

    Ok(super::ScriptCatalog::array_slots(&layers, "AllowAddOrderValidatorArray")?
        .into_values()
        .filter_map(|node| node.attribute("value").filter(|id| !id.is_empty()).map(str::to_owned))
        .collect())
}

/// `0xb127a0(abil, &q, order)`: slot `+0x18` of the class's command entry returns the button of the order's command
/// (`0xba5190` `CAbilEffectTarget`, `0xba4790` `CAbilEffectInstant` (builder `0xba9420`, 2 commands): both
/// `entry + 0x480 + index * 0x38`, catalog `CmdButtonArray` `+0x3f0`; `0xb99810` `CAbilMove`), whose `+0` is the one
/// field `AutoQueueId` (the record's value, else its parents' and the class default's). `q` is null for an empty id.
/// `index` `None`: the command is not known, and every command must give the same id. Refused: another class with an
/// id (`CAbilAttack` replaces slot `+0x10`, `0xb91820`), an id shorter than 4 characters (`+0x18` read as the
/// length or as the length << 2 disagree there).
fn auto_queue_id(startup: &StartupWorld, abil: &str, index: Option<u8>) -> Result<Option<String>, String> {
    let catalog = &startup.script_catalog;
    let (class, layers) = abil_layers(startup, abil)?;
    if !matches!(class.as_str(), "CAbilEffectTarget" | "CAbilEffectInstant" | "CAbilMove") {
        let ids = auto_queue_ids(&layers);
        if !ids.is_empty() {
            return Err(format!("{abil}: AutoQueueId {ids:?} of {class}: its 0xb127a0 slot is not read"));
        }
        return Ok(None);
    }
    let enum_name = super::catalog_field_index_enum(&class, "CmdButtonArray")
        .ok_or_else(|| format!("{abil}: the command enum of {class}"))?;
    let indices: Vec<u8> = match index {
        Some(index) => vec![index],
        None => (0..=u8::MAX).take_while(|&i| super::catalog_enum_name(enum_name, i.into()).is_some()).collect(),
    };
    let mut found: Option<Option<String>> = None;
    for index in indices {
        let name = super::catalog_enum_name(enum_name, index.into())
            .ok_or_else(|| format!("{abil}: command {index} of {enum_name}"))?;
        let id = match catalog.get("abil", abil, &format!("CmdButtonArray[{name}].AutoQueueId")) {
            Ok(id) => id.to_owned(),
            // An unset CIdentifier stays empty (SAbilCmdButton is zeroed).
            Err(error) if error.ends_with("is missing") => String::new(),
            Err(error) => return Err(error),
        };
        if !id.is_empty() && id.chars().count() < 4 {
            return Err(format!("{abil}: AutoQueueId {id:?} below the 4 of 0xb127a0's +0x18 test"));
        }
        let id = (!id.is_empty()).then_some(id);
        if found.as_ref().is_some_and(|known| *known != id) {
            return Err(format!("{abil}: the AutoQueueId of an unknown command differs between commands"));
        }
        found = Some(id);
    }
    Ok(found.flatten())
}

/// `0xb127a0` on a cast order: do the existing cast and the incoming command carry the same non-empty
/// `AutoQueueId` (`0xb8c340` then removes it through `0xb8b280` -> `0xb18580` -> `0xba2520`)?
pub(super) fn auto_queue_matches(
    startup: &StartupWorld,
    (existing, existing_index): (&str, u8),
    (incoming, incoming_index): (&str, u8),
) -> Result<bool, String> {
    let Some(id) = auto_queue_id(startup, incoming, Some(incoming_index))? else { return Ok(false) };
    Ok(auto_queue_id(startup, existing, Some(existing_index))? == Some(id))
}

/// The ability's record layers followed by its class defaults, and its class.
fn abil_layers<'a>(
    startup: &'a StartupWorld,
    abil: &str,
) -> Result<(String, Vec<&'a super::CatalogRecord>), String> {
    let catalog = &startup.script_catalog;
    let (class, mut layers) = catalog.record_layers("abil", abil)?;
    let default = format!("__default__:{class}");
    layers.extend(
        catalog
            .records
            .get(&super::script_catalog_family("abil"))
            .and_then(|records| records.get(default.as_str()))
            .into_iter()
            .flatten(),
    );
    Ok((class.to_string(), layers))
}

/// The non-empty `AutoQueueId`s of the ability's command buttons.
fn auto_queue_ids(layers: &[&super::CatalogRecord]) -> BTreeSet<String> {
    layers
        .iter()
        .flat_map(|record| record.nodes.iter())
        .filter_map(|node| {
            if node.path.starts_with("CmdButtonArray") && node.path.as_ref() != "CmdButtonArray.AutoQueueId" {
                node.attribute("AutoQueueId")
            } else if node.path.as_ref() == "CmdButtonArray.AutoQueueId" {
                node.attribute("value")
            } else {
                None
            }
        })
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

/// 0xa532f0 selects by AbilSetId (+0xc8) and ability type (0xaa5e90).
/// Without a set it looks up the exact link (0xaa5ad0). For command zero
/// the requested stop button can therefore address another CAbilStop.
pub(super) fn stop_ability(startup: &StartupWorld, unit_type: &str, requested: &str) -> Result<Option<String>, String> {
    let catalog = &startup.script_catalog;
    let set = catalog.get("abil", requested, "AbilSetId")?;
    if set.is_empty() {
        return Ok(startup.unit_type_has_ability(unit_type, requested)?.then(|| requested.to_owned()));
    }
    let mut found = None;
    for link in startup.unit_type_abilities(unit_type)? {
        if catalog.contains("abil", &link) != Some(true)
            || catalog.record_class("abil", &link)? != "CAbilStop"
            || catalog.get("abil", &link, "AbilSetId")? != set
        {
            continue;
        }
        if found.replace(link).is_some() {
            return Err(format!("0xaa5e90: {unit_type} needs slot order for stop set {set}"));
        }
    }
    Ok(found)
}

/// The unit type's one `CAbilMove` (`0xb976d0` puts its `+0x28` link into the smart command).
pub(super) fn move_abil(startup: &StartupWorld, unit_type: &str) -> Result<String, String> {
    match &move_abils(startup, unit_type)?[..] {
        [abil] => Ok(abil.clone()),
        moves => Err(format!("{unit_type} has {} CAbilMove abilities: the smart order needs 0xa53650's slot order", moves.len())),
    }
}

fn move_abils(startup: &StartupWorld, unit_type: &str) -> Result<Vec<String>, String> {
    let mut moves = Vec::new();
    for link in startup.unit_type_abilities(unit_type)? {
        // An unresolved CAbilLink has no live ability to inspect. A broken
        // parent chain of a present record still propagates the catalog error.
        if startup.script_catalog.contains("abil", &link) != Some(true) {
            continue;
        }
        if startup.script_catalog.record_class("abil", &link)? == "CAbilMove" {
            moves.push(link);
        }
    }
    Ok(moves)
}

/// The point of a smart point command that `0x202aff0` keeps (`m_sequence != 0`, inside the map size), else `None`.
fn kept_point(startup: &StartupWorld, payload: &serde_json::Value) -> Option<(i32, i32)> {
    let point = &payload["m_data"]["TargetPoint"];
    let target = (point["x"].as_i64()? as i32, point["y"].as_i64()? as i32);
    let map = map_size(startup);
    let kept = payload["m_sequence"].as_u64()? != 0
        && target.0 >= 0
        && target.1 >= 0
        && target.0 < map[0]
        && target.1 < map[1];
    kept.then_some(target)
}

/// The `AllowAddOrderValidatorArray` links `0xb8a850` evaluates for a kept `SCmdEvent` of one selected unit, each with
/// that unit ([`Motion::command`] refuses the other cases itself).
pub(super) fn order_validators(
    startup: &StartupWorld,
    units: &UnitPool,
    motion: Option<&Motion>,
    selection: &BTreeSet<u32>,
    payload: &serde_json::Value,
) -> Result<Vec<(String, u32)>, String> {
    let [tag] = selection.iter().copied().collect::<Vec<_>>()[..] else { return Ok(Vec::new()) };
    let Some(unit) = units.get(tag) else { return Ok(Vec::new()) };
    if kept_point(startup, payload).is_none() {
        return Ok(Vec::new());
    }
    let abil = move_abil(startup, &unit.unit_type)?;
    let queued = motion.and_then(|motion| motion.queue_head(tag));
    Ok(order_validator_links(startup, &abil, None, queued)?.into_iter().map(|id| (id, tag)).collect())
}

/// The unit's suppression counters as the mover bytes keep them: `+0x4d` (SModification `ModifyFlags`
/// SuppressMoving) and `+0x4e` (SuppressTurning). Their readers test only `> 0`: `+0x4d` stops the idle update
/// `0xb80b60`, zeroes the velocity in `0xb855b0` and gates `0xb7ff30`; `+0x4e` stops the facing step `0xb891e0`.
/// Sim-host (replay_eternal, hero `0x46400001` under `MishaInitialBirthAnimStunBehavior` on loops 67–75) shows 1 in
/// both while the behavior is on. How several sources add up is not sourced: the byte here is 1 for any source.
fn sync_suppression(mover: &mut Mover, unit: &Unit) {
    let order = unit.order_suppression as u8;
    let moving = u8::from(unit.modified("SuppressMoving")).wrapping_add(order);
    let turning = u8::from(unit.modified("SuppressTurning")).wrapping_add(order);
    for variant in &mut mover.variants {
        variant.unit.set_u8(0x4d, moving);
        variant.unit.set_u8(0x4e, turning);
    }
}

fn issue(codec: &PointCodec, mover: &mut Mover, target: (i32, i32), startup: &StartupWorld) -> Result<u8, String> {
    let rect = playable_rect(startup);
    let map = map_size(startup);
    let mut token = None;
    for variant in &mut mover.variants {
        let got = point_target(codec, &mut variant.unit, target, [0, 0, 0], 4, rect, map)
            .map_err(|Unported(reason)| reason.to_string())?
            .ok_or("0xb7ff30 refuses the target (+0x4d / +0x3b & 0x40)")?;
        if token.is_some_and(|t| t != got) {
            return Err("variants disagree on +0xf1".into());
        }
        token = Some(got);
    }
    mover.aim = target;
    token.ok_or_else(|| "a mover without variants".into())
}

/// The engine bytes of an idle unit as `0x98fee0` builds them, with the state the probe world keeps: tag `+0x10`,
/// owner `+0x44`, lifecycle flags `+0x39`, position `+0x60` (and the creation copies `+0xd0`, `+0xd8`, `+0xe0`),
/// facing `+0x7c`, the speeds `+0x10c..+0x114` (`0x99b020`) and the turn rates `+0x118` / `+0x11c` (`0x999550`:
/// `TurningRate` / `StationaryTurningRate`, scaled only by a `TurnRateMultiplier`, applied in the motion pass).
#[allow(clippy::too_many_arguments)]
pub(super) fn idle_unit_bytes(
    codec: &PointCodec,
    kind: &MoverType,
    tag: u32,
    owner: u8,
    lifecycle_flags: u8,
    position: [i32; 2],
    facing: i32,
    speed: UnitSpeed,
) -> PlannerUnit {
    let mut unit = PlannerUnit { raw: vec![0; 0x2f0], type_obj: kind.record.clone(), path_scale: kind.path_scale };
    // 0x98fee0
    unit.set_w(0x18, [0x10, 0]);
    unit.set_w(0x20, [0x10, 0]);
    unit.set_u8(0x44, 0x10);
    unit.set_u32(0x5c, 0x1010_0000);
    unit.set_u32(0xa0, 0x10_0000);
    unit.set_w(0xb0, [0x10, 0]);
    unit.set_u32(0xc4, 0x4000_0000);
    unit.set_u8(0xc8, 0xf);
    unit.set_w(0x1d8, [0x10, 0]);
    unit.set_u32(0x294, 0x1000);
    unit.set_u8(0x298, 0x10);
    // +0xf1 is 0x2e after 0x98fee0 (byte 0x2fdc970) and 0 in replay_join's hero before its first order: the writer
    // in between is not traced. Only equality with an order's +0x89 (the value 0xb7ff30 returned) reads it.
    unit.set_u8(0xf1, 0);
    unit.set_u32(0x10, tag);
    unit.set_u8(0x44, owner);
    unit.set_u8(0x39, lifecycle_flags);
    let point = (position[0], position[1]);
    unit.set_w(0x60, codec.set(point));
    unit.set_w(0xd0, codec.set(point));
    unit.set_w(0xd8, codec.pair_encode(point));
    unit.set_w(0xe0, codec.pair_encode(point));
    unit.set_u32(0x7c, facing as u32);
    unit.set_u32(0x10c, speed.max_speed as u32);
    unit.set_u32(0x110, speed.acceleration as u32);
    unit.set_u32(0x114, speed.deceleration as u32);
    unit.set_u32(0x118, i32_at(&kind.record, 0xb4) as u32);
    unit.set_u32(0x11c, i32_at(&kind.record, 0xb0) as u32);
    unit
}

/// The probe's parent time scale of `0xb17a60`: the player record `+0x198` and the game's `[+0xa0]` are 0x1000 in
/// this world (`unit_speed.rs`, `0x9884a0`).
const PARENT_TIME_SCALE: i32 = 0x1000;

/// What the crowd pass of one variant needs from the world.
struct CrowdWorld<'a> {
    startup: &'a StartupWorld,
    view: SearchView<'a>,
    units: &'a UnitPool,
    codec: &'a PointCodec,
    map_size: [i32; 2],
    max_radius: u32,
    /// `0x97ab80(16)` (playable, game `+0x2f0`) and `0x97ab40()` (the map, game `+0xd0`), as `0xb855b0` transforms
    /// them: `x0 << 12`, `y0 << 12`, `x1 * 0x1000 - 1`, `y1 * 0x1000 - 1`.
    rects: [[i32; 4]; 2],
    /// Some other unit's type has `FlagArray[ForceCollisionCheck]`.
    force_collision: bool,
}

impl CrowdWorld<'_> {
    fn game_scale(&self, field: &str) -> Result<i32, String> {
        let (_, layers) = self.startup.script_catalog.record_layers("game", "Dflt")?;
        layers.iter().rev().find_map(|r| scalar(r, field)).and_then(parse_fixed)
            .ok_or_else(|| format!("missing or invalid CGame.{field}"))
    }

    /// 0xb7d7f0. The ordered pair table at 0x26ec9e0 is asymmetric for catapults.
    fn pair_radius(&self, a: &Unit, b: &Unit) -> Result<i32, String> {
        const OVERLAP: [[u8; 5]; 5] = [
            [0, 0, 0, 0, 0], [0, 1, 1, 1, 1], [0, 1, 0, 1, 1], [0, 1, 1, 0, 1], [0, 0, 0, 0, 1],
        ];
        if !a.is_alive() || !b.is_alive() {
            return Err("0xb7d7f0: dead radius".into());
        }
        let x = self.startup.overlap_kind(a)? as usize;
        let y = self.startup.overlap_kind(b)? as usize;
        let sum = (a.radius() + b.radius()) as i32;
        if OVERLAP.get(x).and_then(|row| row.get(y)).ok_or("0xb7d7f0: invalid overlap kind")? == &0 {
            return Ok(sum);
        }
        if self.allied(a, b) {
            if x == y && matches!(x, 1 | 4) {
                let scale = self.game_scale(if x == 1 { "HeroOverlapPercent" } else { "CatapultOverlapPercent" })?;
                return Ok(mul(scale, sum));
            }
        } else if x == 3 || y == 3 || (x == 1 && y == 1) {
            return Ok(sum);
        }
        Ok((a.radius().min(b.radius()) as i32 - 0x100).max(0x200))
    }

    fn allied(&self, a: &Unit, b: &Unit) -> bool {
        let ally = |owner: u8, target: u8| self.view.alliance_mask(0, owner.into()) >> target & 1 != 0;
        ally(a.owner, b.owner) && ally(b.owner, a.owner)
    }

    /// 0xb7e680 and the shared candidate mask in 0xb7b3d0 / 0xb86c40.
    /// Passing this filter still requires the actual neighbour solver.
    fn can_interact(&self, tag: u32, mask: u32, other: u32) -> Result<bool, String> {
        let a = self.units.get(tag).ok_or("missing mover")?;
        let b = self.units.get(other).ok_or("stale motion candidate")?;
        if mask & self.startup.collision_mask(&b.unit_type)? == 0 { return Ok(false); }
        let kind = self.startup.overlap_kind(a)?;
        if kind == 1 && suppresses_collision(b) { return Ok(false); }
        if !self.allied(a, b) { return Ok(true); }
        if (kind == 3) != (self.startup.overlap_kind(b)? == 3) { return Ok(false); }
        for u in [a, b] {
            if self.startup.unit_flag(&u.unit_type, "AllyCollisionDisabled")?
                || u.buffs.values().flatten().any(|s| s.state == 0 && s.flags.get("SuppressAllyCollision") == Some(&true))
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

impl Motion {
    /// The part of `0x999160` before the behaviors `0xa5a570` (`0x99921b`): the damage timers, the arrival `0xb79f80`
    /// and the ability tick `0x9b6860`. True when the unit reached the point of its move order.
    pub(super) fn begin_unit_update(&mut self, startup: &StartupWorld, tag: u32, effects: &mut dyn CastEffects,
        serial: &mut hots_replay_core::sync_checksum::subsystems::OrderSerial) -> Result<bool, String> {
        effects.raise(&mut self.trigger_events);
        self.morphs.retain(|&tag, _| effects.unit(tag).is_some());
        // 0x999191: advance the delay timer before any cast can reset it.
        let clock = self.movers.get(&tag).map_or(0x1000, |mover| mover.variants[0].unit.i32(0x294));
        let [taken, dealt] = effects.tick_damage_timers(tag, clock);
        if let Some(mover) = self.movers.get_mut(&tag) {
            for variant in &mut mover.variants {
                let u = &mut variant.unit;
                for (time, flag, bit, at) in [(taken, 0x3b, 8, 0x2a4), (dealt, 0x42, 0x40, 0x2a0)] {
                    if let Some(time) = time {
                        u.set_u8(flag, u.u8(flag) | bit);
                        u.set_u32(at, time as u32);
                    }
                }
            }
        }
        // 0x9991ed: 0xb79f80 is the first of the unit's passes.
        let mut arrived = false;
        // With a mover object that is its vt+0x48 (0xb79fbd).
        if let Some(mover) = self.movers.get_mut(&tag).filter(|mover| mover.flight.is_none()) {
            if mover.cast.is_some() {
                self.arrive_cast(tag)?;
                // The turn of 0xb79f80 is the unit's own at once: the effects this step launches read it.
                let mover = self.movers.get_mut(&tag).expect("checked above");
                let facing = cast::agreed(mover, |u| u.i32(0x7c), "the facing +0x7c")?;
                if mover.facing != facing {
                    mover.facing = facing;
                    effects.turned(tag, facing);
                }
            } else if let Some(head) = mover.order.filter(|head| head.index != 2) {
                arrived = reach_order_point(mover, &self.codec, head)?;
            }
        }
        // 0x99920f: the ability tick 0x9b6860 comes before the behaviors, the cooldowns and the queue.
        let level = match effects.unit(tag) {
            Some(unit) => self.acquire_level(startup, tag, &unit.unit_type)?,
            None => 0,
        };
        let ordered = self.queue_head(tag).is_some();
        effects.tick_weapons(tag, clock, level, ordered)?;
        self.tick_abilities(startup, tag, effects, serial)?;
        effects.raise(&mut self.trigger_events);
        Ok(arrived)
    }

    /// The rest of `0x999160` after the behaviors: the cooldowns `0xb774f0`, the order queue `0xb8c760` and the
    /// regeneration `0xaac220`. A cast order launches its effects through `effects`.
    pub(super) fn finish_unit_update(&mut self, startup: &StartupWorld, tag: u32, arrived: bool,
        effects: &mut dyn CastEffects) -> Result<(), String> {
        // 0x999160 -> 0xb774f0 (before the queue tick): the unit's cooldown list counts down unless +0x3b & 0x20
        // or +0x38 & 8 (0x9bbd70). The step is 0x1000 through the query 0x16 (0xa58e90, with unit+0x156 & 2: the
        // buffs' RateMultiplierArray[1], SModification +0x1390, which `simple_buff` refuses) and the time scale
        // +0x294 (none modelled), then 0xb25940.
        // 0xb25940 leaves an entry whose total is not positive, so only a list with such an entry needs the gate.
        // 0xb774a0: the charge list (0xb23670) first, by the same step.
        if effects.cooldowns(tag).is_some_and(|list| list.entries.iter().any(|entry| entry.total > 0))
            || effects.charges(tag).is_some_and(|list| list.ticks())
        {
            let mover = self.movers.get(&tag).ok_or_else(|| {
                format!("cooldowns of unit {tag:#x} without a mover: the gate bytes +0x38 / +0x3b are not modelled")
            })?;
            let unit = &mover.variants[0].unit;
            if mover.variants.iter().any(|v| v.unit.u8(0x3b) & 0x20 != unit.u8(0x3b) & 0x20
                || v.unit.u8(0x38) & 8 != unit.u8(0x38) & 8)
            {
                return Err("0x999160: the mover variants disagree on +0x38 / +0x3b".into());
            }
            if unit.u8(0x3b) & 0x20 == 0 && unit.u8(0x38) & 8 == 0 {
                if let Some(charges) = effects.charges(tag) {
                    charges.tick(0x1000);
                }
                if let Some(cooldowns) = effects.cooldowns(tag) {
                    cooldowns.tick(0x1000);
                }
            }
        }
        self.tick_morph(tag, effects)?;
        let Some(mover) = self.movers.get_mut(&tag) else {
            return effects.regenerate(tag, None);
        };
        // 0x999240: the queue tick 0xb8c760. 0xb8d890 leaves a suspended head (+0x53) alone.
        if mover.flight.is_some() {
        } else if mover.cast.is_some() {
            self.tick_cast(startup, tag, effects)?;
        } else if let Some(head) = mover.order.filter(|_| arrived) {
            if mover.variants.iter().all(|v| v.unit.u8(0xa3) == 4) {
                for v in &mut mover.variants {
                    v.unit.set_u8(0xa3, 0);
                }
                mover.order = None;
                self.trigger_events.push((
                    ScriptEvent::UnitAbility { unit: tag, target: Some(head.target.into()), abil: mover.abil().clone(), index: head.index, stage: -6 },
                    format!("move completed by unit {tag:#x} (0xb9abd0)"),
                ));
            }
        }
        // The tail jump 0xaac220 observes costs paid by this tick's cast.
        let taken = effects.unit(tag).and_then(|unit| unit.damage_taken_time);
        let gates = self.movers.get(&tag).map(|m| {
            let read = |v: &Variant| {
                let u = &v.unit;
                super::regen::Gates {
                    clock: u.i32(0x294),
                    skip: u.u8(0x38) & 8 != 0 || u.u8(0x39) & 6 != 0,
                    inhibits: std::array::from_fn(|i| u.u8(0x55 + i) as i8),
                    elapsed: taken.map(|time| time.wrapping_shl(4)),
                    on_creep: u.u8(0x40) & 8 != 0,
                }
            };
            let first = read(&m.variants[0]);
            if m.variants.iter().any(|v| read(v) != first) {
                return Err(format!("0xaac220: regeneration gates disagree for {tag:#x}"));
            }
            Ok(first)
        }).transpose()?;
        effects.regenerate(tag, gates)?;
        // The unit's events join the engine queue before the next unit's effects add theirs.
        effects.raise(&mut self.trigger_events);
        Ok(())
    }

    /// The loop step recycles the placeholders (`0xa3eab0` at `0x9859b5`) after the unit walks `0x999550`; the other
    /// placeholder users `0xbc38c9`, `0xbc4294`, `0xc599c0` are not ported.
    pub(super) fn end_unit_walk(&mut self) {
        self.placeholders.recycle();
    }

    /// What the unit walk of `0x999550` over the movers keeps from unit to unit.
    pub(super) fn begin_walk(&self, startup: &StartupWorld, units: &UnitPool) -> Result<Walk, String> {
        let playable = startup.map.playable_bounds.map(|v| v as i32);
        let cells = |c: [i32; 4]| [c[0] << 12, c[1] << 12, c[2] * 0x1000 - 1, c[3] * 0x1000 - 1];
        let mut forced = BTreeSet::new();
        for (tag, unit) in units.iter() {
            if startup.unit_flag(&unit.unit_type, "ForceCollisionCheck")? {
                forced.insert(tag);
            }
        }
        Ok(Walk {
            map: map_size(startup),
            max_radius: units.grid_max_radius(),
            rects: [cells(playable), cells([0, 0, startup.map.width as i32, startup.map.height as i32])],
            forced,
            // 0x999550 writes +0x74 in list order. A later neighbour still has
            // last tick's velocity. Positions stay unchanged until the crowd pass.
            neighbours: self.movers.iter()
                .map(|(&tag, m)| (tag, Neighbour::read(&m.variants[0].unit, &self.codec))).collect(),
        })
    }

    /// One unit of that walk, in list order: the speeds (`0x99b020`), the turn rates and the move pass (`0x996ac0` ->
    /// `0xb80b60` -> `0xb816f0` for a move state above 7). `flight`: the unit's mover object has moved it (true: to its
    /// end). Every variant of a mover runs; their unit bytes must agree after the crowd pass.
    pub(super) fn walk_unit(&mut self, walk: &mut Walk, view: SearchView<'_>, units: &UnitPool, tag: u32,
        fact: Option<Hypothesis>, flight: Option<bool>, game_loop: u32) -> Result<(), String> {
        let startup = view.startup;
        let Some(mover) = self.movers.get_mut(&tag) else { return Ok(()) };
        let unit = units.get(tag).ok_or("mover of a removed unit")?;
        sync_suppression(mover, unit);
        take_facing(mover, unit.facing);
        let (speed, turn) = super::unit_speed::motion_rates(tag, unit, startup)?;
        let suppressed = suppresses_collision(unit);
        // EBehaviorState 85 maps to bit 86 at +0x148. 0xb842ab reads it for direct movement.
        let line = unit.buffs.values().flatten()
            .any(|s| s.state == 0 && s.flags.get("LineMovement") == Some(&true));
        let fact = fact.ok_or("0xa84f50: no layer inputs for a mover")?;
        let hostile = fact.hostile_bit && fact.flags_14f & 8 == 0;
        let player_blocks = match fact.player_blocks {
            Some(blocks) => blocks,
            None if hostile => return Err(format!("0xa84f50: owner record bit 9 of {tag:#x} has no source")),
            None => false,
        };
        let layer = LayerDesc::for_unit(mover.kind.path_mode, unit.owner, hostile, player_blocks, Some(fact.alliance))?;
        for variant in &mut mover.variants {
            variant.hypothesis = fact;
            variant.layer = layer.clone();
            let raw = &mut variant.unit;
            let v30 = raw.u32(0x30);
            raw.set_u32(0x30, if fact.hostile_bit { v30 | 0x1_0000 } else { v30 & !0x1_0000 });
            raw.set_u8(0x14f, (raw.u8(0x14f) & !0xc) | fact.flags_14f);
        }
        let world = CrowdWorld { startup, view, units, codec: &self.codec, map_size: walk.map, max_radius: walk.max_radius, rects: walk.rects, force_collision: walk.other_forced(tag) };
        for variant in &mut mover.variants {
            let raw = &mut variant.unit;
            raw.set_u8(0x14e, (raw.u8(0x14e) & !4) | if suppressed { 4 } else { 0 });
            raw.set_u8(0x152, (raw.u8(0x152) & !0x40) | if line { 0x40 } else { 0 });
            raw.set_u32(0x10c, speed.max_speed as u32);
            raw.set_u32(0x110, speed.acceleration as u32);
            raw.set_u32(0x114, speed.deceleration as u32);
            raw.set_u32(0x118, mul(i32_at(&mover.kind.record, 0xb4), turn) as u32);
            raw.set_u32(0x11c, mul(i32_at(&mover.kind.record, 0xb0), turn) as u32);
            if let Some(arrived) = flight {
                flight::carried(raw, &self.codec, unit.position, arrived)?;
                continue;
            }
            // 0xb80b60 without a mover object (+0x1d0): a unit with +0x4d > 0 or +0x3b & 0x40 stops before the
            // idle and braking updates; from state 7 it falls to 0, from a move state to 8.
            if raw.u8(0x4d) as i8 > 0 || raw.u8(0x3b) & 0x40 != 0 {
                match raw.u8(0xa3) {
                    0..=6 => {}
                    7 => raw.set_u8(0xa3, 0),
                    state => {
                        return Err(format!("0xb80b60: suppressed unit {tag:#x} leaves move state {state} for 8 (not ported)"));
                    }
                }
            } else if raw.u8(0xa3) == 0 && vel(raw) != [0, 0] {
                let next = idle_velocity(vel(raw), raw.i32(0x10c));
                set_pair(raw, 0x74, next);
            } else if raw.u8(0xa3) == 7 {
                // 0xb80cd8: braking after queue cancellation. Normalize
                // before applying the reduced speed, retaining the old path
                // until this unit actually stops.
                let mut velocity = vel(raw);
                let left = (normalize(&mut velocity) as i32).wrapping_sub(raw.i32(0x114));
                if left <= 0 {
                    raw.set_u8(0xa3, 0);
                    raw.set_u32(0xfc, 0x8000);
                    raw.set_w(0xd0, raw.w(0x60));
                }
                set_pair(raw, 0x74, velocity.map(|c| mul(c, left.max(0))));
            } else if raw.u8(0xa3) > 7 {
                move_variant(variant, &mover.kind, &world, game_loop, &walk.neighbours)?;
            }
        }
        let state = Neighbour::read(&mover.variants[0].unit, &self.codec);
        if mover.variants.iter().any(|v| Neighbour::read(&v.unit, &self.codec) != state) {
            return Err(format!("0xb816f0: movement of {tag:#x} depends on unsourced mover bytes"));
        }
        walk.neighbours.insert(tag, state);
        Ok(())
    }

    /// The crowd pass `0xb855b0`.
    pub(super) fn crowd(&mut self, walk: &Walk, view: SearchView<'_>, units: &mut UnitPool,
        footprints: &[UnitFootprint], game_loop: u32) -> Result<(), String> {
        if self.movers.is_empty() {
            self.tick_managers(footprints);
            return Ok(());
        }
        let startup = view.startup;
        let order: Vec<u32> = units.tags_in_list_order().collect();
        let Walk { map, max_radius, rects, .. } = *walk;
        let other_forced = |tag| walk.other_forced(tag);
        // 0xb855b0 starts with the manager's tick 0xa847e0 (B rebuilt after a removal).
        self.tick_managers(footprints);
        // 0xb855b0 builds one list, then walks the entire list per round.
        // Changes to a neighbour are visible even before its first turn.
        let mut listed = BTreeSet::new();
        for &tag in &order {
            let Some(mover) = self.movers.get_mut(&tag) else { continue };
            let world = CrowdWorld { startup, view, units, codec: &self.codec, map_size: map, max_radius, rects, force_collision: other_forced(tag) };
            let mut active = None;
            for variant in &mut mover.variants {
                let yes = crowd_start(variant, &mover.kind, &world)?;
                if active.replace(yes).is_some_and(|prior| prior != yes) {
                    return Err(format!("0xb855b0: ambiguous list membership for {tag:#x}"));
                }
            }
            if active == Some(true) { listed.insert(tag); }
        }
        for round in 0..4 {
            for &tag in order.iter().filter(|t| listed.contains(*t)) {
                let mover = &self.movers[&tag];
                let ready = |v: &Variant| {
                    let u = &v.unit;
                    match round {
                        0 => u.u8(0x3b) & 2 != 0,
                        1 => u.u8(0x3a) & 0x80 != 0 || u.u8(0x3b) & 1 != 0,
                        _ => u.u8(0x3b) & 2 != 0 && u.u8(0xa3) < 6 && vel(u) == [0, 0],
                    }
                };
                if mover.variants.iter().any(|v| ready(v) != ready(&mover.variants[0])) {
                    return Err(format!("0xb855b0: ambiguous round for {tag:#x}"));
                }
                if !ready(&mover.variants[0]) { continue; }
                let world = CrowdWorld { startup, view, units, codec: &self.codec, map_size: map, max_radius, rects, force_collision: other_forced(tag) };
                let mut mover = self.movers.remove(&tag).unwrap();
                let result = solve(&mut mover, &world, &mut self.movers);
                self.movers.insert(tag, mover);
                result?;
            }
        }
        let mut moved = Vec::new();
        for &tag in &order {
            let Some(mover) = self.movers.get_mut(&tag) else { continue };
            let world = CrowdWorld { startup, view, units, codec: &self.codec, map_size: map, max_radius, rects, force_collision: other_forced(tag) };
            let mut idle = None;
            for variant in &mut mover.variants {
                let raised = crowd_finish(variant, &mover.kind, &world, listed.contains(&tag), mover.cast.is_some(),
                    mover.order.is_some() || mover.queued.is_some())?;
                if idle.replace(raised).is_some_and(|prior| prior != raised) {
                    return Err(format!("unit {tag:#x}: idle event depends on unsourced mover bytes"));
                }
            }
            let first = &mover.variants[0];
            for other in &mover.variants[1..] {
                if let Some(at) = (0..0x2f0).find(|&o| first.unit.raw[o] != other.unit.raw[o]) {
                    return Err(format!(
                        "unit {tag:#x} byte +{at:#x} depends on bytes without a source: {:?} gives {:#x}, {:?} gives {:#x}",
                        first.hypothesis, first.unit.raw[at], other.hypothesis, other.unit.raw[at]
                    ));
                }
            }
            // Only exact arrivals of a single point order are handled above.
            if mover.order.is_some() && mover.flight.is_none() && !(9..=12).contains(&first.unit.u8(0xa3)) {
                return Err(format!(
                    "unit {tag:#x} left the moving states (+0xa3 = {}) at loop {game_loop}: order completion is not ported",
                    first.unit.u8(0xa3)
                ));
            }
            // 0xb868d7: `0xadcf30(unit, at rest)` for a change either way, so also for a cast that starts from rest.
            if idle == Some(true) {
                self.trigger_events
                    .push((ScriptEvent::UnitBecomesIdle { unit: tag }, format!("unit {tag:#x} idle at loop {game_loop}")));
            }
            let (x, y) = self.codec.get(first.unit.w(0x60));
            let facing = first.unit.i32(0x7c);
            moved.push((tag, [x, y], facing));
            mover.facing = facing;
        }
        for (tag, position, facing) in moved {
            let unit = units.get_mut(tag).ok_or("mover of a removed unit")?;
            if unit.position != position {
                // 0x99bb40: a unit that moves on its own stands on the ground again.
                unit.flight_height = None;
                self.moved_units.push((tag, false));
            }
            unit.position = position;
            unit.facing = facing;
        }
        Ok(())
    }
}

/// An effect turned the unit (`0xc4e3b0` -> `0x9966d0` / `0x997f00`: `+0x7c`, `+0x39 |= 0x10`). Between two move passes
/// the unit's facing differs from the one the last pass left only through an effect.
fn take_facing(mover: &mut Mover, facing: i32) {
    if std::mem::replace(&mut mover.facing, facing) == facing {
        return;
    }
    for raw in mover.variants.iter_mut().map(|variant| &mut variant.unit) {
        raw.set_u32(0x7c, facing as u32);
        raw.set_u8(0x39, raw.u8(0x39) | 0x10);
    }
}

/// Unit `+0x14e` bit 2: bit 50 of the modification state set `+0x148`, `EBehaviorState` 49 `SuppressCollision`, set
/// while an enabled behavior stack carries `Modification.StateFlags[SuppressCollision]` (`0xa58ab0` / `0xa58e90`).
fn suppresses_collision(unit: &super::unit_pool::Unit) -> bool {
    unit.buffs
        .values()
        .flatten()
        .any(|stack| stack.state == 0 && stack.flags.get("SuppressCollision") == Some(&true))
}

/// 0xb79f80: point target reached, no push and no final turn.
/// State 4 gives result 2 at 0xb7fe50 in the unit's queue tick, completing the head at 0xb9abd0;
/// 0xb9a620 stops the matching token via 0xb884b0 (state 0) before 0xb80b60.
fn reach_order_point(mover: &mut Mover, codec: &PointCodec, order: MoveOrder) -> Result<bool, String> {
    let first = &mover.variants[0].unit;
    // 0xb79f80 compares the current position with the planner's resolved
    // goal. The order retains the click even when the path ends short.
    let goal = codec.get(first.w(0xd0));
    // For a point move +0xfc is zero. +0x100 includes occupancy growth
    // and may finish the order even when the snapped goal differs by a few units.
    let arrived = |u: &PlannerUnit| {
        let (x, y) = codec.get(u.w(0x60));
        len_sq([x - goal.0, y - goal.1]) <= i64::from(u.i32(0x100)).pow(2)
    };
    if !arrived(first) {
        return Ok(false);
    }
    for v in &mut mover.variants {
        let u = &mut v.unit;
        if codec.get(u.w(0xd0)) != goal || !arrived(u) || u.u32(0xfc) != 0 || u.u8(0x3f) & 6 != 0
            || u.u8(0xf1) != order.token || push(u) != [0, 0] || !(9..=12).contains(&u.u8(0xa3))
        {
            return Err("0xb79f80: nontrivial arrival at the order point".into());
        }
        set_pair(u, 0x74, [0, 0]);
        u.set_u8(0x3f, u.u8(0x3f) & !0x10);
        u.set_u8(0xa3, 4);
    }
    Ok(true)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Neighbour {
    velocity: [i32; 2],
    waypoint: [i32; 2],
    target: [i32; 2],
    state: u8,
    busy: bool,
}

impl Neighbour {
    fn read(u: &PlannerUnit, codec: &PointCodec) -> Self {
        Self {
            velocity: vel(u),
            waypoint: codec.pair_decode(u.w(0xd8)).into(),
            target: codec.get(u.w(0xd0)).into(),
            state: u.u8(0xa3),
            busy: u.u8(0x3d) & 8 != 0 || u.u8(0x53) as i8 > 0 || u.u8(0x3b) & 0x20 != 0,
        }
    }

    fn idle(position: [i32; 2]) -> Self {
        Self { velocity: [0, 0], waypoint: position, target: position, state: 0, busy: false }
    }
}

fn delta(a: [i32; 2], b: [i32; 2]) -> [i32; 2] {
    [a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1])]
}

impl CrowdWorld<'_> {
    fn priority(&self, u: &Unit, field: &str) -> Result<i32, String> {
        let value = self.startup.unit_catalog.lookup(&u.unit_type, |r| scalar(r, field))
            .map_err(|e| e.to_string())?.unwrap_or("0");
        value.parse().map_err(|_| format!("0xb7c4c0: invalid {field} {value}"))
    }

    fn rank(&self, owner: u8) -> i8 {
        match self.startup.player_type[usize::from(owner)] as i8 {
            0 => 2,
            kind => kind,
        }
    }

    /// 0xb7c4c0, 0xb7e630, then the order direction test in 0xb7b3d0.
    fn yields_to(&self, a: &Unit, b: &Unit, n: Neighbour) -> Result<bool, String> {
        if !self.startup.unit_flag(&b.unit_type, "Movable")? {
            return Ok(false);
        }
        let allied = self.allied(a, b);
        let field = if allied { "AlliedPushPriority" } else { "PushPriority" };
        let diff = self.priority(a, field)?.wrapping_sub(self.priority(b, field)?);
        if diff != 0 {
            return Ok(diff > 0);
        }
        if b.lifecycle_flags & 1 != 0 || n.state < 9 {
            return Ok(false);
        }
        if allied {
            if self.rank(a.owner) != self.rank(b.owner) {
                return Ok(self.rank(a.owner) < self.rank(b.owner));
            }
        }
        Ok(!n.busy)
    }

    fn skips_yielding_pair(&self, a: &Unit, b: &Unit, n: Neighbour) -> Result<bool, String> {
        if !self.yields_to(a, b, n)? {
            return Ok(false);
        }
        if self.view.alliance_mask(2, b.owner.into()) >> a.owner & 1 == 0
            && self.view.alliance_mask(0, b.owner.into()) >> a.owner & 1 != 0 {
            return Ok(true);
        }
        // The only running orders in Motion are point moves (vt+0x78 = 0xb99450).
        Ok(match n.state {
            0 => true,
            7 => false,
            _ => dot(delta(n.waypoint, b.position), delta(b.position, a.position)) >= 0,
        })
    }
}

/// 0xb7b3d0 shifts each product separately, including negative components.
fn dot(a: [i32; 2], b: [i32; 2]) -> i32 {
    mul(a[0], b[0]).wrapping_add(mul(a[1], b[1]))
}

fn skip_avoidance(v: [i32; 2], delta: [i32; 2], other: [i32; 2], scale: i32) -> bool {
    if dot(delta, v) < 0 {
        return true;
    }
    let projection = dot(other, v);
    let speed_sq = dot(v, v);
    projection > 0 && speed_sq > 0 && ((i64::from(projection) << 12) / i64::from(speed_sq)) as i32 > scale
}

/// 0xb816f0 for one variant, including the 0xb7b3d0 velocity gates.
fn move_variant(
    variant: &mut Variant, kind: &MoverType, world: &CrowdWorld, game_loop: u32,
    states: &BTreeMap<u32, Neighbour>,
) -> Result<(), String> {
    let info = MoverInfo {
        layer: variant.layer,
        turn_before_move: kind.turn_before_move,
        collision_mask: (i32_at(&kind.record, 0x48) as u32 | variant.unit.u32(0x2e4)) & !variant.unit.u32(0x2e8),
    };
    let mut mover_world = MoverWorld {
        mesh: &mut variant.manager.dynamic_mesh,
        layers: &mut variant.layers,
        nav_counter: variant.manager.counter,
        word_388: variant.manager.word_388,
        ring: &mut variant.ring,
        codec: world.codec,
        game_loop: game_loop as i32,
        map_size: world.map_size,
        stats: PathStats::default(),
    };
    let tag = variant.unit.u32(0x10);
    let index = (tag >> 22) as u16;
    // 0xb7df30: +0x3a & 0x20 or +0x14e & 4 (SuppressCollision). Then 0xb7b3d0 skips every candidate whose type
    // (+0x18) lacks FlagArray[ForceCollisionCheck] (type +0xe0 & 0x10) without a write.
    let quiet = variant.unit.u8(0x3a) & 0x20 != 0 || variant.unit.u8(0x14e) & 4 != 0;
    let mut blocking_pair = None;
    let mover = world.units.get(tag).ok_or("missing mover")?;
    let position = mover.position;
    let mut neighbours = |query: &mut AvoidanceSearch<'_>| -> Result<(), Unported> {
        if quiet && !world.force_collision {
            return Ok(());
        }
        // 0xb7b3d0: 0x9a8450 circle, 0x9a8d40 excludes the unit, element bits 28..30 clear.
        let mut search = CircleSearch::new(query.center, query.reach, world.max_radius);
        search.flag_mask |= 0x7000_0000;
        search.flag_value &= 0x8fff_ffff;
        let mut candidates = world.units.circle_candidates(&search, world.map_size, SEARCH_LIMIT);
        candidates.sort_unstable_by_key(|(_, e)| (search.distance_key(*e), std::cmp::Reverse(e.unit_index())));
        for (other, element) in candidates {
            // 0x9a9050 rejects zero radius when search +0x44 is set.
            if element.radius == 0 { continue; }
            if (other >> 22) as u16 != index && world.can_interact(tag, info.collision_mask, other)
                .map_err(|_| Unported("0xb7e680: unresolved unit collision mask"))?
            {
                blocking_pair = Some((tag, other));
                let n = world.units.get(other).ok_or(Unported("0xb7b3d0: stale neighbour"))?;
                if quiet && !world.startup.unit_flag(&n.unit_type, "ForceCollisionCheck")
                    .map_err(|_| Unported("0xb7b3d0: unknown ForceCollisionCheck"))? {
                    continue;
                }
                let offset = delta(n.position, position);
                let state = states.get(&other).copied().unwrap_or_else(|| Neighbour::idle(n.position));
                let scale = world.game_scale("SkipAvoidanceSpeedScale")
                    .map_err(|_| Unported("0xb7b3d0: missing CGame.SkipAvoidanceSpeedScale"))?;
                if skip_avoidance(query.velocity, offset, state.velocity, scale) {
                    continue;
                }
                if world.startup.overlap_kind(mover).map_err(|_| Unported("0xb7b3d0: overlap class"))? == 1
                    && !world.view.unit_visible_to(n, mover.owner.into())
                        .map_err(|_| Unported("0x99dd60: neighbour visibility"))? {
                    continue;
                }
                if world.skips_yielding_pair(mover, n, state)
                    .map_err(|_| Unported("0xb7c4c0: unresolved push priority"))? {
                    continue;
                }
                let pair = world.pair_radius(mover, n).map_err(|_| Unported("0xb7d7f0: pair radius"))?;
                if world.pair_radius(n, mover).map_err(|_| Unported("0xb7d7f0: reverse pair radius"))? != pair {
                    return Err(Unported("0xb7d7f0: asymmetric avoidance radii"));
                }
                if query.consider(n.position, state.velocity, (state.state == 10).then_some(state.target),
                                  pair, (mover.radius() + n.radius()) as i32) {
                    break;
                }
            }
        }
        blocking_pair = None;
        Ok(())
    };
    let mut contacts = |center: [i32; 2], reach: i32| {
        let mut search = CircleSearch::new(center, reach, world.max_radius);
        search.flag_mask |= 0x7000_0000;
        search.flag_value &= 0x8fff_ffff;
        let mut area = 0i64;
        for (other, element) in world.units.circle_candidates(&search, world.map_size, SEARCH_LIMIT) {
            if other == tag || element.radius == 0 { continue; }
            let n = world.units.get(other).ok_or(Unported("stale destination contact"))?;
            if !n.is_alive() || n.grid_flags() & 2 != 0 || info.collision_mask & world.startup
                .collision_mask(&n.unit_type).map_err(|_| Unported("destination collision mask"))? == 0 { continue; }
            let state = states.get(&other).copied().unwrap_or_else(|| Neighbour::idle(n.position));
            let stationary = state.state < 9 && !world.skips_yielding_pair(mover, n, state)
                .map_err(|_| Unported("destination push priority"))?;
            let radius = n.radius() as i32;
            if stationary || len_sq(delta(center, state.target)) < i64::from(radius + mover.radius() as i32).pow(2) {
                area += i64::from(radius + 0x200).pow(2) >> 12;
            }
        }
        Ok(area)
    };
    ground_move_with_contacts(&mut mover_world, &mut variant.unit, &info, &mut neighbours, &mut contacts)
        .map_err(|Unported(reason)| match blocking_pair {
            Some((tag, other)) => format!("ground mover 0xb816f0: {reason}, mover {tag:#x}, neighbour {other:#x}"),
            None => format!("ground mover 0xb816f0: {reason}"),
        })?;
    Ok(())
}

fn vel(u: &PlannerUnit) -> [i32; 2] {
    [u.i32(0x74), u.i32(0x78)]
}

fn push(u: &PlannerUnit) -> [i32; 2] {
    [u.i32(0x120), u.i32(0x124)]
}

fn set_pair(u: &mut PlannerUnit, at: usize, v: [i32; 2]) {
    u.set_u32(at, v[0] as u32);
    u.set_u32(at + 4, v[1] as u32);
}

fn len_sq(v: [i32; 2]) -> i64 {
    i64::from(v[0]) * i64::from(v[0]) + i64::from(v[1]) * i64::from(v[1])
}

/// 0xb855b0 phase 1, facing and solver list membership.
fn crowd_start(v: &mut Variant, kind: &MoverType, w: &CrowdWorld) -> Result<bool, String> {
    let rec = &kind.record;
    let u = &mut v.unit;
    // Phase 1.
    if u.u8(0x3f) & 2 != 0 {
        return Err("0xb855b0: +0x3f & 2 (the velocity limit 0x30c740)".into());
    }
    set_pair(u, 0x120, [0, 0]);
    u.set_u8(0x1e0, 0);
    if u.w(0x1d0) != [0, 0] {
        // A mover object keeps its unit off the list (its vt+0x58).
        return Ok(false);
    }
    let active = (u.u8(0x4c) as i8) <= 0 && u.u8(0x3c) & 0x10 == 0 && u.u8(0x41) & 0x10 == 0 && u.u8(0x39) & 8 == 0;
    let mut listed = false;
    if active {
        if u.u8(0xa3) > 3 && vel(u) != [0, 0] {
            step_facing(u, w.codec, PARENT_TIME_SCALE)?;
        }
        if u.w(0x1b8) != [0, 0] {
            return Err("0xb855b0: the unit's force list +0x1b8".into());
        }
        if u.u8(0x3a) & 6 != 0 {
            return Err("0xb855b0: alternate mover or stats link (+0x3a & 6)".into());
        }
        if u.u8(0x39) & 0x80 != 0 {
            // 0x9b9fe0 switches the collision aspect. aspect_section verifies equal
            // masks, inner radius and footprint. after_morph_tick updates +0xf0.
            let live = w.units.get(u.u32(0x10)).ok_or("missing morph unit")?;
            if !live.morph.as_ref().is_some_and(|(_, flags)| flags & super::type_change::ASPECT_COLLIDE != 0)
                || live.radius() != i32_at(rec, 0xf0) as u32
            {
                return Err("0xb855b0: inconsistent collision aspect during morph".into());
            }
        }
        let m = (i32_at(rec, 0x48) as u32 | u.u32(0x2e4)) & !u.u32(0x2e8);
        if m & 0xff_ffff == 0 {
            if len_sq(vel(u)) > i64::from(u.i32(0x10c)).pow(2) {
                return Err("0xb855b0: the speed limit of an unlisted unit (0x30c740)".into());
            }
        } else if u.u8(0x38) & 0x40 == 0 && kind.movable {
            listed = true;
            if u.u8(0x4d) as i8 > 0 || u.u8(0x3b) & 0x40 != 0 {
                set_pair(u, 0x74, [0, 0]);
            }
            if ((u.u8(0x3f) >> 5) ^ u.u8(0x39)) & 1 != 0 {
                u.set_u8(0x3f, u.u8(0x3f) & !0x20);
                if u.u8(0x39) & 1 != 0
                    && vel(u) == [0, 0]
                    && u.u8(0xa3) < 5
                    && u.u8(0x3a) & 0x80 == 0
                    && u.u8(0x3b) & 1 == 0
                {
                    u.set_u8(0x3f, u.u8(0x3f) | 0x20);
                }
            }
            let quiet = vel(u) == [0, 0] && push(u) == [0, 0] && u.u8(0x3a) & 0x80 == 0 && u.u8(0x3b) & 1 == 0;
            // A quiet unit remains on the list. Only ForceCollisionCheck
            // re-arms the solver here, otherwise keep the previous bits.
            if !quiet || w.startup.unit_flag(
                &w.units.get(u.u32(0x10)).ok_or("missing mover")?.unit_type, "ForceCollisionCheck",
            )? {
                u.set_u8(0x3b, (u.u8(0x3b) | 2) & !1);
                u.set_u8(0x3a, u.u8(0x3a) & 0x7f);
                u.set_u8(0x43, u.u8(0x43) & 0xfb);
            }
        } else if u.u8(0x3b) & 2 != 0 {
            return Err("0xb855b0: a stationary unit's push-out 0xb7e010".into());
        }
    }
    Ok(listed)
}

/// Final slide and position integration, returning whether event 0x37 fired.
fn crowd_finish(v: &mut Variant, kind: &MoverType, w: &CrowdWorld, listed: bool, cast_head: bool, moves: bool) -> Result<bool, String> {
    // Phase 3.
    if listed {
        let u = &mut v.unit;
        u.set_u8(0x3b, u.u8(0x3b) & 0xfd);
        if u.u8(0xa3) < 2 && !w.startup.unit_flag(
            &w.units.get(u.u32(0x10)).ok_or("missing mover")?.unit_type, "DisableLeashing",
        )? {
            // 0xb85bef: only the initial leash interval schedules another
            // collision pass. A resting body at its anchor stays asleep.
            if u.u8(0x3f) & 2 != 0 { u.set_u32(0xfc, 0); }
            if u.i32(0xfc) >= 0x8000 {
                if w.codec.get(u.w(0x60)) != w.codec.get(u.w(0xd0)) {
                    return Err("0xb855b0: displaced idle unit needs leash check 0xb99310".into());
                }
            } else if vel(u) == [0, 0] {
                u.set_u32(0xfc, u.u32(0xfc).wrapping_add(0x1000));
                u.set_w(0xd0, u.w(0x60));
                u.set_u8(0x3b, u.u8(0x3b) | 2);
            } else {
                u.set_u32(0xfc, 0);
            }
        }
        if vel(u) != [0, 0] || u.u8(0x3a) & 0x80 != 0 || u.u8(0x3b) & 1 != 0 {
            let p = push(u);
            let lift = |c: i32| ((i64::from(c) * i64::from(c)) >> 12) as u32;
            let limit = i64::from(u.i32(0x10c)) + i64::from(sqrt(lift(p[0]).wrapping_add(lift(p[1])))) + 0x200;
            // 0xb85c3c: a faster body is cut to the limit along its direction (0x30c740 normalises in place).
            if len_sq(vel(u)) > limit * limit {
                let mut next = vel(u);
                normalize(&mut next);
                set_pair(u, 0x74, next.map(|c| mul(c, limit as i32)));
            }
            slide(v, w)?;
        }
    }
    // Phase 4.
    let u = &mut v.unit;
    let mut idle = false;
    let gate = (u.i32(0x28).wrapping_add(1) & !1) == 0
        && (u.u8(0x4c) as i8) <= 0
        && u.u8(0x3c) & 0x10 == 0
        && u.u8(0x41) & 0x10 == 0;
    if gate {
        let p = push(u);
        let d = [p[0].wrapping_add(u.i32(0x74)), p[1].wrapping_add(u.i32(0x78))];
        if d != [0, 0] && u.u8(0x3b) & 0x20 == 0 && kind.movable {
            let (x, y) = w.codec.get(u.w(0x60));
            let inside = |r: [i32; 4]| x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3];
            let r = if inside(w.rects[0]) { w.rects[0] } else { w.rects[1] };
            let n = [x.wrapping_add(d[0]).max(r[0]).min(r[2]), y.wrapping_add(d[1]).max(r[1]).min(r[3])];
            set_pair(u, 0x74, [n[0].wrapping_sub(x).wrapping_sub(p[0]), n[1].wrapping_sub(y).wrapping_sub(p[1])]);
            u.set_w(0x60, w.codec.set((n[0], n[1])));
            // +0x68 (the height, 0x99bb40) and the moved-unit set 0xb4bad0 are not kept.
            u.set_u8(0x3b, u.u8(0x3b) | 2);
            u.set_u8(0x39, u.u8(0x39) | 0x10);
        }
        // +0x43 bit 3 = (+0x3a & 0x20) || (+0x14e & 4).
        let quiet = u.u8(0x3a) & 0x20 != 0 || u.u8(0x14e) & 4 != 0;
        u.set_u8(0x43, (u.u8(0x43) & !8) | if quiet { 8 } else { 0 });
        let h = u.u8(0x3f);
        u.set_u8(0x3f, (h & !0xe) | ((h << 1) & 0xc));
        if u.u8(0x42) & 0x30 != 0 {
            // A flight ended here: 0xb8dfd0 looks for orders of class 0xc with +0x21 & 4, which a cast is not.
            if u.u8(0x42) & 0x10 != 0 || moves {
                return Err("0xb855b0: +0x42 & 0x30 with move orders (0xb8dfd0)".into());
            }
            u.set_u8(0x42, u.u8(0x42) & !0x20);
        }
        // 0xb86771: at rest = 0x994e40(unit) and 0xb7fe50(unit) in {1, 2}. 0x994e40 first asks the queue head's
        // vt+0x70(order, 0): a CAbilEffectTarget order's is 0xb18c70 (`xor al, al`), so a casting unit is never at
        // rest. Otherwise, by the move state: 5..7 and 9..12 give 0, so k = 0 without 0x994e40.
        let state = u.u8(0xa3);
        if !cast_head && !matches!(state, 0 | 5..=7 | 9..=12) {
            return Err(format!("0xb855b0: 0xb7fe50 / 0x994e40 for move state {state}"));
        }
        let old = u.u8(0x3c);
        let at_rest = !cast_head && state == 0 && u.u8(0x39) & 6 == 0;
        u.set_u8(0x3c, if at_rest { old & !0x80 } else { old | 0x80 });
        idle = (old ^ u.u8(0x3c)) & 0x80 != 0;
    }
    // 0x9b3170 clears +0x39 bit 4 later in the frame (0x9b3372 / 0x9b38c2); replay_join's hero shows it clear after
    // every tick.
    let u = &mut v.unit;
    u.set_u8(0x39, u.u8(0x39) & 0xef);
    Ok(idle)
}

/// The unit's ground layer (`0xa84f50` -> `0xa780f0`) in the variant's layer slots.
fn ground_layer(v: &mut Variant) -> Result<NavLayer, String> {
    let (code, id) = v.layers.acquire(v.manager.counter, &v.layer);
    if code != 3 {
        return Err("0xa780f0: the unit's layer description does not build a layer".into());
    }
    v.layers.get(id, v.manager.word_388).cloned().ok_or_else(|| "layer id equals the manager +0x388".into())
}

/// `0xb879b0(unit, &out, {&vel, &push})`.
fn slide(v: &mut Variant, w: &CrowdWorld) -> Result<SlideResult, String> {
    let layer = ground_layer(v)?;
    let (mut velocity, mut pushed) = (vel(&v.unit), push(&v.unit));
    let alliance = v.hypothesis.alliance;
    let result = crowd_slide(
        &mut v.manager.dynamic_mesh,
        &layer,
        &mut v.ring,
        w.codec,
        &mut v.unit,
        alliance,
        &mut velocity,
        &mut pushed,
    )?;
    set_pair(&mut v.unit, 0x74, velocity);
    set_pair(&mut v.unit, 0x120, pushed);
    Ok(result)
}

/// All variants must agree before one physical interaction is applied.
fn body(m: &Mover) -> Result<&PlannerUnit, String> {
    let u = &m.variants[0].unit;
    for v in &m.variants {
        if push(&v.unit) != [0, 0] || vel(&v.unit) != vel(u)
            || [0x3a, 0x3b, 0x3f, 0x43, 0xa3, 0xc8].iter().any(|&off| v.unit.u8(off) != u.u8(off))
            || v.unit.i32(0x10c) != u.i32(0x10c)
        {
            return Err("0xb86c40: external push or ambiguous collision state".into());
        }
    }
    Ok(u)
}

/// 0xb86c40, equal-priority allied point orders. The first share is
/// the remainder after rounding the neighbour's share down (even for negatives).
fn separation(mut rel: [i32; 2], initial: [i32; 2], radius: i32, weight: i32) -> Result<[[i32; 2]; 2], String> {
    let sign = if i64::from(initial[0]) * i64::from(rel[0]) + i64::from(initial[1]) * i64::from(rel[1]) >= 0 { -1 } else { 1 };
    let original = rel;
    if normalize(&mut rel) == 0 { return Err("0xb86c40: coincident centres need facing".into()); }
    let correction = std::array::from_fn::<_, 2, _>(|i| original[i] + sign * mul(rel[i], radius + 4));
    let part = correction.map(|c| mul(c, weight));
    Ok([delta(correction, part), part.map(|c| -c)])
}

// 0xb80d5b / 0xb8152f. An idle unit can retain displacement from
// the previous crowd pass. Cap its magnitude before subtracting friction.
fn idle_velocity(mut velocity: [i32; 2], speed: i32) -> [i32; 2] {
    let quarter = speed / 4;
    let length = normalize(&mut velocity) as i32;
    let remaining = (length.min(speed - quarter) - quarter).max(0);
    velocity.map(|axis| mul(axis, remaining))
}

#[test]
fn idle_displacement_decays_and_is_capped() {
    assert_eq!(idle_velocity([-41, -13], 1024), [0, 0]);
    assert_eq!(idle_velocity([4096, 0], 1024), [512, 0]);
    assert_eq!(idle_velocity([0, -512], 1024), [0, -256]);
}

fn resolve_pair(w: &CrowdWorld, a: &Unit, b: &Unit, m: &mut Mover, n: &mut Mover, rel: [i32; 2], radius: i32) -> Result<(), String> {
    let (u, v) = (body(m)?, body(n)?);
    // 0xb7e630 accepts a moving body, or an order whose head answers
    // vt+0x78. Only idle bodies without a head and point moves are modeled.
    let moving = |body: &PlannerUnit, mover: &Mover| match body.u8(0xa3) {
        9.. => Ok(true),
        0 if mover.order.is_none() && mover.cast.is_none() => Ok(false),
        _ => Err("0xb7e630: unresolved collision order"),
    };
    let active = (moving(u, m)?, moving(v, n)?);
    if !w.allied(a, b) || !m.kind.movable || !n.kind.movable ||
        [u, v].iter().any(|t| t.u8(0xc8) & 0x40 != 0 || t.i32(0x10c) <= 0)
    {
        return Err(format!("0xb86c40: contact outside allied point movement {:#x}/{:#x}, states {}/{}",
            u.u32(0x10), v.u32(0x10), u.u8(0xa3), v.u8(0xa3)));
    }
    let priority = w.priority(a, "AlliedPushPriority")?.cmp(&w.priority(b, "AlliedPushPriority")?)
        .then_with(|| w.rank(b.owner).cmp(&w.rank(a.owner)))
        .then_with(|| (v.u8(0x43) & 8).cmp(&(u.u8(0x43) & 8)));
    use std::cmp::Ordering::*;
    let weight = match priority {
        Greater => 0x1000,
        Less => 0,
        // The entire correction goes to the active mover for an idle ally.
        Equal if active == (true, false) => 0,
        Equal if active == (false, true) => 0x1000,
        // 0xb876ec is shared by both equal activity cases. Two idle
        // allies still separate when their collision circles overlap.
        Equal => match u.i32(0x10c).cmp(&v.i32(0x10c)) {
            Less => 0xe00,
            Greater => 0x200,
            Equal => match len_sq(vel(u)).cmp(&len_sq(vel(v))) {
                Less => 0x200,
                Greater => 0xe00,
                Equal => 0x800,
            },
        },
    };
    let [da, db] = separation(rel, delta(b.position, a.position), radius, weight)?;
    let (_, layers) = w.startup.script_catalog.record_layers("game", "Dflt")?;
    let (lo, hi) = layers.iter().rev().find_map(|r| scalar(r, "PathingBlockerPushPriorityRange"))
        .and_then(|s| s.split_once(',')).ok_or("0xb7dfd0: missing priority range")?;
    let range = lo.trim().parse::<i32>().map_err(|e| e.to_string())?..=hi.trim().parse::<i32>().map_err(|e| e.to_string())?;
    for (mover, other, correction, displaced, neighbour) in [(m, b, da, weight < 0x1000, false), (n, a, db, weight > 0, true)] {
        let blocker = range.contains(&w.priority(other, "PushPriority")?);
        for variant in &mut mover.variants {
            let unit = &mut variant.unit;
            if neighbour { unit.set_u8(0x3b, unit.u8(0x3b) | 2); }
            if displaced { unit.set_u8(0x3a, unit.u8(0x3a) | 0x80); }
            if blocker { unit.set_u8(0x43, unit.u8(0x43) | 4); }
            // 0xb79e50 with zero external push, followed by 0x30c740.
            let mut next = [unit.i32(0x74) + correction[0], unit.i32(0x78) + correction[1]];
            let limit = unit.i32(0x10c) + 0x200;
            if len_sq(next) > i64::from(limit).pow(2) {
                normalize(&mut next);
                next = next.map(|c| mul(c, limit));
            }
            set_pair(unit, 0x74, next);
        }
    }
    Ok(())
}

/// 0xb86c40, slide followed by live pair corrections in grid order.
fn solve(m: &mut Mover, w: &CrowdWorld, states: &mut BTreeMap<u32, Mover>) -> Result<(), String> {
    let p = w.codec.get(m.variants[0].unit.w(0x60));
    let mut q = slide(&mut m.variants[0], w)?.end;
    let first = m.variants[0].hypothesis;
    for v in &mut m.variants[1..] {
        let end = slide(v, w)?.end;
        if end != q {
            return Err(format!("0xb879b0: ambiguous slide endpoint of {:#x} ({:?} -> {q:?}, {:?} -> {end:?})",
                v.unit.u32(0x10), first, v.hypothesis));
        }
    }
    let u = body(m)?;
    let tag = u.u32(0x10);
    let speed = u.i32(0x10c);
    let rec = &m.kind.record;
    let dead = u.u8(0x39) & 6 != 0;
    let rc = i32_at(rec, if dead { 0xfc } else { 0xf8 });
    let r = i32_at(rec, if dead { 0xf4 } else { 0xf0 });
    let mk = (i32_at(rec, 0x48) as u32 | u.u32(0x2e4)) & !u.u32(0x2e8);
    if rc <= 0 || u.u8(0x3a) & 0x20 != 0 || u.u8(0x14e) & 4 != 0 || mk == 0 || r - 0x100 <= 0 {
        return Ok(());
    }
    let lift = |a: i32, b: i32| ((i64::from(a.wrapping_sub(b)).pow(2)) >> 12) as u32;
    let d = sqrt(lift(p.0, q[0]).wrapping_add(lift(p.1, q[1]))) as i32;
    let center = [(p.0.min(q[0]) - r + p.0.max(q[0]) + r) / 2, (p.1.min(q[1]) - r + p.1.max(q[1]) + r) / 2];
    // 0xb86c40 calls 0x9a9ba0 with d/2+r. CircleSearch already includes
    // max_radius in the cell bound and each element adds its own radius.
    let mut search = CircleSearch::new(center, d / 2 + r, w.max_radius);
    // 0x9a8b10 then OR 0x70000000: notably footprint structures are out.
    search.flag_mask |= 0x7000_0000;
    let index = (tag >> 22) as u16;
    // 0x9a9bd0(search, 0): the cells by quantised distance to the centre (0x2e0630 with 0x9a8ad0), handed out by
    // 0x9a9170 from the end of the sorted list, as in the avoidance search of the mover.
    let mut candidates = w.units.circle_candidates(&search, w.map_size, SEARCH_LIMIT);
    candidates.sort_unstable_by_key(|(_, e)| (search.distance_key(*e), std::cmp::Reverse(e.unit_index())));
    for (other, element) in candidates {
        if element.radius == 0 || (other >> 22) as u16 == index || !w.can_interact(tag, mk, other)? { continue; }
        if suppresses_collision(w.units.get(other).expect("live neighbour"))
            && !w.startup.unit_flag(&w.units.get(tag).expect("live mover").unit_type, "ForceCollisionCheck")?
        {
            continue;
        }
        let a = w.units.get(tag).ok_or("missing mover")?;
        let b = w.units.get(other).ok_or("missing neighbour")?;
        if b.lifecycle_flags & 8 != 0 { continue; }
        if speed <= 0 {
            return Err("0xb86c40: zero-speed pair needs both speed limits".into());
        }
        let v = states.get(&other).map_or([0, 0], |n| vel(&n.variants[0].unit));
        let predicted = [b.position[0] + v[0], b.position[1] + v[1]];
        let radius = w.pair_radius(a, b)? - 0x100;
        let relative = delta(predicted, q);
        if len_sq(relative) < i64::from(radius).pow(2) {
            let n = states.get_mut(&other).ok_or_else(|| format!("0xb86c40: untracked contact {tag:#x}/{other:#x}"))?;
            resolve_pair(w, a, b, m, n, relative, radius)?;
            let velocity = vel(&m.variants[0].unit);
            q = [p.0 + velocity[0], p.1 + velocity[1]];
        }
    }
    if w.force_collision {
        return Err("crowd solver 0xb86c40: a ForceCollisionCheck unit exists".into());
    }
    Ok(())
}

fn i32_at(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

mod cast;
mod flight;
pub(super) use flight::OrderHead;
pub(super) mod move_location;
pub(super) use cast::marker_unit;
pub(super) mod morph;
pub(super) use cast::{CastEffects, Events as CastEvents};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avoidance_checks_forward_projection_with_separate_fixed_shifts() {
        let scale = parse_fixed("0.9").unwrap();
        assert_eq!(scale, 0xe66);
        assert!(skip_avoidance([0x649, -44], [1000, 4000], [0x620, 0x16b], scale));
        assert!(skip_avoidance([1, 1], [-1, 1], [0, 0], scale));
        assert!(!skip_avoidance([4096, 0], [1, 0], [scale, 42], scale));
        assert!(skip_avoidance([4096, 0], [1, 0], [scale + 1, 42], scale));
        assert!(!skip_avoidance([4096, 0], [1, 0], [-4096, 0], scale));
        assert!(!skip_avoidance([1, 0], [1, 0], [4096, 0], scale));
    }

    #[test]
    fn stop_uses_the_instance_from_the_same_set_and_class() {
        use crate::stormreplay::world_start::{ScriptCatalog, StartupCatalog};
        let xml = br#"<Catalog>
            <CAbilStop default="1"><AbilSetId value="Group"/></CAbilStop>
            <CAbilStop id="Requested"/>
            <CAbilStop id="Instance"/>
            <CAbilStop id="Other"><AbilSetId value="Different"/></CAbilStop>
            <CAbilMove id="Move"><AbilSetId value="Group"/></CAbilMove>
            <CUnit id="Base"><AbilArray Link="Move"/><AbilArray Link="Other"/></CUnit>
            <CUnit id="Child" parent="Base"><AbilArray Link="Instance"/></CUnit>
            <CUnit id="Ambiguous" parent="Child"><AbilArray Link="Requested"/></CUnit>
        </Catalog>"#;
        let layers = [crate::stormmap::parse_catalog(&hots_game_data::Blob::from_vec(xml.to_vec())).unwrap()];
        let mut startup = StartupWorld::empty_for_test();
        startup.script_catalog = ScriptCatalog::new(&layers);
        startup.unit_catalog = StartupCatalog::new("CUnit", layers);
        let resolve = |unit| stop_ability(&startup, unit, "Requested");
        assert_eq!(resolve("Base").unwrap(), None);
        assert_eq!(resolve("Child").unwrap().as_deref(), Some("Instance"));
        assert!(resolve("Ambiguous").is_err());
    }

    /// `HeroChen`'s record from the catalogs equals the engine's type object of replay_join's hero
    /// (`hero-move-join-raw.txt`, line `type`) at every offset the mover, the repath and the crowd pass read.
    #[test]
    fn hero_chen_record_matches_engine() {
        use crate::stormmap::parse_catalog;
        use crate::stormreplay::world_start::{resolve_catalog_constants, StartupCatalog};
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/");
        let files = [
            "reports/startup-assets/core-unitdata.xml",
            "diagnostics/heroes-unitdata/files/mods/heroesdata.stormmod/base.stormdata/gamedata/unitdata.xml",
            "reports/startup-assets/chendata.xml",
        ];
        let (Ok(text), Ok(layers)) = (
            std::fs::read_to_string(format!("{root}reports/hero-move-join-raw.txt")),
            files.iter().map(|f| std::fs::read(format!("{root}{f}"))).collect::<Result<Vec<_>, _>>(),
        ) else {
            eprintln!("skipped: catalogs or the hero recording are missing");
            return;
        };
        let layers = layers
            .into_iter()
            .map(|bytes| parse_catalog(&hots_game_data::Blob::from_vec(bytes)).unwrap())
            .collect::<Vec<_>>();
        let mut startup = StartupWorld::empty_for_test();
        startup.unit_catalog = StartupCatalog::new("CUnit", resolve_catalog_constants(layers).unwrap());
        let hex = text.lines().find_map(|line| line.strip_prefix("type ")).unwrap();
        let engine: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        let (ours, path_scale) = startup.mover_record("HeroChen", 0xf00).unwrap();
        for offset in [0x48, 0x90, 0x98, 0x9c, 0xa4, 0xa8, 0xac, 0xb0, 0xb4, 0xf0, 0xf4, 0xf8, 0xfc, 0x100] {
            assert_eq!(i32_at(&ours, offset), i32_at(&engine, offset), "record +{offset:#x}");
        }
        // navp/type_block.bin: the link's +0x5dc of the same hero.
        assert_eq!(path_scale, 0x2000);
        assert!(startup.unit_flag("HeroChen", "Movable").unwrap());
        assert!(!startup.unit_flag("HeroChen", "TurnBeforeMove").unwrap());
    }

    #[test]
    fn contact_shares_round_the_neighbours_signed_part_once() {
        let changes = separation([-319, 4849], [-382, 4992], 4928, 0xe00).unwrap();
        assert_eq!(changes, [[1, -9], [-4, 63]]);
        assert!(separation([0, 0], [1, 0], 1024, 0x800).is_err());
    }

    #[test]
    fn probe_codec_round_trips() {
        let codec = probe_codec();
        for p in [(0, 0), (129024, 409600), (-5, 7), (i32::MAX, i32::MIN), (0x1234_5678, -0x0765_4321)] {
            assert_eq!(codec.get(codec.set(p)), p);
            assert_eq!(codec.pair_decode(codec.pair_encode(p)), p);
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
