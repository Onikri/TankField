//! The recorded picture of a match (`show.rs`) on the scene: every actor the engine showed gets a model of its own, stands
//! where the engine put it and plays the clips the engine played, at the same moment of the same clock.
//!
//! A `Kit` is one such model on the graphics card: its draws, bones, emitters and ribbons. Kits are made on the loader's
//! thread, as many of a model as are ever shown at once, and handed from actor to actor while the match goes on.
//!
//! The materials of other actors that lie on an actor's model (a glaze, the skin of a see-through copy) are `CoverKit`s: they
//! play the clips of the actor they come from and are drawn on the parts of the model that they lie on.
//!
//! What is not shown yet: other materials for the emitters and the ribbons of a model, the lights of the models, clips of the
//! map's scenery.

use super::*;
use crate::{
    facing::{rotation_of, turned, Eye},
    show::{curve_value, first_say, first_value, mixed_value, Actor, Cover, Held, Mix, Place, Playing, Show, ShowFile, ShowModel},
    sim_host::SimHostPlayback,
};
use hots_import::{
    clips::{bone_moved, bone_rests, curve_collections, curve_targets, facing_bones, CurveCollection, FacingBone, PARTICLE_BURST_TARGET_BASE, RIBBON_ACTIVE_TARGET_BASE},
    covers::{covered_materials, takes_place, CoveredMaterial},
    engine_assets::{AnimationTrack, AssetStore},
};
use std::{ops::Range, rc::Rc};

/// The longest step (ms) emitters are moved on by: the engine's own is a sixtieth of a second at sixty pictures (`0x12e0b10`).
const STEP: i32 = 17;
/// The step when the past of an emitter is made up for after a jump in the match.
const STEP_BACK: i32 = 50;
/// More particles than this at once are not kept for one emitter.
const MOST_PARTICLES: u32 = 2048;
/// The engine lays no more than these over a material (`0x12e9720`).
const MOST_OVER: usize = 3;
/// Models of actors that appear so many loops after the first picture are loaded before it is shown.
const AHEAD: u32 = 32;

/// A curve target: its number in the collections and whether its values jump.
type Curved = (usize, bool);

struct BoneCurves {
    scale: Vec3,
    rotation: Quat,
    translation: Vec3,
    visible: bool,
    /// Clips move it: 0x200 of the flags the engine has for it.
    moved: bool,
    curves: [Option<Curved>; 4],
}

/// Everything that clips can move in a model.
struct ModelCurves {
    /// By the engine's numbers: those of the model, then those of its animation files.
    collections: Vec<CurveCollection>,
    named: HashMap<(u32, u8), Curved>,
    bones: Vec<BoneCurves>,
    /// The bones that turn to the camera.
    facing: Vec<FacingBone>,
}

impl ModelCurves {
    fn load(casc: &CascAssetStorage, document: &M3Document, files: &[ShowFile], skeleton: Option<&SkeletonAsset>) -> Result<Self, String> {
        let targets = curve_targets(document).map_err(|error| error.to_string())?;
        let mut collections = Vec::<CurveCollection>::new();
        for (index, file) in files.iter().enumerate() {
            let own = if index == 0 {
                curve_collections(document, &targets)
            } else {
                curve_collections(&open_document(casc, &file.path)?, &targets)
            }
            .map_err(|error| format!("{}: {error}", file.path))?;
            let (first, end) = (usize::from(file.first_collection), usize::from(file.end_collection));
            if own.len() != end - first {
                crate::write_runtime_log(&format!("[STAGE] {}: {} collections, the engine has {}", file.path, own.len(), end - first));
            }
            collections.resize_with(collections.len().max(end), CurveCollection::default);
            for (place, collection) in collections[first..end].iter_mut().zip(own) {
                *place = collection;
            }
        }
        let bone_count = skeleton.map_or(0, |skeleton| skeleton.bones.len());
        let mut named = HashMap::new();
        let mut of_bones = vec![[None; 4]; bone_count];
        for (number, target) in targets.iter().enumerate() {
            let curved = (number, target.stepped);
            let index = target.target.0 as usize;
            if index < bone_count && target.property != AnimatedProperty::Scalar {
                // The engine marks a bone as moved (0x200 of its flags) when any of the files has a curve for it; the mark in
                // the model itself is missing when its clips lie in files of their own.
                if collections.iter().any(|collection| collection.curve(number).is_some()) {
                    of_bones[index][target.property as usize] = Some(curved);
                }
            } else {
                named.entry((target.target.0, target.property as u8)).or_insert(curved);
            }
        }
        let rests = bone_rests(document).map_err(|error| error.to_string())?;
        let moved = bone_moved(document).map_err(|error| error.to_string())?;
        let bones = skeleton.map_or(Vec::new(), |skeleton| {
            let bones = skeleton.bones.iter().zip(rests).zip(moved).zip(of_bones);
            let bones = bones.map(|(((bone, (scale, rotation, translation)), moved), curves)| {
                let moved = moved || curves.iter().any(Option::is_some);
                BoneCurves { scale, rotation, translation, visible: bone.visible, moved, curves }
            });
            bones.collect()
        });
        let facing = facing_bones(document).map_err(|error| error.to_string())?;
        Ok(Self { collections, named, bones, facing })
    }

    fn value(&self, playing: &[Playing], target: u32, property: AnimatedProperty) -> Option<Vec4> {
        let &(number, stepped) = self.named.get(&(target, property as u8))?;
        first_value(&self.collections, playing, number, stepped).filter(|value| value.is_finite())
    }

    /// How a bone stands to the one it hangs on: scale, rotation and translation.
    fn local(&self, bone: usize, pose: &Pose) -> (Vec3, Quat, Vec3) {
        let playing = &pose.playing;
        let Some(rest) = self.bones.get(bone) else {
            return (Vec3::ONE, Quat::IDENTITY, Vec3::ZERO);
        };
        let mixed = |property: AnimatedProperty, rest_value: Vec4, mix| {
            let (number, stepped) = rest.curves[property as usize]?;
            mixed_value(&self.collections, playing, number, stepped, rest_value, mix).filter(|value| value.is_finite())
        };
        let visible = rest.curves[AnimatedProperty::Visibility as usize]
            .and_then(|(number, stepped)| first_value(&self.collections, playing, number, stepped))
            .map_or(rest.visible, |value| value.x > 0.5);
        let translation = mixed(AnimatedProperty::Translation, rest.translation.extend(0.0), Mix::Vector);
        let rotation = mixed(AnimatedProperty::Rotation, rest.rotation.into(), Mix::Rotation).map(Quat::from_vec4);
        let scale = mixed(AnimatedProperty::Scale, rest.scale.extend(0.0), Mix::Vector);
        (
            if visible { scale.map_or(rest.scale, Vec4::truncate) } else { Vec3::ZERO },
            // between two keys of a curve it has not its full length, and the engine leaves it so (`0x1261920`, `0x11c0bd0`)
            rotation.filter(|rotation| rotation.length_squared() > 0.000001).unwrap_or(rest.rotation),
            translation.map_or(rest.translation, Vec4::truncate),
        )
    }

    /// Where a bone stands in the model, in the model's own axes; `on`: where the one stands that it hangs on.
    fn stands(&self, on: Option<Mat4>, bone: usize, pose: &Pose) -> Mat4 {
        let hangs = on.unwrap_or(Mat4::IDENTITY);
        let held = pose.held(bone);
        // a held bone is told by its place in the model, not by the one it hangs on
        let (from, (scale, own, translation)) = match held {
            Some(held) => (Mat4::IDENTITY, (held.scale, held.rotation, held.position)),
            None => (hangs, self.local(bone, pose)),
        };
        let stands = from * Mat4::from_scale_rotation_translation(scale, own, translation);
        let Some((facing, (place, eye))) = self.facing.iter().find(|facing| facing.bone == bone).zip(pose.seen.as_ref()) else {
            return stands;
        };
        let clips = if self.bones.get(bone).is_some_and(|bone| bone.moved) { own } else { Quat::IDENTITY };
        match turned(facing, eye, *place * stands, clips, on.is_some()) {
            Some(world) => from * Mat4::from_scale_rotation_translation(scale, rotation_of(*place * from).inverse() * world, translation),
            None => stands,
        }
    }

    /// The same for one bone alone.
    fn bone(&self, skeleton: &SkeletonAsset, bone: usize, pose: &Pose) -> Mat4 {
        let hangs_on = |bone: &usize| skeleton.bones[*bone].parent.map(usize::from).filter(|on| on < bone);
        let line = std::iter::successors(Some(bone).filter(|&bone| bone < skeleton.bones.len()), hangs_on).collect::<Vec<_>>();
        line.into_iter().rev().fold(None, |on, bone| Some(self.stands(on, bone, pose))).unwrap_or(Mat4::IDENTITY)
    }
}

/// What moves a model at a moment.
#[derive(Default)]
struct Pose {
    playing: Vec<Playing>,
    /// Bones that are not left to the clips.
    held: Vec<Held>,
    /// Where the model stands and the camera that sees it, for the bones that turn to it.
    seen: Option<(Mat4, Eye)>,
}

impl Pose {
    fn held(&self, bone: usize) -> Option<Place> {
        self.held.iter().find(|held| usize::from(held.bone) == bone).map(|held| held.place)
    }
    fn of(actor: &Actor, game_loop: u32, part: f32, clock: i32, eye: Eye) -> Self {
        Self {
            playing: actor.clips(game_loop).map_or(Vec::new(), |clips| clips.at(clock)),
            held: actor.held_between(game_loop, part),
            seen: actor.place_between(game_loop, part).map(|place| (place.matrix(), eye)),
        }
    }
}

/// What a kit's model plays now.
pub(super) struct StageAnimation {
    curves: Arc<ModelCurves>,
    now: Mutex<(u64, Arc<Pose>)>,
}

impl StageAnimation {
    fn pose(&self) -> Arc<Pose> {
        self.now.lock().map_or_else(|error| error.into_inner().1.clone(), |now| now.1.clone())
    }
    /// Changes with what is played.
    pub(super) fn revision(&self) -> u64 {
        self.now.lock().map_or_else(|error| error.into_inner().0, |now| now.0)
    }
    fn play(&self, pose: Pose) {
        let mut revision = 0xcbf2_9ce4_8422_2325_u64;
        let mut add = |word: u64| revision = (revision ^ word).wrapping_mul(0x100_0000_01b3).rotate_left(23);
        for clip in &pose.playing {
            add(u64::from(clip.collection) << 32 | u64::from(clip.flags) << 16 | u64::from(clip.slot));
            add(u64::from(clip.time as u32) << 32 | u64::from(clip.weight.to_bits()));
        }
        for Held { bone, place } in &pose.held {
            add(u64::from(*bone));
            for value in place.position.to_array().into_iter().chain(place.rotation.to_array()).chain(place.scale.to_array()) {
                add(u64::from(value.to_bits()));
            }
        }
        if let Some((place, eye)) = pose.seen.as_ref().filter(|_| !self.curves.facing.is_empty()) {
            place.to_cols_array().map(f32::to_bits).into_iter().chain(eye.words()).for_each(|word| add(u64::from(word)));
        }
        *self.now.lock().unwrap_or_else(|error| error.into_inner()) = (revision, pose.into());
    }
    pub(super) fn palette(&self, skeleton: &SkeletonAsset) -> Vec<[[f32; 4]; 4]> {
        let pose = self.pose();
        let mut stands = Vec::<Mat4>::with_capacity(skeleton.bones.len());
        for (index, bone) in skeleton.bones.iter().enumerate() {
            // a bone comes after the one it hangs on
            let on = bone.parent.and_then(|parent| stands.get(usize::from(parent))).copied();
            stands.push(self.curves.stands(on, index, &pose));
        }
        skin_palette(skeleton, stands)
    }
    /// The value of anything but a bone, if a clip has a say in it.
    pub(super) fn value(&self, target: u32, property: AnimatedProperty) -> Option<Vec4> {
        self.curves.value(&self.pose().playing, target, property)
    }
}

/// An actor's place in the renderer's axes.
fn place_matrix(place: Place) -> Mat4 {
    let Place { position, rotation, scale } = place;
    Mat4::from_scale_rotation_translation(
        Vec3::new(scale.x, scale.z, scale.y),
        Quat::from_xyzw(rotation.x, rotation.z, -rotation.y, rotation.w),
        Vec3::new(position.x, position.z, -position.y),
    )
}

/// An actor of the show at any moment of the scene's clock.
struct Past<'a> {
    show: &'a Show,
    actor: &'a Actor,
    number: u32,
    model: u16,
    eye: Eye,
}

impl Past<'_> {
    /// The place and the clips at a moment, and what the clips went through since `from`; `None` while it is not shown.
    fn at(&self, from: i32, clock: i32) -> Option<(Mat4, Pose, Vec<crate::show::Passed>)> {
        let (game_loop, part) = self.show.moment(clock);
        if game_loop < self.actor.born || self.actor.gone <= game_loop || self.actor.model(game_loop) != Some(self.model) {
            return None;
        }
        if !self.actor.look(game_loop)?.shown {
            return None;
        }
        let place = place_matrix(self.actor.place_between(game_loop, part)?);
        let passed = self.actor.clips(game_loop).map_or(Vec::new(), |clips| clips.passed(from, clock).collect());
        Some((place, Pose::of(self.actor, game_loop, part, clock, self.eye), passed))
    }
    fn born(&self) -> i32 {
        self.show.clock(self.actor.born, 0.0)
    }
}

struct Particle {
    born: f32,
    seed: [f32; 4],
    /// Where the emitter stood then, for one whose particles stay in the world.
    from: Option<Mat4>,
}

/// An emitter's particles, let out as the engine does (`0x1222470`, `0x1225460`): what the rate makes in a step and the
/// events of the clips add up, and whole ones are born.
struct Emitter {
    draw: usize,
    bone: usize,
    source: u32,
    rate: f32,
    lifespan: [f32; 2],
    in_world: bool,
    ahead: bool,
    most: usize,
    extent: [f32; 4],
    actor: Option<u32>,
    clock: i32,
    due: f32,
    living: Vec<Particle>,
}

fn chance(words: [u32; 4]) -> [f32; 4] {
    let mut state = words.into_iter().fold(0x9e37_79b9_u32, |hash, word| (hash ^ word).wrapping_mul(0x85eb_ca6b).rotate_left(13));
    std::array::from_fn(|_| {
        state = state.wrapping_add(0x9e37_79b9);
        let mut value = state;
        value = (value ^ value >> 16).wrapping_mul(0x7feb_352d);
        value = (value ^ value >> 15).wrapping_mul(0x846c_a68b);
        (value ^ value >> 16) as f32 / u32::MAX as f32
    })
}

/// The steps from what was shown before to now; `None` when the match was not simply played on: then what is still seen of
/// the past, `back` ms of it, is made up for.
fn steps(before: Option<i32>, now: i32, back: i32, born: i32) -> (i32, i32) {
    match before.filter(|&before| before <= now && now - before <= back.max(250)) {
        Some(before) => (before, STEP),
        None => ((now - back).max(born) - 1, STEP_BACK),
    }
}

impl Emitter {
    fn longest(&self) -> f32 {
        self.lifespan[0].max(self.lifespan[1]).max(0.001)
    }

    fn advance(&mut self, past: &Past, curves: &ModelCurves, skeleton: Option<&SkeletonAsset>, now: i32) {
        let same = self.actor == Some(past.number);
        let back = (self.longest() * 1000.0) as i32 + 1;
        let born = past.born() - if self.ahead { back } else { 0 };
        let (from, step) = steps(same.then_some(self.clock), now, back, born);
        if !same || from != self.clock {
            (self.actor, self.clock, self.due) = (Some(past.number), from, 0.0);
            self.living.clear();
        }
        while self.clock < now {
            let next = (self.clock + step).min(now);
            self.step(past, curves, skeleton, next);
            self.clock = next;
        }
        let (lifespan, now) = (self.lifespan, now as f32);
        self.living.retain(|particle| now - particle.born <= 1000.0 * lifetime(lifespan, particle.seed));
    }

    fn step(&mut self, past: &Past, curves: &ModelCurves, skeleton: Option<&SkeletonAsset>, next: i32) {
        // an emitter that is worked ahead takes its first state for the time before
        let at = if self.ahead { next.max(past.born()) } else { next };
        let Some((place, pose, passed)) = past.at(if at == next { self.clock } else { at }, at) else {
            return;
        };
        let rate = curves.named.get(&(PARTICLE_EMISSION_RATE_TARGET_BASE + self.source, AnimatedProperty::Scalar as u8));
        let rate = rate.and_then(|&(number, stepped)| {
            // the clip that decides also gives its speed (`0x11dca80`)
            let (clip, curve) = first_say(&curves.collections, &pose.playing, number)?;
            Some(curve.map_or(self.rate, |curve| curve_value(curve, clip, stepped).x) * clip.rate)
        });
        let seconds = (next - self.clock) as f32 / 1000.0;
        self.due += rate.unwrap_or(self.rate).max(0.0) * seconds;
        if let Some(&(number, _)) = curves.named.get(&(PARTICLE_BURST_TARGET_BASE + self.source, AnimatedProperty::Scalar as u8)) {
            let curves = passed.iter().filter_map(|passed| Some((passed, curves.collections.get(passed.collection as usize)?.curve(number)?)));
            self.due += curves.map(|(passed, curve)| passed.sum(curve)).sum::<f32>();
        }
        let births = self.due.floor().max(0.0);
        self.due -= births;
        if births < 1.0 {
            return;
        }
        let (lifespan, at) = (self.lifespan, next as f32);
        self.living.retain(|particle| at - particle.born <= 1000.0 * lifetime(lifespan, particle.seed));
        let from = self.in_world.then(|| match skeleton {
            None => place,
            Some(skeleton) => {
                let bind = skeleton.inverse_bind.get(self.bone).copied().unwrap_or(Mat4::IDENTITY);
                place * renderer_bind_basis(curves.bone(skeleton, self.bone, &pose) * bind)
            }
        });
        for index in 0..births as u32 {
            if self.living.len() >= self.most {
                break;
            }
            self.living.push(Particle {
                born: self.clock as f32 + (index + 1) as f32 / births * (next - self.clock) as f32,
                seed: chance([past.actor.id, self.source, next as u32, index]),
                from,
            });
        }
    }

    fn instances(&self, place: Mat4, team: [f32; 4], opacity: f32, now: i32) -> Vec<ParticleInstance> {
        let particles = self.living.iter().map(|particle| ParticleInstance {
            model: particle.from.unwrap_or(place).to_cols_array_2d(),
            seed: particle.seed,
            team_color_use: team,
            // particle.wgsl: the age is given, the bone is already in the matrix, how much is seen of it
            runtime: [(now as f32 - particle.born).max(0.0) / 1000.0, 2.0, if self.in_world { 1.0 } else { 0.0 }, opacity],
        });
        particles.collect()
    }
}

/// As `particle.wgsl` has it.
fn lifetime(lifespan: [f32; 2], seed: [f32; 4]) -> f32 {
    (lifespan[0] + (lifespan[1] - lifespan[0]) * seed[2]).max(0.001)
}

struct Point {
    clock: i32,
    position: Vec3,
    /// Whether the ribbon goes on from the point before.
    goes_on: bool,
}

/// The way a ribbon's bone went while the ribbon was drawn out.
struct Trail {
    draw: usize,
    bone: usize,
    source: u32,
    active: bool,
    actor: Option<u32>,
    clock: i32,
    points: VecDeque<Point>,
}

impl Trail {
    fn advance(&mut self, past: &Past, curves: &ModelCurves, skeleton: &SkeletonAsset, lifespan: f32, now: i32) {
        let same = self.actor == Some(past.number);
        let back = (lifespan * 1000.0) as i32 + 1;
        let (from, step) = steps(same.then_some(self.clock), now, back, past.born());
        if !same || from != self.clock {
            (self.actor, self.clock) = (Some(past.number), from);
            self.points.clear();
        }
        let mut goes_on = self.points.back().is_some_and(|point| point.clock == self.clock);
        while self.clock < now {
            self.clock = (self.clock + step).min(now);
            let shown = past.at(self.clock, self.clock).filter(|(_, pose, _)| {
                let active = curves.value(&pose.playing, RIBBON_ACTIVE_TARGET_BASE + self.source, AnimatedProperty::Visibility);
                active.map_or(self.active, |active| active.x > 0.5)
            });
            if let Some((place, pose, _)) = &shown {
                let bone = curves.bone(skeleton, self.bone, pose).w_axis;
                let position = place.transform_point3(Vec3::new(bone.x, bone.z, -bone.y));
                self.points.push_back(Point { clock: self.clock, position, goes_on });
            }
            goes_on = shown.is_some();
        }
        while self.points.get(1).is_some_and(|point| now - point.clock > back) {
            self.points.pop_front();
        }
    }

    fn vertices(&self, ribbon: &GpuRibbonDraw, now: i32) -> Vec<RibbonVertex> {
        let point = |clock: f32| {
            let next = self.points.partition_point(|point| (point.clock as f32) < clock);
            let to = self.points.get(next)?;
            let Some(from) = next.checked_sub(1).map(|before| &self.points[before]).filter(|_| to.goes_on) else {
                return (to.clock as f32 == clock).then_some((to.position, next));
            };
            Some((from.position.lerp(to.position, (clock - from.clock as f32) / (to.clock - from.clock) as f32), next))
        };
        let phases = (0..ribbon.divisions).map(|index| index as f32 / (ribbon.divisions - 1) as f32);
        let points = phases.map(|phase| (phase, point(now as f32 - phase * ribbon.lifespan * 1000.0))).collect::<Vec<_>>();
        let mut vertices = Vec::new();
        for pair in points.windows(2) {
            let [(phase0, Some((point0, after))), (phase1, Some((point1, before)))] = pair else {
                continue;
            };
            if (*before + 1..=*after).all(|index| self.points[index].goes_on) {
                vertices.extend_from_slice(&ribbon_quad(ribbon, [*point0, *point1], [*phase0, *phase1]));
            }
        }
        vertices
    }
}

struct Kit {
    model: u16,
    animation: usize,
    draws: Range<usize>,
    /// The bounds of the whole model at rest.
    bounds: [f32; 4],
    emitters: Vec<Emitter>,
    trails: Vec<Trail>,
    actor: Option<u32>,
    materials: Arc<[CoveredMaterial]>,
    dress: Dress,
}

/// What lies on a kit's model now.
#[derive(Default)]
struct Dress {
    /// The cover kits and how they lie, as `Cover::how`.
    covers: Vec<(usize, u8)>,
    /// The draws made for them.
    draws: Vec<usize>,
    /// The kit's own draws that others stand for.
    hidden: Vec<usize>,
}

/// The materials of a model whose actor lies on others.
struct CoverKit {
    model: u16,
    animation: usize,
    materials: Arc<[CoveredMaterial]>,
    /// By the slot; `None` for what the renderer has no pass for.
    surfaces: Vec<Option<Surface>>,
    actor: Option<u32>,
}

/// The recorded match on a scene.
pub(super) struct Stage {
    replay: Arc<SimHostPlayback>,
    show: Arc<Mutex<Show>>,
    kits: Vec<Kit>,
    /// Kits without an actor, by their model.
    free: HashMap<u16, Vec<usize>>,
    at: HashMap<u32, usize>,
    covers: Vec<CoverKit>,
    free_covers: HashMap<u16, Vec<usize>>,
    cover_at: HashMap<u32, usize>,
    /// Draws of the scene that were made for covers and are not needed now.
    spare: Vec<usize>,
    /// Changes with the picture.
    pub(super) revision: u64,
    pub(super) changed: bool,
}

/// A model of an actor before it is on the scene.
struct KitParts {
    model: u16,
    animation: GpuAnimation,
    draws: Vec<GpuDraw>,
    emitters: Vec<(GpuParticleDraw, Emitter)>,
    trails: Vec<(GpuRibbonDraw, Trail)>,
    materials: Arc<[CoveredMaterial]>,
}

/// A cover before it is on the scene.
struct CoverParts {
    model: u16,
    animation: GpuAnimation,
    materials: Arc<[CoveredMaterial]>,
    surfaces: Vec<Option<Surface>>,
}

impl Kit {
    /// Lays covers on the model as the engine does (`0x12e98f0`, `0x12e9720`): the last material with a fitting name stands for
    /// the model's own one, and the first one of every glaze is drawn over each part whose material allows it.
    fn put_on(&mut self, actors: &mut Vec<GpuDraw>, spare: &mut Vec<usize>, kits: &[CoverKit], covers: Vec<(usize, u8)>) {
        self.dress.draws.iter().for_each(|&draw| actors[draw].visible_after = f32::INFINITY);
        spare.append(&mut self.dress.draws);
        self.dress.hidden.clear();
        self.dress.covers = covers;
        let covers = &self.dress.covers;
        let mut next = self.draws.start;
        while next < self.draws.end && !covers.is_empty() {
            // the passes of one material lie one after another
            let (first, authored) = (next, actors[next].authored);
            next = (first..self.draws.end).find(|&draw| actors[draw].authored != authored).unwrap_or(self.draws.end);
            let Some(own) = self.materials.get(usize::from(authored.1)).filter(|_| !actors[first].is_projection) else {
                continue;
            };
            let others = covers.iter().flat_map(|&(kit, how)| {
                let slots = kits[kit].materials.iter().enumerate();
                slots.filter(move |(_, other)| takes_place(how, &other.name, &own.name)).map(move |(slot, _)| (kit, slot))
            });
            let other = others.last();
            if other.is_some() {
                self.dress.hidden.extend(first..next);
            }
            let over = covers.iter().filter(|(_, how)| own.takes_covers && *how == Cover::OVER).take(MOST_OVER).map(|&(kit, _)| (kit, 0));
            let mut cover = 0;
            for ((kit, slot), over) in other.into_iter().map(|other| (other, false)).chain(over.map(|over| (over, true))) {
                let kit = &kits[kit];
                for &pass in kit.materials.get(slot).map_or(&[][..], |material| &material.passes) {
                    let Some(Some(surface)) = kit.surfaces.get(usize::from(pass)) else {
                        continue;
                    };
                    cover += 1;
                    let draw = covered(&actors[first], surface, pass, kit.animation, cover, over);
                    let place = spare.pop().unwrap_or(actors.len());
                    if place == actors.len() {
                        actors.push(draw);
                    } else {
                        actors[place] = draw;
                    }
                    self.dress.draws.push(place);
                }
            }
        }
    }
}

/// A part of a model drawn with a material of a cover: the bones, the place and the colours stay the model's own.
fn covered(part: &GpuDraw, surface: &Surface, slot: u16, layers_animation: usize, cover: u16, over: bool) -> GpuDraw {
    GpuDraw {
        vertices: part.vertices.clone(),
        indices: part.indices.clone(),
        index_count: part.index_count,
        material: surface.material.clone(),
        material_uniform: surface.material_uniform.clone(),
        material_base: surface.material_base,
        material_slot: slot,
        material_animated: surface.material_animated,
        _textures: surface.textures.clone(),
        instances: part.instances.clone(),
        instance_count: part.instance_count,
        projection_receiver: part.projection_receiver,
        casts_shadow: surface.casts_shadow && !over,
        blend_mode: surface.blend_mode,
        two_sided: surface.two_sided,
        force_depth_write: surface.force_depth_write,
        is_projection: false,
        animation_index: part.animation_index,
        layers_animation,
        authored: part.authored,
        cover,
        visible_after: f32::INFINITY,
        visible_until: part.visible_until,
        bounds: part.bounds,
        lod_radius: part.lod_radius,
        light_offset: part.light_offset,
        light_count: part.light_count,
        dynamic_instances: None,
        dxbc: surface.dxbc.clone(),
    }
}

/// The loop and the part of it that the recorded picture has for the playback's position: the picture of a loop is the one
/// that the engine draws when the loop begins, with the units where the loop before left them.
fn picture(show: &Show, position: f64) -> Option<(u32, f32)> {
    let last = show.last_loop()?;
    let game_loop = position.floor() as u32 + 1;
    Some(if game_loop > last {
        (last, 1.0)
    } else if game_loop < show.first_loop() {
        (show.first_loop(), 0.0)
    } else {
        (game_loop, position.fract() as f32)
    })
}

impl SceneResources {
    fn add_kit(&mut self, parts: KitParts) {
        let Some(stage) = &mut self.stage else {
            return;
        };
        let animation = self.animations.len();
        self.animations.push(Arc::new(parts.animation));
        let first = self.actors.len();
        let mut bounds = parts.draws.first().map_or([0.0, 0.0, 0.0, 1.0], |draw| draw.bounds);
        for mut draw in parts.draws {
            bounds[3] = bounds[3].max(draw.bounds[3]);
            (draw.animation_index, draw.visible_after, draw.lod_radius) = (animation, f32::INFINITY, f32::INFINITY);
            draw.layers_animation = animation;
            draw.dynamic_instances = None;
            self.actors.push(draw);
        }
        let emitters = parts.emitters.into_iter().map(|(mut draw, mut emitter)| {
            (draw.animation_index, draw.visible_after, draw.instance_count) = (animation, f32::INFINITY, 0);
            draw.dynamic_instances = None;
            emitter.draw = self.particles.len();
            self.particles.push(draw);
            emitter
        });
        let emitters = emitters.collect();
        let trails = parts.trails.into_iter().map(|(mut draw, mut trail)| {
            (draw.visible_after, draw.vertex_count, draw.transforms) = (f32::INFINITY, 0, Arc::new([]));
            draw.animation_index = animation;
            trail.draw = self.ribbons.len();
            self.ribbons.push(draw);
            trail
        });
        let trails = trails.collect();
        stage.free.entry(parts.model).or_default().push(stage.kits.len());
        stage.kits.push(Kit {
            model: parts.model,
            animation,
            draws: first..self.actors.len(),
            bounds,
            emitters,
            trails,
            actor: None,
            materials: parts.materials,
            dress: Dress::default(),
        });
        stage.revision = 0;
    }

    fn add_cover(&mut self, parts: CoverParts) {
        let Some(stage) = &mut self.stage else {
            return;
        };
        let CoverParts { model, animation, materials, surfaces } = parts;
        stage.free_covers.entry(model).or_default().push(stage.covers.len());
        stage.covers.push(CoverKit { model, animation: self.animations.len(), materials, surfaces, actor: None });
        self.animations.push(Arc::new(animation));
        stage.revision = 0;
    }

    /// Puts the picture of the playback's moment on the scene.
    pub(super) fn show_stage(&mut self, queue: &wgpu::Queue, effects: bool, eye: Eye) {
        let Some(stage) = &mut self.stage else {
            return;
        };
        let show = stage.show.lock().unwrap_or_else(|error| error.into_inner());
        let Some((game_loop, part)) = picture(&show, stage.replay.position()) else {
            return;
        };
        let clock = show.clock(game_loop, part);
        let revision = u64::from(game_loop) << 32 | u64::from(clock as u32) << 1;
        // the camera turns bones, also while the match stands still
        let revision = eye.words().fold(revision, |revision, word| (revision ^ u64::from(word)).wrapping_mul(0x100_0000_01b3).rotate_left(23)) | 1;
        stage.changed = stage.revision != revision;
        if !stage.changed {
            return;
        }
        stage.revision = revision;

        let shown = |number: u32| {
            let actor = show.actors.get(number as usize)?;
            let look = actor.look(game_loop).filter(|look| look.shown && actor.born <= game_loop && game_loop < actor.gone)?;
            Some((actor.model(game_loop)?, look))
        };
        for (index, kit) in stage.kits.iter_mut().enumerate() {
            let Some(number) = kit.actor.filter(|&number| shown(number).is_none_or(|(model, _)| model != kit.model)) else {
                continue;
            };
            kit.actor = None;
            stage.at.remove(&number);
            stage.free.entry(kit.model).or_default().push(index);
            self.actors[kit.draws.clone()].iter_mut().for_each(|draw| draw.visible_after = f32::INFINITY);
            if !kit.dress.covers.is_empty() {
                kit.put_on(&mut self.actors, &mut stage.spare, &stage.covers, Vec::new());
            }
            for emitter in &kit.emitters {
                self.particles[emitter.draw].visible_after = f32::INFINITY;
            }
            for trail in &kit.trails {
                self.ribbons[trail.draw].visible_after = f32::INFINITY;
            }
        }
        // What lies on the shown ones plays its own clips; what no longer does is free for others.
        let worn = show.living(game_loop).filter(|&(number, _)| shown(number).is_some()).flat_map(|(_, actor)| actor.covers(game_loop));
        let worn = worn.filter_map(|cover| Some((cover.actor, show.actors[cover.actor as usize].model(game_loop)?))).collect::<HashMap<_, _>>();
        for (index, kit) in stage.covers.iter_mut().enumerate() {
            if let Some(number) = kit.actor.filter(|number| worn.get(number) != Some(&kit.model)) {
                kit.actor = None;
                stage.cover_at.remove(&number);
                stage.free_covers.entry(kit.model).or_default().push(index);
            }
        }
        for (&number, model) in &worn {
            if !stage.cover_at.contains_key(&number) {
                let Some(index) = stage.free_covers.get_mut(model).and_then(Vec::pop) else {
                    continue; // still being made
                };
                stage.cover_at.insert(number, index);
                stage.covers[index].actor = Some(number);
            }
            if let Some(playing) = &self.animations[stage.covers[stage.cover_at[&number]].animation].stage {
                playing.play(Pose::of(&show.actors[number as usize], game_loop, part, clock, eye));
            }
        }
        for (number, _) in show.living(game_loop) {
            let Some((model, look)) = shown(number) else {
                continue;
            };
            let kit = match stage.at.get(&number) {
                Some(&kit) => kit,
                None => {
                    let Some(kit) = stage.free.get_mut(&model).and_then(Vec::pop) else {
                        continue; // still being made
                    };
                    stage.at.insert(number, kit);
                    kit
                }
            };
            let kit = &mut stage.kits[kit];
            kit.actor = Some(number);
            let actor = &show.actors[number as usize];
            let Some(place) = actor.place_between(game_loop, part) else {
                continue;
            };
            let model_matrix = place_matrix(place);
            let animation = &self.animations[kit.animation];
            let Some(playing) = &animation.stage else {
                continue;
            };
            playing.play(Pose::of(actor, game_loop, part, clock, eye));
            // as it is: the game hands p_cDiffuseTeamColor to its shaders without turning it into linear light (0x128e18e; the
            // constants of its frames say 0.698 0 0 and 0.1412 0.3608 1)
            let [red, green, blue, _] = look.team_colors[0];
            let team = [red, green, blue, 1.0];
            let opacity = look.opacity.clamp(0.0, 1.0);
            let size = place.scale.abs().max_element();
            let around = |bounds: [f32; 4], more: f32| {
                let center = model_matrix.transform_point3(Vec3::new(bounds[0], bounds[1], bounds[2]));
                center.extend(bounds[3] * size * more + 2.0).to_array()
            };
            let covers = actor.covers(game_loop).iter().filter_map(|cover| Some((*stage.cover_at.get(&cover.actor)?, cover.how)));
            let covers = covers.collect::<Vec<_>>();
            if covers != kit.dress.covers {
                kit.put_on(&mut self.actors, &mut stage.spare, &stage.covers, covers);
            }
            if let Some(draw) = self.actors[kit.draws.clone()].first() {
                let [r, g, b] = look.tint;
                let instance = GpuInstance { model: model_matrix.to_cols_array_2d(), team_color_use: team, tint_color: [r, g, b, opacity] };
                queue.write_buffer(&draw.instances, 0, bytemuck::bytes_of(&instance));
            }
            // clips move a model out of its rest: twice its size around it holds all it does
            let bounds = around(kit.bounds, 2.0);
            for draw in kit.draws.clone().chain(kit.dress.draws.iter().copied()) {
                let draw = &mut self.actors[draw];
                (draw.visible_after, draw.bounds) = (f32::NEG_INFINITY, bounds);
            }
            for &draw in &kit.dress.hidden {
                self.actors[draw].visible_after = f32::INFINITY;
            }
            if !effects {
                continue;
            }
            let past = Past { show: &show, actor, number, model, eye };
            let skeleton = animation.skeleton.as_deref();
            for emitter in &mut kit.emitters {
                emitter.advance(&past, &playing.curves, skeleton, clock);
                let draw = &mut self.particles[emitter.draw];
                let instances = emitter.instances(model_matrix, team, opacity, clock);
                queue.write_buffer(&draw.instances, 0, bytemuck::cast_slice(&instances));
                draw.instance_count = instances.len() as u32;
                (draw.visible_after, draw.bounds) = (f32::NEG_INFINITY, around(emitter.extent, 3.0));
            }
            for trail in &mut kit.trails {
                let (Some(skeleton), draw) = (skeleton, &mut self.ribbons[trail.draw]) else {
                    continue;
                };
                (draw.team_color_use, draw.opacity) = (team, opacity);
                trail.advance(&past, &playing.curves, skeleton, draw.lifespan, clock);
                let vertices = trail.vertices(draw, clock);
                queue.write_buffer(&draw.vertices, 0, bytemuck::cast_slice(&vertices));
                draw.vertex_count = vertices.len() as u32;
                let points = trail.points.iter().map(|point| point.position);
                let (low, high) = points.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), point| (low.min(point), high.max(point)));
                draw.visible_after = if vertices.is_empty() { f32::INFINITY } else { f32::NEG_INFINITY };
                draw.bounds = ((low + high) * 0.5).extend((high - low).length() * 0.5 + 2.0).to_array();
            }
        }
    }
}

fn open_document(casc: &CascAssetStorage, path: &str) -> Result<M3Document, String> {
    let blob = casc.open_virtual(path).map_err(|error| format!("{path}: {error}"))?;
    M3Document::parse(blob).map_err(|error| format!("{path}: {error}"))
}

/// Puts other textures in place of the model's own: the engine goes over all its materials and tells the textures by their
/// paths alone (`0x123a470`, `0x123a750`).
fn replace_textures(imported: &mut ImportedModel, textures: &[(String, String)]) {
    if textures.is_empty() {
        return;
    }
    let mut materials = AssetStore::default();
    let handles = imported.asset.materials.iter().filter_map(|handle| imported.materials.get(handle));
    for material in handles {
        let mut material = MaterialAsset::clone(&material);
        let layers = material.layers.iter().cloned().map(|mut layer| {
            if let Some((_, other)) = textures.iter().find(|(own, _)| **own == *layer.logical_path) {
                layer.logical_path = other.as_str().into();
            }
            layer
        });
        material.layers = layers.collect();
        materials.insert(material);
    }
    imported.materials = materials;
}

/// A model read once for all its kits.
struct StageModel {
    path: String,
    imported: ImportedModel,
    curves: Arc<ModelCurves>,
    materials: Arc<[CoveredMaterial]>,
    /// The most particles an emitter can have at once, by its number in the model.
    particles: HashMap<u32, u32>,
}

impl StageModel {
    /// `None` for a model that has nothing to be seen: what others hang on or a click finds. A cover needs only its materials.
    fn load(casc: &CascAssetStorage, model: &ShowModel, cover: bool) -> Result<Option<Self>, String> {
        let files = &model.files;
        let path = files.first().ok_or("a model without a file")?.path.clone();
        let document = open_document(casc, &path)?;
        if !cover && !document.sections().iter().any(|section| matches!(&section.tag, b"REGN" | b"PAR_" | b"RIB_" | b"PROJ")) {
            return Ok(None);
        }
        let mut imported = ModelImporter::import(&document).map_err(|error| format!("{path}: {error}"))?;
        replace_textures(&mut imported, &model.textures);
        let skeleton = imported.asset.skeleton.as_ref().and_then(|handle| imported.skeletons.get(handle));
        let curves = ModelCurves::load(casc, &document, files, skeleton.as_deref())?;
        // The uploads look into the clips only for what they move at all and for how much there is of it at most.
        let tracks = curves.named.iter().filter_map(|(&(target, property), &(number, _))| {
            let property = [AnimatedProperty::Translation, AnimatedProperty::Scalar].into_iter().find(|&one| one as u8 == property)?;
            let values = curves.collections.iter().filter_map(|collection| collection.curve(number)).flat_map(|curve| curve.values.iter().copied());
            let values = values.collect::<Vec<_>>();
            let times = (0..values.len()).map(|index| index as f32).collect::<Vec<_>>();
            (!values.is_empty()).then(|| AnimationTrack { target: AnimationTargetId(target), property, times: times.into(), values: values.into() })
        });
        let all = AnimationClip { name: "all".into(), duration_seconds: 0.0, tracks: tracks.collect::<Vec<_>>().into() };
        imported.asset.animations = [imported.animations.insert(all)].into_iter().collect();
        let mut particles = HashMap::new();
        for effect in imported.asset.effects.iter().filter_map(|handle| imported.effects.get(handle)) {
            let EffectAsset::Particle(emitter) = effect.as_ref() else {
                continue;
            };
            let source = u32::from(emitter.source_index);
            let life = emitter.lifespan[0].max(emitter.lifespan[1]).max(0.001);
            let peak = imported_scalar_track_peak(&imported, PARTICLE_EMISSION_RATE_TARGET_BASE + source);
            let steady = (peak.unwrap_or(0.0).max(emitter.emission_rate) * life).ceil();
            let bursts = curves.named.get(&(PARTICLE_BURST_TARGET_BASE + source, AnimatedProperty::Scalar as u8)).map_or(0.0, |&(number, _)| {
                let of_collections = curves.collections.iter().filter_map(|collection| collection.curve(number));
                let of_collections = of_collections.map(|curve| {
                    let once = curve.values.iter().map(|value| value.x.max(0.0)).sum::<f32>();
                    once * (1.0 + (life * 1000.0 / curve.end.max(1) as f32).ceil())
                });
                of_collections.sum::<f32>()
            });
            let most = ((steady + bursts).min(MOST_PARTICLES as f32) as u32).min(emitter.max_particles);
            if most > 0 {
                particles.insert(source, most);
            }
        }
        let materials = covered_materials(&document).map_err(|error| format!("{path}: {error}"))?.into();
        Ok(Some(Self { path, imported, curves: Arc::new(curves), materials, particles }))
    }
}

/// What the materials, the bones and the emitters of a kit are bound to.
#[derive(Clone)]
pub(super) struct KitLayouts {
    pub(super) material: wgpu::BindGroupLayout,
    pub(super) skin: wgpu::BindGroupLayout,
    pub(super) particle: wgpu::BindGroupLayout,
}

/// Makes the kits of a scene on the loader's thread.
pub(super) struct StageMaker {
    replay: Arc<SimHostPlayback>,
    show: Arc<Mutex<Show>>,
    render_state: egui_wgpu::RenderState,
    layouts: KitLayouts,
    models: HashMap<u16, Option<Rc<StageModel>>>,
    made: HashMap<u16, u32>,
    made_covers: HashMap<u16, u32>,
    /// What to make next, the last first: the loop it is needed at, the model and whether it lies on others.
    wanted: Vec<(u32, u16, bool)>,
    wanted_at: Option<Instant>,
    samplers: [wgpu::Sampler; 4],
    particle_sampler: wgpu::Sampler,
    identity: GpuAnimation,
}

impl StageMaker {
    pub(super) fn new(replay: &Arc<SimHostPlayback>, render_state: &egui_wgpu::RenderState) -> Option<Self> {
        let show = replay.show.clone()?;
        let device = &render_state.device;
        let (repeat, clamp) = (wgpu::AddressMode::Repeat, wgpu::AddressMode::ClampToEdge);
        let sampler = |u, v, w| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Stage sampler"),
                address_mode_u: u,
                address_mode_v: v,
                address_mode_w: w,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        let stage = Stage {
            replay: replay.clone(),
            show: show.clone(),
            kits: Vec::new(),
            free: HashMap::new(),
            at: HashMap::new(),
            covers: Vec::new(),
            free_covers: HashMap::new(),
            cover_at: HashMap::new(),
            spare: Vec::new(),
            revision: 0,
            changed: false,
        };
        let layouts = {
            let mut renderer = render_state.renderer.write();
            let scene = renderer.callback_resources.get_mut::<SceneResources>()?;
            scene.stage = Some(stage);
            scene.kit_layouts.clone()
        };
        Some(Self {
            replay: replay.clone(),
            show,
            render_state: render_state.clone(),
            models: HashMap::new(),
            made: HashMap::new(),
            made_covers: HashMap::new(),
            wanted: Vec::new(),
            wanted_at: None,
            samplers: [sampler(repeat, repeat, clamp), sampler(repeat, clamp, clamp), sampler(clamp, repeat, clamp), sampler(clamp, clamp, clamp)],
            particle_sampler: sampler(repeat, repeat, repeat),
            identity: identity_gpu_animation(device, &layouts.skin),
            layouts,
        })
    }

    /// Takes in all of the picture that is there.
    pub(super) fn read(replay: &SimHostPlayback) {
        while Self::read_part(replay) {}
    }
    fn read_part(replay: &SimHostPlayback) -> bool {
        let Some(show) = &replay.show else {
            return false;
        };
        match show.lock().unwrap_or_else(|error| error.into_inner()).refresh() {
            Ok(more) => more,
            Err(error) => {
                crate::write_runtime_log(&format!("[STAGE] {}: {error}", replay.path));
                false
            }
        }
    }

    /// Makes what the first pictures need.
    pub(super) fn begin(&mut self, casc: &CascAssetStorage, textures: &mut TextureViewCache) {
        let started = Instant::now();
        self.want();
        let until = self.replay.position() as u32 + AHEAD;
        while self.wanted.last().is_some_and(|&(when, ..)| when <= until) {
            self.make(casc, textures);
        }
        let (kits, covers) = (self.made.values().sum::<u32>(), self.made_covers.len());
        crate::write_runtime_log(&format!("[STAGE] kits={kits} covers={covers} models={} {} ms", self.models.len(), started.elapsed().as_millis()));
    }

    /// Takes in a part of the picture and makes one kit; `false` when there was nothing to do.
    pub(super) fn work(&mut self, casc: &CascAssetStorage, textures: &mut TextureViewCache) -> bool {
        let more = Self::read_part(&self.replay);
        if self.wanted_at.is_none_or(|at| at.elapsed() > Duration::from_millis(500)) {
            self.want();
        }
        self.make(casc, textures) || more
    }

    fn want(&mut self) {
        let show = self.show.lock().unwrap_or_else(|error| error.into_inner());
        let now = self.replay.position() as u32 + 1;
        let (uses, cover_uses) = (show.uses(now), show.cover_uses(now));
        self.wanted.clear();
        for model in 0..show.models.len() as u16 {
            for _ in self.made_covers.get(&model).copied().unwrap_or(0)..show.most_worn(model) {
                self.wanted.push((cover_uses.get(&model).copied().unwrap_or(u32::MAX), model, true));
            }
            if matches!(self.models.get(&model), Some(None)) {
                continue;
            }
            let made = self.made.get(&model).copied().unwrap_or(0);
            // what only the past needs comes last
            let when = uses.get(&model).copied().unwrap_or(u32::MAX);
            for _ in made..show.most_shown(model) {
                self.wanted.push((when, model, false));
            }
        }
        self.wanted.sort_unstable_by(|one, other| other.cmp(one));
        self.wanted_at = Some(Instant::now());
    }

    fn make(&mut self, casc: &CascAssetStorage, textures: &mut TextureViewCache) -> bool {
        let Some((_, number, cover)) = self.wanted.pop() else {
            return false;
        };
        if self.models.get(&number).is_none_or(|model| cover && model.is_none()) {
            let model = self.show.lock().unwrap_or_else(|error| error.into_inner()).models[usize::from(number)].clone();
            let model = match StageModel::load(casc, &model, cover) {
                Ok(model) => model.map(Rc::new),
                Err(error) => {
                    crate::write_runtime_log(&format!("[STAGE] {error}"));
                    None
                }
            };
            self.models.insert(number, model);
        }
        let Some(model) = self.models[&number].clone() else {
            self.wanted.retain(|&(_, wanted, over)| (wanted, over) != (number, cover));
            if cover {
                self.made_covers.insert(number, u32::MAX); // it cannot be read, and will not be
            }
            return true;
        };
        if cover {
            let parts = self.cover(number, &model, casc, textures);
            *self.made_covers.entry(number).or_default() += 1;
            if let Some(scene) = self.render_state.renderer.write().callback_resources.get_mut::<SceneResources>() {
                scene.add_cover(parts);
            }
            return true;
        }
        let parts = self.parts(number, &model, casc, textures);
        *self.made.entry(number).or_default() += 1;
        if let Some(scene) = self.render_state.renderer.write().callback_resources.get_mut::<SceneResources>() {
            scene.add_kit(parts);
        }
        true
    }

    /// What moves a model of the recorded match.
    fn animation(&self, model: &StageModel) -> GpuAnimation {
        let mut animation = upload_gpu_animation(&self.render_state.device, &self.layouts.skin, &model.path, &model.imported, 0.0, false);
        animation.palette_dynamic = true;
        animation.stage = Some(StageAnimation { curves: model.curves.clone(), now: Mutex::new((0, Arc::default())) });
        animation
    }

    fn cover(&self, number: u16, model: &StageModel, casc: &CascAssetStorage, textures: &mut TextureViewCache) -> CoverParts {
        let (device, queue, imported) = (&self.render_state.device, &self.render_state.queue, &model.imported);
        let samplers = [&self.samplers[0], &self.samplers[1], &self.samplers[2], &self.samplers[3]];
        let surfaces = imported.asset.materials.iter().enumerate().map(|(slot, handle)| {
            let material = imported.materials.get(handle).filter(|material| has_colour(material) && generic_family(material) == Some(true))?;
            let made = upload_surface(
                device, queue, casc, &self.layouts.material, &samplers, textures, imported, &model.path, slot as u16, &material, None,
                SurfaceUse::default(),
            );
            made.map_err(|error| crate::write_runtime_log(&format!("[STAGE] {}: {error}", model.path))).ok()
        });
        CoverParts { model: number, surfaces: surfaces.collect(), animation: self.animation(model), materials: model.materials.clone() }
    }

    fn parts(&self, number: u16, model: &StageModel, casc: &CascAssetStorage, textures: &mut TextureViewCache) -> KitParts {
        let (device, queue) = (&self.render_state.device, &self.render_state.queue);
        let imported = &model.imported;
        let placement = ScenePlacement {
            transform: Mat4::IDENTITY,
            projection_receiver: false,
            guide_geometry: None,
            team_color_use: [1.0, 1.0, 1.0, 0.0],
            tint_color: [1.0; 4],
            visible_after: 0.0,
            animation_blend_time: 0.0,
            gameplay_unit_id: 0,
            animation_group: 0,
            gameplay_origin: [0.0; 2],
            gameplay_origin_height: 0.0,
            gameplay_origin_rotation: Quat::IDENTITY,
            // projections and buffers that are written anew every picture
            gameplay_visual: GAMEPLAY_VISUAL_ACTOR_EVENT,
            gameplay_visual_slot: 0,
            gameplay_radius: 1.0,
            gameplay_scale_link: 0,
            gameplay_base_scale: 1.0,
            gameplay_shrub_id: 0,
        };
        let animation = self.animation(model);
        let mut draws = Vec::new();
        let samplers = [&self.samplers[0], &self.samplers[1], &self.samplers[2], &self.samplers[3]];
        if !imported.asset.meshes.is_empty() {
            let made = upload_model(
                device, queue, casc, &self.layouts.material, &samplers, textures, imported, &[placement], None, &model.path, 1, 0.0,
                f32::INFINITY, &mut draws,
            );
            if let Err(error) = made {
                crate::write_runtime_log(&format!("[STAGE] {}: {error}", model.path));
            }
        }
        let mut particles = Vec::new();
        upload_model_particles(
            device, queue, casc, &self.layouts.particle, &self.particle_sampler, textures, &model.path, imported, &[Mat4::IDENTITY],
            &[placement.team_color_use], &[0], &[placement], 1, 0.0, f32::INFINITY, Some(&model.particles), &mut particles,
            &mut ParticleUploadStats::default(),
        );
        let mut ribbons = Vec::new();
        upload_model_ribbons(
            device, queue, casc, &self.layouts.particle, &self.particle_sampler, textures, imported, &[Mat4::IDENTITY], 1, &self.identity, 0.0,
            f32::INFINITY, &mut ribbons,
        );
        let effects = imported.asset.effects.iter().filter_map(|handle| imported.effects.get(handle)).collect::<Vec<_>>();
        let last_bone = model.curves.bones.len().saturating_sub(1);
        let emitters = particles.into_iter().filter_map(|draw| {
            let asset = effects.iter().find_map(|effect| match effect.as_ref() {
                EffectAsset::Particle(asset) if u32::from(asset.source_index) == draw.particle_index => Some(asset),
                _ => None,
            })?;
            let emitter = Emitter {
                draw: 0,
                bone: usize::from(asset.bone_index).min(last_bone),
                source: draw.particle_index,
                rate: asset.emission_rate,
                lifespan: [asset.lifespan[0], if asset.randomize_lifespan { asset.lifespan[1] } else { asset.lifespan[0] }],
                in_world: asset.world_space,
                ahead: asset.simulate_init,
                most: draw.instance_count as usize,
                extent: draw.bounds,
                actor: None,
                clock: 0,
                due: 0.0,
                living: Vec::new(),
            };
            Some((draw, emitter))
        });
        let trails = ribbons.into_iter().filter_map(|draw| {
            let asset = effects.iter().find_map(|effect| match effect.as_ref() {
                EffectAsset::Ribbon(asset) if asset.source_index == draw.source_index => Some(asset),
                _ => None,
            })?;
            let bone = usize::from(asset.bone_index).min(last_bone);
            let trail = Trail { draw: 0, bone, source: u32::from(asset.source_index), active: asset.active, actor: None, clock: 0, points: VecDeque::new() };
            Some((draw, trail))
        });
        KitParts { model: number, animation, draws, emitters: emitters.collect(), trails: trails.collect(), materials: model.materials.clone() }
    }
}
