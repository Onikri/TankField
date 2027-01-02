//! Pictures of what has no solid model: particles, lamps, fog and weather. The cards of a particle are let out one by one as the engine
//! lets them out, the shaders and all the numbers are those of the client's scene. A piece of the game's own paving lies underneath,
//! since a lamp, a shadow of a cloud or a fog is to be seen only on something.
use super::*;
use engine_assets::{
    AnimatedProperty, AnimationClip, AnimationTrack, EffectAsset, ParticleEmitterAsset, SkeletonAsset, TextureSlot, MATERIAL_ALPHA_FACTOR_TARGET_BASE,
    MATERIAL_COLOR_ADD_TARGET_BASE, MATERIAL_COLOR_MULTIPLY_TARGET_BASE, MATERIAL_UV_ANGLE_TARGET_BASE, MATERIAL_UV_OFFSET_TARGET_BASE,
    MATERIAL_UV_TILING_TARGET_BASE, PARTICLE_EMISSION_RATE_TARGET_BASE, PARTICLE_SPEED_MAX_TARGET_BASE, PARTICLE_SPEED_MIN_TARGET_BASE,
};
use glam::{Quat, Vec4};
use hots_import::{
    clips::{curve_collections, curve_targets, PARTICLE_BURST_TARGET_BASE},
    ImportedModel,
};

const PARTICLES: &str = include_str!("../../../hots-native-app/src/particle.wgsl");
/// Grey cobbles with bumps of their own: no colour that would spoil the one of a lamp.
const PAVING: [&str; 2] = ["Assets/Textures/storm_volskaya_1.dds", "Assets/Textures/storm_volskaya_1normal.dds"];
/// As many metres as a texture of the ground covers in the game.
const PAVING_SIDE: f32 = 8.0;
/// How far the paving reaches from the middle.
const REACH: f32 = 200.0;
const PITCH: f32 = 0.62;
const VIEW: f32 = 0.5;
/// What an effect is measured on: as light as the paving is in the evening.
/// Then darker, for a longer exposure; what is darker still needs a day.
const GREY: [u8; 3] = [64, 26, 150];
const DAY: usize = 2;
/// By then everything that comes steadily has come.
const BEGIN: f32 = 20.;
const MOST_CARDS: usize = 512;

/// `ParticleEmitter` of particle.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    emitter: [f32; 4],
    motion: [f32; 4],
    acceleration_drag: [f32; 4],
    area_radius: [f32; 4],
    sizes: [[f32; 4]; 2],
    colors: [[f32; 4]; 6],
    atlas_shape: [f32; 4],
    atlas_frames: [f32; 4],
    phase: [f32; 4],
    emission: [f32; 4],
    rest_basis: [[f32; 4]; 3],
    modes: [u32; 4],
    randomization: [f32; 4],
    material: [f32; 4],
    layer_uv: [f32; 4],
    layer_book: [f32; 4],
    layer_modes: [u32; 4],
    depth: [f32; 4],
    lifecycle: [f32; 4],
    secondary: [[f32; 4]; 5],
    secondary_uv: [[f32; 4]; 5],
    secondary_meta: [[u32; 4]; 5],
    secondary_book: [[u32; 4]; 5],
    surface: [f32; 4],
    rail_header: [[u32; 4]; 2],
    rail_code: [[u32; 4]; 64],
    rail_constants: [[f32; 4]; 64],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Card {
    model: [[f32; 4]; 4],
    seed: [f32; 4],
    team: [f32; 4],
    /// Its age, 2: it is let out by itself, 1: the matrix has the bone of its birth, how much of it is seen.
    runtime: [f32; 4],
}

struct Emitter {
    asset: ParticleEmitterAsset,
    rate: f32,
    /// How many are let out at once at which moment of the clip, when none come steadily.
    bursts: Vec<(f32, u32)>,
    base: Uniform,
    uniform: Buffer,
    group: BindGroup,
    blend: u8,
    /// One dark colour laid over what is below.
    is_shadow: bool,
    cards: Buffer,
    /// So many of them stand in one picture, as those who put a lone leaf on a map put several.
    crowd: f32,
    material: u32,
    /// The numbers of the primary and the secondary layers among those the clips move.
    layers: [Option<u32>; 6],
}

struct Lamp {
    bone: usize,
    radius: f32,
    color: Vec3,
    strength: f32,
}

pub(super) struct Scene {
    path: String,
    clips: Vec<Arc<AnimationClip>>,
    skeleton: Option<Arc<SkeletonAsset>>,
    solid: Option<Prepared>,
    emitters: Vec<Emitter>,
    lamps: Vec<Lamp>,
    /// How high the paving lies.
    ground: f32,
    middle: Vec3,
    half: f32,
    /// When there is most to see of it.
    best: f32,
    /// Which of the greys it is lighter than.
    tone: usize,
    /// How much longer than usual the picture is exposed: rain and dust are faint.
    gain: f32,
    /// A bone the eye goes along with, and where the bone is at the best moment.
    leader: Option<(usize, Vec3)>,
}

pub(super) struct Kit {
    layouts: [BindGroupLayout; 4],
    layout: PipelineLayout,
    shader: ShaderModule,
    pipelines: HashMap<u8, RenderPipeline>,
    sampler: Sampler,
    clear: [TextureView; 4],
    depth: TextureView,
    bones: Buffer,
    paving: Option<Prepared>,
    height: Buffer,
}

fn hash(k: u32, salt: u32) -> f32 {
    let mut value = k.wrapping_mul(0x85eb_ca6b) ^ salt;
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^= value >> 16;
    value as f32 / u32::MAX as f32
}

fn sample(track: &AnimationTrack, seconds: f32) -> Option<Vec4> {
    let last = track.values.len().min(track.times.len()).checked_sub(1)?;
    let upper = track.times.partition_point(|&time| time <= seconds);
    if upper == 0 || upper > last {
        return Some(track.values[upper.min(last)]);
    }
    let (a, b) = (track.values[upper - 1], track.values[upper]);
    let (from, to) = (track.times[upper - 1], track.times[upper]);
    let part = ((seconds - from) / (to - from).max(1e-6)).clamp(0., 1.);
    Some(match track.property {
        AnimatedProperty::Visibility => a,
        AnimatedProperty::Rotation if a.length_squared() > 1e-6 && b.length_squared() > 1e-6 => {
            Quat::from_vec4(a.normalize()).slerp(Quat::from_vec4(b.normalize()), part).into()
        }
        _ => a.lerp(b, part),
    })
}

fn axes() -> Mat4 {
    Mat4::from_cols(Vec4::X, Vec4::new(0., 0., -1., 0.), Vec4::new(0., 1., 0., 0.), Vec4::W)
}

impl Emitter {
    fn life(&self) -> f32 {
        self.asset.lifespan[0].max(self.asset.lifespan[1])
    }
    /// Where a card is, as `vs_particle` has it but with other chances: enough to know how much room the effect takes.
    fn place(&self, card: &Card, n: u32) -> Vec3 {
        let u = &self.base;
        let a = |salt| hash(n, salt);
        let around = |z: f32, turn: f32| {
            let (z, turn) = (z * 2. - 1., turn * std::f32::consts::TAU);
            Vec3::new(turn.cos() * (1. - z * z).sqrt(), z, turn.sin() * (1. - z * z).sqrt())
        };
        let [x, y, z, radius] = u.area_radius;
        let (turn, out) = (a(3) * std::f32::consts::TAU, a(4).sqrt() * radius);
        let offset = match u.modes[0] {
            1 => Vec3::new((a(1) - 0.5) * x, 0., (a(2) - 0.5) * z),
            2 => around(a(1), a(2)) * radius * a(6).cbrt(),
            3 => Vec3::new((a(1) - 0.5) * x, (a(2) - 0.5) * y, (a(6) - 0.5) * z),
            4 => Vec3::new(turn.cos() * out, (a(2) - 0.5) * y, turn.sin() * out),
            5 => Vec3::new(turn.cos() * out, 0., turn.sin() * out),
            _ => Vec3::ZERO,
        };
        let (ax, ay) = (u.emission[0] + (a(7) - 0.5) * u.emission[2], u.emission[1] + (a(8) - 0.5) * u.emission[3]);
        let direction = match u.modes[1] {
            1 if offset != Vec3::ZERO => offset.normalize(),
            1 | 3 => around(a(7), a(8)),
            2 => Vec3::Y * if a(8) >= 0.5 { 1. } else { -1. },
            _ => Vec3::new(ay.sin() * ax.cos(), ay.cos() * ax.cos(), ax.sin()),
        };
        let turned = |v: Vec3| u.rest_basis.iter().zip(v.to_array()).map(|(axis, v)| Vec3::new(axis[0], axis[1], axis[2]) * v).sum::<Vec3>();
        let model = Mat4::from_cols_array_2d(&card.model);
        let (age, speed) = (card.runtime[0], u.motion[0] + (u.motion[1] - u.motion[0]) * a(9));
        let [gx, gy, gz, drag] = u.acceleration_drag;
        let way = if drag > 1e-4 { speed * (1. - (-drag * age).exp()) / drag } else { speed * age };
        let start = Vec3::new(u.emitter[0], u.emitter[1], u.emitter[2]) + turned(offset);
        let heading = model.transform_vector3(turned(direction)).normalize_or_zero();
        model.transform_point3(start) + heading * way + Vec3::new(gx, gy, gz) * 0.5 * age * age
    }
    /// The side of a square as big as a card, in metres.
    fn size(&self) -> f32 {
        let widest = self.base.sizes.iter().flatten().copied().fold(0., f32::max);
        let longer = if self.base.modes[2] == 1 { self.base.phase[3] * self.base.motion[1].abs().max(1.) } else { 1. };
        widest * longer.sqrt()
    }
}

impl Scene {
    fn value(&self, target: u32, property: AnimatedProperty, seconds: f32) -> Option<Vec4> {
        self.clips.iter().rev().find_map(|clip| {
            let track = clip.tracks.iter().find(|track| track.target.0 == target && track.property == property)?;
            sample(track, seconds.rem_euclid(clip.duration_seconds.max(1e-3)))
        })
    }

    /// Where the bones stand, in the model's own axes.
    fn worlds(&self, seconds: f32) -> Vec<Mat4> {
        let Some(skeleton) = &self.skeleton else { return Vec::new() };
        let mut pose: Vec<_> = skeleton.bones.iter().map(|bone| (bone.rest_local.to_scale_rotation_translation(), bone.visible)).collect();
        for clip in &self.clips {
            let at = seconds.rem_euclid(clip.duration_seconds.max(1e-3));
            for track in clip.tracks.iter() {
                let (Some(((scale, rotation, place), visible)), Some(value)) = (pose.get_mut(track.target.0 as usize), sample(track, at)) else { continue };
                match track.property {
                    AnimatedProperty::Translation => *place = value.truncate(),
                    AnimatedProperty::Scale => *scale = value.truncate(),
                    AnimatedProperty::Visibility => *visible = value.x > 0.5,
                    AnimatedProperty::Rotation if value.length_squared() > 1e-6 => *rotation = Quat::from_vec4(value.normalize()),
                    _ => {}
                }
            }
        }
        let mut worlds = vec![None; pose.len()];
        for k in 0..pose.len() {
            stand(k, skeleton, &pose, &mut worlds, 0);
        }
        worlds.into_iter().map(|world| world.unwrap_or_default()).collect()
    }

    fn palette(&self, seconds: f32) -> Vec<Mat4> {
        let Some(skeleton) = &self.skeleton else { return vec![Mat4::IDENTITY] };
        let axes = axes();
        self.worlds(seconds).into_iter().enumerate().map(|(k, world)| axes * world * skeleton.inverse_bind.get(k).copied().unwrap_or_default() * axes.inverse()).collect()
    }

    fn cards(&self, emitter: &Emitter, seconds: f32) -> Vec<Card> {
        let life = emitter.life();
        let bone = usize::from(emitter.asset.bone_index);
        let mut cards = Vec::new();
        let mut add = |n: u32, birth: f32| {
            let model = self.palette(birth).get(bone).copied().unwrap_or_default();
            cards.push(Card {
                model: model.to_cols_array_2d(),
                seed: [hash(n, 11), hash(n, 23), hash(n, 47), hash(n, 91)],
                team: [1., 1., 1., 0.],
                runtime: [seconds - birth, 2., 1., 1.],
            });
        };
        if !emitter.bursts.is_empty() {
            let period = self.clips.last().map_or(1., |clip| clip.duration_seconds.max(0.1));
            for turn in ((seconds - life) / period).floor() as i64..=(seconds / period) as i64 {
                for (k, &(at, count)) in emitter.bursts.iter().enumerate() {
                    let birth = turn as f32 * period + at;
                    if birth <= seconds && birth + life > seconds {
                        (0..count.min(64)).for_each(|n| add((turn as u32) << 12 ^ (k as u32) << 6 ^ n, birth));
                    }
                }
            }
            cards.truncate(MOST_CARDS);
            return cards;
        }
        let first = ((seconds - life) * emitter.rate).ceil() as i64;
        let last = (seconds * emitter.rate).floor() as i64;
        let rate_of = PARTICLE_EMISSION_RATE_TARGET_BASE + u32::from(emitter.asset.source_index);
        for k in (first..=last).rev().take(MOST_CARDS) {
            let birth = k as f32 / emitter.rate;
            let n = k as u32;
            let rate = self.value(rate_of, AnimatedProperty::Scalar, birth).map_or(emitter.rate, |value| value.x * emitter.crowd);
            if hash(n, 5) * emitter.rate > rate {
                continue;
            }
            add(n, birth);
        }
        cards.reverse();
        cards
    }

    fn lights(&self, seconds: f32) -> Vec<f32> {
        let worlds = self.worlds(seconds);
        let mut buffer = vec![f32::from_bits(self.lamps.len() as u32), 0., 0., 0.];
        for lamp in &self.lamps {
            let place = basis(worlds.get(lamp.bone).copied().unwrap_or_default().transform_point3(Vec3::ZERO));
            buffer.extend(place.extend(lamp.radius).to_array());
            buffer.extend(lamp.color.extend(lamp.strength).to_array());
        }
        buffer.resize(buffer.len().max(12), 0.);
        buffer
    }

    /// The materials of the solid parts as the clips have them at the moment.
    fn follow(&self, draw: &Draw, seconds: f32) -> material::Uniform {
        let mut u = draw.uniform;
        for (k, semantic) in material::LAYERS.iter().enumerate() {
            let Some(layer) = hots_import::material_layer_animation_slot(*semantic) else { continue };
            let value = |base, property| self.value(base + draw.slot * 16 + layer, property, seconds);
            let flags = u.flags_of(k);
            u.change(
                k,
                value(MATERIAL_UV_OFFSET_TARGET_BASE, AnimatedProperty::Translation).map(|value| [value.x, value.y]),
                value(MATERIAL_UV_TILING_TARGET_BASE, AnimatedProperty::Translation).map(|value| [tiles(value.x), tiles(value.y)]),
                [
                    value(MATERIAL_COLOR_MULTIPLY_TARGET_BASE, AnimatedProperty::Scalar).filter(|_| flags & 0x80 != 0).map(|value| value.x),
                    value(MATERIAL_COLOR_ADD_TARGET_BASE, AnimatedProperty::Scalar).filter(|_| flags & 0x40 != 0).map(|value| value.x),
                    value(MATERIAL_ALPHA_FACTOR_TARGET_BASE, AnimatedProperty::Scalar).map(|value| value.x),
                    value(MATERIAL_UV_ANGLE_TARGET_BASE, AnimatedProperty::Translation).map(|value| value.z),
                ],
            );
        }
        u
    }

    fn uniform(&self, emitter: &Emitter, seconds: f32) -> Uniform {
        let mut u = emitter.base;
        for (k, layer) in emitter.layers.iter().enumerate() {
            let Some(layer) = layer else { continue };
            let target = emitter.material * 16 + layer;
            let value = |base, property| self.value(base + target, property, seconds);
            let flags = if k == 0 { u.layer_modes[0] } else { u.secondary_meta[k - 1][0] };
            let uv = if k == 0 { &mut u.layer_uv } else { &mut u.secondary_uv[k - 1] };
            if let Some(offset) = value(MATERIAL_UV_OFFSET_TARGET_BASE, AnimatedProperty::Translation) {
                (uv[0], uv[1]) = (offset.x, offset.y);
            }
            if let Some(tiling) = value(MATERIAL_UV_TILING_TARGET_BASE, AnimatedProperty::Translation) {
                (uv[2], uv[3]) = (tiles(tiling.x), tiles(tiling.y));
            }
            let values = [
                value(MATERIAL_COLOR_MULTIPLY_TARGET_BASE, AnimatedProperty::Scalar).filter(|_| flags & 0x80 != 0).map(|value| value.x),
                value(MATERIAL_COLOR_ADD_TARGET_BASE, AnimatedProperty::Scalar).filter(|_| flags & 0x40 != 0).map(|value| value.x),
                value(MATERIAL_ALPHA_FACTOR_TARGET_BASE, AnimatedProperty::Scalar).map(|value| value.x),
                value(MATERIAL_UV_ANGLE_TARGET_BASE, AnimatedProperty::Translation).map(|value| value.z),
            ];
            let places = if k == 0 {
                let [_, multiply, add, alpha] = &mut u.material;
                [multiply, add, alpha, &mut u.layer_book[0]]
            } else {
                u.secondary[k - 1].each_mut()
            };
            for (place, value) in places.into_iter().zip(values) {
                *place = value.unwrap_or(*place);
            }
        }
        u
    }
}

/// A texture with all its smaller ones: the paving goes far away.
fn shrinking(device: &Device, queue: &Queue, mut pixels: RgbaImage) -> TextureView {
    let levels = pixels.width().max(pixels.height()).ilog2() + 1;
    let size = |pixels: &RgbaImage| Extent3d { width: pixels.width(), height: pixels.height(), depth_or_array_layers: 1 };
    let texture = device.create_texture(&TextureDescriptor {
        label: None,
        size: size(&pixels),
        mip_level_count: levels,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: COLOR,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for level in 0..levels {
        if level > 0 {
            pixels = image::imageops::resize(&pixels, (pixels.width() / 2).max(1), (pixels.height() / 2).max(1), image::imageops::FilterType::Triangle);
        }
        queue.write_texture(
            TexelCopyTextureInfo { texture: &texture, mip_level: level, origin: Origin3d::ZERO, aspect: TextureAspect::All },
            &pixels,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(pixels.width() * 4), rows_per_image: None },
            size(&pixels),
        );
    }
    texture.create_view(&Default::default())
}

type Pose = ((Vec3, Quat, Vec3), bool);
fn stand(k: usize, skeleton: &SkeletonAsset, pose: &[Pose], worlds: &mut [Option<Mat4>], depth: u16) -> Mat4 {
    if let Some(world) = worlds[k] {
        return world;
    }
    let ((scale, rotation, place), visible) = pose[k];
    let parent = skeleton.bones[k].parent.map(usize::from).filter(|&up| up < pose.len() && up != k && depth < 512);
    let parent = parent.map_or(Mat4::IDENTITY, |up| stand(up, skeleton, pose, worlds, depth + 1));
    let world = parent * Mat4::from_scale_rotation_translation(if visible { scale } else { Vec3::ZERO }, rotation, place);
    worlds[k] = Some(world);
    world
}

fn tiles(value: f32) -> f32 {
    if value.abs() < 1e-6 { 1. } else { value }
}

fn blend(mode: u8) -> Option<BlendState> {
    use BlendFactor::*;
    let both = |src_factor, dst_factor| BlendComponent { src_factor, dst_factor, operation: BlendOperation::Add };
    let keep = both(Zero, One);
    // `m3_blend_state` of the client; the picture's own alpha stays whole
    let color = match mode {
        0 => return None,
        2 => both(One, One),
        3 => both(SrcAlpha, One),
        4 => both(Zero, Src),
        5 => both(Dst, Src),
        _ => both(SrcAlpha, OneMinusSrcAlpha),
    };
    Some(BlendState { color, alpha: keep })
}

/// `EffectLayers` of the client: which layers of a material a card shows.
fn layers(material: &MaterialAsset) -> Option<(TextureSlot, bool, [Option<TextureSlot>; 5])> {
    use TextureSemantic as Sem;
    let get = |kind| material.layers.iter().find(|layer| layer.semantic == kind);
    let color = material.layers.iter().find(|layer| matches!(layer.semantic, Sem::Diffuse | Sem::Resource)).or_else(|| get(Sem::Emissive));
    let primary = color.or_else(|| material.layers.iter().find(|layer| matches!(layer.semantic, Sem::AlphaMask | Sem::AlphaMask2)))?;
    let secondary = [Sem::AlphaMask, Sem::AlphaMask2, Sem::Normal, Sem::Specular, Sem::Emissive]
        .map(|kind| get(kind).filter(|_| kind != Sem::Emissive || primary.semantic != Sem::Emissive).cloned());
    Some((primary.clone(), color.is_none(), secondary))
}

impl Studio {
    fn kit(&mut self) -> &mut Kit {
        if self.effects.is_none() {
            let device = &self.device;
            let layout = |entries: &[BindGroupLayoutEntry]| device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries });
            let entry = |binding, visibility, ty| BindGroupLayoutEntry { binding, visibility, ty, count: None };
            let (both, fragment) = (ShaderStages::VERTEX_FRAGMENT, ShaderStages::FRAGMENT);
            let buffer_of = |ty| BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
            let uniform = buffer_of(BufferBindingType::Uniform);
            let picture = BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2, multisampled: false };
            let mut material = vec![entry(1, fragment, BindingType::Sampler(SamplerBindingType::Filtering)), entry(2, both, uniform)];
            material.extend([0, 3, 4, 5, 6, 7].map(|k| entry(k, fragment, picture)));
            let layouts = [
                layout(&[entry(0, both, uniform)]),
                layout(&material),
                layout(&[entry(0, ShaderStages::VERTEX, buffer_of(BufferBindingType::Storage { read_only: true }))]),
                layout(&[
                    entry(0, fragment, BindingType::Texture { sample_type: TextureSampleType::Depth, view_dimension: TextureViewDimension::D2, multisampled: false }),
                    entry(1, fragment, uniform),
                ]),
            ];
            let texel = |color: [u8; 4]| texture(device, &self.queue, 1, 1, &color, false);
            self.effects = Some(Kit {
                layout: device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &layouts.each_ref(), push_constant_ranges: &[] }),
                layouts,
                shader: device.create_shader_module(ShaderModuleDescriptor { label: Some("particles"), source: ShaderSource::Wgsl(PARTICLES.into()) }),
                pipelines: HashMap::new(),
                sampler: device.create_sampler(&SamplerDescriptor {
                    address_mode_u: AddressMode::Repeat,
                    address_mode_v: AddressMode::Repeat,
                    min_filter: FilterMode::Linear,
                    mag_filter: FilterMode::Linear,
                    mipmap_filter: FilterMode::Linear,
                    ..Default::default()
                }),
                clear: [texel([255; 4]), texel([128, 128, 255, 255]), texel([0, 0, 0, 255]), texel([0; 4])],
                depth: image(device, DEPTH, SIDE, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING).create_view(&Default::default()),
                bones: buffer(device, BufferUsages::STORAGE | BufferUsages::COPY_DST, bytemuck::cast_slice(&[Mat4::IDENTITY.to_cols_array(); 256])),
                paving: None,
                height: buffer(device, BufferUsages::VERTEX | BufferUsages::COPY_DST, &[0; 96]),
            });
        }
        self.effects.as_mut().unwrap()
    }

    fn effect_pipeline(&mut self, mode: u8) -> RenderPipeline {
        let device = self.device.clone();
        let kit = self.kit();
        kit.pipelines
            .entry(mode)
            .or_insert_with(|| {
                let attributes = vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4];
                device.create_render_pipeline(&RenderPipelineDescriptor {
                    label: Some("particles"),
                    layout: Some(&kit.layout),
                    vertex: VertexState {
                        module: &kit.shader,
                        entry_point: Some("vs_particle"),
                        buffers: &[VertexBufferLayout { array_stride: std::mem::size_of::<Card>() as u64, step_mode: VertexStepMode::Instance, attributes: &attributes }],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(FragmentState {
                        module: &kit.shader,
                        entry_point: Some("fs_particle"),
                        compilation_options: Default::default(),
                        targets: &[Some(ColorTargetState { format: COLOR, blend: blend(mode), write_mask: ColorWrites::COLOR })],
                    }),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview: None,
                    cache: None,
                })
            })
            .clone()
    }

    fn slot_view(&mut self, slot: Option<&TextureSlot>, absent: usize) -> Result<TextureView, String> {
        let Some(slot) = slot else { return Ok(self.kit().clear[absent].clone()) };
        if slot.flags & 0x400 != 0 {
            let texel = (slot.constant_color * 255.).round().to_array().map(|value| value as u8);
            return Ok(texture(&self.device, &self.queue, 1, 1, &texel, false));
        }
        if slot.logical_path.is_empty() {
            return Ok(self.kit().clear[absent].clone());
        }
        self.view_of(&slot.logical_path, false)
    }

    fn emitter(&mut self, asset: &ParticleEmitterAsset, model: &ImportedModel, scene: &Scene, bursts: Vec<(f32, u32)>) -> Result<Option<Emitter>, String> {
        let target = u32::from(asset.source_index);
        let most = |base: u32| {
            let tracks = scene.clips.iter().flat_map(|clip| clip.tracks.iter()).filter(|track| track.target.0 == base + target && track.property == AnimatedProperty::Scalar);
            tracks.flat_map(|track| track.values.iter()).map(|value| value.x).filter(|x| x.is_finite()).reduce(f32::max)
        };
        // what a clip says takes the place of the number at rest
        let rate = most(PARTICLE_EMISSION_RATE_TARGET_BASE).unwrap_or(asset.emission_rate);
        let Some(material) = model.materials.get(&asset.material).filter(|_| rate > 1e-3 || !bursts.is_empty()) else { return Ok(None) };
        let Some((primary, alone, secondary)) = layers(&material) else { return Ok(None) };
        let mut speed = asset.speed;
        for (value, base) in speed.iter_mut().zip([PARTICLE_SPEED_MIN_TARGET_BASE, PARTICLE_SPEED_MAX_TARGET_BASE]) {
            if value.abs() < 1e-4 {
                *value = most(base).unwrap_or(*value);
            }
        }
        // in the axes of the bone at rest: the card's matrix brings it to where the bone is
        let rest = scene.skeleton.as_ref().and_then(|skeleton| Some(skeleton.inverse_bind.get(usize::from(asset.bone_index))?.inverse())).unwrap_or_default();
        let turned = axes() * rest * axes().inverse();
        let mut u = Uniform::zeroed();
        u.emitter = turned.transform_point3(Vec3::ZERO).extend(0.).to_array();
        u.motion = [speed[0], speed[1], asset.lifespan[0], asset.lifespan[1]];
        u.acceleration_drag = basis(asset.acceleration).extend(asset.drag).to_array();
        u.area_radius = Vec3::new(asset.area_size.x, asset.area_size.z, asset.area_size.y).abs().extend(asset.area_radius).to_array();
        u.sizes = asset.sizes.map(|size| size.abs().extend(0.).to_array());
        u.colors = asset.colors.map(|color| color.to_array());
        u.atlas_shape = [f32::from(asset.atlas_columns.max(1)), f32::from(asset.atlas_rows.max(1)), asset.phase1_length.clamp(0., 1.), f32::from(primary.channel)];
        let frames = asset.atlas_frames.map(f32::from);
        u.atlas_frames = [frames[0], frames[1], frames[3], frames[2]];
        u.phase = [asset.color_middle.clamp(0.01, 0.99), asset.alpha_middle.clamp(0.01, 0.99), asset.size_middle.clamp(0.01, 0.99), asset.length_width_ratio.max(0.001)];
        u.emission = [asset.emission_angles[0], asset.emission_angles[1], asset.emission_spreads[0], asset.emission_spreads[1]];
        u.rest_basis = [turned.x_axis, turned.y_axis, turned.z_axis].map(|axis| axis.to_array());
        u.modes = [asset.area_type, asset.emission_type, asset.particle_type, asset.flags];
        u.randomization = [asset.randomize_speed, asset.randomize_lifespan, asset.randomize_size, asset.randomize_color].map(|is| f32::from(u8::from(is)));
        // a graph has no flags for that and no way of putting its first layer on: it is simply shown
        let is_graph = material.source_family == 12;
        let graph = u32::from(is_graph) << 31;
        let multiply = |layer: &TextureSlot| if is_graph || layer.flags & 0x80 != 0 { layer.color_multiply } else { 1. };
        let add = |layer: &TextureSlot| if is_graph || layer.flags & 0x40 != 0 { layer.color_add } else { 0. };
        let uv = |layer: &TextureSlot| [layer.uv_offset.x, layer.uv_offset.y, tiles(layer.uv_tiling.x), tiles(layer.uv_tiling.y)];
        u.material = [material.cutout.clamp(0., 1.), multiply(&primary), add(&primary), primary.alpha_factor];
        u.layer_uv = uv(&primary);
        u.layer_book = [primary.uv_angle, primary.flipbook_columns.into(), primary.flipbook_rows.into(), primary.flipbook_frame.into()];
        let is_diffuse = alone || primary.semantic != TextureSemantic::Emissive;
        u.layer_modes = [primary.flags | graph, primary.uv_set.into(), material.blend_mode.into(), if is_graph { 6 } else { u32::from(material.layer_operation) } | u32::from(is_diffuse) << 8];
        if alone {
            u.atlas_shape[3] = 0.;
            u.material[1..].copy_from_slice(&[1., 0., 1.]);
            u.layer_modes[0] = 0;
        }
        let soft = material.additional_flags & 1 != 0 && material.render_flags & 0x40000 == 0 && material.depth_blend_falloff > 1e-6;
        u.depth = [material.depth_blend_falloff.max(0.), f32::from(u8::from(soft)), 0.00001, 0.];
        for (k, layer) in secondary.iter().enumerate() {
            u.secondary[k] = [1., 0., 1., 0.];
            u.secondary_uv[k] = [0., 0., 1., 1.];
            if let Some(layer) = layer {
                u.secondary[k] = [multiply(layer), add(layer), layer.alpha_factor, layer.uv_angle];
                u.secondary_uv[k] = uv(layer);
                u.secondary_meta[k] = [layer.flags | graph, layer.uv_set.into(), layer.channel.into(), 1];
                u.secondary_book[k] = [layer.flipbook_rows.into(), layer.flipbook_columns.into(), layer.flipbook_frame.into(), 0];
            }
        }
        u.surface = [material.specularity.max(1.), f32::from(u8::from(material.render_flags & 0x10 != 0)), material.emissive_multiplier, material.emissive_operation.into()];
        if let Some(program) = rail_material::RailProgram::from_material(&material).filter(|program| program.code.len() <= 64 && program.consts.len() <= 64) {
            u.rail_header = program.header;
            u.rail_code[..program.code.len()].copy_from_slice(&program.code);
            u.rail_constants[..program.consts.len()].copy_from_slice(&program.consts);
        }
        let views = [
            self.slot_view(Some(&primary).filter(|_| !alone), if alone { 0 } else { 3 })?,
            self.slot_view(secondary[0].as_ref(), 0)?,
            self.slot_view(secondary[1].as_ref(), 0)?,
            self.slot_view(secondary[2].as_ref(), 1)?,
            self.slot_view(secondary[3].as_ref(), 2)?,
            self.slot_view(secondary[4].as_ref(), 2)?,
        ];
        let uniform = buffer(&self.device, BufferUsages::UNIFORM | BufferUsages::COPY_DST, bytemuck::bytes_of(&u));
        let device = self.device.clone();
        let kit = self.kit();
        let mut entries = vec![
            BindGroupEntry { binding: 1, resource: BindingResource::Sampler(&kit.sampler) },
            BindGroupEntry { binding: 2, resource: uniform.as_entire_binding() },
        ];
        for (binding, view) in [0, 3, 4, 5, 6, 7].into_iter().zip(&views) {
            entries.push(BindGroupEntry { binding, resource: BindingResource::TextureView(view) });
        }
        let group = device.create_bind_group(&BindGroupDescriptor { label: None, layout: &kit.layouts[1], entries: &entries });
        let shown = std::iter::once(Some(&primary).filter(|_| !alone)).chain(secondary.iter().map(Option::as_ref));
        let mut numbers = [None; 6];
        for (number, layer) in numbers.iter_mut().zip(shown) {
            *number = layer.and_then(|layer| hots_import::material_layer_animation_slot(layer.semantic));
        }
        Ok(Some(Emitter {
            rate,
            bursts: if rate > 1e-3 { Vec::new() } else { bursts },
            base: u,
            uniform,
            group,
            blend: material.blend_mode,
            is_shadow: primary.flags & 0x400 != 0 && primary.constant_color.truncate().max_element() < 0.3,
            crowd: 1.,
            cards: device.create_buffer(&BufferDescriptor {
                label: None,
                size: (MOST_CARDS * std::mem::size_of::<Card>()) as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            material: model.asset.materials.iter().position(|handle| *handle == asset.material).unwrap_or(0) as u32,
            layers: numbers,
            asset: asset.clone(),
        }))
    }

    fn paving(&mut self) -> Result<Prepared, String> {
        for path in PAVING {
            let blob = self.storage.open_virtual(path).map_err(|why| format!("{path}: {why}"))?;
            let pixels = dds::decode_rgba8(&blob).map_err(|why| why.to_string())?;
            let view = shrinking(&self.device, &self.queue, RgbaImage::from_raw(pixels.width, pixels.height, pixels.rgba8.to_vec()).ok_or("size of the paving")?);
            self.textures.insert(path.to_owned(), view);
        }
        let slot = |semantic, path: &str| TextureSlot {
            semantic,
            logical_path: path.into(),
            uv_set: 0,
            channel: if semantic == TextureSemantic::Normal { 1 } else { 0 },
            alpha_factor: 1.,
            flags: 0xc,
            color_multiply: 1.,
            color_add: 0.,
            uv_offset: glam::Vec2::ZERO,
            uv_angle: 0.,
            uv_tiling: glam::Vec2::ONE,
            flipbook_rows: 0,
            flipbook_columns: 0,
            flipbook_frame: 0,
            constant_color: Vec4::ONE,
            fresnel_type: 0,
            fresnel_exponent: 4.,
            fresnel_min: 0.,
            fresnel_max_offset: 1.,
            fresnel_inverted_mask: Vec3::ZERO,
        };
        let material = MaterialAsset {
            layers: Arc::new([slot(TextureSemantic::Diffuse, PAVING[0]), slot(TextureSemantic::Normal, PAVING[1])]),
            source_family: 1,
            graph_data: Arc::new([]),
            blend_mode: 0,
            layer_operation: 0,
            emissive_operation: 2,
            emissive2_operation: 2,
            render_flags: 0,
            additional_flags: 0,
            depth_blend_falloff: 0.,
            cutout: 0.,
            two_sided: true,
            use_vertex_color: false,
            use_vertex_alpha: false,
            specularity: 20.,
            specular_multiplier: 0.,
            emissive_multiplier: 1.,
        };
        let vertices = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, z): (f32, f32)| Vertex {
            position: [x * REACH, 0., z * REACH],
            normal: [0., 1., 0.],
            tangent: [1., 0., 0., 1.],
            uv: [[x * REACH / PAVING_SIDE, z * REACH / PAVING_SIDE]; 4],
            color: [1.; 4],
            indices: [0; 4],
            weights: [0.; 4],
        });
        Ok(Prepared {
            path: String::new(),
            bone: 0,
            points: Vec::new(),
            v: buffer(&self.device, BufferUsages::VERTEX, bytemuck::cast_slice(&vertices)),
            i: buffer(&self.device, BufferUsages::INDEX, bytemuck::cast_slice(&[0u32, 1, 2, 0, 2, 3])),
            draws: vec![self.draw(&material, 0, 0..6)?],
        })
    }

    fn scene(&mut self, path: &str) -> Result<Scene, String> {
        let blob = self.storage.open_virtual(path).map_err(|why| why.to_string())?;
        let document = M3Document::parse(blob).map_err(|why| why.to_string())?;
        let model = ModelImporter::import(&document).map_err(|why| why.to_string())?;
        let clips: Vec<_> = model.asset.animations.iter().filter_map(|handle| model.animations.get(handle)).collect();
        // the one that always runs, then the way it stands, or how it appears when it does nothing else
        let named = |name: &str| clips.iter().find(|clip| clip.name.to_ascii_lowercase().starts_with(name)).cloned();
        let chosen: Vec<_> = named("glstand").into_iter().chain(named("stand").or_else(|| named("birth"))).collect();
        let mut scene = Scene {
            path: path.to_owned(),
            clips: chosen,
            skeleton: model.asset.skeleton.as_ref().and_then(|handle| model.skeletons.get(handle)),
            solid: self.prepare(path).ok(),
            emitters: Vec::new(),
            lamps: Vec::new(),
            ground: 0.,
            middle: Vec3::ZERO,
            half: 1.,
            best: BEGIN,
            tone: 0,
            gain: 1.,
            leader: None,
        };
        let targets = curve_targets(&document).map_err(|why| why.to_string())?;
        let moments = curve_collections(&document, &targets).map_err(|why| why.to_string())?;
        if self.kit().paving.is_none() {
            let paving = self.paving()?;
            self.kit().paving = Some(paving);
        }
        for effect in model.asset.effects.iter().filter_map(|handle| model.effects.get(handle)) {
            match effect.as_ref() {
                EffectAsset::Particle(asset) => {
                    let burst = PARTICLE_BURST_TARGET_BASE + u32::from(asset.source_index);
                    let curve = targets.iter().position(|target| target.target.0 == burst).and_then(|k| moments.iter().filter_map(|all| all.curve(k)).max_by_key(|curve| curve.times.len()));
                    let bursts = curve.map_or(Vec::new(), |curve| curve.times.iter().zip(curve.values.iter()).map(|(&at, value)| (at as f32 / 1000., value.x.max(0.) as u32)).filter(|burst| burst.1 > 0).collect());
                    let emitter = self.emitter(asset, &model, &scene, bursts)?;
                    scene.emitters.extend(emitter);
                }
                EffectAsset::Light(light) if light.intensity > 1e-4 => scene.lamps.push(Lamp {
                    bone: light.bone_index.into(),
                    radius: light.attenuation_far.max(light.attenuation_near).max(0.1),
                    color: light.color,
                    strength: light.intensity,
                }),
                _ => {}
            }
        }
        if scene.solid.is_none() && scene.emitters.is_empty() && scene.lamps.is_empty() {
            return Err("nothing to show".into());
        }
        self.frame(&mut scene)?;
        Ok(scene)
    }

    /// How near one has to come and how high the paving lies: first by where the cards fly, then what is drawn is measured.
    fn frame(&mut self, scene: &mut Scene) -> Result<(), String> {
        let (right, up) = (Vec3::X, Vec3::new(0., PITCH.cos(), -PITCH.sin()));
        let toward = Vec3::new(0., PITCH.sin(), PITCH.cos());
        let place_of = |scene: &Scene, bone: usize, moment: f32| basis(scene.worlds(moment).get(bone).copied().unwrap_or_default().transform_point3(Vec3::ZERO));
        if scene.emitters.is_empty() && scene.solid.is_none() {
            let lamp = &scene.lamps[0];
            let at = place_of(scene, lamp.bone, scene.best);
            // a lamp that would lie on the ground lights nothing of it
            scene.ground = (at.y - lamp.radius * 0.3).min(0.);
            (scene.middle, scene.half) = (at.with_y(scene.ground), lamp.radius * 0.6);
            return Ok(());
        }
        let moments: [f32; 10] = std::array::from_fn(|k| BEGIN + k as f32 * 1.13);
        let mut points = Vec::new();
        let mut own = 0f32;
        if let Some(solid) = &scene.solid {
            let around = |points: &[Vec3]| {
                let (low, high) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), &point| (low.min(point), high.max(point)));
                (high - low).max_element()
            };
            own = around(&solid.points);
            for moment in moments {
                let skin = scene.palette(moment).get(solid.bone).copied().unwrap_or_default();
                points.extend(solid.points.iter().map(|&point| skin.transform_point3(point)));
            }
            if around(&points) > own * 3. {
                scene.leader = Some((solid.bone, place_of(scene, solid.bone, scene.best)));
                points.truncate(solid.points.len());
            }
        }
        let (mut sizes, mut alive) = (Vec::new(), 0f32);
        for emitter in scene.emitters.iter().filter(|_| scene.leader.is_none()) {
            let mut mean = 0.;
            for moment in moments {
                let cards = scene.cards(emitter, moment);
                points.extend(cards.iter().enumerate().map(|(k, card)| emitter.place(card, k as u32 + (moment * 997.) as u32)));
                mean += cards.len() as f32 / moments.len() as f32;
            }
            alive += mean;
            if mean >= 6. {
                sizes.push(emitter.size().max(1e-3).ln());
            }
        }
        // the middle one of those that come in numbers
        let size = if sizes.is_empty() { f32::INFINITY } else { (sizes.iter().sum::<f32>() / sizes.len() as f32).exp() };
        points.retain(|point| point.is_finite());
        if points.is_empty() {
            return Err("nothing comes out".into());
        }
        let spread = |along: Vec3, low: f32, high: f32| {
            let mut all: Vec<_> = points.iter().map(|point| point.dot(along)).collect();
            all.sort_by(f32::total_cmp);
            let of = |part: f32| all[((all.len() - 1) as f32 * part).round() as usize];
            (of(low), of(high))
        };
        // leaves and rays come from above and fall below the place they are put at
        let low = spread(Vec3::Y, 0.1, 1.).0;
        scene.ground = if scene.solid.is_none() && low < -0.4 { low } else { 0. };
        let ((x0, x1), (y0, y1)) = (spread(right, 0.06, 0.94), spread(up, 0.06, 0.94));
        let whole = ((x1 - x0).max(y1 - y0) * 0.5).max(0.3);
        scene.middle = right * (x0 + x1) * 0.5 + up * (y0 + y1) * 0.5 + toward * spread(toward, 0.5, 0.5).0;
        // many small cards over a wide place are weather: one stands in it, not beside it
        let near = (size * 7.).max(whole * (14. / alive.max(1.)).sqrt());
        let is_weather = scene.solid.is_none() && near < whole * 0.8;
        if scene.emitters.iter().any(|emitter| emitter.is_shadow) {
            scene.tone = DAY;
        }
        let largest = scene.emitters.iter().map(Emitter::size).fold(0., f32::max);
        let mut is_found = false;
        let is_few = scene.solid.is_none() && alive < 8.;
        scene.half = (whole * 1.2).max(own);
        // the place and the moment where most of them come together
        if is_few {
            for emitter in &mut scene.emitters {
                emitter.crowd = (9. / alive.max(1.)).clamp(1., 5.);
                emitter.rate *= emitter.crowd;
            }
        }
        let close = if is_few { (largest * 8.).max(0.8) } else { near };
        if (is_few || is_weather) && close < whole {
            let side = ((close / scene.half * SIDE as f32) as usize).clamp(8, SIDE as usize);
            let (mut most, mut found) = (0u32, (0, 0));
            for moment in moments {
                let pixels = self.shoot(scene, moment, false)?;
                let width = SIDE as usize + 1;
                let mut sums = vec![0u32; width * width];
                for (x, y, p) in pixels.enumerate_pixels() {
                    let seen = p.0[..3].iter().map(|&c| c.abs_diff(GREY[scene.tone])).max().unwrap_or(0).saturating_sub(3).min(40);
                    let at = (y as usize + 1) * width + x as usize + 1;
                    sums[at] = u32::from(seen) + sums[at - 1] + sums[at - width] - sums[at - width - 1];
                }
                for y in (0..=SIDE as usize - side).step_by(3) {
                    for x in (0..=SIDE as usize - side).step_by(3) {
                        let (a, b) = (y * width + x, (y + side) * width + x);
                        let all = sums[b + side] + sums[a] - sums[b] - sums[a + side];
                        if all > most {
                            (most, found, scene.best) = (all, (x, y), moment);
                        }
                    }
                }
            }
            let unit = 2. * scene.half / SIDE as f32;
            let from_middle = |at: usize| at as f32 + side as f32 * 0.5 - SIDE as f32 * 0.5;
            scene.middle += (right * from_middle(found.0) - up * from_middle(found.1)) * unit;
            scene.half = close;
            is_found = most > 0;
            // a speck smaller than that would not be seen on a card
            for emitter in &mut scene.emitters {
                let widest = emitter.base.sizes.iter().flatten().copied().fold(1e-3, f32::max);
                let larger = (close * 0.09 / widest).clamp(1., if emitter.base.modes[2] == 1 { 2.5 } else { 4. });
                emitter.base.sizes = emitter.base.sizes.map(|size| size.map(|size| size * larger));
            }
        }
        let mut turn = 0;
        loop {
            let mut most = 0f64;
            let mut boxed = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
            let (mut darker, mut lighter) = (0i64, 0i64);
            let grey = GREY[scene.tone];
            let mut boxes = Vec::new();
            for moment in moments {
                let pixels = self.shoot(scene, moment, false)?;
                let mut seen = [0u32; 256];
                let mut lines = [vec![0f64; SIDE as usize], vec![0f64; SIDE as usize]];
                for (x, y, p) in pixels.enumerate_pixels() {
                    let light = p.0[..3].iter().map(|&c| i64::from(c) - i64::from(grey)).sum::<i64>();
                    if light < 0 { darker -= light } else { lighter += light }
                    let weight = p.0[..3].iter().map(|&c| c.abs_diff(grey)).max().unwrap_or(0).saturating_sub(3);
                    seen[usize::from(weight)] += 1;
                    let weight = f64::from(weight);
                    lines[0][x as usize] += weight;
                    lines[1][y as usize] += weight;
                }
                let all: f64 = lines[0].iter().sum();
                if all > most && (!is_found || moment == scene.best) {
                    (most, scene.best) = (all, moment);
                    // as bright as the brightest tenth of what is seen
                    let mut left = seen[4..].iter().sum::<u32>() / 10;
                    let bright = (4..256).rev().find(|&k| { let gone = left < seen[k]; left = left.saturating_sub(seen[k]); gone }).unwrap_or(4);
                    scene.gain = (70. / bright as f32).clamp(1., 2.6);
                }
                let mut own_box = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
                for (k, lines) in lines.iter().enumerate().filter(|_| all >= 1.) {
                    let edge = |part: f64| {
                        let mut sum = 0.;
                        lines.iter().position(|line| { sum += line; sum >= all * part }).unwrap_or(0) as f32
                    };
                    own_box[k] = edge(0.03);
                    own_box[k + 2] = edge(0.97) + 1.;
                }
                boxes.push((all, own_box));
            }
            boxes.retain(|one| one.0 >= 1.);
            // a few leaves far apart: those of the best moment are enough
            if is_few {
                boxes.retain(|one| one.0 == most);
            }
            for (_, one) in &boxes {
                for k in 0..2 {
                    boxed[k] = boxed[k].min(one[k]);
                    boxed[k + 2] = boxed[k + 2].max(one[k + 2]);
                }
            }
            let tone = scene.tone;
            if darker > lighter * 2 && tone < DAY {
                scene.tone += 1;
            }
            match scene.tone {
                DAY => scene.gain = 1.,
                1 => scene.gain = 64. / 26.,
                _ => {}
            }
            turn += 1;
            if most < 1. || turn > 5 || is_found && tone == scene.tone {
                break;
            }
            if tone != scene.tone {
                continue;
            }
            let unit = 2. * scene.half / SIDE as f32;
            let x = (boxed[0] + boxed[2]) * 0.5 - SIDE as f32 * 0.5;
            let y = SIDE as f32 * 0.5 - (boxed[1] + boxed[3]) * 0.5;
            scene.middle += (right * x + up * y) * unit;
            scene.half = ((boxed[2] - boxed[0]).max(boxed[3] - boxed[1]) * 0.5 * unit * 1.15).max(own * 0.1).max(whole * if is_few { 0.6 } else { 0.3 }).max(0.3);
        }
        if let Some((bone, _)) = scene.leader {
            // the middle was found with the eye going along since the beginning
            let gone = place_of(scene, bone, scene.best) - place_of(scene, bone, BEGIN);
            scene.middle += gone;
            scene.leader = Some((bone, place_of(scene, bone, scene.best)));
        }
        Ok(())
    }

    /// `is_seen`: with the paving and the light of the picture; else over plain grey, to be measured.
    fn shoot(&mut self, scene: &Scene, seconds: f32, is_seen: bool) -> Result<RgbaImage, String> {
        let toward = Vec3::new(0., PITCH.sin(), PITCH.cos());
        let distance = scene.half / (VIEW * 0.5).tan();
        let gone = scene.leader.map_or(Vec3::ZERO, |(bone, from)| basis(scene.worlds(seconds).get(bone).copied().unwrap_or_default().transform_point3(Vec3::ZERO)) - from);
        let middle = scene.middle + gone;
        let eye = middle + toward * distance;
        let view = Mat4::look_at_rh(eye, middle, Vec3::Y);
        let projection = Mat4::perspective_rh(VIEW, 1., distance * 0.05, distance * 6. + 60.) * view;
        let mut c = Camera::zeroed();
        c.view = projection.to_cols_array_2d();
        c.shadow = Mat4::IDENTITY.to_cols_array_2d();
        c.eye = eye.extend(seconds).to_array();
        let day = scene.lamps.is_empty();
        c.ambient = if scene.tone == DAY { [0.6, 0.62, 0.66, 1.] } else if day { [0.33, 0.39, 0.52, 1.] } else { [0.17, 0.2, 0.28, 1.] };
        c.colors = if scene.tone == DAY { [[0.95, 0.9, 0.78, 1.], [0.2, 0.22, 0.26, 1.], [0.; 4]] } else if day { [[0.5, 0.52, 0.56, 1.], [0.08, 0.1, 0.16, 1.], [0.; 4]] } else { [[0.12, 0.15, 0.23, 1.], [0.; 4], [0.; 4]] };
        if is_seen && day {
            // the paving stays as light as it is without the longer exposure
            c.ambient = c.ambient.map(|part| part / scene.gain);
            c.colors = c.colors.map(|color| color.map(|part| part / scene.gain));
        }
        c.specular = c.colors[0].map(|part| part * 0.8);
        c.directions = [Vec3::new(-0.35, 0.62, -0.62), Vec3::new(0.8, 0.4, 0.4), Vec3::NEG_Z].map(|v| v.normalize().extend(0.).to_array());
        c.environment = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
        let camera = buffer(&self.device, BufferUsages::UNIFORM, bytemuck::bytes_of(&c));
        let lights = buffer(&self.device, BufferUsages::STORAGE, bytemuck::cast_slice(&scene.lights(seconds)));
        let palette = scene.palette(seconds);
        let bones: Vec<_> = palette.iter().take(256).map(Mat4::to_cols_array).collect();
        let depth_uniform = buffer(&self.device, BufferUsages::UNIFORM, bytemuck::bytes_of(&projection.inverse().to_cols_array()));
        let pipelines: Vec<_> = scene.emitters.iter().map(|emitter| self.effect_pipeline(emitter.blend)).collect();
        let mut counts = Vec::new();
        for emitter in &scene.emitters {
            let cards = scene.cards(emitter, seconds);
            self.queue.write_buffer(&emitter.cards, 0, bytemuck::cast_slice(&cards));
            self.queue.write_buffer(&emitter.uniform, 0, bytemuck::bytes_of(&scene.uniform(emitter, seconds)));
            counts.push(cards.len() as u32);
        }
        self.kit();
        let kit = self.effects.as_ref().unwrap();
        let mut lie = [[0f32; 4]; 6];
        lie[..4].copy_from_slice(&Mat4::from_translation(Vec3::Y * scene.ground).to_cols_array_2d());
        lie[5] = [1.; 4];
        self.queue.write_buffer(&kit.height, 0, bytemuck::cast_slice(&lie));
        for draw in scene.solid.iter().flat_map(|solid| &solid.draws) {
            self.queue.write_buffer(&draw.factors, 0, bytemuck::bytes_of(&scene.follow(draw, seconds)));
        }
        self.queue.write_buffer(&kit.bones, 0, bytemuck::cast_slice(&bones));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let target = self.target.create_view(&Default::default());
        let clear = if is_seen { 0. } else { f64::from(GREY[scene.tone]) / 255. };
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations { load: LoadOp::Clear(Color { r: clear, g: clear, b: clear, a: 1. }), store: StoreOp::Store },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &kit.depth,
                    depth_ops: Some(Operations { load: LoadOp::Clear(1.), store: StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            let paving = kit.paving.iter().map(|paving| (paving, &kit.height, &self.bones)).filter(|_| is_seen);
            for (model, place, bones) in paving.chain(scene.solid.iter().map(|solid| (solid, &self.identity, &kit.bones))) {
                self.put(&mut pass, model, place, &camera, bones, &lights);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment { view: &target, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Load, store: StoreOp::Store } })],
                ..Default::default()
            });
            let bind = |k: usize, entries: &[BindGroupEntry<'_>]| self.device.create_bind_group(&BindGroupDescriptor { label: None, layout: &kit.layouts[k], entries });
            pass.set_bind_group(0, &bind(0, &[BindGroupEntry { binding: 0, resource: camera.as_entire_binding() }]), &[]);
            pass.set_bind_group(2, &bind(2, &[BindGroupEntry { binding: 0, resource: self.bones.as_entire_binding() }]), &[]);
            let depth = [
                BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&kit.depth) },
                BindGroupEntry { binding: 1, resource: depth_uniform.as_entire_binding() },
            ];
            pass.set_bind_group(3, &bind(3, &depth), &[]);
            for ((emitter, pipeline), count) in scene.emitters.iter().zip(&pipelines).zip(counts) {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(1, &emitter.group, &[]);
                pass.set_vertex_buffer(0, emitter.cards.slice(..));
                pass.draw(0..6, 0..count);
            }
        }
        self.read(encoder)
    }

    /// An effect so many seconds after the moment there is most to see of it.
    pub fn effect(&mut self, path: &str, seconds: f32, size: u32) -> Result<RgbaImage, String> {
        // one may be playing under the mouse and another in the details
        let scene = match self.scenes.iter().position(|scene| scene.path == path) {
            Some(place) => self.scenes.remove(place),
            None => self.scene(path)?,
        };
        let pixels = self.shoot(&scene, scene.best + seconds, true);
        // the light of a lamp is all there is to see of it: a longer exposure; an evening one, too, is seen on a small card
        let gain = match scene.tone {
            _ if scene.emitters.is_empty() && scene.solid.is_none() => 2.7,
            DAY => 1.15,
            _ => scene.gain * 1.45,
        };
        self.scenes.truncate(3);
        self.scenes.insert(0, scene);
        let mut pixels = pixels?;
        // the corners go dark, as the paving has no end
        for (x, y, p) in pixels.enumerate_pixels_mut() {
            let part = |v: u32| (v as f32 + 0.5) / SIDE as f32 * 2. - 1.;
            let dark = gain * (1. - 0.32 * (part(x).powi(2) + part(y).powi(2)));
            p.0[..3].iter_mut().for_each(|c| *c = (f32::from(*c) * dark).min(255.) as u8);
            p.0[3] = 255;
        }
        Ok(if size == SIDE { pixels } else { image::imageops::resize(&pixels, size, size, image::imageops::FilterType::Triangle) })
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
