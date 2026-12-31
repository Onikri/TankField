//! Retail MADD materials drawn with their own pixel shader: the DXBC blob the
//! shader cache pairs with the material's graph hash, translated to WGSL by
//! `hots_import::dxbc`, fed with the constant buffer `hots_import::dxbc_material`
//! builds from the graph's parameters. Only the vertex stage is ours: it
//! writes the interpolants the retail vertex shaders produce for the pixel
//! shader's input registers.
//!
//! Meshes: group 0 camera, group 1 = `cb0` 0, `cb1` 1, `t#` 4 + slot,
//! `s#` 24 + slot; group 2 bone palette.
//! Particles reuse `vs_particle` (particle.wgsl): group 1 also holds the
//! emitter uniform at binding 2 and the shader's bindings move to 40/44/64;
//! group 3 is the scene depth the particle pass tests against in WGSL.

use super::wgpu;
use hots_import::dxbc::{self, BindingPlan, InterpolationMode, ResourceKind, ShaderInterface};
use hots_import::dxbc_material::{self, AnimationBinding, SystemBinding, SystemValue, TextureSource};
use hots_import::engine_assets::MaterialAsset;
use hots_import::shader_cache::ShaderCache;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The frame constant buffer (`cb1`) is bound zeroed: fog-of-war and fog
/// weights there multiply terms the material constants already disable.
const FRAME_BYTES: u64 = 4096;
/// Group 0 (camera layout) already holds two sampled textures and two samplers
/// visible to the fragment stage; the particle depth group one more texture.
const CAMERA_LAYOUT_TEXTURES: u32 = 2;
const CAMERA_LAYOUT_SAMPLERS: u32 = 2;
const PARTICLE_EMITTER_BINDING: u32 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Kind {
    Mesh,
    Particle,
    /// M3 PROJ card (ground projector, e.g. MaterialSplat): drawn in the
    /// scene-depth projection pass; the shader is evaluated at the terrain
    /// point behind each card pixel.
    Projection,
}

impl Kind {
    fn constant_base(self) -> u32 {
        match self {
            Kind::Mesh | Kind::Projection => 0,
            Kind::Particle => 40,
        }
    }
    fn texture_base(self) -> u32 {
        match self {
            Kind::Mesh | Kind::Projection => 4,
            Kind::Particle => 44,
        }
    }
    fn sampler_base(self) -> u32 {
        match self {
            Kind::Mesh | Kind::Projection => 24,
            Kind::Particle => 64,
        }
    }
    fn binding_plan(self) -> BindingPlan {
        match self {
            Kind::Mesh | Kind::Projection => BindingPlan {
                constant_buffer: |slot| (1, slot),
                resource: |slot| (1, 4 + slot),
                sampler: |slot| (1, 24 + slot),
                output_registers: Some(vec![0]),
            },
            Kind::Particle => BindingPlan {
                constant_buffer: |slot| (1, 40 + slot),
                resource: |slot| (1, 44 + slot),
                sampler: |slot| (1, 64 + slot),
                output_registers: Some(vec![0]),
            },
        }
    }
}

/// One submesh or particle emitter drawn with a retail pixel shader.
pub(crate) struct DxbcDraw {
    pub pipeline: Arc<wgpu::RenderPipeline>,
    pub bind_group: wgpu::BindGroup,
    pub constants: wgpu::Buffer,
    pub base: Arc<[u8]>,
    pub animation: Arc<[AnimationBinding]>,
    /// Engine constants rewritten each frame from [`FrameLighting`].
    pub system: Arc<[SystemBinding]>,
    pub material_slot: u16,
    pub label: Arc<str>,
}

/// First `cb0` rows of the engine's constants that belong to the drawn object.
/// The instances of one draw share the buffer, so the shader makes these rows
/// of what the vertex stage hands over: the light at the object
/// ([`LIGHT_WEIGHTS_LOCATION`]) and its axes ([`OBJECT_AXES_LOCATION`]).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
struct ObjectRows {
    /// Colour and direction in turn: Key, Fill, Back.
    directional: Option<u32>,
    ambient: Option<u32>,
    specular: Option<u32>,
    /// `FresnelParams*` that act in the space of the object.
    fresnel: [Option<u32>; 4],
}

/// Interpolant with the light region weights at the origin of the model. The
/// retail interpolants and the projection card data end at 9.
const LIGHT_WEIGHTS_LOCATION: u32 = 15;
/// Three interpolants with the axes of the model in the world.
const OBJECT_AXES_LOCATION: u32 = 10;

impl ObjectRows {
    fn of(kind: Kind, system: &[SystemBinding]) -> Self {
        if kind == Kind::Particle {
            return Self::default();
        }
        let row = |binding: &SystemBinding| {
            if binding.offset % 16 != 0 {
                crate::write_runtime_log(&format!("gpu: retail shader object constant between rows: {binding:?}"));
                return None;
            }
            Some(binding.offset / 16)
        };
        let light = |value: SystemValue| system.iter().find(|binding| binding.value == value).and_then(row);
        let mut fresnel = [None; 4];
        let local = system
            .iter()
            .filter(|binding| matches!(binding.value, SystemValue::Fresnel(record) if record.is_local()));
        for (index, binding) in local.enumerate() {
            match fresnel.get_mut(index) {
                Some(slot) => *slot = row(binding),
                None => crate::write_runtime_log(&format!("gpu: retail shader with too many object constants: {binding:?}")),
            }
        }
        Self {
            directional: light(SystemValue::DirectionalLights),
            ambient: light(SystemValue::AmbientLight),
            specular: light(SystemValue::SpecularLight),
            fresnel,
        }
    }

    fn any(self) -> bool {
        self != Self::default()
    }

    fn lit(self) -> bool {
        self.directional.is_some() || self.ambient.is_some() || self.specular.is_some()
    }

    fn local(self) -> bool {
        self.fresnel.iter().any(Option::is_some)
    }

    /// What the vertex stage hands over, as `@location` declarations.
    fn varyings(self) -> Vec<String> {
        let mut varyings = Vec::new();
        if self.lit() {
            varyings.push(format!(
                "@location({LIGHT_WEIGHTS_LOCATION}) @interpolate(flat) dx_light_weights: vec4<f32>"
            ));
        }
        if self.local() {
            varyings.extend((0..3).map(|axis| {
                format!(
                    "@location({}) @interpolate(flat) dx_axis_{axis}: vec3<f32>",
                    OBJECT_AXES_LOCATION + axis
                )
            }));
        }
        varyings
    }

    /// Vertex stage: writes [`Self::varyings`] into `out`.
    fn write_varyings(self) -> String {
        let mut source = String::new();
        if self.lit() {
            source.push_str("    out.dx_light_weights = object_region_weights(input.model_3.xyz);\n");
        }
        if self.local() {
            for axis in 0..3 {
                source.push_str(&format!("    out.dx_axis_{axis} = input.model_{axis}.xyz;\n"));
            }
        }
        source
    }

    /// Fragment stage: `prefix` names the struct the varyings are in.
    fn read_varyings(self, prefix: &str) -> String {
        let mut source = String::new();
        if self.lit() {
            source.push_str(&format!("    dx_light = object_light({prefix}dx_light_weights);\n"));
        }
        if self.local() {
            source.push_str(&format!(
                "    dx_axes = mat3x3<f32>({prefix}dx_axis_0, {prefix}dx_axis_1, {prefix}dx_axis_2);\n"
            ));
        }
        source
    }

    /// `translated` with its `cb0` reads going through `dx_cb0`, which puts the
    /// rows of the object in place of the buffer's.
    fn route(self, translated: &str) -> String {
        use std::fmt::Write;
        const READ: &str = "cb0.v[";
        let mut source = String::with_capacity(translated.len() + 1024);
        let mut rest = translated;
        while let Some(at) = rest.find(READ) {
            source.push_str(&rest[..at]);
            source.push_str("dx_cb0(");
            rest = &rest[at + READ.len()..];
            let mut depth = 1;
            let end = rest
                .find(|character| {
                    match character {
                        '[' => depth += 1,
                        ']' => depth -= 1,
                        _ => {}
                    }
                    depth == 0
                })
                .unwrap_or(rest.len());
            source.push_str(&rest[..end]);
            source.push(')');
            rest = rest.get(end + 1..).unwrap_or_default();
        }
        source.push_str(rest);
        if self.lit() {
            source.push_str("\nvar<private> dx_light: SurfaceLight;");
        }
        if self.local() {
            // The rows are the columns of a row-vector matrix M with an offset
            // o; with the axes of the object W they become those of
            // transpose(W) * M * W and o * transpose(W) (0x1294830).
            source.push_str(
                "
var<private> dx_axes: mat3x3<f32>;
fn dx_local_fresnel(first: i32, lane: i32) -> vec4<u32> {
    let row_0 = bitcast<vec4<f32>>(cb0.v[first]);
    let row_1 = bitcast<vec4<f32>>(cb0.v[first + 1]);
    let row_2 = bitcast<vec4<f32>>(cb0.v[first + 2]);
    let local = row_0.xyz * dx_axes[0][lane] + row_1.xyz * dx_axes[1][lane] + row_2.xyz * dx_axes[2][lane];
    let offset = dot(vec3<f32>(row_0.w, row_1.w, row_2.w), dx_axes[lane]);
    return bitcast<vec4<u32>>(vec4<f32>(dx_axes * local, offset));
}",
            );
        }
        source.push_str(
            "
fn dx_cb0(row: i32) -> vec4<u32> {
    let value = cb0.v[row];
    switch row {
",
        );
        let mut case = |row: u32, color: &str| {
            let _ = writeln!(
                source,
                "        case {row}: {{ return vec4<u32>(bitcast<vec3<u32>>({color}), value.w); }}"
            );
        };
        if let Some(first) = self.directional {
            for light in 0..3 {
                case(first + light * 2, &format!("dx_light.directional[{light}]"));
            }
        }
        if let Some(row) = self.ambient {
            case(row, "dx_light.ambient");
        }
        if let Some(row) = self.specular {
            case(row, "dx_light.specular");
        }
        for first in self.fresnel.into_iter().flatten() {
            for lane in 0..3 {
                let _ = writeln!(source, "        case {}: {{ return dx_local_fresnel({first}, {lane}); }}", first + lane);
            }
        }
        source.push_str("        default: { return value; }\n    }\n}\n");
        source
    }
}

struct ShaderEntry {
    kind: Kind,
    module: wgpu::ShaderModule,
    bind_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    interface: ShaderInterface,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PipelineKey {
    kind: Kind,
    group: usize,
    pixel_shader: usize,
    object: ObjectRows,
    blend_mode: u8,
    culled: bool,
    depth_write: bool,
}

struct Context {
    camera_layout: wgpu::BindGroupLayout,
    skin_layout: wgpu::BindGroupLayout,
    particle_depth_layout: wgpu::BindGroupLayout,
    /// Lights + scene depth (`actor_scene_depth`, `actor_depth`) of the
    /// native projection pass.
    projection_depth_layout: wgpu::BindGroupLayout,
    color_format: wgpu::TextureFormat,
    depth_format: wgpu::TextureFormat,
    frame: wgpu::Buffer,
    sampler: wgpu::Sampler,
    comparison_sampler: wgpu::Sampler,
    white: wgpu::TextureView,
    black: wgpu::TextureView,
    white_cube: wgpu::TextureView,
    white_3d: wgpu::TextureView,
    depth: wgpu::TextureView,
    shaders: Mutex<HashMap<(Kind, usize, usize, ObjectRows), Option<Arc<ShaderEntry>>>>,
    pipelines: Mutex<HashMap<PipelineKey, Option<Arc<wgpu::RenderPipeline>>>>,
}

static CONTEXT: Mutex<Option<Arc<Context>>> = Mutex::new(None);
/// The current scene's key-light shadow map (`RailLighting.ShadowMap`).
static SCENE_SHADOW: Mutex<Option<wgpu::TextureView>> = Mutex::new(None);
static FRAME: Mutex<Option<FrameLighting>> = Mutex::new(None);

/// Scene lighting in renderer space, as the native model path uses it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FrameLighting {
    pub ambient: [f32; 3],
    /// Key, Fill, Back: (colour, direction towards the light).
    pub directional: [([f32; 3], [f32; 3]); 3],
    pub specular: [f32; 3],
    pub eye: [f32; 3],
    /// Axes of the camera.
    pub up: [f32; 3],
    pub right: [f32; 3],
    /// World -> (shadow u, shadow v, depth, w), column-major.
    pub shadow_matrix: [[f32; 4]; 4],
}

pub(crate) fn set_scene_shadow(view: &wgpu::TextureView) {
    *SCENE_SHADOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(view.clone());
}

/// Per frame: store the lighting and write the frame constant buffer
/// (`cb1[14..17]` shadow matrix columns, `cb1[21]` eye position).
pub(crate) fn update_frame(queue: &wgpu::Queue, frame: FrameLighting) {
    *FRAME.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(frame);
    let Some(context) = context() else {
        return;
    };
    let mut rows = [[0.0_f32; 4]; 24];
    for (index, column) in frame.shadow_matrix.iter().enumerate() {
        rows[14 + index] = *column;
    }
    rows[21] = [frame.eye[0], frame.eye[1], frame.eye[2], 1.0];
    queue.write_buffer(&context.frame, 0, bytemuck::cast_slice(&rows));
}

fn put(bytes: &mut [u8], offset: usize, size: usize, values: &[f32]) {
    for (index, value) in values.iter().enumerate() {
        let at = offset + index * 4;
        if index * 4 >= size || at + 4 > bytes.len() {
            break;
        }
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
}

fn apply_system(bytes: &mut [u8], system: &[SystemBinding], frame: &FrameLighting) {
    for binding in system {
        let offset = binding.offset as usize;
        let size = binding.size as usize;
        match binding.value {
            SystemValue::DirectionalLights => {
                let mut values = Vec::with_capacity(24);
                for (color, direction) in frame.directional {
                    values.extend_from_slice(&[color[0], color[1], color[2], 1.0]);
                    values.extend_from_slice(&[direction[0], direction[1], direction[2], 0.0]);
                }
                put(bytes, offset, size, &values);
            }
            SystemValue::AmbientLight => put(bytes, offset, size, &frame.ambient),
            SystemValue::SpecularLight => put(bytes, offset, size, &frame.specular),
            SystemValue::EyePos => put(bytes, offset, size, &frame.eye),
            SystemValue::Fresnel(record) => {
                put(bytes, offset, size, &record.shader_constant(frame.up.into(), frame.right.into()))
            }
        }
    }
}

fn solid_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rgba: [u8; 4],
    layers: u32,
    dimension: wgpu::TextureDimension,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Retail shader fallback texture"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let data = rgba.repeat(layers as usize);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: layers,
        },
    );
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(view_dimension),
        ..Default::default()
    })
}

/// Called once the scene's device layouts exist. Later calls keep the first
/// context (the layouts are cached for the device's lifetime).
pub(crate) fn install_context(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    camera_layout: &wgpu::BindGroupLayout,
    skin_layout: &wgpu::BindGroupLayout,
    particle_depth_layout: &wgpu::BindGroupLayout,
    projection_depth_layout: &wgpu::BindGroupLayout,
    color_format: wgpu::TextureFormat,
    depth_format: wgpu::TextureFormat,
) {
    let mut slot = CONTEXT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if slot.is_some() {
        return;
    }
    let frame = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Retail shader frame constants"),
        size: FRAME_BYTES,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Retail shader sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let comparison_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Retail shader comparison sampler"),
        // Same test as the native shadow lookup.
        compare: Some(wgpu::CompareFunction::Less),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Retail shader fallback depth"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let flat = |rgba| {
        solid_texture(
            device,
            queue,
            rgba,
            1,
            wgpu::TextureDimension::D2,
            wgpu::TextureViewDimension::D2,
        )
    };
    *slot = Some(Arc::new(Context {
        camera_layout: camera_layout.clone(),
        skin_layout: skin_layout.clone(),
        particle_depth_layout: particle_depth_layout.clone(),
        projection_depth_layout: projection_depth_layout.clone(),
        color_format,
        depth_format,
        frame,
        sampler,
        comparison_sampler,
        white: flat([255; 4]),
        black: flat([0, 0, 0, 255]),
        white_cube: solid_texture(
            device,
            queue,
            [255; 4],
            6,
            wgpu::TextureDimension::D2,
            wgpu::TextureViewDimension::Cube,
        ),
        white_3d: solid_texture(
            device,
            queue,
            [255; 4],
            1,
            wgpu::TextureDimension::D3,
            wgpu::TextureViewDimension::D3,
        ),
        depth: depth_texture.create_view(&Default::default()),
        shaders: Mutex::new(HashMap::new()),
        pipelines: Mutex::new(HashMap::new()),
    }));
}

fn context() -> Option<Arc<Context>> {
    CONTEXT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

/// Interpolants of the retail group-0 vertex shaders, by pixel-shader input
/// register (from the shaders' DXBC: `v3 = (u0, u1, v0, v1)` is read with
/// `dp2` against the UVSelect one-hot, `v4` multiplies colour and alpha, `v6`
/// holds UV channels 2/3, `v5.w` is the particle age). `v1` (fog-of-war UV)
/// and `v2.w` (fog) are neutral.
fn interpolant(kind: Kind, register: u32) -> &'static str {
    let kind = if kind == Kind::Projection { Kind::Mesh } else { kind };
    match (kind, register) {
        // Lit graphs (retail group-1 VS): v1 = world position + view depth,
        // v2 = world normal + fog, v5 = cross(N, T) * sign, v6 = tangent.
        (Kind::Mesh, 1) => "vec4<f32>(dx_world.xyz, out.dx_clip.w)",
        (Kind::Mesh, 2) => "vec4<f32>(dx_normal, 0.0)",
        (Kind::Mesh, 3) => "vec4<f32>(input.uv0.x, input.uv1.x, input.uv0.y, input.uv1.y)",
        (Kind::Mesh, 4) => "input.vertex_color * input.instance_tint",
        (Kind::Mesh, 5) => "vec4<f32>(cross(dx_normal, dx_tangent) * input.tangent.w, 0.0)",
        (Kind::Mesh, 6) => "vec4<f32>(dx_tangent, 0.0)",
        // Splat graphs: UV channels 2/3 in the same (u, u, v, v) packing.
        (Kind::Mesh, 7) => "vec4<f32>(input.uv2.x, input.uv3.x, input.uv2.y, input.uv3.y)",
        (Kind::Particle, 3 | 6) => "vec4<f32>(dx_uv.x, dx_uv.x, dx_uv.y, dx_uv.y)",
        (Kind::Particle, 4) => "dx_particle.color",
        (Kind::Particle, 5) => "vec4<f32>(0.0, 0.0, 0.0, dx_particle.age)",
        _ => "vec4<f32>(0.0)",
    }
}

/// Whether every input of the pixel shader is an interpolant [`interpolant`]
/// knows. Lit graphs also read `v1.z`, `v2.xyz` and `v6.xyz` (view-space data
/// of the lit vertex shaders, not decoded yet) and keep the native path.
fn layout_known(kind: Kind, group: usize, interface: &ShaderInterface) -> bool {
    interface.front_facing_input.is_none()
        && interface.inputs.iter().all(|(register, mask, _)| match (kind, group, register) {
            (Kind::Mesh | Kind::Projection, 1, 1..=7) => true,
            // Group-0 lit graphs read a constant-1 lighting term in v6 that the
            // group-1 shaders replace with real lighting: use group 1 there.
            (Kind::Mesh, 0, 1..=4) => true,
            (Kind::Particle, 0, 1) => mask & !0b0011 == 0,
            (Kind::Particle, 0, 2) => mask & !0b1000 == 0,
            (Kind::Particle, 0, 3 | 4) => true,
            (Kind::Particle, 0, 5) => mask & !0b1000 == 0,
            (Kind::Particle, 0, 6) => true,
            _ => false,
        })
}

/// Shader groups tried per kind, best first (1 = forward lit, 0 = basic).
fn groups(kind: Kind) -> &'static [usize] {
    match kind {
        Kind::Mesh => &[1, 0],
        Kind::Particle => &[0],
        Kind::Projection => &[1],
    }
}

fn interpolation_attribute(mode: InterpolationMode) -> &'static str {
    match mode {
        InterpolationMode::Constant => " @interpolate(flat)",
        InterpolationMode::LinearNoPerspective => " @interpolate(linear)",
        InterpolationMode::LinearCentroid => " @interpolate(perspective, centroid)",
        _ => "",
    }
}

fn mesh_vertex_shader(interface: &ShaderInterface, projection: bool, object: ObjectRows) -> String {
    use std::fmt::Write;
    let mut source = String::from(include_str!("scene_light.wgsl"));
    source.push_str(
        "@group(2) @binding(0) var<storage, read> dx_bone_palette: array<mat4x4<f32>>;
struct DxVsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv0: vec2<f32>,
    @location(4) uv1: vec2<f32>,
    @location(5) uv2: vec2<f32>,
    @location(6) uv3: vec2<f32>,
    @location(7) model_0: vec4<f32>,
    @location(8) model_1: vec4<f32>,
    @location(9) model_2: vec4<f32>,
    @location(10) model_3: vec4<f32>,
    @location(11) bone_indices: vec4<u32>,
    @location(12) bone_weights: vec4<f32>,
    @location(14) vertex_color: vec4<f32>,
    @location(15) instance_tint: vec4<f32>,
}
struct DxVsOut {
    @invariant @builtin(position) dx_clip: vec4<f32>,
",
    );
    if projection {
        // Card world position and raw UVs (locations the PS does not use).
        source.push_str(
            "    @location(0) dx_card_world: vec4<f32>,
    @location(8) dx_card_uv01: vec4<f32>,
    @location(9) dx_card_uv23: vec4<f32>,
",
        );
    }
    for varying in object.varyings() {
        let _ = writeln!(source, "    {varying},");
    }
    for (register, _, mode) in &interface.inputs {
        let _ = writeln!(
            source,
            "    @location({register}){} dx_v{register}: vec4<f32>,",
            interpolation_attribute(*mode)
        );
    }
    source.push_str(
        "}
@vertex fn vs_main(input: DxVsIn) -> DxVsOut {
    var out: DxVsOut;
    let model = mat4x4<f32>(input.model_0, input.model_1, input.model_2, input.model_3);
    let weight_sum = dot(input.bone_weights, vec4<f32>(1.0));
    var skin = mat4x4<f32>(
        vec4<f32>(1.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, 1.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 1.0, 0.0),
        vec4<f32>(0.0, 0.0, 0.0, 1.0),
    );
    if (weight_sum > 0.0001) {
        skin = dx_bone_palette[input.bone_indices.x] * input.bone_weights.x
            + dx_bone_palette[input.bone_indices.y] * input.bone_weights.y
            + dx_bone_palette[input.bone_indices.z] * input.bone_weights.z
            + dx_bone_palette[input.bone_indices.w] * input.bone_weights.w;
        skin = skin * (1.0 / weight_sum);
    }
    let dx_world = model * (skin * vec4<f32>(input.position, 1.0));
    out.dx_clip = camera.view_projection * dx_world;
    let dx_normal = normalize((model * skin * vec4<f32>(input.normal, 0.0)).xyz);
    let dx_tangent = normalize((model * skin * vec4<f32>(input.tangent.xyz, 0.0)).xyz);
",
    );
    for (register, _, _) in &interface.inputs {
        let _ = writeln!(source, "    out.dx_v{register} = {};", interpolant(Kind::Mesh, *register));
    }
    source.push_str(&object.write_varyings());
    if projection {
        source.push_str(
            "    out.dx_card_world = dx_world;
    out.dx_card_uv01 = vec4<f32>(input.uv0, input.uv1);
    out.dx_card_uv23 = vec4<f32>(input.uv2, input.uv3);
",
        );
    }
    source.push_str("    return out;\n}\n");
    source
}

/// Projection fragment stage: the native PROJ reconstruction (terrain depth ->
/// world point -> affine card UV) feeding the translated shader.
fn projection_fragment(interface: &ShaderInterface, object: ObjectRows) -> String {
    use std::fmt::Write;
    let mut source = String::from(
        "struct DxActorDepth { inverse_view_projection: mat4x4<f32>, }
@group(3) @binding(1) var dx_scene_depth: texture_depth_2d;
@group(3) @binding(2) var<uniform> dx_actor_depth: DxActorDepth;
@fragment fn fs_projection(input: DxVsOut) -> @location(0) vec4<f32> {
    let dims_u = textureDimensions(dx_scene_depth, 0);
    let dims = vec2<f32>(f32(dims_u.x), f32(dims_u.y));
    let pixel = clamp(vec2<i32>(input.dx_clip.xy), vec2<i32>(0), vec2<i32>(dims_u) - vec2<i32>(1));
    let depth = textureLoad(dx_scene_depth, pixel, 0);
    let card = input.dx_card_world.xyz;
    let world_dx = dpdx(card);
    let world_dy = dpdy(card);
    let uv01_dx = dpdx(input.dx_card_uv01);
    let uv01_dy = dpdy(input.dx_card_uv01);
    let uv23_dx = dpdx(input.dx_card_uv23);
    let uv23_dy = dpdy(input.dx_card_uv23);
    if (depth >= 0.999999) {
        discard;
    }
    let screen = input.dx_clip.xy / max(dims, vec2<f32>(1.0));
    let h = dx_actor_depth.inverse_view_projection
        * vec4<f32>(screen.x * 2.0 - 1.0, 1.0 - screen.y * 2.0, depth, 1.0);
    if (abs(h.w) <= 0.000001) {
        discard;
    }
    let ground = h.xyz / h.w;
    let delta = ground - card;
    let gxx = dot(world_dx, world_dx);
    let gxy = dot(world_dx, world_dy);
    let gyy = dot(world_dy, world_dy);
    let det = gxx * gyy - gxy * gxy;
    if (abs(det) <= 0.00000001) {
        discard;
    }
    let rx = dot(delta, world_dx);
    let ry = dot(delta, world_dy);
    let ox = (rx * gyy - ry * gxy) / det;
    let oy = (gxx * ry - gxy * rx) / det;
    let uv01 = input.dx_card_uv01 + uv01_dx * ox + uv01_dy * oy;
    let uv23 = input.dx_card_uv23 + uv23_dx * ox + uv23_dy * oy;
    var ps: PsIn;
",
    );
    if let Some(slot) = interface.position_input {
        let _ = writeln!(source, "    ps.v{slot} = input.dx_clip;");
    }
    for (register, _, _) in &interface.inputs {
        let value = match register {
            1 => "vec4<f32>(ground, input.dx_v1.w)".to_owned(),
            3 => "vec4<f32>(uv01.x, uv01.z, uv01.y, uv01.w)".to_owned(),
            7 => "vec4<f32>(uv23.x, uv23.z, uv23.y, uv23.w)".to_owned(),
            other => format!("input.dx_v{other}"),
        };
        let _ = writeln!(source, "    ps.v{register} = {value};");
    }
    source.push_str(&object.read_varyings("input."));
    source.push_str("    return dx_fs_main(ps).o0;\n}\n");
    source
}

/// Particle stages: `vs_particle` (made an ordinary function) supplies the
/// card; the fragment wrapper applies the particle pass's manual depth test
/// and soft-depth fade around the translated `fs_main`.
fn particle_stages(interface: &ShaderInterface) -> String {
    use std::fmt::Write;
    // fs_particle (the file's last function) is not needed here; cut it so
    // its entry-point attributes do not survive in an ordinary function.
    let particle = include_str!("particle.wgsl");
    let particle = particle
        .find("@fragment fn fs_particle(")
        .map_or(particle, |end| &particle[..end]);
    let mut source = particle.replace("@vertex fn vs_particle(", "fn vs_particle(");
    source.push_str(
        "
override dx_additive: bool = false;
struct DxPOut {
    @builtin(position) dx_clip: vec4<f32>,
    @location(0) dx_world: vec4<f32>,
",
    );
    for (register, _, mode) in &interface.inputs {
        let _ = writeln!(
            source,
            "    @location({register}){} dx_v{register}: vec4<f32>,",
            interpolation_attribute(*mode)
        );
    }
    source.push_str(
        "}
@vertex fn vs_dxbc(input: ParticleInstanceIn) -> DxPOut {
    let dx_particle = vs_particle(input);
    let dx_uv = rail_particle_uv(dx_particle);
    var out: DxPOut;
    out.dx_clip = dx_particle.clip;
    out.dx_world = vec4<f32>(dx_particle.world, 1.0);
",
    );
    for (register, _, _) in &interface.inputs {
        let _ = writeln!(source, "    out.dx_v{register} = {};", interpolant(Kind::Particle, *register));
    }
    source.push_str(
        "    return out;
}
@fragment fn fs_dxbc(input: DxPOut) -> @location(0) vec4<f32> {
    var probe: ParticleOut;
    probe.clip = input.dx_clip;
    probe.world = input.dx_world.xyz;
    let fade = particle_soft_depth_fade(probe);
    var ps: PsIn;
",
    );
    if let Some(slot) = interface.position_input {
        let _ = writeln!(source, "    ps.v{slot} = input.dx_clip;");
    }
    for (register, _, _) in &interface.inputs {
        let _ = writeln!(source, "    ps.v{register} = input.dx_v{register};");
    }
    source.push_str(
        "    var color = dx_fs_main(ps).o0;
    color.a = color.a * fade;
    if (dx_additive) {
        color = vec4<f32>(color.rgb * fade, color.a);
    }
    return color;
}
",
    );
    source
}

/// Complete WGSL module (translated pixel shader + our vertex stage).
fn shader_source(
    kind: Kind,
    dxbc_bytes: &[u8],
    object: ObjectRows,
) -> Result<(String, ShaderInterface), String> {
    const ENTRY: &str = "@fragment fn fs_main(input: PsIn) -> PsOut {\n";
    const FUNCTION: &str = "fn dx_fs_main(input: PsIn) -> PsOut {\n";
    let translated = dxbc::translate_pixel_shader(dxbc_bytes, &kind.binding_plan())
        .map_err(|error| error.to_string())?;
    let interface = translated.interface;
    // Nothing to replace in a shader that reads no material constants.
    let object = if interface.constant_buffers.iter().any(|(slot, _)| *slot == 0) {
        object
    } else {
        ObjectRows::default()
    };
    let pixel = if object.any() {
        object.route(&translated.wgsl)
    } else {
        translated.wgsl
    };
    if !pixel.contains(ENTRY) {
        return Err("entry point of the translated shader".into());
    }
    // The translator's `diagnostic` directive must stay first in the module.
    let source = match kind {
        Kind::Mesh => {
            let pixel = if object.any() {
                let entry = format!(
                    "@fragment fn fs_main(input: PsIn, {}) -> PsOut {{\n{}",
                    object.varyings().join(", "),
                    object.read_varyings("")
                );
                pixel.replace(ENTRY, &entry)
            } else {
                pixel
            };
            format!("{pixel}\n{}", mesh_vertex_shader(&interface, false, object))
        }
        Kind::Projection => format!(
            "{}\n{}\n{}",
            pixel.replace(ENTRY, FUNCTION),
            mesh_vertex_shader(&interface, true, object),
            projection_fragment(&interface, object)
        ),
        Kind::Particle => format!("{}\n{}", pixel.replace(ENTRY, FUNCTION), particle_stages(&interface)),
    };
    Ok((source, interface))
}

fn poll_ready<F: std::future::Future>(future: F) -> Option<F::Output> {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match future.as_mut().poll(&mut context) {
        std::task::Poll::Ready(value) => Some(value),
        std::task::Poll::Pending => None,
    }
}

impl Context {
    fn shader(
        &self,
        device: &wgpu::Device,
        cache: &ShaderCache,
        kind: Kind,
        group: usize,
        pixel_shader: usize,
        object: ObjectRows,
    ) -> Option<Arc<ShaderEntry>> {
        let mut shaders = self.shaders.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entry) = shaders.get(&(kind, group, pixel_shader, object)) {
            return entry.clone();
        }
        let entry = match self.build_shader(device, cache, kind, group, pixel_shader, object) {
            Ok(entry) => Some(Arc::new(entry)),
            Err(error) => {
                crate::write_runtime_log(&format!(
                    "gpu: retail shader unavailable kind={kind:?} group={group} ps={pixel_shader}: {error}"
                ));
                None
            }
        };
        shaders.insert((kind, group, pixel_shader, object), entry.clone());
        entry
    }

    fn build_shader(
        &self,
        device: &wgpu::Device,
        cache: &ShaderCache,
        kind: Kind,
        group: usize,
        pixel_shader: usize,
        object: ObjectRows,
    ) -> Result<ShaderEntry, String> {
        let dxbc_bytes = cache
            .pixel_shader(group, pixel_shader)
            .map_err(|error| error.to_string())?;
        let translated = dxbc::translate_pixel_shader(&dxbc_bytes, &kind.binding_plan())
            .map_err(|error| error.to_string())?;
        if !layout_known(kind, group, &translated.interface) {
            return Err("interpolant layout of a lit graph".into());
        }
        let (source, interface) = shader_source(kind, &dxbc_bytes, object)?;
        let limits = device.limits();
        let extra_textures = match kind {
            Kind::Mesh => CAMERA_LAYOUT_TEXTURES,
            Kind::Projection => CAMERA_LAYOUT_TEXTURES + 1,
            // particle.wgsl group 3 scene depth
            Kind::Particle => CAMERA_LAYOUT_TEXTURES + 1,
        };
        if interface.resources.len() as u32 + extra_textures > limits.max_sampled_textures_per_shader_stage
            || interface.samplers.len() as u32 + CAMERA_LAYOUT_SAMPLERS
                > limits.max_samplers_per_shader_stage
        {
            return Err(format!(
                "{} textures / {} samplers exceed the device limits",
                interface.resources.len(),
                interface.samplers.len()
            ));
        }
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Retail MADD shader"),
            source: wgpu::ShaderSource::Wgsl(source.as_str().into()),
        });
        if let Some(Some(error)) = poll_ready(device.pop_error_scope()) {
            let dump = std::env::temp_dir().join(format!("dxbc_{kind:?}_{group}_{pixel_shader}.wgsl"));
            let _ = std::fs::write(&dump, &source);
            return Err(format!("shader module ({}): {error:?}", dump.display()));
        }
        let mut entries = Vec::new();
        if kind == Kind::Particle {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: PARTICLE_EMITTER_BINDING,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            });
        }
        for (slot, _) in &interface.constant_buffers {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: kind.constant_base() + slot,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            });
        }
        for (slot, resource, compare) in &interface.resources {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: kind.texture_base() + slot,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: if *compare {
                        wgpu::TextureSampleType::Depth
                    } else {
                        wgpu::TextureSampleType::Float { filterable: true }
                    },
                    view_dimension: match resource {
                        ResourceKind::Texture2D => wgpu::TextureViewDimension::D2,
                        ResourceKind::TextureCube => wgpu::TextureViewDimension::Cube,
                        ResourceKind::Texture3D => wgpu::TextureViewDimension::D3,
                    },
                    multisampled: false,
                },
                count: None,
            });
        }
        for (slot, compare) in &interface.samplers {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: kind.sampler_base() + slot,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(if *compare {
                    wgpu::SamplerBindingType::Comparison
                } else {
                    wgpu::SamplerBindingType::Filtering
                }),
                count: None,
            });
        }
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Retail MADD material layout"),
            entries: &entries,
        });
        let pipeline_layout = match kind {
            Kind::Mesh => device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Retail MADD mesh pipeline layout"),
                bind_group_layouts: &[&self.camera_layout, &bind_layout, &self.skin_layout],
                push_constant_ranges: &[],
            }),
            Kind::Projection => device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Retail MADD projection pipeline layout"),
                bind_group_layouts: &[
                    &self.camera_layout,
                    &bind_layout,
                    &self.skin_layout,
                    &self.projection_depth_layout,
                ],
                push_constant_ranges: &[],
            }),
            Kind::Particle => device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Retail MADD particle pipeline layout"),
                bind_group_layouts: &[
                    &self.camera_layout,
                    &bind_layout,
                    &self.skin_layout,
                    &self.particle_depth_layout,
                ],
                push_constant_ranges: &[],
            }),
        };
        Ok(ShaderEntry {
            kind,
            module,
            bind_layout,
            pipeline_layout,
            interface,
        })
    }

    fn pipeline(
        &self,
        device: &wgpu::Device,
        shader: &ShaderEntry,
        key: PipelineKey,
        blend: Option<wgpu::BlendState>,
        vertex_layouts: &[wgpu::VertexBufferLayout<'_>],
    ) -> Option<Arc<wgpu::RenderPipeline>> {
        let mut pipelines = self.pipelines.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(pipeline) = pipelines.get(&key) {
            return pipeline.clone();
        }
        // ONE/ONE output carries the fade in RGB (alpha does not reach it).
        let additive = blend.is_some_and(|blend| {
            blend.color.src_factor == wgpu::BlendFactor::One
                && blend.color.dst_factor == wgpu::BlendFactor::One
        });
        let particle = shader.kind == Kind::Particle;
        let projection = shader.kind == Kind::Projection;
        // `dx_additive` only exists in particle modules.
        let constants: &[(&str, f64)] = if particle && additive {
            &[("dx_additive", 1.0)]
        } else {
            &[]
        };
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(if particle {
                "Retail MADD particle pipeline"
            } else {
                "Retail MADD mesh pipeline"
            }),
            layout: Some(&shader.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader.module,
                entry_point: Some(if particle { "vs_dxbc" } else { "vs_main" }),
                buffers: vertex_layouts,
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants,
                    ..Default::default()
                },
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader.module,
                entry_point: Some(if particle {
                    "fs_dxbc"
                } else if projection {
                    "fs_projection"
                } else {
                    "fs_main"
                }),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.color_format,
                    blend,
                    // Retail world-particle pipelines write RGB only.
                    write_mask: if particle {
                        wgpu::ColorWrites::COLOR
                    } else {
                        wgpu::ColorWrites::ALL
                    },
                })],
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants,
                    ..Default::default()
                },
            }),
            primitive: wgpu::PrimitiveState {
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: (key.culled && !projection).then_some(wgpu::Face::Back),
                ..Default::default()
            },
            // The particle pass tests the scene depth in WGSL instead.
            // The projection pass samples the scene depth instead of testing it.
            depth_stencil: (!particle && !projection).then_some(wgpu::DepthStencilState {
                format: self.depth_format,
                depth_write_enabled: key.depth_write,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let pipeline = match poll_ready(device.pop_error_scope()) {
            Some(Some(error)) => {
                crate::write_runtime_log(&format!(
                    "gpu: retail shader pipeline group={} ps={} failed: {error}",
                    key.group, key.pixel_shader
                ));
                None
            }
            _ => Some(Arc::new(pipeline)),
        };
        pipelines.insert(key, pipeline.clone());
        pipeline
    }
}

/// Render state of the submesh / emitter the material is drawn on.
pub(crate) struct DrawState<'a> {
    pub kind: Kind,
    pub blend_mode: u8,
    pub blend: Option<wgpu::BlendState>,
    pub culled: bool,
    pub depth_write: bool,
    pub vertex_layouts: &'a [wgpu::VertexBufferLayout<'a>],
    /// Particle emitter uniform (`Kind::Particle` only).
    pub emitter: Option<&'a wgpu::Buffer>,
    pub material_slot: u16,
}

/// Build the retail-shader draw state of a family-12 material, or `None` when
/// the material has no usable shader-cache entry (it then keeps the native
/// path).
/// The first shader group with a usable plan and shader for `kind`.
fn select(
    device: &wgpu::Device,
    cache: &ShaderCache,
    context: &Context,
    material: &MaterialAsset,
    kind: Kind,
) -> Option<(dxbc_material::DxbcMaterialPlan, Arc<ShaderEntry>)> {
    for &group in groups(kind) {
        match dxbc_material::plan(cache, group, material) {
            Ok(Some(plan)) if !plan.team_color && !plan.distortion => {
                let object = ObjectRows::of(kind, &plan.system);
                if let Some(shader) = context.shader(device, cache, kind, group, plan.pixel_shader, object) {
                    return Some((plan, shader));
                }
            }
            Ok(_) => {}
            Err(error) => {
                crate::write_runtime_log(&format!("gpu: retail shader plan failed: {error}"));
            }
        }
    }
    None
}

/// `texture(path, cube)` loads a material resource as a 2D or cube texture.
pub(crate) fn prepare_draw(
    device: &wgpu::Device,
    material: &MaterialAsset,
    state: &DrawState<'_>,
    mut texture: impl FnMut(&str, bool) -> Option<Arc<wgpu::TextureView>>,
) -> Option<DxbcDraw> {
    if material.source_family != 12 {
        return None;
    }
    let cache = dxbc_material::installed_shader_cache()?;
    let context = context()?;
    let kind = state.kind;
    if kind == Kind::Particle && state.emitter.is_none() {
        return None;
    }
    let (plan, shader) = select(device, &cache, &context, material, kind)?;
    let interface = &shader.interface;
    if interface
        .constant_buffers
        .iter()
        .any(|(slot, count)| *slot != 0 && u64::from(*count) * 16 > FRAME_BYTES)
    {
        crate::write_runtime_log("gpu: retail shader frame buffer too small");
        return None;
    }
    let cb0_bytes = interface
        .constant_buffers
        .iter()
        .find(|(slot, _)| *slot == 0)
        .map_or(16, |(_, count)| *count as usize * 16);
    let mut base = plan.constants.clone();
    base.resize(base.len().max(cb0_bytes).next_multiple_of(16).max(16), 0);
    for binding in &plan.texture_sizes {
        let cube = interface.resources.iter().any(|(slot, resource, _)| {
            matches!(resource, ResourceKind::TextureCube)
                && plan.textures.iter().any(|(texture_slot, source)| {
                    texture_slot == slot
                        && matches!(source, TextureSource::Resource(path) if Some(path) == binding.texture.as_ref())
                })
        });
        let size = binding
            .texture
            .as_ref()
            .and_then(|path| texture(path, cube))
            .map_or((1, 1), |view| (view.texture().width(), view.texture().height()));
        put(
            &mut base,
            binding.offset as usize,
            binding.size as usize,
            &dxbc_material::texture_size_constant(size.0, size.1),
        );
    }
    let mut initial = base.clone();
    if let Some(frame) = *FRAME.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) {
        apply_system(&mut initial, &plan.system, &frame);
    }
    use wgpu::util::DeviceExt;
    let constants = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Retail MADD material constants"),
        contents: &initial,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let source_of = |slot: u32| {
        plan.textures
            .iter()
            .find(|(texture_slot, _)| *texture_slot == slot)
            .map(|(_, source)| source)
    };
    let shadow = SCENE_SHADOW
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let mut views: Vec<(u32, Arc<wgpu::TextureView>)> = Vec::new();
    for (slot, resource, compare) in &interface.resources {
        let loaded = match (source_of(*slot), resource, compare) {
            (Some(TextureSource::Resource(path)), ResourceKind::Texture2D, false) => texture(path, false),
            (Some(TextureSource::Resource(path)), ResourceKind::TextureCube, false) => texture(path, true),
            (Some(TextureSource::ShadowMap), ResourceKind::Texture2D, true) => {
                shadow.clone().map(Arc::new)
            }
            _ => None,
        };
        if let Some(view) = loaded {
            views.push((*slot, view));
        }
    }
    let mut entries = Vec::new();
    if let (Kind::Particle, Some(emitter)) = (kind, state.emitter) {
        entries.push(wgpu::BindGroupEntry {
            binding: PARTICLE_EMITTER_BINDING,
            resource: emitter.as_entire_binding(),
        });
    }
    for (slot, _) in &interface.constant_buffers {
        entries.push(wgpu::BindGroupEntry {
            binding: kind.constant_base() + slot,
            resource: if *slot == 0 {
                constants.as_entire_binding()
            } else {
                context.frame.as_entire_binding()
            },
        });
    }
    for (slot, resource, compare) in &interface.resources {
        let view = views
            .iter()
            .find(|(view_slot, _)| view_slot == slot)
            .map(|(_, view)| view.as_ref())
            .unwrap_or_else(|| match (resource, compare, source_of(*slot)) {
                (_, true, _) => &context.depth,
                (ResourceKind::TextureCube, _, _) => &context.white_cube,
                (ResourceKind::Texture3D, _, _) => &context.white_3d,
                (_, _, Some(TextureSource::Black)) => &context.black,
                _ => &context.white,
            });
        entries.push(wgpu::BindGroupEntry {
            binding: kind.texture_base() + slot,
            resource: wgpu::BindingResource::TextureView(view),
        });
    }
    for (slot, compare) in &interface.samplers {
        entries.push(wgpu::BindGroupEntry {
            binding: kind.sampler_base() + slot,
            resource: wgpu::BindingResource::Sampler(if *compare {
                &context.comparison_sampler
            } else {
                &context.sampler
            }),
        });
    }
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Retail MADD material"),
        layout: &shader.bind_layout,
        entries: &entries,
    });
    let key = PipelineKey {
        kind,
        group: plan.group,
        pixel_shader: plan.pixel_shader,
        object: ObjectRows::of(kind, &plan.system),
        blend_mode: state.blend_mode,
        culled: state.culled,
        depth_write: state.depth_write,
    };
    let pipeline = context.pipeline(device, &shader, key, state.blend, state.vertex_layouts)?;
    let name = dxbc_material::MaddIdentity::split(&material.graph_data)
        .map(|(identity, _)| identity.name)
        .unwrap_or_default();
    if !plan.unknown.is_empty() {
        crate::write_runtime_log(&format!(
            "gpu: retail shader material={name} unconverted parameters={:?}",
            plan.unknown
        ));
    }
    Some(DxbcDraw {
        pipeline,
        bind_group,
        constants,
        base: base.into(),
        animation: plan.animation.into(),
        system: plan.system.into(),
        material_slot: state.material_slot,
        label: format!("{name} g{} ps{}", plan.group, plan.pixel_shader).into(),
    })
}

/// Constant bytes for this frame: engine values plus the current animation
/// values (`value(target, binding)` samples the binding's track, if any).
/// `None` when nothing in the buffer changes per frame.
pub(crate) fn frame_constants(
    draw: &DxbcDraw,
    mut value: impl FnMut(u32, &AnimationBinding) -> Option<[f32; 4]>,
) -> Option<Vec<u8>> {
    let values = draw
        .animation
        .iter()
        .filter(|binding| (binding.slot as usize) < dxbc_material::DXBC_MAX_ANIMATED)
        .filter_map(|binding| {
            let target =
                dxbc_material::animation_target(u32::from(draw.material_slot), binding.slot as usize);
            value(target, binding).map(|value| (binding, value))
        })
        .collect::<Vec<_>>();
    if values.is_empty() && draw.system.is_empty() {
        return None;
    }
    let mut bytes = draw.base.to_vec();
    if let Some(frame) = *FRAME.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) {
        apply_system(&mut bytes, &draw.system, &frame);
    }
    dxbc_material::apply_animation(&mut bytes, &values);
    Some(bytes)
}

/// Whether `material` has a retail shader this module can draw as `kind`
/// (compiles and caches it).
pub(crate) fn usable(device: &wgpu::Device, material: &MaterialAsset, kind: Kind) -> bool {
    if material.source_family != 12 {
        return false;
    }
    let (Some(cache), Some(context)) = (dxbc_material::installed_shader_cache(), context()) else {
        return false;
    };
    select(device, &cache, &context, material, kind).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga;

    const LIT: ObjectRows = ObjectRows { directional: Some(2), ambient: Some(8), specular: None, fresnel: [None; 4] };

    #[test]
    fn light_rows_replace_only_the_light() {
        let source = LIT.route("a = cb0.v[2].xyz + cb0.v[(i32(r[1].x) + 3)].w; cb1.v[2]");
        assert!(source.starts_with("a = dx_cb0(2).xyz + dx_cb0((i32(r[1].x) + 3)).w; cb1.v[2]"));
        for case in [
            "case 2: { return vec4<u32>(bitcast<vec3<u32>>(dx_light.directional[0]), value.w); }",
            "case 4: { return vec4<u32>(bitcast<vec3<u32>>(dx_light.directional[1]), value.w); }",
            "case 6: { return vec4<u32>(bitcast<vec3<u32>>(dx_light.directional[2]), value.w); }",
            "case 8: { return vec4<u32>(bitcast<vec3<u32>>(dx_light.ambient), value.w); }",
        ] {
            assert!(source.contains(case), "{case}");
        }
        assert_eq!(source.matches("case ").count(), 4);
        assert!(!source.contains("dx_axes"));
    }

    #[test]
    fn light_rows_come_from_the_shader_bindings() {
        let system = |offset, value| SystemBinding { offset, size: 16, value };
        let bindings = [
            system(32, SystemValue::DirectionalLights),
            system(128, SystemValue::AmbientLight),
            system(144, SystemValue::EyePos),
        ];
        assert_eq!(ObjectRows::of(Kind::Mesh, &bindings), LIT);
        assert!(!ObjectRows::of(Kind::Particle, &bindings).any());
        assert!(!ObjectRows::of(Kind::Mesh, &bindings[2..]).any());
    }

    #[test]
    fn local_fresnel_rows_take_the_axes_of_the_object() {
        let rows = ObjectRows { fresnel: [Some(3), Some(8), None, None], ..Default::default() };
        let source = rows.route("a = cb0.v[4];");
        assert!(source.starts_with("a = dx_cb0(4);"));
        assert!(source.contains("case 4: { return dx_local_fresnel(3, 1); }"));
        assert!(source.contains("case 10: { return dx_local_fresnel(8, 2); }"));
        assert!(!source.contains("dx_light"));
        assert_eq!(rows.varyings().len(), 3);
        assert_eq!(LIT.varyings().len(), 1);
    }

    /// Every pixel shader of the cache our vertex stage can feed, with the
    /// rows of the object in place of its constants.
    #[test]
    #[ignore = "requires shadercache_dx11.bin via TANK_FIELD_TEST_SHADER_CACHE"]
    fn every_lit_shader_of_the_cache_is_valid() {
        let path = std::env::var("TANK_FIELD_TEST_SHADER_CACHE").expect("TANK_FIELD_TEST_SHADER_CACHE");
        let cache = ShaderCache::parse(std::fs::read(path).unwrap()).unwrap();
        let lit = ObjectRows { specular: Some(9), fresnel: [Some(10), None, None, None], ..LIT };
        let jobs: Vec<(Kind, usize, usize)> = [Kind::Mesh, Kind::Projection]
            .into_iter()
            .flat_map(|kind| groups(kind).iter().map(move |&group| (kind, group)))
            .flat_map(|(kind, group)| {
                (0..cache.groups[group].pixel_count as usize).map(move |shader| (kind, group, shader))
            })
            .collect();
        let checked = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for part in jobs.chunks(jobs.len().div_ceil(8)) {
                let (cache, checked) = (&cache, &checked);
                scope.spawn(move || {
                    for &(kind, group, shader) in part {
                        let Ok(bytes) = cache.pixel_shader(group, shader) else { continue };
                        let Ok((source, interface)) = shader_source(kind, &bytes, lit) else { continue };
                        if !layout_known(kind, group, &interface) {
                            continue;
                        }
                        let module = naga::front::wgsl::parse_str(&source)
                            .unwrap_or_else(|error| panic!("{kind:?} {group}/{shader}: {}", error.emit_to_string(&source)));
                        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
                            .validate(&module)
                            .unwrap_or_else(|error| panic!("{kind:?} {group}/{shader}: {error:?}"));
                        checked.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                });
            }
        });
        eprintln!("checked {} of {} shaders", checked.load(std::sync::atomic::Ordering::Relaxed), jobs.len());
        assert!(checked.into_inner() > 0);
    }
}
