//! [сессия sim-host, 2026-12-01] Replay mode driven by the original HotS simulation: units come from a sim-host
//! stream (`decomp/scripts/snapshot_host.py` runs the game's own code on a memory snapshot and records every unit
//! after every game loop) instead of the app's simplified world simulation.
//!
//! A replay opened in the client (`replay_session.rs`) is played this way, or a finished stream given with
//! `TANK_FIELD_SIM_HOST=<stream.hsim>`; `TANK_FIELD_SIM_HOST_START=<loop>` starts playback at that
//! replay loop (default: the first loop of the stream). The sidecar `<stream>.units.json`
//! (`snapshot_host_check.py --export-units`) names the heroes: for every hero, the app's hero unit id (blue team 1-5,
//! red team 6-10, from the replay's player teams), its tag and unit type; and the team of every player id.
//!
//! The position shown is set by the client's timeline (`set_position`), in any direction. Each world step moves the app's
//! hero units to the stream's positions, with the game's facing (`+0x7c`, decoded
//! in the angle units of UnitGetFacing) and vitals (life, shields, energy as UnitGetPropertyFixed
//! reads them: `SimHostVitals`). Every other unit is shown with a model of its type and side (`slot_poses`): the
//! sidecar's `pools` say how many the scene has to prepare, `<stream>.types.json` names the types. Without pools the units
//! are drawn as markers over the viewport (`markers`).
//! [сессия sim-host, 2026-12-02] facing and vitals from the stream instead of the velocity direction.

use hots_replay_core::{
    sim_host_stream::{SimHostFrame, SimHostStream},
    Fixed, Vec2Fixed, World,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicU16, AtomicU32, AtomicU64, Ordering},
        Mutex,
    },
};

/// Models the scene keeps ready for the units of one type and side.
#[derive(Clone, Debug)]
pub struct UnitPool {
    pub unit_type: String,
    /// 0 blue, 1 red, 2 neither.
    pub side: u8,
    pub count: u32,
}

/// A run of the scene's model slots: `pool`'s units that move (or stand) while they are shown there.
#[derive(Clone, Copy, Debug)]
struct Slots {
    pool: usize,
    moving: bool,
    first: u32,
}

/// Where the model of a slot is shown.
#[derive(Clone, Copy, Debug)]
pub struct SlotPose {
    pub slot: u32,
    pub position: [f32; 2],
    /// Radians from +X.
    pub facing: f32,
    pub moving: bool,
    pub side: u8,
}

/// Slots of the scene's models start here, above every unit id of the app's own world.
pub const FIRST_SLOT: u32 = 1 << 24;

pub struct SimHostPlayback {
    pub pools: Vec<UnitPool>,
    slots: Mutex<Vec<Slots>>,
    /// type id of the stream -> unit type, written when the match is loaded.
    types: Mutex<HashMap<u32, String>>,
    /// The frames of the loops the scene is between: (loop, frame).
    shown_frames: Mutex<Vec<(u32, std::sync::Arc<SimHostFrame>)>>,
    stream: Mutex<SimHostStream>,
    pub path: String,
    /// The engine's own picture of the match, if the player wrote it down.
    pub show: Option<std::sync::Arc<Mutex<crate::show::Show>>>,
    pub start_loop: u32,
    first_loop: u32,
    last_loop: AtomicU32,
    complete: std::sync::atomic::AtomicBool,
    /// The moment shown, in replay loops (bits of an f64): between loop L and L + 1 the scene interpolates like in live play.
    position: AtomicU64,
    /// The loop whose state the app's world holds.
    applied: AtomicU32,
    /// The StormMap the replay was played on, and the client's name of its battleground.
    pub map_file: Option<PathBuf>,
    pub map_slug: Option<String>,
    pub map_title: Option<String>,
    /// (app hero unit id, unit type) of every hero.
    pub hero_types: Vec<(u32, String)>,
    /// Names of the heroes as the replay gives them, by unit id.
    pub hero_names: HashMap<u32, String>,
    /// (app hero unit id, unit tag in memory form)
    heroes: Vec<(u32, u32)>,
    /// player id -> team (0 blue, 1 red)
    teams: HashMap<u8, u8>,
    present_heroes: AtomicU16,
}

/// UnitGetFacing uses 0x8000 angle units per turn with +X at 0x2000.
fn facing_vector(facing: i32) -> Vec2Fixed {
    let binary_angle = facing.wrapping_sub(0x2000) & 0x7fff;
    Vec2Fixed::from_ints(1, 0).rotate_degrees(Fixed::from_raw(binary_angle * 45))
}

/// Vitals of a unit as the Galaxy native UnitGetPropertyFixed (`0x20508c0`, current values) reads them:
/// life = max(+0x220 - +0x22c, 0), life max = +0x220, shields = max(+0x224 - +0x230, 0), shields max = +0x224,
/// energy = +0x234, energy max = +0x228; all fixed 20.12 (raw values of `Fixed`). [сессия sim-host, 2026-12-02]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimHostVitals {
    pub unit_id: u32,
    pub life: i32,
    pub life_max: i32,
    pub shields: i32,
    pub shields_max: i32,
    pub energy: i32,
    pub energy_max: i32,
}

impl SimHostVitals {
    pub fn from_unit(unit_id: u32, unit: &hots_replay_core::sim_host_stream::SimHostUnit) -> Self {
        Self {
            unit_id,
            life: (unit.life_max - unit.life_damage).max(0),
            life_max: unit.life_max,
            shields: (unit.shield_max - unit.shield_damage).max(0),
            shields_max: unit.shield_max,
            energy: unit.energy,
            energy_max: unit.energy_max,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facing_matches_unit_get_facing() {
        for (angle, direction) in [
            (0x2000, (1, 0)), (0x4000, (0, 1)), (0x6000, (-1, 0)), (0, (0, -1)),
        ] {
            assert_eq!(facing_vector(angle), Vec2Fixed::from_ints(direction.0, direction.1));
            assert_eq!(facing_vector(angle), facing_vector(angle + 0x8000));
        }
    }

    #[test]
    #[ignore = "requires a recorded match and its hero sidecar via TANK_FIELD_TEST_HSIM"]
    fn recorded_match_projects_every_hero_motion_sample() {
        use hots_replay_core::{PathingGrid, UnitConfig};
        let path = std::env::var("TANK_FIELD_TEST_HSIM").expect("path to the recorded match");
        let host = SimHostPlayback::open(&path).unwrap();
        let mut world = World::new(PathingGrid::new(8, 8, vec![0; 64]));
        assert!(!host.heroes.is_empty());
        for &(id, _) in &host.heroes {
            assert!(world.spawn(id, Vec2Fixed::from_ints(1, 1), UnitConfig {
                radius: Fixed::ZERO, separation_radius: Fixed::ZERO, speed: Fixed::ZERO,
                acceleration: Fixed::ZERO, turning_rate: Fixed::ZERO, stationary_turning_rate: Fixed::ZERO,
                collision_plane: 0, collide_mask: 0, push_priority: 0,
            }));
        }
        let mut moving = 0;
        let mut stationary = 0;
        let last = host.last_loop();
        host.set_position(f64::MAX);
        assert_eq!(host.target(), (last, 1.0));
        for tick in host.first_loop()..=last {
            let frame = host.frame(tick).unwrap();
            assert_eq!(frame.game_loop, tick);
            let applied = host.apply_frame(&mut world, &frame);
            for &(id, tag) in &host.heroes {
                let sample = frame.units.iter().find(|u| u.tag == tag);
                assert_eq!(host.hero_absent(id), sample.is_none());
                let Some(sample) = sample else { continue };
                let unit = world.unit(id).unwrap();
                assert_eq!((unit.position, unit.velocity), (sample.position, sample.velocity), "loop {tick}, hero {id}");
                assert!(applied.iter().any(|v| v.unit_id == id));
                if unit.velocity == Vec2Fixed::ZERO { stationary += 1 } else { moving += 1 }
            }
        }
        assert!(moving > 0 && stationary > 0);
        eprintln!("{} frames, {} heroes, {moving} moving and {stationary} stationary samples", last + 1 - host.first_loop(), host.heroes.len());
    }

}

#[derive(Clone, Copy, Debug)]
pub struct SimHostMarker {
    pub position: [f32; 2],
    pub team: Option<u8>,
    pub hero: bool,
    pub dead: bool,
}

impl SimHostPlayback {
    pub fn from_env() -> Option<Self> {
        let path = std::env::var("TANK_FIELD_SIM_HOST").ok()?;
        match Self::open(&path) {
            Ok(playback) => {
                crate::write_runtime_log(&format!(
                    "[SIM-HOST] stream {path}: loops {}..{}, {} heroes, start {}",
                    playback.first_loop,
                    playback.last_loop(),
                    playback.heroes.len(),
                    playback.start_loop
                ));
                Some(playback)
            }
            Err(error) => {
                crate::write_runtime_log(&format!("[SIM-HOST] cannot open {path}: {error}"));
                None
            }
        }
    }

    pub fn open(path: &str) -> Result<Self, String> {
        let stream = SimHostStream::open(path).map_err(|error| error.to_string())?;
        let first = stream.first_loop().ok_or("empty stream")?;
        let start_loop = std::env::var("TANK_FIELD_SIM_HOST_START")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(first)
            .clamp(first, stream.last_loop().unwrap_or(first));
        let last = stream.last_loop().unwrap_or(first);
        let mut complete = stream.end_reason == Some(0);
        let mut heroes = Vec::new();
        let mut hero_types = Vec::new();
        let mut hero_names = HashMap::new();
        let mut teams = HashMap::new();
        let mut pools = Vec::new();
        let (mut map_file, mut map_slug, mut map_title) = (None, None, None);
        if let Ok(text) = std::fs::read_to_string(format!("{path}.units.json")) {
            let sidecar: serde_json::Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
            for hero in sidecar["heroes"].as_array().into_iter().flatten() {
                if let (Some(unit_id), Some(tag)) = (hero["unit_id"].as_u64(), hero["memory_tag"].as_u64()) {
                    if !(1..=10).contains(&unit_id) || tag > u64::from(u32::MAX) {
                        return Err("invalid hero slot or tag in stream sidecar".into());
                    }
                    heroes.push((unit_id as u32, tag as u32));
                    hero_types.push((unit_id as u32, hero["type"].as_str().unwrap_or_default().to_owned()));
                    if let Some(name) = hero["name"].as_str() {
                        hero_names.insert(unit_id as u32, name.to_owned());
                    }
                }
            }
            for (player, team) in sidecar["teams"].as_object().into_iter().flatten() {
                if let (Ok(player), Some(team)) = (player.parse::<u8>(), team.as_u64()) {
                    teams.insert(player, team as u8);
                }
            }
            if let Some(loops) = sidecar["loops"].as_u64() {
                complete &= u64::from(last) + 1 >= loops;
            }
            for pool in sidecar["pools"].as_array().into_iter().flatten() {
                pools.push(UnitPool {
                    unit_type: pool["type"].as_str().unwrap_or_default().to_owned(),
                    side: pool["side"].as_u64().unwrap_or(2) as u8,
                    count: pool["count"].as_u64().unwrap_or(0) as u32,
                });
            }
            map_file = sidecar["map_file"].as_str().map(PathBuf::from).filter(|path| path.is_file());
            map_slug = sidecar["battleground"].as_str().map(str::to_owned);
            map_title = sidecar["map_title"].as_str().map(str::to_owned);
        }
        // the computer players that own the sides' buildings and minions
        teams.entry(11).or_insert(0);
        teams.entry(12).or_insert(1);
        let types = std::fs::read_to_string(format!("{path}.types.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<HashMap<u32, String>>(&text).ok())
            .unwrap_or_default();
        let show = match crate::show::Show::open(&format!("{path}.show")) {
            Ok(show) => Some(std::sync::Arc::new(Mutex::new(show))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                crate::write_runtime_log(&format!("[SIM-HOST] {path}.show: {error}"));
                None
            }
        };
        Ok(Self {
            pools,
            slots: Mutex::new(Vec::new()),
            types: Mutex::new(types),
            shown_frames: Mutex::new(Vec::new()),
            stream: Mutex::new(stream),
            path: path.to_owned(),
            show,
            start_loop,
            first_loop: first,
            last_loop: AtomicU32::new(last),
            complete: complete.into(),
            position: AtomicU64::new(f64::from(start_loop).to_bits()),
            applied: AtomicU32::new(u32::MAX),
            map_file,
            map_slug,
            map_title,
            hero_types,
            hero_names,
            heroes,
            teams,
            present_heroes: AtomicU16::new(0),
        })
    }

    pub fn first_loop(&self) -> u32 {
        self.first_loop
    }

    pub fn last_loop(&self) -> u32 {
        self.last_loop.load(Ordering::Relaxed)
    }

    /// The whole match is in the stream.
    pub fn is_complete(&self) -> bool {
        self.complete.load(Ordering::Relaxed)
    }

    /// Takes in what was written to the stream since the last call.
    pub fn refresh(&self) {
        let Ok(mut stream) = self.stream.lock() else {
            return;
        };
        if let Err(error) = stream.refresh() {
            crate::write_runtime_log(&format!("[SIM-HOST] {}: {error}", self.path));
        }
        self.last_loop.store(stream.last_loop().unwrap_or(self.first_loop), Ordering::Relaxed);
        self.complete.store(stream.end_reason == Some(0), Ordering::Relaxed);
    }

    pub fn position(&self) -> f64 {
        f64::from_bits(self.position.load(Ordering::Relaxed))
    }

    pub fn set_position(&self, loops: f64) {
        let shown = loops.clamp(f64::from(self.first_loop), f64::from(self.last_loop()));
        self.position.store(shown.to_bits(), Ordering::Relaxed);
    }

    /// The loop the world has to be at for the position shown, and how far the scene is from the loop before it.
    pub fn target(&self) -> (u32, f32) {
        let position = self.position();
        let whole = position.floor();
        if whole as u32 >= self.last_loop() {
            (self.last_loop(), 1.0)
        } else if position == whole {
            (whole as u32, 1.0)
        } else {
            (whole as u32 + 1, (position - whole) as f32)
        }
    }

    /// The loop whose state the world holds.
    pub fn applied(&self) -> Option<u32> {
        Some(self.applied.load(Ordering::Relaxed)).filter(|&applied| applied != u32::MAX)
    }

    pub fn frame(&self, replay_loop: u32) -> Option<SimHostFrame> {
        self.stream.lock().ok()?.frame_at(replay_loop)
    }

    /// Move the app's hero units to the stream's heroes at `replay_loop`, facing as the game has it.
    /// Returns the heroes' vitals for the caller to write into the world (it owns the vital catalog links).
    pub fn apply(&self, world: &mut World, replay_loop: u32) -> Vec<SimHostVitals> {
        let Some(frame) = self.frame(replay_loop) else {
            return Vec::new();
        };
        self.applied.store(replay_loop, Ordering::Relaxed);
        self.apply_frame(world, &frame)
    }

    fn apply_frame(&self, world: &mut World, frame: &SimHostFrame) -> Vec<SimHostVitals> {
        let mut present = 0;
        let mut vitals = Vec::new();
        for &(unit_id, tag) in &self.heroes {
            if let Some(unit) = frame.units.iter().find(|unit| unit.tag == tag) {
                present |= 1u16 << unit_id;
                world.set_recorded_motion(unit_id, unit.position, unit.velocity, facing_vector(unit.facing));
                vitals.push(SimHostVitals::from_unit(unit_id, unit));
            }
        }
        self.present_heroes.store(present, Ordering::Relaxed);
        vitals
    }

    /// The caller holds the world lock that also guards frame application.
    pub fn hero_absent(&self, id: u32) -> bool {
        self.heroes.iter().any(|&(slot, _)| slot == id)
            && self.present_heroes.load(Ordering::Relaxed) & (1u16 << id) == 0
    }

    /// Unit types of the heroes that the app's own hero catalog knows: they are shown as heroes of the world.
    pub fn catalog_heroes(&self) -> Vec<&str> {
        self.heroes_in_catalog(true)
    }

    /// The match's other heroes: shown with a model slot like every other unit.
    pub fn uncataloged_heroes(&self) -> Vec<&str> {
        self.heroes_in_catalog(false)
    }

    fn heroes_in_catalog(&self, known: bool) -> Vec<&str> {
        self.hero_types
            .iter()
            .map(|(_, unit_type)| unit_type.as_str())
            .filter(|unit_type| (crate::hero_catalog::index_by_unit_type(unit_type) != 0) == known)
            .collect()
    }

    /// The scene has models for this pool's units that move (or stand) from `first` on.
    pub fn add_slots(&self, pool: usize, moving: bool, first: u32) {
        if let Ok(mut slots) = self.slots.lock() {
            slots.push(Slots { pool, moving, first });
        }
    }

    pub fn clear_slots(&self) {
        if let Ok(mut slots) = self.slots.lock() {
            slots.clear();
        }
    }

    pub fn has_slots(&self) -> bool {
        self.slots.lock().is_ok_and(|slots| !slots.is_empty())
    }

    /// The frame of `replay_loop`; the last few stay in memory, the scene asks for them again at every picture.
    fn shown_frame(&self, replay_loop: u32) -> Option<std::sync::Arc<SimHostFrame>> {
        let mut frames = self.shown_frames.lock().ok()?;
        if let Some((_, frame)) = frames.iter().find(|(at, _)| *at == replay_loop) {
            return Some(frame.clone());
        }
        let frame = std::sync::Arc::new(self.frame(replay_loop)?);
        if frames.len() >= 3 {
            frames.remove(0);
        }
        frames.push((replay_loop, frame.clone()));
        Some(frame)
    }

    /// Every unit of the loop shown that has a model slot. `fraction` leads from the loop before to it, as for heroes.
    pub fn slot_poses(&self, fraction: f32) -> Vec<SlotPose> {
        let Some((shown, frame)) = self.applied().and_then(|shown| Some((shown, self.shown_frame(shown)?))) else {
            return Vec::new();
        };
        let before = (fraction < 1.0).then(|| self.shown_frame(shown.checked_sub(1)?)).flatten();
        let before = before
            .as_ref()
            .map(|frame| frame.units.iter().map(|unit| (unit.tag, unit)).collect::<HashMap<_, _>>())
            .unwrap_or_default();
        let (Ok(slots), Ok(types)) = (self.slots.lock(), self.types.lock()) else {
            return Vec::new();
        };
        let mut free = HashMap::<(&str, u8, bool), (u32, u32)>::new();
        for run in slots.iter() {
            let pool = &self.pools[run.pool];
            free.insert((pool.unit_type.as_str(), pool.side, run.moving), (run.first, run.first + pool.count));
        }
        let scale = Fixed::SCALE as f32;
        let mut poses = Vec::new();
        let heroes = self.catalog_heroes();
        for unit in &frame.units {
            if unit.is_dead() {
                continue;
            }
            let Some(unit_type) = types.get(&unit.type_id) else {
                continue;
            };
            if heroes.contains(&unit_type.as_str()) && self.heroes.iter().any(|&(_, tag)| tag == unit.tag) {
                continue;
            }
            let side = self.teams.get(&unit.player).copied().unwrap_or(2);
            let moving = unit.velocity != Vec2Fixed::ZERO;
            // buildings have standing models only
            let key = [(unit_type.as_str(), side, moving), (unit_type.as_str(), side, !moving)]
                .into_iter()
                .find(|key| free.get(key).is_some_and(|(next, end)| next < end));
            let Some(run) = key.and_then(|key| free.get_mut(&key)) else {
                continue;
            };
            let slot = run.0;
            run.0 += 1;
            let mut position = [unit.position.x.raw() as f32 / scale, unit.position.y.raw() as f32 / scale];
            let turn = |facing: i32| (facing.wrapping_sub(0x2000) & 0x7fff) as f32 / 0x8000 as f32 * std::f32::consts::TAU;
            let mut facing = turn(unit.facing);
            if let Some(old) = before.get(&unit.tag) {
                let from = [old.position.x.raw() as f32 / scale, old.position.y.raw() as f32 / scale];
                for axis in 0..2 {
                    position[axis] = from[axis] + (position[axis] - from[axis]) * fraction;
                }
                let start = turn(old.facing);
                let mut way = facing - start;
                if way > std::f32::consts::PI {
                    way -= std::f32::consts::TAU;
                } else if way < -std::f32::consts::PI {
                    way += std::f32::consts::TAU;
                }
                facing = start + way * fraction;
            }
            poses.push(SlotPose { slot, position, facing, moving, side });
        }
        poses
    }

    /// Every unit of the stream at the loop shown except the heroes the app draws itself.
    pub fn markers(&self) -> Vec<SimHostMarker> {
        let Some(frame) = self.applied().and_then(|shown| self.frame(shown)) else {
            return Vec::new();
        };
        let scale = Fixed::SCALE as f32;
        frame
            .units
            .iter()
            .filter(|unit| !self.heroes.iter().any(|&(_, tag)| tag == unit.tag))
            .map(|unit| SimHostMarker {
                position: [unit.position.x.raw() as f32 / scale, unit.position.y.raw() as f32 / scale],
                team: self.teams.get(&unit.player).copied(),
                hero: false,
                dead: unit.is_dead(),
            })
            .collect()
    }
}
