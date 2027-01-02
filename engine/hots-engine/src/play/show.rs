//! What the match looks like, beside the .hsim stream: every actor with a model, as the engine itself has it after a loop.
//! The engine's actors choose the model, its place, the clips and their timing; nothing is worked out here, it is read from
//! the visual the actor owns (vtable 0x27b1cb8) and written when it changed.
//!
//! `HSHOW3\0\0`, then for every loop `0, loop u32, scene clock ms u32` and what changed (all little-endian):
//!
//!     1 MODEL   number u16, files u8, for each {length u16, path, first sequence, end, first collection, end: u16 x 4}; the first is the model,
//!               then the textures it has in place of its own (a skin's colours), count u8, for each {length u16, path in the model,
//!               length u16, path of the other}
//!     2 ACTOR   id u32, class u32 (RVA of its vtable), unit tag u32 (0: none), model u16, length u16, catalog name
//!     3 GONE    id u32
//!     4 MODEL   id u32, model u16
//!     5 PLACE   id u32, position f32 x 3, rotation f32 x 4 (x y z w), scale f32 x 3
//!     6 LOOK    id u32, 3 when it is shown u32, opacity f32, tint f32 x 3, team colours f32 x 16
//!     8 HELD    id u32, count u16, for each bone that is not left to the clips (turrets, looking at something) its number u16
//!               and its axes and origin in the world, f32 x 3 each
//!     9 COVER   id u32, count u8, for each actor whose materials lie on this one's: id u32, 255 for a glaze on top of the
//!               model's own materials, else how the names of the materials it stands for are told: 0 whole, 1 the beginning, 2 any
//!     7 CLIPS   id u32, the clock the model stands at i32 (-1: it goes on), count u8, for each CLIP bytes of the entry
//!
//! A clip is an entry of the list the model plays (model instance +0x18), highest priority first; its local time is
//! `offset + base + (clock - paused - start - since) * rate` (0x1238170, 0x1238950), its weight as in 0x1233210.
#[path = "dance.rs"]
pub(super) mod dance;
use crate::rt::*;
use std::collections::HashMap;
use std::io::Write;

const VISUAL: u64 = 0x27b1cb8;
const SCENE_CLASS: u64 = 0x27adda8;
/// The map's own doodads: the client draws them from the map.
const DOODAD: u64 = 0x28bf9e8;
/// Advances the scene by so many ms: the clips' time and their ends, what hangs on bones, effects that are over. The engine's
/// main loop does it for every picture; that loop is not run here.
const ADVANCE_SCENE: u32 = 0x116a600;
/// What the engine does with the actors for every picture, before and after the scene goes on (0x74fcd0): it moves them along
/// with their units, turns and scales them, ends the behaviours whose time is over, takes away the ones that are done.
const MOVE_ACTORS: u32 = 0x1a811c0;
const CLEAR_ACTORS: [u32; 2] = [0x1ac50e0, 0x1a811f0];

/// What every player sees of the map, as the pictures use it (0 and 16: all of them together): the interface takes it over
/// from the match after every loop (0x980e70 > 0x6cca60; that update is not run here). An actor in the fog is hidden.
const TAKE_SIGHT: u32 = 0x789df0;

/// Moves the clips of a model on: those that have come to their end begin to fade, those that have faded go.
const UPDATE_CLIPS: u32 = 0x1233670;

struct Seen { actor: u64, model: u16, data: u64, textures: Vec<u64>, place: [u32; 10], look: [u32; 21], still: i32, clips: Vec<u8>, held: Vec<u8>, cover: Vec<u8> }
struct Show { out: std::io::BufWriter<std::fs::File>, models: HashMap<Vec<u8>, u16>, known: HashMap<u64, Known>, seen: HashMap<u32, Seen> }
/// What is known of a model's data: the path it is of, how its record begins, its textures (once an actor has its materials).
struct Known { path: u64, key: Vec<u8>, layers: Option<Vec<Layer>> }
/// A texture of a model: its material, its place there, the path as the model has it.
struct Layer { material: u64, slot: u64, path: Vec<u8> }
static mut SHOW: Option<Show> = None;
static mut SCENE: u64 = 0;

pub unsafe fn create(path: &str) -> std::io::Result<()> {
    let mut out = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(path)?);
    out.write_all(b"HSHOW3\0\0")?;
    out.flush()?; // who watches the file grow knows from the start what it is
    SHOW = Some(Show { out, models: HashMap::new(), known: HashMap::new(), seen: HashMap::new() });
    Ok(())
}

unsafe fn bytes(at: u64, n: usize) -> &'static [u8] { std::slice::from_raw_parts(at as *const u8, n) }
unsafe fn words<const N: usize>(at: u64) -> [u32; N] { std::array::from_fn(|k| r32(at + 4 * k as u64)) }

/// Where an actor with a model keeps its model object. The objects of the other classes end before it.
const PLACE: u64 = 0x6f0;
/// The size of an actor's object. Every class (0x88 of them, 0x22b0 apart, from [0x3b5adf0]) has a pool at +0x48 its actors are made
/// in (0x1aa0b60): +0x10 the size, +0x4c how many places there are. The number of its place stands before the actor; 0x1aa6100
/// answers where a place is, so the pool that has the actor there is the one of its class.
unsafe fn size(actor: u64) -> u64 {
    let (classes, k) = (r64(img(0x3b5adf0)), r32(actor - 4));
    if classes == 0 { return 0 }
    (0..0x88).map(|c| r64(classes + 0x22b0 * c + 0x48))
        .find(|pool| *pool != 0 && k < r32(pool + 0x4c) && super::call(Target::Rva(0x1aa6100), &[*pool, k as u64, k as u64]) + 4 == actor)
        .map_or(0, |pool| r64(pool + 0x10))
}
/// The model object of an actor, for the classes that have one: the object is long enough, and the first actor of the class that
/// has something there tells what it is (asking the system whether a place can be read takes long).
unsafe fn visual(actor: u64) -> Option<u64> {
    static mut CLASSES: Option<HashMap<u64, Option<bool>>> = None;
    let has = CLASSES.get_or_insert_with(HashMap::new).entry(r64(actor)).or_insert_with(|| if size(actor) < PLACE + 8 { Some(false) } else { None });
    if *has == Some(false) { return None }
    let v = r64(actor + PLACE);
    if v < 0x10000 || v & 7 != 0 || v >> 47 != 0 { return None }
    let has = *has.get_or_insert_with(|| super::state::readable(v) && r64(v).wrapping_sub(BASE) == VISUAL);
    (has && r64(v).wrapping_sub(BASE) == VISUAL).then_some(v)
}
/// Every living actor, by the engine's own table: (id, actor).
unsafe fn actors() -> impl Iterator<Item = (u32, u64)> {
    let n = r32(img(0x3b6d1b4)) as u64;
    (0..n).filter_map(|k| {
        let row = r64(img(0x3b6d1b8) + 8 * (k >> 8)) + 16 * (k & 255);
        let id = r32(row);
        (id != 0 && id != u32::MAX && id as u64 >> 16 == k).then(|| (id, r64(row + 8))).filter(|x| x.1 != 0)
    })
}
/// The models of a unit: its own and those of the actors that belong to it (a weapon, a mount, a rider).
pub(super) unsafe fn of_the_unit(tag: u32) -> Vec<u64> {
    actors().filter(|(_, actor)| {
        let scope = r64(actor + 0x20);
        let unit = if scope != 0 { r64(scope + 0x258) } else { 0 };
        unit != 0 && r32(unit + 0x10) == tag
    }).filter_map(|(_, actor)| visual(actor)).collect()
}
/// Whether a unit is a missile: c_unitFlagMissile (19) of its type, as UnitTypeTestFlag (0x205af50) reads it.
unsafe fn is_missile(unit: u64) -> bool {
    let kind = r64(unit + if r8(unit + 0x39) & 0x20 == 0 { 0x18 } else { 0x20 }) & !0x1f;
    kind != 0 && r8(kind + 0xdc + (19 >> 3)) >> (19 & 7) & 1 != 0
}
fn attached_effect(name: &[u8], path: &[u8], owned: bool, divine_star: bool) -> bool {
    let has = |needle: &[u8]| [name, path].iter().any(|s| s.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle)));
    if has(b"DivineStar") || has(b"Divine_Star") { return divine_star || (owned && has(b"Anduin")) }
    owned && (has(b"/effects/") || has(br"\effects\") || has(b"_fx_") || has(b"blobshadow") || has(b"shadowblob") || has(b"splatshadow"))
}

/// The models in the match's scene that are not to be seen, a bit for each player in both: `whole` of these, all that is theirs; `effects`
/// of these, only what they do. Whose an actor is tells the engine: its scope's player (0x1ab9e30), that is the owner of the scope's unit
/// (+0x258), or +0x281 for a scope without one. A scope without a unit is that of an effect; what a hero does flies as a unit too, a missile.
/// Attached effects can share a unit scope with its body. (the actor's number, the model, the unit)
pub(super) unsafe fn of_the_players(whole: u16, effects: u16, divine_star: bool) -> Vec<(u32, u64, u32)> {
    let scene = scene_of_the_world();
    if scene == 0 { return Vec::new() }
    actors().filter_map(|(id, actor)| {
        if r64(actor).wrapping_sub(BASE) == DOODAD { return None }
        let scope = r64(actor + 0x20);
        let unit = if scope == 0 { 0 } else { r64(scope + 0x258) };
        let player = if unit != 0 { r8(unit + 0x44) } else if scope != 0 { r8(scope + 0x281) } else { 16 };
        let bit = 1u16.checked_shl(player.into()).unwrap_or(0);
        let owned = (whole | effects) & bit != 0;
        if !owned && !divine_star { return None }
        let v = visual(actor)?;
        if r64(v + 0x1a0) != scene { return None }
        let all = whole & bit != 0;
        if !all && !(owned && (unit == 0 || is_missile(unit))) {
            // Impacts and returns may belong to a target's scope. Check the
            // actor as well as the asset, which may be shared across skins.
            let record = r64(actor + 0x1f0);
            let link = if record != 0 { r64(record + 8) } else { 0 };
            let name = if link == 0 || r64(link + 8) == 0 { &[][..] } else {
                bytes(r64(link + 8), r32(link + 0x10).min(300) as usize)
            };
            let data = r64(v + 0x158);
            let path = if data == 0 { b"".as_slice() } else { string(r64(data + 0x40)) };
            if !attached_effect(name, path, owned, divine_star) { return None }
        }
        Some((id, v, if all && unit != 0 { r32(unit + 0x10) } else { 0 }))
    }).collect()
}
/// The model is still this actor's: numbers are not given twice.
pub(super) unsafe fn is_still(id: u32, v: u64) -> bool {
    let k = id as u64 >> 16;
    if k >= r32(img(0x3b6d1b4)) as u64 { return false }
    let row = r64(img(0x3b6d1b8) + 8 * (k >> 8)) + 16 * (k & 255);
    r32(row) == id && r64(row + 8) != 0 && visual(r64(row + 8)) == Some(v)
}
unsafe fn string(at: u64) -> &'static [u8] { if at == 0 { b"" } else { std::ffi::CStr::from_ptr(at as *const _).to_bytes() } }
pub(super) unsafe fn path_of(data: u64) -> Vec<u8> { if data == 0 { Vec::new() } else { plain(string(r64(data + 0x40))) } }
fn plain(path: &[u8]) -> Vec<u8> { path.iter().map(|c| if *c == b'\\' { b'/' } else { c.to_ascii_lowercase() }).collect() }
/// A place of a visual's materials holds first what it is drawn with, under a glaze a composite of both (0x12e87e0), then here its own.
const OWN: u64 = 0x10;
/// The textures of a visual's materials, found as the engine finds the ones it puts others in place of (0x123a470, 0x123a750).
/// `None`: it has no materials yet.
unsafe fn layers(v: u64) -> Option<Vec<Layer>> {
    let (model, own) = (r64(v + 0x550), r64(v + 0x558));
    if model == 0 || own == 0 || r64(model + 0x70) == 0 { return None }
    let mut list = Vec::new();
    for material in 0..r32(r64(model + 0x70) + 0x12c) as u64 {
        let m = r64(own + 0x38 * material + OWN);
        if m == 0 { continue }
        let data = r64(m + 0x88);
        for slot in 0..super::call(Target::Address(r64(r64(m) + 0xa0)), &[m]) as u32 as u64 {
            let path = if r32(m + 8) == 0xc {
                if slot < r32(data + 0x30) as u64 { r64(r64(data + 0x34) + 12 * slot + 4) } else { 0 }
            } else {
                let layer = super::call(Target::Address(r64(r64(m) + 0xa8)), &[m, slot]);
                if layer == 0 { 0 } else { r64(layer + 8) }
            };
            let path = string(path);
            if !path.is_empty() { list.push(Layer { material, slot, path: plain(path) }) }
        }
    }
    Some(list)
}
/// The texture a visual has at a place of a material.
unsafe fn texture(v: u64, layer: &Layer) -> u64 {
    let m = r64(r64(v + 0x558) + 0x38 * layer.material + OWN);
    let own = if m == 0 { 0 } else { r64(m + 0x20) };
    if own == 0 { 0 } else { r64(own + 8 * layer.slot) }
}
fn text(out: &mut impl Write, t: &[u8]) -> std::io::Result<()> { out.write_all(&(t.len() as u16).to_le_bytes())?; out.write_all(t) }

/// A clip's bytes that are written, by their places in the entry: all that its time and weight are worked out of.
/// 0 collection u32, 4 sequence u16, 6 flags u16, 8 slot u16, 10 blend ms u16, 12 factor f32, 16 start ms, 20 blend start ms,
/// 24 offset ms, 28 base ms, 32 since ms, 36 weight the blend began at f32, 40 weight the end began at f32, 44 rate f32,
/// 48 priority, 52 ms paused so far, 56 paused at.
const CLIP: [(u64, usize); 4] = [(0, 12), (0x10, 0x20), (0x34, 8), (0x50, 8)];
const CLIP_BYTES: usize = 60;
const HELD_BYTES: usize = 50;

/// The time the pictures are drawn at, in 1/256 of a loop, and the part of a loop it is past the last one (set in 0x66e1c0).
/// The units are drawn that part of the way from where they were a loop before to where they are (0x1ab9f70). The third
/// value set there, the time in ms, stays the frames' own: the movers that swing and trail work out steps from it
/// (0x65b900, +0x228), and it may not go back.
const PICTURE_TIME: u64 = 0x338b5a4;
const PICTURE_PART: u64 = 0x338b2e0;

/// After a loop. The picture is taken at the very moment the loop begins: what the loop started has the scene clock of that
/// moment, the units stand where the game draws them at that moment, and what hangs on bones follows them. Then the scene goes on to the
/// next loop. `loops`: how many went by.
/// The scene the match is seen in. The interface [0x338b2e8] holds the object of the world at +0x248 (0x654d80, 0x6c8800 find it there),
/// and 0x74fcd0 moves on the scene at its +0xc918. Not the scene of the first actor that has a model: the interface's own models are
/// actors too, in scenes of their own, and when one of them came first the whole match was left out.
unsafe fn scene_of_the_world() -> u64 {
    let there = |at: u64| at != 0 && super::state::readable(at);
    let interface = r64(img(0x338b2e8));
    if !there(interface) || !there(interface + 0x248) { return 0 }
    let world = r64(interface + 0x248);
    if !there(world) || !there(world + 0xc918) { return 0 }
    let scene = r64(world + 0xc918);
    if there(scene) && r64(scene).wrapping_sub(BASE) == SCENE_CLASS { scene } else { 0 }
}
pub unsafe fn after(now: u32, loops: u32) {
    if loops == 0 { return }
    if SCENE == 0 {
        SCENE = scene_of_the_world();
        if SCENE == 0 { return }
    }
    super::call(Target::Rva(TAKE_SIGHT), &[]);
    let ms = |l: u32| (l as u64 * 125 / 2) as u32; // 16 loops a second
    let drawn = (r32(img(PICTURE_TIME)), r32(img(PICTURE_PART)));
    w32(img(PICTURE_TIME), now << 8);
    w32(img(PICTURE_PART), 0);
    super::call(Target::Rva(MOVE_ACTORS), &[]);
    super::call(Target::Rva(ADVANCE_SCENE), &[SCENE, 0]);
    let passed = (ms(now) - ms(now.saturating_sub(loops))) as u64;
    let models: Vec<u64> = actors().filter(|(_, a)| r64(*a).wrapping_sub(BASE) != DOODAD).filter_map(|(_, a)| visual(a)).collect();
    for v in models { if r64(v).wrapping_sub(BASE) == VISUAL && r64(v + 0x1a0) == SCENE { update(v, passed) } }
    if let Some(s) = SHOW.as_mut() { s.frame(now).expect("the picture of the match") }
    super::call(Target::Rva(ADVANCE_SCENE), &[SCENE, (ms(now + 1) - ms(now)) as u64]);
    for step in CLEAR_ACTORS { super::call(Target::Rva(step), &[]); }
    w32(img(PICTURE_TIME), drawn.0);
    w32(img(PICTURE_PART), drawn.1);
}
/// What the engine does with every model it is about to draw (0x123b720), as far as others can tell: the clips go on and the
/// bones may be asked for in this picture. Nothing is drawn here, so nobody else does it.
unsafe fn update(v: u64, passed: u64) {
    super::call(Target::Rva(UPDATE_CLIPS), &[v + 0x160, passed]);
    let other = r64(v + 0x718);
    if other != 0 {
        let instance = super::call(Target::Address(r64(r64(other) + 0x50)), &[other]);
        super::call(Target::Rva(UPDATE_CLIPS), &[instance, passed]);
    }
    w32(v + 0x338, r32(SCENE + 0xd14));
}
pub unsafe fn finish() { if let Some(s) = SHOW.as_mut() { s.out.flush().expect("the picture of the match") } }

impl Show {
    unsafe fn frame(&mut self, now: u32) -> std::io::Result<()> {
        let out = &mut self.out;
        out.write_all(&[0])?; out.write_all(&now.to_le_bytes())?; out.write_all(&r32(SCENE + 0xd0c).to_le_bytes())?;
        let mut living = std::collections::HashSet::with_capacity(self.seen.len());
        for (id, actor) in actors() {
            let class = r64(actor).wrapping_sub(BASE);
            if class == DOODAD { continue }
            let Some(v) = visual(actor) else { continue };
            if r64(v + 0x1a0) != SCENE { continue }
            living.insert(id);
            // the model: the same data object is the same model as long as it lives; its path tells
            let data = r64(v + 0x158);
            let path = r64(data + 0x40);
            if self.known.get(&data).is_none_or(|k| k.path != path) {
                let (n, rows) = (r32(data + 0x150).min(255) as u64, r64(data + 0x160));
                let mut key = vec![n as u8];
                for k in 0..n {
                    let row = rows + 0x150 * k;
                    text(&mut key, string(row + 0x10))?;
                    for o in [0x130, 0x134, 0x138, 0x13c] { key.extend_from_slice(&(r32(row + o) as u16).to_le_bytes()) }
                }
                self.known.insert(data, Known { path, key, layers: None });
            }
            let known = self.known.get_mut(&data).unwrap();
            if known.layers.is_none() { known.layers = layers(v) }
            let has = known.layers.as_deref().unwrap_or(&[]);
            let textures: Vec<u64> = has.iter().map(|l| texture(v, l)).collect();
            let model = match self.seen.get(&id) {
                Some(x) if x.data == data && x.textures == textures => x.model,
                _ => {
                    // the engine tells the textures to be replaced by their paths alone, whatever the material
                    let mut other = std::collections::BTreeMap::new();
                    for (l, t) in has.iter().zip(&textures) {
                        let path = if *t == 0 { vec![] } else { plain(string(r64(*t + 0x40))) };
                        if !path.is_empty() && path != l.path { other.insert(&l.path, path); }
                    }
                    let mut key = known.key.clone();
                    key.push(other.len().min(255) as u8);
                    for (from, to) in other.iter().take(255) { text(&mut key, from)?; text(&mut key, to)? }
                    let next = self.models.len() as u16;
                    match self.models.get(&key) { Some(m) => *m, None => { out.write_all(&[1])?; out.write_all(&next.to_le_bytes())?; out.write_all(&key)?; self.models.insert(key, next); next } }
                }
            };
            let q = words::<8>(v + 0x50); // rotation, then (+0x68) position, (+0x78) scale
            let (p, s) = (words::<3>(v + 0x68), words::<3>(v + 0x78));
            let place = [p[0], p[1], p[2], q[0], q[1], q[2], q[3], s[0], s[1], s[2]];
            let mut look = [0u32; 21];
            look[0] = (r8(v + 0xa9) & 3) as u32;
            look[1] = r32(v + 0x578);
            look[2..5].copy_from_slice(&words::<3>(v + 0x588));
            look[5..].copy_from_slice(&words::<16>(v + 0x594));
            let instance = v + 0x160;
            let still = if r8(instance + 0x190) != 0 { r32(instance + 0x18c) as i32 } else { -1 };
            let mut clips = Vec::new();
            let mut e = r64(instance + 0x18);
            while e != 0 {
                if r16(e + 6) & 0x4000 == 0 { for (o, n) in CLIP { clips.extend_from_slice(bytes(e + o, n)) } }
                e = r64(e + 0xe8);
            }
            let mut held = Vec::new();
            for b in 0..r32(r64(v + 0x150) + 0x50) as u64 {
                let bone = r64(v + 0x140) + 0xa0 * b;
                if r8(bone + 0x96) & 1 == 0 { continue }
                held.extend_from_slice(&(b as u16).to_le_bytes());
                for row in 0..4 { held.extend_from_slice(bytes(bone + 0x10 + 0x10 * row, 12)) }
            }
            if self.seen.get(&id).is_some_and(|x| x.actor != actor) { self.seen.remove(&id); out.write_all(&[3])?; out.write_all(&id.to_le_bytes())? }
            let fresh = !self.seen.contains_key(&id);
            if fresh {
                let scope = r64(actor + 0x20);
                let unit = if scope != 0 { r64(scope + 0x258) } else { 0 };
                let record = r64(actor + 0x1f0);
                let link = if record != 0 { r64(record + 8) } else { 0 };
                out.write_all(&[2])?; out.write_all(&id.to_le_bytes())?; out.write_all(&(class as u32).to_le_bytes())?;
                out.write_all(&(if unit != 0 { r32(unit + 0x10) } else { 0 }).to_le_bytes())?;
                out.write_all(&model.to_le_bytes())?;
                text(out, if link != 0 { bytes(r64(link + 8), r32(link + 0x10).min(300) as usize) } else { b"" })?;
            }
            let x = self.seen.entry(id).or_insert(Seen { actor, model, data, textures: vec![], place: [0; 10], look: [u32::MAX; 21], still: 0, clips: vec![], held: vec![], cover: vec![] });
            (x.data, x.textures) = (data, textures);
            if x.model != model { out.write_all(&[4])?; out.write_all(&id.to_le_bytes())?; out.write_all(&model.to_le_bytes())?; x.model = model }
            if fresh || x.place != place { out.write_all(&[5])?; out.write_all(&id.to_le_bytes())?; for w in place { out.write_all(&w.to_le_bytes())? } x.place = place }
            if fresh || x.look != look { out.write_all(&[6])?; out.write_all(&id.to_le_bytes())?; for w in look { out.write_all(&w.to_le_bytes())? } x.look = look }
            if fresh || x.clips != clips || x.still != still {
                out.write_all(&[7])?; out.write_all(&id.to_le_bytes())?; out.write_all(&still.to_le_bytes())?; out.write_all(&[(clips.len() / CLIP_BYTES).min(255) as u8])?;
                out.write_all(&clips[..(clips.len() / CLIP_BYTES).min(255) * CLIP_BYTES])?;
                (x.clips, x.still) = (clips, still);
            }
            if x.held != held {
                out.write_all(&[8])?; out.write_all(&id.to_le_bytes())?; out.write_all(&((held.len() / HELD_BYTES) as u16).to_le_bytes())?; out.write_all(&held)?;
                x.held = held;
            }
        }
        // the materials that lie on others (0x1bdf5e0 hands these very lists to the model): glazes, then what stands for the
        // model's own ones. Told when all actors of this loop are known
        for (id, actor) in actors() {
            if !living.contains(&id) { continue }
            let held = r64(actor + 0x620);
            let mut cover = Vec::new();
            if held != 0 {
                let mut lies = |visual: u64, how: u8| {
                    let of = if visual == 0 { 0 } else { r64(visual + 0x138) };
                    if let Some((of, _)) = self.seen.iter().find(|(id, x)| x.actor == of && living.contains(id)) {
                        cover.extend_from_slice(&of.to_le_bytes());
                        cover.push(how);
                    }
                };
                for k in 0..r32(held + 0x160).min(3) as u64 { lies(r64(held + 0x168 + 8 * k), 255) }
                for k in 0..r32(held + 0x1c0).min(64) as u64 { lies(r64(r64(held + 0x1d0) + 8 * k), r32(r64(held + 0x1e8) + 4 * k).min(254) as u8) }
            }
            let x = self.seen.get_mut(&id).unwrap();
            if x.cover != cover {
                out.write_all(&[9])?; out.write_all(&id.to_le_bytes())?; out.write_all(&[(cover.len() / 5) as u8])?; out.write_all(&cover)?;
                x.cover = cover;
            }
        }
        self.seen.retain(|id, _| living.contains(id) || { out.write_all(&[3]).and_then(|_| out.write_all(&id.to_le_bytes())).expect("the picture of the match"); false });
        out.flush()
    }
}

#[test]
fn attached_visuals_respect_visibility() {
    assert!(!attached_effect(b"Anduin", b"storm_hero_anduin.m3", true, true));
    assert!(attached_effect(b"AnduinDivineStarReturn", b"", false, true));
    assert!(!attached_effect(b"AnduinDivineStarReturn", b"", false, false));
    assert!(attached_effect(b"", br"Assets\Effects\Glow.m3", true, false));
    assert!(attached_effect(b"BlobShadow", b"", true, false));
    assert!(!attached_effect(b"BlobShadow", b"", false, true));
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
