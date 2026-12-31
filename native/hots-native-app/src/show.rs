//! The picture of a match as the engine itself had it: `<stream>.show`, written by the player beside the units' stream
//! (`engine/hots-engine/src/play/show.rs` describes the format). For every loop it has the actors that have a model, their
//! places, looks and the clips their models play. Nothing of it is worked out here except what the engine does between two
//! loops: the clips' own time and weight at a moment of the scene's clock (`Clips::at`).
//!
//! The file grows while the match is computed; `refresh` takes in what is new. Every value of an actor is kept with the loop
//! it holds from, so that any moment of the match can be shown at once.

use glam::{Mat4, Quat, Vec3, Vec4};
use hots_import::clips::{Curve, CurveCollection};
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    sync::Arc,
};

/// The first version has no records of covers.
const MAGICS: [&[u8; 8]; 2] = [b"HSHOW2\0\0", b"HSHOW3\0\0"];
/// The living actors are listed for runs of so many loops.
const RUN: u32 = 64;
/// Weights below this count as none (`0x11dec40`, the constant at `0x7ff6f30a2758`).
const NO_WEIGHT: f32 = 1.0e-5;

/// A file of a model: the first one is the model, the others hold animations for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShowFile {
    pub path: String,
    /// Its collections (STC) among those of all the files of the model.
    pub first_collection: u16,
    pub end_collection: u16,
}

/// A model the way an actor has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShowModel {
    pub files: Vec<ShowFile>,
    /// Textures it has in place of its own ones, both by path: the colours of a skin or a mount.
    pub textures: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub shown: bool,
    pub opacity: f32,
    pub tint: [f32; 3],
    pub team_colors: [[f32; 4]; 4],
}

/// A bone that something else than the clips moves, a turret for one: how it stands in its model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub bone: u16,
    pub place: Place,
}

/// Another actor's materials on an actor's model: a glaze over a hero that teleports, the see-through skin of its copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cover {
    /// The actor the materials come from, by its number in `actors`. It plays clips of its own and is itself not shown.
    pub actor: u32,
    /// `OVER`, or how the names of the materials that it replaces are compared (`covers::takes_place`).
    pub how: u8,
}

impl Cover {
    /// Its first material lies over those of the model.
    pub const OVER: u8 = 255;
}

/// A clip of a model, by the names of the engine's own entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub collection: u32,
    pub sequence: u16,
    pub flags: u16,
    pub slot: u16,
    pub blend: u16,
    pub factor: f32,
    pub start: i32,
    pub blend_start: i32,
    pub offset: i32,
    pub base: i32,
    pub since: i32,
    pub weight_in: f32,
    pub weight_out: f32,
    pub rate: f32,
    pub priority: i32,
    pub paused: i32,
    pub paused_at: i32,
}

/// What a model plays, the highest priority first.
#[derive(Clone, Debug, PartialEq)]
pub struct Clips {
    /// The clock the whole model stands at, if it does.
    pub still: Option<i32>,
    pub list: Arc<[Clip]>,
}

/// A clip at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playing {
    pub collection: u32,
    pub flags: u16,
    pub slot: u16,
    pub weight: f32,
    /// Its local time in ms, not yet taken around for one that repeats: every curve has its own end.
    pub time: i32,
    pub rate: f32,
}

/// The local times (ms) a clip went through from one moment to another, both ends included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passed {
    pub collection: u32,
    pub first: i32,
    pub last: i32,
    pub repeats: bool,
}

impl Passed {
    /// The sum of what `curve` has at the keys gone through, as `0x1225460` counts events: those above zero.
    pub fn sum(&self, curve: &Curve) -> f32 {
        let between = |first: i32, last: i32| -> f32 {
            let keys = curve.times.iter().zip(curve.values.iter());
            keys.filter(|(&time, _)| first <= time && time <= last).map(|(_, value)| value.x.max(0.0)).sum()
        };
        let end = curve.end as i32;
        if self.last < self.first {
            return 0.0;
        }
        if !self.repeats || end <= 0 {
            return between(self.first, self.last);
        }
        match self.last.div_euclid(end) - self.first.div_euclid(end) {
            0 => between(self.first.rem_euclid(end), self.last.rem_euclid(end)),
            turns => between(self.first.rem_euclid(end), end) + between(0, self.last.rem_euclid(end)) + (turns - 1) as f32 * between(0, end),
        }
    }
}

impl Clip {
    /// The clip starts over at the end of its curves.
    pub const REPEATS: u16 = 1;
    /// Its weight grows.
    pub const COMES: u16 = 2;
    /// It is over and its weight falls.
    pub const GOES: u16 = 4;
    /// It moves only what it has curves for; other clips give a value without a curve its rest.
    pub const PARTIAL: u16 = 8;
    /// Its clock is the scene's, whatever the model does.
    const SCENE_CLOCK: u16 = 0x100;
    const PAUSED: u16 = 0x400;

    /// `0x1238950`.
    fn clock(&self, scene: i32, still: Option<i32>) -> i32 {
        if self.flags & Self::SCENE_CLOCK != 0 {
            scene
        } else if let Some(still) = still {
            still
        } else if self.flags & Self::PAUSED != 0 {
            self.paused_at.wrapping_sub(self.paused)
        } else {
            scene.wrapping_sub(self.paused)
        }
    }

    /// `0x11dec40`, as `0x1238170`.
    fn time(&self, clock: i32) -> i32 {
        let gone = clock.wrapping_sub(self.start).wrapping_sub(self.since) as f32 * self.rate;
        let from = self.offset.wrapping_add(self.base);
        let time = (gone as i32).wrapping_add(from);
        if time < 0 && gone > 0.0 && from >= 0 { i32::MAX } else { time }
    }

    /// `0x1233210`: `None` when the clip has faded away.
    fn weight(&self, clock: i32) -> Option<f32> {
        if self.flags & (Self::COMES | Self::GOES) == 0 {
            return Some(self.factor);
        }
        let grown = if self.blend == 0 { 1.0 } else { clock.wrapping_sub(self.blend_start) as f32 / f32::from(self.blend) + self.weight_in };
        let grown = grown.clamp(0.0, 1.0);
        let weight = if self.flags & Self::GOES != 0 { (1.0 - grown) * self.weight_out } else { grown };
        (self.flags & Self::GOES == 0 || weight > 0.0).then_some(weight * self.factor)
    }
}

impl Clips {
    /// The clips at a moment of the scene's clock (ms).
    pub fn at(&self, scene: i32) -> Vec<Playing> {
        self.list
            .iter()
            .filter_map(|clip| {
                let clock = clip.clock(scene, self.still);
                let (weight, time) = (clip.weight(clock)?, clip.time(clock));
                Some(Playing { collection: clip.collection, flags: clip.flags, slot: clip.slot, weight, time, rate: clip.rate })
            })
            .collect()
    }

    /// What the clips went through after the moment `from` up to `to` (`0x121ad20`); one that began meanwhile from its start.
    pub fn passed(&self, from: i32, to: i32) -> impl Iterator<Item = Passed> + '_ {
        self.list.iter().filter_map(move |clip| {
            let (before, now) = (clip.clock(from, self.still), clip.clock(to, self.still));
            clip.weight(now)?;
            let begins = clip.start.wrapping_add(clip.since);
            let first = if begins > before && begins <= now { clip.time(begins) } else { clip.time(before).saturating_add(1) };
            Some(Passed { collection: clip.collection, first, last: clip.time(now), repeats: clip.flags & Clip::REPEATS != 0 })
        })
    }
}

/// The value of a curve at a clip's local time: between two keys on the way from one to the other, unless it is stepped.
pub fn curve_value(curve: &Curve, playing: &Playing, stepped: bool) -> Vec4 {
    let mut time = playing.time;
    if playing.flags & Clip::REPEATS != 0 && curve.end as i32 > 0 {
        time %= curve.end as i32;
    }
    let (Some(first), Some(last)) = (curve.values.first(), curve.values.last()) else {
        return Vec4::ZERO;
    };
    let next = curve.times.partition_point(|&key| key <= time);
    if next == 0 {
        return *first;
    }
    if next >= curve.times.len() {
        return *last;
    }
    let (from, to) = (curve.values[next - 1], curve.values[next]);
    if stepped {
        return from;
    }
    let (start, end) = (curve.times[next - 1], curve.times[next]);
    from.lerp(to, (time - start) as f32 / (end - start) as f32)
}

/// How values of several clips go over into each other.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mix {
    Vector,
    Rotation,
}

/// The value of a bone's part out of all the clips that move it (`0x11dec40`, `0x1264990`): `rest` stands for a full clip
/// without a curve for it. `None`: no clip has one.
pub fn mixed_value(collections: &[CurveCollection], playing: &[Playing], target: usize, stepped: bool, rest: Vec4, mix: Mix) -> Option<Vec4> {
    let mut values: [(f32, Vec4); 32] = [(0.0, Vec4::ZERO); 32];
    let mut slots = [0_u16; 32];
    let (mut count, mut left, mut any) = (0_usize, 1.0_f32, false);
    for clip in playing {
        if count == values.len() {
            break;
        }
        if count > 0 && clip.weight < NO_WEIGHT && values[count - 1].0 < NO_WEIGHT {
            continue;
        }
        let curve = collections.get(clip.collection as usize).and_then(|collection| collection.curve(target));
        if (curve.is_none() && clip.flags & Clip::PARTIAL != 0) || slots[..count].contains(&clip.slot) {
            continue;
        }
        slots[count] = clip.slot;
        left -= clip.weight;
        any |= curve.is_some();
        values[count] = (clip.weight, curve.map_or(rest, |curve| curve_value(curve, clip, stepped)));
        count += 1;
        if left <= NO_WEIGHT {
            break;
        }
    }
    if !any {
        return None;
    }
    let values = &mut values[..count];
    if count == 1 || left > 0.99999 {
        return Some(values[count - 1].1);
    }
    if left < 0.0 {
        values[count - 1].0 += left;
    }
    let mut from = count as isize - 2;
    while from >= 0 && values[from as usize].0 + values[from as usize + 1].0 <= NO_WEIGHT {
        from -= 1;
    }
    let (mut sum, mut value) = values[(from + 1) as usize];
    while from >= 0 {
        let (weight, toward) = values[from as usize];
        sum += weight;
        let part = if sum == 0.0 { 0.0 } else { weight / sum };
        let part = (3.0 - 2.0 * part) * part * part;
        value = match mix {
            Mix::Vector => value.lerp(toward, part),
            // `0x2eecb0`: the shorter way, straight and then to its length
            Mix::Rotation => {
                let toward = if value.dot(toward).is_sign_negative() { -toward } else { toward };
                value.lerp(toward, part).normalize()
            }
        };
        from -= 1;
    }
    Some(value)
}

/// The value of anything but a bone (`0x11dde20`, `0x11de2c0`): the first clip that has a say decides alone, one that is over
/// only when there is no other. `None`: the value stays as the model has it.
pub fn first_value(collections: &[CurveCollection], playing: &[Playing], target: usize, stepped: bool) -> Option<Vec4> {
    let (clip, curve) = first_say(collections, playing, target)?;
    curve.map(|curve| curve_value(curve, clip, stepped))
}

/// The clip that decides about a value and its curve, if it has one.
pub fn first_say<'a>(collections: &'a [CurveCollection], playing: &'a [Playing], target: usize) -> Option<(&'a Playing, Option<&'a Curve>)> {
    for over in [false, true] {
        for clip in playing.iter().filter(|clip| over || clip.flags & Clip::GOES == 0) {
            let curve = collections.get(clip.collection as usize).and_then(|collection| collection.curve(target));
            if curve.is_none() && clip.flags & Clip::PARTIAL != 0 {
                continue;
            }
            return Some((clip, curve));
        }
    }
    None
}

/// Values that hold from a loop on.
#[derive(Debug)]
struct Course<T>(Vec<(u32, T)>);

impl<T> Default for Course<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Course<T> {
    fn at(&self, game_loop: u32) -> Option<&T> {
        let next = self.0.partition_point(|(from, _)| *from <= game_loop);
        self.0.get(next.checked_sub(1)?).map(|(_, value)| value)
    }
    fn set(&mut self, game_loop: u32, value: T) {
        match self.0.last_mut() {
            Some((from, last)) if *from == game_loop => *last = value,
            _ => self.0.push((game_loop, value)),
        }
    }
}

pub struct Actor {
    pub id: u32,
    /// The unit it belongs to, 0 for none.
    pub unit: u32,
    pub name: Arc<str>,
    pub born: u32,
    /// The first loop without it.
    pub gone: u32,
    models: Course<u16>,
    places: Course<Place>,
    looks: Course<Look>,
    clips: Course<Clips>,
    /// The bones that something else than the clips moves, as they stand in the world.
    held: Course<Arc<[(u16, Mat4)]>>,
    /// What lies on its model, in the order it is drawn.
    covers: Course<Arc<[Cover]>>,
}

impl Place {
    pub fn matrix(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.position)
    }
    fn toward(self, to: Place, part: f32) -> Place {
        Place {
            position: self.position.lerp(to.position, part),
            rotation: self.rotation.slerp(to.rotation, part),
            scale: self.scale.lerp(to.scale, part),
        }
    }
}

impl Actor {
    pub fn model(&self, game_loop: u32) -> Option<u16> {
        self.models.at(game_loop).copied()
    }
    pub fn place(&self, game_loop: u32) -> Option<Place> {
        self.places.at(game_loop).copied()
    }
    /// Its place between a loop and the next one, as the engine draws units between two loops.
    pub fn place_between(&self, game_loop: u32, part: f32) -> Option<Place> {
        let from = self.place(game_loop)?;
        let to = (game_loop + 1 < self.gone).then(|| self.place(game_loop + 1)).flatten().unwrap_or(from);
        Some(from.toward(to, part))
    }
    /// The bones that are held between a loop and the next one, on their way as the actor is.
    pub fn held_between(&self, game_loop: u32, part: f32) -> Vec<Held> {
        let from = self.held_at(game_loop);
        let to = if game_loop + 1 < self.gone { self.held_at(game_loop + 1) } else { Vec::new() };
        from.into_iter()
            .map(|held| {
                let next = to.iter().find(|next| next.bone == held.bone).unwrap_or(&held);
                Held { bone: held.bone, place: held.place.toward(next.place, part) }
            })
            .collect()
    }
    fn held_at(&self, game_loop: u32) -> Vec<Held> {
        let Some(held) = self.held.at(game_loop).filter(|held| !held.is_empty()) else {
            return Vec::new();
        };
        let Some(model) = self.place(game_loop).map(|place| place.matrix().inverse()).filter(|model| model.is_finite()) else {
            return Vec::new();
        };
        held.iter()
            .map(|&(bone, stands)| {
                let (scale, rotation, position) = (model * stands).to_scale_rotation_translation();
                Held { bone, place: Place { position, rotation, scale } }
            })
            .collect()
    }
    pub fn look(&self, game_loop: u32) -> Option<Look> {
        self.looks.at(game_loop).copied()
    }
    pub fn clips(&self, game_loop: u32) -> Option<&Clips> {
        self.clips.at(game_loop)
    }
    pub fn covers(&self, game_loop: u32) -> &[Cover] {
        self.covers.at(game_loop).map_or(&[], |covers| covers)
    }
}

/// The number of a model's actors that are shown or lie on others, now and at most.
#[derive(Clone, Copy, Default)]
struct Count {
    now: u32,
    most: u32,
}

pub struct Show {
    file: File,
    /// What was read and does not make a whole record yet.
    rest: Vec<u8>,
    pub models: Vec<ShowModel>,
    counts: Vec<Count>,
    /// The same of those whose materials lie on others.
    cover_counts: Vec<Count>,
    pub actors: Vec<Actor>,
    living: HashMap<u32, u32>,
    /// The models of what lies on the living actors, by the actor's number.
    worn: HashMap<u32, Vec<u16>>,
    /// The scene's clock at every loop, the first one's number apart.
    clocks: Vec<i32>,
    first_loop: u32,
    /// The actors that live in each run of loops.
    runs: Vec<Vec<u32>>,
}

struct Record<'a>(&'a [u8]);

impl<'a> Record<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(count)?;
        self.0 = tail;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn i32(&mut self) -> Option<i32> {
        self.u32().map(|word| word as i32)
    }
    fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }
    fn floats<const N: usize>(&mut self) -> Option<[f32; N]> {
        let bytes = self.take(4 * N)?;
        Some(std::array::from_fn(|k| f32::from_le_bytes([bytes[4 * k], bytes[4 * k + 1], bytes[4 * k + 2], bytes[4 * k + 3]])))
    }
    fn axis(&mut self, last: f32) -> Option<Vec4> {
        Some(Vec3::from_array(self.floats()?).extend(last))
    }
    fn place(&mut self) -> Option<Place> {
        Some(Place {
            position: Vec3::from_array(self.floats()?),
            rotation: Quat::from_array(self.floats()?),
            scale: Vec3::from_array(self.floats()?),
        })
    }
    fn text(&mut self) -> Option<String> {
        let length = self.u16()? as usize;
        Some(self.take(length)?.iter().map(|&byte| char::from(byte)).collect())
    }
    fn clip(&mut self) -> Option<Clip> {
        Some(Clip {
            collection: self.u32()?,
            sequence: self.u16()?,
            flags: self.u16()?,
            slot: self.u16()?,
            blend: self.u16()?,
            factor: self.f32()?,
            start: self.i32()?,
            blend_start: self.i32()?,
            offset: self.i32()?,
            base: self.i32()?,
            since: self.i32()?,
            weight_in: self.f32()?,
            weight_out: self.f32()?,
            rate: self.f32()?,
            priority: self.i32()?,
            paused: self.i32()?,
            paused_at: self.i32()?,
        })
    }
}

impl Show {
    pub fn open(path: &str) -> std::io::Result<Self> {
        let mut file = File::open(path)?;
        let mut magic = [0; 8];
        file.read_exact(&mut magic)?;
        if !MAGICS.contains(&&magic) {
            return Err(std::io::Error::other("not the picture of a match"));
        }
        let mut show = Self {
            file,
            rest: Vec::new(),
            models: Vec::new(),
            counts: Vec::new(),
            cover_counts: Vec::new(),
            actors: Vec::new(),
            living: HashMap::new(),
            worn: HashMap::new(),
            clocks: Vec::new(),
            first_loop: 0,
            runs: Vec::new(),
        };
        show.refresh()?;
        Ok(show)
    }

    /// Is there a picture as the player of today writes it?
    pub fn is_current(path: &str) -> bool {
        let mut magic = [0; 8];
        File::open(path).and_then(|mut file| file.read_exact(&mut magic)).is_ok() && &magic == MAGICS[MAGICS.len() - 1]
    }

    /// Takes in what was written since the last call, a part of it if it is much: `true` when there is more.
    pub fn refresh(&mut self) -> std::io::Result<bool> {
        const PART: u64 = 512 << 10;
        let at = self.file.stream_position()?;
        let length = self.file.seek(SeekFrom::End(0))?;
        self.file.seek(SeekFrom::Start(at))?;
        if length <= at {
            return Ok(false);
        }
        let mut bytes = std::mem::take(&mut self.rest);
        (&mut self.file).take(PART).read_to_end(&mut bytes)?;
        let mut record = Record(&bytes);
        loop {
            let whole = record.0;
            match self.read(&mut record) {
                Some(true) => {}
                Some(false) => return Err(std::io::Error::other("the picture of the match is damaged")),
                None => {
                    self.rest = whole.to_vec();
                    break;
                }
            }
        }
        Ok(length - at > PART)
    }

    pub fn first_loop(&self) -> u32 {
        self.first_loop
    }
    /// The last loop that is whole: the one after it has begun.
    pub fn last_loop(&self) -> Option<u32> {
        (self.clocks.len() as u32).checked_sub(2).map(|index| self.first_loop + index)
    }
    /// The scene's clock (ms) at a moment.
    pub fn clock(&self, game_loop: u32, part: f32) -> i32 {
        let index = game_loop.saturating_sub(self.first_loop) as usize;
        let last = self.clocks.last().copied().unwrap_or(0);
        let from = self.clocks.get(index).copied().unwrap_or(last);
        let to = self.clocks.get(index + 1).copied().unwrap_or(from);
        from + ((to - from) as f32 * part) as i32
    }
    /// The loop and the part of it at which the scene's clock shows `clock`.
    pub fn moment(&self, clock: i32) -> (u32, f32) {
        let next = self.clocks.partition_point(|&time| time <= clock);
        let Some(index) = next.checked_sub(1) else {
            return (self.first_loop, 0.0);
        };
        let from = self.clocks[index];
        let part = self.clocks.get(next).map_or(0.0, |&to| (clock - from) as f32 / (to - from) as f32);
        (self.first_loop + index as u32, part)
    }
    /// The first loop from `from` on at which each model belongs to an actor, for those that have one.
    pub fn uses(&self, from: u32) -> HashMap<u16, u32> {
        let mut uses = HashMap::new();
        for actor in self.actors.iter().filter(|actor| actor.gone > from) {
            for (index, &(since, model)) in actor.models.0.iter().enumerate() {
                if actor.models.0.get(index + 1).is_some_and(|&(until, _)| until <= from) {
                    continue;
                }
                let when = since.max(from);
                uses.entry(model).and_modify(|first: &mut u32| *first = when.min(*first)).or_insert(when);
            }
        }
        uses
    }
    /// The first loop from `from` on at which each model lies on an actor, for those that do.
    pub fn cover_uses(&self, from: u32) -> HashMap<u16, u32> {
        let mut uses = HashMap::new();
        for actor in self.actors.iter().filter(|actor| actor.gone > from) {
            for (index, (since, covers)) in actor.covers.0.iter().enumerate() {
                if actor.covers.0.get(index + 1).is_some_and(|&(until, _)| until <= from) {
                    continue;
                }
                let when = from.max(*since);
                for model in covers.iter().filter_map(|cover| self.actors[cover.actor as usize].model(when)) {
                    uses.entry(model).and_modify(|first: &mut u32| *first = when.min(*first)).or_insert(when);
                }
            }
        }
        uses
    }
    /// How many actors with this model are shown at once, at most.
    pub fn most_shown(&self, model: u16) -> u32 {
        self.counts.get(model as usize).map_or(0, |count| count.most)
    }
    /// How many actors with this model lie on others at once, at most.
    pub fn most_worn(&self, model: u16) -> u32 {
        self.cover_counts.get(model as usize).map_or(0, |count| count.most)
    }
    /// The actors that live at a loop, by their numbers in `actors`.
    pub fn living(&self, game_loop: u32) -> impl Iterator<Item = (u32, &Actor)> {
        self.runs
            .get((game_loop / RUN) as usize)
            .into_iter()
            .flatten()
            .map(|&number| (number, &self.actors[number as usize]))
            .filter(move |(_, actor)| actor.born <= game_loop && game_loop < actor.gone)
    }

    fn now(&self) -> u32 {
        self.first_loop + (self.clocks.len() as u32).saturating_sub(1)
    }
    fn count(&mut self, model: Option<u16>, shown: bool, more: bool) {
        if let Some(count) = model.filter(|_| shown).and_then(|model| self.counts.get_mut(model as usize)) {
            count.now = if more { count.now + 1 } else { count.now.saturating_sub(1) };
        }
    }

    /// Counts what lies on an actor from now on.
    fn wear(&mut self, number: u32, covers: &[Cover]) {
        let models = covers.iter().filter_map(|cover| self.actors[cover.actor as usize].models.0.last().map(|(_, model)| *model));
        let models = models.collect::<Vec<_>>();
        for &model in &models {
            self.cover_counts[model as usize].now += 1;
        }
        let before = if models.is_empty() { self.worn.remove(&number) } else { self.worn.insert(number, models) };
        for model in before.unwrap_or_default() {
            self.cover_counts[model as usize].now -= 1;
        }
    }

    /// One record; `None` when it is not whole, `false` when it makes no sense.
    fn read(&mut self, record: &mut Record) -> Option<bool> {
        let now = self.now();
        let kind = record.u8()?;
        if kind == 0 {
            let (game_loop, clock) = (record.u32()?, record.i32()?);
            if self.clocks.is_empty() {
                self.first_loop = game_loop;
            } else if game_loop != now + 1 {
                return Some(false);
            }
            self.clocks.push(clock);
            for count in self.counts.iter_mut().chain(&mut self.cover_counts) {
                count.most = count.most.max(count.now);
            }
            let run = (game_loop / RUN) as usize;
            if run >= self.runs.len() {
                self.runs.resize(run + 1, Vec::new());
                self.runs[run] = self.living.values().copied().collect();
                self.runs[run].sort_unstable();
            }
            return Some(true);
        }
        if kind == 1 {
            let (number, files) = (record.u16()?, record.u8()?);
            let mut model = ShowModel::default();
            for _ in 0..files {
                let path = record.text()?;
                let (_, _) = (record.u16()?, record.u16()?);
                model.files.push(ShowFile { path, first_collection: record.u16()?, end_collection: record.u16()? });
            }
            for _ in 0..record.u8()? {
                model.textures.push((record.text()?, record.text()?));
            }
            if number as usize != self.models.len() {
                return Some(false);
            }
            self.models.push(model);
            self.counts.push(Count::default());
            self.cover_counts.push(Count::default());
            return Some(true);
        }
        let id = record.u32()?;
        if kind == 2 {
            let (_, unit, model, name) = (record.u32()?, record.u32()?, record.u16()?, record.text()?);
            if usize::from(model) >= self.models.len() {
                return Some(false);
            }
            let mut models = Course::default();
            models.set(now, model);
            let number = self.actors.len() as u32;
            self.actors.push(Actor {
                id,
                unit,
                name: name.into(),
                born: now,
                gone: u32::MAX,
                models,
                places: Course::default(),
                looks: Course::default(),
                clips: Course::default(),
                held: Course::default(),
                covers: Course::default(),
            });
            self.living.insert(id, number);
            self.runs.last_mut()?.push(number);
            return Some(true);
        }
        enum Change {
            Gone,
            Model(u16),
            Place(Place),
            Look(Look),
            Clips(Clips),
            Held(Arc<[(u16, Mat4)]>),
            Covers(Arc<[Cover]>),
        }
        let change = match kind {
            3 => Change::Gone,
            4 => {
                let model = record.u16()?;
                if usize::from(model) >= self.models.len() {
                    return Some(false);
                }
                Change::Model(model)
            }
            5 => Change::Place(record.place()?),
            6 => {
                let shown = record.u32()? == 3;
                let (opacity, tint, colors) = (record.f32()?, record.floats()?, record.floats::<16>()?);
                Change::Look(Look { shown, opacity, tint, team_colors: std::array::from_fn(|k| std::array::from_fn(|c| colors[4 * k + c])) })
            }
            7 => {
                let (still, count) = (record.i32()?, record.u8()?);
                let list = (0..count).map(|_| record.clip()).collect::<Option<Vec<_>>>()?;
                Change::Clips(Clips { still: (still != -1).then_some(still), list: list.into() })
            }
            8 => {
                let count = record.u16()?;
                let held = (0..count).map(|_| {
                    let (bone, [x, y, z, origin]) = (record.u16()?, [record.axis(0.0)?, record.axis(0.0)?, record.axis(0.0)?, record.axis(1.0)?]);
                    Some((bone, Mat4::from_cols(x, y, z, origin)))
                });
                let held = held.collect::<Option<Vec<_>>>()?;
                Change::Held(held.into())
            }
            9 => {
                let count = record.u8()?;
                let covers = (0..count).map(|_| Some((record.u32()?, record.u8()?))).collect::<Option<Vec<_>>>()?;
                let covers = covers.into_iter().filter_map(|(id, how)| Some(Cover { actor: *self.living.get(&id)?, how }));
                Change::Covers(covers.collect())
            }
            _ => return Some(false),
        };
        let Some(&number) = self.living.get(&id) else {
            return Some(false);
        };
        let actor = &mut self.actors[number as usize];
        let shown = |actor: &Actor| actor.looks.0.last().is_some_and(|(_, look)| look.shown);
        let model = |actor: &Actor| actor.models.0.last().map(|(_, model)| *model);
        let before = (model(actor), shown(actor));
        match change {
            Change::Gone => {
                actor.gone = now;
                self.living.remove(&id);
                self.count(before.0, before.1, false);
                self.wear(number, &[]);
                return Some(true);
            }
            Change::Model(value) => actor.models.set(now, value),
            Change::Place(value) => {
                actor.places.set(now, value);
                return Some(true);
            }
            Change::Look(value) => actor.looks.set(now, value),
            Change::Clips(value) => {
                actor.clips.set(now, value);
                return Some(true);
            }
            Change::Held(value) => {
                actor.held.set(now, value);
                return Some(true);
            }
            Change::Covers(value) => {
                actor.covers.set(now, value.clone());
                self.wear(number, &value);
                return Some(true);
            }
        }
        let after = (model(actor), shown(actor));
        if before != after {
            self.count(before.0, before.1, false);
            self.count(after.0, after.1, true);
        }
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(flags: u16) -> Clip {
        Clip {
            collection: 0,
            sequence: 0,
            flags,
            slot: 0,
            blend: 0,
            factor: 1.0,
            start: 1000,
            blend_start: 1000,
            offset: 0,
            base: 0,
            since: 0,
            weight_in: 0.0,
            weight_out: 1.0,
            rate: 1.0,
            priority: 0,
            paused: 0,
            paused_at: 0,
        }
    }
    fn alone(clip: Clip) -> Clips {
        Clips { still: None, list: [clip].into() }
    }
    /// A recording of the given records in a file of its own.
    fn recorded(name: &str, records: &[Vec<u8>]) -> Show {
        let path = std::env::temp_dir().join(format!("tank-field-{name}-{}.show", std::process::id()));
        std::fs::write(&path, [MAGICS[1].to_vec(), records.concat()].concat()).unwrap();
        let show = Show::open(path.to_str().unwrap()).unwrap();
        std::fs::remove_file(path).unwrap();
        show
    }
    fn record(kind: u8, words: &[&[u8]]) -> Vec<u8> {
        [&[kind][..], &words.concat()].concat()
    }

    #[test]
    fn covers_are_kept_and_counted() {
        let game_loop = |number: u32| record(0, &[&number.to_le_bytes(), &(62 * number).to_le_bytes()]);
        let model = |number: u16| record(1, &[&number.to_le_bytes(), &[0, 0]]);
        let actor = |id: u32, model: u16| record(2, &[&id.to_le_bytes(), &[0; 8], &model.to_le_bytes(), &[0, 0]]);
        let covers = |id: u32, on: &[(u32, u8)]| {
            let on = on.iter().map(|(id, how)| [&id.to_le_bytes()[..], &[*how]].concat()).collect::<Vec<_>>().concat();
            record(9, &[&id.to_le_bytes(), &[(on.len() / 5) as u8], &on])
        };
        let show = recorded(
            "covers",
            &[
                game_loop(1), model(0), model(1), actor(70, 0), actor(71, 1), actor(72, 1), covers(70, &[(71, Cover::OVER), (72, 0)]),
                game_loop(2), covers(70, &[(72, 0)]),
                game_loop(3), covers(70, &[]), actor(73, 0), covers(73, &[(71, 2)]),
                game_loop(4), record(3, &[&73_u32.to_le_bytes()]),
                game_loop(5),
            ],
        );
        let on = |number: usize, game_loop| show.actors[number].covers(game_loop).iter().map(|cover| (cover.actor, cover.how)).collect::<Vec<_>>();
        assert_eq!(on(0, 1), [(1, Cover::OVER), (2, 0)]);
        assert_eq!(on(0, 2), [(2, 0)]);
        assert!(on(0, 3).is_empty());
        assert_eq!(on(3, 3), [(1, 2)]);
        assert_eq!((show.most_worn(0), show.most_worn(1), show.most_shown(1)), (0, 2, 0));
        assert_eq!(show.cover_counts[1].now, 0);
    }

    fn curve(end: u32, keys: &[(i32, f32)]) -> Curve {
        Curve { end, times: keys.iter().map(|key| key.0).collect(), values: keys.iter().map(|key| Vec4::splat(key.1)).collect() }
    }

    #[test]
    fn time_follows_the_clock_the_rate_and_the_pauses() {
        assert_eq!(alone(clip(0)).at(1500)[0].time, 500);
        assert_eq!(alone(Clip { rate: 2.0, offset: 30, ..clip(0) }).at(1500)[0].time, 1030);
        assert_eq!(alone(Clip { paused: 100, ..clip(0) }).at(1500)[0].time, 400);
        assert_eq!(alone(Clip { paused_at: 1200, ..clip(Clip::PAUSED) }).at(1500)[0].time, 200);
        assert_eq!(Clips { still: Some(1100), list: [clip(0)].into() }.at(1500)[0].time, 100);
        assert_eq!(Clips { still: Some(1100), list: [clip(Clip::SCENE_CLOCK)].into() }.at(1500)[0].time, 500);
    }

    #[test]
    fn weights_grow_and_fall() {
        let comes = Clip { blend: 200, ..clip(Clip::COMES) };
        assert_eq!(alone(comes).at(1050)[0].weight, 0.25);
        assert_eq!(alone(comes).at(1500)[0].weight, 1.0);
        let goes = Clip { blend: 200, weight_out: 0.5, ..clip(Clip::GOES) };
        assert_eq!(alone(goes).at(1100)[0].weight, 0.25);
        assert!(alone(goes).at(1200).is_empty());
    }

    #[test]
    fn curves_repeat_and_step() {
        let curve = curve(100, &[(0, 0.0), (100, 10.0)]);
        let playing = |time, flags| Playing { collection: 0, flags, slot: 0, weight: 1.0, time, rate: 1.0 };
        assert_eq!(curve_value(&curve, &playing(50, 0), false).x, 5.0);
        assert_eq!(curve_value(&curve, &playing(150, 0), false).x, 10.0);
        assert_eq!(curve_value(&curve, &playing(150, Clip::REPEATS), false).x, 5.0);
        assert_eq!(curve_value(&curve, &playing(50, 0), true).x, 0.0);
        let early = self::curve(100, &[(-7633, 0.0), (0, 0.0), (50, 1.0), (80, 1.0), (100, 0.0)]);
        assert_eq!([-1, 0, 49, 50, 99, 100].map(|time| curve_value(&early, &playing(time, 0), true).x), [0.0, 0.0, 0.0, 1.0, 1.0, 0.0]);
    }

    #[test]
    fn rotations_mix_straight() {
        let curves = |value: Vec4| CurveCollection::of(vec![Curve { end: 0, times: [0].into(), values: [value].into() }]);
        let (still, turned) = (Vec4::W, Vec4::new(0.0, 0.0, -1.0, 0.0));
        let playing = |collection, slot, weight| Playing { collection, flags: 0, slot, weight, time: 0, rate: 1.0 };
        let mixed = mixed_value(&[curves(turned), curves(still)], &[playing(0, 0, 0.5), playing(1, 1, 1.0)], 0, false, Vec4::W, Mix::Rotation).unwrap();
        assert!(mixed.abs_diff_eq(Vec4::new(0.0, 0.0, -0.5_f32.sqrt(), 0.5_f32.sqrt()), 1.0e-6), "{mixed}");
    }

    /// The recordings are made on the user's own computer from the user's replays and are not part of the project.
    #[test]
    #[ignore = "requires a recorded picture via TANK_FIELD_TEST_SHOW"]
    fn recorded_picture_is_whole() {
        let path = std::env::var("TANK_FIELD_TEST_SHOW").expect("path to the recorded picture");
        let start = std::time::Instant::now();
        let mut show = Show::open(&path).unwrap();
        while show.refresh().unwrap() {}
        let read = start.elapsed();
        let last = show.last_loop().unwrap();
        let (mut most, mut kits, mut clips) = (0, vec![0_u32; show.models.len()], 0_usize);
        for game_loop in show.first_loop()..=last {
            let mut now = vec![0; show.models.len()];
            let mut count = 0;
            for (_, actor) in show.living(game_loop) {
                let look = actor.look(game_loop).unwrap();
                assert!(actor.place(game_loop).unwrap().position.is_finite());
                clips += actor.clips(game_loop).map_or(0, |clips| clips.at(show.clock(game_loop, 0.5)).len());
                if look.shown {
                    now[actor.model(game_loop).unwrap() as usize] += 1;
                    count += 1;
                }
            }
            most = most.max(count);
            for (model, now) in now.into_iter().enumerate() {
                kits[model] = kits[model].max(now);
            }
        }
        for (model, most) in kits.iter().enumerate() {
            assert!(show.most_shown(model as u16) >= *most, "model {model}");
        }
        eprintln!(
            "loops {}..{last}, {} actors, {} models, shown at once {most}, by models {} (counted {}), clips {clips}, read in {read:?}, walked in {:?}",
            show.first_loop(),
            show.actors.len(),
            show.models.len(),
            kits.iter().sum::<u32>(),
            (0..show.models.len()).map(|model| show.most_shown(model as u16)).sum::<u32>(),
            start.elapsed() - read,
        );
    }
}
