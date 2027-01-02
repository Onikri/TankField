pub use engine_assets;
pub mod actor_script;
pub mod clips;
pub mod color_map;
pub mod covers;
pub mod effect_graph;
pub mod gameplay_catalog;
pub mod dxbc;
pub mod dxbc_material;
mod light_info;
mod madd_parameters;
pub mod rail_material;
pub mod shader_cache;
use engine_assets::{
    AnimatedProperty, AnimationClip, AnimationTargetId, AnimationTrack, AssetStore,
    AttachmentPointAsset, Bone, EffectAsset, Handle, LightAsset, MapActorInstance, MapActorKind,
    MapAsset, MaterialAsset, MeshAsset, MeshVertex, ModelAsset, ParticleEmitterAsset, Residency,
    RibbonEmitterAsset, SkeletonAsset, Submesh, TerrainAsset, TextureSemantic, TextureSlot,
    WaterSurface, MATERIAL_ADDITIONAL_BUFFER_PRIMARY_RGB_COVERAGE,
    MATERIAL_ADDITIONAL_BUFFER_TEAM_COLOR_MULTIPLY, MATERIAL_ADDITIONAL_TERRAIN_NO_IMAGE_REFERENCE,
    MATERIAL_ALPHA_FACTOR_TARGET_BASE, MATERIAL_COLOR_ADD_TARGET_BASE,
    MATERIAL_COLOR_MULTIPLY_TARGET_BASE, MATERIAL_UV_ANGLE_TARGET_BASE,
    MATERIAL_UV_OFFSET_TARGET_BASE, MATERIAL_UV_TILING_TARGET_BASE,
    PARTICLE_EMISSION_RATE_TARGET_BASE, PARTICLE_SPEED_MAX_TARGET_BASE,
    PARTICLE_SPEED_MIN_TARGET_BASE,
};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use hots_formats::{
    stormmap::{
        PlacedObject, PlacedObjectKind, TerrainCellFlags, TerrainCliffLevels, TerrainDocument,
        WaterRegion,
    },
    FormatError, M3Document, SectionIndex, SectionReference, SectionView,
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};
use thiserror::Error;

// Compile-time schema sentinel. If Cargo ever reuses stale engine-assets metadata,
// this fails with one clear API error instead of a cascade of TextureSlot errors.
const _: [(); 48] = [(); engine_assets::TANK_FIELD_ASSET_SCHEMA_REVISION as usize];

/// Complete CPU-side result of the normalization stage. It owns no CASC or GPU
/// handles; all payloads are immutable engine assets.
pub struct ImportedModel {
    pub asset: ModelAsset,
    pub meshes: AssetStore<MeshAsset>,
    pub skeletons: AssetStore<SkeletonAsset>,
    pub materials: AssetStore<MaterialAsset>,
    pub animations: AssetStore<AnimationClip>,
    pub effects: AssetStore<EffectAsset>,
    pub residency: Residency,
}

pub struct ModelImporter;

pub struct MapImporter;

/// One of the four light setups the light region texture of a map blends. The
/// light directions are the same in all of them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LightSetupParameters {
    pub ambient_color: [f32; 3],
    /// Key specular colour and its multiplier. The two stay apart: the engine
    /// blends them separately for the light of a whole object.
    pub specular: [f32; 4],
    /// Key, Fill, Back diffuse colour and multiplier.
    pub directional: [[f32; 4]; 3],
    pub fog_color: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct TerrainLightingParameters {
    pub ambient_color: [f32; 3],
    /// CLight ToD ambient-environment multiplier. Kept separate from the flat
    /// ambient RGB because retail also has an ambient-environment/lighting-region path.
    pub ambient_environment_multiplier: f32,
    /// Retail CLight has three simultaneous directional lights: Key, Fill and
    /// Back. Colors remain in the authored shader space and are multiplied by
    /// each DirectionalLight ColorMultiplier before upload.
    pub directional_colors: [[f32; 3]; 3],
    /// Surface-to-light directions converted from HotS Z-up coordinates to the
    /// renderer Y-up basis. Index order is Key, Fill, Back.
    pub directional_directions: [[f32; 3]; 3],
    pub directional_multipliers: [f32; 3],
    pub directional_enabled: [bool; 3],
    /// `CLight` light setups of the map's light regions; the R, G, B and A
    /// channels of its `LightingMap.tga` weigh setups 0 to 3.
    pub light_setups: [LightSetupParameters; 4],
    /// Map rectangle the light region texture covers: [min_x, min_y,
    /// 1 / width, 1 / height] in authored StormMap XY.
    pub light_region_world: [f32; 4],
    /// The map has a light region texture.
    pub light_regions: bool,
    /// Final shader-space Key specular RGB. Retail lighting.fx does NOT use
    /// the Key diffuse color for specular; it consumes p_vSpecColorSpecularity.rgb.
    pub key_specular_color: [f32; 3],
    /// Retail PSMaterial.fx transforms both the normal and EyeToVertex with
    /// p_mEnvironmentMapTransform before generating cubic/spherical reflection
    /// coordinates. Stored as three float4 rows because the captured shader
    /// constant is a row-major float3x4.
    pub environment_map_transform: [[f32; 4]; 3],
    pub fog_color: [f32; 3],
    pub fog_density: f32,
    pub fog_falloff: f32,
    pub fog_starting_height: f32,
    pub fog_enabled: bool,
    /// CLight ToD HDR operator (0=Reinhard .. 4=Filmic).
    pub hdr_operator: u32,
    pub hdr_exposure: f32,
    pub hdr_bloom_threshold: f32,
    pub hdr_white_point: f32,
    /// Colour grading: the table the tone mapping pass ends with.
    pub color_map: color_map::ColorMapParameters,
    /// Retail terrain Blinn exponent from CLight Param[TerrainSpecularExp].
    pub terrain_specular_exp: f32,
    pub terrain_hdr_diffuse: f32,
    pub terrain_hdr_specular: f32,
    /// SLightInfo default is 0.05 when the active CLight does not override it.
    pub shadow_penumbra_size: f32,
}

impl Default for TerrainLightingParameters {
    fn default() -> Self {
        Self {
            ambient_color: [0.58, 0.58, 0.58],
            ambient_environment_multiplier: 1.0,
            directional_colors: [[0.42, 0.42, 0.42], [0.0; 3], [0.0; 3]],
            directional_directions: [[-0.35, 0.85, 0.30], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            directional_multipliers: [1.0, 0.0, 0.0],
            directional_enabled: [true, false, false],
            light_setups: [LightSetupParameters::default(); 4],
            light_region_world: [0.0; 4],
            light_regions: false,
            key_specular_color: [1.0, 1.0, 1.0],
            environment_map_transform: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
            fog_color: [0.02, 0.01, 0.05],
            fog_density: 0.0,
            fog_falloff: 0.2,
            fog_starting_height: 0.0,
            fog_enabled: false,
            hdr_operator: 4,
            hdr_exposure: 1.0,
            hdr_bloom_threshold: 1.0,
            hdr_white_point: 2.0,
            color_map: color_map::ColorMapParameters::default(),
            terrain_specular_exp: 100.0,
            terrain_hdr_diffuse: 1.0,
            terrain_hdr_specular: 1.0,
            shadow_penumbra_size: 0.05,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WaterRenderParameters {
    pub color: [f32; 4],
    pub uv_rate: [f32; 2],
    pub tiling_freq: [f32; 4],
    pub scroll_vectors: [f32; 4],
    pub uv_rotate: f32,
    pub specularity: f32,
    pub specular_scaler: f32,
    pub reflection_distortion: f32,
    pub refraction_distortion: f32,
    pub min_reflection: f32,
    pub reflectivity_power: f32,
    pub texture_key: Arc<str>,
    pub reflection_cube_map: Arc<str>,
    pub receive_shadows: bool,
}

impl Default for WaterRenderParameters {
    fn default() -> Self {
        Self {
            color: [0.0, 0.235294, 0.239216, 0.337],
            uv_rate: [-0.000031, -0.001],
            tiling_freq: [0.125, 0.125, 0.125, 0.125],
            scroll_vectors: [0.03, 0.03, -0.03, -0.03],
            uv_rotate: 0.0,
            specularity: 73.6,
            specular_scaler: 0.05,
            reflection_distortion: 0.184,
            refraction_distortion: 0.02,
            min_reflection: 0.193,
            reflectivity_power: 8.0,
            texture_key: Arc::from("Assets/Textures/DefaultWater.dds"),
            reflection_cube_map: Arc::from(""),
            receive_shadows: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedMapActor {
    pub instance: MapActorInstance,
    pub actor_id: Arc<str>,
    pub model_id: Arc<str>,
    pub virtual_model_path: Arc<str>,
    /// Nearest visual actor that created/hosts this actor. Keeping this
    /// relationship lets the renderer apply HostSiteOps/ATT_ sockets to
    /// persistent child visuals such as Core shields instead of collapsing
    /// every created actor onto the StormMap root origin.
    pub host_actor_id: Option<Arc<str>>,
    pub host_model_id: Option<Arc<str>>,
}

impl ResolvedMapActor {
    /// Retail's canonical `CModel id="Invisible"` is an authored signal/ref
    /// host, not drawable geometry.  Keep this exact catalog identity distinct
    /// from missing or malformed M3 data so gameplay actor graphs can retain
    /// their engine semantics without allocating a renderer slot.
    pub fn is_authored_nonvisual(&self) -> bool {
        self.model_id.eq_ignore_ascii_case("Invisible")
    }
}

#[derive(Debug, Clone)]
pub struct TerrainObjectDefinition {
    pub model: Arc<str>,
    /// GameData stores the number of height-code grid vertices. The replaced
    /// height-field footprint therefore spans `across - 1` by `down - 1` cells.
    pub cells_across: u32,
    pub cells_down: u32,
}

#[derive(Debug, Clone)]
pub struct FootprintDefinition {
    pub id: Arc<str>,
    /// Top-to-bottom authored rows from CFootprint/Layers[index=Check].
    pub rows: Arc<[Arc<str>]>,
    pub bounds: [f32; 4],
    pub block_vision: bool,
    /// Native CFootprint placement layer used by the engine's shrub/brush
    /// visibility controller. This is deliberately separate from movement and
    /// line-of-sight blocking: shrub cells do not become collision obstacles.
    pub shrub_vision: bool,
}

#[derive(Debug, Clone)]
pub struct UnitSpatialDefinition {
    pub unit_id: Arc<str>,
    pub footprint_id: Option<Arc<str>>,
    pub radius: f32,
    pub separation_radius: f32,
    pub sight: f32,
    pub speed: f32,
    pub acceleration: f32,
    pub turning_rate: f32,
    pub stationary_turning_rate: f32,
    /// Effective CActorUnit.AnimBlendTime after catalog inheritance. A
    /// negative value means the actor did not override the model default.
    pub animation_blend_time: f32,
    pub collide_mask: u32,
    pub collision_plane: u32,
    pub push_priority: u16,
    /// Authored decimal text of the numeric fields above (after inheritance and `$constant` aliases),
    /// so the simulation can convert it exactly as the engine does (decimal text -> 20.12 fixed,
    /// `hots_replay_core::catalog_value`) instead of going through `f32`. `None` when the effective
    /// value is an expression or the field is absent.
    pub text: UnitSpatialText,
}

#[derive(Debug, Clone, Default)]
pub struct UnitSpatialText {
    pub radius: Option<Arc<str>>,
    pub separation_radius: Option<Arc<str>>,
    pub sight: Option<Arc<str>>,
    pub speed: Option<Arc<str>>,
    pub acceleration: Option<Arc<str>>,
    pub deceleration: Option<Arc<str>>,
    pub lateral_acceleration: Option<Arc<str>>,
    pub turning_rate: Option<Arc<str>>,
    pub stationary_turning_rate: Option<Arc<str>>,
}

/// Catalog family that emits a runtime actor event.  The renderer keeps this
/// distinction because ability cast events and effect execution events happen
/// at different points in the deterministic simulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameplayActorEventDomain {
    Ability,
    Effect,
    Behavior,
}

/// Authored `At ...` selector attached to an actor event.  `Default` is kept
/// distinct: the SC2 actor runtime resolves it from the event domain and the
/// creating actor, so flattening it to Target or Caster during import would
/// lose information used by inherited CActorAction records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameplayActorEventAnchor {
    Default,
    Caster,
    Target,
    Effect,
}

/// One visual actor creation edge driven by retail ActorData.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameplayActorEventAction {
    Create,
    Stop,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameplayActorEventBinding {
    pub action: GameplayActorEventAction,
    /// Token-expanded ActorData Send, including animation/bracket identity and
    /// options. `Stop` is a routing category, not an instruction to Destroy:
    /// AnimBracketStop must close its named bracket before AfterClosing rules.
    pub message: Arc<str>,
    pub domain: GameplayActorEventDomain,
    pub event_id: Arc<str>,
    pub phase: Arc<str>,
    pub actor_id: Arc<str>,
    /// Present when `Create ChildActor` was sent by another visual actor.  It
    /// lets the runtime resolve HostSiteOps against the caster/host M3 instead
    /// of silently dropping an authored hand, weapon or attachment socket.
    pub host_actor_id: Option<Arc<str>>,
    pub anchor: GameplayActorEventAnchor,
    /// Retail engine default used only when the event has no explicit `At`
    /// selector. TargetOn ranges live on the caster; cursor splats live on the
    /// target point; directional/custom guide actors live on the caster and
    /// rotate toward the target.
    pub default_anchor: GameplayActorEventAnchor,
    pub validator_ids: Arc<[Arc<str>]>,
    /// Exact finite actor lifetime when ActorData schedules a terminal timer.
    /// One-shot models without an explicit timer keep `None`; their imported
    /// M3 animation interval is the authority at render time.
    pub explicit_duration: Option<f32>,
    pub one_shot: bool,
}

/// One native segment template of a `CActorQuad`. The three model actors are
/// distinct retail assets. Their authored height fields are maximum physical
/// heights: launch/impact cap the ends, while the center actor is repeated to
/// tile the remaining span.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameplayActorQuadSegmentRole {
    Launch,
    Center,
    Impact,
}

/// Authored `CActorTriangle` geometry. `Height` and `Angle` define the exact
/// analytical triangle; the imported model supplies only its projection card
/// and material graph.
#[derive(Debug, Clone, PartialEq)]
pub struct GameplayActorTriangleDefinition {
    pub height: f32,
    pub half_width: f32,
    pub angle_scale: f32,
    pub angle_anim_props: Arc<str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameplayActorQuadSegment {
    pub role: GameplayActorQuadSegmentRole,
    pub actor_id: Arc<str>,
    pub height_weight: f32,
}

/// Authored non-uniform actor scale driven by an actor signal. Charge guides
/// use this rather than changing ability range or substituting another mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct GameplayActorScaleTransition {
    pub scale: [f32; 3],
    pub duration: f32,
    pub validator_ids: Arc<[Arc<str>]>,
    pub negated_validator_ids: Arc<[Arc<str>]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameplayActorQuadDefinition {
    pub actor_id: Arc<str>,
    pub quad: [f32; 4],
    pub width: f32,
    pub height: f32,
    pub segments: Arc<[GameplayActorQuadSegment]>,
    pub scale_transitions: Arc<[GameplayActorScaleTransition]>,
}

/// Static local part of an actor's authored `HostSiteOps` pipeline. Dynamic
/// subjects such as cursor/target selection remain the runtime anchor's
/// responsibility; catalog-local offsets and explicit rotations are exact
/// transforms and must be retained for compound guide actors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameplayActorSiteOpsDefinition {
    pub local_transform: Mat4,
    pub applied_operators: u32,
}

/// Actor-side endpoints used to adapt a simulation missile path to the
/// visible path authored by `CActorAction`.  The attachment query comes from
/// the exact SiteOp pipeline (normally `SOpOffsetLaunch`), while the local
/// transform retains catalog offsets such as a raised impact point.
#[derive(Debug, Clone, PartialEq)]
pub struct GameplayActorMissileSiteDefinition {
    pub local_transform: Mat4,
    pub attachment_query: Option<Arc<str>>,
    pub attachment_fallback: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameplayActorMissilePathDefinition {
    pub actor_id: Arc<str>,
    pub launch: GameplayActorMissileSiteDefinition,
    pub impact: GameplayActorMissileSiteDefinition,
}

/// Geometry owned by the retail guide-region actor which drives
/// `RegionSubject.*.AddedFirst/RemovedLast`. Coordinates remain in the actor's
/// authored XY plane: negative Y is the forward/down direction used by the
/// standard HotS directional guide actors.
#[derive(Debug, Clone, PartialEq)]
pub enum GameplayActorGuideRegionShape {
    Quad {
        quad: [f32; 4],
        width: f32,
        height: f32,
    },
    Polygon {
        vertices: Arc<[[f32; 2]]>,
        /// Exact zero-based triangle topology from CActorRegionPolygon
        /// IndexArray. Primitive quad/triangle actors expose the equivalent
        /// topology generated by their catalog contract.
        triangles: Arc<[[u32; 3]]>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameplayActorGuideRegionDefinition {
    pub actor_id: Arc<str>,
    pub shape: GameplayActorGuideRegionShape,
}

/// Exact CActorUnit animation message driven by an ability/effect event.
/// `animation_properties` is the retail AnimPlay property selector (for
/// example `Spell,B`), not a renderer-side clip-name guess.
#[derive(Debug, Clone, PartialEq)]
pub struct GameplayActorAnimationBinding {
    pub unit_id: Arc<str>,
    pub domain: GameplayActorEventDomain,
    pub event_id: Arc<str>,
    pub phase: Arc<str>,
    pub animation_name: Arc<str>,
    pub animation_properties: Arc<str>,
    /// Bracket OpenProps is followed by this looping ContentProps selector.
    /// Plain AnimPlay and bracket-close bindings leave it empty.
    pub continuation_properties: Option<Arc<str>>,
    /// Exact custom bracket blend-in for the first selected phase. When absent,
    /// the owning CActorUnit.AnimBlendTime remains authoritative.
    pub blend_in_seconds: Option<f32>,
    /// Exact ContentBlendIn used when OpenProps advances into ContentProps.
    pub continuation_blend_in_seconds: Option<f32>,
    /// Exact CloseBlendOut used while a terminal bracket phase returns to the
    /// ordinary locomotion/idle state.
    pub blend_out_seconds: Option<f32>,
    pub terminal: bool,
    pub validator_ids: Arc<[Arc<str>]>,
    pub negated_validator_ids: Arc<[Arc<str>]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameplayActorAnimationBracketDefinition {
    pub open_properties: Arc<str>,
    pub content_properties: Arc<str>,
    pub close_properties: Arc<str>,
    pub open_blend_in_seconds: Option<f32>,
    pub content_blend_in_seconds: Option<f32>,
    pub close_blend_in_seconds: Option<f32>,
    pub close_blend_out_seconds: Option<f32>,
}

/// Actor-local creation rule, not a CActorUnit ability animation. Conditions
/// and full Send remain available so unsupported guards/options are not
/// silently treated as unconditional/default animation playback.
#[derive(Debug, Clone, PartialEq)]
pub struct GameplayActorCreationBracket {
    pub name: Arc<str>,
    pub terms: Arc<str>,
    pub message: Arc<str>,
    pub definition: GameplayActorAnimationBracketDefinition,
    pub destroy_after_closing: bool,
}

#[derive(Default)]
pub struct CatalogResolver {
    // Catalog links are case-insensitive, but the source XML preserves the
    // authored spelling.  Older lookups searched every key with
    // eq_ignore_ascii_case(), which made actor graph resolution effectively
    // quadratic on a full Heroes catalog.  Keep the authored maps intact and
    // resolve their canonical spelling through this shared O(1) index.
    canonical_ids: HashMap<Arc<str>, Arc<str>>,
    constants: HashMap<Arc<str>, Vec<Arc<str>>>,
    actors: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    shapes: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    armors: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    models: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    terrain_textures: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    terrains: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    lights: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    /// `<SLightInfo>` structure defaults in load order.
    light_structure_defaults: Vec<hots_formats::stormmap::CatalogRecord>,
    waters: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    cliffs: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    terrain_objects: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    units: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    footprints: HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
    unit_actors: HashMap<Arc<str>, Vec<Arc<str>>>,
    // Coverage is counted for every parsed GameData class, but unsupported
    // field graphs are not kept resident. The persistent CASC catalog remains
    // the source of truth and typed indexes retain only classes used by the
    // active renderer.
    raw_class_counts: HashMap<Arc<str>, usize>,
    gameplay: gameplay_catalog::GameplayCatalog,
}

impl CatalogResolver {
    pub fn push(&mut self, records: &[hots_formats::stormmap::CatalogRecord]) {
        self.push_with_source(records, None);
    }

    pub fn push_with_source(
        &mut self,
        records: &[hots_formats::stormmap::CatalogRecord],
        source_path: Option<&str>,
    ) {
        for record in records {
            self.canonical_ids
                .insert(Arc::from(record.id.to_ascii_lowercase()), record.id.clone());
            // Unsupported catalog classes remain addressable through the
            // persisted CASC catalog, but do not clone their complete XML
            // field graphs into RAM just to prove coverage. Rebuild 4.0 kept
            // every record resident and paid heavily for metadata that the
            // active renderer never touched.
            *self
                .raw_class_counts
                .entry(record.class.clone())
                .or_default() += 1;
            self.gameplay.push_with_source(record, source_path);
            if record.class.eq_ignore_ascii_case("const") {
                if let Some((_, value)) = record
                    .fields
                    .iter()
                    .rev()
                    .find(|(name, _)| name.as_ref() == "Value")
                {
                    self.constants
                        .entry(Arc::from(record.id.to_ascii_lowercase()))
                        .or_default()
                        .push(value.clone());
                }
            } else if record.class.starts_with("CActor") {
                self.actors
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
                if let Some(unit) = &record.unit_name {
                    self.unit_actors
                        .entry(unit.clone())
                        .or_default()
                        .push(record.id.clone());
                }
            } else if matches!(record.class.as_ref(), "CShapeArc" | "CShapeQuad") {
                self.shapes
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
            } else if record.class.as_ref() == "CArmor" {
                self.armors
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
            } else if record.class.starts_with("CModel") {
                self.models
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
            } else if record.class.as_ref() == "CTerrainTex" {
                self.terrain_textures
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
            } else if record.class.as_ref() == "CTerrain" {
                self.terrains
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
            } else if record.class.as_ref() == "CLight" {
                self.lights
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
            } else if record.class.as_ref() == "SLightInfo" {
                self.light_structure_defaults.push(record.clone());
            } else if record.class.as_ref() == "CWater" {
                self.waters
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
            } else if record.class.as_ref() == "CCliff" {
                self.cliffs
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
            } else if matches!(record.class.as_ref(), "CCliffDoodad" | "CTerrainObject") {
                self.terrain_objects
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
            } else if record.class.as_ref() == "CUnit" {
                self.units
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
            } else if record.class.as_ref() == "CFootprint" {
                self.footprints
                    .entry(record.id.clone())
                    .or_default()
                    .push(record.clone());
            }
        }
    }

    pub fn gameplay(&self) -> &gameplay_catalog::GameplayCatalog {
        &self.gameplay
    }

    /// Resolve one hero through the gameplay catalog and fill numeric talent
    /// bases through the complete retail catalog resolver.  CTalent is allowed
    /// to modify Actor/Shape/Armor as well as simulation families; keeping the
    /// gameplay-only index as the sole base resolver incorrectly classified
    /// those authored modifications as missing.
    pub fn hero_gameplay_definition(
        &self,
        hero_id: &str,
        unit_id: &str,
    ) -> Option<gameplay_catalog::HeroGameplayDefinition> {
        let mut hero = self.gameplay.hero_definition(hero_id, unit_id)?;
        let talents = hero
            .talents
            .iter()
            .cloned()
            .map(|mut talent| {
                let modifications = talent
                    .ability_modifications
                    .iter()
                    .cloned()
                    .map(|mut modification| {
                        if modification.base_value.is_none() {
                            let catalog = modification.catalog.as_deref().unwrap_or("Abil");
                            let reference =
                                format!("{catalog},{},{}", modification.entry, modification.field);
                            modification.base_value =
                                self.catalog_reference_number_resolution(&reference).value();
                        }
                        modification
                    })
                    .collect::<Vec<_>>();
                talent.ability_modifications = modifications.into();
                talent
            })
            .collect::<Vec<_>>();
        hero.talents = talents.into();
        Some(hero)
    }

    /// Resolve a numeric CatalogReference through either the exact gameplay
    /// registry or the already-indexed retail Actor/Shape/Armor catalogs.
    /// The auxiliary family routing is an explicit allow-list; unknown
    /// families and absent typed defaults remain refusal states.
    pub fn catalog_reference_number_resolution(
        &self,
        reference: &str,
    ) -> gameplay_catalog::CatalogReferenceNumberResolution {
        use gameplay_catalog::CatalogReferenceNumberResolution as Resolution;

        let gameplay_resolution = self.gameplay.catalog_reference_number_resolution(reference);
        if gameplay_resolution != Resolution::UnsupportedFamily {
            return gameplay_resolution;
        }

        let mut parts = reference.splitn(3, ',');
        let Some(family) = parts
            .next()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            return Resolution::MalformedReference;
        };
        let Some(id) = parts
            .next()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            return Resolution::MalformedReference;
        };
        let Some(path) = parts
            .next()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            return Resolution::MalformedReference;
        };
        let catalog = match family.to_ascii_lowercase().as_str() {
            "actor" => &self.actors,
            "shape" => &self.shapes,
            "armor" => &self.armors,
            _ => return Resolution::UnsupportedFamily,
        };
        let Some(canonical) = self.canonical_catalog_id(catalog, id) else {
            return Resolution::MissingRecord;
        };
        let Some(authored) = self.field(catalog, canonical.as_ref(), path, &mut HashSet::new())
        else {
            let class = catalog
                .get(canonical.as_ref())
                .and_then(|records| records.last())
                .map(|record| record.class.as_ref())
                .unwrap_or("");
            if let Some(value) =
                gameplay_catalog::retail_engine_implicit_numeric_default(family, class, path)
            {
                return Resolution::ResolvedEngineDefault(value);
            }
            return Resolution::MissingAuthoredValue;
        };
        self.gameplay
            .number(authored.as_ref())
            .map(Resolution::Resolved)
            .unwrap_or(Resolution::NonNumericAuthoredValue)
    }

    /// Compile a retail effect graph with CatalogReference base values coming
    /// from the same exact family resolver used by the all-hero audit.
    pub fn compile_effect_graph(
        &self,
        root_effect_id: &str,
    ) -> Option<effect_graph::EffectGraphDefinition> {
        self.gameplay
            .compile_effect_graph_with_catalog_reference_resolver(root_effect_id, &|reference| {
                self.catalog_reference_number_resolution(reference).value()
            })
    }

    /// Compile the ActorData edges that are reachable from the currently
    /// loaded hero abilities/effect graphs.  This scans the active inherited
    /// catalog rather than hero names or asset paths, and therefore works for
    /// HeroMods and future installed HotS builds without Rust-side tables.
    pub fn gameplay_actor_event_bindings(
        &self,
        ability_ids: &[Arc<str>],
        effect_ids: &[Arc<str>],
    ) -> Vec<GameplayActorEventBinding> {
        let ability_ids = ability_ids
            .iter()
            .map(|id| id.to_ascii_lowercase())
            .collect::<HashSet<_>>();
        let effect_ids = effect_ids
            .iter()
            .map(|id| id.to_ascii_lowercase())
            .collect::<HashSet<_>>();
        let mut actor_ids = self.actors.keys().cloned().collect::<Vec<_>>();
        actor_ids.sort_unstable_by(|left, right| left.as_ref().cmp(right.as_ref()));
        let mut result = Vec::<GameplayActorEventBinding>::new();
        let mut seen = HashSet::<(u8, String, String, String, String)>::new();

        for source_actor_id in actor_ids {
            if source_actor_id.starts_with("__default__:") {
                continue;
            }
            let unit_name = self
                .actor_declared_unit_name(&source_actor_id)
                .unwrap_or_else(|| source_actor_id.clone());
            let mut actions = Vec::new();
            self.collect_actor_actions(&source_actor_id, &mut HashSet::new(), &mut actions);
            for action in actions {
                let terms =
                    self.expand_actor_runtime_tokens(&action.terms, &source_actor_id, &unit_name);
                let Some((domain, event_id, phase)) = gameplay_actor_event(&terms) else {
                    continue;
                };
                let accepted = match domain {
                    GameplayActorEventDomain::Ability => {
                        ability_ids.contains(&event_id.to_ascii_lowercase())
                    }
                    GameplayActorEventDomain::Effect => {
                        effect_ids.contains(&event_id.to_ascii_lowercase())
                    }
                    GameplayActorEventDomain::Behavior => false,
                };
                if !accepted {
                    continue;
                }
                let send =
                    self.expand_actor_runtime_tokens(&action.send, &source_actor_id, &unit_name);
                let (event_action, created) = if let Some(created) =
                    gameplay_create_actor_target(&send, &source_actor_id)
                {
                    (GameplayActorEventAction::Create, created)
                } else if gameplay_stop_actor_message(&send) {
                    (GameplayActorEventAction::Stop, source_actor_id.clone())
                } else {
                    continue;
                };
                // Do not discard non-model actors here. Blizzard frequently
                // routes an effect through a CActorAction/helper whose
                // ActorCreation messages create the actual CActorModel one or
                // two levels later. `resolve_with_created` deliberately walks
                // those helper chains and naturally yields no draw object for
                // pure sound/text actors, so filtering at this boundary would
                // remove valid retail visuals before that traversal can run.
                let anchor = gameplay_actor_event_anchor(&terms);
                let actor_class = self
                    .actors
                    .get(source_actor_id.as_ref())
                    .and_then(|records| records.last())
                    .map(|record| record.class.as_ref())
                    .unwrap_or_default();
                let default_anchor = match domain {
                    GameplayActorEventDomain::Effect => GameplayActorEventAnchor::Target,
                    GameplayActorEventDomain::Behavior => GameplayActorEventAnchor::Caster,
                    GameplayActorEventDomain::Ability if phase.eq_ignore_ascii_case("TargetOn") => {
                        GameplayActorEventAnchor::Caster
                    }
                    GameplayActorEventDomain::Ability
                        if phase.eq_ignore_ascii_case("Guide")
                            && actor_class.eq_ignore_ascii_case("CActorSplat") =>
                    {
                        GameplayActorEventAnchor::Target
                    }
                    GameplayActorEventDomain::Ability => GameplayActorEventAnchor::Caster,
                };
                let validators = gameplay_actor_event_validators(&terms);
                let host_actor_id = (event_action == GameplayActorEventAction::Create
                    && !created.eq_ignore_ascii_case(&source_actor_id))
                    .then_some(source_actor_id.clone());
                let key = (
                    match domain {
                        GameplayActorEventDomain::Ability => 0,
                        GameplayActorEventDomain::Effect => 1,
                        GameplayActorEventDomain::Behavior => 2,
                    },
                    event_id.to_ascii_lowercase(),
                    phase.to_ascii_lowercase(),
                    created.to_ascii_lowercase(),
                    format!("{event_action:?}:{anchor:?}:{validators:?}:{send}"),
                );
                if !seen.insert(key) {
                    continue;
                }
                result.push(GameplayActorEventBinding {
                    action: event_action,
                    message: send.clone(),
                    domain,
                    event_id,
                    phase,
                    actor_id: created.clone(),
                    host_actor_id,
                    anchor,
                    default_anchor,
                    validator_ids: validators.into(),
                    explicit_duration: self.actor_terminal_timer_duration(&created),
                    one_shot: self.actor_inherits_named_style(&created, "oneshot"),
                });
            }
        }
        result
    }

    /// Textual `$Name` substitution with catalog `<const>` values (latest
    /// layer), as used inside actor messages: `$Stand,Ridenone PlayForever`
    /// becomes `AnimPlay Stand Stand,Ridenone PlayForever`. Unknown names stay
    /// literal.
    pub fn expand_catalog_constants(&self, value: &str) -> Arc<str> {
        if !value.contains('$') {
            return Arc::from(value);
        }
        let mut current = value.to_string();
        for _ in 0..8 {
            let mut out = String::with_capacity(current.len());
            let mut changed = false;
            let mut rest = current.as_str();
            while let Some(start) = rest.find('$') {
                out.push_str(&rest[..start]);
                let tail = &rest[start + 1..];
                let length = tail
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(tail.len());
                let name = &tail[..length];
                let key = format!("${}", name.to_ascii_lowercase());
                match self.constants.get(key.as_str()).and_then(|layers| layers.last()) {
                    Some(constant) if length > 0 => {
                        out.push_str(constant);
                        changed = true;
                    }
                    _ => {
                        out.push('$');
                        out.push_str(name);
                    }
                }
                rest = &tail[length..];
            }
            out.push_str(rest);
            current = out;
            if !changed {
                break;
            }
        }
        Arc::from(current)
    }

    /// Actors declared for a unit (`unitName` / CActorUnit binding).
    pub fn unit_actor_ids(&self, unit_id: &str) -> Vec<Arc<str>> {
        self.canonical_catalog_id(&self.units, unit_id)
            .and_then(|canonical| self.unit_actors.get(canonical.as_ref()).cloned())
            .unwrap_or_default()
    }

    /// All concrete actor ids (excluding class defaults), sorted.
    pub fn actor_script_ids(&self) -> Vec<Arc<str>> {
        let mut ids = self
            .actors
            .keys()
            .filter(|id| !id.starts_with("__default__:"))
            .cloned()
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids
    }

    /// `<Macros value=.../>` inherited through the actor's parent chain, root
    /// first. Retail includes a `CActorEventMacro`'s `On` list into every
    /// actor that names it.
    fn actor_macro_ids(&self, actor_id: &str) -> Vec<Arc<str>> {
        self.actor_inherited_values(actor_id, "Macros")
    }

    /// Ordered `value` list of a repeated actor field through inheritance,
    /// honouring `removed="1"`.
    fn actor_inherited_values(&self, actor_id: &str, field: &str) -> Vec<Arc<str>> {
        let mut chain = Vec::new();
        let mut current = self
            .canonical_catalog_id(&self.actors, actor_id)
            .unwrap_or_else(|| Arc::from(actor_id));
        let mut seen = HashSet::<Arc<str>>::new();
        while seen.insert(current.clone()) {
            let Some(records) = self.actors.get(current.as_ref()) else {
                break;
            };
            chain.push(current.clone());
            let Some(parent) = records.iter().rev().find_map(|record| record.parent.as_deref())
            else {
                break;
            };
            current = self
                .canonical_catalog_id(&self.actors, parent)
                .unwrap_or_else(|| Arc::from(parent));
        }
        let mut macros = Vec::<Arc<str>>::new();
        for id in chain.iter().rev() {
            for record in self.actors.get(id.as_ref()).into_iter().flatten() {
                for node in record.nodes.iter().filter(|node| node.path.as_ref() == field) {
                    let removed = node.attributes.iter().any(|(key, value)| {
                        key.eq_ignore_ascii_case("removed") && value.as_ref() == "1"
                    });
                    let Some(value) = node
                        .attributes
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case("value"))
                        .map(|(_, value)| value.clone())
                    else {
                        continue;
                    };
                    macros.retain(|existing| !existing.eq_ignore_ascii_case(&value));
                    if !removed {
                        macros.push(value);
                    }
                }
            }
        }
        macros
    }

    /// Complete, ordered event script of one actor: parent layers, included
    /// event macros, own entries, `<Remove>` tombstones applied, tokens
    /// expanded. Works for `CActorEventMacroRunnable` too (its `<Do>` list).
    pub fn actor_script(&self, actor_id: &str) -> Option<actor_script::ActorScript> {
        let canonical = self.canonical_catalog_id(&self.actors, actor_id)?;
        let class = self.actors.get(canonical.as_ref())?.last()?.class.clone();
        let unit_name = self
            .actor_declared_unit_name(&canonical)
            .unwrap_or_else(|| canonical.clone());
        let mut seen = HashSet::new();
        // Included event macros are separate from the actor's own `On` array,
        // so `index=` overrides address only the latter.
        let mut macro_layers = Vec::new();
        for macro_id in self.actor_macro_ids(&canonical) {
            self.collect_actor_action_layers(&macro_id, &mut seen, &mut macro_layers);
        }
        let mut own_layers = Vec::new();
        self.collect_actor_action_layers(&canonical, &mut seen, &mut own_layers);
        type Raw = (Arc<str>, Arc<str>, Option<Arc<str>>);
        let expand = |action: &hots_formats::stormmap::CatalogAction| -> Raw {
            let terms = self.expand_catalog_constants(&self.expand_actor_runtime_tokens(
                &action.terms,
                &canonical,
                &unit_name,
            ));
            let send = self.expand_catalog_constants(&self.expand_actor_runtime_tokens(
                &action.send,
                &canonical,
                &unit_name,
            ));
            let target = action
                .target
                .as_deref()
                .map(|target| self.expand_actor_runtime_tokens(target, &canonical, &unit_name));
            (terms, send, target)
        };
        let mut macro_entries = Vec::<Raw>::new();
        let mut own_entries = Vec::<Raw>::new();
        for (layers, is_macro) in [(&macro_layers, true), (&own_layers, false)] {
            for action in layers.iter() {
                let (terms, send, target) = expand(action);
                if action.removed {
                    let keep = |(candidate_terms, candidate_send, _): &Raw| {
                        !(candidate_terms.eq_ignore_ascii_case(&terms)
                            && candidate_send.eq_ignore_ascii_case(&send))
                    };
                    macro_entries.retain(keep);
                    own_entries.retain(keep);
                    continue;
                }
                let list = if is_macro { &mut macro_entries } else { &mut own_entries };
                match action.index.as_deref().and_then(|index| index.parse::<usize>().ok()) {
                    Some(index) if index < list.len() => {
                        let slot = &mut list[index];
                        if action.terms_authored {
                            slot.0 = terms;
                        }
                        if action.send_authored {
                            slot.1 = send;
                        }
                        if action.target.is_some() {
                            slot.2 = target;
                        }
                    }
                    _ if action.terms_authored && action.send_authored => list.push((terms, send, target)),
                    // A partial override of an entry that does not exist.
                    _ => {}
                }
            }
        }
        let entries = macro_entries.into_iter().chain(own_entries).collect::<Vec<_>>();
        let entries = entries
            .into_iter()
            .filter_map(|(terms, send, target)| {
                actor_script::ActorScriptEntry::new(&terms, &send, target)
            })
            .collect::<Vec<_>>();
        let aliases = self.actor_inherited_values(&canonical, "Aliases");
        Some(actor_script::ActorScript {
            aliases: aliases.into(),
            actor_id: canonical,
            class,
            entries: entries.into(),
        })
    }

    /// Resolve the native geometry contract of `CActorQuad` and
    /// `CActorReflectionQuad`. All dimensions, segment links and charge scale
    /// transitions come from inherited ActorData; an incomplete record is not
    /// promoted to a renderer-side approximation.
    pub fn gameplay_actor_quad_definition(
        &self,
        actor_id: &str,
    ) -> Option<GameplayActorQuadDefinition> {
        let canonical = self.canonical_catalog_id(&self.actors, actor_id)?;
        let class = self.actors.get(canonical.as_ref())?.last()?.class.as_ref();
        if !matches!(class, "CActorQuad" | "CActorReflectionQuad") {
            return None;
        }
        let actor_field =
            |name: &str| self.field(&self.actors, &canonical, name, &mut HashSet::new());
        let quad = parse_float_components::<4>(actor_field("Quad")?.as_ref())?;
        let width = actor_field("Width")
            .and_then(|value| self.catalog_number(value.as_ref()))
            .filter(|value| value.is_finite() && *value > 0.0)?;
        let height = actor_field("Height")
            .and_then(|value| self.catalog_number(value.as_ref()))
            .filter(|value| value.is_finite() && *value > 0.0)?;
        let segment = |role, actor_field_name: &str, height_field_name: &str| {
            Some(GameplayActorQuadSegment {
                role,
                actor_id: actor_field(actor_field_name)?,
                height_weight: actor_field(height_field_name)
                    .and_then(|value| self.catalog_number(value.as_ref()))
                    .filter(|value| value.is_finite() && *value > 0.0)?,
            })
        };
        let segments = [
            segment(
                GameplayActorQuadSegmentRole::Launch,
                "LaunchActor",
                "LaunchHeight",
            )?,
            segment(
                GameplayActorQuadSegmentRole::Center,
                "CenterActor",
                "CenterHeight",
            )?,
            segment(
                GameplayActorQuadSegmentRole::Impact,
                "ImpactActor",
                "ImpactHeight",
            )?,
        ];

        let mut actions = Vec::new();
        self.collect_actor_actions(&canonical, &mut HashSet::new(), &mut actions);
        let mut scale_transitions = Vec::new();
        for action in actions {
            let terms = self.expand_actor_runtime_tokens(&action.terms, &canonical, &canonical);
            if !terms.to_ascii_lowercase().contains("startscaling") {
                continue;
            }
            let Some((scale, duration)) = set_scale_transition(&action.send) else {
                continue;
            };
            let (validator_ids, negated_validator_ids) = actor_validator_conditions(terms.as_ref());
            scale_transitions.push(GameplayActorScaleTransition {
                scale,
                duration,
                validator_ids: validator_ids.into(),
                negated_validator_ids: negated_validator_ids.into(),
            });
        }

        Some(GameplayActorQuadDefinition {
            actor_id: canonical,
            quad,
            width,
            height,
            segments: segments.into(),
            scale_transitions: scale_transitions.into(),
        })
    }

    /// Resolve the authored `CActorTriangle` dimensions without consulting
    /// model bounds or renderer-side fallbacks.
    pub fn gameplay_actor_triangle_definition(
        &self,
        actor_id: &str,
    ) -> Option<GameplayActorTriangleDefinition> {
        let canonical = self.canonical_catalog_id(&self.actors, actor_id)?;
        let class = self.actors.get(canonical.as_ref())?.last()?.class.as_ref();
        if !class.eq_ignore_ascii_case("CActorTriangle") {
            return None;
        }
        let actor_field = |name: &str| {
            self.field(&self.actors, &canonical, name, &mut HashSet::new())
                .and_then(|value| self.catalog_number(value.as_ref()))
                .filter(|value| value.is_finite() && *value > 0.0)
        };
        let height = actor_field("Height")?;
        let angle = actor_field("Angle")?;
        let angle_scale = (angle.to_radians() * 0.5).tan();
        let angle_anim_props = self
            .field(
                &self.actors,
                &canonical,
                "AngleAnimProps",
                &mut HashSet::new(),
            )
            .unwrap_or_else(|| Arc::from("Stand"));
        Some(GameplayActorTriangleDefinition {
            height,
            half_width: height * angle_scale,
            angle_scale,
            angle_anim_props,
        })
    }

    /// Resolve the catalog-local subset of `HostSiteOps` in authored order.
    /// This is intentionally class-driven: unknown site operators are left to
    /// their dynamic host path rather than inferred from link names.
    pub fn gameplay_actor_site_ops_definition(
        &self,
        actor_id: &str,
    ) -> Option<GameplayActorSiteOpsDefinition> {
        self.actor_site_ops_definition_for_path(actor_id, "HostSiteOps.Ops")
            .filter(|definition| definition.applied_operators != 0)
    }

    fn actor_site_ops_definition_for_path(
        &self,
        actor_id: &str,
        field_path: &str,
    ) -> Option<GameplayActorSiteOpsDefinition> {
        let canonical = self.canonical_catalog_id(&self.actors, actor_id)?;
        let ops = self.field(
            &self.actors,
            &canonical,
            field_path,
            &mut HashSet::new(),
        )?;
        // 2-D ActorData affine frame in the source XY ground plane.
        let (mut r00, mut r01, mut r10, mut r11) = (1.0_f32, 0.0_f32, 0.0_f32, 1.0_f32);
        let (mut tx, mut ty, mut tz) = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut up_sign = 1.0_f32;
        let mut applied_operators = 0_u32;
        for operator_id in ops.split_ascii_whitespace() {
            let Some(operator) = self.canonical_catalog_id(&self.actors, operator_id) else {
                continue;
            };
            let Some(class) = self
                .actors
                .get(operator.as_ref())
                .and_then(|records| records.last())
                .map(|record| record.class.as_ref())
            else {
                continue;
            };
            if class.eq_ignore_ascii_case("CActorSiteOpLocalOffset") {
                let Some([x, y, z]) = self
                    .field(&self.actors, &operator, "LocalOffset", &mut HashSet::new())
                    .and_then(|value| parse_float_components::<3>(&value))
                else {
                    continue;
                };
                // Local offsets are evaluated in the current operator frame.
                // Z remains vertical and maps to native Y in the current
                // explicit-rotation frame. Up=-Z reverses this component too;
                // retaining +Y here turns that proper 3-D rotation into a
                // reflection and makes a one-sided PROJ card disappear.
                tx += r00 * x + r01 * y;
                ty += r10 * x + r11 * y;
                tz += up_sign * z;
                applied_operators += 1;
                continue;
            }
            if !class.eq_ignore_ascii_case("CActorSiteOpRotationExplicit") {
                continue;
            }

            let authored_forward = self
                .field(&self.actors, &operator, "Forward", &mut HashSet::new())
                .and_then(|value| parse_float_components::<3>(&value));
            let authored_up = self
                .field(&self.actors, &operator, "Up", &mut HashSet::new())
                .and_then(|value| parse_float_components::<3>(&value));
            if authored_forward.is_none() && authored_up.is_none() {
                continue;
            }
            // Actor explicit-rotation defaults are the retail source basis:
            // forward -Y and up +Z. A record may author only Up (Alarak's
            // mirrored side guide); the omitted axis retains that basis.
            if let Some([fx, fy, _]) = authored_forward {
                let magnitude = (fx * fx + fy * fy).sqrt();
                if magnitude > f32::EPSILON {
                    let sin = fx / magnitude;
                    let cos = -fy / magnitude;
                    let (m00, m01, m10, m11) = (cos, -sin, sin, cos);
                    let is_local = self
                        .field(&self.actors, &operator, "IsLocal", &mut HashSet::new())
                        .is_some_and(|value| value.as_ref() != "0");
                    if is_local {
                        (r00, r01, r10, r11) = (
                            r00 * m00 + r01 * m10,
                            r00 * m01 + r01 * m11,
                            r10 * m00 + r11 * m10,
                            r10 * m01 + r11 * m11,
                        );
                    } else {
                        (r00, r01, r10, r11) = (m00, m01, m10, m11);
                    }
                }
            }
            if authored_up.is_some_and(|[_, _, up_z]| up_z < 0.0) {
                // Retail Up=-Z is a proper 180-degree 3-D rotation around the
                // retained forward axis: local X and local Up both reverse.
                // Alarak uses this after SOp90 to build the opposite side from
                // the same one-sided reticle model. Mirroring only X produces
                // determinant -1 and incorrectly exposes the back face.
                r00 = -r00;
                r10 = -r10;
                up_sign = -up_sign;
            }
            applied_operators += 1;
        }
        Some(GameplayActorSiteOpsDefinition {
            // Source actor XY -> native XZ with source +Y mapped to native -Z.
            local_transform: Mat4::from_cols(
                Vec4::new(r00, 0.0, -r10, 0.0),
                Vec4::new(0.0, up_sign, 0.0, 0.0),
                Vec4::new(-r01, 0.0, r11, 0.0),
                Vec4::new(tx, tz, -ty, 1.0),
            ),
            applied_operators,
        })
    }

    fn actor_site_ops_attachment_query(
        &self,
        actor_id: &str,
        field_path: &str,
    ) -> (Option<Arc<str>>, Option<Arc<str>>) {
        let Some(canonical) = self.canonical_catalog_id(&self.actors, actor_id) else {
            return (None, None);
        };
        let Some(ops) = self.field(
            &self.actors,
            &canonical,
            field_path,
            &mut HashSet::new(),
        ) else {
            return (None, None);
        };
        for operator_id in ops.split_ascii_whitespace() {
            let Some(operator) = self.canonical_catalog_id(&self.actors, operator_id) else {
                continue;
            };
            let Some(methods) = self.field(
                &self.actors,
                &operator,
                "Deltas.AttachQueryTarget.Methods",
                &mut HashSet::new(),
            ) else {
                continue;
            };
            if methods.trim().is_empty() || methods.eq_ignore_ascii_case("IGNORE") {
                continue;
            }
            let source_is_origin = self
                .field(
                    &self.actors,
                    &operator,
                    "Deltas.AttachQuerySource.Methods",
                    &mut HashSet::new(),
                )
                .is_some_and(|source| source.eq_ignore_ascii_case("Origin"));
            if !source_is_origin {
                continue;
            }
            let fallback = self
                .field(
                    &self.actors,
                    &operator,
                    "Deltas.AttachQueryTarget.Fallback",
                    &mut HashSet::new(),
                )
                .filter(|value| !value.trim().is_empty() && !value.eq_ignore_ascii_case("IGNORE"));
            return (Some(methods), fallback);
        }
        (None, None)
    }

    /// Resolve the retail Action actor which adapts a `CEffectLaunchMissile`
    /// game path to model attachments. This is effect-link driven: no hero,
    /// ability, mover, or asset-name table participates in the lookup.
    pub fn gameplay_actor_missile_path_definition(
        &self,
        launch_effect_id: &str,
    ) -> Option<GameplayActorMissilePathDefinition> {
        let actor_id = self
            .gameplay_actor_missile_launch_index()
            .remove(&launch_effect_id.to_ascii_lowercase())?;
        Some(self.gameplay_actor_missile_path_for_actor(actor_id))
    }

    /// `effectLaunch` (ASCII-lowercase) of every `CActorAction` mapped to the
    /// first such actor in sorted id order, i.e. exactly the actor that
    /// [`Self::gameplay_actor_missile_path_definition`] selects. Build it once
    /// when resolving many launch effects: each per-effect call scans every
    /// actor of the catalog.
    pub fn gameplay_actor_missile_launch_index(&self) -> HashMap<String, Arc<str>> {
        let mut actor_ids = self.actors.keys().cloned().collect::<Vec<_>>();
        actor_ids.sort_unstable_by(|left, right| left.as_ref().cmp(right.as_ref()));
        let mut index = HashMap::new();
        for actor_id in actor_ids {
            let is_action = self
                .actors
                .get(actor_id.as_ref())
                .and_then(|records| records.last())
                .is_some_and(|record| record.class.eq_ignore_ascii_case("CActorAction"));
            if !is_action {
                continue;
            }
            let Some(effect_launch) = self.actor_parameter(
                actor_id.as_ref(),
                "effectLaunch",
                &mut HashSet::new(),
            ) else {
                continue;
            };
            index
                .entry(effect_launch.to_ascii_lowercase())
                .or_insert(actor_id);
        }
        index
    }

    /// Missile launch/impact sites of one `CActorAction` (an actor chosen
    /// through [`Self::gameplay_actor_missile_launch_index`]).
    pub fn gameplay_actor_missile_path_for_actor(
        &self,
        actor_id: Arc<str>,
    ) -> GameplayActorMissilePathDefinition {
        let launch_transform = self
            .actor_site_ops_definition_for_path(actor_id.as_ref(), "LaunchSiteOps.Ops")
            .map_or(Mat4::IDENTITY, |definition| definition.local_transform);
        let impact_transform = self
            .actor_site_ops_definition_for_path(actor_id.as_ref(), "ImpactPointSiteOps.Ops")
            .map_or(Mat4::IDENTITY, |definition| definition.local_transform);
        let (launch_attachment_query, launch_attachment_fallback) =
            self.actor_site_ops_attachment_query(actor_id.as_ref(), "LaunchSiteOps.Ops");
        let (impact_attachment_query, impact_attachment_fallback) =
            self.actor_site_ops_attachment_query(actor_id.as_ref(), "ImpactPointSiteOps.Ops");
        GameplayActorMissilePathDefinition {
            actor_id,
            launch: GameplayActorMissileSiteDefinition {
                local_transform: launch_transform,
                attachment_query: launch_attachment_query,
                attachment_fallback: launch_attachment_fallback,
            },
            impact: GameplayActorMissileSiteDefinition {
                local_transform: impact_transform,
                attachment_query: impact_attachment_query,
                attachment_fallback: impact_attachment_fallback,
            },
        }
    }

    /// Resolve the authored guide-region actor created by a visual guide's
    /// `ActorCreation` messages.  `CActorTriangle`/`CActorQuad` visuals are
    /// hosted on `_GuideRegion`, so their region's local SiteOps are evaluated
    /// before the visual's own HostSiteOps.  This is especially important for
    /// custom guides such as Alarak's Discord Strike: the visual actor creates
    /// `AlarakDiscordStrikeGuideRegion`, whose `SOpMoveForwardByDot15` is part
    /// of the retail host transform.  Side actors which explicitly remove the
    /// inherited region creation return `None` and therefore keep their own
    /// authored host frame.
    pub fn gameplay_actor_guide_region_site_ops_definition(
        &self,
        actor_id: &str,
    ) -> Option<GameplayActorSiteOpsDefinition> {
        let canonical = self.canonical_catalog_id(&self.actors, actor_id)?;
        let region_id = self
            .actor_creation_targets(&canonical, &canonical, 0)
            .into_iter()
            .rev()
            .find(|created_id| {
                self.actors
                    .get(created_id.as_ref())
                    .and_then(|records| records.last())
                    .is_some_and(|record| {
                        record.class.eq_ignore_ascii_case("CActorRegionPolygon")
                            || record.class.eq_ignore_ascii_case("CActorRegionTriangle")
                            || record.class.eq_ignore_ascii_case("CActorRegionQuad")
                            || record.class.eq_ignore_ascii_case("CActorRegionArc")
                            || record.class.eq_ignore_ascii_case("CActorRegionCircle")
                    })
            })?;
        self.gameplay_actor_site_ops_definition(region_id.as_ref())
    }

    /// Resolve the exact actor-space region which owns the guide tint query.
    /// CActorQuad uses the same authored Quad/Width/Height contract as its
    /// hosted visual segments. Custom guides such as Deathwing Onslaught carry
    /// an explicit CActorRegionPolygon VertexArray. No model bounds or texture
    /// names participate in this decision.
    pub fn gameplay_actor_guide_region_definition(
        &self,
        actor_id: &str,
    ) -> Option<GameplayActorGuideRegionDefinition> {
        let canonical = self.canonical_catalog_id(&self.actors, actor_id)?;
        let class = self.actors.get(canonical.as_ref())?.last()?.class.as_ref();
        if matches!(class, "CActorQuad" | "CActorReflectionQuad") {
            // A concrete guide may replace the generic region created by its
            // parent with an authored CActorRegionPolygon.  Use that exact
            // polygon for RegionSubject tinting when it is present; otherwise
            // retain the CActorQuad's own dimensions below.
            if let Some(region_id) = self
                .actor_creation_targets(&canonical, &canonical, 0)
                .into_iter()
                .rev()
                .find(|created_id| {
                    self.actors
                        .get(created_id.as_ref())
                        .and_then(|records| records.last())
                        .is_some_and(|record| {
                            record.class.eq_ignore_ascii_case("CActorRegionPolygon")
                        })
                })
            {
                if let Some(region) =
                    self.gameplay_actor_guide_region_definition(region_id.as_ref())
                {
                    return Some(region);
                }
            }
            let quad = self.gameplay_actor_quad_definition(&canonical)?;
            if let Some(site_ops) = self.gameplay_actor_site_ops_definition(&canonical) {
                let [left, bottom, right, top] = quad.quad;
                let vertices = [
                    [left * quad.width, top * quad.height],
                    [right * quad.width, top * quad.height],
                    [right * quad.width, bottom * quad.height],
                    [left * quad.width, bottom * quad.height],
                ]
                .map(|[x, y]| {
                    let native = site_ops
                        .local_transform
                        .transform_point3(Vec3::new(x, 0.0, -y));
                    [native.x, -native.z]
                });
                return Some(GameplayActorGuideRegionDefinition {
                    actor_id: canonical,
                    shape: GameplayActorGuideRegionShape::Polygon {
                        vertices: Arc::from(vertices),
                        triangles: Arc::from([[0, 1, 2], [0, 2, 3]]),
                    },
                });
            }
            return Some(GameplayActorGuideRegionDefinition {
                actor_id: canonical,
                shape: GameplayActorGuideRegionShape::Quad {
                    quad: quad.quad,
                    width: quad.width,
                    height: quad.height,
                },
            });
        }
        if class.eq_ignore_ascii_case("CActorTriangle") {
            // CActorTriangle normally gets StormGuideRegionTriangle..., but a
            // hero actor can create a custom region with different vertices.
            // Resolve that concrete child first so the authored region, not a
            // generic triangle inferred from Height/Angle, drives acceptance
            // tinting and target highlighting.
            if let Some(region_id) = self
                .actor_creation_targets(&canonical, &canonical, 0)
                .into_iter()
                .rev()
                .find(|created_id| {
                    self.actors
                        .get(created_id.as_ref())
                        .and_then(|records| records.last())
                        .is_some_and(|record| {
                            record.class.eq_ignore_ascii_case("CActorRegionPolygon")
                        })
                })
            {
                if let Some(region) =
                    self.gameplay_actor_guide_region_definition(region_id.as_ref())
                {
                    return Some(region);
                }
            }
            let actor_field = |name: &str| {
                self.field(&self.actors, &canonical, name, &mut HashSet::new())
                    .and_then(|value| self.catalog_number(value.as_ref()))
                    .filter(|value| value.is_finite() && *value > 0.0)
            };
            let height = actor_field("Height")?;
            let angle = actor_field("Angle")?;
            let half_width = height * (angle.to_radians() * 0.5).tan();
            let site_transform = self
                .gameplay_actor_site_ops_definition(&canonical)
                .map_or(Mat4::IDENTITY, |definition| definition.local_transform);
            let vertices = [[-half_width, 0.0], [0.0, -height], [half_width, 0.0]].map(|[x, y]| {
                let native = site_transform.transform_point3(Vec3::new(x, 0.0, -y));
                [native.x, -native.z]
            });
            return Some(GameplayActorGuideRegionDefinition {
                actor_id: canonical,
                shape: GameplayActorGuideRegionShape::Polygon {
                    vertices: Arc::from(vertices),
                    triangles: Arc::from([[0, 1, 2]]),
                },
            });
        }
        if !class.eq_ignore_ascii_case("CActorRegionPolygon") {
            return None;
        }

        let mut slots = Vec::<Option<[f32; 2]>>::new();
        self.collect_actor_vector_array(&canonical, "VertexArray", &mut HashSet::new(), &mut slots);
        let mut vertex_remap = vec![None; slots.len()];
        let mut vertices = Vec::with_capacity(slots.len());
        for (source_index, vertex) in slots.into_iter().enumerate() {
            let Some(vertex) = vertex else {
                continue;
            };
            vertex_remap[source_index] = Some(vertices.len() as u32);
            vertices.push(vertex);
        }
        let mut triangle_slots = Vec::<Option<[u32; 3]>>::new();
        self.collect_actor_index_array(
            &canonical,
            "IndexArray",
            &mut HashSet::new(),
            &mut triangle_slots,
        );
        let triangles = triangle_slots
            .into_iter()
            .flatten()
            .filter_map(|triangle| {
                Some([
                    *vertex_remap.get(triangle[0] as usize)?.as_ref()?,
                    *vertex_remap.get(triangle[1] as usize)?.as_ref()?,
                    *vertex_remap.get(triangle[2] as usize)?.as_ref()?,
                ])
            })
            .collect::<Vec<_>>();
        if let Some(site_ops) = self.gameplay_actor_site_ops_definition(&canonical) {
            for vertex in &mut vertices {
                let native = site_ops
                    .local_transform
                    .transform_point3(Vec3::new(vertex[0], 0.0, -vertex[1]));
                *vertex = [native.x, -native.z];
            }
        }
        (vertices.len() >= 3 && !triangles.is_empty()).then(|| GameplayActorGuideRegionDefinition {
            actor_id: canonical,
            shape: GameplayActorGuideRegionShape::Polygon {
                vertices: vertices.into(),
                triangles: triangles.into(),
            },
        })
    }

    fn collect_actor_vector_array(
        &self,
        actor_id: &str,
        path: &str,
        seen: &mut HashSet<Arc<str>>,
        slots: &mut Vec<Option<[f32; 2]>>,
    ) {
        let canonical = self
            .canonical_catalog_id(&self.actors, actor_id)
            .unwrap_or_else(|| Arc::from(actor_id));
        if !seen.insert(canonical.clone()) {
            return;
        }
        let Some(records) = self.actors.get(canonical.as_ref()) else {
            return;
        };
        let class = records.last().map(|record| record.class.clone());
        if let Some(class) = class.as_deref() {
            let default_id = format!("__default__:{class}");
            if !canonical.eq_ignore_ascii_case(&default_id) {
                self.collect_actor_vector_array(&default_id, path, seen, slots);
            }
        }
        if let Some(parent) = records
            .iter()
            .rev()
            .find_map(|record| record.parent.as_deref())
        {
            self.collect_actor_vector_array(parent, path, seen, slots);
        }
        for record in records {
            for node in record
                .nodes
                .iter()
                .filter(|node| node.path.eq_ignore_ascii_case(path))
            {
                let explicit_index = node
                    .attribute("index")
                    .and_then(|value| value.parse::<usize>().ok());
                if node.attribute("removed") == Some("1") {
                    if let Some(index) = explicit_index {
                        if slots.len() <= index {
                            slots.resize(index + 1, None);
                        }
                        slots[index] = None;
                    } else {
                        slots.clear();
                    }
                    continue;
                }
                let x = node.attribute("X").or_else(|| node.attribute("x"));
                let y = node.attribute("Y").or_else(|| node.attribute("y"));
                if x.is_none() && y.is_none() {
                    continue;
                }
                let Some(value) = x
                    .map_or(Some(0.0), |value| value.parse::<f32>().ok())
                    .zip(y.map_or(Some(0.0), |value| value.parse::<f32>().ok()))
                    .and_then(|(x, y)| (x.is_finite() && y.is_finite()).then_some([x, y]))
                else {
                    continue;
                };
                if let Some(index) = explicit_index {
                    if slots.len() <= index {
                        slots.resize(index + 1, None);
                    }
                    slots[index] = Some(value);
                } else {
                    slots.push(Some(value));
                }
            }
        }
    }

    fn collect_actor_index_array(
        &self,
        actor_id: &str,
        path: &str,
        seen: &mut HashSet<Arc<str>>,
        slots: &mut Vec<Option<[u32; 3]>>,
    ) {
        let canonical = self
            .canonical_catalog_id(&self.actors, actor_id)
            .unwrap_or_else(|| Arc::from(actor_id));
        if !seen.insert(canonical.clone()) {
            return;
        }
        let Some(records) = self.actors.get(canonical.as_ref()) else {
            return;
        };
        let class = records.last().map(|record| record.class.clone());
        if let Some(class) = class.as_deref() {
            let default_id = format!("__default__:{class}");
            if !canonical.eq_ignore_ascii_case(&default_id) {
                self.collect_actor_index_array(&default_id, path, seen, slots);
            }
        }
        if let Some(parent) = records
            .iter()
            .rev()
            .find_map(|record| record.parent.as_deref())
        {
            self.collect_actor_index_array(parent, path, seen, slots);
        }
        for record in records {
            for node in record
                .nodes
                .iter()
                .filter(|node| node.path.eq_ignore_ascii_case(path))
            {
                let explicit_index = node
                    .attribute("index")
                    .and_then(|value| value.parse::<usize>().ok());
                if node.attribute("removed") == Some("1") {
                    if let Some(index) = explicit_index {
                        if slots.len() <= index {
                            slots.resize(index + 1, None);
                        }
                        slots[index] = None;
                    } else {
                        slots.clear();
                    }
                    continue;
                }
                let component = |upper, lower| {
                    node.attribute(upper)
                        .or_else(|| node.attribute(lower))
                        .map_or(Some(0), |value| value.parse::<u32>().ok())
                };
                let Some(value) = component("X", "x")
                    .zip(component("Y", "y"))
                    .zip(component("Z", "z"))
                    .map(|((x, y), z)| [x, y, z])
                else {
                    continue;
                };
                if let Some(index) = explicit_index {
                    if slots.len() <= index {
                        slots.resize(index + 1, None);
                    }
                    slots[index] = Some(value);
                } else {
                    slots.push(Some(value));
                }
            }
        }
    }

    /// Initial tint inherited by hosted gameplay visuals from their creating
    /// actor. `CActorQuad` segment models rely on this propagation because the
    /// tint message is authored on the composite, not repeated on all three
    /// model actors.
    pub fn gameplay_actor_creation_tint(&self, actor_id: &str, owner: u32) -> Option<[f32; 4]> {
        let unit_name = self
            .actor_declared_unit_name(actor_id)
            .unwrap_or_else(|| Arc::from(actor_id));
        self.actor_creation_tint(actor_id, &unit_name, owner)
    }

    /// Compile only the unit actors bound to the active roster. ActorData is
    /// authoritative for which cast/effect event selects which M3 sequence.
    pub fn gameplay_actor_animation_bindings(
        &self,
        unit_ids: &[Arc<str>],
        ability_ids: &[Arc<str>],
        effect_ids: &[Arc<str>],
        behavior_ids: &[Arc<str>],
    ) -> Vec<GameplayActorAnimationBinding> {
        let ability_ids = ability_ids
            .iter()
            .map(|id| id.to_ascii_lowercase())
            .collect::<HashSet<_>>();
        let effect_ids = effect_ids
            .iter()
            .map(|id| id.to_ascii_lowercase())
            .collect::<HashSet<_>>();
        let behavior_ids = behavior_ids
            .iter()
            .map(|id| id.to_ascii_lowercase())
            .collect::<HashSet<_>>();
        let mut result = Vec::new();
        let mut seen = HashSet::<(String, u8, String, String, String)>::new();
        for unit_id in unit_ids {
            let Some(canonical_unit) = self.canonical_catalog_id(&self.units, unit_id) else {
                continue;
            };
            let Some(actor_ids) = self.unit_actors.get(canonical_unit.as_ref()) else {
                continue;
            };
            for actor_id in actor_ids {
                let mut actions = Vec::new();
                self.collect_actor_actions(actor_id, &mut HashSet::new(), &mut actions);
                let inline_brackets = actions
                    .iter()
                    .filter_map(|action| {
                        let send = self.expand_actor_runtime_tokens(
                            &action.send,
                            actor_id,
                            &canonical_unit,
                        );
                        gameplay_anim_bracket_start_definition(&send)
                    })
                    .map(|(name, open, content, close)| {
                        (name.to_ascii_lowercase(), (open, content, close))
                    })
                    .collect::<HashMap<_, _>>();
                for action in actions {
                    let terms =
                        self.expand_actor_runtime_tokens(&action.terms, actor_id, &canonical_unit);
                    let Some((domain, event_id, phase)) = gameplay_actor_event(&terms) else {
                        continue;
                    };
                    let accepted = match domain {
                        GameplayActorEventDomain::Ability => {
                            ability_ids.contains(&event_id.to_ascii_lowercase())
                        }
                        GameplayActorEventDomain::Effect => {
                            effect_ids.contains(&event_id.to_ascii_lowercase())
                        }
                        GameplayActorEventDomain::Behavior => {
                            behavior_ids.contains(&event_id.to_ascii_lowercase())
                        }
                    };
                    if !accepted {
                        continue;
                    }
                    let send =
                        self.expand_actor_runtime_tokens(&action.send, actor_id, &canonical_unit);
                    let Some((
                        animation_name,
                        animation_properties,
                        continuation_properties,
                        blend_in_seconds,
                        continuation_blend_in_seconds,
                        blend_out_seconds,
                        terminal,
                    )) = gameplay_anim_play_message(&send).map(|(name, properties, play_forever)| {
                        (name, properties, None, None, None, None, !play_forever)
                    })
                        .or_else(|| {
                            let (name, open, content, _) =
                                gameplay_anim_bracket_start_definition(&send)?;
                            Some((name, open, Some(content), None, None, None, false))
                        })
                        .or_else(|| {
                            let bracket_name = gameplay_anim_custom_bracket_start_name(&send)?;
                            let bracket =
                                self.actor_animation_bracket_properties(actor_id, bracket_name)?;
                            Some((
                                Arc::from(bracket_name),
                                bracket.open_properties,
                                Some(bracket.content_properties),
                                bracket.open_blend_in_seconds,
                                bracket.content_blend_in_seconds,
                                None,
                                false,
                            ))
                        })
                        .or_else(|| {
                            let bracket_name = gameplay_anim_bracket_stop_name(&send)?;
                            let close = inline_brackets
                                .get(bracket_name.to_ascii_lowercase().as_str())?
                                .2
                                .clone();
                            Some((Arc::from(bracket_name), close, None, None, None, None, true))
                        })
                        .or_else(|| {
                            let bracket_name = gameplay_anim_custom_bracket_stop_name(&send)?;
                            let bracket =
                                self.actor_animation_bracket_properties(actor_id, bracket_name)?;
                            Some((
                                Arc::from(bracket_name),
                                bracket.close_properties,
                                None,
                                bracket.close_blend_in_seconds,
                                None,
                                bracket.close_blend_out_seconds,
                                true,
                            ))
                        })
                    else {
                        continue;
                    };
                    let (validator_ids, negated_validator_ids) =
                        gameplay_actor_event_validator_conditions(&terms);
                    let key = (
                        canonical_unit.to_ascii_lowercase(),
                        match domain {
                            GameplayActorEventDomain::Ability => 0,
                            GameplayActorEventDomain::Effect => 1,
                            GameplayActorEventDomain::Behavior => 2,
                        },
                        event_id.to_ascii_lowercase(),
                        phase.to_ascii_lowercase(),
                        animation_properties.to_ascii_lowercase(),
                    );
                    if !seen.insert(key) {
                        continue;
                    }
                    result.push(GameplayActorAnimationBinding {
                        unit_id: canonical_unit.clone(),
                        domain,
                        event_id,
                        phase,
                        animation_name,
                        animation_properties,
                        continuation_properties,
                        blend_in_seconds,
                        continuation_blend_in_seconds,
                        blend_out_seconds,
                        terminal,
                        validator_ids: validator_ids.into(),
                        negated_validator_ids: negated_validator_ids.into(),
                    });
                }
            }
        }
        result
    }

    pub fn gameplay_actor_creation_brackets(
        &self,
        actor_id: &str,
    ) -> Vec<GameplayActorCreationBracket> {
        let mut actions = Vec::new();
        self.collect_actor_actions(actor_id, &mut HashSet::new(), &mut actions);
        actions.iter().filter_map(|action| {
            let terms = self.expand_actor_runtime_tokens(&action.terms, actor_id, "##unitName##");
            if !terms.split(';').any(|term| term.trim().eq_ignore_ascii_case("ActorCreation")) {
                return None;
            }
            let message = self.expand_actor_runtime_tokens(&action.send, actor_id, "##unitName##");
            let (name, definition) = if let Some((name, open, content, close)) =
                gameplay_anim_bracket_start_definition(&message)
            {
                (name, GameplayActorAnimationBracketDefinition {
                    open_properties: open,
                    content_properties: content,
                    close_properties: close,
                    open_blend_in_seconds: None,
                    content_blend_in_seconds: None,
                    close_blend_in_seconds: None,
                    close_blend_out_seconds: None,
                })
            } else {
                let name = gameplay_anim_custom_bracket_start_name(&message)?;
                (Arc::from(name), self.actor_animation_bracket_properties(actor_id, name)?)
            };
            let destroy_after_closing = actions.iter().any(|action| {
                let send = self.expand_actor_runtime_tokens(&action.send, actor_id, "##unitName##");
                let terms = self.expand_actor_runtime_tokens(&action.terms, actor_id, "##unitName##");
                let terms = terms.split(';').map(str::trim).collect::<Vec<_>>();
                send.eq_ignore_ascii_case("Destroy") && terms.len() == 2
                    && terms.iter().any(|term| term.eq_ignore_ascii_case("AnimBracketState.*.AfterClosing"))
                    && terms.iter().any(|term| term.eq_ignore_ascii_case(&format!("AnimPlaying {name}")))
            });
            Some(GameplayActorCreationBracket { name, terms, message, definition, destroy_after_closing })
        }).collect()
    }

    /// Resolve the open/content/close animation properties of one named ActorData
    /// `AnimBrackets` record. Array membership is taken from the exact node
    /// parent relationship, so adjacent brackets cannot leak fields into one
    /// another. Named actor layers are checked before their parent/default
    /// chain, matching ordinary effective ActorData lookup.
    fn actor_animation_bracket_properties(
        &self,
        actor_id: &str,
        bracket_name: &str,
    ) -> Option<GameplayActorAnimationBracketDefinition> {
        fn resolve(
            resolver: &CatalogResolver,
            actor_id: &str,
            bracket_name: &str,
            seen: &mut HashSet<Arc<str>>,
        ) -> Option<GameplayActorAnimationBracketDefinition> {
            let canonical = resolver
                .canonical_catalog_id(&resolver.actors, actor_id)
                .unwrap_or_else(|| Arc::from(actor_id));
            if !seen.insert(canonical.clone()) {
                return None;
            }
            let records = resolver.actors.get(canonical.as_ref())?;
            for record in records.iter().rev() {
                for (bracket_index, bracket) in record.nodes.iter().enumerate().rev() {
                    if !bracket.path.eq_ignore_ascii_case("AnimBrackets") {
                        continue;
                    }
                    let child = |suffix: &str| {
                        record.nodes.iter().find(|node| {
                            node.parent == Some(bracket_index as u32)
                                && node
                                    .path
                                    .rsplit('.')
                                    .next()
                                    .is_some_and(|path| path.eq_ignore_ascii_case(suffix))
                        })
                    };
                    let authored_name = bracket
                        .attribute("index")
                        .or_else(|| child("Name").and_then(|node| node.attribute("value")));
                    if !authored_name.is_some_and(|name| name.eq_ignore_ascii_case(bracket_name)) {
                        continue;
                    }
                    let open = child("OpenProps").and_then(|node| node.attribute("value"))?;
                    let content = child("ContentProps").and_then(|node| node.attribute("value"))?;
                    let close = child("CloseProps").and_then(|node| node.attribute("value"))?;
                    let seconds = |suffix: &str| {
                        child(suffix)
                            .and_then(|node| node.attribute("value"))
                            .and_then(|value| value.parse::<f32>().ok())
                            .filter(|value| value.is_finite() && *value >= 0.0)
                    };
                    return Some(GameplayActorAnimationBracketDefinition {
                        open_properties: Arc::from(open),
                        content_properties: Arc::from(content),
                        close_properties: Arc::from(close),
                        open_blend_in_seconds: seconds("OpenBlendIn"),
                        content_blend_in_seconds: seconds("ContentBlendIn"),
                        close_blend_in_seconds: seconds("CloseBlendIn"),
                        close_blend_out_seconds: seconds("CloseBlendOut"),
                    });
                }
            }
            if let Some(parent) = records
                .iter()
                .rev()
                .find_map(|record| record.parent.as_deref())
            {
                if let Some(value) = resolve(resolver, parent, bracket_name, seen) {
                    return Some(value);
                }
            }
            let class = records.last()?.class.as_ref();
            let default_id = format!("__default__:{class}");
            (!canonical.eq_ignore_ascii_case(&default_id))
                .then(|| resolve(resolver, &default_id, bracket_name, seen))
                .flatten()
        }

        resolve(self, actor_id, bracket_name, &mut HashSet::new())
    }

    fn actor_parameter(
        &self,
        actor_id: &str,
        parameter: &str,
        seen: &mut HashSet<Arc<str>>,
    ) -> Option<Arc<str>> {
        let canonical = self
            .canonical_catalog_id(&self.actors, actor_id)
            .unwrap_or_else(|| Arc::from(actor_id));
        if !seen.insert(canonical.clone()) {
            return None;
        }
        let records = self.actors.get(canonical.as_ref())?;
        for record in records.iter().rev() {
            if let Some(value) = record
                .nodes
                .iter()
                .find(|node| node.path.is_empty())
                .and_then(|node| node.attribute(parameter))
            {
                return Some(Arc::from(value));
            }
        }
        if let Some(value) = records
            .iter()
            .rev()
            .find_map(|record| record.parent.as_deref())
            .and_then(|parent| self.actor_parameter(parent, parameter, seen))
        {
            return Some(value);
        }
        let default_id = format!("__default__:{}", records.last()?.class);
        (!canonical.eq_ignore_ascii_case(&default_id))
            .then(|| self.actor_parameter(&default_id, parameter, seen))
            .flatten()
    }

    fn expand_actor_runtime_tokens(
        &self,
        value: &str,
        actor_id: &str,
        unit_name: &str,
    ) -> Arc<str> {
        let mut expanded = value
            .replace("##id##", actor_id)
            .replace("##unitName##", unit_name);
        // ActorAction defaults use parameters such as ##effectLaunch## and
        // ##effectImpact## declared on the concrete child record.  Resolve the
        // finite token set through actor inheritance, preserving an unknown
        // token literally instead of guessing a catalog link.
        for _ in 0..32 {
            let Some(start) = expanded.find("##") else {
                break;
            };
            let Some(relative_end) = expanded[start + 2..].find("##") else {
                break;
            };
            let end = start + 2 + relative_end;
            let token = &expanded[start + 2..end];
            let Some(replacement) = self.actor_parameter(actor_id, token, &mut HashSet::new())
            else {
                break;
            };
            expanded.replace_range(start..end + 2, &replacement);
        }
        Arc::from(expanded)
    }

    fn actor_inherits_named_style(&self, actor_id: &str, needle: &str) -> bool {
        let mut current = self
            .canonical_catalog_id(&self.actors, actor_id)
            .unwrap_or_else(|| Arc::from(actor_id));
        let mut seen = HashSet::<Arc<str>>::new();
        while seen.insert(current.clone()) {
            if current.to_ascii_lowercase().contains(needle) {
                return true;
            }
            let Some(records) = self.actors.get(current.as_ref()) else {
                break;
            };
            let Some(parent) = records
                .iter()
                .rev()
                .find_map(|record| record.parent.as_deref())
            else {
                break;
            };
            current = self
                .canonical_catalog_id(&self.actors, parent)
                .unwrap_or_else(|| Arc::from(parent));
        }
        false
    }

    fn actor_terminal_timer_duration(&self, actor_id: &str) -> Option<f32> {
        let mut actions = Vec::new();
        self.collect_actor_actions(actor_id, &mut HashSet::new(), &mut actions);
        let mut terminal_timers = HashSet::<String>::new();
        for action in &actions {
            let send = action.send.trim();
            if !(send.eq_ignore_ascii_case("Destroy")
                || send.to_ascii_lowercase().starts_with("animbracketstop"))
            {
                continue;
            }
            let terms = action.terms.to_ascii_lowercase();
            if !terms.contains("timerexpired") {
                continue;
            }
            if let Some(name) = actor_term_value(&terms, "timername") {
                terminal_timers.insert(name.to_ascii_lowercase());
            }
        }
        actions
            .iter()
            .filter_map(|action| timer_set_duration_and_name(&action.send))
            .filter(|(_, name)| terminal_timers.contains(&name.to_ascii_lowercase()))
            .map(|(duration, _)| duration)
            .filter(|duration| duration.is_finite() && *duration >= 0.0)
            .max_by(f32::total_cmp)
    }

    fn canonical_catalog_id(
        &self,
        catalog: &HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
        id: &str,
    ) -> Option<Arc<str>> {
        if let Some((canonical, _)) = catalog.get_key_value(id) {
            return Some(canonical.clone());
        }
        let lower = id.to_ascii_lowercase();
        if let Some(canonical) = self.canonical_ids.get(lower.as_str()) {
            if catalog.contains_key(canonical.as_ref()) {
                return Some(canonical.clone());
            }
        }
        // A case-colliding id in another catalog class is extremely unusual,
        // but retain exact compatibility with the old resolver for that case.
        catalog
            .keys()
            .find(|candidate| candidate.as_ref().eq_ignore_ascii_case(id))
            .cloned()
    }

    /// Exact gameplay fields inherited through the active CUnit catalog.
    pub fn unit_spatial_definition(&self, unit_id: &str) -> Option<UnitSpatialDefinition> {
        let canonical = self.canonical_catalog_id(&self.units, unit_id)?;
        let number = |field: &str| {
            self.field(&self.units, &canonical, field, &mut HashSet::new())
                .and_then(|value| self.catalog_number(value.as_ref()))
                .filter(|value| value.is_finite())
        };
        // Missile CUnits are spatially driven by their authored CMover.  The
        // retail MISSILE parent intentionally omits the ordinary locomotion
        // fields used by heroes (Speed, Acceleration, turning rates and push
        // priority).  Treating those absent fields as a malformed CUnit drops
        // every projectile before the runtime pool can be built.  The Missile
        // flag is inherited catalog data, so this remains data-driven rather
        // than relying on unit-name conventions.
        let mover_driven_missile = self
            .field(
                &self.units,
                &canonical,
                "FlagArray.Missile",
                &mut HashSet::new(),
            )
            .is_some_and(|value| value.as_ref() != "0");
        let spatial_number = |field: &str| {
            number(field).or_else(|| mover_driven_missile.then_some(0.0))
        };
        let indexed_mask = |prefix: &str, values: &[(&str, u32)]| {
            values.iter().fold(0_u32, |mask, (index, bit)| {
                let enabled = self
                    .field(
                        &self.units,
                        &canonical,
                        &format!("{prefix}.{index}"),
                        &mut HashSet::new(),
                    )
                    .is_some_and(|value| value.as_ref() != "0");
                if enabled {
                    mask | bit
                } else {
                    mask
                }
            })
        };
        const GROUND: u32 = 1 << 0;
        const STRUCTURE: u32 = 1 << 1;
        const FORCE_FIELD: u32 = 1 << 2;
        const AIR: u32 = 1 << 3;
        const BURROW: u32 = 1 << 4;
        const COLOSSUS: u32 = 1 << 5;
        const MISSILE: u32 = 1 << 6;
        let categories = [
            ("Ground", GROUND),
            ("Structure", STRUCTURE),
            ("ForceField", FORCE_FIELD),
            ("Flying", AIR),
            ("Burrow", BURROW),
            ("Colossus", COLOSSUS),
            ("Missile", MISSILE),
        ];
        let planes = [("Ground", GROUND), ("Air", AIR)];
        let collide_mask = indexed_mask("Collide", &categories);
        let collision_plane = indexed_mask("PlaneArray", &planes);
        let animation_blend_time = self
            .unit_actor_animation_blend_time(&canonical)
            .unwrap_or(0.0);
        let text = |field: &str| {
            self.field(&self.units, &canonical, field, &mut HashSet::new())
                .and_then(|value| self.catalog_scalar_text(value.as_ref(), &mut HashSet::new()))
        };
        let text = UnitSpatialText {
            radius: text("Radius"),
            separation_radius: text("SeparationRadius"),
            sight: text("Sight"),
            speed: text("Speed"),
            acceleration: text("Acceleration"),
            // The common ground units in the motion traces use acceleration for
            // braking when their inherited CUnit has no Deceleration override.
            deceleration: if self.field(&self.units, &canonical, "Deceleration", &mut HashSet::new()).is_some() {
                text("Deceleration")
            } else {
                text("Acceleration")
            },
            lateral_acceleration: text("LateralAcceleration"),
            turning_rate: text("TurningRate"),
            stationary_turning_rate: text("StationaryTurningRate"),
        };
        Some(UnitSpatialDefinition {
            unit_id: canonical.clone(),
            footprint_id: self.field(&self.units, &canonical, "Footprint", &mut HashSet::new()),
            radius: number("Radius")?.max(0.0),
            separation_radius: number("SeparationRadius")?.max(0.0),
            sight: spatial_number("Sight")?.max(0.0),
            speed: spatial_number("Speed")?.max(0.0),
            acceleration: spatial_number("Acceleration")?.max(0.0),
            turning_rate: spatial_number("TurningRate")?.max(0.0),
            stationary_turning_rate: spatial_number("StationaryTurningRate")?.max(0.0),
            animation_blend_time,
            collide_mask,
            collision_plane,
            push_priority: spatial_number("PushPriority")?.clamp(0.0, u16::MAX as f32) as u16,
            text,
        })
    }

    /// Effective scalar text of a catalog value: `$constant` aliases are followed to their final
    /// value; expressions (`op(...)`) are not scalar text and give `None`.
    fn catalog_scalar_text(&self, value: &str, seen: &mut HashSet<String>) -> Option<Arc<str>> {
        let value = value.trim();
        if value.starts_with('$') {
            if value
                .chars()
                .any(|character| character.is_whitespace() || character == '(' || character == ')')
            {
                return None;
            }
            let key = value.to_ascii_lowercase();
            if !seen.insert(key.clone()) {
                return None;
            }
            let resolved = self
                .constants
                .get(key.as_str())
                .and_then(|layers| layers.last())
                .and_then(|constant| self.catalog_scalar_text(constant, seen));
            seen.remove(&key);
            return resolved;
        }
        if value.is_empty() || value.contains('(') {
            return None;
        }
        Some(Arc::from(value))
    }

    /// Resolves the unit actor's native animation cross-fade duration. Hero
    /// actors override this independently (for example Jaina 0.15, Muradin
    /// 0.20 and Kael'thas 0.10), so this must not be a renderer-wide constant.
    pub fn unit_actor_animation_blend_time(&self, unit_id: &str) -> Option<f32> {
        let canonical_unit = self.canonical_catalog_id(&self.units, unit_id)?;
        let actor_id = self
            .unit_actors
            .get(canonical_unit.as_ref())
            .and_then(|records| records.last())?;
        self.field(&self.actors, actor_id, "AnimBlendTime", &mut HashSet::new())
            .and_then(|value| self.catalog_number(value.as_ref()))
            .filter(|value| value.is_finite() && *value >= 0.0)
    }

    /// Effective CActorDoodad visibility opacity used while the local player
    /// occupies the actor's ShrubVision footprint.
    pub fn actor_visible_opacity(&self, actor_id: &str) -> Option<f32> {
        self.field(
            &self.actors,
            actor_id,
            "VisibleOpacity",
            &mut HashSet::new(),
        )
        .and_then(|value| self.catalog_number(value.as_ref()))
        .filter(|value| value.is_finite() && *value >= 0.0)
    }

    /// Effective CActorDoodad fade duration for VisibleOpacity changes.
    pub fn actor_visible_opacity_blend_duration(&self, actor_id: &str) -> Option<f32> {
        self.field(
            &self.actors,
            actor_id,
            "VisibleOpacityBlendDuration",
            &mut HashSet::new(),
        )
        .and_then(|value| self.catalog_number(value.as_ref()))
        .filter(|value| value.is_finite() && *value >= 0.0)
    }

    /// Evaluates the numeric subset of Blizzard's catalog constant language.
    /// HotS serializes gameplay geometry and movement with `$Constant` aliases
    /// and prefix expressions (`+(...)`, `*(...)`, `negate(...)`). Resolving
    /// this here keeps collision, hitboxes and path movement tied to the same
    /// ordered GameData graph as the retail executable.
    fn catalog_number(&self, value: &str) -> Option<f32> {
        self.catalog_number_inner(value, &mut HashSet::new())
    }

    fn catalog_number_inner(&self, value: &str, seen: &mut HashSet<String>) -> Option<f32> {
        let value = value.trim();
        if let Ok(number) = value.parse::<f32>() {
            return number.is_finite().then_some(number);
        }
        if value.starts_with('$')
            && !value
                .chars()
                .any(|character| character.is_whitespace() || character == '(' || character == ')')
        {
            let key = value.to_ascii_lowercase();
            if !seen.insert(key.clone()) {
                return None;
            }
            let resolved = self
                .constants
                .get(key.as_str())
                .and_then(|layers| layers.last())
                .and_then(|constant| self.catalog_number_inner(constant, seen));
            seen.remove(&key);
            return resolved;
        }
        if value.starts_with('(') && value.ends_with(')') {
            return self.catalog_number_inner(&value[1..value.len() - 1], seen);
        }
        let open = value.find('(')?;
        if !value.ends_with(')') {
            return None;
        }
        let operation = value[..open].trim().to_ascii_lowercase();
        let arguments = split_catalog_expression_arguments(&value[open + 1..value.len() - 1]);
        let mut numbers = arguments
            .iter()
            .map(|argument| self.catalog_number_inner(argument, seen))
            .collect::<Option<Vec<_>>>()?;
        if numbers.is_empty() {
            return None;
        }
        let first = numbers.remove(0);
        let result = match operation.as_str() {
            "+" | "add" => numbers.into_iter().fold(first, |value, next| value + next),
            "-" | "subtract" => numbers.into_iter().fold(first, |value, next| value - next),
            "*" | "multiply" => numbers.into_iter().fold(first, |value, next| value * next),
            "/" | "divide" => numbers
                .into_iter()
                .try_fold(first, |value, next| (next != 0.0).then_some(value / next))?,
            "negate" => -first,
            "abs" => first.abs(),
            "sqrt" => (first >= 0.0).then(|| first.sqrt())?,
            "min" => numbers.into_iter().fold(first, f32::min),
            "max" => numbers.into_iter().fold(first, f32::max),
            "pow" => first.powf(*numbers.first()?),
            _ => return None,
        };
        result.is_finite().then_some(result)
    }

    pub fn footprint_for_instance(
        &self,
        instance: &MapActorInstance,
    ) -> Option<FootprintDefinition> {
        let footprint_id = if instance.kind == MapActorKind::Doodad {
            self.field(
                &self.actors,
                &instance.actor_id,
                "Footprint",
                &mut HashSet::new(),
            )
        } else if instance.kind == MapActorKind::Unit {
            self.unit_footprint_id(&instance.actor_id)
        } else {
            None
        }?;
        self.footprint_definition(&footprint_id)
    }

    /// Resolve only the authored CUnit footprint link. Static structures do
    /// not need to satisfy the movable-unit Speed/Acceleration contract just
    /// to contribute their collision geometry to the map pathing lattice.
    pub fn unit_footprint_id(&self, unit_id: &str) -> Option<Arc<str>> {
        let canonical = self.canonical_catalog_id(&self.units, unit_id)?;
        self.field(&self.units, &canonical, "Footprint", &mut HashSet::new())
            .filter(|value| !value.is_empty())
    }

    pub fn footprint_definition(&self, footprint_id: &str) -> Option<FootprintDefinition> {
        self.footprint_definition_inner(footprint_id, &mut HashSet::new())
    }

    fn footprint_definition_inner(
        &self,
        footprint_id: &str,
        seen: &mut HashSet<Arc<str>>,
    ) -> Option<FootprintDefinition> {
        let canonical = self
            .canonical_catalog_id(&self.footprints, footprint_id)
            .unwrap_or_else(|| Arc::from(footprint_id));
        if !seen.insert(canonical.clone()) {
            return None;
        }
        self.footprints.get(canonical.as_ref())?;
        let rows = self.effective_footprint_rows(&canonical, &mut HashSet::new())?;
        if !rows.is_empty() {
            let bounds = self
                .field(
                    &self.footprints,
                    &canonical,
                    "Layers.Check.Area",
                    &mut HashSet::new(),
                )
                .and_then(|value| parse_float_components::<4>(&value))
                .unwrap_or_else(|| {
                    let width = rows.first().map_or(0, |row| row.len()) as f32;
                    let height = rows.len() as f32;
                    [-width * 0.5, -height * 0.5, width * 0.5, height * 0.5]
                });
            let block_vision = self
                .field(
                    &self.footprints,
                    &canonical,
                    "Layers.Place.Positive.BlockVision",
                    &mut HashSet::new(),
                )
                .is_some_and(|value| value.as_ref() != "0");
            let shrub_vision = self
                .field(
                    &self.footprints,
                    &canonical,
                    "Layers.Place.Positive.ShrubVision",
                    &mut HashSet::new(),
                )
                .is_some_and(|value| value.as_ref() != "0");
            return Some(FootprintDefinition {
                id: canonical,
                rows: rows.into(),
                bounds,
                block_vision,
                shrub_vision,
            });
        }
        None
    }

    fn effective_footprint_rows(
        &self,
        footprint_id: &str,
        seen: &mut HashSet<Arc<str>>,
    ) -> Option<Vec<Arc<str>>> {
        let canonical = self
            .canonical_catalog_id(&self.footprints, footprint_id)
            .unwrap_or_else(|| Arc::from(footprint_id));
        if !seen.insert(canonical.clone()) {
            return None;
        }
        let records = self.footprints.get(canonical.as_ref())?;
        let inherited_id = records
            .iter()
            .rev()
            .find_map(|record| record.parent.as_deref())
            .map(Arc::<str>::from)
            .or_else(|| {
                let default_id: Arc<str> = Arc::from("__default__:CFootprint");
                (!canonical.as_ref().eq_ignore_ascii_case(default_id.as_ref())
                    && self.footprints.contains_key(default_id.as_ref()))
                .then_some(default_id)
            });
        let mut rows = inherited_id
            .as_deref()
            .and_then(|parent| self.effective_footprint_rows(parent, seen))
            .map(|rows| rows.into_iter().map(Some).collect::<Vec<_>>())
            .unwrap_or_default();

        for record in records {
            for (name, value) in record.fields.iter() {
                let Some(index) = name
                    .strip_prefix("Layers.Check.Rows.")
                    .and_then(|index| index.parse::<usize>().ok())
                else {
                    continue;
                };
                if rows.len() <= index {
                    rows.resize(index + 1, None);
                }
                rows[index] = Some(value.clone());
            }
        }
        rows.into_iter().collect()
    }

    /// Returns metadata-only coverage of every parsed GameData class. This is
    /// deliberately independent from the subset currently interpreted by the
    /// native renderer.
    pub fn class_coverage(&self) -> Vec<(Arc<str>, usize)> {
        let mut coverage = self
            .raw_class_counts
            .iter()
            .map(|(class, count)| (class.clone(), *count))
            .collect::<Vec<_>>();
        coverage.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        coverage
    }

    pub fn raw_record_count(&self) -> usize {
        self.raw_class_counts.values().copied().sum()
    }

    /// Resolves an actor HostSiteOps chain to the authored M3 attachment query.
    /// Example: StartingBaseVortex -> SOpAttachTarget -> AttachQuery "Target".
    /// Keeping this in the catalog resolver avoids guessing a socket from M3
    /// geometry and also gives the scene the same path for Core shield hosts.
    pub fn actor_host_attachment_query(&self, actor_id: &str) -> Option<Arc<str>> {
        let ops = self.field(
            &self.actors,
            actor_id,
            "HostSiteOps.Ops",
            &mut HashSet::new(),
        )?;
        for op in ops.split_whitespace() {
            if let Some(methods) =
                self.field(&self.actors, op, "AttachQuery.Methods", &mut HashSet::new())
            {
                if !methods.trim().is_empty() && !methods.eq_ignore_ascii_case("IGNORE") {
                    return Some(methods);
                }
            }
        }
        None
    }

    /// Resolve a t3Terrain cliff-set catalog id to its CCliff CliffMesh.
    /// The Core default uses ##id##; map/tileset records can override it with
    /// a completely different Storm_Cliff_* mesh family.
    pub fn cliff_mesh_id(&self, cliff_id: &str) -> Arc<str> {
        let canonical = self.canonical_catalog_id(&self.cliffs, cliff_id);
        self.field(
            &self.cliffs,
            canonical.as_deref().unwrap_or(cliff_id),
            "CliffMesh",
            &mut HashSet::new(),
        )
        .map(|value| {
            let expanded = value.replace("##id##", cliff_id);
            if expanded.trim().is_empty() {
                Arc::from(cliff_id)
            } else {
                Arc::from(expanded)
            }
        })
        .unwrap_or_else(|| Arc::from(cliff_id))
    }

    /// Resolve a t3Terrain cliffDoodad id through TerrainObjectData.xml. HotS
    /// uses CCliffDoodad records for large replacement pieces whose M3 covers
    /// terrain that the ordinary height field must not render.
    pub fn terrain_object_definition(&self, object_id: &str) -> Option<TerrainObjectDefinition> {
        let canonical = self.canonical_catalog_id(&self.terrain_objects, object_id);
        let canonical = canonical.as_deref().unwrap_or(object_id);
        let model = self.field(
            &self.terrain_objects,
            canonical,
            "Model",
            &mut HashSet::new(),
        )?;
        let cells_across = self
            .field(
                &self.terrain_objects,
                canonical,
                "NumCellsAcross",
                &mut HashSet::new(),
            )?
            .parse::<u32>()
            .ok()?
            .saturating_sub(1);
        let cells_down = self
            .field(
                &self.terrain_objects,
                canonical,
                "NumCellsDown",
                &mut HashSet::new(),
            )?
            .parse::<u32>()
            .ok()?
            .saturating_sub(1);
        if model.trim().is_empty() || cells_across == 0 || cells_down == 0 {
            return None;
        }
        Some(TerrainObjectDefinition {
            model,
            cells_across,
            cells_down,
        })
    }

    /// Resolves the authored terrain layer to its DDS inside the mounted HotS
    /// installation. The caller can stream this path through CASC directly.
    pub fn terrain_texture_path(&self, texture_id: &str) -> Option<Arc<str>> {
        self.field(
            &self.terrain_textures,
            texture_id,
            "Texture",
            &mut HashSet::new(),
        )
    }

    /// Resolves the authored per-layer terrain normal/height texture. Retail
    /// terrain blending uses A/G for the normal vector and R as the height
    /// channel when CTerrain HeightMapEnabled is active.
    pub fn terrain_normal_path(&self, texture_id: &str) -> Option<Arc<str>> {
        self.field(
            &self.terrain_textures,
            texture_id,
            "Normalmap",
            &mut HashSet::new(),
        )
    }

    pub fn terrain_height_blend_parameters(&self, texture_id: &str) -> [f32; 2] {
        // Runtime D3D11 capture of retail Cursed Hollow (Base97771) proves the
        // eight RavenCourt terrain layers use this exact height-blend packing.
        // Keep the catalog path for every other tileset, but do not let stale
        // inherited catalog values move Cursed Hollow away from the executable
        // shader state we captured.
        let raven_court = match texture_id.to_ascii_lowercase().as_str() {
            "storm_ravencourt_1" => Some([3.0, 0.05]),
            "storm_ravencourt_2" => Some([3.0, 0.05]),
            "storm_ravencourt_3" => Some([1.0, 0.05]),
            "storm_ravencourt_4" => Some([3.0, 0.05]),
            "storm_ravencourt_5" => Some([3.0, 0.05]),
            "storm_ravencourt_6" => Some([3.0, 0.05]),
            "storm_ravencourt_7" => Some([1.0, 0.05]),
            "storm_ravencourt_8" => Some([3.0, 0.05]),
            _ => None,
        };
        if let Some(parameters) = raven_court {
            return parameters;
        }

        let parse = |field: &str, fallback: f32| {
            self.field(
                &self.terrain_textures,
                texture_id,
                field,
                &mut HashSet::new(),
            )
            .and_then(|raw| raw.parse::<f32>().ok())
            .filter(|value| value.is_finite())
            .unwrap_or(fallback)
        };
        [parse("HeightMapScale", 1.0), parse("HeightMapOffset", 0.0)]
    }

    /// Resolves the battleground's authored CTerrain -> CLight chain.  Unlike
    /// the old renderer constants, this keeps Cursed Hollow's ambient and key
    /// light tied to the live HotS catalog layered with the map override.
    pub fn terrain_lighting_parameters(&self, terrain_id: &str) -> TerrainLightingParameters {
        let canonical_terrain = self.canonical_catalog_id(&self.terrains, terrain_id);
        let canonical_terrain = canonical_terrain.as_deref().unwrap_or(terrain_id);
        let mut style = TerrainLightingParameters::default();
        let terrain_value = |field: &str| {
            self.field(
                &self.terrains,
                canonical_terrain,
                field,
                &mut HashSet::new(),
            )
        };
        if let Some(value) = terrain_value("FogEnabled") {
            style.fog_enabled = value.as_ref() != "0";
        }
        if let Some(raw) = terrain_value("FogColor") {
            // CTerrain FogColor is serialized as A,R,G,B bytes.
            if let Some(argb) = parse_float_components::<4>(&raw) {
                style.fog_color = [argb[1] / 255.0, argb[2] / 255.0, argb[3] / 255.0];
            }
        }
        if let Some(value) = terrain_value("FogDensity").and_then(|raw| raw.parse::<f32>().ok()) {
            if value.is_finite() {
                style.fog_density = value.max(0.0);
            }
        }
        if let Some(value) = terrain_value("FogFalloff").and_then(|raw| raw.parse::<f32>().ok()) {
            if value.is_finite() {
                style.fog_falloff = value.max(0.0);
            }
        }
        if let Some(value) =
            terrain_value("FogStartingHeight").and_then(|raw| raw.parse::<f32>().ok())
        {
            if value.is_finite() {
                style.fog_starting_height = value;
            }
        }
        // Fog and environment-map rotation of the Cursed Hollow tileset, taken
        // from captures; the light itself comes from the catalog like on every
        // other map.
        if canonical_terrain.eq_ignore_ascii_case("StormKingsCrestRavenCourt") {
            // v0.4 full retail material capture, PS CB1 r27-r29.
            // The same value was stable across complete frames 3838/3839.
            // This is the exact p_mEnvironmentMapTransform consumed by
            // PSMaterial.fx before ComputeEnvMappings().
            style.environment_map_transform = [
                [0.515976250, -0.856602907, -0.000146386, 0.141706318],
                [0.856602907, 0.515976131, -0.000133024, -0.067642212],
                [0.000189476, -0.000057242, 0.999999940, -0.000065148],
            ];
            style.fog_enabled = true;
            style.fog_color = [0.17647059, 0.26666668, 0.33725491];
            style.fog_density = 0.06;
            style.fog_falloff = 0.20;
            style.fog_starting_height = -0.90;
        }
        let Some(light_id) = terrain_value("Lighting") else {
            return style;
        };
        // The class default of CTerrain names the light after the terrain itself.
        let light_id = light_id.replace("##id##", canonical_terrain);
        let Some(light) = self.light_info(&light_id, style.fog_color) else {
            return style;
        };
        style.ambient_color = light.ambient_color;
        style.ambient_environment_multiplier = light.ambient_environment_multiplier;
        style.hdr_operator = light.operator_hdr.min(4);
        style.hdr_exposure = light.param("HDRExposure");
        style.hdr_bloom_threshold = light.param("HDRBloomThreshold");
        style.hdr_white_point = light.param("HDRWhitePoint");
        style.color_map = light.color_map();
        style.terrain_specular_exp = light.param("TerrainSpecularExp");
        style.terrain_hdr_diffuse = light.param("TerrainHDRDiffuse");
        style.terrain_hdr_specular = light.param("TerrainHDRSpecular");
        style.shadow_penumbra_size = light.param("ShadowPenumbraSize");
        for (index, directional) in light.directional.iter().enumerate() {
            style.directional_enabled[index] = true;
            style.directional_colors[index] = directional.color;
            style.directional_multipliers[index] = directional.color_multiplier;
            // Source Direction is light travel in HotS X/Y/Z (Z up). Lambert
            // wants surface->light; renderer basis is (X, Z, -Y).
            let [x, y, z] = directional.direction;
            let length = (x * x + y * y + z * z).sqrt();
            if length > 1.0e-6 {
                style.directional_directions[index] = [-x / length, -z / length, y / length];
            }
        }
        let key = &light.directional[0];
        style.key_specular_color = key
            .specular_color
            .map(|component| component * key.specular_multiplier);
        style.light_setups = light.setups(style.fog_color);
        style
    }

    /// Resolves the authored absolute water plane height from CWater.  t3Water
    /// stores the rectangle and CWater id; the vertical level belongs to the
    /// catalog and can inherit from a parent water template.
    pub fn water_height(&self, water_id: &str) -> Option<f32> {
        let canonical_id = self.canonical_catalog_id(&self.waters, water_id);
        let canonical_id = canonical_id.as_deref().unwrap_or(water_id);
        // CWater render values are authored under State[0] in retail HotS.
        // Catalog parsing deliberately flattens nested XML nodes to dotted
        // keys (for example `State.Height`).  Looking only for a top-level
        // `Height` silently missed every Cursed Hollow AshenvaleFelwood
        // template and left the water plane at terrain.standard_height.
        [
            "State.Height",
            "State.WaterHeight",
            "State.Level",
            "Height",
            "WaterHeight",
            "Level",
        ]
        .into_iter()
        .find_map(|field| {
            self.field(&self.waters, canonical_id, field, &mut HashSet::new())
                .and_then(|value| value.parse::<f32>().ok())
                .filter(|value| value.is_finite())
        })
    }

    /// Normalizes the scalar CWater State[0] values consumed by the portable
    /// WGSL pass. The original WaterData remains the source of truth; this is
    /// only the compact immutable renderer-facing subset.
    pub fn water_render_parameters(&self, water_id: &str) -> WaterRenderParameters {
        let canonical_id = self.canonical_catalog_id(&self.waters, water_id);
        let canonical_id = canonical_id.as_deref().unwrap_or(water_id);
        let mut style = WaterRenderParameters::default();
        let value =
            |field: &str| self.field(&self.waters, canonical_id, field, &mut HashSet::new());
        if let Some(parsed) = value("State.Color").and_then(|raw| parse_float_components::<4>(&raw))
        {
            style.color = parsed;
        }
        if let Some(parsed) =
            value("State.UvRate").and_then(|raw| parse_float_components::<4>(&raw))
        {
            style.uv_rate = [parsed[0], parsed[1]];
        }
        if let Some(parsed) = value("TilingFreq").and_then(|raw| parse_float_components::<4>(&raw))
        {
            style.tiling_freq = parsed;
        }
        if let Some(parsed) =
            value("ScrollVectors").and_then(|raw| parse_float_components::<4>(&raw))
        {
            style.scroll_vectors = parsed;
        }
        if let Some(parsed) = value("State.UvRotate").and_then(|raw| raw.parse::<f32>().ok()) {
            if parsed.is_finite() {
                style.uv_rotate = parsed;
            }
        }
        if let Some(parsed) = value("State.Specularity").and_then(|raw| raw.parse::<f32>().ok()) {
            style.specularity = parsed.max(0.0);
        }
        if let Some(parsed) = value("State.SpecularScaler").and_then(|raw| raw.parse::<f32>().ok())
        {
            style.specular_scaler = parsed.max(0.0);
        }
        if let Some(parsed) =
            value("State.ReflectionDistortion").and_then(|raw| raw.parse::<f32>().ok())
        {
            style.reflection_distortion = parsed.max(0.0);
        }
        if let Some(parsed) =
            value("State.RefractionDistortion").and_then(|raw| raw.parse::<f32>().ok())
        {
            style.refraction_distortion = parsed.max(0.0);
        }
        if let Some(parsed) = value("State.MinReflection").and_then(|raw| raw.parse::<f32>().ok()) {
            style.min_reflection = parsed.clamp(0.0, 1.0);
        }
        if let Some(parsed) =
            value("State.ReflectivityPower").and_then(|raw| raw.parse::<f32>().ok())
        {
            style.reflectivity_power = parsed.max(0.01);
        }
        if let Some(path) = value("TextureKey") {
            style.texture_key = Arc::from(path.replace('\\', "/"));
        }
        if let Some(path) = value("ReflectionCubeMap") {
            style.reflection_cube_map = Arc::from(path.replace('\\', "/"));
        }
        if let Some(raw) = value("ReceiveShadows") {
            style.receive_shadows = !matches!(raw.trim(), "" | "0" | "false" | "False");
        }
        style
    }

    /// Returns a fixed CModel scale when the catalog authored identical
    /// ScaleMin/ScaleMax values. Those values are part of the rendered model
    /// definition (many KingsCrest forts/keeps use 0.9) and are independent
    /// from the per-placement StormMap Scale attribute. Random scale ranges are
    /// intentionally left to the runtime rather than guessed here.
    pub fn model_fixed_scale(&self, model_id: &str) -> Option<[f32; 3]> {
        let read = |field: &str| {
            self.field(&self.models, model_id, field, &mut HashSet::new())
                .and_then(|raw| parse_float_components::<3>(&raw))
        };
        let minimum = read("ScaleMin")?;
        let maximum = read("ScaleMax")?;
        if minimum
            .iter()
            .zip(maximum.iter())
            .all(|(left, right)| (left - right).abs() <= 1.0e-4)
        {
            Some([
                (minimum[0] + maximum[0]) * 0.5,
                (minimum[1] + maximum[1]) * 0.5,
                (minimum[2] + maximum[2]) * 0.5,
            ])
        } else {
            None
        }
    }

    /// Resolves the authored low-quality visual selected by CModel. This is
    /// not a generated fallback: both the relationship and the replacement M3
    /// come directly from ModelData. It is useful for projection-only UI
    /// models whose retail low variant carries an ordinary drawable mesh.
    pub fn model_low_quality_visual(&self, model_id: &str) -> Option<(Arc<str>, Arc<str>)> {
        let canonical = self
            .canonical_catalog_id(&self.models, model_id)
            .unwrap_or_else(|| Arc::from(model_id));
        let low_model_id = self.field(
            &self.models,
            &canonical,
            "LowQualityModel",
            &mut HashSet::new(),
        )?;
        let low_model_id = self
            .canonical_catalog_id(&self.models, &low_model_id)
            .unwrap_or(low_model_id);
        let path = self.field(&self.models, &low_model_id, "Model", &mut HashSet::new())?;
        Some((low_model_id, path))
    }

    /// Returns every animation companion authored by CModel. HotS uses both
    /// RequiredAnims/OptionalAnims (value=...) and RequiredAnimsEx
    /// (FilePath=...).  The StormMap catalog parser normalizes the latter to
    /// `RequiredAnimsEx.FilePath`, while this resolver walks inherited model
    /// records and preserves all distinct CASC paths.
    pub fn model_animation_paths(&self, model_id: &str) -> Vec<Arc<str>> {
        let canonical = self
            .canonical_catalog_id(&self.models, model_id)
            .unwrap_or_else(|| Arc::from(model_id));
        let mut result = Vec::new();
        let mut seen_models = HashSet::new();
        self.collect_model_animation_paths(&canonical, &mut seen_models, &mut result);
        let mut seen_paths = HashSet::<String>::new();
        result.retain(|path| {
            let canonical = path.replace('\\', "/").to_ascii_lowercase();
            !canonical.is_empty() && seen_paths.insert(canonical)
        });
        result
    }

    fn collect_model_animation_paths(
        &self,
        model_id: &str,
        seen_models: &mut HashSet<Arc<str>>,
        result: &mut Vec<Arc<str>>,
    ) {
        let canonical = self
            .canonical_catalog_id(&self.models, model_id)
            .unwrap_or_else(|| Arc::from(model_id));
        if !seen_models.insert(canonical.clone()) {
            return;
        }
        let Some(records) = self.models.get(canonical.as_ref()) else {
            return;
        };
        // Parent records establish the base companion set first; later records
        // append/override by animation name when the runtime attaches them.
        for parent in records.iter().filter_map(|record| record.parent.as_deref()) {
            self.collect_model_animation_paths(parent, seen_models, result);
        }
        for record in records {
            for (name, value) in record.fields.iter() {
                let field = name.as_ref();
                let direct = matches!(field, "RequiredAnims" | "OptionalAnims");
                let extended = (field.starts_with("RequiredAnimsEx")
                    || field.starts_with("OptionalAnimsEx"))
                    && field.ends_with("FilePath");
                if direct || extended {
                    result.push(value.clone());
                }
            }
        }
    }

    pub fn resolve(&self, instance: &MapActorInstance) -> Option<ResolvedMapActor> {
        if instance.kind == MapActorKind::Point {
            return None;
        }
        let actor_id = if instance.kind == MapActorKind::Doodad {
            instance.actor_id.clone()
        } else {
            self.unit_actors
                .get(&instance.actor_id)
                .and_then(|records| records.last())
                .cloned()
                .unwrap_or_else(|| instance.actor_id.clone())
        };
        self.resolve_actor_id(
            instance,
            actor_id,
            instance.actor_id.as_ref(),
            instance.kind == MapActorKind::Doodad,
        )
    }

    /// Resolves the placed actor plus visual actors created by its
    /// `ActorCreation -> Create <ActorId>` messages. HotS uses this for effects
    /// that are not referenced by the StormMap object itself (for example the
    /// KingsCrest StartingBaseVortex). Created actors inherit the host actor's
    /// placement transform and owner, but not its StormMap variation selector.
    pub fn resolve_with_created(&self, instance: &MapActorInstance) -> Vec<ResolvedMapActor> {
        self.resolve_with_created_mode(instance, instance.kind == MapActorKind::Doodad)
    }

    /// Resolve a transient gameplay actor graph without inventing the editor
    /// doodad filename fallback. Effect graphs contain sound, force and action
    /// helpers that intentionally have no CModel; their ActorCreation children
    /// must still be traversed, but probing `Assets/Doodads/<id>/<id>.m3` for
    /// every helper creates hundreds of guaranteed CASC misses per scene.
    pub fn resolve_gameplay_with_created(
        &self,
        instance: &MapActorInstance,
    ) -> Vec<ResolvedMapActor> {
        self.resolve_with_created_mode(instance, false)
    }

    fn resolve_with_created_mode(
        &self,
        instance: &MapActorInstance,
        allow_root_doodad_fallback: bool,
    ) -> Vec<ResolvedMapActor> {
        if instance.kind == MapActorKind::Point {
            return Vec::new();
        }
        let root_actor_id = if instance.kind == MapActorKind::Doodad {
            instance.actor_id.clone()
        } else {
            self.unit_actors
                .get(&instance.actor_id)
                .and_then(|records| records.last())
                .cloned()
                .unwrap_or_else(|| instance.actor_id.clone())
        };
        let mut result = Vec::new();
        let root_visual_host = if let Some(root) = self.resolve_actor_id(
            instance,
            root_actor_id.clone(),
            instance.actor_id.as_ref(),
            allow_root_doodad_fallback,
        ) {
            let visual_host = Some((root.actor_id.clone(), root.model_id.clone()));
            result.push(root);
            visual_host
        } else {
            None
        };
        let mut seen = HashSet::new();
        self.collect_created_visual_actors(
            instance,
            &root_actor_id,
            instance.actor_id.as_ref(),
            root_visual_host,
            0,
            &mut seen,
            &mut result,
        );
        result
    }

    fn resolve_actor_id(
        &self,
        instance: &MapActorInstance,
        actor_id: Arc<str>,
        token_unit_name: &str,
        allow_doodad_fallback: bool,
    ) -> Option<ResolvedMapActor> {
        // Resolve the actor's *stable* rendered model rather than blindly
        // using its default `Model` field. HotS buildings commonly default to
        // a `_Birth` model and use actor messages such as `AnimDone Build ->
        // ModelSwap ..._Gate` plus team predicates to select Alliance/Horde
        // geometry. Dropping `<On Terms=... Send=...>` attributes made the
        // viewer render construction/dissolve helpers forever and gave the red
        // side the wrong building family.
        let model_id = self
            .stable_actor_model_id(&actor_id, token_unit_name, instance.owner)
            .or_else(|| self.implicit_actor_model_id(&actor_id))
            .unwrap_or_else(|| actor_id.clone());
        let mut path = self
            .field(&self.models, &model_id, "Model", &mut HashSet::new())
            .or_else(|| {
                allow_doodad_fallback
                    .then(|| Arc::from(format!("Assets\\Doodads\\{model_id}\\{model_id}.m3")))
            })?;
        let expanded = path
            .replace("##id##", &model_id)
            .replace("##unitName##", token_unit_name);
        path = Arc::from(expanded);
        let mut resolved_instance = instance.clone();
        if let Some(actor_scale) = self
            .catalog_reference_number_resolution(&format!("Actor,{actor_id},Scale"))
            .value()
        {
            // CActor.Scale is the authored size of splats/range indicators and
            // other actor-hosted visuals. The catalog resolver also supplies
            // the exact typed engine default (1.0), so this path never needs a
            // guessed fallback.
            resolved_instance.transform =
                resolved_instance.transform * Mat4::from_scale(Vec3::splat(actor_scale));
        }
        if let Some([scale_x, scale_y, scale_z]) = self.model_fixed_scale(&model_id) {
            // CModel scale is authored in the source Z-up basis. Model vertices
            // are normalized to native (x,z,-y), so map the scale axes the same
            // way and compose it in local/model space. This changes only the
            // visual model transform; child actors still inherit the unscaled
            // actor placement in collect_created_visual_actors().
            resolved_instance.transform = resolved_instance.transform
                * Mat4::from_scale(Vec3::new(scale_x, scale_z, scale_y));
        }
        if let Some(actor_tint) =
            self.actor_creation_tint(&actor_id, token_unit_name, instance.owner)
        {
            for (channel, authored) in resolved_instance.tint_color.iter_mut().zip(actor_tint) {
                *channel *= authored;
            }
        }
        Some(ResolvedMapActor {
            instance: resolved_instance,
            actor_id,
            model_id,
            virtual_model_path: path,
            host_actor_id: None,
            host_model_id: None,
        })
    }

    fn collect_created_visual_actors(
        &self,
        host_instance: &MapActorInstance,
        actor_id: &str,
        token_unit_name: &str,
        visual_host: Option<(Arc<str>, Arc<str>)>,
        depth: usize,
        seen: &mut HashSet<Arc<str>>,
        result: &mut Vec<ResolvedMapActor>,
    ) {
        // Actor graphs can contain sound/helper cycles. Visual creation chains
        // used by the map are shallow; cap recursion defensively while still
        // following non-visual helper actors that create a later visual actor.
        if depth >= 16 {
            return;
        }
        let canonical = self
            .canonical_catalog_id(&self.actors, actor_id)
            .unwrap_or_else(|| Arc::from(actor_id));
        if !seen.insert(canonical.clone()) {
            return;
        }
        for created_id in
            self.actor_creation_targets(&canonical, token_unit_name, host_instance.owner)
        {
            let mut child_instance = host_instance.clone();
            child_instance.actor_id = created_id.clone();
            child_instance.variation = 0;
            let child_token_unit_name = self
                .actor_declared_unit_name(&created_id)
                .unwrap_or_else(|| Arc::from(token_unit_name));

            // Non-visual helper actors are common in Blizzard actor graphs.
            // Carry the nearest visual ancestor through them so a later visual
            // child can still resolve HostSiteOps against an actual M3 host.
            let mut child_visual_host = visual_host.clone();
            if let Some(mut child) = self.resolve_actor_id(
                &child_instance,
                created_id.clone(),
                child_token_unit_name.as_ref(),
                false,
            ) {
                if let Some((host_actor_id, host_model_id)) = visual_host.as_ref() {
                    child.host_actor_id = Some(host_actor_id.clone());
                    child.host_model_id = Some(host_model_id.clone());
                }
                child_visual_host = Some((child.actor_id.clone(), child.model_id.clone()));
                result.push(child);
            }
            self.collect_created_visual_actors(
                &child_instance,
                &created_id,
                child_token_unit_name.as_ref(),
                child_visual_host,
                depth + 1,
                seen,
                result,
            );
        }
    }

    fn stable_actor_model_id(
        &self,
        actor_id: &str,
        token_unit_name: &str,
        owner: u32,
    ) -> Option<Arc<str>> {
        self.actor_static_creation_state(actor_id, token_unit_name, owner)
            .0
    }

    /// Resolve the implicit `CActorModel.Model = ##id##` link through actor
    /// inheritance. Blizzard uses this for visual aliases such as
    /// `*NoVisionBlocking`: the derived actor changes only gameplay/editor
    /// fields while retaining the nearest parent's CModel. There is no CModel
    /// (and no M3 path) named after the alias itself.
    ///
    /// The generic Core `CActorModel default="1"` record is class metadata and
    /// therefore has no catalog id. Our compact catalog representation keeps
    /// concrete records only, so reproduce the native lookup by selecting the
    /// nearest actor id in the parent chain that has a concrete CModel record.
    fn implicit_actor_model_id(&self, actor_id: &str) -> Option<Arc<str>> {
        let mut current = self
            .canonical_catalog_id(&self.actors, actor_id)
            .unwrap_or_else(|| Arc::from(actor_id));
        let mut seen = HashSet::<Arc<str>>::new();

        loop {
            if !seen.insert(current.clone()) {
                return None;
            }
            if let Some(model_id) = self.canonical_catalog_id(&self.models, &current) {
                return Some(model_id);
            }
            let records = self.actors.get(current.as_ref())?;
            let parent = records
                .iter()
                .rev()
                .find_map(|record| record.parent.as_deref())?;
            current = self
                .canonical_catalog_id(&self.actors, parent)
                .unwrap_or_else(|| Arc::from(parent));
        }
    }

    /// Returns visual model candidates inherited from the actor's parent
    /// chain, nearest parent first.
    ///
    /// CActorDoodad's class default is `Model = ##id##`.  Derived gameplay
    /// aliases such as `*NoVisionBlocking` inherit the *parent actor's* visual
    /// identity even though no CModel record and no M3 are created for the
    /// alias.  The catalog alone cannot prove whether an implicit asset exists,
    /// so the renderer tries these authored parent candidates only after the
    /// leaf model failed exact CASC resolution.
    pub fn inherited_actor_visual_candidates(
        &self,
        actor_id: &str,
        owner: u32,
    ) -> Vec<(Arc<str>, Arc<str>)> {
        let mut current = self
            .canonical_catalog_id(&self.actors, actor_id)
            .unwrap_or_else(|| Arc::from(actor_id));
        let mut seen = HashSet::<Arc<str>>::new();
        let mut candidates = Vec::<(Arc<str>, Arc<str>)>::new();
        let mut seen_paths = HashSet::<String>::new();

        while seen.insert(current.clone()) {
            let Some(records) = self.actors.get(current.as_ref()) else {
                break;
            };
            let Some(parent) = records
                .iter()
                .rev()
                .find_map(|record| record.parent.as_deref())
            else {
                break;
            };
            let parent = self
                .canonical_catalog_id(&self.actors, parent)
                .unwrap_or_else(|| Arc::from(parent));
            if parent.starts_with("__default__:") {
                break;
            }

            let token_unit_name = self
                .actor_declared_unit_name(&parent)
                .unwrap_or_else(|| parent.clone());
            let model_id = self
                .stable_actor_model_id(&parent, &token_unit_name, owner)
                .or_else(|| self.implicit_actor_model_id(&parent))
                .unwrap_or_else(|| parent.clone());
            let path = self
                .field(&self.models, &model_id, "Model", &mut HashSet::new())
                .unwrap_or_else(|| {
                    Arc::from(format!("Assets\\Doodads\\{model_id}\\{model_id}.m3"))
                });
            let path = Arc::<str>::from(
                path.replace("##id##", &model_id)
                    .replace("##unitName##", &token_unit_name),
            );
            if seen_paths.insert(path.replace('\\', "/").to_ascii_lowercase()) {
                candidates.push((model_id, path));
            }
            current = parent;
        }
        candidates
    }

    /// Executes the finite, deterministic part of HotS actor creation.
    ///
    /// Persistent building visuals are not necessarily created by a literal
    /// `ActorCreation -> Create` message. Retail commonly schedules them with
    /// `TimerSet`, completes a build/core opening animation, then emits a
    /// signal whose handler creates the hosted visual. Evaluating only the
    /// first event loses Sky Temple's tower liquid sphere, Core attachments,
    /// and analogous composite map structures.
    fn actor_static_creation_state(
        &self,
        actor_id: &str,
        token_unit_name: &str,
        owner: u32,
    ) -> (Option<Arc<str>>, Vec<Arc<str>>) {
        let mut current_model = self
            .actor_model_aspect(actor_id, owner)
            .or_else(|| self.field(&self.actors, actor_id, "Model", &mut HashSet::new()))
            .map(|model| expand_actor_tokens(&model, actor_id, token_unit_name));
        let mut actions = Vec::new();
        self.collect_actor_actions(actor_id, &mut HashSet::new(), &mut actions);
        let mut created = Vec::<Arc<str>>::new();
        let mut events = VecDeque::<StaticActorEvent>::new();
        let mut seen_events = HashSet::<StaticActorEvent>::new();
        // AssetPreInit customizes the model link before ActorCreation. Heaven
        // and Hell structures rely on this exact ordering; starting from the
        // fallback Model and skipping this event assigns the Hell family to
        // player 11 as well.
        events.push_back(StaticActorEvent::AssetPreInit);
        events.push_back(StaticActorEvent::ActorCreation);
        // A placed building represents its completed static state. This event
        // advances old actors that signal BuildDone directly rather than
        // starting a named build bracket from ActorCreation.
        events.push_back(StaticActorEvent::AnimDone(Arc::from("build")));

        let mut processed = 0usize;
        while let Some(event) = events.pop_front() {
            if processed >= 64 || !seen_events.insert(event.clone()) {
                continue;
            }
            processed += 1;
            for action in &actions {
                let terms = action.terms.to_ascii_lowercase();
                if terms.contains("isineditor")
                    || !static_actor_event_matches(&terms, &event)
                    || !actor_terms_match_owner(&terms, owner)
                    || !actor_model_name_matches(&terms, current_model.as_deref())
                {
                    continue;
                }
                if let Some(model_swap) = model_swap_target(&action.send) {
                    current_model =
                        Some(expand_actor_tokens(model_swap, actor_id, token_unit_name));
                }
                if let Some(created_id) = create_actor_target(&action.send) {
                    let created_id = expand_actor_tokens(created_id, actor_id, token_unit_name);
                    if !created
                        .iter()
                        .any(|existing| existing.eq_ignore_ascii_case(&created_id))
                    {
                        created.push(created_id);
                    }
                }
                if let Some(timer) = timer_set_target(&action.send) {
                    events.push_back(StaticActorEvent::TimerExpired(Arc::from(timer)));
                }
                if let Some(signal) = signal_target(&action.send) {
                    events.push_back(StaticActorEvent::Signal(Arc::from(signal)));
                }
                if let Some(animation) = initial_animation_target(&action.send) {
                    events.push_back(StaticActorEvent::AnimDone(Arc::from(animation)));
                }
            }
        }
        (current_model, created)
    }

    fn actor_creation_targets(
        &self,
        actor_id: &str,
        token_unit_name: &str,
        owner: u32,
    ) -> Vec<Arc<str>> {
        self.actor_static_creation_state(actor_id, token_unit_name, owner)
            .1
    }

    /// Resolve the inherited ActorCreation `SetTintColor` message that the
    /// retail actor runtime applies before its first frame. Targeting splats use
    /// this exact message for their amber base state; keeping it in actor
    /// resolution also preserves authored tint for every other visual actor.
    fn actor_creation_tint(
        &self,
        actor_id: &str,
        token_unit_name: &str,
        owner: u32,
    ) -> Option<[f32; 4]> {
        let mut actions = Vec::new();
        self.collect_actor_actions(actor_id, &mut HashSet::new(), &mut actions);
        let current_model = self
            .stable_actor_model_id(actor_id, token_unit_name, owner)
            .or_else(|| self.implicit_actor_model_id(actor_id));
        let mut tint = None;
        for action in actions {
            let terms = action.terms.to_ascii_lowercase();
            if !static_actor_event_matches(&terms, &StaticActorEvent::ActorCreation)
                || !actor_terms_match_owner(&terms, owner)
                || !actor_model_name_matches(&terms, current_model.as_deref())
            {
                continue;
            }
            if let Some(authored) = set_tint_color(&action.send) {
                tint = Some(authored);
            }
        }
        tint
    }

    fn actor_model_aspect(&self, actor_id: &str, owner: u32) -> Option<Arc<str>> {
        if owner != 0 {
            if let Some(model) = self.field(
                &self.actors,
                actor_id,
                &format!("ModelAspectSets.Aspects.PlayerId.{owner}.Model"),
                &mut HashSet::new(),
            ) {
                return Some(model);
            }
        }
        let relationships: &[&str] = match owner {
            11 => &["Friendly", "Ally", "Self"],
            12 => &["Enemy"],
            _ => return None,
        };
        relationships.iter().find_map(|relationship| {
            self.field(
                &self.actors,
                actor_id,
                &format!("ModelAspectSets.Aspects.{relationship}.Model"),
                &mut HashSet::new(),
            )
        })
    }

    fn actor_declared_unit_name(&self, actor_id: &str) -> Option<Arc<str>> {
        let canonical = self.canonical_catalog_id(&self.actors, actor_id)?;
        self.actors
            .get(canonical.as_ref())?
            .iter()
            .rev()
            .find_map(|record| record.unit_name.clone())
    }

    /// The actor shows nothing of its own some time after its creation: it plays its opening bracket once and is destroyed
    /// when the bracket closes, or its creation sets its opacity (0 when no value is given) to zero.
    pub fn actor_vanishes_after_creation(&self, actor_id: &str) -> bool {
        let mut actions = Vec::new();
        self.collect_actor_actions(actor_id, &mut HashSet::new(), &mut actions);
        actions.iter().any(|action| {
            if !action.terms.trim().eq_ignore_ascii_case("ActorCreation") || action.target.as_deref().is_some_and(|target| !target.trim().is_empty()) {
                return false;
            }
            let words = action.send.split_whitespace().collect::<Vec<_>>();
            match words.first() {
                Some(message) if message.eq_ignore_ascii_case("AnimBracketStart") => {
                    words.iter().any(|word| word.eq_ignore_ascii_case("ContentPlayOnce"))
                }
                Some(message) if message.eq_ignore_ascii_case("SetOpacity") => {
                    words.get(1).is_none_or(|value| value.parse::<f32>().is_ok_and(|value| value <= 0.0))
                }
                _ => false,
            }
        })
    }

    fn collect_actor_actions(
        &self,
        actor_id: &str,
        seen: &mut HashSet<Arc<str>>,
        result: &mut Vec<hots_formats::stormmap::CatalogAction>,
    ) {
        let canonical = self
            .canonical_catalog_id(&self.actors, actor_id)
            .unwrap_or_else(|| Arc::from(actor_id));
        let unit_name = self
            .actor_declared_unit_name(&canonical)
            .unwrap_or_else(|| canonical.clone());
        let mut layered = Vec::new();
        self.collect_actor_action_layers(&canonical, seen, &mut layered);
        for action in layered {
            if action.removed {
                let removed_terms =
                    self.expand_actor_runtime_tokens(&action.terms, &canonical, &unit_name);
                let removed_send =
                    self.expand_actor_runtime_tokens(&action.send, &canonical, &unit_name);
                result.retain(|candidate| {
                    let terms =
                        self.expand_actor_runtime_tokens(&candidate.terms, &canonical, &unit_name);
                    let send =
                        self.expand_actor_runtime_tokens(&candidate.send, &canonical, &unit_name);
                    !(terms.eq_ignore_ascii_case(&removed_terms)
                        && send.eq_ignore_ascii_case(&removed_send))
                });
            } else {
                result.push(action);
            }
        }
    }

    fn collect_actor_action_layers(
        &self,
        actor_id: &str,
        seen: &mut HashSet<Arc<str>>,
        result: &mut Vec<hots_formats::stormmap::CatalogAction>,
    ) {
        let canonical = self
            .canonical_catalog_id(&self.actors, actor_id)
            .unwrap_or_else(|| Arc::from(actor_id));
        if !seen.insert(canonical.clone()) {
            return;
        }
        let Some(records) = self.actors.get(canonical.as_ref()) else {
            return;
        };
        // Parent messages establish inherited defaults first. Records are
        // retained in catalog load order, so later mod layers naturally win
        // when we overwrite the selected creation/build swap below.
        for parent in records.iter().filter_map(|record| record.parent.as_deref()) {
            self.collect_actor_action_layers(parent, seen, result);
        }
        for record in records {
            result.extend(record.actions.iter().cloned());
        }
    }

    fn field(
        &self,
        catalog: &HashMap<Arc<str>, Vec<hots_formats::stormmap::CatalogRecord>>,
        id: &str,
        field: &str,
        seen: &mut HashSet<Arc<str>>,
    ) -> Option<Arc<str>> {
        if !seen.insert(Arc::from(id)) {
            return None;
        }
        let records = catalog.get(id)?;
        for record in records.iter().rev() {
            if let Some((_, value)) = record
                .fields
                .iter()
                .rev()
                .find(|(name, _)| name.as_ref() == field)
            {
                return Some(value.clone());
            }
        }
        let inherited = records
            .iter()
            .rev()
            .find_map(|record| record.parent.as_deref())
            .and_then(|parent| self.field(catalog, parent, field, seen));
        if inherited.is_some() {
            return inherited;
        }
        let class = records.last()?.class.as_ref();
        let default_id = format!("__default__:{class}");
        if id.eq_ignore_ascii_case(&default_id) {
            None
        } else {
            self.field(catalog, &default_id, field, seen)
        }
    }
}

fn parse_float_components<const N: usize>(value: &str) -> Option<[f32; N]> {
    let parts = value
        .split(|character: char| character.is_whitespace() || character == ',')
        .filter(|part| !part.is_empty())
        .map(str::parse::<f32>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if parts.len() != N || parts.iter().any(|value| !value.is_finite()) {
        return None;
    }
    parts.try_into().ok()
}

fn split_catalog_expression_arguments(value: &str) -> Vec<&str> {
    let mut arguments = Vec::new();
    let mut depth = 0_u32;
    let mut start = None;
    for (index, character) in value.char_indices() {
        match character {
            '(' => {
                depth += 1;
                start.get_or_insert(index);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                start.get_or_insert(index);
            }
            ',' | ' ' | '\t' | '\r' | '\n' if depth == 0 => {
                if let Some(begin) = start.take() {
                    let argument = value[begin..index].trim();
                    if !argument.is_empty() {
                        arguments.push(argument);
                    }
                }
            }
            _ => {
                start.get_or_insert(index);
            }
        }
    }
    if let Some(begin) = start {
        let argument = value[begin..].trim();
        if !argument.is_empty() {
            arguments.push(argument);
        }
    }
    arguments
}

fn model_swap_target(send: &str) -> Option<&str> {
    let mut parts = send.split_whitespace();
    let command = parts.next()?;
    if !command.eq_ignore_ascii_case("ModelSwap")
        && !command.eq_ignore_ascii_case("ModelLinkCustomize")
    {
        return None;
    }
    parts.next().filter(|value| !value.is_empty())
}

fn create_actor_target(send: &str) -> Option<&str> {
    let mut parts = send.split_whitespace();
    let command = parts.next()?;
    if !command.eq_ignore_ascii_case("Create") {
        return None;
    }
    parts.next().filter(|value| !value.is_empty())
}

fn gameplay_create_actor_target(send: &str, source_actor_id: &str) -> Option<Arc<str>> {
    let mut parts = send.split_whitespace();
    if !parts.next()?.eq_ignore_ascii_case("Create") {
        return None;
    }
    Some(Arc::from(
        parts
            .next()
            .filter(|value| !value.is_empty())
            .unwrap_or(source_actor_id),
    ))
}

fn gameplay_stop_actor_message(send: &str) -> bool {
    send.split_whitespace().next().is_some_and(|command| {
        command.eq_ignore_ascii_case("Destroy")
            || command.eq_ignore_ascii_case("AnimBracketStop")
            || command.eq_ignore_ascii_case("AnimBracketStopCustomBlend")
            || command.eq_ignore_ascii_case("AnimClear")
    })
}

fn gameplay_actor_event(terms: &str) -> Option<(GameplayActorEventDomain, Arc<str>, Arc<str>)> {
    for term in terms.split(';').map(str::trim) {
        let (domain, tail) = if let Some(tail) = term.strip_prefix("Abil.") {
            (GameplayActorEventDomain::Ability, tail)
        } else if let Some(tail) = term.strip_prefix("Effect.") {
            (GameplayActorEventDomain::Effect, tail)
        } else if let Some(tail) = term.strip_prefix("Behavior.") {
            (GameplayActorEventDomain::Behavior, tail)
        } else {
            continue;
        };
        let (event_id, phase) = tail.rsplit_once('.')?;
        if event_id.is_empty() || phase.is_empty() {
            continue;
        }
        return Some((domain, Arc::from(event_id), Arc::from(phase)));
    }
    None
}

fn gameplay_actor_event_anchor(terms: &str) -> GameplayActorEventAnchor {
    for term in terms.split(';').map(str::trim) {
        let mut words = term.split_whitespace();
        if !words
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("At"))
        {
            continue;
        }
        return match words
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "caster" | "source" => GameplayActorEventAnchor::Caster,
            "target" => GameplayActorEventAnchor::Target,
            "effect" => GameplayActorEventAnchor::Effect,
            _ => GameplayActorEventAnchor::Default,
        };
    }
    GameplayActorEventAnchor::Default
}

fn gameplay_actor_event_validators(terms: &str) -> Vec<Arc<str>> {
    let mut result = Vec::new();
    let mut seen = HashSet::<String>::new();
    for term in terms.split(';').map(str::trim) {
        let mut words = term.split_whitespace();
        let kind = words.next().unwrap_or_default();
        if !kind.eq_ignore_ascii_case("ValidateUnit")
            && !kind.eq_ignore_ascii_case("ValidateEffect")
        {
            continue;
        }
        let Some(id) = words.next().filter(|value| !value.is_empty()) else {
            continue;
        };
        if seen.insert(id.to_ascii_lowercase()) {
            result.push(Arc::from(id));
        }
    }
    result
}

fn gameplay_actor_event_validator_conditions(terms: &str) -> (Vec<Arc<str>>, Vec<Arc<str>>) {
    let mut positive = Vec::new();
    let mut negative = Vec::new();
    let mut seen_positive = HashSet::<String>::new();
    let mut seen_negative = HashSet::<String>::new();
    for term in terms.split(';').map(str::trim) {
        let mut words = term.split_whitespace();
        let raw_kind = words.next().unwrap_or_default();
        let (negated, kind) = raw_kind
            .strip_prefix('!')
            .map_or((false, raw_kind), |kind| (true, kind));
        if !kind.eq_ignore_ascii_case("ValidateUnit")
            && !kind.eq_ignore_ascii_case("ValidateEffect")
            && !kind.eq_ignore_ascii_case("ValidatePlayer")
        {
            continue;
        }
        let Some(id) = words.next().filter(|value| !value.is_empty()) else {
            continue;
        };
        let key = id.to_ascii_lowercase();
        if negated {
            if seen_negative.insert(key) {
                negative.push(Arc::from(id));
            }
        } else if seen_positive.insert(key) {
            positive.push(Arc::from(id));
        }
    }
    (positive, negative)
}

fn actor_validator_conditions(terms: &str) -> (Vec<Arc<str>>, Vec<Arc<str>>) {
    let mut positive = Vec::new();
    let mut negative = Vec::new();
    let mut seen_positive = HashSet::<String>::new();
    let mut seen_negative = HashSet::<String>::new();
    for term in terms.split(';').map(str::trim) {
        let mut words = term.split_whitespace();
        let raw_kind = words.next().unwrap_or_default();
        let (negated, kind) = raw_kind
            .strip_prefix('!')
            .map_or((false, raw_kind), |kind| (true, kind));
        if !kind.to_ascii_lowercase().starts_with("validate") {
            continue;
        }
        let Some(id) = words.next().filter(|value| !value.is_empty()) else {
            continue;
        };
        let key = id.to_ascii_lowercase();
        if negated {
            if seen_negative.insert(key) {
                negative.push(Arc::from(id));
            }
        } else if seen_positive.insert(key) {
            positive.push(Arc::from(id));
        }
    }
    (positive, negative)
}

fn set_scale_transition(send: &str) -> Option<([f32; 3], f32)> {
    let mut parts = send.split_whitespace();
    if !parts.next()?.eq_ignore_ascii_case("SetScale") {
        return None;
    }
    let scale = parse_float_components::<3>(parts.next()?)?;
    let duration = parts.next()?.parse::<f32>().ok()?;
    (scale.iter().all(|value| value.is_finite() && *value >= 0.0)
        && duration.is_finite()
        && duration >= 0.0)
        .then_some((scale, duration))
}

fn gameplay_anim_play_message(send: &str) -> Option<(Arc<str>, Arc<str>, bool)> {
    let mut parts = send.split_whitespace();
    if !parts.next()?.eq_ignore_ascii_case("AnimPlay") {
        return None;
    }
    let animation_name = parts.next()?.trim();
    let raw_animation_properties = parts.next()?.trim();
    let mut play_forever = false;
    let animation_properties = raw_animation_properties
        .split(',')
        .filter(|property| {
            let is_flag = property.trim().eq_ignore_ascii_case("PlayForever");
            play_forever |= is_flag;
            !is_flag
        })
        .collect::<Vec<_>>()
        .join(",");
    play_forever |= parts.any(|part| part.eq_ignore_ascii_case("PlayForever"));
    if animation_name.is_empty() || animation_properties.is_empty() || animation_properties == "{}"
    {
        return None;
    }
    Some((
        Arc::from(animation_name),
        Arc::from(animation_properties),
        play_forever,
    ))
}

fn gameplay_anim_bracket_start_definition(
    send: &str,
) -> Option<(Arc<str>, Arc<str>, Arc<str>, Arc<str>)> {
    let mut parts = send.split_whitespace();
    if !parts.next()?.eq_ignore_ascii_case("AnimBracketStart") {
        return None;
    }
    let bracket_name = parts.next()?.trim();
    let open_properties = parts.next()?.trim();
    let content_properties = parts.next()?.trim();
    let close_properties = parts.next()?.trim();
    if [
        bracket_name,
        open_properties,
        content_properties,
        close_properties,
    ]
    .iter()
    .any(|value| value.is_empty() || *value == "{}")
    {
        return None;
    }
    Some((
        Arc::from(bracket_name),
        Arc::from(open_properties),
        Arc::from(content_properties),
        Arc::from(close_properties),
    ))
}

fn gameplay_anim_custom_bracket_start_name(send: &str) -> Option<&str> {
    let mut parts = send.split_whitespace();
    if !parts
        .next()?
        .eq_ignore_ascii_case("AnimBracketStartCustomBlend")
    {
        return None;
    }
    let name = parts.next()?.trim();
    (!name.is_empty()).then_some(name)
}

fn gameplay_anim_bracket_stop_name(send: &str) -> Option<&str> {
    gameplay_anim_named_message(send, "AnimBracketStop")
}

fn gameplay_anim_custom_bracket_stop_name(send: &str) -> Option<&str> {
    gameplay_anim_named_message(send, "AnimBracketStopCustomBlend")
}

fn gameplay_anim_named_message<'a>(send: &'a str, command: &str) -> Option<&'a str> {
    let mut parts = send.split_whitespace();
    if !parts.next()?.eq_ignore_ascii_case(command) {
        return None;
    }
    let name = parts.next()?.trim();
    (!name.is_empty()).then_some(name)
}

fn set_tint_color(send: &str) -> Option<[f32; 4]> {
    let mut parts = send.split_whitespace();
    if !parts.next()?.eq_ignore_ascii_case("SetTintColor") {
        return None;
    }
    let [red, green, blue] = parse_float_components::<3>(parts.next()?)?;
    Some([red / 255.0, green / 255.0, blue / 255.0, 1.0])
}

fn timer_set_duration_and_name(send: &str) -> Option<(f32, &str)> {
    let mut parts = send.split_whitespace();
    if !parts.next()?.eq_ignore_ascii_case("TimerSet") {
        return None;
    }
    let duration = parts.next()?.parse::<f32>().ok()?;
    let name = parts.next()?.trim();
    (!name.is_empty()).then_some((duration, name))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum StaticActorEvent {
    AssetPreInit,
    ActorCreation,
    TimerExpired(Arc<str>),
    AnimDone(Arc<str>),
    Signal(Arc<str>),
}

fn static_actor_event_matches(terms_lower: &str, event: &StaticActorEvent) -> bool {
    match event {
        StaticActorEvent::AssetPreInit => terms_lower.contains("assetpreinit"),
        StaticActorEvent::ActorCreation => terms_lower.contains("actorcreation"),
        StaticActorEvent::TimerExpired(name) => {
            terms_lower.contains("timerexpired")
                && actor_term_value(terms_lower, "timername")
                    .is_some_and(|value| value.eq_ignore_ascii_case(name))
        }
        StaticActorEvent::AnimDone(name) => {
            terms_lower.contains("animdone")
                && actor_term_value(terms_lower, "animname")
                    .is_some_and(|value| value.eq_ignore_ascii_case(name))
        }
        StaticActorEvent::Signal(name) => {
            if !terms_lower.contains("signal") {
                return false;
            }
            let name = name.to_ascii_lowercase();
            terms_lower
                .split(|value: char| value.is_whitespace() || value == ';' || value == ',')
                .any(|value| {
                    value
                        .trim_matches('*')
                        .rsplit('.')
                        .next()
                        .is_some_and(|tail| tail == name)
                })
        }
    }
}

fn actor_term_value<'a>(terms: &'a str, key: &str) -> Option<&'a str> {
    let position = terms.find(key)?;
    terms[position + key.len()..]
        .trim_start()
        .split(|value: char| value.is_whitespace() || value == ';' || value == ',')
        .find(|value| !value.is_empty())
}

fn timer_set_target(send: &str) -> Option<&str> {
    let mut parts = send.split_whitespace();
    if !parts.next()?.eq_ignore_ascii_case("TimerSet") {
        return None;
    }
    let _duration = parts.next()?;
    parts.next().filter(|value| !value.is_empty())
}

fn signal_target(send: &str) -> Option<&str> {
    let mut parts = send.split_whitespace();
    if !parts.next()?.eq_ignore_ascii_case("Signal") {
        return None;
    }
    parts.next().filter(|value| !value.is_empty())
}

fn initial_animation_target(send: &str) -> Option<&str> {
    let mut parts = send.split_whitespace();
    let command = parts.next()?;
    if !command.eq_ignore_ascii_case("AnimBracketStart")
        && !command.eq_ignore_ascii_case("AnimPlay")
    {
        return None;
    }
    parts.next().filter(|value| !value.is_empty())
}

fn expand_actor_tokens(value: &str, actor_id: &str, unit_name: &str) -> Arc<str> {
    Arc::from(
        value
            .replace("##id##", actor_id)
            .replace("##unitName##", unit_name),
    )
}

fn actor_model_name_matches(terms_lower: &str, current_model: Option<&str>) -> bool {
    let Some(position) = terms_lower.find("modelname ") else {
        return true;
    };
    let tail = &terms_lower[position + "modelname ".len()..];
    let expected = tail
        .split(|value: char| value.is_whitespace() || value == ';' || value == ',')
        .find(|value| !value.is_empty());
    match (expected, current_model) {
        (Some(expected), Some(current_model)) => current_model.eq_ignore_ascii_case(expected),
        _ => false,
    }
}

fn actor_terms_match_owner(terms_lower: &str, owner: u32) -> bool {
    // Cursed Hollow uses player 11/12 for the two battleground teams, matching
    // the renderer's established team-color mapping. Neutral/world actors must
    // not accidentally satisfy either faction-specific model branch.
    if terms_lower.contains("validateplayer ishorde") && owner != 12 {
        return false;
    }
    if terms_lower.contains("validateplayer isalliance") && owner != 11 {
        return false;
    }
    if terms_lower.contains("casterisplayer11") && owner != 11 {
        return false;
    }
    if terms_lower.contains("casterisplayer12") && owner != 12 {
        return false;
    }

    // Preserve explicit PlayerId predicates when present. The common syntax is
    // `PlayerId 12 12`; treating an unmatched id as false is safer than
    // applying an editor/team model to every owner.
    if let Some(position) = terms_lower.find("playerid ") {
        let tail = &terms_lower[position + "playerid ".len()..];
        let expected = tail
            .split(|value: char| value.is_whitespace() || value == ';' || value == ',')
            .find_map(|value| value.parse::<u32>().ok());
        if let Some(expected) = expected {
            if owner != expected {
                return false;
            }
        }
    }
    true
}

fn terrain_grid_index(
    source_width: usize,
    source_height: usize,
    terrain_width: usize,
    terrain_height: usize,
    x: usize,
    y: usize,
) -> (usize, usize) {
    let mapped_x = if source_width == terrain_width {
        x
    } else {
        x.saturating_mul(source_width) / terrain_width.max(1)
    }
    .min(source_width.saturating_sub(1));
    let mapped_y = if source_height == terrain_height {
        y
    } else {
        y.saturating_mul(source_height) / terrain_height.max(1)
    }
    .min(source_height.saturating_sub(1));
    (mapped_x, mapped_y)
}

fn terrain_cell_cut_reason(
    _terrain: &TerrainDocument,
    cell_flags: Option<&TerrainCellFlags>,
    _cliff_levels: Option<&TerrainCliffLevels>,
    quad_width: usize,
    quad_height: usize,
    x: usize,
    y: usize,
) -> u8 {
    let Some(flags) = cell_flags else {
        return 0;
    };
    let (fx, fy) = terrain_grid_index(
        flags.width as usize,
        flags.height as usize,
        quad_width,
        quad_height,
        x,
        y,
    );
    if flags.is_hidden(fx, fy) {
        return 1;
    }

    // Cliff levels select authored cliff/ramp models; they are not a terrain
    // visibility mask. Visibility has its own independent LFCT bit above.
    // Removing every 2x2 block whose sampled corner levels differ was a
    // renderer inference, not a HotS data path, and punched thousands of
    // rectangular holes around valid cliff models (most visibly on Sky
    // Temple). Keep the height field unless LFCT explicitly hides the cell or
    // a later authored TerrainObject lattice replaces it.
    0
}

impl MapImporter {
    pub fn terrain_cut_counts(
        terrain: &TerrainDocument,
        cell_flags: Option<&TerrainCellFlags>,
        cliff_levels: Option<&TerrainCliffLevels>,
    ) -> [usize; 2] {
        let quad_width = terrain.width.saturating_sub(1) as usize;
        let quad_height = terrain.height.saturating_sub(1) as usize;
        let mut counts = [0usize; 2];
        for y in 0..quad_height {
            for x in 0..quad_width {
                match terrain_cell_cut_reason(
                    terrain,
                    cell_flags,
                    cliff_levels,
                    quad_width,
                    quad_height,
                    x,
                    y,
                ) {
                    1 => counts[0] += 1,
                    2 => counts[1] += 1,
                    _ => {}
                }
            }
        }
        counts
    }

    pub fn import(
        terrain: &TerrainDocument,
        objects: &[PlacedObject],
        water: &[WaterRegion],
    ) -> Result<MapAsset, ImportError> {
        Self::import_with_terrain_visibility(terrain, None, None, objects, water)
    }

    pub fn import_with_cell_flags(
        terrain: &TerrainDocument,
        cell_flags: Option<&TerrainCellFlags>,
        objects: &[PlacedObject],
        water: &[WaterRegion],
    ) -> Result<MapAsset, ImportError> {
        Self::import_with_terrain_visibility(terrain, cell_flags, None, objects, water)
    }

    pub fn import_with_terrain_metadata(
        terrain: &TerrainDocument,
        cell_flags: Option<&TerrainCellFlags>,
        cliff_levels: Option<&TerrainCliffLevels>,
        objects: &[PlacedObject],
        water: &[WaterRegion],
    ) -> Result<MapAsset, ImportError> {
        Self::import_with_terrain_visibility(terrain, cell_flags, cliff_levels, objects, water)
    }

    /// Native t3HeightMap contour statistics:
    /// [missing vertices, fully missing quads, boundary quads, missing triangles].
    pub fn terrain_mask_counts(terrain: &TerrainDocument) -> [usize; 4] {
        let width = terrain.width as usize;
        let height = terrain.height as usize;
        if width < 2 || height < 2 || terrain.terrain_masks.len() != width.saturating_mul(height) {
            return [0; 4];
        }
        let mut counts = [
            terrain
                .terrain_masks
                .iter()
                .filter(|value| **value == 0)
                .count(),
            0,
            0,
            0,
        ];
        for y in 0..height - 1 {
            for x in 0..width - 1 {
                let a = y * width + x;
                let b = a + 1;
                let c = a + width;
                let d = c + 1;
                let present = [a, b, c, d].map(|index| terrain.terrain_masks[index] != 0);
                let present_count = present.iter().filter(|value| **value).count();
                if present_count == 0 {
                    counts[1] += 1;
                } else if present_count != 4 {
                    counts[2] += 1;
                }
                counts[3] += usize::from(!(present[0] && present[2] && present[1]));
                counts[3] += usize::from(!(present[1] && present[2] && present[3]));
            }
        }
        counts
    }

    pub fn import_with_terrain_visibility(
        terrain: &TerrainDocument,
        cell_flags: Option<&TerrainCellFlags>,
        cliff_levels: Option<&TerrainCliffLevels>,
        objects: &[PlacedObject],
        water: &[WaterRegion],
    ) -> Result<MapAsset, ImportError> {
        let width = terrain.width as usize;
        let height = terrain.height as usize;
        if width < 2
            || height < 2
            || terrain.heights.len() != width * height
            || terrain.terrain_masks.len() != width * height
        {
            return Err(ImportError::Invalid("terrain height dimensions"));
        }
        let sample = |x: usize, y: usize| terrain.heights[y * width + x];
        let mut vertices = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let left = sample(x.saturating_sub(1), y);
                let right = sample((x + 1).min(width - 1), y);
                let down = sample(x, y.saturating_sub(1));
                let up = sample(x, (y + 1).min(height - 1));
                let normal = Vec3::new(left - right, 2.0, up - down).normalize_or_zero();
                vertices.push(MeshVertex {
                    position: Vec3::new(
                        terrain.offset[0] + x as f32 * terrain.scale[0],
                        sample(x, y),
                        -(terrain.offset[1] + y as f32 * terrain.scale[1]),
                    ),
                    normal,
                    tangent: Vec4::new(1.0, 0.0, 0.0, 1.0),
                    uv: [
                        Vec2::new(
                            x as f32 / (width - 1) as f32,
                            // t3TextureMasks rows and the directly composed
                            // CASC terrain albedo both keep game-space Y=0 in
                            // row zero. WGPU also samples uploaded row zero at
                            // V=0, so applying the old image-style `1 - v`
                            // here mirrors the authored roads and paint under
                            // otherwise correctly placed objects. This matches
                            // the accepted browser mesh: (x / width, y / height)
                            // with no additional image unpack flip.
                            y as f32 / (height - 1) as f32,
                        ),
                        Vec2::ZERO,
                        Vec2::ZERO,
                        Vec2::ZERO,
                    ],
                    color: Vec4::ONE,
                    bone_indices: [0; 4],
                    bone_weights: [0.0; 4],
                });
            }
        }
        let mut indices = Vec::with_capacity((width - 1) * (height - 1) * 6);
        let quad_width = width - 1;
        let quad_height = height - 1;
        for y in 0..quad_height {
            for x in 0..quad_width {
                if terrain_cell_cut_reason(
                    terrain,
                    cell_flags,
                    cliff_levels,
                    quad_width,
                    quad_height,
                    x,
                    y,
                ) != 0
                {
                    continue;
                }
                let a = (y * width + x) as u32;
                let b = a + 1;
                let c = a + width as u32;
                let d = c + 1;
                // The third uint16 of each t3HeightMap vertex is the retail
                // terrain contour/type value. A triangle exists only when all
                // three authored vertices exist. This keeps detached islands
                // and has no pathing/placement interpretation.
                if terrain.terrain_masks[a as usize] != 0
                    && terrain.terrain_masks[c as usize] != 0
                    && terrain.terrain_masks[b as usize] != 0
                {
                    indices.extend_from_slice(&[a, c, b]);
                }
                if terrain.terrain_masks[b as usize] != 0
                    && terrain.terrain_masks[c as usize] != 0
                    && terrain.terrain_masks[d as usize] != 0
                {
                    indices.extend_from_slice(&[b, c, d]);
                }
            }
        }
        let index_count = indices.len() as u32;
        let mesh = MeshAsset {
            vertices: vertices.into(),
            indices: indices.into(),
            submeshes: Arc::from([Submesh {
                first_index: 0,
                index_count,
                material_slot: 0,
                authored_slot: 0,
                source_region: u32::MAX,
                is_projection: false,
            }]),
        };
        let terrain_height_at = |world_x: f32, world_y: f32| {
            let grid_x =
                ((world_x - terrain.offset[0]) / terrain.scale[0]).clamp(0.0, (width - 1) as f32);
            let grid_y =
                ((world_y - terrain.offset[1]) / terrain.scale[1]).clamp(0.0, (height - 1) as f32);
            let x0 = grid_x.floor() as usize;
            let y0 = grid_y.floor() as usize;
            let x1 = (x0 + 1).min(width - 1);
            let y1 = (y0 + 1).min(height - 1);
            let tx = grid_x - x0 as f32;
            let ty = grid_y - y0 as f32;
            let lower = sample(x0, y0) * (1.0 - tx) + sample(x1, y0) * tx;
            let upper = sample(x0, y1) * (1.0 - tx) + sample(x1, y1) * tx;
            lower * (1.0 - ty) + upper * ty
        };
        let actors = objects
            .iter()
            .filter(|object| !object.hidden && !object.no_create)
            .map(|object| {
                let kind = match object.kind {
                    PlacedObjectKind::Unit => MapActorKind::Unit,
                    PlacedObjectKind::Doodad => MapActorKind::Doodad,
                    PlacedObjectKind::Point => MapActorKind::Point,
                };
                // Object placement has explicit HeightAbsolute/HeightOffset
                // semantics. Z=0 otherwise conforms to terrain; legacy maps
                // can still carry an explicit non-zero Z without either flag.
                // Treating every non-zero Z as absolute misplaced offset
                // doodads, while treating every zero as world zero buried most
                // units below Cursed Hollow's raised terrain.
                let authored_height = object.position[2];
                let terrain_height = terrain_height_at(object.position[0], object.position[1]);
                let world_height = if object.height_absolute {
                    authored_height
                } else if object.height_offset {
                    terrain_height + authored_height
                } else if authored_height.abs() > 0.001 {
                    // Legacy maps sometimes author an explicit Z without the
                    // newer placement flags. Preserve that established form.
                    authored_height
                } else {
                    terrain_height
                };
                let transform = Mat4::from_scale_rotation_translation(
                    Vec3::new(object.scale[0], object.scale[2], object.scale[1]),
                    Quat::from_rotation_y(object.rotation)
                        * Quat::from_rotation_x(object.pitch)
                        * Quat::from_rotation_z(-object.roll),
                    Vec3::new(object.position[0], world_height, -object.position[1]),
                );
                // ObjectPoint Type is commonly just `Normal`; its Name is the
                // semantic identifier used by battleground scripts (camp mob
                // slots, captains, Grave Golem markers, etc.). Preserve that
                // name in the normalized point actor so runtime synthesis does
                // not silently lose the whole camp layer. Units/doodads keep
                // their catalog type as before.
                let actor_id = if kind == MapActorKind::Point && !object.name.is_empty() {
                    object.name.clone()
                } else {
                    object.object_type.clone()
                };
                MapActorInstance {
                    source_id: object.id,
                    kind,
                    actor_id,
                    transform,
                    runtime_root_transform: None,
                    tint_color: object.tint_color,
                    variation: object.variation,
                    team_color: object.team_color,
                    owner: object.player,
                }
            })
            .collect::<Vec<_>>();
        let water = water
            .iter()
            .map(|region| WaterSurface {
                material_id: region.water_id.clone(),
                bounds: region.bounds,
                height: terrain.standard_height,
            })
            .collect::<Vec<_>>();
        Ok(MapAsset {
            terrain: TerrainAsset {
                mesh,
                width: terrain.width,
                height: terrain.height,
                world_bounds: [
                    terrain.offset[0],
                    terrain.offset[1],
                    terrain.offset[0] + (terrain.width - 1) as f32 * terrain.scale[0],
                    terrain.offset[1] + (terrain.height - 1) as f32 * terrain.scale[1],
                ],
                source_texture_ids: terrain.texture_ids.clone(),
            },
            actors: actors.into(),
            water: water.into(),
        })
    }
}

impl ModelImporter {
    /// Reads an M3A animation companion without attempting to decode mesh
    /// payloads. HotS keeps many mercenary/hero sequences in a sibling M3A;
    /// the companion still contains the complete SEQS/STG/STC graph and the
    /// matching bone animation ids, but its vertex section is intentionally
    /// not a standalone renderable model.
    pub fn import_animation_clips(
        document: &M3Document,
    ) -> Result<Vec<AnimationClip>, ImportError> {
        let model = document.model_view()?;
        import_animations(document, &model)
    }

    pub fn import(document: &M3Document) -> Result<ImportedModel, ImportError> {
        let model = document.model_view()?;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut submeshes = Vec::new();

        // A missing U8__ vertex payload is a valid M3 shape. Retail HotS ships
        // many effect-only models (PAR_/RIB_/LITE) whose MODL vertex reference
        // is either empty or a non-U8__ placeholder. Entries alone therefore
        // cannot prove a mesh exists; only decode an actual U8__ section. This
        // keeps HeroRespawn and the other meshless retail effects on the effect
        // import path instead of rejecting them against vFlags.
        let has_vertex_payload = model.vertices.entries != 0
            && document
                .sections()
                .get(model.vertices.index.0 as usize)
                .is_some_and(|section| section.tag == *b"U8__" && section.count != 0);
        if has_vertex_payload {
            let layout = VertexLayout::from_flags(model.vertex_flags)?;
            let raw_vertices = document.view(model.vertices)?;
            let vertex_bytes = raw_vertices.meta.count as usize;
            if vertex_bytes > raw_vertices.bytes.len() || vertex_bytes % layout.stride != 0 {
                return Err(ImportError::Invalid(
                    "размер массива вершин не соответствует vFlags",
                ));
            }
            vertices = raw_vertices
                .bytes
                .get(..vertex_bytes)
                .ok_or(ImportError::Truncated)?
                .chunks_exact(layout.stride)
                .map(|bytes| layout.decode(bytes))
                .collect::<Result<Vec<_>, _>>()?;

            let mut uv_region_transformed = vec![false; vertices.len()];
            // M3 stores the four packed vertex bone indices relative to the
            // owning REGN's bone-lookup window.  Shipped HotS models may repeat
            // or overlap a REGN vertex range for another batch/material.  The
            // decoded vertex array is shared, so converting an overlapping
            // range twice treats an already-global bone index as a local one
            // and tears skinned meshes apart.  UVs already had the equivalent
            // one-shot guard; bone lookup needs the same ownership rule.
            let mut bone_region_mapped = vec![false; vertices.len()];
            let bone_lookup = if model.bone_lookup.entries != 0 {
                read_u16_array(document.view(model.bone_lookup)?)?
            } else {
                Vec::new()
            };
            if model.divisions.entries != 0 {
                let divisions = document.view(model.divisions)?;
                for division_index in 0..divisions.meta.count as usize {
                    let division = divisions.entry(division_index)?;
                    let faces_ref = reference(division, 0)?;
                    let regions_ref = reference(division, 12)?;
                    let batches_ref = reference(division, 24)?;
                    if faces_ref.entries == 0
                        || regions_ref.entries == 0
                        || batches_ref.entries == 0
                    {
                        continue;
                    }
                    let faces = read_u16_array(document.view(faces_ref)?)?;
                    let regions = document.view(regions_ref)?;
                    let batches = document.view(batches_ref)?;
                    for region_index in 0..regions.meta.count as usize {
                        let region =
                            Region::decode(regions.meta.version, regions.entry(region_index)?)?;
                        apply_region_uv_transform(
                            &mut vertices,
                            &mut uv_region_transformed,
                            region,
                            layout.uv_count,
                        )?;
                        map_region_bones(
                            &mut vertices,
                            &mut bone_region_mapped,
                            &bone_lookup,
                            region,
                        )?;
                    }
                    for batch_index in 0..batches.meta.count as usize {
                        let batch =
                            Batch::decode(batches.meta.version, batches.entry(batch_index)?)?;
                        let region = Region::decode(
                            regions.meta.version,
                            regions.entry(batch.region_index as usize)?,
                        )?;
                        let start = region.first_face as usize;
                        let end = start
                            .checked_add(region.face_count as usize)
                            .ok_or(ImportError::Overflow)?;
                        let region_faces = faces
                            .get(start..end)
                            .ok_or(ImportError::Invalid("REGN выходит за faces"))?;
                        let first_index = indices.len() as u32;
                        for triangle in region_faces.chunks_exact(3) {
                            let mut decoded = [0_u32; 3];
                            for (slot, local) in decoded.iter_mut().zip(triangle) {
                                *slot = if regions.meta.version <= 2 {
                                    u32::from(*local)
                                } else {
                                    region
                                        .first_vertex
                                        .checked_add(u32::from(*local))
                                        .ok_or(ImportError::Overflow)?
                                };
                            }
                            if decoded
                                .iter()
                                .all(|index| (*index as usize) < vertices.len())
                                && decoded[0] != decoded[1]
                                && decoded[1] != decoded[2]
                                && decoded[0] != decoded[2]
                            {
                                indices.extend(decoded);
                            }
                        }
                        submeshes.push(Submesh {
                            first_index,
                            index_count: indices.len() as u32 - first_index,
                            material_slot: batch.material_reference,
                            authored_slot: batch.material_reference,
                            source_region: batch.region_index as u32,
                            is_projection: false,
                        });
                    }
                }
            }
        }

        // A DIV_ batch may reference a CMP_ composite rather than one MAT_
        // directly. Composite sections are real ordered render passes over the
        // same geometry (gate forcefields and the Nexus attachment both use
        // this). Flatten them to their referenced MATM slots here so every
        // renderer sees the authored passes instead of dropping source family 3.
        expand_composite_submeshes(document, &model, &mut submeshes)?;

        // M3 terrain projections (PROJ) are authored geometry just like the
        // ordinary DIV_/REGN mesh, but the game expands their boxes into a
        // shallow quad at runtime. Keep that expansion in the format importer
        // so every renderer receives the same complete CASC model. This is
        // required for floor seams, grates, opening rings and contact splats.
        let imported_skeleton = import_skeleton(document, model.bones, model.inverse_bind)?;
        append_projection_geometry(
            document,
            model.projections,
            imported_skeleton.as_ref(),
            &mut vertices,
            &mut indices,
            &mut submeshes,
        )?;

        let mut material_store = AssetStore::default();
        let mut material_handles = Vec::new();
        let material_refs = document.view(model.material_references)?;
        let standard_materials = document.view(model.standard_materials)?;
        let displacement_materials = (model.displacement_materials.entries != 0)
            .then(|| document.view(model.displacement_materials))
            .transpose()?;
        let composite_materials = (model.composite_materials.entries != 0)
            .then(|| document.view(model.composite_materials))
            .transpose()?;
        let terrain_materials = (model.terrain_materials.entries != 0)
            .then(|| document.view(model.terrain_materials))
            .transpose()?;
        let volume_materials = (model.volume_materials.entries != 0)
            .then(|| document.view(model.volume_materials))
            .transpose()?;
        let creep_materials = (model.creep_materials.entries != 0)
            .then(|| document.view(model.creep_materials))
            .transpose()?;
        let volume_noise_materials = model
            .volume_noise_materials
            .filter(|reference| reference.entries != 0)
            .map(|reference| document.view(reference))
            .transpose()?;
        let splat_terrain_bake_materials = model
            .splat_terrain_bake_materials
            .filter(|reference| reference.entries != 0)
            .map(|reference| document.view(reference))
            .transpose()?;
        let reflection_materials = model
            .reflection_materials
            .filter(|reference| reference.entries != 0)
            .map(|reference| document.view(reference))
            .transpose()?;
        let lens_flare_materials = model
            .lens_flare_materials
            .filter(|reference| reference.entries != 0)
            .map(|reference| document.view(reference))
            .transpose()?;
        let buffer_materials = model
            .buffer_materials
            .filter(|reference| reference.entries != 0)
            .map(|reference| document.view(reference))
            .transpose()?;
        for index in 0..material_refs.meta.count as usize {
            let entry = material_refs.entry(index)?;
            let material_type = u32_at(entry, 0)?;
            let material_index = u32_at(entry, 4)? as usize;
            let material = match material_type {
                1 if material_index < standard_materials.meta.count as usize => {
                    import_standard_material(document, standard_materials, material_index)?
                }
                2 if displacement_materials
                    .is_some_and(|materials| material_index < materials.meta.count as usize) =>
                {
                    import_layered_material(
                        document,
                        displacement_materials.expect("checked above"),
                        material_index,
                        2,
                        &[
                            (36, TextureSemantic::Normal),
                            (48, TextureSemantic::AlphaMask),
                        ],
                        1,
                        true,
                    )?
                }
                3 if composite_materials
                    .is_some_and(|materials| material_index < materials.meta.count as usize) =>
                {
                    raw_graph_material(
                        composite_materials.expect("checked above"),
                        material_index,
                        3,
                        1,
                        true,
                    )?
                }
                4 if terrain_materials
                    .is_some_and(|materials| material_index < materials.meta.count as usize) =>
                {
                    import_layered_material(
                        document,
                        terrain_materials.expect("checked above"),
                        material_index,
                        4,
                        &[(12, TextureSemantic::Diffuse)],
                        0,
                        false,
                    )?
                }
                5 if volume_materials
                    .is_some_and(|materials| material_index < materials.meta.count as usize) =>
                {
                    import_layered_material(
                        document,
                        volume_materials.expect("checked above"),
                        material_index,
                        5,
                        &[
                            (40, TextureSemantic::Diffuse),
                            (52, TextureSemantic::Resource),
                            (64, TextureSemantic::Resource),
                        ],
                        1,
                        true,
                    )?
                }
                7 if creep_materials
                    .is_some_and(|materials| material_index < materials.meta.count as usize) =>
                {
                    import_layered_material(
                        document,
                        creep_materials.expect("checked above"),
                        material_index,
                        7,
                        &[(12, TextureSemantic::Diffuse)],
                        1,
                        true,
                    )?
                }
                8 if volume_noise_materials
                    .is_some_and(|materials| material_index < materials.meta.count as usize) =>
                {
                    import_layered_material(
                        document,
                        volume_noise_materials.expect("checked above"),
                        material_index,
                        8,
                        &[
                            (80, TextureSemantic::Diffuse),
                            (92, TextureSemantic::Resource),
                            (104, TextureSemantic::Resource),
                        ],
                        1,
                        true,
                    )?
                }
                9 if splat_terrain_bake_materials
                    .is_some_and(|materials| material_index < materials.meta.count as usize) =>
                {
                    import_layered_material(
                        document,
                        splat_terrain_bake_materials.expect("checked above"),
                        material_index,
                        9,
                        &[
                            (12, TextureSemantic::Diffuse),
                            (24, TextureSemantic::Normal),
                            (36, TextureSemantic::Specular),
                        ],
                        1,
                        true,
                    )?
                }
                10 if reflection_materials
                    .is_some_and(|materials| material_index < materials.meta.count as usize) =>
                {
                    let materials = reflection_materials.expect("checked above");
                    let fields: &[(usize, TextureSemantic)] = if materials.meta.version == 1 {
                        &[
                            (56, TextureSemantic::Normal),
                            (68, TextureSemantic::AlphaMask),
                        ]
                    } else {
                        &[
                            (116, TextureSemantic::Normal),
                            (128, TextureSemantic::AlphaMask),
                            (140, TextureSemantic::Resource),
                        ]
                    };
                    import_layered_material(
                        document,
                        materials,
                        material_index,
                        10,
                        fields,
                        1,
                        true,
                    )?
                }
                11 if lens_flare_materials
                    .is_some_and(|materials| material_index < materials.meta.count as usize) =>
                {
                    import_layered_material(
                        document,
                        lens_flare_materials.expect("checked above"),
                        material_index,
                        11,
                        &[
                            (12, TextureSemantic::Emissive),
                            (24, TextureSemantic::Resource),
                        ],
                        2,
                        true,
                    )?
                }
                12 if buffer_materials
                    .is_some_and(|materials| material_index < materials.meta.count as usize) =>
                {
                    import_buffer_material(
                        document,
                        buffer_materials.expect("checked above"),
                        material_index,
                    )?
                }
                _ => raw_graph_material(
                    material_refs,
                    index,
                    material_type.min(255) as u8,
                    0,
                    false,
                )?,
            };
            material_handles.push(material_store.insert(material));
        }

        let mut mesh_store = AssetStore::default();
        let mesh_handles: Arc<[Handle<MeshAsset>]> =
            if vertices.is_empty() && indices.is_empty() && submeshes.is_empty() {
                Arc::from([])
            } else {
                let mesh = mesh_store.insert(MeshAsset {
                    vertices: vertices.into(),
                    indices: indices.into(),
                    submeshes: submeshes.into(),
                });
                Arc::from([mesh])
            };

        let mut skeleton_store = AssetStore::default();
        let skeleton = imported_skeleton.map(|asset| skeleton_store.insert(asset));
        let mut animation_store = AssetStore::default();
        let mut animation_handles = Vec::new();
        for clip in import_animations(document, &model)? {
            animation_handles.push(animation_store.insert(clip));
        }
        let mut effect_store = AssetStore::default();
        let effect_handles = import_effects(document, &model, &material_handles)?
            .into_iter()
            .map(|effect| effect_store.insert(effect))
            .collect::<Vec<_>>();
        let attachments = import_attachment_points(document, &model)?;
        let asset = ModelAsset {
            meshes: mesh_handles,
            skeleton,
            materials: material_handles.into(),
            animations: animation_handles.into(),
            effects: effect_handles.into(),
            attachments: attachments.into(),
        };
        Ok(ImportedModel {
            asset,
            meshes: mesh_store,
            skeletons: skeleton_store,
            materials: material_store,
            animations: animation_store,
            effects: effect_store,
            residency: Residency::CpuReady,
        })
    }
}

fn expand_composite_submeshes(
    document: &M3Document,
    model: &hots_formats::ModelView,
    submeshes: &mut Vec<Submesh>,
) -> Result<(), ImportError> {
    if model.material_references.entries == 0 || model.composite_materials.entries == 0 {
        return Ok(());
    }
    let material_refs = document.view(model.material_references)?;
    let composites = document.view(model.composite_materials)?;
    if composites.meta.version != 2 {
        return Err(ImportError::Version(*b"CMP_", composites.meta.version));
    }

    let original = std::mem::take(submeshes);
    let mut expanded = Vec::with_capacity(original.len());
    for submesh in original {
        let slot = submesh.material_slot as usize;
        if slot >= material_refs.meta.count as usize {
            expanded.push(submesh);
            continue;
        }
        let material_ref = material_refs.entry(slot)?;
        if u32_at(material_ref, 0)? != 3 {
            expanded.push(submesh);
            continue;
        }
        let composite_index = u32_at(material_ref, 4)? as usize;
        if composite_index >= composites.meta.count as usize {
            expanded.push(submesh);
            continue;
        }
        let composite = composites.entry(composite_index)?;
        let sections_ref = reference(composite, 16)?;
        if sections_ref.entries == 0 {
            continue;
        }
        let sections = document.view(sections_ref)?;
        if sections.meta.version != 0 {
            return Err(ImportError::Version(*b"CMS_", sections.meta.version));
        }
        let mut pass_count = 0usize;
        for section_index in 0..sections.meta.count as usize {
            let section = sections.entry(section_index)?;
            let referenced_slot = u32_at(section, 0)? as usize;
            if referenced_slot >= material_refs.meta.count as usize
                || referenced_slot > u16::MAX as usize
            {
                continue;
            }
            let mut pass = submesh;
            pass.material_slot = referenced_slot as u16;
            expanded.push(pass);
            pass_count += 1;
        }
        if pass_count == 0 {
            expanded.push(submesh);
        }
    }
    *submeshes = expanded;
    Ok(())
}

#[derive(Clone, Copy)]
struct ParticleOffsets {
    emission_speed: usize,
    lifespan: usize,
    z_acceleration: usize,
    size_middle: usize,
    color_middle: usize,
    alpha_middle: usize,
    size1: Option<usize>,
    color1: usize,
    max_particles: usize,
    emission_rate: usize,
    area_type: usize,
    area_size: usize,
    area_radius: usize,
    emission_type: usize,
    size2: usize,
    color2: usize,
    atlas: usize,
    phase1_length: usize,
    columns: usize,
    particle_type: usize,
    ratio: usize,
    flags: usize,
}

fn particle_offsets(version: u32) -> Option<ParticleOffsets> {
    let modern = version >= 17;
    let v24 = version == 24;
    let (
        flags,
        max_particles,
        emission_rate,
        area_type,
        area_size,
        emission_type,
        size2,
        color2,
        atlas,
        phase1_length,
        columns,
        particle_type,
        ratio,
    ) = if modern {
        (
            if version >= 24 {
                1232
            } else if version >= 22 {
                1228
            } else {
                1208
            },
            if v24 { 400 } else { 396 },
            if v24 { 404 } else { 400 },
            if v24 { 424 } else { 420 },
            if v24 { 428 } else { 424 },
            if v24 { 552 } else { 548 },
            if v24 { 560 } else { 556 },
            if v24 { 640 } else { 636 },
            if v24 { 720 } else { 716 },
            if v24 { 724 } else { 720 },
            if v24 { 728 } else { 724 },
            if v24 { 772 } else { 768 },
            if v24 { 776 } else { 772 },
        )
    } else {
        match version {
            10 => (
                1172, 384, 388, 408, 412, 524, 532, 612, 692, 696, 700, 736, 740,
            ),
            11 => (
                1176, 388, 392, 412, 416, 528, 536, 616, 696, 700, 704, 740, 744,
            ),
            12 => (
                1188, 392, 396, 416, 420, 532, 540, 620, 700, 704, 708, 752, 756,
            ),
            14 => (
                1216, 408, 412, 432, 436, 560, 568, 648, 728, 732, 736, 780, 784,
            ),
            _ => return None,
        }
    };
    matches!(
        version,
        10 | 11 | 12 | 14 | 17 | 18 | 19 | 21 | 22 | 23 | 24
    )
    .then_some(ParticleOffsets {
        emission_speed: if modern { 12 } else { 8 },
        lifespan: 132,
        z_acceleration: if modern { 184 } else { 188 },
        size_middle: if modern {
            188
        } else if version <= 11 {
            228
        } else {
            192
        },
        color_middle: if modern {
            192
        } else if version <= 11 {
            332
        } else {
            196
        },
        alpha_middle: if modern {
            196
        } else if version <= 11 {
            336
        } else {
            200
        },
        size1: (version >= 12).then_some(if modern {
            220
        } else if version == 14 {
            224
        } else {
            208
        }),
        color1: if modern {
            292
        } else if version == 14 {
            296
        } else if version >= 12 {
            280
        } else {
            272
        },
        max_particles,
        emission_rate,
        area_type,
        area_size,
        area_radius: area_size + 72,
        emission_type,
        size2,
        color2,
        atlas,
        phase1_length,
        columns,
        particle_type,
        ratio,
        flags,
    })
}

/// The reference that switches a ribbon on and off: right before its flags.
fn ribbon_active_offset(version: u32) -> usize {
    468 + usize::from(version >= 9) * 4 - 20
}

fn animation_float(bytes: &[u8], offset: usize, fallback: f32) -> f32 {
    f32_at(bytes, offset + 8)
        .ok()
        .filter(|value| value.is_finite())
        .unwrap_or(fallback)
}

fn animation_vec3(bytes: &[u8], offset: usize, fallback: Vec3) -> Vec3 {
    let value = Vec3::new(
        animation_float(bytes, offset, fallback.x),
        f32_at(bytes, offset + 12).unwrap_or(fallback.y),
        f32_at(bytes, offset + 16).unwrap_or(fallback.z),
    );
    value.is_finite().then_some(value).unwrap_or(fallback)
}

fn animation_color(bytes: &[u8], offset: usize) -> Vec4 {
    bytes
        .get(offset + 8..offset + 12)
        .map_or(Vec4::ONE, |bgra| {
            Vec4::new(
                bgra[2] as f32 / 255.0,
                bgra[1] as f32 / 255.0,
                bgra[0] as f32 / 255.0,
                bgra[3] as f32 / 255.0,
            )
        })
}

fn import_effects(
    document: &M3Document,
    model: &hots_formats::ModelView,
    material_handles: &[Handle<MaterialAsset>],
) -> Result<Vec<EffectAsset>, ImportError> {
    let mut result = Vec::new();
    if model.particles.entries != 0 {
        let particles = document.view(model.particles)?;
        let offsets = particle_offsets(particles.meta.version)
            .ok_or(ImportError::Version(*b"PAR_", particles.meta.version))?;
        for index in 0..particles.meta.count as usize {
            let entry = particles.entry(index)?;
            let material_reference_index = u32_at(entry, 4)? as usize;
            let Some(material) = material_handles.get(material_reference_index).cloned() else {
                continue;
            };
            let colors1 = [
                animation_color(entry, offsets.color1),
                animation_color(entry, offsets.color1 + 20),
                animation_color(entry, offsets.color1 + 40),
            ];
            let colors2 = [
                animation_color(entry, offsets.color2),
                animation_color(entry, offsets.color2 + 20),
                animation_color(entry, offsets.color2 + 40),
            ];
            let atlas = entry
                .get(offsets.atlas..offsets.atlas + 4)
                .unwrap_or(&[0; 4]);
            let additional_flags = if particles.meta.version >= 17 {
                u32_at(entry, 8).unwrap_or(0)
            } else {
                0
            };
            result.push(EffectAsset::Particle(ParticleEmitterAsset {
                source_index: u16::try_from(index).unwrap_or(u16::MAX),
                bone_index: u16::try_from(u32_at(entry, 0)?).unwrap_or(0),
                material,
                max_particles: u32_at(entry, offsets.max_particles)?.clamp(1, 4096),
                emission_rate: animation_float(entry, offsets.emission_rate, 0.0).max(0.0),
                // emit_count immediately precedes the four-byte PAR_ atlas block.
                // Int16AnimationReference stores its default value at +8.
                emission_count: i16_at(entry, offsets.atlas.saturating_sub(16) + 8).unwrap_or(0),
                world_space: if particles.meta.version >= 17 {
                    additional_flags & 0x8 != 0
                } else {
                    // Legacy PAR_ stored world_space as a dedicated uint32 just
                    // before force masks. Keeping this false on old assets is
                    // safer than guessing a shifted field; static Cursed Hollow
                    // scenery is unaffected and modern HotS assets use v17+.
                    false
                },
                simulate_init: u32_at(entry, offsets.flags).unwrap_or(0) & 0x0400_0000 != 0,
                speed: [
                    animation_float(entry, offsets.emission_speed, 0.0),
                    animation_float(entry, offsets.emission_speed + 20, 0.0),
                ],
                emission_angles: [
                    animation_float(entry, 52, 0.0),
                    animation_float(entry, 72, 0.0),
                ],
                emission_spreads: [
                    animation_float(entry, 92, 0.0).max(0.0),
                    animation_float(entry, 112, 0.0).max(0.0),
                ],
                lifespan: [
                    animation_float(entry, offsets.lifespan, 1.0).max(0.001),
                    animation_float(entry, offsets.lifespan + 20, 1.0).max(0.001),
                ],
                randomize_speed: if particles.meta.version >= 17 {
                    additional_flags & 0x1 != 0
                } else {
                    u32_at(entry, 48).unwrap_or(0) != 0
                },
                randomize_lifespan: if particles.meta.version >= 17 {
                    additional_flags & 0x2 != 0
                } else {
                    u32_at(entry, 172).unwrap_or(0) != 0
                },
                randomize_size: u32_at(entry, offsets.size2 - 4).unwrap_or(0) != 0,
                randomize_color: u32_at(entry, offsets.color2 - 4).unwrap_or(0) != 0,
                acceleration: Vec3::new(
                    0.0,
                    0.0,
                    f32_at(entry, offsets.z_acceleration).unwrap_or(0.0),
                ),
                drag: f32_at(entry, offsets.color1 + 60).unwrap_or(0.0).max(0.0),
                area_type: u32_at(entry, offsets.area_type)?,
                emission_type: u32_at(entry, offsets.emission_type)?,
                area_size: animation_vec3(entry, offsets.area_size, Vec3::ZERO),
                area_radius: animation_float(entry, offsets.area_radius, 0.0).max(0.0),
                sizes: [
                    offsets
                        .size1
                        .map_or(Vec3::ONE, |offset| animation_vec3(entry, offset, Vec3::ONE)),
                    animation_vec3(entry, offsets.size2, Vec3::ONE),
                ],
                colors: [
                    colors1[0], colors1[1], colors1[2], colors2[0], colors2[1], colors2[2],
                ],
                color_middle: f32_at(entry, offsets.color_middle).unwrap_or(0.5),
                alpha_middle: f32_at(entry, offsets.alpha_middle).unwrap_or(0.5),
                size_middle: f32_at(entry, offsets.size_middle).unwrap_or(0.5),
                atlas_columns: u16_at(entry, offsets.columns)?.max(1),
                atlas_rows: u16_at(entry, offsets.columns + 2)?.max(1),
                atlas_frames: atlas.try_into().unwrap_or([0; 4]),
                phase1_length: f32_at(entry, offsets.phase1_length)
                    .unwrap_or(1.0)
                    .clamp(0.0, 1.0),
                particle_type: u32_at(entry, offsets.particle_type)?,
                length_width_ratio: f32_at(entry, offsets.ratio).unwrap_or(1.0).max(0.001),
                flags: u32_at(entry, offsets.flags)?,
            }));
        }
    }
    if model.ribbons.entries != 0 {
        let ribbons = document.view(model.ribbons)?;
        if !matches!(ribbons.meta.version, 4 | 5 | 6 | 8 | 9) {
            return Err(ImportError::Version(*b"RIB_", ribbons.meta.version));
        }
        let modern = ribbons.meta.version >= 8;
        let version_nine_shift = usize::from(ribbons.meta.version >= 9) * 4;
        for index in 0..ribbons.meta.count as usize {
            let entry = ribbons.entry(index)?;
            let gravity_offset = if modern { 184 } else { 188 };
            let size_offset = if modern { 220 } else { 208 };
            let color_offset = if modern { 292 } else { 280 };
            let ribbon_type_offset = if modern {
                396 + version_nine_shift
            } else {
                392
            };
            let divisions_offset = ribbon_type_offset + 8;
            let sides_offset = ribbon_type_offset + 12;
            let length_offset = ribbon_type_offset + 20;
            let flags_offset = 468 + version_nine_shift;
            let material_reference_index = u32_at(entry, 4)? as usize;
            let Some(material) = material_handles.get(material_reference_index).cloned() else {
                continue;
            };
            result.push(EffectAsset::Ribbon(RibbonEmitterAsset {
                source_index: u16::try_from(index).unwrap_or(u16::MAX),
                active: u32_at(entry, ribbon_active_offset(ribbons.meta.version) + 8)? != 0,
                bone_index: u16_at(entry, 0)?,
                material,
                speed: animation_float(entry, if modern { 12 } else { 8 }, 0.0),
                lifespan: animation_float(entry, 132, 1.0).max(0.001),
                gravity: f32_at(entry, gravity_offset).unwrap_or(0.0),
                size: animation_vec3(entry, size_offset, Vec3::ONE),
                colors: [
                    animation_color(entry, color_offset),
                    animation_color(entry, color_offset + 20),
                    animation_color(entry, color_offset + 40),
                ],
                ribbon_type: u32_at(entry, ribbon_type_offset)?,
                divisions: f32_at(entry, divisions_offset).unwrap_or(1.0).max(1.0),
                sides: u32_at(entry, sides_offset)?.max(1),
                length: animation_float(entry, length_offset, 1.0).max(0.0),
                flags: u32_at(entry, flags_offset)?,
            }));
        }
    }
    if model.lights.entries != 0 {
        let lights = document.view(model.lights)?;
        if lights.meta.version != 7 {
            return Err(ImportError::Version(*b"LITE", lights.meta.version));
        }
        for index in 0..lights.meta.count as usize {
            let entry = lights.entry(index)?;
            result.push(EffectAsset::Light(LightAsset {
                light_type: u16_at(entry, 0)?,
                bone_index: u16_at(entry, 2)?,
                flags: u32_at(entry, 4)?,
                color: animation_vec3(entry, 16, Vec3::ONE),
                intensity: animation_float(entry, 52, 1.0).max(0.0),
                specular_color: animation_vec3(entry, 72, Vec3::ONE),
                specular_intensity: animation_float(entry, 108, 0.0).max(0.0),
                attenuation_far: animation_float(entry, 128, 0.0).max(0.0),
                attenuation_near: animation_float(entry, 152, 0.0).max(0.0),
                hot_spot: animation_float(entry, 172, 0.0),
                falloff: animation_float(entry, 192, 0.0),
            }));
        }
    }
    Ok(result)
}

fn append_projection_geometry(
    document: &M3Document,
    projections_ref: SectionReference,
    skeleton: Option<&SkeletonAsset>,
    vertices: &mut Vec<MeshVertex>,
    indices: &mut Vec<u32>,
    submeshes: &mut Vec<Submesh>,
) -> Result<(), ImportError> {
    if projections_ref.entries == 0 {
        return Ok(());
    }
    let projections = document.view(projections_ref)?;
    if !matches!(projections.meta.version, 4 | 5) {
        return Err(ImportError::Version(*b"PROJ", projections.meta.version));
    }

    fn projection_scalar(bytes: &[u8], reference_offset: usize, fallback: f32) -> f32 {
        let value = bytes
            .get(reference_offset + 8..reference_offset + 12)
            .and_then(|value| value.try_into().ok())
            .map(f32::from_le_bytes)
            .unwrap_or(fallback);
        if value.is_finite() {
            value
        } else {
            fallback
        }
    }

    fn transform_by_bone_chain(
        mut point: Vec3,
        mut bone_index: usize,
        skeleton: Option<&SkeletonAsset>,
    ) -> Vec3 {
        let Some(skeleton) = skeleton else {
            return point;
        };
        let mut visited = HashSet::new();
        while let Some(bone) = skeleton.bones.get(bone_index) {
            if !visited.insert(bone_index) {
                break;
            }
            point = bone.rest_local.transform_point3(point);
            let Some(parent) = bone.parent else {
                break;
            };
            bone_index = parent as usize;
        }
        point
    }

    for projection_index in 0..projections.meta.count as usize {
        let projection = projections.entry(projection_index)?;
        let bone_index = u32_at(projection, 4)? as usize;
        let material_reference = u32_at(projection, 8)?;
        let Ok(material_slot) = u16::try_from(material_reference) else {
            continue;
        };
        // FloatAnimationReference stores its authored initial value at +8.
        let left = projection_scalar(projection, 228, -1.0);
        let right = projection_scalar(projection, 248, 1.0);
        let front = projection_scalar(projection, 268, -1.0);
        let back = projection_scalar(projection, 288, 1.0);
        let local = [
            Vec3::new(left, front, 0.035),
            Vec3::new(right, front, 0.035),
            Vec3::new(right, back, 0.035),
            Vec3::new(left, back, 0.035),
        ];
        let corners = local.map(|point| transform_by_bone_chain(point, bone_index, skeleton));
        let edge_x = corners[1] - corners[0];
        let edge_y = corners[3] - corners[0];
        let normal = edge_x.cross(edge_y).normalize_or(Vec3::Z);
        let tangent = edge_x.normalize_or(Vec3::X);
        // PROJ serializes its rectangle as Left/Right and Front/Back, while
        // the installed retail cards author their launch edge at image V=1
        // and impact edge at V=0. This is directly visible in the three exact
        // StormGuideVisualQuad Fantasy textures: the caster-side semicircle is
        // on the bottom DDS row and the impact arrow head is on the top row.
        // Preserve that M3/DDS contract; an image-style Front->V0 mapping
        // moves the semicircle away from the caster and turns every impact
        // card back toward its launch point.
        let uvs = [
            Vec2::new(0.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, 0.0),
        ];
        let base = u32::try_from(vertices.len()).map_err(|_| ImportError::Overflow)?;
        for (corner, uv) in corners.into_iter().zip(uvs) {
            vertices.push(MeshVertex {
                position: corner,
                normal,
                tangent: tangent.extend(1.0),
                uv: [uv; 4],
                color: Vec4::ONE,
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            });
        }
        let first_index = u32::try_from(indices.len()).map_err(|_| ImportError::Overflow)?;
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        submeshes.push(Submesh {
            first_index,
            index_count: 6,
            material_slot,
            authored_slot: material_slot,
            source_region: u32::MAX,
            is_projection: true,
        });
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct VertexLayout {
    stride: usize,
    has_color: bool,
    uv_count: usize,
}

impl VertexLayout {
    fn from_flags(flags: u32) -> Result<Self, ImportError> {
        // HotS build 2.55.17 contains a large effect-only M3 population with
        // perfectly valid skinned/tangent vertices but *no* UV stream
        // (0x01800061/0x01800261).  The previous exact whitelist rejected
        // 2,486 of 18,443 retail M3 files before their PAR_/RIB_ data could
        // even reach the effect importer.  Decode the documented components
        // instead of treating a handful of whole flag words as formats.
        const POS: u32 = 0x0000_0001;
        const SKIN0: u32 = 0x0000_0020;
        const SKIN1: u32 = 0x0000_0040;
        const COLOR: u32 = 0x0000_0200;
        const FUV_MASK: u32 = 0x0001_e000;
        const UV0: u32 = 0x0002_0000;
        const UV1: u32 = 0x0004_0000;
        const UV2: u32 = 0x0008_0000;
        const UV3: u32 = 0x0010_0000;
        const NORMAL: u32 = 0x0080_0000;
        const TANGENT: u32 = 0x0100_0000;
        const UV4: u32 = 0x4000_0000;
        // 0x4/0x8/0x10 are zero-size model-format flags seen on otherwise
        // identical retail vertex layouts.  Keep accepting them.
        const ZERO_SIZE_FLAGS: u32 = 0x0000_001c;
        const KNOWN: u32 = POS
            | SKIN0
            | SKIN1
            | COLOR
            | FUV_MASK
            | UV0
            | UV1
            | UV2
            | UV3
            | NORMAL
            | TANGENT
            | UV4
            | ZERO_SIZE_FLAGS;

        // Float UV streams use a different on-disk width and are intentionally
        // not guessed here.  None occur in the 2.55.17 forensic failure set;
        // if a later build introduces them, fail loudly rather than desyncing
        // every following vertex component.
        if flags & POS == 0
            || flags & NORMAL == 0
            || flags & TANGENT == 0
            || flags & FUV_MASK != 0
            || flags & !KNOWN != 0
        {
            return Err(ImportError::VertexFlags(flags));
        }
        let has_color = flags & COLOR != 0;
        let uv_count = [UV0, UV1, UV2, UV3, UV4]
            .into_iter()
            .filter(|mask| flags & *mask != 0)
            .count();
        // MeshVertex currently exposes four explicit shader UV channels.  A
        // fifth stored UV is retained as part of stride decoding; the first
        // four authored streams are the ones addressable by LAYR sources
        // ExplicitUV0..3.  This still recovers retail uv0+uv4 helper meshes
        // instead of dropping their particles wholesale.
        Ok(Self {
            stride: 28 + uv_count * 4 + usize::from(has_color) * 4,
            has_color,
            uv_count,
        })
    }

    fn decode(self, bytes: &[u8]) -> Result<MeshVertex, ImportError> {
        let mut uv = [Vec2::ZERO; 4];
        let uv_offset = if self.has_color { 28 } else { 24 };
        for (index, value) in uv.iter_mut().enumerate().take(self.uv_count) {
            *value = Vec2::new(
                i16_at(bytes, uv_offset + index * 4)? as f32 / 2048.0,
                i16_at(bytes, uv_offset + index * 4 + 2)? as f32 / 2048.0,
            );
        }
        let tangent = uv_offset + self.uv_count * 4;
        // The optional four-byte colour stream occupies bytes 24..28, before
        // UV0. M3 colour values use the same BGRA byte order as COL.
        let color = if self.has_color {
            Vec4::new(
                bytes[26] as f32 / 255.0,
                bytes[25] as f32 / 255.0,
                bytes[24] as f32 / 255.0,
                bytes[27] as f32 / 255.0,
            )
        } else {
            Vec4::ONE
        };
        Ok(MeshVertex {
            position: Vec3::new(f32_at(bytes, 0)?, f32_at(bytes, 4)?, f32_at(bytes, 8)?),
            normal: Vec3::new(fixed8(bytes[20]), fixed8(bytes[21]), fixed8(bytes[22]))
                .normalize_or_zero(),
            tangent: Vec4::new(
                fixed8(bytes[tangent]),
                fixed8(bytes[tangent + 1]),
                fixed8(bytes[tangent + 2]),
                fixed8(bytes[23]),
            ),
            uv,
            color,
            bone_indices: [
                u16::from(bytes[16]),
                u16::from(bytes[17]),
                u16::from(bytes[18]),
                u16::from(bytes[19]),
            ],
            bone_weights: [
                bytes[12] as f32 / 255.0,
                bytes[13] as f32 / 255.0,
                bytes[14] as f32 / 255.0,
                bytes[15] as f32 / 255.0,
            ],
        })
    }
}

#[derive(Clone, Copy)]
struct Region {
    first_vertex: u32,
    vertex_count: u32,
    first_face: u32,
    face_count: u32,
    first_bone_lookup: u16,
    bone_lookup_count: u16,
    /// REGN v5 stores a per-region UV quantization transform. The raw vertex
    /// int16 UV stream uses the historical /2048 scale only when this value is
    /// the default 16. Blizzard uses other multipliers for large atlases and
    /// packed props; ignoring this is what turns one authored texture into a
    /// dense mosaic of tiny repeated copies.
    uv_multiply: f32,
    uv_offset: f32,
}

impl Region {
    fn decode(version: u32, bytes: &[u8]) -> Result<Self, ImportError> {
        match version {
            2 => Ok(Self {
                first_vertex: u16_at(bytes, 4)? as u32,
                vertex_count: u16_at(bytes, 6)? as u32,
                first_face: u32_at(bytes, 8)?,
                face_count: u32_at(bytes, 12)?,
                first_bone_lookup: u16_at(bytes, 18)?,
                bone_lookup_count: u16_at(bytes, 20)?,
                uv_multiply: 16.0,
                uv_offset: 0.0,
            }),
            3..=4 => Ok(Self {
                first_vertex: u32_at(bytes, 8)?,
                vertex_count: u32_at(bytes, 12)?,
                first_face: u32_at(bytes, 16)?,
                face_count: u32_at(bytes, 20)?,
                first_bone_lookup: u16_at(bytes, 26)?,
                bone_lookup_count: u16_at(bytes, 28)?,
                uv_multiply: 16.0,
                uv_offset: 0.0,
            }),
            5 => {
                let uv_multiply = f32_at(bytes, 40)?;
                let uv_offset = f32_at(bytes, 44)?;
                Ok(Self {
                    first_vertex: u32_at(bytes, 8)?,
                    vertex_count: u32_at(bytes, 12)?,
                    first_face: u32_at(bytes, 16)?,
                    face_count: u32_at(bytes, 20)?,
                    first_bone_lookup: u16_at(bytes, 26)?,
                    bone_lookup_count: u16_at(bytes, 28)?,
                    // Broken/old exporters occasionally leave zero/NaN here.
                    // Retail HotS defaults to 16/0, so keep that as the safe
                    // identity transform instead of collapsing every UV.
                    uv_multiply: if uv_multiply.is_finite() && uv_multiply.abs() > 1.0e-8 {
                        uv_multiply
                    } else {
                        16.0
                    },
                    uv_offset: if uv_offset.is_finite() {
                        uv_offset
                    } else {
                        0.0
                    },
                })
            }
            version => Err(ImportError::Version(*b"REGN", version)),
        }
    }
}

#[derive(Clone, Copy)]
struct Batch {
    region_index: u16,
    material_reference: u16,
}
impl Batch {
    fn decode(version: u32, bytes: &[u8]) -> Result<Self, ImportError> {
        if version != 1 {
            return Err(ImportError::Version(*b"BAT_", version));
        }
        Ok(Self {
            region_index: u16_at(bytes, 4)?,
            material_reference: u16_at(bytes, 10)?,
        })
    }
}

fn apply_region_uv_transform(
    vertices: &mut [MeshVertex],
    transformed: &mut [bool],
    region: Region,
    uv_count: usize,
) -> Result<(), ImportError> {
    let start = region.first_vertex as usize;
    let end = start
        .checked_add(region.vertex_count as usize)
        .ok_or(ImportError::Overflow)?;
    let vertices = vertices.get_mut(start..end).ok_or(ImportError::Invalid(
        "REGN выходит за vertices при UV transform",
    ))?;
    let transformed = transformed
        .get_mut(start..end)
        .ok_or(ImportError::Invalid("REGN выходит за UV transform mask"))?;

    // VertexLayout::decode normalizes the packed int16 pair with /2048.
    // The real M3 formula is raw * REGN.uv_multiply / 32768 plus the
    // per-region offset. Therefore the correction relative to our decoded
    // value is uv_multiply / 16. Keep the native M3 V orientation here; DDS
    // upload already uses the renderer's texture convention (the 1-V flip in
    // Blender importers is a Blender coordinate conversion, not an M3 rule).
    let scale = region.uv_multiply / 16.0;
    for (vertex, done) in vertices.iter_mut().zip(transformed.iter_mut()) {
        if *done {
            continue;
        }
        let active_uvs = uv_count.min(vertex.uv.len());
        for uv in vertex.uv.iter_mut().take(active_uvs) {
            uv.x = uv.x * scale + region.uv_offset;
            uv.y = uv.y * scale + region.uv_offset;
        }
        *done = true;
    }
    Ok(())
}

fn map_region_bones(
    vertices: &mut [MeshVertex],
    mapped: &mut [bool],
    lookup: &[u16],
    region: Region,
) -> Result<(), ImportError> {
    let lookup_start = region.first_bone_lookup as usize;
    let lookup_end = lookup_start + region.bone_lookup_count as usize;
    let regional = lookup
        .get(lookup_start..lookup_end)
        .ok_or(ImportError::Invalid("REGN выходит за boneLookup"))?;
    let start = region.first_vertex as usize;
    let end = start
        .checked_add(region.vertex_count as usize)
        .ok_or(ImportError::Overflow)?;
    let vertices = vertices
        .get_mut(start..end)
        .ok_or(ImportError::Invalid("REGN выходит за vertices"))?;
    let mapped = mapped
        .get_mut(start..end)
        .ok_or(ImportError::Invalid("REGN выходит за bone mapping mask"))?;
    for (vertex, done) in vertices.iter_mut().zip(mapped.iter_mut()) {
        if *done {
            continue;
        }
        for bone in &mut vertex.bone_indices {
            *bone = regional.get(*bone as usize).copied().unwrap_or(0);
        }
        *done = true;
    }
    Ok(())
}

fn import_attachment_points(
    document: &M3Document,
    model: &hots_formats::ModelView,
) -> Result<Vec<AttachmentPointAsset>, ImportError> {
    if model.attachments.entries == 0 {
        return Ok(Vec::new());
    }
    let attachments = document.view(model.attachments)?;
    if attachments.meta.tag != *b"ATT_" || attachments.meta.version != 1 {
        return Err(ImportError::Version(*b"ATT_", attachments.meta.version));
    }
    let mut result = Vec::with_capacity(attachments.meta.count as usize);
    for index in 0..attachments.meta.count as usize {
        let entry = attachments.entry(index)?;
        // ATT_ v1 = i32 unknown + Reference name + u32 bone.
        let name = read_string(document, reference(entry, 4)?)?;
        let bone = u32_at(entry, 16)?;
        let Ok(bone_index) = u16::try_from(bone) else {
            continue;
        };
        result.push(AttachmentPointAsset {
            name: Arc::from(name),
            bone_index,
        });
    }
    Ok(result)
}

fn import_skeleton(
    document: &M3Document,
    bones_ref: SectionReference,
    inverse_ref: SectionReference,
) -> Result<Option<SkeletonAsset>, ImportError> {
    if bones_ref.entries == 0 {
        return Ok(None);
    }
    let bones = document.view(bones_ref)?;
    if bones.meta.version != 1 {
        return Err(ImportError::Version(*b"BONE", bones.meta.version));
    }
    // A sizeable shipped HotS effect-model population keeps animated bones but
    // omits IREF entirely (entries=0, index=0xffff).  That is a valid identity
    // inverse-bind fallback, not a missing-section failure.  Treating the
    // sentinel as a real section dropped explosion/fx-only M3s before their
    // particles could be imported.
    let inverse = (inverse_ref.entries != 0)
        .then(|| document.view(inverse_ref))
        .transpose()?;
    let mut result = Vec::with_capacity(bones.meta.count as usize);
    let mut inverse_bind = Vec::with_capacity(bones.meta.count as usize);
    for index in 0..bones.meta.count as usize {
        let bone = bones.entry(index)?;
        // BONE v1 starts with one legacy u32 followed by the native string
        // reference. RequiredAnims M3A files frequently reorder this array;
        // preserving the name is therefore required for a correct join.
        let name = read_string(document, reference(bone, 4)?)?;
        let parent = i16_at(bone, 20)?;
        let translation = Vec3::new(f32_at(bone, 32)?, f32_at(bone, 36)?, f32_at(bone, 40)?);
        let rotation = Quat::from_xyzw(
            f32_at(bone, 68)?,
            f32_at(bone, 72)?,
            f32_at(bone, 76)?,
            f32_at(bone, 80)?,
        )
        .normalize();
        let scale = Vec3::new(f32_at(bone, 112)?, f32_at(bone, 116)?, f32_at(bone, 120)?);
        // BONE v1 ends with AnimationReference<u32> visibility. Its anim id is
        // at +144 and its authored initial value at +148. This channel is not a
        // cosmetic hint: retail uses it to hide auxiliary mesh batches such as
        // Muradin's stein/weapon glow and mercenary weapon trails.
        let visible = u32_at(bone, 148)? != 0;
        result.push(Bone {
            name: Arc::from(name),
            parent: (parent >= 0).then_some(parent as u16),
            rest_local: Mat4::from_scale_rotation_translation(scale, rotation, translation),
            visible,
        });
        inverse_bind.push(if let Some(inverse) = inverse {
            if index < inverse.meta.count as usize {
                let matrix = inverse.entry(index)?;
                if matrix.len() >= 64 {
                    Mat4::from_cols_array(&read_f32x16(matrix)?)
                } else {
                    Mat4::IDENTITY
                }
            } else {
                Mat4::IDENTITY
            }
        } else {
            Mat4::IDENTITY
        });
    }
    Ok(Some(SkeletonAsset {
        bones: result.into(),
        inverse_bind: inverse_bind.into(),
    }))
}

/// Imports the animation graph exactly as M3 links it:
/// SEQS[index] -> STG[index] -> ordered STC list -> STS membership -> SD track.
///
/// The old native path only registered SEQS names, which made every building
/// appear frozen even though its original CASC M3 contained complete bone
/// curves. Keeping the indirection here is important: choosing an arbitrary
/// STC with a matching name gives mixed limbs on models that use concurrent
/// sequence collections.
fn import_animations(
    document: &M3Document,
    model: &hots_formats::ModelView,
) -> Result<Vec<AnimationClip>, ImportError> {
    if model.sequences.entries == 0 {
        return Ok(Vec::new());
    }
    let sequences = document.view(model.sequences)?;
    if sequences.meta.tag != *b"SEQS" || sequences.meta.version != 2 {
        return Err(ImportError::Version(
            sequences.meta.tag,
            sequences.meta.version,
        ));
    }

    let mut sequence_ranges = Vec::with_capacity(sequences.meta.count as usize);
    for index in 0..sequences.meta.count as usize {
        let sequence = sequences.entry(index)?;
        // Shipped SEQS v2 has two legacy u32 values before the name reference.
        let name = read_string(document, reference(sequence, 8)?)?;
        sequence_ranges.push((name, u32_at(sequence, 20)?, u32_at(sequence, 24)?));
    }

    let mut sts_membership = Vec::<HashSet<u32>>::new();
    if model.sequence_transformation_sets.entries != 0 {
        let sets = document.view(model.sequence_transformation_sets)?;
        if sets.meta.tag != *b"STS_" || sets.meta.version != 0 {
            return Err(ImportError::Version(sets.meta.tag, sets.meta.version));
        }
        for index in 0..sets.meta.count as usize {
            let entry = sets.entry(index)?;
            let ids = reference(entry, 0)?;
            sts_membership.push(if ids.entries == 0 {
                HashSet::new()
            } else {
                read_u32_array(document.view(ids)?)?.into_iter().collect()
            });
        }
    }

    let collections = clips::read_collections(document, model)?;

    let mut groups = Vec::<Vec<usize>>::new();
    if model.sequence_transformation_groups.entries != 0 {
        let stg = document.view(model.sequence_transformation_groups)?;
        if stg.meta.tag != *b"STG_" || stg.meta.version != 0 {
            return Err(ImportError::Version(stg.meta.tag, stg.meta.version));
        }
        for index in 0..stg.meta.count as usize {
            let entry = stg.entry(index)?;
            let indices = reference(entry, 12)?;
            groups.push(if indices.entries == 0 {
                Vec::new()
            } else {
                read_u32_array(document.view(indices)?)?
                    .into_iter()
                    .map(|value| value as usize)
                    .collect()
            });
        }
    }

    let targets = if groups.is_empty() {
        Vec::new()
    } else {
        clips::animated_targets(document, model)?
    };
    // Where each collection keeps the curve of an id; the first place counts.
    let places = collections
        .iter()
        .map(|collection| {
            let ids = collection.animation_ids.iter().enumerate().rev();
            ids.map(|(place, id)| (*id, place)).collect::<HashMap<_, _>>()
        })
        .collect::<Vec<_>>();
    let mut clips = Vec::with_capacity(sequence_ranges.len());
    for (sequence_index, (name, interval_start, interval_end)) in
        sequence_ranges.into_iter().enumerate()
    {
        let duration_ms = interval_end.saturating_sub(interval_start);
        let mut tracks = Vec::new();
        for target in &targets {
            // M3 resolves the first STC in the ordered group whose
            // STS owns this animation id.
            let owner = groups.get(sequence_index).into_iter().flatten().find(|index| {
                collections.get(**index).is_some_and(|collection| {
                    sts_membership
                        .get(collection.sts_index)
                        .map(|set| set.contains(&target.animation_id))
                        .unwrap_or_else(|| places[**index].contains_key(&target.animation_id))
                })
            });
            let Some(&owner) = owner else { continue };
            let Some(&place) = places[owner].get(&target.animation_id) else {
                continue;
            };
            if let Some((keys, values, _)) = clips::collection_keys(
                document,
                &collections[owner],
                place,
                target.property,
                target.color,
            )? {
                tracks.push(AnimationTrack {
                    target: target.target,
                    property: target.property,
                    times: keys
                        .iter()
                        .map(|key| {
                            key.saturating_sub(interval_start).min(duration_ms) as f32 / 1000.0
                        })
                        .collect(),
                    values: values.into(),
                });
            }
        }
        clips.push(AnimationClip {
            name: Arc::from(name),
            duration_seconds: duration_ms as f32 / 1000.0,
            tracks: tracks.into(),
        });
    }
    Ok(clips)
}

fn read_animation_values(
    view: SectionView<'_>,
    property: AnimatedProperty,
) -> Result<Vec<Vec4>, ImportError> {
    let valid = match property {
        AnimatedProperty::Translation => {
            matches!(&view.meta.tag, b"VEC3" | b"SVC3" | b"VEC2")
        }
        AnimatedProperty::Scale => matches!(&view.meta.tag, b"VEC3" | b"SVC3"),
        AnimatedProperty::Rotation => matches!(&view.meta.tag, b"VEC4" | b"QUAT"),
        AnimatedProperty::Visibility => matches!(
            &view.meta.tag,
            b"FLAG" | b"U8__" | b"U16_" | b"I16_" | b"U32_" | b"I32_" | b"REAL" | b"SR32"
        ),
        AnimatedProperty::Scalar => matches!(&view.meta.tag, b"REAL" | b"SR32" | b"I16_"),
    };
    if !valid {
        return Ok(Vec::new());
    }
    // FLAG is overloaded in M3: STC uses 32-byte FLAG track containers, while
    // a visibility track's value reference points at a compact byte/bit array
    // with the same tag/version. SectionView::entry intentionally assigns the
    // former a 32-byte stride, so decode value payloads directly here.
    if property == AnimatedProperty::Visibility && view.meta.tag == *b"FLAG" {
        let count = view.meta.count as usize;
        let mut result = Vec::with_capacity(count);
        if view.bytes.len() >= count.saturating_mul(4) {
            for index in 0..count {
                result.push(Vec4::splat(if u32_at(view.bytes, index * 4)? != 0 {
                    1.0
                } else {
                    0.0
                }));
            }
        } else if view.bytes.len() >= count {
            result.extend(
                view.bytes[..count]
                    .iter()
                    .map(|value| Vec4::splat(if *value != 0 { 1.0 } else { 0.0 })),
            );
        } else if view.bytes.len().saturating_mul(8) >= count {
            for index in 0..count {
                let visible = view.bytes[index / 8] & (1 << (index % 8)) != 0;
                result.push(Vec4::splat(if visible { 1.0 } else { 0.0 }));
            }
        }
        return Ok(result);
    }
    let mut result = Vec::with_capacity(view.meta.count as usize);
    for index in 0..view.meta.count as usize {
        let entry = view.entry(index)?;
        result.push(match property {
            AnimatedProperty::Translation if matches!(&view.meta.tag, b"VEC2") => {
                Vec4::new(f32_at(entry, 0)?, f32_at(entry, 4)?, 0.0, 0.0)
            }
            AnimatedProperty::Translation | AnimatedProperty::Scale => {
                Vec4::new(f32_at(entry, 0)?, f32_at(entry, 4)?, f32_at(entry, 8)?, 0.0)
            }
            AnimatedProperty::Rotation => Vec4::new(
                f32_at(entry, 0)?,
                f32_at(entry, 4)?,
                f32_at(entry, 8)?,
                f32_at(entry, 12)?,
            ),
            AnimatedProperty::Visibility => {
                let visible = match &view.meta.tag {
                    b"FLAG" | b"U8__" => entry.first().copied().unwrap_or(0) != 0,
                    b"U16_" | b"I16_" => u16_at(entry, 0)? != 0,
                    b"U32_" | b"I32_" => u32_at(entry, 0)? != 0,
                    b"REAL" | b"SR32" => f32_at(entry, 0)? > 0.5,
                    _ => false,
                };
                Vec4::splat(if visible { 1.0 } else { 0.0 })
            }
            AnimatedProperty::Scalar if view.meta.tag == *b"I16_" => {
                Vec4::splat(f32::from(i16_at(entry, 0)?))
            }
            AnimatedProperty::Scalar => Vec4::splat(f32_at(entry, 0)?),
        });
    }
    Ok(result)
}

/// The number of a layer in the animation targets of its material (`MATERIAL_*_TARGET_BASE`).
pub fn material_layer_animation_slot(semantic: TextureSemantic) -> Option<u32> {
    Some(match semantic {
        TextureSemantic::Diffuse => 0,
        TextureSemantic::Decal => 1,
        TextureSemantic::AlphaMask => 2,
        TextureSemantic::AlphaMask2 => 3,
        TextureSemantic::Emissive => 4,
        TextureSemantic::Emissive2 => 5,
        TextureSemantic::Normal => 6,
        TextureSemantic::Specular => 7,
        TextureSemantic::Environment => 8,
        TextureSemantic::EnvironmentMask => 9,
        TextureSemantic::Gloss => 10,
        TextureSemantic::AmbientOcclusion => 11,
        TextureSemantic::LightMap => 12,
        TextureSemantic::Height => 13,
        TextureSemantic::Resource
        | TextureSemantic::NormalBlendMask
        | TextureSemantic::NormalBlendNormal => return None,
    })
}

const MATERIAL_LAYERS_V15: &[(usize, TextureSemantic)] = &[
    (52, TextureSemantic::Diffuse),
    (64, TextureSemantic::Decal),
    (76, TextureSemantic::Specular),
    (88, TextureSemantic::Emissive),
    (100, TextureSemantic::Emissive2),
    (112, TextureSemantic::Environment),
    (124, TextureSemantic::EnvironmentMask),
    (136, TextureSemantic::AlphaMask),
    (148, TextureSemantic::AlphaMask2),
    (160, TextureSemantic::Normal),
    (172, TextureSemantic::Height),
    (184, TextureSemantic::LightMap),
    (196, TextureSemantic::AmbientOcclusion),
];
const MATERIAL_LAYERS_V16: &[(usize, TextureSemantic)] = &[
    (52, TextureSemantic::Diffuse),
    (64, TextureSemantic::Decal),
    (76, TextureSemantic::Specular),
    (88, TextureSemantic::Gloss),
    (100, TextureSemantic::Emissive),
    (112, TextureSemantic::Emissive2),
    (124, TextureSemantic::Environment),
    (136, TextureSemantic::EnvironmentMask),
    (148, TextureSemantic::AlphaMask),
    (160, TextureSemantic::AlphaMask2),
    (172, TextureSemantic::Normal),
    (184, TextureSemantic::Height),
    (196, TextureSemantic::LightMap),
    (208, TextureSemantic::AmbientOcclusion),
];
const MATERIAL_LAYERS_V20: &[(usize, TextureSemantic)] = &[
    (64, TextureSemantic::Diffuse),
    (76, TextureSemantic::Decal),
    (88, TextureSemantic::Specular),
    (100, TextureSemantic::Gloss),
    (112, TextureSemantic::Emissive),
    (124, TextureSemantic::Emissive2),
    (136, TextureSemantic::Environment),
    (148, TextureSemantic::EnvironmentMask),
    (160, TextureSemantic::AlphaMask),
    (172, TextureSemantic::AlphaMask2),
    (184, TextureSemantic::Normal),
    (196, TextureSemantic::Height),
    (208, TextureSemantic::LightMap),
    (220, TextureSemantic::AmbientOcclusion),
    (232, TextureSemantic::NormalBlendMask),
    (244, TextureSemantic::NormalBlendMask),
    (256, TextureSemantic::NormalBlendNormal),
    (268, TextureSemantic::NormalBlendNormal),
];

fn layr_constant_color(entry: &[u8]) -> Vec4 {
    // LAYR.color is a ColorAnimationReference at +16. Its init COL is the
    // four bytes at +24 in native M3 B,G,R,A order.
    let Some(bytes) = entry.get(24..28) else {
        return Vec4::ONE;
    };
    Vec4::new(
        f32::from(bytes[2]) / 255.0,
        f32::from(bytes[1]) / 255.0,
        f32::from(bytes[0]) / 255.0,
        f32::from(bytes[3]) / 255.0,
    )
}

fn layr_fresnel_fields(entry: &[u8], version: u32) -> (u8, f32, f32, f32, Vec3) {
    // LAYR v20..22: Fresnel block begins at +336. v23 adds the 56-byte
    // triplanar pair, while v24 additionally inserts two noise floats.
    // v25/v26 keep the v24 prefix and append the inverted-mask controls.
    let base = match version {
        20..=22 => 336,
        23 => 408,
        24..=26 => 416,
        _ => return (0, 4.0, 0.0, 1.0, Vec3::ONE),
    };
    let fresnel_type = u32_at(entry, base).unwrap_or(0).min(255) as u8;
    let exponent = f32_at(entry, base + 4).unwrap_or(4.0);
    let min_value = f32_at(entry, base + 8).unwrap_or(0.0);
    let max_offset = f32_at(entry, base + 12).unwrap_or(1.0);
    let mask = if version >= 25 {
        Vec3::new(
            f32_at(entry, base + 28).unwrap_or(1.0),
            f32_at(entry, base + 32).unwrap_or(1.0),
            f32_at(entry, base + 36).unwrap_or(1.0),
        )
    } else {
        Vec3::ONE
    };
    (fresnel_type, exponent, min_value, max_offset, mask)
}

fn import_standard_material(
    document: &M3Document,
    materials: SectionView<'_>,
    index: usize,
) -> Result<MaterialAsset, ImportError> {
    let entry = materials.entry(index)?;
    let layer_fields = match materials.meta.version {
        15 => MATERIAL_LAYERS_V15,
        16..=19 => MATERIAL_LAYERS_V16,
        20 => MATERIAL_LAYERS_V20,
        version => return Err(ImportError::Version(*b"MAT_", version)),
    };
    let mut layers = Vec::new();
    for (offset, semantic) in layer_fields {
        let layer_reference = reference(entry, *offset)?;
        if layer_reference.entries == 0 {
            continue;
        }
        let layer = document.view(layer_reference)?;
        for layer_index in 0..layer.meta.count as usize {
            let layer_entry = layer.entry(layer_index)?;
            if !matches!(layer.meta.version, 20 | 21 | 22 | 23 | 24 | 25 | 26) {
                return Err(ImportError::Version(*b"LAYR", layer.meta.version));
            }
            let image = read_string(document, reference(layer_entry, 4)?)?;
            let layer_flags = u32_at(layer_entry, 36)?;
            let uses_constant_color = (layer_flags & 0x400) != 0;
            // A real M3 LAYR can be a colour source with no bitmap at all.
            // Previous rebuilds silently discarded those layers, which removed
            // authored gate/tower/emissive/environment material contributions.
            if image.is_empty() && !uses_constant_color {
                continue;
            }
            let constant_color = layr_constant_color(layer_entry);
            let (
                fresnel_type,
                fresnel_exponent,
                fresnel_min,
                fresnel_max_offset,
                fresnel_inverted_mask,
            ) = layr_fresnel_fields(layer_entry, layer.meta.version);
            // LAYR v24 inserted two noise floats before the video/UV block.
            // v23 added triplanar data later in the structure, so it must *not*
            // use the v24 +8 offset here.
            let post_noise_shift = if layer.meta.version >= 24 { 8 } else { 0 };
            let flipbook_rows_offset = 156 + post_noise_shift;
            let flipbook_columns_offset = 160 + post_noise_shift;
            let flipbook_frame_offset = 164 + post_noise_shift;
            let uv_offset_offset = 180 + post_noise_shift;
            let uv_angle_offset = 208 + post_noise_shift;
            let uv_tiling_offset = 244 + post_noise_shift;
            // This AnimRef is LAYR.mapAlpha. Earlier rebuilds named it
            // `brightness` and multiplied RGB by it; the retail material shader
            // applies it to the selected layer alpha instead.
            let alpha_factor_offset = 312 + post_noise_shift;
            let color_multiply = f32_at(layer_entry, 56).unwrap_or(1.0);
            let color_add = f32_at(layer_entry, 76).unwrap_or(0.0);
            let alpha_factor = f32_at(layer_entry, alpha_factor_offset + 8).unwrap_or(1.0);
            let uv_offset = Vec2::new(
                f32_at(layer_entry, uv_offset_offset + 8).unwrap_or(0.0),
                f32_at(layer_entry, uv_offset_offset + 12).unwrap_or(0.0),
            );
            let uv_angle = f32_at(layer_entry, uv_angle_offset + 16).unwrap_or(0.0);
            let uv_tiling = Vec2::new(
                f32_at(layer_entry, uv_tiling_offset + 8).unwrap_or(1.0),
                f32_at(layer_entry, uv_tiling_offset + 12).unwrap_or(1.0),
            );
            layers.push(TextureSlot {
                semantic: *semantic,
                logical_path: Arc::from(image.replace('\\', "/").to_ascii_lowercase()),
                uv_set: u32_at(layer_entry, 40)?.min(255) as u8,
                channel: u32_at(layer_entry, 44)?.min(255) as u8,
                alpha_factor,
                flags: layer_flags,
                color_multiply,
                color_add,
                uv_offset,
                uv_angle,
                uv_tiling,
                flipbook_rows: u32_at(layer_entry, flipbook_rows_offset)?.min(u16::MAX as u32)
                    as u16,
                flipbook_columns: u32_at(layer_entry, flipbook_columns_offset)?.min(u16::MAX as u32)
                    as u16,
                flipbook_frame: u16_at(layer_entry, flipbook_frame_offset + 8)?,
                constant_color,
                fresnel_type,
                fresnel_exponent,
                fresnel_min,
                fresnel_max_offset,
                fresnel_inverted_mask,
            });
        }
    }
    // MAT_ standard-material layout: additionalFlags precedes render flags,
    // and depthBlendFalloff follows specularity. Runtime capture shows the
    // same value in particle PS constants, so preserve it instead of using a
    // renderer-side soft-particle constant.
    let additional_flags = u32_at(entry, 12).unwrap_or(0);
    let flags = u32_at(entry, 16)?;
    let authored_depth_blend_falloff = f32_at(entry, 36).unwrap_or(0.0);
    let depth_blend_falloff = if authored_depth_blend_falloff.is_finite() {
        authored_depth_blend_falloff.max(0.0)
    } else {
        0.0
    };
    // These operation fields follow the version-dependent LAYR reference
    // block. The forensic scan shows MAT_ v19 dominates retail HotS, where
    // material_class starts at 268 and the three authored layer operations
    // live at 272/276/280. Keeping the values avoids forcing every native
    // emissive layer to ADD in the renderer.
    let operation_base = match materials.meta.version {
        15 => 208,
        16..=18 => 220,
        19 => 268,
        20 => 280,
        _ => unreachable!(),
    };
    Ok(MaterialAsset {
        layers: layers.into(),
        source_family: 1,
        graph_data: Arc::from(entry.to_vec()),
        blend_mode: u32_at(entry, 20)?.min(255) as u8,
        layer_operation: u32_at(entry, operation_base + 4).unwrap_or(0).min(255) as u8,
        emissive_operation: u32_at(entry, operation_base + 8).unwrap_or(2).min(255) as u8,
        emissive2_operation: u32_at(entry, operation_base + 12).unwrap_or(2).min(255) as u8,
        render_flags: flags,
        additional_flags,
        depth_blend_falloff,
        cutout: u32_at(entry, 40)?.min(255) as f32 / 255.0,
        two_sided: flags & 0x8 != 0,
        use_vertex_color: flags & 0x1 != 0,
        use_vertex_alpha: flags & 0x2 != 0,
        specularity: f32_at(entry, 32)?,
        // MAT_ standard material: SpecularMultiplier is the f32 at +44,
        // immediately before EmissiveMultiplier at +48. The old importer
        // discarded it and the renderer silently used 1.0 for every material.
        specular_multiplier: f32_at(entry, 44).unwrap_or(1.0),
        emissive_multiplier: f32_at(entry, 48)?,
    })
}

fn import_layer_reference(
    document: &M3Document,
    layer_reference: SectionReference,
    semantic: TextureSemantic,
    layers: &mut Vec<TextureSlot>,
) -> Result<(), ImportError> {
    if layer_reference.entries == 0 {
        return Ok(());
    }
    let layer = document.view(layer_reference)?;
    for layer_index in 0..layer.meta.count as usize {
        let layer_entry = layer.entry(layer_index)?;
        if !matches!(layer.meta.version, 20 | 21 | 22 | 23 | 24 | 25 | 26) {
            return Err(ImportError::Version(*b"LAYR", layer.meta.version));
        }
        let image = read_string(document, reference(layer_entry, 4)?)?;
        let layer_flags = u32_at(layer_entry, 36)?;
        let uses_constant_color = (layer_flags & 0x400) != 0;
        if image.is_empty() && !uses_constant_color {
            continue;
        }
        let constant_color = layr_constant_color(layer_entry);
        let (
            fresnel_type,
            fresnel_exponent,
            fresnel_min,
            fresnel_max_offset,
            fresnel_inverted_mask,
        ) = layr_fresnel_fields(layer_entry, layer.meta.version);
        let post_noise_shift = if layer.meta.version >= 24 { 8 } else { 0 };
        let flipbook_rows_offset = 156 + post_noise_shift;
        let flipbook_columns_offset = 160 + post_noise_shift;
        let flipbook_frame_offset = 164 + post_noise_shift;
        let uv_offset_offset = 180 + post_noise_shift;
        let uv_angle_offset = 208 + post_noise_shift;
        let uv_tiling_offset = 244 + post_noise_shift;
        // LAYR.mapAlpha (not RGB brightness).
        let alpha_factor_offset = 312 + post_noise_shift;
        layers.push(TextureSlot {
            semantic,
            logical_path: Arc::from(image.replace('\\', "/").to_ascii_lowercase()),
            uv_set: u32_at(layer_entry, 40)?.min(255) as u8,
            channel: u32_at(layer_entry, 44)?.min(255) as u8,
            alpha_factor: f32_at(layer_entry, alpha_factor_offset + 8).unwrap_or(1.0),
            flags: layer_flags,
            color_multiply: f32_at(layer_entry, 56).unwrap_or(1.0),
            color_add: f32_at(layer_entry, 76).unwrap_or(0.0),
            uv_offset: Vec2::new(
                f32_at(layer_entry, uv_offset_offset + 8).unwrap_or(0.0),
                f32_at(layer_entry, uv_offset_offset + 12).unwrap_or(0.0),
            ),
            uv_angle: f32_at(layer_entry, uv_angle_offset + 16).unwrap_or(0.0),
            uv_tiling: Vec2::new(
                f32_at(layer_entry, uv_tiling_offset + 8).unwrap_or(1.0),
                f32_at(layer_entry, uv_tiling_offset + 12).unwrap_or(1.0),
            ),
            flipbook_rows: u32_at(layer_entry, flipbook_rows_offset)?.min(u16::MAX as u32) as u16,
            flipbook_columns: u32_at(layer_entry, flipbook_columns_offset)?.min(u16::MAX as u32)
                as u16,
            flipbook_frame: u16_at(layer_entry, flipbook_frame_offset + 8)?,
            constant_color,
            fresnel_type,
            fresnel_exponent,
            fresnel_min,
            fresnel_max_offset,
            fresnel_inverted_mask,
        });
    }
    Ok(())
}

fn import_layered_material(
    document: &M3Document,
    materials: SectionView<'_>,
    index: usize,
    source_family: u8,
    layer_fields: &[(usize, TextureSemantic)],
    blend_mode: u8,
    two_sided: bool,
) -> Result<MaterialAsset, ImportError> {
    let entry = materials.entry(index)?;
    let mut layers = Vec::new();
    for (offset, semantic) in layer_fields {
        import_layer_reference(document, reference(entry, *offset)?, *semantic, &mut layers)?;
    }

    // TER_ has an authored distinction that cannot be reconstructed from
    // MaterialAsset.layers: import_layer_reference intentionally drops a LAYR
    // with an empty image path, which made both Braxis cut/stencil TER_ and the
    // Heaven/Hell replacement TER_ look like `layers.is_empty()`. Preserve the
    // raw LAYR image-reference presence as a normalized source-family-4 flag.
    let terrain_additional_flags = if source_family == 4 {
        let layer_reference = reference(entry, 12)?;
        let no_image_reference = if layer_reference.entries == 0 {
            true
        } else {
            let layer_view = document.view(layer_reference)?;
            if layer_view.meta.count == 0 {
                true
            } else {
                reference(layer_view.entry(0)?, 4)?.entries == 0
            }
        };
        if no_image_reference {
            MATERIAL_ADDITIONAL_TERRAIN_NO_IMAGE_REFERENCE
        } else {
            0
        }
    } else {
        0
    };

    Ok(MaterialAsset {
        layers: layers.into(),
        source_family,
        // Keep the complete immutable source material. New renderer semantics
        // can be added without touching CASC or re-parsing the model.
        graph_data: Arc::from(entry.to_vec()),
        blend_mode,
        layer_operation: 0,
        emissive_operation: 2,
        emissive2_operation: 2,
        render_flags: 0,
        additional_flags: terrain_additional_flags,
        depth_blend_falloff: 0.0,
        cutout: 0.01,
        two_sided,
        use_vertex_color: false,
        use_vertex_alpha: false,
        specularity: 16.0,
        specular_multiplier: 1.0,
        emissive_multiplier: 1.0,
    })
}

fn raw_graph_material(
    materials: SectionView<'_>,
    index: usize,
    source_family: u8,
    blend_mode: u8,
    two_sided: bool,
) -> Result<MaterialAsset, ImportError> {
    let entry = materials.entry(index)?;
    Ok(MaterialAsset {
        layers: Arc::from([]),
        source_family,
        graph_data: Arc::from(entry.to_vec()),
        blend_mode,
        layer_operation: 0,
        emissive_operation: 2,
        emissive2_operation: 2,
        render_flags: 0,
        additional_flags: 0,
        depth_blend_falloff: 0.0,
        cutout: 0.0,
        two_sided,
        use_vertex_color: false,
        use_vertex_alpha: false,
        specularity: 0.0,
        specular_multiplier: 1.0,
        emissive_multiplier: 0.0,
    })
}

#[derive(Debug, Clone, Copy)]
struct BufferGraphTextureLayer {
    resource_index: Option<usize>,
    constant_color: Vec4,
    uv_source: u32,
    /// `CHANNELSELECT_*` of `LAYR`, not the stored MADD number.
    channel: u8,
    color_multiply: f32,
    color_add: f32,
    alpha_factor: f32,
    clamp: bool,
    uv_offset: Vec2,
    uv_angle_degrees: f32,
    uv_tiling: Vec2,
    operation: Option<u8>,
}

#[derive(Debug, Clone, Copy)]
struct BufferParticleMaterialGraph {
    diffuse: BufferGraphTextureLayer,
    alpha_mask: BufferGraphTextureLayer,
    alpha_mask2: BufferGraphTextureLayer,
    emissive: BufferGraphTextureLayer,
    alpha_test_threshold: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BufferMaterialSurfaceState {
    blend_mode: u8,
    depth_blend_falloff: f32,
    flags: u32,
}

/// Decode only fields whose byte layout is proven for the exact retail MADD
/// revision. Keeping this separate from graph decoding makes the binary
/// offsets independently testable and prevents a future graph permutation
/// from silently restoring opaque fallback rendering.
fn buffer_material_surface_state(version: u32, material: &[u8]) -> BufferMaterialSurfaceState {
    if !matches!(version, 2 | 3) {
        return BufferMaterialSurfaceState {
            blend_mode: 0,
            depth_blend_falloff: 0.0,
            flags: 0,
        };
    }
    BufferMaterialSurfaceState {
        blend_mode: u32_at(material, 124).unwrap_or(0).min(u8::MAX as u32) as u8,
        depth_blend_falloff: f32_at(material, 116)
            .ok()
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(0.0),
        flags: u32_at(material, 136).unwrap_or(0),
    }
}

fn buffer_graph_offset(graph: &[u8], offset: usize) -> Result<usize, ImportError> {
    usize::try_from(u64_at(graph, offset)?)
        .map_err(|_| ImportError::Invalid("MADD graph offset exceeds address space"))
}

fn buffer_graph_roots(graph: &[u8]) -> Result<Vec<(usize, u32)>, ImportError> {
    let count = u32_at(graph, 0)? as usize;
    if count > 64 {
        return Err(ImportError::Invalid("MADD graph has too many root nodes"));
    }
    let table = buffer_graph_offset(graph, 12)?;
    let mut roots = Vec::with_capacity(count);
    for root_index in 0..count {
        let table_offset = table
            .checked_add(root_index.checked_mul(8).ok_or(ImportError::Overflow)?)
            .ok_or(ImportError::Overflow)?;
        let node = buffer_graph_offset(graph, table_offset)?;
        roots.push((node, u32_at(graph, node)?));
    }
    Ok(roots)
}

fn buffer_graph_non_empty_kinds(graph: &[u8]) -> Result<Vec<u32>, ImportError> {
    Ok(buffer_graph_roots(graph)?
        .into_iter()
        .filter_map(|(_, kind)| (kind != 0).then_some(kind))
        .collect())
}

/// Return the authored root-node kinds for a compiled MADD material graph.
/// This is intentionally structural diagnostics: callers can prove which
/// retail graph permutation reached the importer without guessing from asset
/// names or texture filenames.
/// A family-12 node ("Rail") graph that the rail compiler does not reproduce
/// yet (lit/normal/cubemap modules ...). Its importer fallback only binds the
/// raw resources, which draws opaque garbage on particle cards. Selected by the
/// graph's module CRCs: any module outside the StdMat fragment set.
pub fn buffer_material_is_unsupported_node_graph(material: &MaterialAsset) -> bool {
    if material.source_family != 12 || rail_material::RailProgram::from_material(material).is_some() {
        return false;
    }
    let graph = &material.graph_data[..];
    let Ok(roots) = buffer_graph_roots(graph) else {
        return false;
    };
    let Ok(table) = buffer_graph_offset(graph, 4) else {
        return false;
    };
    (0..roots.len()).any(|index| {
        u32_at(graph, table + index * 4).is_ok_and(|module| !dd::is_fragment_module(module))
    })
}

pub fn buffer_material_root_kinds(material: &MaterialAsset) -> Option<Vec<u32>> {
    (material.source_family == 12)
        .then(|| buffer_graph_roots(&material.graph_data).ok())
        .flatten()
        .map(|roots| roots.into_iter().map(|(_, kind)| kind).collect())
}

/// Decode a compiled MADD texture node. The outer node points at four common
/// payload blocks (resource, UV source, UV transform, layer math); an emissive
/// node has a fifth block containing its authored combine operation.
fn decode_buffer_graph_texture_layer(
    graph: &[u8],
    node: usize,
    kind: u32,
) -> Result<BufferGraphTextureLayer, ImportError> {
    if !matches!(kind, 4 | 5) {
        return Err(ImportError::Invalid("unexpected MADD texture node kind"));
    }

    // All currently shipped MADD node revisions use four outer references.
    // The fourth one owns the variable-length payload pointer table.
    let payload = buffer_graph_offset(graph, node + 28)?;
    let resource = buffer_graph_offset(graph, payload)?;
    let uv_source = buffer_graph_offset(graph, payload + 8)?;
    let uv_transform = buffer_graph_offset(graph, payload + 16)?;
    let layer_math = buffer_graph_offset(graph, payload + 24)?;
    let operation = if kind == 5 {
        let operation = buffer_graph_offset(graph, payload + 32)?;
        Some(u32_at(graph, operation)?.min(u8::MAX as u32) as u8)
    } else {
        None
    };

    let resource_index = Some(decode_buffer_texture_resource(
        graph.get(resource..resource.checked_add(8).ok_or(ImportError::Overflow)?)
            .ok_or(ImportError::Invalid("truncated MADD texture resource"))?,
    )?);
    let constant_color = Vec4::ONE;

    let selection = madd_parameters::ChannelSelection::decode(
        graph.get(layer_math..layer_math.checked_add(20).ok_or(ImportError::Overflow)?)
            .ok_or(ImportError::Invalid("truncated MADD layer math"))?,
    )?;
    let (color_multiply, color_add) = selection.color_scale();
    Ok(BufferGraphTextureLayer {
        resource_index,
        constant_color,
        uv_source: u32_at(graph, uv_source)?,
        uv_offset: Vec2::new(
            f32_at(graph, uv_transform)?,
            f32_at(graph, uv_transform + 4)?,
        ),
        uv_tiling: Vec2::new(
            f32_at(graph, uv_transform + 8)?,
            f32_at(graph, uv_transform + 12)?,
        ),
        // Compiled buffer graphs store the authored editor angle in degrees;
        // ordinary LAYR sections store the runtime angle in radians.
        uv_angle_degrees: f32_at(graph, uv_transform + 24)?,
        channel: selection.layer_channel()?,
        color_multiply,
        color_add,
        alpha_factor: selection.alpha_factor,
        clamp: selection.clamp,
        operation,
    })
}

fn decode_buffer_texture_resource(resource: &[u8]) -> Result<usize, ImportError> {
    // Base98025 callback RVA 0x12a0530 (TexDiffuse and TexAlpha): word 0
    // indexes the resource table; word 1 contains flags, NOT a resource kind.
    // In particular flags=2 still uses the texture and never reads a float4
    // beyond this eight-byte payload. Bit 2 selects a special runtime resource.
    let index = u32_at(resource, 0)?;
    let flags = u32_at(resource, 4)?;
    if index > i32::MAX as u32 || flags & !0xb != 0 {
        return Err(ImportError::Invalid("unsupported MADD runtime texture resource"));
    }
    Ok(index as usize)
}

fn decode_buffer_graph_scalar(graph: &[u8], node: usize) -> Result<f32, ImportError> {
    if u32_at(graph, node)? != 1 {
        return Err(ImportError::Invalid("unexpected MADD scalar node kind"));
    }
    let payload = buffer_graph_offset(graph, node + 28)?;
    let value = buffer_graph_offset(graph, payload)?;
    f32_at(graph, value)
}

fn buffer_graph_parameter_id(graph: &[u8], node: usize) -> Result<u32, ImportError> {
    let metadata = buffer_graph_offset(graph, node + 4)?;
    u32_at(graph, metadata)
}

fn buffer_graph_named_parameter<'a>(
    graph: &'a [u8], node: usize, id: u32,
) -> Result<Option<&'a [u8]>, ImportError> {
    let count = u32_at(graph, node)? as usize;
    if count > 64 {
        return Err(ImportError::Invalid("too many MADD group parameters"));
    }
    let names = buffer_graph_offset(graph, node + 4)?;
    let sizes = buffer_graph_offset(graph, node + 12)?;
    let values = buffer_graph_offset(graph, node + 28)?;
    let mut result = None;
    for index in 0..count {
        if u32_at(graph, names.checked_add(index * 4).ok_or(ImportError::Overflow)?)? != id {
            continue;
        }
        if result.is_some() {
            return Err(ImportError::Invalid("duplicate MADD parameter name"));
        }
        let size = u16_at(graph, sizes.checked_add(index * 2).ok_or(ImportError::Overflow)?)? as usize;
        let start = buffer_graph_offset(graph, values.checked_add(index * 8).ok_or(ImportError::Overflow)?)?;
        let end = start.checked_add(size).ok_or(ImportError::Overflow)?;
        result = Some(graph.get(start..end).ok_or(ImportError::Invalid("truncated MADD parameter"))?);
    }
    Ok(result)
}

fn decode_buffer_alpha_test(graph: &[u8], node: usize) -> Result<Option<f32>, ImportError> {
    // CRC32("AlphaTestThreshold"), matched against the installed Base98025
    // parameter name. A scalar's position is NOT its semantic identity.
    let Some(value) = buffer_graph_named_parameter(graph, node, 0xf91889c5)? else {
        return Ok(None);
    };
    if value.len() != 4 {
        return Err(ImportError::Invalid("MADD alpha-test parameter must be four bytes"));
    }
    let value = f32_at(value, 0)?;
    if !value.is_finite() || value < 0.0 {
        return Err(ImportError::Invalid("invalid MADD alpha-test threshold"));
    }
    Ok(Some(value))
}

/// Decode the retail multilayer particle-card graph. This is selected by the
/// serialized node topology, not by an asset path or a map-specific rule.
/// Both graph variants occur in retail: the last scalar node is optional and
/// carries AlphaTestThreshold when present (not depth-intersection falloff).
fn decode_buffer_particle_material_graph(
    graph: &[u8],
) -> Result<Option<BufferParticleMaterialGraph>, ImportError> {
    let roots = buffer_graph_roots(graph)?;
    let kinds = roots.iter().map(|(_, kind)| *kind).collect::<Vec<_>>();
    let has_alpha_test = match kinds.as_slice() {
        [4, 4, 4, 5, 1, 0, 0, 0] => true,
        [4, 4, 4, 5, 0, 0, 0] => false,
        _ => return Ok(None),
    };

    let alpha_test_threshold = if has_alpha_test {
        let Some(value) = decode_buffer_alpha_test(graph, roots[4].0)? else {
            return Ok(None);
        };
        Some(value)
    } else {
        None
    };
    Ok(Some(BufferParticleMaterialGraph {
        diffuse: decode_buffer_graph_texture_layer(graph, roots[0].0, 4)?,
        alpha_mask: decode_buffer_graph_texture_layer(graph, roots[1].0, 4)?,
        alpha_mask2: decode_buffer_graph_texture_layer(graph, roots[2].0, 4)?,
        emissive: decode_buffer_graph_texture_layer(graph, roots[3].0, 5)?,
        alpha_test_threshold,
    }))
}

/// Identify the retail MADD graph used by team-colour UI cards such as unit
/// selection rings. High- and low-quality variants differ only by optional
/// empty root slots, so classify the serialized non-empty node topology. This
/// remains an authored-data decision and does not depend on an asset filename.
fn is_buffer_team_color_alpha_card_graph(graph: &[u8]) -> Result<bool, ImportError> {
    let non_empty_kinds = buffer_graph_non_empty_kinds(graph)?;
    Ok(non_empty_kinds.as_slice() == [7, 2, 2, 8, 3, 3])
}

/// Three-resource volume/smoke surface emitted by the retail DD material
/// compiler. The serialized graph routes resource 2 to colour and resources
/// 0/1 through the two independent coverage branches. Classify the complete
/// non-empty topology so unrelated multi-texture MADD graphs keep their own
/// authored resource graph.
fn is_buffer_three_layer_volume_graph(graph: &[u8]) -> Result<bool, ImportError> {
    Ok(buffer_graph_non_empty_kinds(graph)?.as_slice()
        == [7, 2, 1, 1, 8, 3, 9, 3, 6, 8, 8, 6, 3, 3, 3, 5, 3, 4])
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BufferIntensityCardGraph {
    alpha_factor: f32,
    color_multiply: f32,
    color_add: f32,
}

/// Decode the compiled single-resource intensity-card graph shipped by the
/// Deathwing directional reticles. The graph's bitmap has opaque DDS alpha;
/// its stable parameter node applies 4/3*x-2/15 contrast and routes that RGB
/// intensity to material coverage. Selection is by the complete non-empty
/// root topology and the referenced parameter-node kind, never an asset name.
fn decode_buffer_intensity_card_graph(
    graph: &[u8],
) -> Result<Option<BufferIntensityCardGraph>, ImportError> {
    let roots = buffer_graph_roots(graph)?;
    let non_empty_kinds = roots
        .iter()
        .filter_map(|(_, kind)| (*kind != 0).then_some(*kind))
        .collect::<Vec<_>>();
    if non_empty_kinds.as_slice() != [7, 2, 1, 1, 8, 6, 5, 3, 3] {
        return Ok(None);
    }
    let Some((node, _)) = roots.iter().find(|(_, kind)| *kind == 5) else {
        return Ok(None);
    };
    let payload = buffer_graph_offset(graph, *node + 28)?;
    let parameters = buffer_graph_offset(graph, payload)?;
    if u32_at(graph, parameters)? != 8 {
        return Ok(None);
    }
    let decoded = BufferIntensityCardGraph {
        alpha_factor: f32_at(graph, parameters + 4)?,
        color_multiply: f32_at(graph, parameters + 8)?,
        color_add: f32_at(graph, parameters + 12)?,
    };
    if !decoded.alpha_factor.is_finite()
        || !decoded.color_multiply.is_finite()
        || !decoded.color_add.is_finite()
    {
        return Err(ImportError::Invalid(
            "non-finite MADD intensity-card parameters",
        ));
    }
    Ok(Some(decoded))
}

/// CRC32 (IEEE, as `zlib.crc32`) of an ASCII name. The retail renderer keys
/// compiled MADD graph modules and their serialized parameters by CRC32 of the
/// registered name, e.g. `AlphaTestThreshold` = 0xf91889c5.
const fn dd_crc32(name: &str) -> u32 {
    let bytes = name.as_bytes();
    let mut crc = 0xffff_ffffu32;
    let mut index = 0;
    while index < bytes.len() {
        crc ^= bytes[index] as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
            bit += 1;
        }
        index += 1;
    }
    !crc
}

/// Data-driven (DD) material module and parameter names of the retail
/// renderer. Source: `mods/core.stormmod/base.stormdata/shadercache_dx11.bin`
/// (Base98785): its `BSDD` module table (288 modules, 32-byte entries of
/// name-CRC, parameter count, parameter-record offset), its `BPDD` parameter
/// records (40 bytes: name, CRC, constant offset, type) and the `TSDD` string
/// table that names both. A compiled MADD graph header stores one module CRC
/// per root (u32 count, u64 module-CRC table, u64 root-pointer table) and each
/// root stores its authored parameters by parameter-name CRC.
mod dd {
    use super::dd_crc32 as crc;

    pub const DIFFUSE: u32 = crc("Diffuse");
    pub const DIFFUSE_FAST: u32 = crc("DiffuseFast");
    pub const DIFFUSE_TEAM_COLOR: u32 = crc("DiffuseTeamColor");
    pub const DIFFUSE_CONSTANT: u32 = crc("DiffuseConstant");
    pub const DIFFUSE_CONSTANT_TEAM: u32 = crc("DiffuseConstantTeam");
    pub const DECAL: u32 = crc("Decal");
    pub const ALPHA_MASK: u32 = crc("AlphaMask");
    pub const ALPHA_MASK_H: u32 = crc("AlphaMaskH");
    pub const ALPHA_MASK2: u32 = crc("AlphaMask2");
    pub const ALPHA_MASK2_H: u32 = crc("AlphaMask2H");
    pub const EMISSIVE: u32 = crc("Emissive");
    pub const EMISSIVE_FAST: u32 = crc("EmissiveFast");
    pub const EMISSIVE_TEAM: u32 = crc("EmissiveTeam");
    pub const EMISSIVE_CONSTANT: u32 = crc("EmissiveConstant");
    pub const EMISSIVE_CONSTANT_TEAM: u32 = crc("EmissiveConstantTeam");
    pub const EMISSIVE2: u32 = crc("Emissive2");
    pub const EMISSIVE2_FAST: u32 = crc("Emissive2Fast");
    pub const EMISSIVE2_TEAM: u32 = crc("Emissive2Team");
    pub const EMISSIVE2_CONSTANT: u32 = crc("Emissive2Constant");
    pub const EMISSIVE2_CONSTANT_TEAM: u32 = crc("Emissive2ConstantTeam");
    pub const NORMAL: u32 = crc("Normal");
    pub const NORMAL_WORLD: u32 = crc("NormalWorld");
    pub const SPECULAR: u32 = crc("Specular");
    pub const SPECULAR_CONSTANT: u32 = crc("SpecularConstant");
    pub const GLOSS: u32 = crc("Gloss");
    pub const ENVIO_MASK: u32 = crc("EnvioMask");
    pub const AO_MASK: u32 = crc("AOMask");
    pub const LIGHT_MAP: u32 = crc("LightMap");
    pub const HEIGHT_MAP: u32 = crc("HeightMap");
    pub const DEPTH_BLEND: u32 = crc("DepthBlend");
    pub const ALPHA_TEST: u32 = crc("AlphaTest");
    pub const LIGHTING_DEFERRED: u32 = crc("LightingDeferred");
    pub const LIGHTING_FORWARD: u32 = crc("LightingForward");
    pub const COMBO_EC_SPEC_LIGHTING_DEFERRED: u32 = crc("ComboECSpecLightingDeferred");
    pub const TWO_SIDED: u32 = crc("TwoSided");
    pub const DISPLACEMENT: u32 = crc("Displacement");
    pub const SPLAT_PS: u32 = crc("SplatPS");

    /// Modules with no authored parameters that change the colour/coverage
    /// translation below (pipeline plumbing, fog, FOW, finalisation), or
    /// whose authored effect is documented as not yet reproduced:
    /// Fresnel* (view-angle attenuation; FresnelParams* layout unproven),
    /// Envio*/SphereEnvio* (reflection colour; MADD environment bitmaps are
    /// not bound by this translation), PremultiplyAlpha, constants for
    /// non-colour channels and the displacement strength modules.
    pub const PASS_THROUGH: &[u32] = &[
        crc("MaterialFinalize"),
        crc("MaterialFinalizeH"),
        crc("Fog"),
        crc("FOW"),
        crc("FogAmount"),
        crc("ECSpec"),
        crc("ReconstructBinormal"),
        crc("ClampOutput"),
        crc("PremultiplyAlpha"),
        crc("SplatMaterialAttenuation"),
        crc("FresnelSetup"),
        crc("FresnelSetupSimplified"),
        crc("FresnelAlpha"),
        crc("FresnelAlpha2"),
        crc("FresnelDiffuse"),
        crc("FresnelEmissive"),
        crc("FresnelEmissive2"),
        crc("FresnelSpecular"),
        crc("FresnelEnvio"),
        crc("FresnelEnvioMask"),
        crc("FresnelDisplacement"),
        crc("Envio"),
        crc("EnvioBlurred"),
        crc("EnvioBlurredFast"),
        crc("EnvioConstant"),
        crc("EnvioNonReflective"),
        crc("EnvioNonReflectiveBlurred"),
        crc("SphereEnvio"),
        crc("SphereEnvioBlurred"),
        crc("SphereEnvioNonReflective"),
        crc("SphereEnvioNonReflectiveBlurred"),
        crc("EnvioMaskConstant"),
        crc("GlossConstant"),
        crc("AOMaskConstant"),
        crc("LightMapConstant"),
        crc("DisplacementStrength"),
        crc("DisplacementStrengthConstant"),
        crc("DisplacementPreFresnel"),
        crc("DisplacementNormalConstant"),
    ];

    /// Every module the fragment translation understands.
    pub const LAYER_AND_STATE: &[u32] = &[
        DIFFUSE, DIFFUSE_FAST, DIFFUSE_TEAM_COLOR, DIFFUSE_CONSTANT, DIFFUSE_CONSTANT_TEAM, DECAL,
        ALPHA_MASK, ALPHA_MASK_H, ALPHA_MASK2, ALPHA_MASK2_H, EMISSIVE, EMISSIVE_FAST,
        EMISSIVE_TEAM, EMISSIVE_CONSTANT, EMISSIVE_CONSTANT_TEAM, EMISSIVE2, EMISSIVE2_FAST,
        EMISSIVE2_TEAM, EMISSIVE2_CONSTANT, EMISSIVE2_CONSTANT_TEAM, NORMAL, NORMAL_WORLD,
        SPECULAR, SPECULAR_CONSTANT, GLOSS, ENVIO_MASK, AO_MASK, LIGHT_MAP, HEIGHT_MAP,
        DEPTH_BLEND, ALPHA_TEST, LIGHTING_DEFERRED, LIGHTING_FORWARD,
        COMBO_EC_SPEC_LIGHTING_DEFERRED, TWO_SIDED, DISPLACEMENT, SPLAT_PS,
    ];

    pub fn is_fragment_module(module: u32) -> bool {
        LAYER_AND_STATE.contains(&module) || PASS_THROUGH.contains(&module)
    }

    pub const TEX_DIFFUSE: u32 = crc("TexDiffuse");
    pub const DIFFUSE_UV_SELECTION: u32 = crc("DiffuseUVSelection");
    pub const DIFFUSE_UV_TRANSFORM: u32 = crc("DiffuseUVTransform");
    pub const DIFFUSE_CHANNEL_SELECTION: u32 = crc("DiffuseChannelSelection");
    pub const DIFFUSE_CONSTANT_PARAM: u32 = crc("DiffuseConstant");
    pub const TEX_DECAL: u32 = crc("TexDecal");
    pub const DECAL_UV_SELECTION: u32 = crc("DecalUVSelection");
    pub const DECAL_UV_TRANSFORM: u32 = crc("DecalUVTransform");
    pub const DECAL_CHANNEL_SELECTION: u32 = crc("DecalChannelSelection");
    pub const TEX_ALPHA: u32 = crc("TexAlpha");
    pub const ALPHA_UV_SELECTION: u32 = crc("AlphaUVSelection");
    pub const ALPHA_UV_TRANSFORM: u32 = crc("AlphaUVTransform");
    pub const ALPHA_CHANNEL_SELECTION: u32 = crc("AlphaChannelSelection");
    pub const TEX_ALPHA2: u32 = crc("TexAlpha2");
    pub const ALPHA2_UV_SELECTION: u32 = crc("Alpha2UVSelection");
    pub const ALPHA2_UV_TRANSFORM: u32 = crc("Alpha2UVTransform");
    pub const ALPHA2_CHANNEL_SELECTION: u32 = crc("Alpha2ChannelSelection");
    pub const TEX_EMISSIVE: u32 = crc("TexEmissive");
    pub const EMISSIVE_UV_SELECTION: u32 = crc("EmissiveUVSelection");
    pub const EMISSIVE_UV_TRANSFORM: u32 = crc("EmissiveUVTransform");
    pub const EMISSIVE_CHANNEL_SELECTION: u32 = crc("EmissiveChannelSelection");
    pub const EMISSIVE_CONTROL: u32 = crc("EmissiveControl");
    pub const EMISSIVE_CONSTANT_PARAM: u32 = crc("EmissiveConstant");
    pub const TEX_EMISSIVE2: u32 = crc("TexEmissive2");
    pub const EMISSIVE2_UV_SELECTION: u32 = crc("Emissive2UVSelection");
    pub const EMISSIVE2_UV_TRANSFORM: u32 = crc("Emissive2UVTransform");
    pub const EMISSIVE2_CHANNEL_SELECTION: u32 = crc("Emissive2ChannelSelection");
    pub const EMISSIVE2_CONTROL: u32 = crc("Emissive2Control");
    pub const EMISSIVE2_CONSTANT_PARAM: u32 = crc("Emissive2Constant");
    pub const TEX_NORMAL: u32 = crc("TexNormal");
    pub const NORMAL_UV_SELECTION: u32 = crc("NormalUVSelection");
    pub const NORMAL_UV_TRANSFORM: u32 = crc("NormalUVTransform");
    pub const TEX_SPECULAR: u32 = crc("TexSpecular");
    pub const SPECULAR_UV_SELECTION: u32 = crc("SpecularUVSelection");
    pub const SPECULAR_UV_TRANSFORM: u32 = crc("SpecularUVTransform");
    pub const SPECULAR_CHANNEL_SELECTION: u32 = crc("SpecularChannelSelection");
    pub const TEX_GLOSS: u32 = crc("TexGloss");
    pub const GLOSS_UV_SELECTION: u32 = crc("GlossUVSelection");
    pub const GLOSS_UV_TRANSFORM: u32 = crc("GlossUVTransform");
    pub const GLOSS_CHANNEL_SELECTION: u32 = crc("GlossChannelSelection");
    pub const TEX_ENVIO_MASK: u32 = crc("TexEnvioMask");
    pub const ENVIO_MASK_UV_SELECTION: u32 = crc("EnvioMaskUVSelection");
    pub const ENVIO_MASK_UV_TRANSFORM: u32 = crc("EnvioMaskUVTransform");
    pub const ENVIO_MASK_CHANNEL_SELECTION: u32 = crc("EnvioMaskChannelSelection");
    pub const TEX_AO_MASK: u32 = crc("TexAOMask");
    pub const AO_MASK_UV_SELECTION: u32 = crc("AOMaskUVSelection");
    pub const AO_MASK_UV_TRANSFORM: u32 = crc("AOMaskUVTransform");
    pub const AO_MASK_CHANNEL_SELECTION: u32 = crc("AOMaskChannelSelection");
    pub const TEX_LIGHTMAP: u32 = crc("TexLightmap");
    pub const LIGHTMAP_UV_SELECTION: u32 = crc("LightmapUVSelection");
    pub const LIGHTMAP_UV_TRANSFORM: u32 = crc("LightmapUVTransform");
    pub const LIGHTMAP_CHANNEL_SELECTION: u32 = crc("LightmapChannelSelection");
    pub const TEX_HEIGHTMAP: u32 = crc("TexHeightmap");
    pub const HEIGHTMAP_UV_SELECTION: u32 = crc("HeightmapUVSelection");
    pub const HEIGHTMAP_UV_TRANSFORM: u32 = crc("HeightmapUVTransform");
    pub const HEIGHTMAP_CHANNEL_SELECTION: u32 = crc("HeightmapChannelSelection");
    pub const SPECULAR_CONSTANT_PARAM: u32 = crc("SpecularConstant");
    pub const DEPTH_BLEND_THRESHHOLD: u32 = crc("DepthBlendThreshhold");
    pub const ALPHA_TEST_THRESHOLD: u32 = crc("AlphaTestThreshold");
    pub const SPECULARITY: u32 = crc("Specularity");
}

/// One compiled MADD root: its module CRC and authored `(parameter CRC,
/// value bytes)` pairs. Unused port slots (name 0 / size 0) are skipped.
struct DdModule<'a> {
    module: u32,
    params: Vec<(u32, &'a [u8])>,
}

impl<'a> DdModule<'a> {
    fn get(&self, name: u32) -> Option<&'a [u8]> {
        self.params
            .iter()
            .find_map(|(id, value)| (*id == name).then_some(*value))
    }

    fn scalar(&self, name: u32) -> Result<Option<f32>, ImportError> {
        match self.get(name) {
            None => Ok(None),
            Some(value) if value.len() == 4 => {
                let value = f32_at(value, 0)?;
                if value.is_finite() {
                    Ok(Some(value))
                } else {
                    Err(ImportError::Invalid("non-finite MADD scalar parameter"))
                }
            }
            Some(_) => Err(ImportError::Invalid("MADD scalar parameter is not four bytes")),
        }
    }
}

/// Read every root of a compiled fragment graph with its module CRC. Returns
/// `None` if the header has no module table (pre-module revisions).
fn decode_dd_modules(graph: &[u8]) -> Result<Option<Vec<DdModule<'_>>>, ImportError> {
    let roots = buffer_graph_roots(graph)?;
    let modules = buffer_graph_offset(graph, 4)?;
    let mut module_crcs = Vec::with_capacity(roots.len());
    for index in 0..roots.len() {
        let Ok(module) = u32_at(graph, modules + index * 4) else {
            return Ok(None);
        };
        // Only fragment modules have fully initialised parameter tables.
        // Rail graphs leave unused port slots uninitialised, so reject the
        // graph on its module CRCs before touching any parameter table.
        if !dd::is_fragment_module(module) {
            return Ok(None);
        }
        module_crcs.push(module);
    }
    let mut decoded = Vec::with_capacity(roots.len());
    for ((node, count), module) in roots.into_iter().zip(module_crcs) {
        let count = count as usize;
        if count > 64 {
            return Err(ImportError::Invalid("too many MADD module parameters"));
        }
        let mut params = Vec::with_capacity(count);
        if count > 0 {
            let names = buffer_graph_offset(graph, node + 4)?;
            let sizes = buffer_graph_offset(graph, node + 12)?;
            let values = buffer_graph_offset(graph, node + 28)?;
            for slot in 0..count {
                let name = u32_at(graph, names + slot * 4)?;
                let size = u16_at(graph, sizes + slot * 2)? as usize;
                if name == 0 || size == 0 {
                    continue;
                }
                let start = buffer_graph_offset(graph, values + slot * 8)?;
                let end = start.checked_add(size).ok_or(ImportError::Overflow)?;
                params.push((
                    name,
                    graph
                        .get(start..end)
                        .ok_or(ImportError::Invalid("truncated MADD module parameter"))?,
                ));
            }
        }
        decoded.push(DdModule { module, params });
    }
    Ok(Some(decoded))
}

/// Decode one StdMat-layer module (`Tex*`, `*UVSelection`, `*UVTransform`,
/// `*ChannelSelection`, optional `*Control`) by parameter-name CRC, using the
/// same proven payload decoders as the fixed-topology particle graph.
fn decode_dd_texture_layer(
    module: &DdModule<'_>,
    texture: u32,
    uv_selection: u32,
    uv_transform: u32,
    channel_selection: Option<u32>,
    control: Option<u32>,
) -> Result<Option<BufferGraphTextureLayer>, ImportError> {
    let Some(resource) = module.get(texture) else {
        return Ok(None);
    };
    if resource.len() != 8 {
        return Err(ImportError::Invalid("MADD texture parameter is not eight bytes"));
    }
    let resource_index = decode_buffer_texture_resource(resource)?;
    let uv_source = match module.get(uv_selection) {
        Some(value) => u32_at(value, 0)?,
        None => 0,
    };
    let (uv_offset, uv_tiling, uv_angle_degrees) = match module.get(uv_transform) {
        Some(value) if value.len() >= 28 => (
            Vec2::new(f32_at(value, 0)?, f32_at(value, 4)?),
            Vec2::new(f32_at(value, 8)?, f32_at(value, 12)?),
            f32_at(value, 24)?,
        ),
        Some(_) => return Err(ImportError::Invalid("truncated MADD UV transform")),
        None => (Vec2::ZERO, Vec2::ONE, 0.0),
    };
    let (channel, color_multiply, color_add, alpha_factor, clamp) =
        match channel_selection.and_then(|name| module.get(name)) {
            Some(value) => {
                let selection = madd_parameters::ChannelSelection::decode(value)?;
                let (multiply, add) = selection.color_scale();
                (
                    selection.layer_channel()?,
                    multiply,
                    add,
                    selection.alpha_factor,
                    selection.clamp,
                )
            }
            // Modules without a channel parameter (Normal) sample plain RGB.
            None => (0, 1.0, 0.0, 1.0, false),
        };
    let operation = match control.and_then(|name| module.get(name)) {
        Some(value) => Some(u32_at(value, 0)?.min(u8::MAX as u32) as u8),
        None => None,
    };
    Ok(Some(BufferGraphTextureLayer {
        resource_index: Some(resource_index),
        constant_color: Vec4::ONE,
        uv_source,
        channel,
        color_multiply,
        color_add,
        alpha_factor,
        clamp,
        uv_offset,
        uv_angle_degrees,
        uv_tiling,
        operation,
    }))
}

/// A `*Constant` colour module. Parameter type 24 is the packed BGRA colour
/// proven by registered constant-colour callback 0x129f0c0 (Base98025).
fn decode_dd_constant_layer(
    module: &DdModule<'_>,
    constant: u32,
    control: Option<u32>,
) -> Result<Option<BufferGraphTextureLayer>, ImportError> {
    let Some(value) = module.get(constant) else {
        return Ok(None);
    };
    if value.len() != 4 {
        return Err(ImportError::Invalid("MADD constant colour is not packed BGRA"));
    }
    let operation = match control.and_then(|name| module.get(name)) {
        Some(value) => Some(u32_at(value, 0)?.min(u8::MAX as u32) as u8),
        None => None,
    };
    Ok(Some(BufferGraphTextureLayer {
        resource_index: None,
        constant_color: Vec4::new(value[2] as f32, value[1] as f32, value[0] as f32, value[3] as f32)
            / 255.0,
        uv_source: 0,
        channel: 0,
        color_multiply: 1.0,
        color_add: 0.0,
        alpha_factor: 1.0,
        clamp: false,
        uv_offset: Vec2::ZERO,
        uv_angle_degrees: 0.0,
        uv_tiling: Vec2::ONE,
        operation,
    }))
}

/// Translate a compiled MADD *fragment* graph into the StdMat layer model.
///
/// Retail MADD graphs come in two kinds. Fragment graphs (about 90% of the
/// installed hero/effect family-12 materials) are a fixed chain of StdMat
/// modules (`DiffuseFast`, `AlphaMask`, `EmissiveFast`, `DepthBlend`,
/// `AlphaTest`, ...) whose parameters are the StdMat layer uniforms. These map
/// one-to-one onto the native layer slots and are decoded here, selected only
/// by module CRCs and parameter-name CRCs. "Rail" graphs (`RailTex`,
/// `RailRGBAMulti`, `GradientColorize`, `SurfaceBasic*`; mostly Deathwing)
/// are a real node network whose wiring is not stored in the M3; they and any
/// module not listed in [`dd`] return `None`.
fn decode_buffer_fragment_material(
    graph: &[u8],
    resource_paths: &[Option<Arc<str>>],
    surface: BufferMaterialSurfaceState,
) -> Result<Option<MaterialAsset>, ImportError> {
    let Some(modules) = decode_dd_modules(graph)? else {
        return Ok(None);
    };
    let mut slots: Vec<(TextureSemantic, BufferGraphTextureLayer)> = Vec::new();
    let mut emissive_operation = None;
    let mut emissive2_operation = None;
    let mut depth_blend = None;
    let mut alpha_test = None;
    let mut specularity = None;
    let mut lit = false;
    let mut two_sided = surface.flags & 0x8 != 0;
    let mut displacement = false;
    let mut splat = false;
    for module in &modules {
        let layer = match module.module {
            dd::DIFFUSE | dd::DIFFUSE_FAST | dd::DIFFUSE_TEAM_COLOR => decode_dd_texture_layer(
                module,
                dd::TEX_DIFFUSE,
                dd::DIFFUSE_UV_SELECTION,
                dd::DIFFUSE_UV_TRANSFORM,
                Some(dd::DIFFUSE_CHANNEL_SELECTION),
                None,
            )?
            .map(|layer| (TextureSemantic::Diffuse, layer)),
            dd::DIFFUSE_CONSTANT | dd::DIFFUSE_CONSTANT_TEAM => {
                decode_dd_constant_layer(module, dd::DIFFUSE_CONSTANT_PARAM, None)?
                    .map(|layer| (TextureSemantic::Diffuse, layer))
            }
            dd::DECAL => decode_dd_texture_layer(
                module,
                dd::TEX_DECAL,
                dd::DECAL_UV_SELECTION,
                dd::DECAL_UV_TRANSFORM,
                Some(dd::DECAL_CHANNEL_SELECTION),
                None,
            )?
            .map(|layer| (TextureSemantic::Decal, layer)),
            dd::ALPHA_MASK | dd::ALPHA_MASK_H => decode_dd_texture_layer(
                module,
                dd::TEX_ALPHA,
                dd::ALPHA_UV_SELECTION,
                dd::ALPHA_UV_TRANSFORM,
                Some(dd::ALPHA_CHANNEL_SELECTION),
                None,
            )?
            .map(|layer| (TextureSemantic::AlphaMask, layer)),
            dd::ALPHA_MASK2 | dd::ALPHA_MASK2_H => decode_dd_texture_layer(
                module,
                dd::TEX_ALPHA2,
                dd::ALPHA2_UV_SELECTION,
                dd::ALPHA2_UV_TRANSFORM,
                Some(dd::ALPHA2_CHANNEL_SELECTION),
                None,
            )?
            .map(|layer| (TextureSemantic::AlphaMask2, layer)),
            dd::EMISSIVE | dd::EMISSIVE_FAST | dd::EMISSIVE_TEAM => decode_dd_texture_layer(
                module,
                dd::TEX_EMISSIVE,
                dd::EMISSIVE_UV_SELECTION,
                dd::EMISSIVE_UV_TRANSFORM,
                Some(dd::EMISSIVE_CHANNEL_SELECTION),
                Some(dd::EMISSIVE_CONTROL),
            )?
            .map(|layer| (TextureSemantic::Emissive, layer)),
            dd::EMISSIVE_CONSTANT | dd::EMISSIVE_CONSTANT_TEAM => decode_dd_constant_layer(
                module,
                dd::EMISSIVE_CONSTANT_PARAM,
                Some(dd::EMISSIVE_CONTROL),
            )?
            .map(|layer| (TextureSemantic::Emissive, layer)),
            dd::EMISSIVE2 | dd::EMISSIVE2_FAST | dd::EMISSIVE2_TEAM => decode_dd_texture_layer(
                module,
                dd::TEX_EMISSIVE2,
                dd::EMISSIVE2_UV_SELECTION,
                dd::EMISSIVE2_UV_TRANSFORM,
                Some(dd::EMISSIVE2_CHANNEL_SELECTION),
                Some(dd::EMISSIVE2_CONTROL),
            )?
            .map(|layer| (TextureSemantic::Emissive2, layer)),
            dd::EMISSIVE2_CONSTANT | dd::EMISSIVE2_CONSTANT_TEAM => decode_dd_constant_layer(
                module,
                dd::EMISSIVE2_CONSTANT_PARAM,
                Some(dd::EMISSIVE2_CONTROL),
            )?
            .map(|layer| (TextureSemantic::Emissive2, layer)),
            dd::NORMAL | dd::NORMAL_WORLD => decode_dd_texture_layer(
                module,
                dd::TEX_NORMAL,
                dd::NORMAL_UV_SELECTION,
                dd::NORMAL_UV_TRANSFORM,
                None,
                None,
            )?
            .map(|layer| (TextureSemantic::Normal, layer)),
            dd::SPECULAR => decode_dd_texture_layer(
                module,
                dd::TEX_SPECULAR,
                dd::SPECULAR_UV_SELECTION,
                dd::SPECULAR_UV_TRANSFORM,
                Some(dd::SPECULAR_CHANNEL_SELECTION),
                None,
            )?
            .map(|layer| (TextureSemantic::Specular, layer)),
            dd::SPECULAR_CONSTANT => {
                decode_dd_constant_layer(module, dd::SPECULAR_CONSTANT_PARAM, None)?
                    .map(|layer| (TextureSemantic::Specular, layer))
            }
            dd::GLOSS => decode_dd_texture_layer(
                module,
                dd::TEX_GLOSS,
                dd::GLOSS_UV_SELECTION,
                dd::GLOSS_UV_TRANSFORM,
                Some(dd::GLOSS_CHANNEL_SELECTION),
                None,
            )?
            .map(|layer| (TextureSemantic::Gloss, layer)),
            dd::ENVIO_MASK => decode_dd_texture_layer(
                module,
                dd::TEX_ENVIO_MASK,
                dd::ENVIO_MASK_UV_SELECTION,
                dd::ENVIO_MASK_UV_TRANSFORM,
                Some(dd::ENVIO_MASK_CHANNEL_SELECTION),
                None,
            )?
            .map(|layer| (TextureSemantic::EnvironmentMask, layer)),
            dd::AO_MASK => decode_dd_texture_layer(
                module,
                dd::TEX_AO_MASK,
                dd::AO_MASK_UV_SELECTION,
                dd::AO_MASK_UV_TRANSFORM,
                Some(dd::AO_MASK_CHANNEL_SELECTION),
                None,
            )?
            .map(|layer| (TextureSemantic::AmbientOcclusion, layer)),
            dd::LIGHT_MAP => decode_dd_texture_layer(
                module,
                dd::TEX_LIGHTMAP,
                dd::LIGHTMAP_UV_SELECTION,
                dd::LIGHTMAP_UV_TRANSFORM,
                Some(dd::LIGHTMAP_CHANNEL_SELECTION),
                None,
            )?
            .map(|layer| (TextureSemantic::LightMap, layer)),
            dd::HEIGHT_MAP => decode_dd_texture_layer(
                module,
                dd::TEX_HEIGHTMAP,
                dd::HEIGHTMAP_UV_SELECTION,
                dd::HEIGHTMAP_UV_TRANSFORM,
                Some(dd::HEIGHTMAP_CHANNEL_SELECTION),
                None,
            )?
            .map(|layer| (TextureSemantic::Height, layer)),
            dd::DEPTH_BLEND => {
                depth_blend = module.scalar(dd::DEPTH_BLEND_THRESHHOLD)?;
                None
            }
            dd::ALPHA_TEST => {
                alpha_test = module.scalar(dd::ALPHA_TEST_THRESHOLD)?;
                None
            }
            dd::LIGHTING_DEFERRED | dd::LIGHTING_FORWARD | dd::COMBO_EC_SPEC_LIGHTING_DEFERRED => {
                lit = true;
                specularity = module.scalar(dd::SPECULARITY)?;
                None
            }
            dd::TWO_SIDED => {
                two_sided = true;
                None
            }
            dd::DISPLACEMENT => {
                displacement = true;
                None
            }
            dd::SPLAT_PS => {
                splat = true;
                None
            }
            other if dd::PASS_THROUGH.contains(&other) => None,
            // Rail graph or an unlisted module: not a fragment graph.
            _ => return Ok(None),
        };
        if let Some((semantic, layer)) = layer {
            if slots.iter().any(|(existing, _)| *existing == semantic) {
                return Err(ImportError::Invalid("duplicate MADD layer module"));
            }
            match semantic {
                TextureSemantic::Emissive => emissive_operation = layer.operation,
                TextureSemantic::Emissive2 => emissive2_operation = layer.operation,
                _ => {}
            }
            slots.push((semantic, layer));
        }
    }
    let layers = if displacement {
        // Screen-space distortion (DispMat). It renders into the refraction
        // buffer, never as surface colour; the renderer defers families
        // without a colour-bearing layer, so keep only non-colour layers.
        slots
            .into_iter()
            .filter(|(semantic, _)| *semantic == TextureSemantic::Normal)
            .map(|(semantic, layer)| buffer_graph_texture_slot(layer, semantic, resource_paths))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        slots
            .into_iter()
            .map(|(semantic, layer)| buffer_graph_texture_slot(layer, semantic, resource_paths))
            .collect::<Result<Vec<_>, _>>()?
    };
    if let Some(depth) = depth_blend {
        if depth < 0.0 {
            return Err(ImportError::Invalid("invalid MADD depth-blend threshold"));
        }
    }
    if let Some(threshold) = alpha_test {
        if threshold < 0.0 {
            return Err(ImportError::Invalid("invalid MADD alpha-test threshold"));
        }
    }
    let depth_blend_falloff = depth_blend.unwrap_or(0.0);
    let _ = splat; // projection geometry is identified by the M3 PROJ section
    Ok(Some(MaterialAsset {
        layers: layers.into(),
        source_family: 12,
        graph_data: graph.into(),
        blend_mode: surface.blend_mode,
        layer_operation: 0,
        emissive_operation: emissive_operation.unwrap_or(2),
        emissive2_operation: emissive2_operation.unwrap_or(2),
        // A compiled fragment chain without a lighting module has no lighting
        // code: it is an unlit (self-lit) surface.
        render_flags: if lit { 0 } else { 0x10 },
        additional_flags: u32::from(depth_blend_falloff > 0.0),
        depth_blend_falloff,
        cutout: alpha_test.unwrap_or(0.0),
        two_sided,
        use_vertex_color: false,
        use_vertex_alpha: false,
        specularity: specularity.unwrap_or(0.0),
        specular_multiplier: 1.0,
        emissive_multiplier: 1.0,
    }))
}

fn buffer_graph_texture_slot(
    layer: BufferGraphTextureLayer,
    semantic: TextureSemantic,
    resource_paths: &[Option<Arc<str>>],
) -> Result<TextureSlot, ImportError> {
    let logical_path = match layer.resource_index {
        Some(resource_index) => resource_paths
            .get(resource_index)
            .and_then(Clone::clone)
            .ok_or(ImportError::Invalid(
                "MADD graph references a missing texture resource",
            ))?,
        None => Arc::from(""),
    };
    // MADD UV source 1 is the particle atlas stream. Other values are already
    // the native LAYR/VSUVMapping source values used by the renderer.
    let uv_set = if layer.uv_source == 1 {
        6
    } else {
        layer.uv_source.min(u8::MAX as u32) as u8
    };
    Ok(TextureSlot {
        semantic,
        logical_path,
        uv_set,
        channel: layer.channel,
        alpha_factor: layer.alpha_factor,
        // Compiled MADD texture nodes use a different packed flag domain. The
        // decoded graph topology supplies source/channel/UV semantics; retail
        // particle layers here use wrapped addressing (0x0c). 0x20 clamps the
        // layer math.
        flags: if layer.resource_index.is_some() {
            0x0c | if layer.clamp { 0x20 } else { 0 }
        } else {
            // Same normalized constant-colour bit used by ordinary LAYR.
            0x400
        },
        color_multiply: layer.color_multiply,
        color_add: layer.color_add,
        uv_offset: layer.uv_offset,
        uv_angle: layer.uv_angle_degrees.to_radians(),
        uv_tiling: layer.uv_tiling,
        flipbook_rows: 0,
        flipbook_columns: 0,
        flipbook_frame: 0,
        constant_color: layer.constant_color,
        fresnel_type: 0,
        fresnel_exponent: 4.0,
        fresnel_min: 0.0,
        fresnel_max_offset: 1.0,
        fresnel_inverted_mask: Vec3::ONE,
    })
}

/// Compile a MADD v2/v3 "Rail" graph (Deathwing Molten Flame, ...) into the
/// renderer's rail program. Selection is by the record's graph hash (u32 at
/// 120) and the module/instance CRCs only; `None` keeps the older decoders.
fn import_rail_buffer_material(
    document: &M3Document,
    version: u32,
    material: &[u8],
    graph: &[u8],
    resource_paths: &[Option<Arc<str>>],
    surface: BufferMaterialSurfaceState,
) -> Option<MaterialAsset> {
    if !matches!(version, 2 | 3) {
        return None;
    }
    let index = rail_material::installed_rail_shader_index()?;
    let graph_hash = u32_at(material, 120).ok()?;
    if graph_hash == 0 {
        return None;
    }
    let instances = document.view(reference(material, 24).ok()?).ok()?;
    let instance_crcs = instances
        .bytes
        .get(..instances.meta.count as usize * 4)?
        .chunks_exact(4)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
        .collect::<Vec<_>>();
    let name = read_string(document, reference(material, 0).ok()?).ok()?;
    let compiled = rail_material::compile_rail_material(
        &index,
        &name,
        graph_hash,
        graph,
        &instance_crcs,
        resource_paths.len(),
    )
    .ok()??;
    let mut layers = Vec::with_capacity(compiled.textures.len());
    for (slot, resource) in compiled.textures.iter().enumerate() {
        let logical_path = resource_paths.get(*resource).cloned().flatten()?;
        layers.push(TextureSlot {
            semantic: rail_material::RAIL_TEXTURE_SEMANTICS[slot],
            logical_path,
            uv_set: 0,
            // RGBA: the program reads the raw sample.
            channel: 1,
            alpha_factor: 1.0,
            // Wrapped U/V, as the retail `RailTex` samplers (`mode_default`).
            flags: 0x0c,
            color_multiply: 1.0,
            color_add: 0.0,
            uv_offset: Vec2::ZERO,
            uv_angle: 0.0,
            uv_tiling: Vec2::ONE,
            flipbook_rows: 0,
            flipbook_columns: 0,
            flipbook_frame: 0,
            constant_color: Vec4::ONE,
            fresnel_type: 0,
            fresnel_exponent: 4.0,
            fresnel_min: 0.0,
            fresnel_max_offset: 1.0,
            fresnel_inverted_mask: Vec3::ONE,
        });
    }
    let depth_blend_falloff = compiled
        .depth_blend_threshold
        .unwrap_or(surface.depth_blend_falloff);
    Some(MaterialAsset {
        layers: layers.into(),
        source_family: 12,
        graph_data: compiled.graph_data(graph).into(),
        blend_mode: surface.blend_mode,
        layer_operation: 0,
        emissive_operation: 2,
        emissive2_operation: 2,
        // SurfaceBasic has no lighting code.
        render_flags: 0x10,
        additional_flags: u32::from(depth_blend_falloff > 0.0),
        depth_blend_falloff,
        // RailAlphaTest runs inside the program.
        cutout: 0.0,
        two_sided: surface.flags & 0x8 != 0,
        use_vertex_color: true,
        use_vertex_alpha: true,
        specularity: 0.0,
        specular_multiplier: 0.0,
        // SurfaceBasic EmissiveMultiplier is the record float at 108: the
        // running game's constant buffers carry 2.0 for Deathwing `Flames`
        // and 1.0 for `Fire_Stream`, exactly their serialized values.
        emissive_multiplier: f32_at(material, 108)
            .ok()
            .filter(|value| value.is_finite() && *value >= 0.0)
            .unwrap_or(1.0),
    })
}

fn import_buffer_material(
    document: &M3Document,
    materials: SectionView<'_>,
    index: usize,
) -> Result<MaterialAsset, ImportError> {
    let mut asset = import_buffer_material_body(document, materials, index)?;
    // Identity of the record for the renderer's retail-shader path
    // (dxbc_material): name, graph hash, instance CRCs, resources.
    if matches!(materials.meta.version, 2 | 3) {
        let material = materials.entry(index)?;
        let name = read_string(document, reference(material, 0)?)?;
        let instances = document.view(reference(material, 24)?)?;
        let instance_crcs = instances
            .bytes
            .get(..instances.meta.count as usize * 4)
            .unwrap_or(&[])
            .chunks_exact(4)
            .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
            .collect::<Vec<_>>();
        let resources = document.view(reference(material, 48)?)?;
        let mut resource_paths = Vec::with_capacity(resources.meta.count as usize);
        for resource_index in 0..resources.meta.count as usize {
            let resource = resources.entry(resource_index)?;
            let path = read_string(document, reference(resource, 0)?)?;
            resource_paths.push(
                (!path.is_empty())
                    .then(|| Arc::from(path.replace('\\', "/").to_ascii_lowercase())),
            );
        }
        let identity = dxbc_material::MaddIdentity {
            name,
            graph_hash: u32_at(material, 120).unwrap_or(0),
            emissive_multiplier: f32_at(material, 108)
                .ok()
                .filter(|value| value.is_finite())
                .unwrap_or(1.0),
            flags: u32_at(material, 136).unwrap_or(0),
            instance_crcs,
            resources: resource_paths,
        };
        asset.graph_data = identity.append_to(asset.graph_data.to_vec()).into();
    }
    Ok(asset)
}

fn import_buffer_material_body(
    document: &M3Document,
    materials: SectionView<'_>,
    index: usize,
) -> Result<MaterialAsset, ImportError> {
    if !matches!(materials.meta.version, 1..=3) {
        return Err(ImportError::Version(*b"MADD", materials.meta.version));
    }
    let material = materials.entry(index)?;
    let resources_offset = if materials.meta.version == 1 { 36 } else { 48 };
    let graph_offset = if materials.meta.version == 1 { 24 } else { 36 };
    let resources = document.view(reference(material, resources_offset)?)?;
    let mut resource_paths = Vec::with_capacity(resources.meta.count as usize);
    for resource_index in 0..resources.meta.count as usize {
        let resource = resources.entry(resource_index)?;
        let path = read_string(document, reference(resource, 0)?)?;
        if path.is_empty() {
            resource_paths.push(None);
        } else {
            resource_paths.push(Some(Arc::from(
                path.replace('\\', "/").to_ascii_lowercase(),
            )));
        }
    }
    let graph = document
        .view(reference(material, graph_offset)?)?
        .bytes
        .to_vec();
    // MADD v2 and v3 store the same native surface-state words after the
    // resource/graph references. Installed retail proofs include the v2
    // Deathwing Shadowflame reticle and v3 Onslaught reticle: both 160-byte
    // records place depth falloff/blend/flags at 116/124/136 respectively;
    // only reference generations and terminal padding differ. The previous
    // importer decoded the graph payload but then
    // replaced every unrecognised permutation with opaque blend mode 0.  That
    // turns retail alpha cards (targeting PROJ, lava/fire surfaces and many
    // particle materials) into black rectangles.  These offsets are the
    // serialized fields from the installed 2.55.17 assets; v1 keeps the
    // conservative default until its independent layout is proven.
    let surface = buffer_material_surface_state(materials.meta.version, material);
    let authored_blend_mode = surface.blend_mode;
    let authored_depth_blend_falloff = surface.depth_blend_falloff;
    let authored_buffer_flags = surface.flags;

    // "Rail" node graphs: the wiring comes from the retail shader cache by
    // the record's serialized graph hash and is verified against every module
    // and instance CRC (see `rail_material`).
    if let Some(material) = import_rail_buffer_material(
        document,
        materials.meta.version,
        material,
        &graph,
        &resource_paths,
        surface,
    ) {
        return Ok(material);
    }

    // Constant diffuse + two authored alpha layers. Identify the parameters
    // by their serialized name CRCs, not by resource order or hero/model name.
    let roots = buffer_graph_roots(&graph)?;
    if roots.iter().map(|(_, count)| *count).collect::<Vec<_>>() == [1, 4, 4, 1, 1, 0, 0, 0]
        && roots[..5].iter().map(|(node, _)| buffer_graph_parameter_id(&graph, *node))
            .collect::<Result<Vec<_>, _>>()? == [0x0f67cddd, 0x5db22fc8, 0x8f3746a0, 0x39622ea8, 0xf91889c5]
    {
        let node = roots[0].0;
        let sizes = buffer_graph_offset(&graph, node + 12)?;
        if u16_at(&graph, sizes)? != 4 {
            return Err(ImportError::Invalid("MADD DiffuseConstant is not packed Color"));
        }
        let payloads = buffer_graph_offset(&graph, node + 28)?;
        let color = u32_at(&graph, buffer_graph_offset(&graph, payloads)?)?.to_le_bytes();
        let constant = BufferGraphTextureLayer {
            resource_index: None,
            constant_color: Vec4::new(color[2] as f32, color[1] as f32, color[0] as f32, color[3] as f32) / 255.0,
            uv_source: 0, channel: 0, color_multiply: 1.0, color_add: 0.0,
            alpha_factor: 1.0, clamp: false, uv_offset: Vec2::ZERO, uv_angle_degrees: 0.0,
            uv_tiling: Vec2::ONE, operation: None,
        };
        let depth = decode_buffer_graph_scalar(&graph, roots[3].0)?;
        if !depth.is_finite() || depth < 0.0 {
            return Err(ImportError::Invalid("invalid MADD depth-blend threshold"));
        }
        let cutout = decode_buffer_alpha_test(&graph, roots[4].0)?
            .ok_or(ImportError::Invalid("missing MADD alpha-test threshold"))?;
        return Ok(MaterialAsset {
            layers: vec![
                buffer_graph_texture_slot(constant, TextureSemantic::Diffuse, &resource_paths)?,
                buffer_graph_texture_slot(decode_buffer_graph_texture_layer(&graph, roots[1].0, 4)?, TextureSemantic::AlphaMask, &resource_paths)?,
                buffer_graph_texture_slot(decode_buffer_graph_texture_layer(&graph, roots[2].0, 4)?, TextureSemantic::AlphaMask2, &resource_paths)?,
            ].into(),
            source_family: 12, graph_data: graph.into(), blend_mode: authored_blend_mode,
            layer_operation: 0, emissive_operation: 2, emissive2_operation: 2,
            render_flags: 0, additional_flags: u32::from(depth > 0.0),
            depth_blend_falloff: depth, cutout,
            two_sided: authored_buffer_flags & 0x8 != 0,
            use_vertex_color: false, use_vertex_alpha: false,
            specularity: 0.0, specular_multiplier: 0.0, emissive_multiplier: 0.0,
        });
    }

    if let Some(decoded) = decode_buffer_particle_material_graph(&graph)? {
        let layers = vec![
            buffer_graph_texture_slot(decoded.diffuse, TextureSemantic::Diffuse, &resource_paths)?,
            buffer_graph_texture_slot(
                decoded.alpha_mask,
                TextureSemantic::AlphaMask,
                &resource_paths,
            )?,
            buffer_graph_texture_slot(
                decoded.alpha_mask2,
                TextureSemantic::AlphaMask2,
                &resource_paths,
            )?,
            buffer_graph_texture_slot(
                decoded.emissive,
                TextureSemantic::Emissive,
                &resource_paths,
            )?,
        ];
        let depth_blend_falloff = authored_depth_blend_falloff;
        return Ok(MaterialAsset {
            layers: layers.into(),
            source_family: 12,
            graph_data: graph.into(),
            // This compiled graph topology is the native alpha-blended
            // particle-card material, not an opaque standard surface.
            // This graph has two explicit alpha branches. Some shipped MADD
            // v2 records leave the legacy surface word at zero because blend
            // selection is compiled into the graph; an opaque pipeline would
            // turn the animated card mesh into a solid shell.
            blend_mode: authored_blend_mode.max(1),
            layer_operation: 0,
            emissive_operation: decoded.emissive.operation.unwrap_or(2),
            emissive2_operation: 2,
            render_flags: 0,
            additional_flags: u32::from(depth_blend_falloff > 0.0),
            depth_blend_falloff,
            cutout: decoded.alpha_test_threshold.unwrap_or(0.0),
            two_sided: false,
            use_vertex_color: false,
            use_vertex_alpha: false,
            specularity: 0.0,
            specular_multiplier: 1.0,
            emissive_multiplier: 1.0,
        });
    }

    let authored_resources = resource_paths.iter().flatten().cloned().collect::<Vec<_>>();
    if authored_resources.len() == 3 && is_buffer_three_layer_volume_graph(&graph)? {
        let layer = |logical_path: Arc<str>, semantic, channel| TextureSlot {
            semantic,
            logical_path,
            uv_set: 0,
            channel,
            alpha_factor: 1.0,
            flags: 0x2c,
            color_multiply: 1.0,
            color_add: 0.0,
            uv_offset: Vec2::ZERO,
            uv_angle: 0.0,
            uv_tiling: Vec2::ONE,
            flipbook_rows: 0,
            flipbook_columns: 0,
            flipbook_frame: 0,
            constant_color: Vec4::ONE,
            fresnel_type: 0,
            fresnel_exponent: 4.0,
            fresnel_min: 0.0,
            fresnel_max_offset: 1.0,
            fresnel_inverted_mask: Vec3::ONE,
        };
        let layers = vec![
            // The DD compiler's GradColor output is the third resource.
            layer(
                authored_resources[2].clone(),
                TextureSemantic::Diffuse,
                0,
            ),
            // The first branch is a grayscale longitudinal mask.
            layer(
                authored_resources[0].clone(),
                TextureSemantic::AlphaMask,
                3,
            ),
            // The second branch is the soft-noise RGBA coverage mask.
            layer(
                authored_resources[1].clone(),
                TextureSemantic::AlphaMask2,
                2,
            ),
        ];
        return Ok(MaterialAsset {
            layers: layers.into(),
            source_family: 12,
            graph_data: graph.into(),
            blend_mode: authored_blend_mode.max(1),
            layer_operation: 0,
            emissive_operation: 2,
            emissive2_operation: 2,
            // Ability volume cards are authored as self-lit FX surfaces.
            render_flags: 0x10,
            additional_flags: u32::from(authored_depth_blend_falloff > 0.0),
            depth_blend_falloff: authored_depth_blend_falloff,
            cutout: 0.0,
            two_sided: authored_buffer_flags & 0x8 != 0,
            use_vertex_color: false,
            use_vertex_alpha: false,
            specularity: 0.0,
            specular_multiplier: 0.0,
            emissive_multiplier: 1.0,
        });
    }
    if authored_resources.len() == 1 {
        if let Some(decoded) = decode_buffer_intensity_card_graph(&graph)? {
            let layers = vec![TextureSlot {
                semantic: TextureSemantic::Diffuse,
                logical_path: authored_resources[0].clone(),
                uv_set: 0,
                channel: 0,
                alpha_factor: decoded.alpha_factor,
                flags: 0x0c,
                color_multiply: decoded.color_multiply,
                color_add: decoded.color_add,
                uv_offset: Vec2::ZERO,
                uv_angle: 0.0,
                uv_tiling: Vec2::ONE,
                flipbook_rows: 0,
                flipbook_columns: 0,
                flipbook_frame: 0,
                constant_color: Vec4::ONE,
                fresnel_type: 0,
                fresnel_exponent: 4.0,
                fresnel_min: 0.0,
                fresnel_max_offset: 1.0,
                fresnel_inverted_mask: Vec3::ONE,
            }];
            return Ok(MaterialAsset {
                layers: layers.into(),
                source_family: 12,
                graph_data: graph.into(),
                blend_mode: authored_blend_mode,
                layer_operation: 0,
                emissive_operation: 2,
                emissive2_operation: 2,
                render_flags: 0x10,
                additional_flags: MATERIAL_ADDITIONAL_BUFFER_PRIMARY_RGB_COVERAGE,
                depth_blend_falloff: 0.0,
                cutout: 0.01,
                two_sided: authored_buffer_flags & 0x8 != 0,
                use_vertex_color: false,
                use_vertex_alpha: false,
                specularity: 0.0,
                specular_multiplier: 0.0,
                emissive_multiplier: 0.0,
            });
        }
    }
    if authored_resources.len() == 1 && is_buffer_team_color_alpha_card_graph(&graph)? {
        let layers = vec![TextureSlot {
            semantic: TextureSemantic::Diffuse,
            logical_path: authored_resources[0].clone(),
            uv_set: 0,
            // Preserve RGBA for the dedicated MADD team-colour multiply and
            // diffuse-alpha coverage paths in the renderer.
            channel: 0,
            alpha_factor: 1.0,
            flags: 0x0c,
            color_multiply: 1.0,
            color_add: 0.0,
            uv_offset: Vec2::ZERO,
            uv_angle: 0.0,
            uv_tiling: Vec2::ONE,
            flipbook_rows: 0,
            flipbook_columns: 0,
            flipbook_frame: 0,
            constant_color: Vec4::ONE,
            fresnel_type: 0,
            fresnel_exponent: 4.0,
            fresnel_min: 0.0,
            fresnel_max_offset: 1.0,
            fresnel_inverted_mask: Vec3::ONE,
        }];
        return Ok(MaterialAsset {
            layers: layers.into(),
            source_family: 12,
            graph_data: graph.into(),
            blend_mode: authored_blend_mode,
            layer_operation: 0,
            emissive_operation: 2,
            emissive2_operation: 2,
            // UI feedback cards are authored unlit.
            render_flags: 0x10,
            // MADD does not serialize MAT_.additionalFlags. Normalize the two
            // graph semantics the common actor shader needs explicitly.
            additional_flags: 0x200 | MATERIAL_ADDITIONAL_BUFFER_TEAM_COLOR_MULTIPLY,
            depth_blend_falloff: 0.0,
            cutout: 0.01,
            two_sided: authored_buffer_flags & 0x8 != 0,
            use_vertex_color: false,
            use_vertex_alpha: false,
            specularity: 0.0,
            specular_multiplier: 0.0,
            emissive_multiplier: 0.0,
        });
    }

    // A fragment graph that fails validation (e.g. a runtime-only resource
    // index) keeps the previous resource-only fallback instead of failing the
    // whole model import.
    if let Ok(Some(material)) = decode_buffer_fragment_material(&graph, &resource_paths, surface) {
        return Ok(material);
    }

    let layers = resource_paths
        .into_iter()
        .flatten()
        .map(|logical_path| TextureSlot {
            semantic: texture_semantic_from_path(&logical_path),
            logical_path,
            uv_set: 0,
            channel: 0,
            alpha_factor: 1.0,
            flags: 0x0c,
            color_multiply: 1.0,
            color_add: 0.0,
            uv_offset: Vec2::ZERO,
            uv_angle: 0.0,
            uv_tiling: Vec2::ONE,
            flipbook_rows: 0,
            flipbook_columns: 0,
            flipbook_frame: 0,
            constant_color: Vec4::ONE,
            fresnel_type: 0,
            fresnel_exponent: 4.0,
            fresnel_min: 0.0,
            fresnel_max_offset: 1.0,
            fresnel_inverted_mask: Vec3::ONE,
        })
        .collect::<Vec<_>>();
    Ok(MaterialAsset {
        layers: layers.into(),
        source_family: 12,
        graph_data: graph.into(),
        blend_mode: authored_blend_mode,
        layer_operation: 0,
        emissive_operation: 2,
        emissive2_operation: 2,
        render_flags: 0,
        // Unknown graphs retain only surface state and resources. Do not infer
        // coverage from DDS alpha: retail MADD cards commonly store opaque
        // alpha and express coverage inside the compiled graph.
        additional_flags: u32::from(authored_depth_blend_falloff > 0.0),
        depth_blend_falloff: authored_depth_blend_falloff,
        cutout: 0.01,
        two_sided: authored_buffer_flags & 0x8 != 0,
        use_vertex_color: false,
        use_vertex_alpha: false,
        specularity: 32.0,
        specular_multiplier: 1.0,
        emissive_multiplier: 1.0,
    })
}

fn texture_semantic_from_path(path: &str) -> TextureSemantic {
    let normalized = path.replace('\\', "/").to_ascii_lowercase();
    let stem = normalized.rsplit('/').next().unwrap_or(&normalized);
    if stem.contains("_diff") || stem.contains("diffuse") || stem.contains("_decal") {
        TextureSemantic::Diffuse
    } else if stem.contains("_norm") || stem.contains("normal") {
        TextureSemantic::Normal
    } else if stem.contains("_spec") || stem.contains("specular") {
        TextureSemantic::Specular
    } else if stem.contains("_emis") || stem.contains("emissive") {
        TextureSemantic::Emissive
    } else if stem.contains("_ao") || stem.contains("occlusion") {
        TextureSemantic::AmbientOcclusion
    } else {
        TextureSemantic::Resource
    }
}

fn empty_material(source_family: u8) -> MaterialAsset {
    MaterialAsset {
        layers: Arc::from([]),
        source_family,
        graph_data: Arc::from([]),
        blend_mode: 0,
        layer_operation: 0,
        emissive_operation: 2,
        emissive2_operation: 2,
        render_flags: 0,
        additional_flags: 0,
        depth_blend_falloff: 0.0,
        cutout: 0.0,
        two_sided: false,
        use_vertex_color: false,
        use_vertex_alpha: false,
        specularity: 0.0,
        specular_multiplier: 1.0,
        emissive_multiplier: 0.0,
    }
}

fn read_string(document: &M3Document, reference: SectionReference) -> Result<String, ImportError> {
    if reference.entries == 0 {
        return Ok(String::new());
    }
    let bytes = document.view(reference)?.bytes;
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
}

fn read_u16_array(view: SectionView<'_>) -> Result<Vec<u16>, ImportError> {
    if view.meta.tag != *b"U16_" {
        return Err(ImportError::Tag {
            expected: *b"U16_",
            actual: view.meta.tag,
        });
    }
    view.bytes
        .get(..view.meta.count as usize * 2)
        .ok_or(ImportError::Truncated)?
        .chunks_exact(2)
        .map(|bytes| Ok(u16::from_le_bytes(bytes.try_into().unwrap())))
        .collect()
}
fn read_u16_words(view: SectionView<'_>) -> Result<Vec<u16>, ImportError> {
    let byte_count = match &view.meta.tag {
        b"U16_" => view.meta.count as usize * 2,
        b"U32_" => view.meta.count as usize * 4,
        _ => {
            return Err(ImportError::Tag {
                expected: *b"U32_",
                actual: view.meta.tag,
            });
        }
    };
    view.bytes
        .get(..byte_count)
        .ok_or(ImportError::Truncated)?
        .chunks_exact(2)
        .map(|bytes| Ok(u16::from_le_bytes(bytes.try_into().unwrap())))
        .collect()
}
fn read_u32_array(view: SectionView<'_>) -> Result<Vec<u32>, ImportError> {
    // Animation hashes and STC indices may use either signed or unsigned
    // section tags; the runtime compares their unchanged 32-bit bit pattern.
    if !matches!(&view.meta.tag, b"U32_" | b"I32_") {
        return Err(ImportError::Tag {
            expected: *b"U32_",
            actual: view.meta.tag,
        });
    }
    view.bytes
        .get(..view.meta.count as usize * 4)
        .ok_or(ImportError::Truncated)?
        .chunks_exact(4)
        .map(|bytes| Ok(u32::from_le_bytes(bytes.try_into().unwrap())))
        .collect()
}
fn reference(bytes: &[u8], offset: usize) -> Result<SectionReference, ImportError> {
    Ok(SectionReference {
        entries: u32_at(bytes, offset)?,
        index: SectionIndex(u32_at(bytes, offset + 4)?),
        flags: u32_at(bytes, offset + 8)?,
    })
}
fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, ImportError> {
    Ok(u16::from_le_bytes(
        bytes
            .get(offset..offset + 2)
            .ok_or(ImportError::Truncated)?
            .try_into()
            .unwrap(),
    ))
}
fn i16_at(bytes: &[u8], offset: usize) -> Result<i16, ImportError> {
    Ok(i16::from_le_bytes(
        bytes
            .get(offset..offset + 2)
            .ok_or(ImportError::Truncated)?
            .try_into()
            .unwrap(),
    ))
}
fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, ImportError> {
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or(ImportError::Truncated)?
            .try_into()
            .unwrap(),
    ))
}
fn u64_at(bytes: &[u8], offset: usize) -> Result<u64, ImportError> {
    Ok(u64::from_le_bytes(
        bytes
            .get(offset..offset + 8)
            .ok_or(ImportError::Truncated)?
            .try_into()
            .unwrap(),
    ))
}
fn f32_at(bytes: &[u8], offset: usize) -> Result<f32, ImportError> {
    Ok(f32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or(ImportError::Truncated)?
            .try_into()
            .unwrap(),
    ))
}
fn fixed8(value: u8) -> f32 {
    value as f32 / 255.0 * 2.0 - 1.0
}
fn read_f32x16(bytes: &[u8]) -> Result<[f32; 16], ImportError> {
    let mut result = [0.0; 16];
    for (index, value) in result.iter_mut().enumerate() {
        *value = f32_at(bytes, index * 4)?;
    }
    Ok(result)
}

#[derive(Debug, Error)]
pub enum ImportError {
    #[error(transparent)]
    Format(#[from] FormatError),
    #[error("неподдерживаемый vertex flags 0x{0:08x}")]
    VertexFlags(u32),
    #[error("неподдерживаемая версия {0:?} v{1}")]
    Version([u8; 4], u32),
    #[error("ожидалась секция {expected:?}, получена {actual:?}")]
    Tag { expected: [u8; 4], actual: [u8; 4] },
    #[error("повреждённый M3: {0}")]
    Invalid(&'static str),
    #[error("M3 обрезан")]
    Truncated,
    #[error("переполнение индекса M3")]
    Overflow,
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::madd_parameters::ChannelSelection;
    use hots_formats::stormmap::parse_catalog;
    use hots_game_data::Blob;

    #[test]
    fn canonical_invisible_model_is_nonvisual_but_named_variants_are_not() {
        let instance = |model_id: &'static str| ResolvedMapActor {
            instance: MapActorInstance {
                source_id: 1,
                kind: MapActorKind::Doodad,
                actor_id: Arc::from("SignalHost"),
                transform: Mat4::IDENTITY,
                runtime_root_transform: None,
                tint_color: [1.0; 4],
                variation: 0,
                team_color: 0,
                owner: 0,
            },
            actor_id: Arc::from("SignalHost"),
            model_id: Arc::from(model_id),
            virtual_model_path: Arc::from("Assets/Units/Test/InvisibleUnit/InvisibleUnit.m3"),
            host_actor_id: None,
            host_model_id: None,
        };

        assert!(instance("Invisible").is_authored_nonvisual());
        assert!(instance("invisible").is_authored_nonvisual());
        assert!(!instance("InvisibleWithTextureSlots").is_authored_nonvisual());
    }

    fn synthetic_buffer_graph(kinds: &[u32]) -> Vec<u8> {
        let table = 24usize;
        let nodes = table + kinds.len() * 8;
        let mut graph = vec![0u8; nodes + kinds.len() * 4];
        graph[0..4].copy_from_slice(&(kinds.len() as u32).to_le_bytes());
        graph[12..20].copy_from_slice(&(table as u64).to_le_bytes());
        for (index, kind) in kinds.iter().copied().enumerate() {
            let node = nodes + index * 4;
            let table_entry = table + index * 8;
            graph[table_entry..table_entry + 8].copy_from_slice(&(node as u64).to_le_bytes());
            graph[node..node + 4].copy_from_slice(&kind.to_le_bytes());
        }
        graph
    }

    fn synthetic_buffer_intensity_graph(parameter_kind: u32) -> Vec<u8> {
        let kinds: [u32; 15] = [0, 0, 7, 2, 1, 1, 8, 6, 5, 3, 3, 0, 0, 0, 0];
        let table = 24usize;
        let nodes = table + kinds.len() * 8;
        let node_stride = 36usize;
        let payload = nodes + kinds.len() * node_stride;
        let parameters = payload + 8;
        let mut graph = vec![0u8; parameters + 16];
        graph[0..4].copy_from_slice(&(kinds.len() as u32).to_le_bytes());
        graph[12..20].copy_from_slice(&(table as u64).to_le_bytes());
        for (index, kind) in kinds.iter().copied().enumerate() {
            let node = nodes + index * node_stride;
            let table_entry = table + index * 8;
            graph[table_entry..table_entry + 8].copy_from_slice(&(node as u64).to_le_bytes());
            graph[node..node + 4].copy_from_slice(&kind.to_le_bytes());
        }
        let intensity_node = nodes + 8 * node_stride;
        graph[intensity_node + 28..intensity_node + 36]
            .copy_from_slice(&(payload as u64).to_le_bytes());
        graph[payload..payload + 8].copy_from_slice(&(parameters as u64).to_le_bytes());
        graph[parameters..parameters + 4].copy_from_slice(&parameter_kind.to_le_bytes());
        graph[parameters + 4..parameters + 8].copy_from_slice(&1.0_f32.to_le_bytes());
        graph[parameters + 8..parameters + 12].copy_from_slice(&(4.0_f32 / 3.0).to_le_bytes());
        graph[parameters + 12..parameters + 16].copy_from_slice(&(-2.0_f32 / 15.0).to_le_bytes());
        graph
    }

    #[test]
    fn buffer_team_color_card_uses_authored_non_empty_topology() {
        let low = synthetic_buffer_graph(&[7, 2, 2, 8, 3, 3, 0, 0, 0]);
        let high = synthetic_buffer_graph(&[0, 0, 7, 2, 2, 8, 3, 3, 0, 0, 0, 0]);
        let unrelated = synthetic_buffer_graph(&[4, 4, 4, 5, 0, 0, 0]);

        assert!(is_buffer_team_color_alpha_card_graph(&low).unwrap());
        assert!(is_buffer_team_color_alpha_card_graph(&high).unwrap());
        assert!(!is_buffer_team_color_alpha_card_graph(&unrelated).unwrap());
    }

    #[test]
    fn buffer_layer_inversion_matches_registered_callback_coefficients() {
        let mut payload = channel_selection(0, 2.0, -0.5, 1.0, [0, 0]);
        let selection = ChannelSelection::decode(&payload).unwrap();
        assert_eq!(selection.color_scale(), (2.0, -0.5));
        payload[16] = 1;
        let (multiply, add) = ChannelSelection::decode(&payload).unwrap().color_scale();
        assert_eq!((multiply, add), (-2.0, 1.5));
        for sample in [0.0, 0.25, 0.5, 1.0] {
            assert_eq!(sample * multiply + add, (1.0 - sample) * 2.0 - 0.5);
        }
        assert!(ChannelSelection::decode(&payload[..16]).is_err());
    }

    fn channel_selection(channel: u32, multiply: f32, add: f32, alpha: f32, flags: [u8; 2]) -> [u8; 20] {
        let mut payload = [0; 20];
        payload[..4].copy_from_slice(&channel.to_le_bytes());
        payload[4..8].copy_from_slice(&multiply.to_le_bytes());
        payload[8..12].copy_from_slice(&add.to_le_bytes());
        payload[12..16].copy_from_slice(&alpha.to_le_bytes());
        payload[16..18].copy_from_slice(&flags);
        payload
    }

    #[test]
    fn channel_selection_constant_matches_the_running_game() {
        let constant = |payload: [u8; 20]| ChannelSelection::decode(&payload).unwrap().shader_constant();
        // Constants of Storm_FX_Deathwing_Dark20_ShadowFlame in captured frames.
        assert_eq!(constant(channel_selection(1, 1.0, 0.0, 1.0, [0, 1])), [2.0, 1.0, 0.0, -2.0]);
        assert_eq!(constant(channel_selection(3, 2.0, 0.1, 1.0, [0, 1])), [4.0, 2.0, 0.1, -2.0]);
        // Both branches of 0x12944f0 without a capture: no clamp, inversion.
        assert_eq!(constant(channel_selection(2, 1.0, 0.0, 0.5, [0, 0])), [3.0, 1.0, 0.0, 1.5]);
        assert_eq!(constant(channel_selection(5, 2.0, 0.5, 1.0, [1, 0])), [6.0, -2.0, 2.5, 2.0]);
    }

    #[test]
    fn channel_selection_becomes_the_layr_channel() {
        let channel = |stored| {
            ChannelSelection::decode(&channel_selection(stored, 1.0, 0.0, 1.0, [0, 0]))
                .unwrap()
                .layer_channel()
        };
        // RGBA, RGB, R, G, B, A.
        assert_eq!([0, 1, 2, 3, 4, 5].map(|stored| channel(stored).unwrap()), [1, 0, 3, 4, 5, 2]);
        assert!(channel(6).is_err());
    }

    #[test]
    fn buffer_texture_flags_do_not_turn_bitmaps_into_colors() {
        for flags in [0u32, 1, 2, 3, 8, 9, 10, 11] {
            let mut payload = [0u8; 8];
            payload[..4].copy_from_slice(&7u32.to_le_bytes());
            payload[4..].copy_from_slice(&flags.to_le_bytes());
            assert_eq!(decode_buffer_texture_resource(&payload).unwrap(), 7);
        }
        assert!(decode_buffer_texture_resource(&[0; 7]).is_err());
        let mut payload = [0u8; 8];
        payload[4..].copy_from_slice(&4u32.to_le_bytes());
        assert!(decode_buffer_texture_resource(&payload).is_err());
        payload[4..].copy_from_slice(&2u32.to_le_bytes());
        payload[..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_buffer_texture_resource(&payload).is_err());
    }

    #[test]
    fn dd_names_hash_to_the_serialized_retail_crcs() {
        // Values serialized in installed Base98785 MADD graphs.
        assert_eq!(dd_crc32("AlphaTestThreshold"), 0xf91889c5);
        assert_eq!(dd_crc32("DepthBlendThreshhold"), 0x39622ea8);
        assert_eq!(dd_crc32("TexAlpha"), 0x5db22fc8);
        assert_eq!(dd_crc32("AlphaMask"), 0xfa2006ed);
        assert_eq!(dd_crc32("MaterialFinalize"), 0x0e41d0f2);
        assert!(!dd::is_fragment_module(dd_crc32("RailTex")));
    }

    /// Build a fragment graph: header, module table, root table, then roots
    /// with (name, value) parameters.
    fn dd_test_graph(roots: &[(u32, Vec<(u32, Vec<u8>)>)]) -> Vec<u8> {
        let mut graph = vec![0u8; 20];
        graph[0..4].copy_from_slice(&(roots.len() as u32).to_le_bytes());
        let modules = graph.len();
        graph[4..12].copy_from_slice(&(modules as u64).to_le_bytes());
        for (module, _) in roots {
            graph.extend_from_slice(&module.to_le_bytes());
        }
        let table = graph.len();
        graph[12..20].copy_from_slice(&(table as u64).to_le_bytes());
        graph.resize(table + roots.len() * 8, 0);
        for (index, (_, params)) in roots.iter().enumerate() {
            let node = graph.len();
            graph[table + index * 8..table + index * 8 + 8].copy_from_slice(&(node as u64).to_le_bytes());
            let count = params.len();
            graph.resize(node + 36, 0);
            graph[node..node + 4].copy_from_slice(&(count as u32).to_le_bytes());
            let names = graph.len();
            for (name, _) in params {
                graph.extend_from_slice(&name.to_le_bytes());
            }
            let sizes = graph.len();
            for (_, value) in params {
                graph.extend_from_slice(&(value.len() as u16).to_le_bytes());
            }
            let types = graph.len();
            graph.extend(std::iter::repeat(1u8).take(count));
            let values = graph.len();
            graph.resize(values + count * 8, 0);
            for (slot, (_, value)) in params.iter().enumerate() {
                let start = graph.len();
                graph.extend_from_slice(value);
                graph[values + slot * 8..values + slot * 8 + 8].copy_from_slice(&(start as u64).to_le_bytes());
            }
            for (offset, pointer) in [(4, names), (12, sizes), (20, types), (28, values)] {
                graph[node + offset..node + offset + 8].copy_from_slice(&(pointer as u64).to_le_bytes());
            }
        }
        graph
    }

    #[test]
    fn dd_fragment_graph_maps_modules_to_layers_by_crc() {
        let mut channel = Vec::new();
        for value in [3u32.to_le_bytes(), 2.0f32.to_le_bytes(), 0.5f32.to_le_bytes(), 1.0f32.to_le_bytes()] {
            channel.extend_from_slice(&value);
        }
        channel.extend_from_slice(&[0, 1, 0, 0]);
        let mut uv = Vec::new();
        for value in [0.25f32, 0.0, 2.0, 1.0, 0.0, 0.0, 90.0, 0.0] {
            uv.extend_from_slice(&value.to_le_bytes());
        }
        let texture = |index: u32| [index.to_le_bytes(), 3u32.to_le_bytes()].concat();
        let graph = dd_test_graph(&[
            (dd_crc32("DiffuseConstantTeam"), vec![(dd_crc32("DiffuseConstant"), vec![0x10, 0x20, 0x30, 0xff])]),
            (
                dd_crc32("AlphaMask"),
                vec![
                    (dd_crc32("TexAlpha"), texture(1)),
                    (dd_crc32("AlphaUVSelection"), 0u32.to_le_bytes().to_vec()),
                    (dd_crc32("AlphaUVTransform"), uv.clone()),
                    (dd_crc32("AlphaChannelSelection"), channel.clone()),
                ],
            ),
            (
                dd_crc32("EmissiveFast"),
                vec![
                    (dd_crc32("TexEmissive"), texture(0)),
                    (dd_crc32("EmissiveControl"), 7u32.to_le_bytes().to_vec()),
                ],
            ),
            (dd_crc32("DepthBlend"), vec![(dd_crc32("DepthBlendThreshhold"), 0.4f32.to_le_bytes().to_vec())]),
            (dd_crc32("AlphaTest"), vec![(dd_crc32("AlphaTestThreshold"), 0.1f32.to_le_bytes().to_vec())]),
            (dd_crc32("MaterialFinalize"), vec![]),
            (dd_crc32("Fog"), vec![]),
            (dd_crc32("FOW"), vec![]),
        ]);
        let paths = vec![Some(Arc::from("a.dds")), Some(Arc::from("b.dds"))];
        let surface = BufferMaterialSurfaceState { blend_mode: 3, depth_blend_falloff: 0.0, flags: 0 };
        let material = decode_buffer_fragment_material(&graph, &paths, surface).unwrap().unwrap();
        let semantics = material.layers.iter().map(|layer| layer.semantic).collect::<Vec<_>>();
        assert_eq!(semantics, [TextureSemantic::Diffuse, TextureSemantic::AlphaMask, TextureSemantic::Emissive]);
        assert_eq!(material.layers[0].constant_color, Vec4::new(0x30 as f32, 0x20 as f32, 0x10 as f32, 255.0) / 255.0);
        let alpha = &material.layers[1];
        assert_eq!(&*alpha.logical_path, "b.dds");
        assert_eq!((alpha.channel, alpha.color_multiply, alpha.color_add), (4, 2.0, 0.5));
        assert_eq!(alpha.flags, 0x2c, "the clamp flag is set");
        assert_eq!((alpha.uv_offset, alpha.uv_tiling), (Vec2::new(0.25, 0.0), Vec2::new(2.0, 1.0)));
        assert!((alpha.uv_angle - 90f32.to_radians()).abs() < 1e-6);
        assert_eq!(material.emissive_operation, 7);
        assert_eq!((material.blend_mode, material.cutout, material.depth_blend_falloff), (3, 0.1, 0.4));
        assert_eq!(material.render_flags, 0x10, "no lighting module: unlit");

        // A Rail module anywhere makes it a node graph: not translated.
        let rail = dd_test_graph(&[(dd_crc32("RailTex"), vec![(0xdead_beef, vec![1, 2, 3])])]);
        assert!(decode_buffer_fragment_material(&rail, &paths, surface).unwrap().is_none());
    }

    #[test]
    fn buffer_alpha_test_is_identified_by_name_not_scalar_position() {
        let mut graph = vec![0u8; 84];
        graph[0..4].copy_from_slice(&1u32.to_le_bytes());
        graph[4..12].copy_from_slice(&40u64.to_le_bytes());
        graph[12..20].copy_from_slice(&48u64.to_le_bytes());
        graph[48..50].copy_from_slice(&4u16.to_le_bytes());
        graph[28..36].copy_from_slice(&64u64.to_le_bytes());
        graph[40..44].copy_from_slice(&0xf91889c5u32.to_le_bytes());
        graph[64..72].copy_from_slice(&80u64.to_le_bytes());
        graph[80..84].copy_from_slice(&0.25f32.to_le_bytes());
        assert_eq!(decode_buffer_alpha_test(&graph, 0).unwrap(), Some(0.25));
        graph[48..50].copy_from_slice(&2u16.to_le_bytes());
        assert!(decode_buffer_alpha_test(&graph, 0).is_err());
        graph[48..50].copy_from_slice(&4u16.to_le_bytes());
        // CRC32("DepthBlendThreshhold"): same kind/layout, different meaning.
        graph[40..44].copy_from_slice(&0x39622ea8u32.to_le_bytes());
        assert_eq!(decode_buffer_alpha_test(&graph, 0).unwrap(), None);
        graph[40..44].copy_from_slice(&0xf91889c5u32.to_le_bytes());
        graph[80..84].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(decode_buffer_alpha_test(&graph, 0).is_err());
    }

    #[test]
    fn buffer_named_parameters_follow_names_and_declared_slices() {
        let mut graph = vec![0u8; 104];
        graph[0..4].copy_from_slice(&2u32.to_le_bytes());
        graph[4..12].copy_from_slice(&40u64.to_le_bytes());
        graph[12..20].copy_from_slice(&48u64.to_le_bytes());
        graph[28..36].copy_from_slice(&64u64.to_le_bytes());
        graph[40..44].copy_from_slice(&0x39622ea8u32.to_le_bytes());
        graph[44..48].copy_from_slice(&0xf91889c5u32.to_le_bytes());
        graph[48..50].copy_from_slice(&4u16.to_le_bytes());
        graph[50..52].copy_from_slice(&4u16.to_le_bytes());
        graph[64..72].copy_from_slice(&96u64.to_le_bytes());
        graph[72..80].copy_from_slice(&100u64.to_le_bytes());
        graph[96..100].copy_from_slice(&0.1f32.to_le_bytes());
        graph[100..104].copy_from_slice(&0.25f32.to_le_bytes());
        assert_eq!(decode_buffer_alpha_test(&graph, 0).unwrap(), Some(0.25));
        assert_eq!(buffer_graph_named_parameter(&graph, 0, 42).unwrap(), None);
        // The payload physically exists, but its declared length runs past EOF.
        graph[50..52].copy_from_slice(&8u16.to_le_bytes());
        assert!(decode_buffer_alpha_test(&graph, 0).is_err());
        graph[50..52].copy_from_slice(&4u16.to_le_bytes());
        // Duplicate names are ambiguous, not an invitation to take the first.
        graph[40..44].copy_from_slice(&0xf91889c5u32.to_le_bytes());
        assert!(decode_buffer_alpha_test(&graph, 0).is_err());
    }

    #[test]
    fn buffer_intensity_card_requires_complete_topology_and_parameter_kind() {
        let graph = synthetic_buffer_intensity_graph(8);
        assert_eq!(
            decode_buffer_intensity_card_graph(&graph).unwrap(),
            Some(BufferIntensityCardGraph {
                alpha_factor: 1.0,
                color_multiply: 4.0 / 3.0,
                color_add: -2.0 / 15.0,
            })
        );

        let wrong_parameter_kind = synthetic_buffer_intensity_graph(7);
        assert_eq!(
            decode_buffer_intensity_card_graph(&wrong_parameter_kind).unwrap(),
            None
        );
    }

    #[test]
    fn buffer_material_v2_and_v3_preserve_authored_surface_state() {
        let mut entry = vec![0_u8; 160];
        entry[116..120].copy_from_slice(&1.75_f32.to_le_bytes());
        entry[124..128].copy_from_slice(&7_u32.to_le_bytes());
        entry[136..140].copy_from_slice(&0x0040_000c_u32.to_le_bytes());

        assert_eq!(
            buffer_material_surface_state(3, &entry),
            BufferMaterialSurfaceState {
                blend_mode: 7,
                depth_blend_falloff: 1.75,
                flags: 0x0040_000c,
            }
        );
        assert_eq!(
            buffer_material_surface_state(2, &entry),
            BufferMaterialSurfaceState {
                blend_mode: 7,
                depth_blend_falloff: 1.75,
                flags: 0x0040_000c,
            }
        );
        assert_eq!(
            buffer_material_surface_state(1, &entry),
            BufferMaterialSurfaceState {
                blend_mode: 0,
                depth_blend_falloff: 0.0,
                flags: 0,
            }
        );
    }

    #[test]
    fn actor_guide_region_preserves_retail_quad_and_polygon_coordinates() {
        let actors = parse_catalog(&Blob::from_vec(
            br###"<Catalog>
                <CActorQuad default="1" id="StormGuideVisualQuadDown">
                    <Quad value="-0.5,-1,0.5,0"/>
                    <Width value="0.5"/>
                    <Height value="6"/>
                    <LaunchActor value="Launch"/><LaunchHeight value="2"/>
                    <CenterActor value="Center"/><CenterHeight value="2"/>
                    <ImpactActor value="Impact"/><ImpactHeight value="2"/>
                </CActorQuad>
                <CActorQuad id="StormBowGuide" parent="StormGuideVisualQuadDown"/>
                <CActorRegionPolygon id="OnslaughtGuideRegion">
                    <VertexArray X="-2.125" Y="0"/>
                    <VertexArray X="-2.125" Y="-6.97"/>
                    <VertexArray Y="-9.066"/>
                    <VertexArray X="2.125" Y="-6.97"/>
                    <VertexArray X="2.125" Y="0"/>
                    <IndexArray Y="1" Z="4"/>
                    <IndexArray X="4" Y="1" Z="3"/>
                    <IndexArray X="1" Y="2" Z="3"/>
                </CActorRegionPolygon>
                <CActorTriangle id="DiscordStrikeGuidePart">
                    <Height value="2"/>
                    <Angle value="90"/>
                </CActorTriangle>
                <CActorSiteOpLocalOffset id="SOpMoveForwardByDot15">
                    <LocalOffset Y="-0.15"/>
                </CActorSiteOpLocalOffset>
                <CActorRegionPolygon id="AlarakDiscordStrikeGuideRegion">
                    <HostSiteOps Ops="SOpMoveForwardByDot15"/>
                    <VertexArray X="1" Y="-0.5"/>
                    <VertexArray X="2.75" Y="-0.875"/>
                    <VertexArray X="1" Y="-1.25"/>
                    <VertexArray Y="-6.5"/>
                    <VertexArray X="-1" Y="-1.25"/>
                    <VertexArray X="-2.75" Y="-0.875"/>
                    <VertexArray X="-1" Y="-0.5"/>
                    <IndexArray Y="2" Z="1"/>
                    <IndexArray Y="3" Z="2"/>
                    <IndexArray Y="4" Z="3"/>
                    <IndexArray Y="5" Z="4"/>
                    <IndexArray Y="6" Z="5"/>
                </CActorRegionPolygon>
                <CActorTriangle id="AlarakDiscordStrikePolygonGuide">
                    <On Terms="ActorCreation" Send="Create AlarakDiscordStrikeGuideRegion"/>
                    <Height value="6.25"/>
                    <Angle value="20"/>
                </CActorTriangle>
            </Catalog>"###
                .to_vec(),
        ))
        .unwrap();
        let mut resolver = CatalogResolver::default();
        resolver.push(&actors);

        let quad = resolver
            .gameplay_actor_guide_region_definition("StormBowGuide")
            .unwrap();
        assert_eq!(
            quad.shape,
            GameplayActorGuideRegionShape::Quad {
                quad: [-0.5, -1.0, 0.5, 0.0],
                width: 0.5,
                height: 6.0,
            }
        );
        let polygon = resolver
            .gameplay_actor_guide_region_definition("OnslaughtGuideRegion")
            .unwrap();
        let GameplayActorGuideRegionShape::Polygon {
            vertices,
            triangles,
        } = polygon.shape
        else {
            panic!("expected authored polygon");
        };
        assert_eq!(vertices.len(), 5);
        assert_eq!(vertices[2], [0.0, -9.066]);
        assert_eq!(triangles.as_ref(), [[0, 1, 4], [4, 1, 3], [1, 2, 3]]);

        let triangle = resolver
            .gameplay_actor_guide_region_definition("DiscordStrikeGuidePart")
            .unwrap();
        let dimensions = resolver
            .gameplay_actor_triangle_definition("DiscordStrikeGuidePart")
            .unwrap();
        assert_eq!(dimensions.height, 2.0);
        assert!((dimensions.half_width - 2.0).abs() < 0.0001);
        let GameplayActorGuideRegionShape::Polygon {
            vertices,
            triangles,
        } = triangle.shape
        else {
            panic!("expected authored triangle");
        };
        assert_eq!(vertices.len(), 3);
        assert!((vertices[0][0] + 2.0).abs() < 0.0001);
        assert_eq!(vertices[0][1], 0.0);
        assert_eq!(vertices[1], [0.0, -2.0]);
        assert!((vertices[2][0] - 2.0).abs() < 0.0001);
        assert_eq!(vertices[2][1], 0.0);
        assert_eq!(triangles.as_ref(), [[0, 1, 2]]);

        let alarak = resolver
            .gameplay_actor_guide_region_definition("AlarakDiscordStrikePolygonGuide")
            .unwrap();
        assert_eq!(alarak.actor_id.as_ref(), "AlarakDiscordStrikeGuideRegion");
        let GameplayActorGuideRegionShape::Polygon {
            vertices,
            triangles,
        } = alarak.shape
        else {
            panic!("expected Alarak's authored polygon");
        };
        assert_eq!(vertices.len(), 7);
        assert_eq!(vertices[3], [0.0, -6.65]);
        assert_eq!(
            triangles.as_ref(),
            [[0, 2, 1], [0, 3, 2], [0, 4, 3], [0, 5, 4], [0, 6, 5]]
        );
        let region_site_ops = resolver
            .gameplay_actor_guide_region_site_ops_definition("AlarakDiscordStrikePolygonGuide")
            .unwrap();
        assert_eq!(region_site_ops.applied_operators, 1);
        let region_origin = region_site_ops.local_transform.transform_point3(Vec3::ZERO);
        assert!((region_origin.z - 0.15).abs() < 0.0001);
    }

    #[test]
    fn derived_doodad_alias_uses_nearest_parent_model() {
        let actors = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CActorDoodad id="VisualCurtain"/>
                <CActorDoodad id="CurtainNoVisionBlocking" parent="VisualCurtain">
                    <Footprint value=""/>
                </CActorDoodad>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let models = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CModel id="VisualCurtain" parent="Doodad"/>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut resolver = CatalogResolver::default();
        resolver.push(&actors);
        resolver.push(&models);

        let resolved = resolver
            .resolve(&MapActorInstance {
                source_id: 1,
                kind: MapActorKind::Doodad,
                actor_id: Arc::from("CurtainNoVisionBlocking"),
                transform: Mat4::IDENTITY,
                runtime_root_transform: None,
                tint_color: [1.0; 4],
                variation: 0,
                team_color: 0,
                owner: 0,
            })
            .unwrap();

        assert_eq!(resolved.actor_id.as_ref(), "CurtainNoVisionBlocking");
        assert_eq!(resolved.model_id.as_ref(), "VisualCurtain");
        assert_eq!(
            resolved.virtual_model_path.as_ref(),
            "Assets\\Doodads\\VisualCurtain\\VisualCurtain.m3"
        );
    }

    #[test]
    fn derived_doodad_alias_exposes_implicit_parent_asset_candidate() {
        let actors = parse_catalog(&Blob::from_vec(
            br###"<Catalog>
                <CActorDoodad default="1" id="Doodad">
                    <Model value="##id##"/>
                </CActorDoodad>
                <CActorDoodad id="VisualCurtain" parent="Doodad"/>
                <CActorDoodad id="CurtainNoVisionBlocking" parent="VisualCurtain">
                    <Footprint value=""/>
                </CActorDoodad>
            </Catalog>"###
                .to_vec(),
        ))
        .unwrap();
        let mut resolver = CatalogResolver::default();
        resolver.push(&actors);

        let candidates = resolver.inherited_actor_visual_candidates("CurtainNoVisionBlocking", 0);
        assert_eq!(candidates[0].0.as_ref(), "VisualCurtain");
        assert_eq!(
            candidates[0].1.as_ref(),
            "Assets\\Doodads\\VisualCurtain\\VisualCurtain.m3"
        );
    }

    #[test]
    fn player_owned_actor_uses_aspect_and_asset_preinit_model_links() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CActorUnit id="Moonwell">
                    <ModelAspectSets>
                        <Aspects ModelOwnerHasPlayerId="11" Model="HeavenWell"/>
                        <Aspects ModelOwnerHasPlayerId="12" Model="HellWell"/>
                    </ModelAspectSets>
                    <Model value="HellWell"/>
                </CActorUnit>
                <CActorUnit id="Fort">
                    <On Terms="AssetPreInit; PlayerId 11 11" Send="ModelLinkCustomize HeavenFort"/>
                    <On Terms="AssetPreInit; PlayerId 12 12" Send="ModelLinkCustomize HellFort"/>
                    <Model value="HellFort"/>
                </CActorUnit>
                <CModel id="HeavenWell"><Model value="Assets\\HeavenWell.m3"/></CModel>
                <CModel id="HellWell"><Model value="Assets\\HellWell.m3"/></CModel>
                <CModel id="HeavenFort"><Model value="Assets\\HeavenFort.m3"/></CModel>
                <CModel id="HellFort"><Model value="Assets\\HellFort.m3"/></CModel>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut resolver = CatalogResolver::default();
        resolver.push(&records);
        let instance = |actor_id: &'static str, owner| MapActorInstance {
            source_id: 1,
            kind: MapActorKind::Unit,
            actor_id: Arc::from(actor_id),
            transform: Mat4::IDENTITY,
            runtime_root_transform: None,
            tint_color: [1.0; 4],
            variation: 0,
            team_color: owner,
            owner,
        };

        assert_eq!(
            resolver
                .resolve(&instance("Moonwell", 11))
                .unwrap()
                .model_id
                .as_ref(),
            "HeavenWell"
        );
        assert_eq!(
            resolver
                .resolve(&instance("Moonwell", 12))
                .unwrap()
                .model_id
                .as_ref(),
            "HellWell"
        );
        assert_eq!(
            resolver
                .resolve(&instance("Fort", 11))
                .unwrap()
                .model_id
                .as_ref(),
            "HeavenFort"
        );
        assert_eq!(
            resolver
                .resolve(&instance("Fort", 12))
                .unwrap()
                .model_id
                .as_ref(),
            "HellFort"
        );
    }

    #[test]
    fn water_uses_native_class_default_and_specific_state() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CWater default="1">
                    <TextureKey value="Assets/Textures/DefaultWater.dds"/>
                    <TilingFreq value="0.125,0.25,0.5,1.0"/>
                    <ScrollVectors value="0.03,0.04,-0.03,-0.04"/>
                </CWater>
                <CWater id="River">
                    <State index="0">
                        <Height value="7.1"/>
                        <Color value="0.01,0.13,0.09,0.5"/>
                    </State>
                    <ReflectionCubeMap value="Assets/Textures/Reflection_BelShir.dds"/>
                </CWater>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut resolver = CatalogResolver::default();
        resolver.push(&records);

        assert_eq!(resolver.water_height("River"), Some(7.1));
        let style = resolver.water_render_parameters("River");
        assert_eq!(style.tiling_freq, [0.125, 0.25, 0.5, 1.0]);
        assert_eq!(style.scroll_vectors, [0.03, 0.04, -0.03, -0.04]);
        assert_eq!(
            style.texture_key.as_ref(),
            "Assets/Textures/DefaultWater.dds"
        );
        assert_eq!(
            style.reflection_cube_map.as_ref(),
            "Assets/Textures/Reflection_BelShir.dds"
        );
    }

    #[test]
    fn unit_spatial_fields_resolve_catalog_constants_and_prefix_expressions() {
        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <const id="$HeroBaseMovementSpeed" value="4.8398"/>
                <const id="$HeroRadius" value="0.8125"/>
                <const id="$HeroSeparation" value="*($HeroRadius 0.75)"
                       evaluateAsExpression="1"/>
                <CUnit id="StormBasicHeroicUnit">
                    <Speed value="$HeroBaseMovementSpeed"/>
                    <Acceleration value="1000"/>
                    <TurningRate value="720"/>
                    <StationaryTurningRate value="1080"/>
                    <Sight value="12"/>
                    <PushPriority value="2000"/>
                    <PlaneArray index="Ground" value="1"/>
                    <Collide index="Ground" value="1"/>
                </CUnit>
                <CUnit id="HeroTest" parent="StormBasicHeroicUnit">
                    <Radius value="$HeroRadius"/>
                    <SeparationRadius value="$HeroSeparation"/>
                </CUnit>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut resolver = CatalogResolver::default();
        resolver.push(&records);

        let spatial = resolver.unit_spatial_definition("HeroTest").unwrap();
        assert!((spatial.speed - 4.8398).abs() < 0.0001);
        assert!((spatial.radius - 0.8125).abs() < 0.0001);
        assert!((spatial.separation_radius - 0.609375).abs() < 0.0001);
        assert_eq!(spatial.sight, 12.0);
    }

    #[test]
    fn mover_driven_missile_spatial_definition_does_not_require_hero_locomotion_fields() {
        let records = parse_catalog(&Blob::from_vec(
            br###"<Catalog>
                <CUnit default="1" id="MISSILE">
                    <Mover value="##id##"/>
                    <PlaneArray index="Air" value="1"/>
                    <Radius value="0"/>
                    <SeparationRadius value="0"/>
                    <FlagArray index="Missile" value="1"/>
                </CUnit>
                <CUnit id="TestMissile" parent="MISSILE"/>
            </Catalog>"###
                .to_vec(),
        ))
        .unwrap();
        let mut resolver = CatalogResolver::default();
        resolver.push(&records);

        let spatial = resolver.unit_spatial_definition("TestMissile").unwrap();
        assert_eq!(spatial.radius, 0.0);
        assert_eq!(spatial.separation_radius, 0.0);
        assert_eq!(spatial.sight, 0.0);
        assert_eq!(spatial.speed, 0.0);
        assert_eq!(spatial.acceleration, 0.0);
        assert_eq!(spatial.turning_rate, 0.0);
        assert_eq!(spatial.stationary_turning_rate, 0.0);
        assert_eq!(spatial.push_priority, 0);
    }

    #[test]
    fn model_creation_brackets_preserve_actor_local_phases_and_guards() {
        let records = parse_catalog(&Blob::from_vec(br###"<Catalog>
            <CActorModel id="BaseVisual">
                <On Terms="ActorCreation" Send="AnimBracketStart BSD Birth Stand Death 0 1.500000 AsTimeScale"/>
                <On Terms="AnimBracketState.*.AfterClosing; AnimPlaying BSD" Send="Destroy"/>
                <On Terms="AnimBracketState.*.AfterClosing; AnimPlaying Glow; ValidateUnit Charged" Send="Destroy"/>
            </CActorModel>
            <CActorModel id="Visual" parent="BaseVisual">
                <On Terms="ActorCreation; ValidateUnit Charged" Send="AnimBracketStartCustomBlend Glow"/>
                <On Terms="Effect.Other.Start" Send="AnimBracketStart NotCreation A B C 0 1 AsTimeScale"/>
                <AnimBrackets index="Glow">
                    <OpenProps value="Birth,Glow"/><ContentProps value="Stand,Glow"/>
                    <CloseProps value="Death,Glow"/><OpenBlendIn value="0.125"/>
                    <ContentBlendIn value="0.25"/><CloseBlendIn value="0.5"/>
                    <CloseBlendOut value="0.75"/>
                </AnimBrackets>
            </CActorModel>
        </Catalog>"###.to_vec())).unwrap();
        let mut resolver = CatalogResolver::default();
        resolver.push(&records);
        let brackets = resolver.gameplay_actor_creation_brackets("Visual");
        assert_eq!(brackets.len(), 2);
        let inline = brackets.iter().find(|bracket| bracket.name.as_ref() == "BSD").unwrap();
        assert_eq!(inline.definition.open_properties.as_ref(), "Birth");
        assert_eq!(inline.definition.content_properties.as_ref(), "Stand");
        assert_eq!(inline.definition.close_properties.as_ref(), "Death");
        assert!(inline.message.ends_with("1.500000 AsTimeScale"));
        assert!(inline.destroy_after_closing);
        let custom = brackets.iter().find(|bracket| bracket.name.as_ref() == "Glow").unwrap();
        assert_eq!(custom.terms.as_ref(), "ActorCreation; ValidateUnit Charged");
        assert_eq!(custom.definition.open_properties.as_ref(), "Birth,Glow");
        assert_eq!(custom.definition.content_properties.as_ref(), "Stand,Glow");
        assert_eq!(custom.definition.close_properties.as_ref(), "Death,Glow");
        assert_eq!(custom.definition.open_blend_in_seconds, Some(0.125));
        assert_eq!(custom.definition.content_blend_in_seconds, Some(0.25));
        assert_eq!(custom.definition.close_blend_in_seconds, Some(0.5));
        assert_eq!(custom.definition.close_blend_out_seconds, Some(0.75));
        assert!(!custom.destroy_after_closing, "conditional destroy is not unconditional destruction");
    }

    #[test]
    fn gameplay_actor_events_preserve_inherited_tokens_anchor_and_lifetime() {
        let records = parse_catalog(&Blob::from_vec(
            br###"<Catalog>
                <CActorModel id="StormModelAnimationStyleOneShot"/>
                <CActorModel id="ImpactVisual" parent="StormModelAnimationStyleOneShot">
                    <On Terms="Effect.TestDamage.Start; At Target; ValidateUnit IsHero"
                        Send="Create"/>
                    <On Terms="Effect.TestDamage.Stop" Send="AnimBracketStop BSD"/>
                    <On Terms="Effect.TestDamage.Stop" Send="AnimBracketStop Secondary"/>
                    <On Terms="Effect.TestDamage.Stop" Send="AnimClear Overlay"/>
                    <On Terms="Effect.TestDamage.Stop" Send="Destroy Immediate"/>
                    <On Terms="ActorCreation" Send="TimerSet 1.250000 DeathTimer"/>
                    <On Terms="TimerExpired; TimerName DeathTimer" Send="Destroy"/>
                </CActorModel>
                <CActorAction id="RangedActionBase" effectLaunch="">
                    <On Terms="Effect.##effectLaunch##.Start; At Caster"
                        Send="Create LaunchVisual"/>
                </CActorAction>
                <CActorAction id="TestAction" parent="RangedActionBase"
                    effectLaunch="TestLaunch"/>
                <CActorModel id="LaunchVisual" parent="StormModelAnimationStyleOneShot"/>
                <CUnit id="HeroTest"/>
                <CActorUnit id="HeroTest" unitName="HeroTest">
                    <AnimBrackets>
                        <Name value="NoBlendLeap"/>
                        <OpenProps value="Spell,C,Start"/>
                        <ContentProps value="Spell,C"/>
                        <CloseProps value="Spell,C,End"/>
                        <OpenBlendIn value="0.1"/>
                        <ContentBlendIn value="0.01"/>
                        <CloseBlendIn value="0.02"/>
                        <CloseBlendOut value="0.3"/>
                    </AnimBrackets>
                    <On Terms="Abil.TestAbility.SourceCastStart"
                        Send="Create CastVisual"/>
                    <On Terms="Abil.TestAbility.SourceCastStart; ValidatePlayer HasTalent; !ValidateUnit IsRooted"
                        Send="AnimPlay Spell Spell,B 0 -1 -1 1 AsTimeScale"/>
                    <On Terms="Effect.TestLeap.Start"
                        Send="AnimBracketStartCustomBlend NoBlendLeap"/>
                    <On Terms="Effect.TestLand.Start"
                        Send="AnimBracketStopCustomBlend NoBlendLeap"/>
                    <On Terms="Effect.TestInline.Start"
                        Send="AnimBracketStart WorkSpell Spell,D,Start Spell,D Spell,D,End 0 1 AsTimeScale"/>
                    <On Terms="Effect.TestInlineLand.Start"
                        Send="AnimBracketStop WorkSpell"/>
                    <On Terms="Behavior.TestChannel.On"
                        Send="AnimPlay Spell Spell,A PlayForever 0 0.05 1 AsTimeScale"/>
                    <On Terms="Behavior.TestChannel.Off"
                        Send="AnimPlay Spell Spell,A,End 0 0.05 1 AsTimeScale"/>
                </CActorUnit>
                <CActorModel id="CastVisual" parent="StormModelAnimationStyleOneShot"/>
                <CActorSplat id="RangeBase" abil="TestAbility">
                    <On Terms="ActorCreation" Send="SetTintColor 225,160,25 0.000000 OneShot BaseTint"/>
                    <On Terms="Abil.##abil##.TargetOn" Send="Create"/>
                    <Scale value="7.25"/>
                    <Model value="GuideModel"/>
                </CActorSplat>
                <CActorSplat id="GuideVisual" abil="TestAbility">
                    <On Terms="Abil.##abil##.Guide" Send="Create"/>
                    <Model value="GuideModel"/>
                </CActorSplat>
                <CActorSplat id="DraggingGuideBase" abil="TestAbility">
                    <On Terms="Abil.##abil##.Guide" Send="Create"/>
                    <Model value="GuideModel"/>
                </CActorSplat>
                <CActorSplat id="DraggingGuide" parent="DraggingGuideBase" abil="TestAbility">
                    <Remove Terms="Abil.TestAbility.Guide" Send="Create"/>
                    <On Terms="Abil.TestAbility.DraggingStart" Send="Create"/>
                </CActorSplat>
                <CActorSiteOpRotationExplicit id="QuarterTurn">
                    <Forward X="1"/>
                </CActorSiteOpRotationExplicit>
                <CActorSiteOpLocalOffset id="SideOffset">
                    <LocalOffset X="-0.875" Y="-0.5"/>
                </CActorSiteOpLocalOffset>
                <CActorSiteOpRotationExplicit id="InvertUp">
                    <Up Z="-1"/>
                </CActorSiteOpRotationExplicit>
                <CActorSiteOpDeltaSum id="LaunchSocketDelta">
                    <Deltas>
                        <AttachQuerySource Methods="Origin"/>
                        <AttachQueryTarget Methods="Launch 0" Fallback="Weapon"/>
                    </Deltas>
                </CActorSiteOpDeltaSum>
                <CActorSiteOpLocalOffset id="RaisedImpact">
                    <LocalOffset Z="1.8"/>
                </CActorSiteOpLocalOffset>
                <CActorAction id="MissileAction" effectLaunch="TestMissileLaunch">
                    <LaunchSiteOps Ops="LaunchSocketDelta"/>
                    <ImpactPointSiteOps Ops="RaisedImpact"/>
                </CActorAction>
                <CActorModel id="CompoundGuide">
                    <HostSiteOps Ops="QuarterTurn SideOffset InvertUp"/>
                    <Model value="GuideModel"/>
                </CActorModel>
                <CActorQuad default="1">
                    <LaunchHeight value="2"/>
                    <CenterHeight value="3"/>
                    <ImpactHeight value="1"/>
                </CActorQuad>
                <CActorQuad id="ChargeGuide" abil="TestAbility">
                    <On Terms="Abil.##abil##.Guide" Send="Create"/>
                    <On Terms="Signal.*.StartScaling; !ValidateEffectFromAsyncParams ShortRange"
                        Send="SetScale 1,2.5,1 1.25"/>
                    <Quad value="-0.5,-1,0.5,0"/>
                    <Width value="0.75"/>
                    <Height value="12"/>
                    <LaunchActor value="ChargeLaunch"/>
                    <CenterActor value="ChargeCenter"/>
                    <ImpactActor value="ChargeImpact"/>
                </CActorQuad>
                <CActorModel id="ChargeLaunch"><Model value="GuideModel"/></CActorModel>
                <CActorModel id="ChargeCenter"><Model value="GuideModel"/></CActorModel>
                <CActorModel id="ChargeImpact"><Model value="GuideModel"/></CActorModel>
                <CModel id="GuideModel"><Model value="Assets\\Effects\\Guide.m3"/></CModel>
            </Catalog>"###
                .to_vec(),
        ))
        .unwrap();
        let mut resolver = CatalogResolver::default();
        resolver.push(&records);
        let bindings = resolver.gameplay_actor_event_bindings(
            &[Arc::from("TestAbility")],
            &[Arc::from("TestDamage"), Arc::from("TestLaunch")],
        );

        let impact = bindings
            .iter()
            .find(|binding| binding.actor_id.as_ref() == "ImpactVisual")
            .unwrap();
        assert_eq!(impact.domain, GameplayActorEventDomain::Effect);
        assert_eq!(impact.action, GameplayActorEventAction::Create);
        assert_eq!(impact.event_id.as_ref(), "TestDamage");
        assert_eq!(impact.phase.as_ref(), "Start");
        assert_eq!(impact.anchor, GameplayActorEventAnchor::Target);
        assert_eq!(impact.validator_ids.as_ref(), &[Arc::from("IsHero")]);
        assert_eq!(impact.explicit_duration, Some(1.25));
        assert!(impact.one_shot);
        let impact_stop = bindings
            .iter()
            .find(|binding| {
                binding.actor_id.as_ref() == "ImpactVisual"
                    && binding.action == GameplayActorEventAction::Stop
            })
            .unwrap();
        assert_eq!(impact_stop.phase.as_ref(), "Stop");
        let stop_messages = bindings.iter()
            .filter(|binding| binding.actor_id.as_ref() == "ImpactVisual"
                && binding.action == GameplayActorEventAction::Stop)
            .map(|binding| binding.message.as_ref())
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(stop_messages, std::collections::HashSet::from([
            "AnimBracketStop BSD", "AnimBracketStop Secondary",
            "AnimClear Overlay", "Destroy Immediate",
        ]));

        let launch = bindings
            .iter()
            .find(|binding| binding.actor_id.as_ref() == "LaunchVisual")
            .unwrap();
        assert_eq!(launch.event_id.as_ref(), "TestLaunch");
        assert_eq!(launch.host_actor_id.as_deref(), Some("TestAction"));
        assert_eq!(launch.anchor, GameplayActorEventAnchor::Caster);

        let cast = bindings
            .iter()
            .find(|binding| binding.actor_id.as_ref() == "CastVisual")
            .unwrap();
        assert_eq!(cast.domain, GameplayActorEventDomain::Ability);
        assert_eq!(cast.event_id.as_ref(), "TestAbility");
        assert_eq!(cast.host_actor_id.as_deref(), Some("HeroTest"));

        let range = bindings
            .iter()
            .find(|binding| binding.actor_id.as_ref() == "RangeBase")
            .unwrap();
        assert_eq!(range.phase.as_ref(), "TargetOn");
        assert_eq!(range.default_anchor, GameplayActorEventAnchor::Caster);
        let guide = bindings
            .iter()
            .find(|binding| binding.actor_id.as_ref() == "GuideVisual")
            .unwrap();
        assert_eq!(guide.phase.as_ref(), "Guide");
        assert_eq!(guide.default_anchor, GameplayActorEventAnchor::Target);
        let dragging = bindings
            .iter()
            .filter(|binding| binding.actor_id.as_ref() == "DraggingGuide")
            .collect::<Vec<_>>();
        assert_eq!(dragging.len(), 1);
        assert_eq!(dragging[0].phase.as_ref(), "DraggingStart");

        let compound = resolver
            .gameplay_actor_site_ops_definition("CompoundGuide")
            .unwrap();
        assert_eq!(compound.applied_operators, 3);
        let transformed_origin = compound.local_transform.transform_point3(Vec3::ZERO);
        assert!((transformed_origin.x - 0.5).abs() < 0.0001);
        assert!((transformed_origin.z - 0.875).abs() < 0.0001);
        let transformed_up = compound.local_transform.transform_vector3(Vec3::Y);
        assert!((transformed_up.y + 1.0).abs() < 0.0001);
        assert!((compound.local_transform.determinant() - 1.0).abs() < 0.0001);

        let missile_path = resolver
            .gameplay_actor_missile_path_definition("TestMissileLaunch")
            .unwrap();
        assert_eq!(missile_path.actor_id.as_ref(), "MissileAction");
        assert_eq!(missile_path.launch.attachment_query.as_deref(), Some("Launch 0"));
        assert_eq!(missile_path.launch.attachment_fallback.as_deref(), Some("Weapon"));
        assert!((missile_path.impact.local_transform.w_axis.y - 1.8).abs() < 0.0001);

        let charge = resolver
            .gameplay_actor_quad_definition("ChargeGuide")
            .unwrap();
        assert_eq!(charge.quad, [-0.5, -1.0, 0.5, 0.0]);
        assert_eq!(charge.width, 0.75);
        assert_eq!(charge.height, 12.0);
        assert_eq!(charge.segments.len(), 3);
        assert_eq!(charge.segments[0].height_weight, 2.0);
        assert_eq!(charge.segments[1].height_weight, 3.0);
        assert_eq!(charge.segments[2].height_weight, 1.0);
        assert_eq!(charge.scale_transitions.len(), 1);
        assert_eq!(charge.scale_transitions[0].scale, [1.0, 2.5, 1.0]);
        assert_eq!(charge.scale_transitions[0].duration, 1.25);
        assert_eq!(
            charge.scale_transitions[0].negated_validator_ids.as_ref(),
            &[Arc::from("ShortRange")]
        );

        let resolved_range = resolver.resolve_gameplay_with_created(&MapActorInstance {
            source_id: 1,
            kind: MapActorKind::Doodad,
            actor_id: Arc::from("RangeBase"),
            transform: Mat4::IDENTITY,
            runtime_root_transform: None,
            tint_color: [1.0; 4],
            variation: 0,
            team_color: 0,
            owner: 0,
        });
        assert_eq!(resolved_range.len(), 1);
        let range_actor = &resolved_range[0];
        let scale = range_actor.instance.transform.transform_vector3(Vec3::X);
        assert!((scale.length() - 7.25).abs() < 0.0001);
        assert_eq!(
            range_actor.instance.tint_color,
            [225.0 / 255.0, 160.0 / 255.0, 25.0 / 255.0, 1.0]
        );

        let animations = resolver.gameplay_actor_animation_bindings(
            &[Arc::from("HeroTest")],
            &[Arc::from("TestAbility")],
            &[
                Arc::from("TestLeap"),
                Arc::from("TestLand"),
                Arc::from("TestInline"),
                Arc::from("TestInlineLand"),
            ],
            &[Arc::from("TestChannel")],
        );
        assert_eq!(animations.len(), 7);
        let play = animations
            .iter()
            .find(|binding| binding.event_id.as_ref() == "TestAbility")
            .unwrap();
        assert_eq!(play.animation_name.as_ref(), "Spell");
        assert_eq!(play.animation_properties.as_ref(), "Spell,B");
        assert_eq!(play.validator_ids.as_ref(), &[Arc::from("HasTalent")]);
        assert_eq!(
            play.negated_validator_ids.as_ref(),
            &[Arc::from("IsRooted")]
        );
        let channel = animations
            .iter()
            .find(|binding| {
                binding.event_id.as_ref() == "TestChannel"
                    && binding.phase.as_ref() == "On"
            })
            .unwrap();
        assert_eq!(channel.domain, GameplayActorEventDomain::Behavior);
        assert_eq!(channel.animation_properties.as_ref(), "Spell,A");
        assert!(!channel.terminal);
        let custom = animations
            .iter()
            .find(|binding| binding.event_id.as_ref() == "TestLeap")
            .unwrap();
        assert_eq!(custom.animation_name.as_ref(), "NoBlendLeap");
        assert_eq!(custom.animation_properties.as_ref(), "Spell,C,Start");
        assert_eq!(custom.continuation_properties.as_deref(), Some("Spell,C"));
        assert_eq!(custom.blend_in_seconds, Some(0.1));
        assert_eq!(custom.continuation_blend_in_seconds, Some(0.01));
        assert!(!custom.terminal);
        let custom_close = animations
            .iter()
            .find(|binding| binding.event_id.as_ref() == "TestLand")
            .unwrap();
        assert_eq!(custom_close.animation_properties.as_ref(), "Spell,C,End");
        assert!(custom_close.continuation_properties.is_none());
        assert_eq!(custom_close.blend_in_seconds, Some(0.02));
        assert_eq!(custom_close.blend_out_seconds, Some(0.3));
        assert!(custom_close.terminal);
        let inline = animations
            .iter()
            .find(|binding| binding.event_id.as_ref() == "TestInline")
            .unwrap();
        assert_eq!(inline.animation_name.as_ref(), "WorkSpell");
        assert_eq!(inline.animation_properties.as_ref(), "Spell,D,Start");
        assert_eq!(inline.continuation_properties.as_deref(), Some("Spell,D"));
        let inline_close = animations
            .iter()
            .find(|binding| binding.event_id.as_ref() == "TestInlineLand")
            .unwrap();
        assert_eq!(inline_close.animation_properties.as_ref(), "Spell,D,End");
    }

    #[test]
    fn overlapping_regions_do_not_remap_global_bones_twice() {
        let mut vertices = vec![MeshVertex {
            position: Vec3::ZERO,
            normal: Vec3::Z,
            tangent: Vec4::X,
            uv: [Vec2::ZERO; 4],
            color: Vec4::ONE,
            bone_indices: [0, 1, 0, 1],
            bone_weights: [0.5, 0.5, 0.0, 0.0],
        }];
        let mut mapped = vec![false; vertices.len()];
        let region = Region {
            first_vertex: 0,
            vertex_count: 1,
            first_face: 0,
            face_count: 0,
            first_bone_lookup: 0,
            bone_lookup_count: 2,
            uv_multiply: 16.0,
            uv_offset: 0.0,
        };
        // A second lookup through the same REGN would turn global bone 5 into
        // the fallback root (index 0), exactly the corruption seen on the hero
        // meshes.  The shared vertex must retain its first global mapping.
        let lookup = [5, 9];
        map_region_bones(&mut vertices, &mut mapped, &lookup, region).unwrap();
        map_region_bones(&mut vertices, &mut mapped, &lookup, region).unwrap();

        assert_eq!(vertices[0].bone_indices, [5, 9, 5, 9]);
    }

    #[test]
    fn catalog_reference_numbers_use_exact_actor_shape_and_armor_catalogs() {
        use gameplay_catalog::CatalogReferenceNumberResolution as Resolution;

        let records = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <const id="$GuideScale" value="7.25"/>
                <CActorSplat id="BaseGuide"><Scale value="2"/></CActorSplat>
                <CActorSplat id="HeroGuide" parent="BaseGuide"><Scale value="$GuideScale"/></CActorSplat>
                <CActorModel id="ImplicitScaleModel"/>
                <CShapeArc id="HeroArc"><Arc value="80"/><Radius value="4.5"/></CShapeArc>
                <CArmor default="1"/>
                <CArmor id="HeroArmor"/>
                <CEffectModifyCatalogNumeric id="ScaleGuide">
                    <CatalogModifications Reference="Actor,HeroGuide,Scale" Operation="Add" Value="1"/>
                </CEffectModifyCatalogNumeric>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut resolver = CatalogResolver::default();
        resolver.push(&records);

        assert_eq!(
            resolver.catalog_reference_number_resolution("Actor,HeroGuide,Scale"),
            Resolution::Resolved(7.25)
        );
        assert_eq!(
            resolver.catalog_reference_number_resolution("Shape,HeroArc,Radius"),
            Resolution::Resolved(4.5)
        );
        assert_eq!(
            resolver.catalog_reference_number_resolution("Actor,ImplicitScaleModel,Scale"),
            Resolution::ResolvedEngineDefault(1.0)
        );
        assert_eq!(
            resolver.catalog_reference_number_resolution("Armor,HeroArmor,AllArmorBonus"),
            Resolution::MissingAuthoredValue
        );
        assert_eq!(
            resolver.catalog_reference_number_resolution("Sound,HeroSound,Volume"),
            Resolution::UnsupportedFamily
        );
        let graph = resolver.compile_effect_graph("ScaleGuide").unwrap();
        let effect_graph::EffectOperation::ModifyCatalogNumeric {
            catalog_modifications,
            ..
        } = &graph.node("ScaleGuide").unwrap().operation
        else {
            panic!("expected catalog modification");
        };
        assert_eq!(
            catalog_modifications[0]
                .base_value
                .as_ref()
                .and_then(|value| value.resolved),
            Some(7.25)
        );
    }

    #[test]
    fn static_unit_footprint_resolves_without_movable_unit_fields_and_merges_sparse_rows() {
        let base = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CUnit id="TownTownHallL2">
                    <Footprint value="Footprint5x5Contour"/>
                </CUnit>
                <CFootprint id="Footprint5x5Contour">
                    <Layers index="Check" Area="-2,-2,3,3">
                        <Rows value="xxxxx"/>
                        <Rows value="xxxxx"/>
                        <Rows value="xxxxx"/>
                        <Rows value="xxxxx"/>
                        <Rows value="xxxxx"/>
                    </Layers>
                </CFootprint>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let overlay = parse_catalog(&Blob::from_vec(
            br#"<Catalog>
                <CFootprint id="Footprint5x5Contour">
                    <Layers index="Check">
                        <Rows index="0" value="..x.."/>
                        <Rows index="3" value=".xxx."/>
                    </Layers>
                </CFootprint>
            </Catalog>"#
                .to_vec(),
        ))
        .unwrap();
        let mut resolver = CatalogResolver::default();
        resolver.push(&base);
        resolver.push(&overlay);
        let footprint = resolver
            .footprint_for_instance(&MapActorInstance {
                source_id: 158,
                kind: MapActorKind::Unit,
                actor_id: Arc::from("TownTownHallL2"),
                transform: Mat4::IDENTITY,
                runtime_root_transform: None,
                tint_color: [1.0; 4],
                variation: 0,
                team_color: 11,
                owner: 11,
            })
            .unwrap();

        assert_eq!(footprint.bounds, [-2.0, -2.0, 3.0, 3.0]);
        assert_eq!(
            footprint
                .rows
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<&str>>(),
            ["..x..", "xxxxx", "xxxxx", ".xxx.", "xxxxx"]
        );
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
