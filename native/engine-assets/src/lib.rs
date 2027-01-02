use glam::{Mat4, Vec2, Vec3, Vec4};
use std::{
    hash::{Hash, Hasher},
    marker::PhantomData,
    sync::Arc,
};

pub const TANK_FIELD_ASSET_SCHEMA_REVISION: u32 = 48;

// Non-bone animation targets occupy disjoint high ranges.  M3 animation ids
// remain resolved in the importer; the renderer only sees normalized target
// identities and never needs to inspect STC/STS sections directly.
pub const PARTICLE_EMISSION_RATE_TARGET_BASE: u32 = 0x4000_0000;
pub const PARTICLE_SPEED_MIN_TARGET_BASE: u32 = 0x4100_0000;
pub const PARTICLE_SPEED_MAX_TARGET_BASE: u32 = 0x4200_0000;
// Standard-material LAYR animation targets. The low 20 bits encode
// MATM material slot * 16 + normalized renderer layer slot. Keeping each
// property in a separate range lets the renderer sample UV/material STC data
// without exposing raw M3 section ids.
pub const MATERIAL_UV_OFFSET_TARGET_BASE: u32 = 0x5000_0000;
pub const MATERIAL_UV_TILING_TARGET_BASE: u32 = 0x5100_0000;
pub const MATERIAL_UV_ANGLE_TARGET_BASE: u32 = 0x5200_0000;
pub const MATERIAL_ALPHA_FACTOR_TARGET_BASE: u32 = 0x5300_0000;
pub const MATERIAL_COLOR_MULTIPLY_TARGET_BASE: u32 = 0x5400_0000;
pub const MATERIAL_COLOR_ADD_TARGET_BASE: u32 = 0x5500_0000;
// Normalized MADD semantic used only for source_family == 12. Retail's
// team-colour UI card graph multiplies its sampled RGB by the owning player's
// team colour and takes coverage from the same texture's alpha channel.
pub const MATERIAL_ADDITIONAL_BUFFER_TEAM_COLOR_MULTIPLY: u32 = 0x4000_0000;
// Normalized MADD semantic for single-resource intensity cards. Their DDS
// alpha is intentionally opaque; the compiled graph derives both colour and
// coverage from the contrast-adjusted RGB sample.
pub const MATERIAL_ADDITIONAL_BUFFER_PRIMARY_RGB_COVERAGE: u32 = 0x2000_0000;
// Normalized terrain-material semantic used only for source_family == 4.
// Retail TER_ can point at a LAYR whose image reference is completely absent;
// that is distinct from the Heaven/Hell TER_ layer which carries an authored
// image reference. Keep the distinction without widening MaterialAsset.
pub const MATERIAL_ADDITIONAL_TERRAIN_NO_IMAGE_REFERENCE: u32 = 0x8000_0000;

/// Typed asset handle.
///
/// The trait implementations are manual on purpose: deriving `Copy`, `Eq` or
/// `Hash` for a generic handle can introduce unnecessary trait bounds on `T`.
/// A handle only compares/hashes its numeric identity and never owns a `T`.
#[derive(Debug)]
pub struct Handle<T> {
    pub index: u32,
    pub generation: u32,
    marker: PhantomData<fn() -> T>,
}

impl<T> Copy for Handle<T> {}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.generation == other.generation
    }
}

impl<T> Eq for Handle<T> {}

impl<T> Hash for Handle<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.index.hash(state);
        self.generation.hash(state);
    }
}

impl<T> Handle<T> {
    pub const fn new(index: u32, generation: u32) -> Self {
        Self {
            index,
            generation,
            marker: PhantomData,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MeshVertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub tangent: Vec4,
    pub uv: [Vec2; 4],
    /// Authored M3 vertex RGBA, normalized to 0..1. Models without the
    /// vertex-colour stream use white so material multiplication is neutral.
    pub color: Vec4,
    pub bone_indices: [u16; 4],
    pub bone_weights: [f32; 4],
}

#[derive(Debug, Clone)]
pub struct MeshAsset {
    pub vertices: Arc<[MeshVertex]>,
    pub indices: Arc<[u32]>,
    pub submeshes: Arc<[Submesh]>,
}

#[derive(Debug, Clone, Copy)]
pub struct Submesh {
    pub first_index: u32,
    pub index_count: u32,
    pub material_slot: u16,
    /// The slot that the model's own batch names. It is another one than
    /// `material_slot` for the passes that a composite material was taken apart
    /// into: what is laid over a material goes over the whole composite.
    pub authored_slot: u16,
    /// Source M3 REGN index. A region can be split into several BAT_ passes;
    /// retaining this identity lets topology consumers reconstruct contours
    /// across those material batches. Synthetic terrain/PROJ geometry uses
    /// `u32::MAX`.
    pub source_region: u32,
    /// True for runtime-expanded M3 PROJ geometry. PROJ entries are projected
    /// decals/splats, not ordinary opaque mesh surfaces; generic mesh renderers
    /// must defer them until they have a projection/decal pass.
    pub is_projection: bool,
}

#[derive(Debug, Clone)]
pub struct Bone {
    /// Native BONE name. M3A companions are not required to keep the base
    /// model's numeric bone order, so animation tracks must be joined by this
    /// authored identity rather than by array index.
    pub name: Arc<str>,
    pub parent: Option<u16>,
    pub rest_local: Mat4,
    /// Native BONE visibility reference initial value. HotS uses this together
    /// with the animated visibility channel to enable/disable attachment and
    /// variant geometry (weapon trails, props, skin meshes) without swapping
    /// the whole M3.
    pub visible: bool,
}

#[derive(Debug, Clone)]
pub struct SkeletonAsset {
    pub bones: Arc<[Bone]>,
    pub inverse_bind: Arc<[Mat4]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnimationTargetId(pub u32);

#[derive(Debug, Clone)]
pub struct AnimationClip {
    pub name: Arc<str>,
    pub duration_seconds: f32,
    pub tracks: Arc<[AnimationTrack]>,
}

#[derive(Debug, Clone)]
pub struct AnimationTrack {
    pub target: AnimationTargetId,
    pub property: AnimatedProperty,
    pub times: Arc<[f32]>,
    pub values: Arc<[Vec4]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimatedProperty {
    Translation,
    Rotation,
    Scale,
    Visibility,
    Scalar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureSemantic {
    Diffuse,
    Decal,
    Specular,
    Gloss,
    Emissive,
    Emissive2,
    Environment,
    EnvironmentMask,
    AlphaMask,
    AlphaMask2,
    Normal,
    Height,
    LightMap,
    AmbientOcclusion,
    NormalBlendMask,
    NormalBlendNormal,
    Resource,
}

#[derive(Debug, Clone)]
pub struct TextureSlot {
    pub semantic: TextureSemantic,
    pub logical_path: Arc<str>,
    pub uv_set: u8,
    pub channel: u8,
    pub alpha_factor: f32,
    // Native copy of the M3 LAYR render semantics. These fields are resolved by
    // the importer so the renderer does not need to inspect M3 section bytes.
    pub flags: u32,
    pub color_multiply: f32,
    pub color_add: f32,
    pub uv_offset: Vec2,
    pub uv_angle: f32,
    pub uv_tiling: Vec2,
    pub flipbook_rows: u16,
    pub flipbook_columns: u16,
    pub flipbook_frame: u16,
    /// LAYR constant-colour source. When flags bit 0x400 is set the retail
    /// material layer uses this authored colour instead of sampling a bitmap.
    pub constant_color: Vec4,
    /// LAYR Fresnel mode: 0=disabled, 1=edge Fresnel, 2=inverted Fresnel.
    pub fresnel_type: u8,
    pub fresnel_exponent: f32,
    pub fresnel_min: f32,
    pub fresnel_max_offset: f32,
    /// Preserved v25+ authored mask for later local-transform Fresnel parity.
    pub fresnel_inverted_mask: Vec3,
}

#[derive(Debug, Clone)]
pub struct MaterialAsset {
    pub layers: Arc<[TextureSlot]>,
    pub source_family: u8,
    pub graph_data: Arc<[u8]>,
    pub blend_mode: u8,
    /// MAT_ layer combination modes. Keeping them in the normalized asset
    /// avoids replacing native HotS emissive/team-color semantics with a
    /// renderer-side default operation.
    pub layer_operation: u8,
    pub emissive_operation: u8,
    pub emissive2_operation: u8,
    /// Raw standard-material render flags (MAT_.flags). Non-standard material
    /// families use zero until their family-specific render flags are mapped.
    pub render_flags: u32,
    /// MAT_.additionalFlags. Bit 0x1 is authored useDepthBlendFalloff.
    /// Keep this distinct from render_flags: retail uses both to decide
    /// whether particle soft-depth blending is active.
    pub additional_flags: u32,
    /// MAT_.depthBlendFalloff in world units. Retail particle shaders divide
    /// the scene-vs-particle depth gap by this authored value.
    pub depth_blend_falloff: f32,
    pub cutout: f32,
    pub two_sided: bool,
    /// MAT_ flags 0x1/0x2. Keeping these as normalized engine semantics is
    /// important for foliage/cliffs where colour variation lives per vertex.
    pub use_vertex_color: bool,
    pub use_vertex_alpha: bool,
    /// MAT_ specular exponent.
    pub specularity: f32,
    /// MAT_ specular scalar (native field immediately before EmissiveMultiplier).
    /// Retail material PS multiplies the sampled packed specular RGB by this
    /// authored value; dropping it made many stone/metal materials uniformly
    /// too shiny.
    pub specular_multiplier: f32,
    pub emissive_multiplier: f32,
}

#[derive(Debug, Clone)]
pub struct ParticleEmitterAsset {
    /// Original PAR_ array index. Animation targets are keyed by this stable
    /// source index even when an unsupported material causes a neighboring
    /// emitter to be skipped during normalization.
    pub source_index: u16,
    pub bone_index: u16,
    pub material: Handle<MaterialAsset>,
    pub max_particles: u32,
    pub emission_rate: f32,
    /// Default value of PAR_.emit_count. Zero-rate emitters use this for
    /// authored one-shot/simulate-init bursts instead of being discarded.
    pub emission_count: i16,
    /// PAR_ additional_flags.world_space. Retained for the runtime so moving
    /// emitters can stop dragging already-spawned particles in later slices.
    pub world_space: bool,
    /// PAR_ flags.simulate_init. This is safe to preview for static scenery: it
    /// requests an initialization burst without turning attack/death emitters
    /// into permanently looping map effects.
    pub simulate_init: bool,
    pub speed: [f32; 2],
    pub emission_angles: [f32; 2],
    pub emission_spreads: [f32; 2],
    pub lifespan: [f32; 2],
    pub randomize_speed: bool,
    pub randomize_lifespan: bool,
    pub randomize_size: bool,
    pub randomize_color: bool,
    pub acceleration: Vec3,
    pub drag: f32,
    pub area_type: u32,
    pub emission_type: u32,
    pub area_size: Vec3,
    pub area_radius: f32,
    pub sizes: [Vec3; 2],
    pub colors: [Vec4; 6],
    pub color_middle: f32,
    pub alpha_middle: f32,
    pub size_middle: f32,
    pub atlas_columns: u16,
    pub atlas_rows: u16,
    pub atlas_frames: [u8; 4],
    pub phase1_length: f32,
    pub particle_type: u32,
    pub length_width_ratio: f32,
    pub flags: u32,
}

#[derive(Debug, Clone)]
pub struct RibbonEmitterAsset {
    /// Original RIB_ array index; the curves are keyed by it.
    pub source_index: u16,
    /// Whether it is being drawn out while no clip says otherwise.
    pub active: bool,
    pub bone_index: u16,
    pub material: Handle<MaterialAsset>,
    pub speed: f32,
    pub lifespan: f32,
    pub gravity: f32,
    pub size: Vec3,
    pub colors: [Vec4; 3],
    pub ribbon_type: u32,
    pub divisions: f32,
    pub sides: u32,
    pub length: f32,
    pub flags: u32,
}

#[derive(Debug, Clone)]
pub struct LightAsset {
    pub light_type: u16,
    pub bone_index: u16,
    pub flags: u32,
    pub color: Vec3,
    pub intensity: f32,
    pub specular_color: Vec3,
    pub specular_intensity: f32,
    pub attenuation_near: f32,
    pub attenuation_far: f32,
    pub hot_spot: f32,
    pub falloff: f32,
}

#[derive(Debug, Clone)]
pub enum EffectAsset {
    Particle(ParticleEmitterAsset),
    Ribbon(RibbonEmitterAsset),
    Light(LightAsset),
}

#[derive(Debug, Clone)]
pub struct AttachmentPointAsset {
    /// Authored M3 attachment name (for example Ref_Origin/Ref_Target).
    pub name: Arc<str>,
    /// Bone whose rest/animated transform defines the attachment socket.
    pub bone_index: u16,
}

#[derive(Debug, Clone)]
pub struct ModelAsset {
    pub meshes: Arc<[Handle<MeshAsset>]>,
    pub skeleton: Option<Handle<SkeletonAsset>>,
    pub materials: Arc<[Handle<MaterialAsset>]>,
    pub animations: Arc<[Handle<AnimationClip>]>,
    pub effects: Arc<[Handle<EffectAsset>]>,
    /// Native M3 ATT_ sockets. Child actors must be hosted on these instead of
    /// blindly inheriting the parent model origin.
    pub attachments: Arc<[AttachmentPointAsset]>,
}

#[derive(Debug, Clone)]
pub struct TerrainAsset {
    pub mesh: MeshAsset,
    pub width: u32,
    pub height: u32,
    pub world_bounds: [f32; 4],
    pub source_texture_ids: Arc<[Arc<str>]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapActorKind {
    Unit,
    Doodad,
    Point,
}

#[derive(Debug, Clone)]
pub struct MapActorInstance {
    pub source_id: u64,
    pub kind: MapActorKind,
    pub actor_id: Arc<str>,
    pub transform: Mat4,
    /// Optional common runtime root for authored composite visuals.  Map
    /// actors normally use `transform` itself; generated CActorQuad segments
    /// retain their shared actor root here so relocating the visual does not
    /// cancel each segment's authored local offset.
    pub runtime_root_transform: Option<Mat4>,
    pub tint_color: [f32; 4],
    pub variation: u32,
    /// Authored visual team colour. This is separate from `owner`: neutral
    /// map doodads frequently use TeamColor=11/12 without gameplay ownership.
    pub team_color: u32,
    pub owner: u32,
}

#[derive(Debug, Clone)]
pub struct WaterSurface {
    pub material_id: Arc<str>,
    pub bounds: [f32; 4],
    pub height: f32,
}

#[derive(Debug, Clone)]
pub struct MapAsset {
    pub terrain: TerrainAsset,
    pub actors: Arc<[MapActorInstance]>,
    pub water: Arc<[WaterSurface]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Residency {
    Unloaded,
    BlobReady,
    Decoded,
    CpuReady,
    GpuReady,
    Failed,
}

#[derive(Debug)]
pub struct AssetStore<T> {
    entries: Vec<Option<Arc<T>>>,
    generations: Vec<u32>,
}

impl<T> Default for AssetStore<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            generations: Vec::new(),
        }
    }
}

impl<T> AssetStore<T> {
    pub fn insert(&mut self, asset: T) -> Handle<T> {
        let index = self.entries.len() as u32;
        self.entries.push(Some(Arc::new(asset)));
        self.generations.push(0);
        Handle::new(index, 0)
    }

    pub fn get(&self, handle: &Handle<T>) -> Option<Arc<T>> {
        (self.generations.get(handle.index as usize) == Some(&handle.generation))
            .then(|| self.entries.get(handle.index as usize)?.as_ref().cloned())
            .flatten()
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
