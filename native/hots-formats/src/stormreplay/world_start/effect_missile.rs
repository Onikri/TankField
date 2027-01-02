//! Base98785 launch path: 0xc4b620 / 0xc4b890 -> 0xc4c400 -> 0xb7e790 / 0xb3ca40.

use super::context_life::Setters;
use super::{
    catalog_enum_int,
    replay_effects::{field, Context, Effects},
    ScriptCatalog,
};
use crate::stormmap::CatalogRecord;

pub(super) fn is_launch(class: &str) -> bool {
    // The catalog class selects slots 23 and 24 at 0xb2bf50.
    matches!(class, "CEffectLaunchMissile" | "CEffectLaunchMissileAdvanced")
}

#[derive(Clone, Copy)]
enum Location {
    Unit(u32),
    Point([i32; 3]),
}

fn location(
    host: &Effects<'_>,
    id: &str,
    layers: &[&CatalogRecord],
    path: &str,
    ctx: Context,
) -> Result<Option<Location>, String> {
    // 0xa25d10 / 0x828a40 resolve the location selector before 0xa20a50
    // reads its point. The SourceUnit and TargetUnit defaults come from
    // Core.stormmod/GameData/EffectData.xml.
    let default = if path == "LaunchLocation" { "SourceUnit" } else { "TargetUnit" };
    let value = field(layers, &format!("{path}.Value"))
        .or_else(|| field(layers, path))
        .unwrap_or(default);
    let parent = host.selector_node(field(layers, &format!("{path}.Effect")), ctx)?;
    let Some(ctx) = parent else { return Ok(None) };
    let value = value
        .parse::<i32>()
        .ok()
        .or_else(|| catalog_enum_int("EEffectLocation", value));
    let which = super::unit_motion::move_location::parse(&format!("0x828a40: effect {id:?} {path}"), |name| Ok(match name {
        // The node of the effect is picked above.
        "Effect" => String::new(),
        _ => field(layers, &format!("{path}.{name}")).unwrap_or_default().to_owned(),
    }))?;
    if which.projects() {
        let place = |value: i32| match value {
            1 => host.unit_place(ctx.caster),
            4 => host.unit_place(ctx.source),
            10 if ctx.target == 0 => host.target_place(ctx),
            10 => host.unit_place(ctx.target),
            19 => host.origin(ctx).map(|origin| origin.point),
            _ => None,
        }.map(|[x, y, _]| (x, y)).ok_or_else(|| format!("0xa21770: effect {id:?} {path} projects from location {value}"));
        let (x, y) = super::unit_motion::move_location::project_freely(host.view.startup, &which, place)?;
        // 0xa2149c: the point gets the height of the ground.
        let [x, y, z] = host.ground([x, y]);
        return Ok(Some(Location::Point([x, y, z.wrapping_add(which.offset[2])])));
    }
    let unit = |tag| host.units.get(tag).map(|_| Location::Unit(tag));
    let point = |tag| {
        host.unit_place(tag).map(Location::Point)
    };
    Ok(match value {
        Some(0) => unit(ctx.caster),
        Some(1) => point(ctx.caster),
        Some(3) => unit(ctx.source),
        Some(4) => point(ctx.source),
        Some(9) => unit(ctx.target),
        Some(10) if ctx.target == 0 => host.target_place(ctx).map(Location::Point),
        Some(10) => point(ctx.target),
        Some(19) => host.origin(ctx).map(|origin| Location::Point(origin.point)),
        _ => return Err(format!("0x828a40: effect {id:?} needs {path} selector {value:?}")),
    })
}

pub(super) fn check_impact(
    host: &Effects<'_>,
    id: &str,
    layers: &[&CatalogRecord],
    ctx: Context,
) -> Result<bool, String> {
    // Class check 0xc4d3e0 validates ImpactLocation before 0xa25600.
    Ok(location(host, id, layers, "ImpactLocation", ctx)?.is_some())
}

pub(super) fn launch(
    host: &mut Effects<'_>,
    id: &str,
    layers: &[&CatalogRecord],
    ctx: Context,
) -> Result<(), String> {
    let blocked = |rva: &str, field: &str| format!("{rva}: effect {id:?} needs {field}");
    for (path, rva) in [
        ("CritValidatorArray", "0xc4b890"),
        ("ReturnMovers", "0xc4b890"),
        ("BounceArray", "0xc57be0"),
        ("SnapshotValidator", "0xb3ad20"),
        ("PeriodicEffect", "0xb3d7d0"),
    ] {
        if layers.iter().any(|record| record.nodes.iter().any(|node| {
            node.path.as_ref() == path && node.attributes.iter().any(|(_, value)| {
                !matches!(value.as_ref(), "" | "0")
            })
        })) {
            return Err(blocked(rva, path));
        }
    }
    // EEffectMissileAdvanced. 0xc4d879: without Placement (bit 0) 0xc4d6c0 leaves the impact point, and the flags that
    // steer its search (1..3) do nothing.
    let mut placement = 0u32;
    for (index, node) in ScriptCatalog::array_slots(layers, "Flags")? {
        match (node.attribute("value"), index) {
            (Some("0"), _) => {}
            (_, 0..=3) => placement |= 1 << index,
            _ => return Err(blocked("0xc4d6c0", &format!("advanced Flags[{index}]"))),
        }
    }
    let search = field(layers, "SearchEffect").filter(|s| !s.is_empty()).map(str::to_owned);
    let shared = ScriptCatalog::array_slots(layers, "SharedFlags")?;
    let shared = |bit: u32, name: &str| shared.iter()
        .any(|(slot, node)| (*slot == bit || node.attribute("index") == Some(name)) && node.attribute("value") == Some("1"));
    // Bit 8 of `+0x130` puts the missile on the list of 0x999550's last walk.
    if search.is_some() && !shared(8, "DynamicSearchArea") {
        return Err(blocked("0x999550", "SearchEffect without DynamicSearchArea"));
    }
    if search.is_some() && shared(12, "ArriveOnSearchHit") {
        return Err(blocked("0xb3bba0", "ArriveOnSearchHit"));
    }
    // 0xc4c400: an AmmoUnit link that names no unit (empty, or a default such as `##id##Weapon` without its record:
    // 0x201a3a0 gives null) makes the unit of LaunchLocation fly itself.
    let ammo = match field(layers, "AmmoUnit").filter(|link| !link.is_empty()) {
        Some(link) => match host.catalog.contains("unit", link) {
            Some(true) => Some(link),
            Some(false) => None,
            None => return Err(blocked("0x201a3a0", &format!("the AmmoUnit link {link:?}"))),
        },
        None => None,
    };
    let existing = ammo.is_none();
    let movers = ScriptCatalog::array_slots(layers, "Movers")?;
    let mover = match movers.len() {
        // 0xc4cea0 selects nothing, and 0xb7e790 keeps the missile unit's own mover (`+0x1d0`).
        0 => match ammo {
            Some(ammo) => {
                let (_, unit) = host.catalog.record_layers("unit", ammo).map_err(|error| blocked("0xb7e790", &error))?;
                field(&unit, "Mover")
            }
            None => return Err(blocked("0xb7e790", "the mover object of the unit itself")),
        },
        1 => movers.get(&0).and_then(|entry| entry.attribute("Link")),
        _ => return Err(blocked("0xc4cea0", "mover selection beyond a single link")),
    };
    let Some(mover) = mover.filter(|link| !link.is_empty()) else {
        return Err(blocked("0xb7e790", "a mover"));
    };
    let (class, phases) = host.catalog.record_layers("mover", mover)
        .map_err(|error| blocked("0xb7e790", &error))?;
    if class != "CMoverMissile" {
        return Err(blocked("0xb7e790", &format!("{class} mover")));
    }
    let source = match location(host, id, layers, "LaunchLocation", ctx)? {
        // 0xc4c400 -> 0xa0fcf0 makes the launching unit the origin of the tree.
        Some(Location::Unit(unit)) if unit != ctx.caster => {
            return Err(blocked("0xa0fcf0", "a launching unit other than the caster as the tree's origin"));
        }
        Some(source) => source,
        None => return Err(blocked("0xa20a50", "a missing LaunchLocation")),
    };
    let Some(Location::Point([impact_x, impact_y, impact_z])) = location(host, id, layers, "ImpactLocation", ctx)? else {
        return Err(blocked("0xc58740", "impact on a unit"));
    };
    let impact = [impact_x, impact_y];
    let ammo = match (ammo, &source) {
        (Some(ammo), _) => ammo.to_owned(),
        (None, Location::Unit(unit)) => {
            if host.units.get(*unit).expect("live LaunchLocation unit").flying {
                // 0xb7e790 with a mover of the effect leaves a unit in flight alone (+0x3d & 0x40).
                return Ok(());
            }
            if host.units.mover_walk && host.units.walked != *unit {
                return Err(blocked("0x999160", "the update of a unit another unit's mover launches"));
            }
            host.units.get(*unit).expect("checked above").unit_type.clone()
        }
        (None, Location::Point(_)) => return Err(blocked("0xc4c400", "a unit to launch")),
    };
    let (_, ammo_layers) = host.catalog.record_layers("unit", &ammo).map_err(|error| blocked("0xb7e790", &error))?;
    if !existing && field(layers, "AmmoOwner.Effect").is_some_and(|link| !link.is_empty()) {
        return Err(blocked("0xa1e490", "AmmoOwner.Effect"));
    }
    let owner = match field(layers, "AmmoOwner.Value") {
        _ if existing => Some(0),
        Some("Origin" | "Creator") => host.origin(ctx).map(|origin| origin.player),
        Some("Caster") => host.units.get(ctx.caster).map(|unit| unit.owner),
        _ => return Err(blocked("0xa1e4a0", "AmmoOwner")),
    }.ok_or_else(|| blocked("0xa1e4a0", "the player of AmmoOwner"))?;
    let toward = |from: [i32; 2]| impact[0].wrapping_sub(from[0]) as u32;
    let (mut position, facing) = match &source {
        Location::Unit(unit) => {
            let launch = host.units.get(*unit).expect("live LaunchLocation unit");
            (launch.position, launch.facing)
        }
        // Without a launching unit the missile looks at the impact point (0x30d620).
        Location::Point([x, y, _]) => ([*x, *y], hots_replay_core::engine_math::atan2(
            toward([*x, *y]), y.wrapping_sub(impact[1]) as u32) as i32),
    };
    // 0xc4cc7b reads the launch unit's facing. The regular allocation path
    // is 0xc4cc9e -> 0x996c50 -> 0x9badb0.
    let unit = match &source {
        Location::Unit(unit) if existing => {
            // 0xb3dcd0: the unit's orders wait from here on.
            host.units.get_mut(*unit).expect("checked above").flying = true;
            host.units.suspend_orders(*unit);
            *unit
        }
        _ => {
            let Some(unit) = host.allocate_created_unit(&ammo, owner, position, Some(facing), ctx.caster)
                .map_err(|error| blocked("0x996c50", &error))?
            else {
                return Ok(());
            };
            unit
        }
    };
    let offset = super::effect_persistent::parse_offset(host.catalog, id, layers, "LaunchOffset")?;
    let map = &host.view.startup.map;
    let extent = |v: u32| i32::try_from(v).ok().and_then(|v| v.checked_mul(4096)).ok_or("0x980a50: map size");
    let extent = [extent(map.width)?, extent(map.height)?];
    if offset != [0; 3] {
        if existing {
            return Err(blocked("0x998810", "a LaunchOffset of a unit that flies itself"));
        }
        // 0xb3ca40: 0x980a50 turns the offset to the way from LaunchLocation to ImpactLocation, 0x998810 puts the
        // missile there.
        if offset[2] != 0 {
            return Err(blocked("0x980a50", "a height in LaunchOffset"));
        }
        let sin = host.view.startup.sin_table.as_ref().ok_or_else(|| blocked("0x980a50", "the sine table"))?;
        position = hots_replay_core::offset_point::offset_point_xy(
            position, [offset[0], offset[1]], position, impact, 0, sin, extent)?;
        host.units.get_mut(unit).expect("the new missile").position = position;
    }
    if let Some(effect) = field(layers, "LaunchEffect") {
        // 0xb3ca40 -> 0xb3b9c0 replaces Source with ammo and supplies LaunchLocation as Target.
        let child = host.child_node("", ctx);
        let target = match &source {
            Location::Unit(unit) => *unit,
            Location::Point(from) => {
                host.node_points.borrow_mut().insert(child.node, *from);
                0
            }
        };
        host.run_effect_with(effect, Context { source: unit, target, ..child }, Setters::BOTH)?;
    }
    // CMissileSpeed is kept per 1/32 s, CMissileAcceleration per (1/32 s)^2.
    let per_step = |path: &str, scale: i32| -> Result<i32, String> {
        let value = super::replay_effects::fixed(&phases, &format!("MotionPhases.{path}"), 0)?;
        if value % scale != 0 {
            return Err(blocked("0xc68570", &format!("the rounding of {path} of {mover}")));
        }
        Ok(value / scale)
    };
    let [min_speed, max_speed] = [per_step("MinSpeed", 32)?, per_step("MaxSpeed", 32)?];
    let acceleration = per_step("Acceleration", 1024)?;
    // 0xc6fb60: at least MinSpeed, then at most MaxSpeed.
    let speed = per_step("Speed", 32)?.max(min_speed).min(max_speed);
    if ScriptCatalog::array_slots(&phases, "MotionPhases")?.len() != 1
        || field(&phases, "MotionPhases.Driver") != Some("Guidance")
        || speed <= 0
        || min_speed > max_speed
        || per_step("SpeedRange", 1)? != 0
        || per_step("AccelerationRange", 1)? != 0
    {
        return Err(blocked("0xc68570", &format!("unsupported missile phase {mover}")));
    }
    // 0xc6da60 -> 0xc65e50 without IgnoresClearanceChecks (phase `+0x38`): the new point is raised to the ground
    // (0x7e46b0), then 0xc66a00 looks ahead ClearanceLookahead (`+0x334`) for Clearance (`+0x330`). With both 0 (the
    // values of unset fields at run time: sim-host, eternal 818-827, ArtanisPhasePrismMissile) the lookahead finds
    // nothing (-4096) and only clears `+0x338`; other values are not ported.
    let clearance = field(&phases, "MotionPhases.IgnoresClearanceChecks") != Some("1");
    if clearance {
        for name in ["Clearance", "ClearanceLookahead"] {
            if !matches!(field(&phases, &format!("MotionPhases.{name}")), None | Some("0")) {
                return Err(blocked("0xc65e50", &format!("the {name} of {mover}")));
            }
        }
    }
    // Timeout (phase `+0x64`, seconds): the substeps the port lets the phase run before failing closed.
    let timeout = (i64::from(super::replay_effects::fixed(&phases, "MotionPhases.Timeout", 30 << 12)?) * 32 >> 12) as i32;
    // 0xc6d370: ArrivalTestType; Adaptive (0) tests in the plane when ImpactLocation is a point selector (the
    // effect's `+0x80`: 1, 4, .. 22, 24, 25), else in space.
    let arrival = match field(&phases, "MotionPhases.ArrivalTestType") {
        None | Some("Adaptive") => match field(layers, "ImpactLocation.Value") {
            Some("CasterPoint" | "SourcePoint" | "OuterPoint" | "TargetPoint" | "TargetOuterPoint" | "CreatorPoint"
                | "OriginPoint" | "FocusPoint" | "VectorPoint" | "MousePoint") => Arrival::Plane,
            Some(_) => Arrival::Space,
            None => return Err(blocked("0xc6d370", "the selector of ImpactLocation")),
        },
        Some("2D") => Arrival::Plane,
        Some("3D") => Arrival::Space,
        Some("Never") => Arrival::Never,
        Some(other) => return Err(blocked("0xc6d370", &format!("ArrivalTestType {other}"))),
    };
    let nav = &host.view.startup.navmesh_files;
    let z = match host.units.get(unit).and_then(|unit| unit.flight_height) {
        Some(z) => z,
        None => nav.height_at(position).ok_or_else(|| blocked("0xc68570", "launch height"))?,
    };
    let ground = |at: [i32; 2]| nav.height_at(at).ok_or_else(|| blocked("0xc68570", "target height"));
    let (impact, impact_z) = if placement & 1 == 0 {
        (impact, impact_z)
    } else {
        let launch = match &source {
            Location::Unit(tag) => host.units.get(*tag).expect("live LaunchLocation unit").position,
            Location::Point([x, y, _]) => [*x, *y],
        };
        let launcher = match &source { Location::Unit(tag) => Some(*tag), Location::Point(_) => None };
        let found = placed_impact(host, id, layers, placement, &ammo, existing, launcher, launch, impact)?;
        // 0xc58740: the height moves with the ground under the new point.
        (found, impact_z.wrapping_add(ground(found)?).wrapping_sub(ground(impact)?))
    };
    let mut end_z = impact_z;
    if shared(0, "2D") {
        // 0xb3cfc5: the missile keeps its height above the ground: that of its type (`+0x14c`).
        if field(&ammo_layers, "Height").is_some_and(|height| height != "0") {
            return Err(blocked("0xb3d0f1", "the height of the missile unit"));
        }
        if !matches!(field(&phases, "HeightMap"), None | Some("" | "Ground")) {
            return Err(blocked("0xb3cfde", "the height map of the mover"));
        }
        end_z = ground(impact)?;
    }
    // 0xb3ca40 -> 0xb3cda0, after the LaunchEffect: the new unit turns to the target at once (0x998a60).
    let keep_facing = field(&phases, "RotationIgnoredByUnit") == Some("1");
    let start = super::missile_heading::start([position[0], position[1], z], [impact[0], impact[1], end_z]);
    // A unit that has a mover object turns with its first step (0x998a60 only tells the mover).
    let turn = (existing && !keep_facing).then(|| super::missile_heading::facing(start));
    if !keep_facing && !existing {
        if let Some(missile) = host.units.get_mut(unit) {
            missile.facing = super::missile_heading::facing(start);
        }
    }
    if field(&phases, "MotionPhases.TurnType").is_some_and(|turn| !matches!(turn, "Default" | "0")) {
        return Err(blocked("0xc6cf10", &format!("the TurnType of {mover}")));
    }
    let mut destination = impact;
    let offset = super::effect_persistent::parse_offset(host.catalog, id, layers, "ImpactOffset")?;
    if offset != [0; 3] {
        // 0xc58740: the offset turned to the way from the missile to the impact point; the height above the ground
        // stays. Only the mover aims there, the effect tree keeps the point of ImpactLocation.
        let mut way = [impact[0].wrapping_sub(position[0]), impact[1].wrapping_sub(position[1]), end_z.wrapping_sub(z)];
        hots_replay_core::engine_math::normalize3(&mut way);
        let mul = |a: i32, b: i32| ((i64::from(a) * i64::from(b)) >> 12) as i32;
        let [across, along] = [way[1].wrapping_neg(), way[0]];
        let turned = [
            mul(offset[0], across).wrapping_sub(mul(offset[1], along)),
            mul(offset[0], along).wrapping_add(mul(offset[1], across)),
        ];
        // 0x980680 keeps the point on the map.
        destination = std::array::from_fn(|i| impact[i].wrapping_add(turned[i]));
        if (0..2).any(|i| !(0..extent[i]).contains(&destination[i])) {
            return Err(blocked("0x980680", "an ImpactOffset past the map edge"));
        }
        end_z = end_z.wrapping_add(offset[2]).wrapping_sub(ground(impact)?).wrapping_add(ground(destination)?);
    }
    let heading = super::missile_heading::Heading::new(
        start, [position[0], position[1], z], [destination[0], destination[1], end_z]);
    // 0xc68570 initializes both phase ranges via 0xc8c2e0 -> 0x1f1d4e0
    // even for a fixed range. Guidance here has one constant-speed phase.
    let stream = &mut host.streams[10];
    stream.next(host.table);
    stream.next(host.table);
    host.units.next_order_number();
    let link = |path: &str| field(layers, path).filter(|s| !s.is_empty()).map(str::to_owned);
    let death = field(layers, "DeathType")
        .and_then(|value| value.parse::<i32>().ok().or_else(|| catalog_enum_int("EDeathType", value)))
        .ok_or_else(|| blocked("0xb3de70", "DeathType"))?;
    let context = host.nodes.borrow()[ctx.node as usize - 1].life.hold();
    let node_chain = super::effect_persistent::capture_node_chain(host, ctx.node)?;
    host.persistents.flights.push(Flight {
        context,
        node_chain,
        impact: [impact[0], impact[1], impact_z], impact_effect: link("ImpactEffect"), finish_effect: link("FinishEffect"), death, arrived: false, dying: false,
        interrupt: link("InterruptEffect").is_some(),
        existing,
        turn,
        ammo: unit, caster: ctx.caster, speed, min_speed, max_speed, acceleration,
        impact_range: super::replay_effects::fixed(layers, "ImpactRange", 0)?, launch_loop: host.persistents_start_loop,
        heading,
        keep_facing,
        position: [position[0], position[1], z], target: [destination[0], destination[1], end_z],
        arrival, launched_at: [position[0], position[1], z], tested: false, channel: host.persistents.channel,
        clearance, timeout, steps: 0,
        effect: id.to_owned(),
        search,
        from: None,
        validator: field(layers, "PeriodicValidator").filter(|s| !s.is_empty()).map(str::to_owned),
    });
    Ok(())
}

/// `0xc58740` -> `0xc59fc0(.., 1, ..)` with Placement (EEffectMissileAdvanced bit 0): the impact point, ImpactRange
/// short of it on the way from the launch point (a point impact has no radii, location bit 5), searched for a place
/// of the type (`0xa41d80` with the unit of LaunchLocation, which the search ignores) within PlacementRange
/// (`+0x1d8`) round it, keeping the island and cliff level of the impact point (`+0x10`); PlacementIgnoreBlockers
/// (bit 1) sets query flag 4 (no collision), PlacementIgnoreCliffTest (bit 2) clears 0x20. The result code (the
/// PlacementMinDistance test) is not read there.
#[allow(clippy::too_many_arguments)]
fn placed_impact(host: &Effects<'_>, id: &str, layers: &[&CatalogRecord], placement: u32, kind: &str, existing: bool,
    launcher: Option<u32>, launch: [i32; 2], impact: [i32; 2]) -> Result<[i32; 2], String> {
    let blocked = |rva: &str, field: &str| format!("{rva}: effect {id:?} needs {field}");
    if !existing {
        return Err(blocked("0xc59fc0", "the placement of a new missile unit"));
    }
    if placement & 8 != 0 {
        return Err(blocked("0xc59fc0", "PlacementOriginSideOfFootprints (query flag 0x80, +0x18)"));
    }
    if field(layers, "PlacementAround.Value").is_some_and(|value| !matches!(value, "" | "Unknown")) {
        return Err(blocked("0xc59fc0", "PlacementAround (+0x8)"));
    }
    if super::effect_persistent::parse_offset(host.catalog, id, layers, "ImpactOffset")? != [0; 3] {
        return Err(blocked("0xc58740", "ImpactOffset with Placement"));
    }
    let reach = super::replay_effects::fixed(layers, "ImpactRange", 0)?;
    let mut way = [impact[0].wrapping_sub(launch[0]), impact[1].wrapping_sub(launch[1])];
    let squared = way.iter().map(|d| i64::from(*d).pow(2)).sum::<i64>();
    if reach < 0 || squared < i64::from(reach).pow(2) {
        return Err(blocked("0xa426f0", "a launch point within ImpactRange of the impact"));
    }
    let mut point = impact;
    if reach > 0 {
        hots_replay_core::engine_math::normalize(&mut way);
        for i in 0..2 {
            point[i] = point[i].wrapping_sub(((i64::from(way[i]) * i64::from(reach)) >> 12) as i32);
        }
    }
    let startup = host.view.startup;
    let mut query = match launcher.and_then(|tag| host.units.get(tag)) {
        Some(unit) => super::unit_motion::PlacementQuery::for_type_at(startup, kind, &unit.unit_type, point)?,
        None => super::unit_motion::PlacementQuery::for_type(startup, kind, point)?,
    };
    if placement & 4 != 0 {
        query.flags &= !0x20;
    }
    if placement & 2 != 0 {
        query.flags |= 4;
    } else {
        query.flags &= !4;
    }
    query.range = super::replay_effects::fixed(layers, "PlacementRange", 0)?;
    query.anchor = Some(impact);
    query.ignore = launcher;
    startup.check_searched_placement(kind).map_err(|why| blocked("0xa44200", &why))?;
    let pathing = host.view.pathing.ok_or_else(|| blocked("0xa44200", "the navigation manager"))?;
    super::unit_motion::search_placement(pathing, startup, host.units, kind, &query)?
        .ok_or_else(|| blocked("0xa44200", "no place for the impact"))
}

/// How `0xc6d370` tests the end of the phase.
#[derive(Clone, Copy)]
enum Arrival {
    Plane,
    Space,
    Never,
}

impl Flight {
    /// `0xc6d370` after a step from `before` (for Guidance; the unit flags `+0x39 & 6` and the mover's bit 1, which
    /// only flag 0x100 sets in `0xc6da60`, are clear): the way left to the target less ImpactRange (`0xc71be0`:
    /// `+0x354` in the plane, `+0x350` in space) at most 0x8cc/0x1000 of the way of a step at the velocity of the
    /// last two samples (`0xc670c0`, 1/32 s apart), or, at the first test (`+0x360` -1), the whole way from the start.
    fn phase_over(&mut self, before: [i32; 3]) -> bool {
        let dims = match self.arrival {
            Arrival::Never => return false,
            Arrival::Plane => 2,
            Arrival::Space => 3,
        };
        let length = |v: [i32; 3]| {
            let squared = v[..dims].iter().fold(0u64, |sum, d| sum.wrapping_add(i64::from(*d).wrapping_mul(i64::from(*d)) as u64));
            hots_replay_core::engine_math::isqrt64(squared) as i32
        };
        let way = |from: [i32; 3]| std::array::from_fn(|i| self.target[i].wrapping_sub(from[i]));
        let velocity = std::array::from_fn(|i| ((i64::from(self.position[i].wrapping_sub(before[i])) * (0x100_0000 / 128)) >> 12) as i32);
        let step = (128 * i64::from(length(velocity))) >> 12;
        let near = ((0x8cc * step) >> 12) as i32;
        let first = !std::mem::replace(&mut self.tested, true);
        length(way(self.position)).wrapping_sub(self.impact_range) <= near
            || (first && length(way(self.launched_at)).wrapping_sub(self.impact_range) <= near)
    }
}

/// Guidance to a fixed target, without terrain clearance.
/// Positions and time are Q12. The two samples in the mover history are independent steps.
pub(super) struct Flight {
    /// The context of the launch (`+0x58`) and those above it.
    context: super::context_life::Hold,
    node_chain: Vec<super::effect_persistent::StoredNode>,
    pub(super) ammo: u32,
    caster: u32,
    position: [i32; 3],
    target: [i32; 3],
    heading: super::missile_heading::Heading,
    /// `RotationIgnoredByUnit` (`0xc67ef0`): `0x996720` moves the unit without turning it.
    keep_facing: bool,
    /// The mover checks its height against the ground (`0xc65e50`, see `launch`).
    clearance: bool,
    /// Substeps of the phase's Timeout, and the substeps made.
    timeout: i32,
    steps: i32,
    /// The point of ImpactLocation, the target of the effect tree.
    impact: [i32; 3],
    impact_effect: Option<String>,
    finish_effect: Option<String>,
    interrupt: bool,
    /// The launched unit was there before (no AmmoUnit): it lands with its orders and mover back.
    existing: bool,
    /// Its facing from the step of the launch loop on.
    turn: Option<i32>,
    /// `EDeathType`.
    death: i32,
    /// The mover came to its end in the last loop (unit `+0xa3` is 2..4).
    arrived: bool,
    /// The unit died in the last loop, the unit pass has yet to end the flight (see `end_death`).
    dying: bool,
    /// The way made in 1/32 s, and what each such step adds to it.
    speed: i32,
    acceleration: i32,
    min_speed: i32,
    max_speed: i32,
    impact_range: i32,
    arrival: Arrival,
    /// The start of the phase (`+0x3a0`).
    launched_at: [i32; 3],
    /// `+0x360` is no longer -1: the end of the phase was tested once.
    tested: bool,
    /// The channel record of the tree (its root's `+0x124`), which the effects of the flight read (`0xb57a70`).
    channel: u32,
    search: Option<String>,
    /// The unit's position before this loop's step.
    from: Option<[i32; 2]>,
    validator: Option<String>,
    launch_loop: u32,
    effect: String,
}

fn guidance(position: &mut [i32; 3], target: [i32; 3], distance: i32) -> bool {
    let mut direction = std::array::from_fn(|i| target[i].wrapping_sub(position[i]));
    let remaining = hots_replay_core::engine_math::normalize3(&mut direction);
    if remaining == 0 { return true; }
    for (p, d) in position.iter_mut().zip(direction) {
        *p = p.wrapping_add(((i64::from(d) * i64::from(distance)) >> 12) as i32);
    }
    remaining <= distance as u32
}

/// `0xc659e0`: where the missile ends, ImpactRange short of the target. The step before may have passed it.
fn arrive(position: [i32; 3], target: [i32; 3], range: i32) -> [i32; 3] {
    let way: [i32; 3] = std::array::from_fn(|i| target[i].wrapping_sub(position[i]));
    let squared = way.iter().fold(0u64, |sum, d| sum.wrapping_add(i64::from(*d).wrapping_mul(i64::from(*d)) as u64));
    let length = hots_replay_core::engine_math::isqrt64(squared) as i32;
    if length <= 0 {
        return position;
    }
    let part = (i64::from(length.wrapping_sub(range).max(0)) << 12) / i64::from(length);
    std::array::from_fn(|i| position[i].wrapping_add((i64::from(way[i]) * part >> 12) as i32))
}

/// The flights in the order of the unit list, which both walks of `0x999550` follow.
fn listed(host: &mut Effects<'_>) -> Vec<Flight> {
    let mut flights = std::mem::take(&mut host.persistents.flights);
    if flights.len() > 1 {
        let order: std::collections::BTreeMap<u32, usize> = host.units.tags_in_list_order().zip(0..).collect();
        flights.sort_by_key(|flight| order.get(&flight.ammo).copied());
    }
    flights
}

/// `0xb3dfb0` in the loop after the arrival: the ImpactEffect at the missile (`0xb3af10`), the missile's death
/// (`0xb3de70` -> `0xaa90f0`; `EDeathType` -1 keeps the unit), then the FinishEffect at ImpactLocation (`0xb3b280`),
/// for a unit that flew itself after it got its own mover and orders back ([`finish_landed`]).
fn finish(host: &mut Effects<'_>, flight: &Flight, root: Context) -> Result<(), String> {
    in_channel(host, flight.channel, |host| finish_in_tree(host, flight, root))
}

/// The effects of a flight run in its tree, whose root keeps the channel record (`+0x124`).
fn in_channel<T>(host: &mut Effects<'_>, channel: u32, run: impl FnOnce(&mut Effects<'_>) -> T) -> T {
    let previous = std::mem::replace(&mut host.persistents.channel, channel);
    let result = run(host);
    host.persistents.channel = previous;
    result
}

fn finish_in_tree(host: &mut Effects<'_>, flight: &Flight, root: Context) -> Result<(), String> {
    let at = |host: &Effects<'_>, point: [i32; 3]| {
        let node = host.child_node("", root);
        host.node_points.borrow_mut().insert(node.node, point);
        node
    };
    if let Some(effect) = &flight.impact_effect {
        let here = host.unit_place(flight.ammo).expect("live ammo");
        let ctx = at(host, here);
        host.run_effect_with(effect, ctx, Setters::BOTH)?;
    }
    if flight.death != -1 || !flight.existing {
        host.kill_unit(flight.ammo, flight.death)?;
    }
    if flight.existing {
        host.units.get_mut(flight.ammo).expect("live ammo").flying = false;
        return Ok(());
    }
    if let Some(effect) = &flight.finish_effect {
        let ctx = at(host, flight.impact);
        host.run_effect_with(effect, ctx, Setters::BOTH)?;
    }
    Ok(())
}

/// The FinishEffect of a unit that flew itself.
pub(super) fn finish_landed(host: &mut Effects<'_>, flight: Flight) -> Result<(), String> {
    if let Some(effect) = &flight.finish_effect {
        let root = flight_node(host, &flight);
        let node = host.child_node("", root);
        host.node_points.borrow_mut().insert(node.node, flight.impact);
        in_channel(host, flight.channel, |host| host.run_effect_with(effect, node, Setters::BOTH))?;
    }
    Ok(())
}

/// `0xaa6ad0`, the second part of a death. A missile dies in its own step of the mover walk, when it is the unit being
/// walked (`0x993040`), so `0xaa90f0` only marks it (`+0x39` bit 1) and the first walk of the next loop (0x999798)
/// goes on: the unit leaves its owner's count (`0x9bbd80`) and the flight goes with its markers (`0xb3aee0`).
/// Returns the units, which also leave the pathing and the regions there.
pub(super) fn end_death(units: &mut super::unit_pool::UnitPool, flights: &mut Vec<Flight>, tag: u32) -> bool {
    if units.get(tag).is_none_or(|unit| unit.lifecycle_flags & 2 == 0) {
        return false;
    }
    if let Some(at) = flights.iter().position(|flight| flight.ammo == tag) {
        let flight = flights.remove(at);
        units.markers.keep_context_until_freed(tag, flight.context);
    }
    let Some(unit) = units.get_mut(tag) else { return false };
    unit.finish_death();
    let kind = unit.unit_type.clone();
    let owner = unit.owner;
    if std::mem::take(&mut unit.in_tech_count) {
        units.tech_event("unit-", &kind);
        units.score_unit_removed(owner, &kind);
    }
    true
}

/// The context of the launch in this run, with the missile as its source and the point of ImpactLocation as its target.
fn flight_node(host: &Effects<'_>, flight: &Flight) -> Context {
    let node = super::effect_persistent::hydrate_node_chain(host, &flight.node_chain).node;
    let ctx = Context { caster: flight.caster, source: flight.ammo, target: 0, node };
    host.nodes.borrow_mut()[node as usize - 1].ctx = ctx;
    host.node_points.borrow_mut().insert(node, flight.impact);
    ctx
}

/// What a unit's step in the mover walk did.
pub(super) enum Step {
    /// The unit has no missile controller, or keeps still.
    Still,
    Moved,
    /// The flight of a unit that flew itself is over; its FinishEffect is still to run ([`finish_landed`]).
    Landed(Flight),
}

/// One unit of the mover walk of `0x999550` (after the persistents pass `0xb58a50`): its missile controller
/// `0xb3dfb0` and the step of its mover object.
pub(super) fn step(host: &mut Effects<'_>, tag: u32) -> Result<Step, String> {
    let Some(at) = host.persistents.flights.iter().position(|flight| flight.ammo == tag && !flight.dying) else {
        return Ok(Step::Still);
    };
    if host.units.get(tag).is_none() {
        return Ok(Step::Still);
    }
    let mut flight = host.persistents.flights.remove(at);
    let mut keep = |host: &mut Effects<'_>, flight: Flight| {
        let at = at.min(host.persistents.flights.len());
        host.persistents.flights.insert(at, flight);
    };
    let root = flight_node(host, &flight);
    let mut over = flight.arrived;
    if let Some(test) = &flight.validator {
        if !host.validate(test, root, &mut Default::default())? {
            // 0xb3e030: the InterruptEffect takes the place of the ImpactEffect, the rest of the end is the same.
            if flight.interrupt {
                return Err(format!("{}: the InterruptEffect at 0xb3e0b0", flight.effect));
            }
            flight.impact_effect = None;
            over = true;
        }
    }
    if over {
        finish(host, &flight, root)?;
        if flight.existing {
            return Ok(Step::Landed(flight));
        }
        flight.dying = true;
        keep(host, flight);
        return Ok(Step::Still);
    }
    if flight.launch_loop == host.persistents_start_loop {
        if let Some(turn) = flight.turn {
            host.units.get_mut(tag).expect("live ammo").facing = turn;
        }
        keep(host, flight);
        return Ok(Step::Still);
    }
    // 0xc68570 at unit time scale 1, two 1/32 s substeps. Recompute the heading each time.
    for _ in 0..2 {
        // 0xc707f0: the speed changes before the step.
        flight.speed = flight.speed.wrapping_add(flight.acceleration).min(flight.max_speed).max(flight.min_speed);
        flight.heading.turn(flight.position, flight.target);
        flight.steps += 1;
        if flight.steps > flight.timeout {
            return Err(format!("{}: the Timeout of the motion phase (0xc68570) is not ported", flight.effect));
        }
        let before = flight.position;
        let reached = guidance(&mut flight.position, flight.target, flight.speed);
        // 0xc65e50: a moved point is kept above the ground.
        if flight.clearance && flight.position != before {
            let ground = host.view.startup.navmesh_files.height_at([flight.position[0], flight.position[1]])
                .ok_or_else(|| format!("{}: the ground under the missile (0x7e46b0)", flight.effect))?;
            flight.position[2] = flight.position[2].max(ground);
        }
        if reached || flight.phase_over(before) {
            // 0xc659e0; the unit's step before the mover (0xb3dfb0) sees it in the next loop.
            flight.position = arrive(flight.position, flight.target, flight.impact_range);
            flight.arrived = true;
            break;
        }
    }
    let unit = host.units.get_mut(tag).expect("live ammo");
    flight.from = Some(unit.position);
    let [x, y, z] = flight.position;
    unit.position = [x, y];
    unit.flight_height = Some(z);
    if !flight.keep_facing {
        unit.facing = flight.heading.facing();
    }
    keep(host, flight);
    Ok(Step::Moved)
}

/// Whether the flight of a unit came to its end in this loop (unit `+0xa3` is 4); `None` without a flight.
pub(super) fn arrived(flights: &[Flight], tag: u32) -> Option<bool> {
    flights.iter().find(|flight| flight.ammo == tag).map(|flight| flight.arrived)
}

impl Effects<'_> {
    /// `0xaa90f0(unit, node)` for a unit type with Missile and NoDeathEvent: neither the kill credit `0x133f1c0`
    /// (`0xaa91d0`) nor the death event. The unit the walk is at (`0x993040`) is only marked and `end_death` goes on
    /// in the unit walk; for any other the death ends at once (`0xaa952c` -> `0xaa6ad0`).
    pub(super) fn kill_unit(&mut self, tag: u32, death: i32) -> Result<(), String> {
        let startup = self.view.startup;
        let unit = self.units.get(tag).ok_or("0xaa90f0: a death without its unit")?;
        let kind = unit.unit_type.clone();
        let blocked = |what: &str| Err(format!("0xaa90f0: the death of {kind} needs {what}"));
        if !unit.is_alive() {
            return Ok(());
        }
        // -1 keeps the unit (0xb3de70); 1 is a removal, from 20 on it becomes one.
        if !(0..20).contains(&death) || death == 1 {
            return blocked(&format!("death type {death}"));
        }
        let (_, layers) = self.catalog.record_layers("unit", &kind)?;
        let flags = ScriptCatalog::array_slots(&layers, "FlagArray")?;
        let flag = |name: &str| catalog_enum_int("EUnitFlag", name)
            .and_then(|slot| flags.get(&(slot as u32))).is_some_and(|node| node.attribute("value") == Some("1"));
        if !flag("Missile") {
            return blocked("the kill credit 0x133f1c0");
        }
        if !flag("NoDeathEvent") {
            return blocked("the death event 0xaddf50");
        }
        let number = |path: &str| super::replay_effects::fixed(&layers, path, 0);
        if number("DeathTime")? > 0 || number("ReviveDelay")? > 0 {
            return blocked("DeathTime or ReviveDelay");
        }
        if number("DeathRevealRadius")? > 0 && number("DeathRevealDuration")? > 0 {
            return blocked("the revealer 0xaa8ea0");
        }
        if unit.buffs.values().flatten().any(|stack| stack.death_response) {
            return blocked("the behavior death response");
        }
        if startup.unit_shrub_footprint(&startup.shrub_footprints()?, &kind)?.is_some() {
            return blocked("the shrub footprint removal");
        }
        let radius = startup.unit_dead_radius(&kind)?;
        self.units.get_mut(tag).expect("checked above").request_removal(radius);
        if self.units.walked == tag {
            return Ok(());
        }
        // A flight in its own step is out of the pool, but then its unit is the one walked.
        if self.units.walked != 0 && !self.persistents.flights.iter().any(|flight| flight.ammo == tag) {
            return Err(format!("0xaa6ad0: {kind} dies in the walk step of another unit"));
        }
        if end_death(self.units, &mut self.persistents.flights, tag) {
            self.end_death_behaviors(tag)?;
            self.units.left_world.push(tag);
        }
        Ok(())
    }
}

/// The last walk of `0x999550`, after the crowd pass `0xb855b0`: `0xb3bba0` runs the `SearchEffect` of each missile
/// that moved, over the way it made: the middle of it, with its length as `+0x274`.
pub(super) fn search(host: &mut Effects<'_>) -> Result<(), String> {
    let mut kept = Vec::new();
    for mut flight in listed(host) {
        if let (Some(search), Some(from)) = (flight.search.clone(), flight.from.take()) {
            let to = host.units.get(flight.ammo).ok_or("0xb3bba0: a missile without its unit")?.position;
            if from != to {
                let root = flight_node(host, &flight);
                let at = host.child_node("", root);
                let middle = std::array::from_fn(|i| from[i].wrapping_add(to[i].wrapping_sub(from[i]) / 2));
                let middle = host.ground(middle);
                host.node_points.borrow_mut().insert(at.node, middle);
                host.node_lengths.borrow_mut().insert(at.node,
                    hots_replay_core::engine_math::distance(to[0], to[1], from[0], from[1]));
                host.units.walked = flight.ammo;
                in_channel(host, flight.channel, |host| host.run_effect_with(&search, at, Setters::BOTH))?;
                host.units.walked = 0;
            }
        }
        kept.push(flight);
    }
    kept.append(&mut host.persistents.flights);
    host.persistents.flights = kept;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guidance_matches_both_history_samples_through_arrival() {
        // Base98785 mover +0x124 and +0x118 for the eleven ticks after launch.
        let mut position = [515727, 252487, 32352];
        let target = [462239, 270114, 32416];
        let samples = [
            [513295, 253288, 32355],
            [510863, 254089, 32358],
            [508431, 254890, 32361],
            [505999, 255691, 32363],
            [503567, 256492, 32366],
            [501135, 257293, 32369],
            [498703, 258094, 32372],
            [496271, 258895, 32375],
            [493839, 259696, 32378],
            [491407, 260497, 32381],
            [488975, 261298, 32384],
            [486543, 262099, 32387],
            [484111, 262900, 32390],
            [481679, 263701, 32393],
            [479247, 264502, 32396],
            [476815, 265303, 32399],
            [474383, 266105, 32402],
            [471951, 266907, 32404],
            [469520, 267709, 32407],
            [467089, 268512, 32410],
            [464658, 269315, 32413],
            [462227, 270118, 32416],
        ];
        for (i, sample) in samples.into_iter().enumerate() {
            let arrived = guidance(&mut position, target, 20 * 4096 / 32);
            assert_eq!(position, sample, "sample {i}");
            assert_eq!(arrived, i + 1 == samples.len());
        }
        // The last step passes the target; the unit ends on it (loop 793: the search of 0xb3bba0).
        assert_eq!(arrive(position, target, 0), target);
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
