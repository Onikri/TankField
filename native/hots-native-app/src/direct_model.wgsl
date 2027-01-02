struct Material {
    // specularity, specular multiplier, cutout, M3 blend mode
    factors: vec4<f32>,
    // diffuse, decal, alpha mask, alpha mask 2
    presence: vec4<f32>,
    // emissive, emissive 2, normal, specular
    presence2: vec4<f32>,
    channels: vec4<f32>,
    channels2: vec4<f32>,
    uv_sets: vec4<f32>,
    uv_sets2: vec4<f32>,
    // base layer op, emissive multiplier, emissive op, emissive2 op
    operations: vec4<f32>,
    // legacy/indexed global uv scale, scalar offset, diffuse-present flag, opacity multiplier
    uv_transform: vec4<f32>,
    // use vertex RGB, use vertex alpha, unshaded, clamp output
    render_flags: vec4<f32>,
    // legacy diffuse copy retained for layout compatibility/debugging
    diffuse_layer: vec4<f32>,
    diffuse_uv: vec4<f32>,
    diffuse_flags: vec4<u32>,
    // x=MAT_.depthBlendFalloff, y=soft-depth enabled, z=depth epsilon,
    // w=light: 0 of the object's origin, 1 per pixel, 2 of the whole map.
    depth_params: vec4<f32>,
    // Native LAYR state for 14 bound semantic slots.
    // layer_params = effective multiply, effective add, mapAlpha, UV angle.
    layer_params: array<vec4<f32>, 14>,
    layer_uv: array<vec4<f32>, 14>,
    layer_meta: array<vec4<u32>, 14>,
    layer_flipbook: array<vec4<u32>, 14>,
    layer_color: array<vec4<f32>, 14>,
    // type, exponent, minimum, maximum offset
    layer_fresnel: array<vec4<f32>, 14>,
    // Compiled retail MADD "Rail" graph (hots_import::rail_material).
    // rail_header[0] = count, flags, diffuse | emissive << 16, alpha;
    // rail_header[1] = alpha-test value, alpha-test threshold.
    rail_header: array<vec4<u32>, 2>,
    rail_code: array<vec4<u32>, 64>,
    rail_consts: array<vec4<f32>, 64>,
};

struct PointLight {
    position_radius: vec4<f32>,
    color_intensity: vec4<f32>,
};

struct SceneLights {
    count: vec4<u32>,
    lights: array<PointLight>,
};

@group(0) @binding(1) var shadow_tex: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
@group(1) @binding(0) var diffuse_tex: texture_2d<f32>;
@group(1) @binding(1) var decal_tex: texture_2d<f32>;
@group(1) @binding(2) var alpha_tex: texture_2d<f32>;
@group(1) @binding(3) var alpha2_tex: texture_2d<f32>;
@group(1) @binding(4) var emissive_tex: texture_2d<f32>;
@group(1) @binding(5) var emissive2_tex: texture_2d<f32>;
@group(1) @binding(6) var normal_tex: texture_2d<f32>;
@group(1) @binding(7) var specular_tex: texture_2d<f32>;
// LAYR owns address mode independently for U and V.  Keep all four native
// sampler combinations: doing fract() in shader before an implicitly-derived
// sample breaks derivatives at every wrap and exposes animated mip seams.
@group(1) @binding(8) var material_sampler: sampler;
@group(1) @binding(9) var<uniform> material: Material;
@group(1) @binding(10) var terrain_mask_0: texture_2d<f32>;
@group(1) @binding(11) var terrain_mask_1: texture_2d<f32>;
@group(1) @binding(12) var environment_tex: texture_cube<f32>;
@group(1) @binding(13) var environment_mask_tex: texture_2d<f32>;
@group(1) @binding(14) var gloss_tex: texture_2d<f32>;
@group(1) @binding(15) var ao_tex: texture_2d<f32>;
@group(1) @binding(16) var lightmap_tex: texture_2d<f32>;
@group(1) @binding(17) var material_sampler_wrap_clamp: sampler;
@group(1) @binding(18) var material_sampler_clamp_wrap: sampler;
@group(1) @binding(19) var material_sampler_clamp: sampler;
@group(2) @binding(0) var<storage, read> bone_palette: array<mat4x4<f32>>;
@group(3) @binding(0) var<storage, read> scene_lights: SceneLights;

struct ActorDepth {
    inverse_view_projection: mat4x4<f32>,
};

// The soft-depth pipeline packs scene depth beside the authored light slab in
// group 3. This stays within WebGPU's four-group adapter limit while the
// ordinary actor entry point continues to use binding 0 only.
@group(3) @binding(1) var actor_scene_depth: texture_depth_2d;
@group(3) @binding(2) var<uniform> actor_depth: ActorDepth;

struct VertexIn {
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
    @location(13) team_color_use: vec4<f32>,
    @location(14) vertex_color: vec4<f32>,
    @location(15) instance_tint: vec4<f32>,
};

struct VertexOut {
    @invariant @builtin(position) clip: vec4<f32>,
    @location(0) uv0: vec2<f32>,
    @location(1) uv1: vec2<f32>,
    @location(2) uv2: vec2<f32>,
    @location(3) uv3: vec2<f32>,
    @location(4) normal: vec3<f32>,
    @location(5) tangent: vec4<f32>,
    @location(6) world: vec3<f32>,
    @location(7) shadow_clip: vec4<f32>,
    @location(8) @interpolate(flat) team_color_use: vec4<f32>,
    @location(9) vertex_color: vec4<f32>,
    @location(10) local: vec3<f32>,
    @location(11) screen_uv: vec2<f32>,
    @location(12) key_half_vector: vec3<f32>,
    @location(13) bitangent: vec3<f32>,
    @location(14) @interpolate(flat) instance_tint: vec4<f32>,
    @location(15) @interpolate(flat) light_weights: vec4<f32>,
};

@vertex fn vs_main(input: VertexIn) -> VertexOut {
    var out: VertexOut;
    let model = mat4x4<f32>(input.model_0, input.model_1, input.model_2, input.model_3);
    let weight_sum = dot(input.bone_weights, vec4<f32>(1.0));
    var skin = mat4x4<f32>(
        vec4<f32>(1.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, 1.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 1.0, 0.0),
        vec4<f32>(0.0, 0.0, 0.0, 1.0),
    );
    if (weight_sum > 0.0001) {
        skin = bone_palette[input.bone_indices.x] * input.bone_weights.x
            + bone_palette[input.bone_indices.y] * input.bone_weights.y
            + bone_palette[input.bone_indices.z] * input.bone_weights.z
            + bone_palette[input.bone_indices.w] * input.bone_weights.w;
        skin = skin * (1.0 / weight_sum);
    }
    let local = skin * vec4<f32>(input.position, 1.0);
    let world = model * local;
    out.clip = camera.view_projection * world;
    out.uv0 = input.uv0;
    out.uv1 = input.uv1;
    out.uv2 = input.uv2;
    out.uv3 = input.uv3;
    let world_normal = normalize((model * skin * vec4<f32>(input.normal, 0.0)).xyz);
    let world_tangent = normalize((model * skin * vec4<f32>(input.tangent.xyz, 0.0)).xyz);
    out.normal = world_normal;
    out.tangent = vec4<f32>(world_tangent, input.tangent.w);
    out.bitangent = cross(world_normal, world_tangent) * input.tangent.w;
    out.world = world.xyz;
    out.local = local.xyz;
    out.shadow_clip = camera.light_view_projection * world;
    out.team_color_use = input.team_color_use;
    out.vertex_color = input.vertex_color;
    out.instance_tint = input.instance_tint;
    out.light_weights = object_region_weights(input.model_3.xyz);
    let vertex_view = normalize(camera.camera_position.xyz - world.xyz);
    let vertex_key_light = normalize(camera.directional_directions[0].xyz);
    out.key_half_vector = normalize(vertex_view + vertex_key_light);
    let inv_w = 1.0 / max(abs(out.clip.w), 0.00001);
    out.screen_uv = vec2<f32>(out.clip.x * inv_w * 0.5 + 0.5, 0.5 - out.clip.y * inv_w * 0.5);
    return out;
}

fn retail_shadow_rotation(shadow_uv: vec2<f32>) -> vec2<f32> {
    // Retail binds a 64x64 jitter/rotation texture for the six comparison
    // taps. Until its exact generated payload is recreated, anchor the
    // equivalent 64x64 rotation field to SHADOW SPACE, not screen space.
    // 4.8.2 anchored it to screen pixels, so camera motion slid a different
    // kernel over the same world point and looked like low-resolution flicker.
    let cell = floor(clamp(shadow_uv, vec2<f32>(0.0), vec2<f32>(0.999999)) * 64.0);
    let noise = fract(sin(dot(cell, vec2<f32>(12.9898, 78.233))) * 43758.5453);
    let angle = noise * 6.28318530718;
    return vec2<f32>(cos(angle), sin(angle));
}

fn rotate_shadow_offset(value: vec2<f32>, rotation: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(
        value.x * rotation.x - value.y * rotation.y,
        value.x * rotation.y + value.y * rotation.x,
    );
}

fn shadow_amount(light_clip: vec4<f32>) -> f32 {
    let projected = light_clip.xyz / max(light_clip.w, 0.0001);
    let uv = vec2<f32>(projected.x * 0.5 + 0.5, 1.0 - (projected.y * 0.5 + 0.5));
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || projected.z <= 0.0 || projected.z >= 1.0) {
        return 0.0;
    }

    // Retail runtime capture: R16 2048x2048 comparison texture, six
    // SAMPLE_C_LZ taps and a 64x64 per-frame rotation/noise input.
    let texel = vec2<f32>(1.0 / 2048.0);
    let rotation = retail_shadow_rotation(uv);
    let offsets = array<vec2<f32>, 6>(
        vec2<f32>(-0.326212, -0.405810),
        vec2<f32>(-0.840144, -0.073580),
        vec2<f32>(-0.695914,  0.457137),
        vec2<f32>(-0.203345,  0.620716),
        vec2<f32>( 0.962340, -0.194983),
        vec2<f32>( 0.473434, -0.480026),
    );

    var lit = 0.0;
    for (var index = 0u; index < 6u; index = index + 1u) {
        let offset = rotate_shadow_offset(offsets[index], rotation);
        lit += textureSampleCompare(
            shadow_tex,
            shadow_sampler,
            uv + offset * texel * 2.0,
            projected.z,
        );
    }
    return 1.0 - lit / 6.0;
}

// Runtime v0.4 proves the material SRVs and final RTV are ordinary UNORM.
// Keep authored texture values in the same shader space as retail; do not add
// an implicit sRGB decode/encode around the material lighting path.
fn linear_to_authored(color: vec3<f32>) -> vec3<f32> {
    return color;
}

fn authored_to_linear(color: vec3<f32>) -> vec3<f32> {
    return color;
}

fn reflected_uv(input: VertexOut, normal: vec3<f32>) -> vec2<f32> {
    let view = normalize(camera.camera_position.xyz - input.world);
    let r = normalize(reflect(-view, normal));
    let u = atan2(r.z, r.x) * (1.0 / 6.28318530718) + 0.5;
    let v = asin(clamp(r.y, -1.0, 1.0)) * (1.0 / 3.14159265359) + 0.5;
    return vec2<f32>(u, 1.0 - v);
}

fn renderer_to_hots_direction(v: vec3<f32>) -> vec3<f32> {
    // Native renderer basis = (HotS X, HotS Z, -HotS Y).
    return vec3<f32>(v.x, -v.z, v.y);
}

fn retail_environment_transform(v_renderer: vec3<f32>) -> vec3<f32> {
    // PSMaterial.fx:
    // mul(p_mEnvironmentMapTransform, float4(v, 1.0)).xyz
    // Do not drop the authored translation terms: retail explicitly uses w=1
    // for both the normal and EyeToVertex vectors.
    let h = vec4<f32>(renderer_to_hots_direction(v_renderer), 1.0);
    return vec3<f32>(
        dot(camera.environment_map_transform[0], h),
        dot(camera.environment_map_transform[1], h),
        dot(camera.environment_map_transform[2], h),
    );
}

fn environment_cube_direction(input: VertexOut, normal: vec3<f32>) -> vec3<f32> {
    let transformed_normal = retail_environment_transform(normal);
    let eye_to_vertex = input.world - camera.camera_position.xyz;
    let transformed_eye_to_vertex = retail_environment_transform(eye_to_vertex);
    let mapping = material.layer_meta[8].y;

    // MaterialDefines.fx:
    // 2 = UVMAP_REFLECT_CUBICENVIO
    // 7 = UVMAP_CUBICENVIO
    if (mapping == 7u) {
        return normalize(transformed_normal);
    }
    // 3 = UVMAP_REFLECT_SPHERICALENVIO
    // 8 = UVMAP_SPHERICALENVIO
    // The texture of these is a flat one; every face of the cube holds it. PSUVMapping.fx, GenSphericalEnvio, tells
    // where in it to look, the direction is the one that hits that place of the +X face.
    if (mapping == 3u || mapping == 8u) {
        var lookup = transformed_normal;
        if (mapping == 3u) {
            lookup = normalize(transformed_eye_to_vertex
                - 2.0 * dot(transformed_eye_to_vertex, transformed_normal) * transformed_normal);
        }
        return vec3<f32>(1.0, lookup.z, -lookup.x);
    }

    // GenCubicEnvio(..., reflect=true), used by essentially every Cursed
    // Hollow standard material (145/147 Environment layers use mapping 2).
    return normalize(
        transformed_eye_to_vertex
        - 2.0 * dot(transformed_eye_to_vertex, transformed_normal)
            * transformed_normal
    );
}

fn triplanar_uv(position: vec3<f32>, normal: vec3<f32>) -> vec2<f32> {
    let n = abs(normal);
    if (n.x >= n.y && n.x >= n.z) {
        return position.zy;
    }
    if (n.y >= n.z) {
        return position.xz;
    }
    return position.xy;
}

// M3 LAYR UV source values are semantic modes, not consecutive UV indices.
// ExplicitUV0=0, ExplicitUV1=1, ReflectCubic=2, ReflectSpherical=3,
// PlanarLocalZ=4, PlanarWorldZ=5, ParticleFlipbook=6, Cubic/Spherical
// env=7/8, ExplicitUV2=9, ExplicitUV3=10, planar X/Y=11..14,
// ScreenSpace=15 and triplanar modes=16..18.
fn raw_layer_uv(input: VertexOut, source: u32, normal: vec3<f32>) -> vec2<f32> {
    if (source == 1u) { return input.uv1; }
    if (source == 9u) { return input.uv2; }
    if (source == 10u) { return input.uv3; }
    if (source == 2u || source == 3u || source == 7u || source == 8u) {
        return reflected_uv(input, normal);
    }
    // VSUVMapping.fx operates in HotS' original Z-up basis. Renderer vectors
    // are (x, z, -y), so convert back before selecting the authored plane.
    let local_hots = vec3<f32>(input.local.x, -input.local.z, input.local.y);
    let world_hots = vec3<f32>(input.world.x, -input.world.z, input.world.y);
    if (source == 4u) {
        let projected = local_hots.xy * 0.09375;
        return vec2<f32>(projected.x, 1.0 - projected.y);
    }
    if (source == 5u) {
        let projected = world_hots.xy * camera.terrain_uv_mapping.xy
            + camera.terrain_uv_mapping.zw;
        return vec2<f32>(projected.x, 1.0 - projected.y);
    }
    if (source == 11u) {
        let projected = local_hots.yz * 0.09375;
        return vec2<f32>(projected.x, 1.0 - projected.y);
    }
    if (source == 12u) {
        let projected = local_hots.xz * 0.09375;
        return vec2<f32>(projected.x, 1.0 - projected.y);
    }
    if (source == 13u) {
        let projected = world_hots.yz * camera.terrain_uv_mapping.xy
            + camera.terrain_uv_mapping.zw;
        return vec2<f32>(projected.x, 1.0 - projected.y);
    }
    if (source == 14u) {
        let projected = world_hots.xz * camera.terrain_uv_mapping.xy
            + camera.terrain_uv_mapping.zw;
        return vec2<f32>(projected.x, 1.0 - projected.y);
    }
    if (source == 15u) { return input.screen_uv; }
    if (source == 16u) { return triplanar_uv(input.local, normal); }
    if (source == 17u) { return triplanar_uv(input.world, normal); }
    if (source == 18u) { return input.world.xz; }
    // source 6 is particle flipbook. A mesh LAYR using it still needs a stable
    // base UV; the authored layer flipbook below provides its atlas animation.
    return input.uv0;
}

fn flipbook_uv(local_uv: vec2<f32>, rows: u32, columns: u32, frame_value: u32) -> vec2<f32> {
    let safe_rows = max(rows, 1u);
    let safe_columns = max(columns, 1u);
    let count = max(safe_rows * safe_columns, 1u);
    let frame = frame_value % count;
    let x = frame % safe_columns;
    let y = frame / safe_columns;
    let cell = vec2<f32>(1.0 / f32(safe_columns), 1.0 / f32(safe_rows));
    return (vec2<f32>(f32(x), f32(y)) + local_uv) * cell;
}

// Where a layer looks into its texture. A layer of a LAYR (p_mUVTransform): the offset is taken away first, then the
// turn, then the tiling. The matrices of the game's captured frames say so, for turned and stretched layers too.
// A compiled graph (MADD) has the tiling first and the offset last, see `uv_rows` of the importer.
const LAYER_OF_GRAPH: u32 = 0x80000000u;

fn move_layer_uv(uv: vec2<f32>, offset_tiling: vec4<f32>, angle: f32, flags: u32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    if ((flags & LAYER_OF_GRAPH) != 0u) {
        let p = (uv - vec2<f32>(0.5)) * offset_tiling.zw;
        return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y) + vec2<f32>(0.5) - offset_tiling.xy;
    }
    let p = uv - vec2<f32>(0.5) - offset_tiling.xy;
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y) * offset_tiling.zw + vec2<f32>(0.5);
}

fn layer_uv_for(input: VertexOut, slot: u32, normal: vec3<f32>) -> vec2<f32> {
    let layer_meta_value = material.layer_meta[slot];
    var uv = raw_layer_uv(input, layer_meta_value.y, normal);
    uv = uv * material.uv_transform.x + vec2<f32>(material.uv_transform.y);
    let authored = material.layer_uv[slot];
    let params = material.layer_params[slot];
    uv = move_layer_uv(uv, authored, params.w, layer_meta_value.x);

    let flip = material.layer_flipbook[slot];
    if (flip.x > 1u || flip.y > 1u) {
        // LAYR's default frame is an animatable UInt16. Until every LAYR STC
        // target is normalized, advance the authored atlas at the engine's
        // standard effect cadence rather than freezing it on frame zero.
        let dynamic_frame = flip.z + u32(max(floor(camera.camera_position.w * 24.0), 0.0));
        uv = flipbook_uv(uv, flip.x, flip.y, dynamic_frame);
    }

    return uv;
}

fn sample_layer_texture(
    source: texture_2d<f32>,
    input: VertexOut,
    slot: u32,
    normal: vec3<f32>,
) -> vec4<f32> {
    let uv = layer_uv_for(input, slot, normal);
    let address = material.layer_meta[slot].x & 0xcu;
    if (address == 0xcu) {
        return textureSampleBias(source, material_sampler, uv, -0.75);
    }
    if (address == 0x4u) {
        return textureSampleBias(source, material_sampler_wrap_clamp, uv, -0.75);
    }
    if (address == 0x8u) {
        return textureSampleBias(source, material_sampler_clamp_wrap, uv, -0.75);
    }
    return textureSampleBias(source, material_sampler_clamp, uv, -0.75);
}

fn choose_channel(texel: vec4<f32>, source: u32) -> vec4<f32> {
    if (source == 0u) { return vec4<f32>(texel.rgb, 1.0); }
    if (source == 1u) { return texel; }
    if (source == 2u) { return texel.aaaa; }
    if (source == 3u) { return texel.rrrr; }
    if (source == 4u) { return texel.gggg; }
    return texel.bbbb;
}

fn mask_channel(texel: vec4<f32>, source: u32) -> f32 {
    if (source == 0u) { return dot(texel.rgb, vec3<f32>(0.333333)); }
    if (source == 1u || source == 2u) { return texel.a; }
    if (source == 3u) { return texel.r; }
    if (source == 4u) { return texel.g; }
    return texel.b;
}

fn compute_layer_color(
    texel_in: vec4<f32>,
    slot: u32,
    team_color_use: vec4<f32>,
    team_color_mode: u32,
) -> vec4<f32> {
    // Recovered retail PSMaterialLayer.fx order:
    // 1) choose channel, 2) apply map-alpha factor, 3) optional team colour,
    // 4) invert, 5) multiply/add, 6) clamp.
    //
    // layer_params = effective RGBA multiply, effective add, mapAlpha, UV angle.
    let params = material.layer_params[slot];
    let layer_meta_value = material.layer_meta[slot];
    // M3 LAYR supports an authored Color source with no bitmap. The source
    // mode is carried by flags bit 0x400. Do the source selection before the
    // exact retail channel/mapAlpha/invert/multiply-add chain.
    var layer_source = texel_in;
    if ((layer_meta_value.x & 0x400u) != 0u) {
        layer_source = material.layer_color[slot];
    }
    let original_alpha = layer_source.a;
    var result = choose_channel(layer_source, layer_meta_value.z);

    result.a *= params.z;

    // The game switches the team colour on for RGBA alone: of its 42276 compiled pixel shaders 12431 mix the team
    // colour in by the texture's alpha, and none of them does it with a layer of a single channel (A, R, G, B).
    if (layer_meta_value.z == 1u && team_color_mode != 0u) {
        if (team_color_use.w <= 0.001) {
            // Nobody's: the alpha still is the share of the team colour, not a brightness.
            result.a = 1.0;
        } else if (team_color_mode == 1u) {
            let selector = clamp(original_alpha, 0.0, 1.0);
            result = vec4<f32>(
                mix(team_color_use.rgb, result.rgb, selector),
                1.0,
            );
        } else if (team_color_mode == 2u) {
            result = vec4<f32>(
                mix(team_color_use.rgb, result.rgb, clamp(original_alpha, 0.0, 1.0)),
                1.0,
            );
        }
    }

    if ((layer_meta_value.x & 0x10u) != 0u) {
        result = vec4<f32>(1.0) - result;
    }

    result = result * params.x + vec4<f32>(params.y);

    if ((layer_meta_value.x & 0x20u) != 0u) {
        result = clamp(result, vec4<f32>(0.0), vec4<f32>(1.0));
    }
    return result;
}

// GetLayerColor without a team colour. The channel is chosen in here: a second ChooseChannel after it would put
// the alpha back that the layer's mapAlpha has just taken (effects would neither fade nor flare up).
fn layer_math(texel_in: vec4<f32>, slot: u32) -> vec4<f32> {
    return compute_layer_color(texel_in, slot, vec4<f32>(0.0), 0u);
}

fn layer_fresnel_strength(input: VertexOut, normal: vec3<f32>, slot: u32) -> f32 {
    let fresnel = material.layer_fresnel[slot];
    let fresnel_type = u32(round(max(fresnel.x, 0.0)));
    if (fresnel_type == 0u) {
        return 1.0;
    }
    let n = normalize(normal);
    let v = normalize(camera.camera_position.xyz - input.world);
    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let exponent = max(fresnel.y, 0.0001);
    let edge = pow(1.0 - ndotv, exponent);
    let shaped = select(edge, 1.0 - edge, fresnel_type == 2u);
    // LAYR stores maximum as an offset from minimum. Clamp the resulting
    // layer-strength interval; type 1 is normal edge Fresnel, type 2 inverted.
    return clamp(fresnel.z + fresnel.w * shaped, 0.0, 1.0);
}

fn apply_layer_fresnel(
    value: vec4<f32>,
    input: VertexOut,
    normal: vec3<f32>,
    slot: u32,
) -> vec4<f32> {
    return value * layer_fresnel_strength(input, normal, slot);
}

// MAT_'s render flag 0x800, both b_iFakeEnergyConservingSpec and b_iBlurEnvironmentMap: of the materials with a specular
// layer in a captured frame of the game, all five with the flag have them and none of the sixteen without it.
const MATERIAL_ENERGY_CONSERVING: u32 = 2u;

fn layer_replaces(operation: f32) -> bool {
    return operation < 1.5 || (operation >= 2.5 && operation < 3.5);
}

fn combine_layer(
    color: vec3<f32>,
    layer: vec4<f32>,
    operation: f32,
    team_color_use: vec4<f32>,
    multiplier: f32,
) -> vec3<f32> {
    // Recovered retail LayerBlendOp:
    // Mod, Mod2x, Add, Lerp, TeamColorEmissiveAdd,
    // TeamColorDiffuseAdd, AddNoAlpha.
    if (operation < 0.5) { return color * layer.rgb; }
    if (operation < 1.5) { return color * layer.rgb * 2.0; }
    if (operation < 2.5) { return color + layer.rgb * layer.a * multiplier; }
    if (operation < 3.5) { return mix(color, layer.rgb, layer.a); }
    if (operation < 4.5) {
        if (team_color_use.w > 0.001) {
            // p_fTeamColorIntensity.y is still a runtime parameter that is not
            // normalized in the asset model. Exponent 1 is the neutral retail
            // value and keeps the authored layer alpha instead of tinting the
            // whole material.
            return color + team_color_use.rgb * layer.a * multiplier
                * clamp(team_color_use.w, 0.0, 1.0);
        }
        return color;
    }
    if (operation < 5.5) {
        if (team_color_use.w > 0.001) {
            return color + team_color_use.rgb * layer.a * multiplier
                * clamp(team_color_use.w, 0.0, 1.0);
        }
        return color;
    }
    if (operation < 6.5) { return color + layer.rgb * multiplier; }
    return color + layer.rgb * layer.a * multiplier;
}

fn authored_point_lighting(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    // Full retail frame 3838 contains a separate additive local-light stage
    // after the opaque MRT material pass (ONE + ONE RGB, depth test on,
    // depth-write off). 4.8.3 removed the old guessed "*0.085" inline light
    // term but had not yet replaced that captured stage, so lamp/camp/building
    // regions became systematically under-lit.
    //
    // This forward-equivalent keeps only authored M3 LITE data: position,
    // far radius, color and intensity. There is no viewer/global gain.
    var result = vec3<f32>(0.0);
    let n = normalize(normal);
    let count = min(scene_lights.count.x, 128u);
    for (var index = 0u; index < count; index = index + 1u) {
        let light = scene_lights.lights[index];
        let delta = light.position_radius.xyz - world;
        let radius = max(light.position_radius.w, 0.001);
        let distance_sq = dot(delta, delta);
        if (distance_sq < radius * radius) {
            let distance = sqrt(max(distance_sq, 0.0));
            let direction = delta / max(distance, 0.001);
            let radial = clamp(1.0 - distance / radius, 0.0, 1.0);
            let attenuation = radial * radial;
            let lambert = max(dot(n, direction), 0.0);
            result += light.color_intensity.rgb
                * light.color_intensity.w
                * attenuation
                * lambert;
        }
    }
    return result;
}

fn surface_light(input: VertexOut) -> SurfaceLight {
    if (material.depth_params.w > 1.5) {
        return map_light();
    }
    if (material.depth_params.w > 0.5) {
        return pixel_light(input.world);
    }
    return object_light(input.light_weights);
}

fn diffuse_lighting(surface: SurfaceLight, normal: vec3<f32>, ambient_occlusion: f32, shadow_visibility: f32) -> vec3<f32> {
    let n = normalize(normal);
    let ao = clamp(ambient_occlusion, 0.0, 1.0);
    var light = surface.ambient * ao;
    for (var index = 0u; index < 3u; index = index + 1u) {
        let direction = normalize(camera.directional_directions[index].xyz);
        let visibility = select(ao, clamp(shadow_visibility, 0.0, 1.0), index == 0u);
        light += surface.directional[index] * max(dot(n, direction), 0.0) * visibility;
    }
    return max(light, vec3<f32>(0.0));
}

fn retail_fog_density(world: vec3<f32>) -> f32 {
    if (camera.fog_params.w <= 0.0) {
        return 0.0;
    }
    // common.fx FogDensity(), converted from HotS Z-up to renderer Y-up.
    let density = max(camera.fog_params.y, 0.0);
    let falloff = max(camera.fog_params.z, 0.0);
    let min_height = camera.fog_params.x;
    let view_vector = world - camera.camera_position.xyz;
    let distance_to_eye = length(view_vector);
    if (distance_to_eye <= 0.00001 || density <= 0.0) {
        return 0.0;
    }

    var integrated = density * distance_to_eye
        * exp(clamp((min_height - camera.camera_position.y) * falloff, -88.0, 88.0));

    if (abs(view_vector.y) > 0.01) {
        let t = falloff * view_vector.y;
        if (abs(t) <= 0.000001) {
            integrated = 0.0;
        } else {
            let clamped_t = clamp(t, -88.0, 88.0);
            integrated *= (1.0 - exp(-clamped_t)) / clamped_t;
        }
    }
    return clamp(integrated, 0.0, 1.0);
}

fn sample_terrain_normal_layer(detail_uv: vec2<f32>, layer: u32) -> vec4<f32> {
    let local = fract(detail_uv);
    let column = layer % 4u;
    let row = layer / 4u;
    let atlas_uv = (vec2<f32>(f32(column), f32(row)) + local) / vec2<f32>(4.0, 2.0);
    // Terrain uses the light-map binding as a normal/height atlas. Actor draws
    // still bind their authored light-map here; the two fragment entry points
    // never sample the other interpretation.
    return textureSampleBias(lightmap_tex, material_sampler, atlas_uv, -0.75);
}

fn terrain_height_weights(
    mask0: vec4<f32>,
    mask1: vec4<f32>,
    n0: vec4<f32>, n1: vec4<f32>, n2: vec4<f32>, n3: vec4<f32>,
    n4: vec4<f32>, n5: vec4<f32>, n6: vec4<f32>, n7: vec4<f32>,
) -> array<vec4<f32>, 2> {
    // TerrainBlend.fx stores texture0/4 in mask A and texture1..3/5..7 in RGB.
    let control0 = vec4<f32>(mask0.a, mask0.r, mask0.g, mask0.b);
    let control1 = vec4<f32>(mask1.a, mask1.r, mask1.g, mask1.b);
    var w0 = control0;
    var w1 = control1;
    let h0 = vec4<f32>(n0.r, n1.r, n2.r, n3.r);
    let h1 = vec4<f32>(n4.r, n5.r, n6.r, n7.r);
    let scale0 = vec4<f32>(
        material.layer_params[0].x, material.layer_params[1].x,
        material.layer_params[2].x, material.layer_params[3].x);
    let scale1 = vec4<f32>(
        material.layer_params[4].x, material.layer_params[5].x,
        material.layer_params[6].x, material.layer_params[7].x);
    let offset0 = vec4<f32>(
        material.layer_params[0].y, material.layer_params[1].y,
        material.layer_params[2].y, material.layer_params[3].y);
    let offset1 = vec4<f32>(
        material.layer_params[4].y, material.layer_params[5].y,
        material.layer_params[6].y, material.layer_params[7].y);

    // Exact TerrainBlend_BlendTerrainNormalHeight prepass from retail
    // TerrainBlend.fx. The saturate is significant: authored height scales can
    // exceed 1.0, so omitting it turns lower layers negative and produces black
    // terrain fragments after lighting clamps the result.
    // p_i = (height_i * scale_i + bias_i) * control_i
    // m   = max(p_i)
    // q_i = (1 - saturate(m - p_i)) * p_i
    // w_i = q_i / sum(q)
    w0 *= h0 * scale0 + offset0;
    w1 *= h1 * scale1 + offset1;
    let weight_max = max(
        max(max(w0.x, w0.y), max(w0.z, w0.w)),
        max(max(w1.x, w1.y), max(w1.z, w1.w)));
    w0 *= vec4<f32>(1.0) - clamp(vec4<f32>(weight_max) - w0, vec4<f32>(0.0), vec4<f32>(1.0));
    w1 *= vec4<f32>(1.0) - clamp(vec4<f32>(weight_max) - w1, vec4<f32>(0.0), vec4<f32>(1.0));
    let total = dot(w0, vec4<f32>(1.0)) + dot(w1, vec4<f32>(1.0));
    if (total > 0.00001) {
        w0 /= total;
        w1 /= total;
    } else {
        // A few shipped height maps contain exact zero plateaus while their
        // CTerrainTex offset is also zero (Sky Temple is one such authored
        // set). The retail height expression is then mathematically 0/0.
        // Preserve the native control-map blend for only that undefined case;
        // this is the same A/R/G/B blend used by TerrainBlend's non-height
        // path and is driven solely by the shipped t3TextureMasks data.
        let control_total = dot(control0, vec4<f32>(1.0)) + dot(control1, vec4<f32>(1.0));
        if (control_total > 0.00001) {
            w0 = control0 / control_total;
            w1 = control1 / control_total;
        }
    }
    return array<vec4<f32>, 2>(w0, w1);
}

@fragment fn fs_terrain(input: VertexOut) -> @location(0) vec4<f32> {
    let mask0 = textureSampleBias(terrain_mask_0, material_sampler, input.uv0, -0.75);
    let mask1 = textureSampleBias(terrain_mask_1, material_sampler, input.uv0, -0.75);
    let detail_uv = input.uv0 * material.uv_transform.xy + material.uv_transform.zw;

    let d0 = textureSampleBias(diffuse_tex,   material_sampler, detail_uv, -0.75);
    let d1 = textureSampleBias(decal_tex,     material_sampler, detail_uv, -0.75);
    let d2 = textureSampleBias(alpha_tex,     material_sampler, detail_uv, -0.75);
    let d3 = textureSampleBias(alpha2_tex,    material_sampler, detail_uv, -0.75);
    let d4 = textureSampleBias(emissive_tex,  material_sampler, detail_uv, -0.75);
    let d5 = textureSampleBias(emissive2_tex, material_sampler, detail_uv, -0.75);
    let d6 = textureSampleBias(normal_tex,    material_sampler, detail_uv, -0.75);
    let d7 = textureSampleBias(specular_tex,  material_sampler, detail_uv, -0.75);

    let n0 = sample_terrain_normal_layer(detail_uv, 0u);
    let n1 = sample_terrain_normal_layer(detail_uv, 1u);
    let n2 = sample_terrain_normal_layer(detail_uv, 2u);
    let n3 = sample_terrain_normal_layer(detail_uv, 3u);
    let n4 = sample_terrain_normal_layer(detail_uv, 4u);
    let n5 = sample_terrain_normal_layer(detail_uv, 5u);
    let n6 = sample_terrain_normal_layer(detail_uv, 6u);
    let n7 = sample_terrain_normal_layer(detail_uv, 7u);
    let weights = terrain_height_weights(mask0, mask1, n0, n1, n2, n3, n4, n5, n6, n7);
    let w0 = weights[0];
    let w1 = weights[1];

    let diffuse = d0 * w0.x + d1 * w0.y + d2 * w0.z + d3 * w0.w
        + d4 * w1.x + d5 * w1.y + d6 * w1.z + d7 * w1.w;
    let packed_normal = n0 * w0.x + n1 * w0.y + n2 * w0.z + n3 * w0.w
        + n4 * w1.x + n5 * w1.y + n6 * w1.z + n7 * w1.w;

    // TerrainBlend.fx UnSwizzleNormals: X is A, Y is G. R remains available
    // to the height blender above.
    let xy = vec2<f32>(packed_normal.a, packed_normal.g) * 2.0 - 1.0;
    let tangent_normal = normalize(vec3<f32>(xy, sqrt(max(0.0, 1.0 - dot(xy, xy)))));
    let geometric_normal = normalize(input.normal);
    let tangent = normalize(input.tangent.xyz);
    let bitangent = normalize(cross(geometric_normal, tangent) * input.tangent.w);
    let normal = normalize(mat3x3<f32>(tangent, bitangent, geometric_normal) * tangent_normal);

    let shadow_visibility = 1.0 - shadow_amount(input.shadow_clip);
    let surface = pixel_light(input.world);
    var lighting = diffuse_lighting(surface, normal, 1.0, shadow_visibility);
    // Retail adds M3 LITE volumes after the opaque MRT pass. Folding the
    // diffuse-equivalent into this forward terrain pass restores that missing
    // contribution without the old arbitrary 0.085 scalar.
    lighting += authored_point_lighting(input.world, normal);
    lighting *= camera.terrain_lighting.y;
    var color = diffuse.rgb * lighting;

    // PSTerrainDoodad.fx: terrain diffuse alpha carries the specular factor.
    let key_light = normalize(camera.directional_directions[0].xyz);
    let view = normalize(camera.camera_position.xyz - input.world);
    let half_vector = normalize(key_light + view);
    let specular = pow(
        max(dot(normal, half_vector), 0.0),
        max(camera.terrain_lighting.x, 1.0))
        * diffuse.a
        * camera.terrain_lighting.z
        * shadow_visibility;
    color += surface.specular * specular;

    color = mix(color, surface.fog, retail_fog_density(input.world));
    return vec4<f32>(max(color, vec3<f32>(0.0)), 1.0);
}

// --- Retail MADD "Rail" graphs -------------------------------------------
// Register program compiled by hots_import::rail_material from the shader
// cache wiring. Module math follows the disassembled retail pixel shaders
// (see that module's documentation).
var<private> rail_regs: array<vec4<f32>, 24>;

fn rail_fetch(code: u32) -> vec4<f32> {
    let index = code & 0x7fu;
    var value = rail_regs[min(index, 23u)];
    if ((code & 0x80u) != 0u) {
        value = material.rail_consts[min(index, 63u)];
    }
    let swizzle = (code >> 8u) & 7u;
    if (swizzle == 1u) { return value.xxxx; }
    if (swizzle == 2u) { return value.yyyy; }
    if (swizzle == 3u) { return value.zzzz; }
    if (swizzle == 4u) { return value.wwww; }
    return value;
}

// RailUVSelect: one-hot over the four interpolated M3 UV channels.
fn rail_uv(input: VertexOut, channel: u32) -> vec2<f32> {
    if (channel == 1u) { return input.uv1; }
    if (channel == 2u) { return input.uv2; }
    if (channel == 3u) { return input.uv3; }
    return input.uv0;
}

// RailTex slot n -> rail_material::RAIL_TEXTURE_SEMANTICS[n].
fn rail_sample(slot: u32, uv: vec2<f32>) -> vec4<f32> {
    if (slot == 1u) { return textureSampleBias(alpha_tex, material_sampler, uv, -0.75); }
    if (slot == 2u) { return textureSampleBias(alpha2_tex, material_sampler, uv, -0.75); }
    if (slot == 3u) { return textureSampleBias(emissive_tex, material_sampler, uv, -0.75); }
    if (slot == 4u) { return textureSampleBias(specular_tex, material_sampler, uv, -0.75); }
    if (slot == 5u) { return textureSampleBias(normal_tex, material_sampler, uv, -0.75); }
    return textureSampleBias(diffuse_tex, material_sampler, uv, -0.75);
}

// GradientColorize: C0 + sum (C[i+1] - C[i]) * sat((g - T[i]) / (T[i+1] - T[i])).
fn rail_gradient(
    gradient: f32,
    c0: vec4<f32>,
    c1: vec4<f32>,
    c2: vec4<f32>,
    c3: vec4<f32>,
    times: vec4<f32>,
) -> vec4<f32> {
    let w = clamp(
        (vec3<f32>(gradient) - times.xyz) / (times.yzw - times.xyz),
        vec3<f32>(0.0),
        vec3<f32>(1.0),
    );
    return c0 + (c1 - c0) * w.x + (c2 - c1) * w.y + (c3 - c2) * w.z;
}

fn shade_rail(input: VertexOut) -> vec4<f32> {
    let count = min(material.rail_header[0].x, 64u);
    for (var i = 0u; i < count; i = i + 1u) {
        let instruction = material.rail_code[i];
        let op = instruction.x & 0xffu;
        let destination = min((instruction.x >> 8u) & 0xffu, 23u);
        let immediate = instruction.x >> 16u;
        let a = rail_fetch(instruction.y & 0xffffu);
        let b = rail_fetch(instruction.y >> 16u);
        let c = rail_fetch(instruction.z & 0xffffu);
        let d = rail_fetch(instruction.z >> 16u);
        var result = a;
        if (op == 1u) {
            result = vec4<f32>(rail_uv(input, immediate), 0.0, 1.0);
        } else if (op == 2u) {
            // RailUVXForm: b = (U/V offset, U/V tiling), c.x = Z angle in
            // degrees (all STC-animatable). Retail rows:
            // uv' = R(angle) * ((uv - 0.5) * tiling) + 0.5 - offset.
            let angle = radians(c.x);
            let sine = sin(angle);
            let cosine = cos(angle);
            let m00 = cosine * b.z;
            let m01 = -sine * b.w;
            let m10 = sine * b.z;
            let m11 = cosine * b.w;
            result = vec4<f32>(
                m00 * a.x + m01 * a.y + 0.5 - 0.5 * (m00 + m01) - b.x,
                m10 * a.x + m11 * a.y + 0.5 - 0.5 * (m10 + m11) - b.y,
                0.0,
                1.0,
            );
        } else if (op == 3u) {
            result = rail_sample(immediate, a.xy);
        } else if (op == 4u) {
            result = a * b;
        } else if (op == 5u) {
            result = a + b;
        } else if (op == 6u) {
            result = vec4<f32>(1.0) - a;
        } else if (op == 7u) {
            result = clamp(a, vec4<f32>(0.0), vec4<f32>(1.0));
        } else if (op == 8u) {
            result = vec4<f32>(a.x, b.x, c.x, d.x);
        } else if (op == 9u) {
            result = vec4<f32>(a.xyz, b.x);
        } else if (op == 10u) {
            result = rail_gradient(
                a.x,
                b,
                c,
                d,
                rail_fetch(instruction.w & 0xffffu),
                rail_fetch(instruction.w >> 16u),
            );
        } else if (op == 11u) {
            // RailParticleAgePass on a mesh: no particle age.
            result = vec4<f32>(0.0);
        } else if (op == 12u) {
            // RailRGB(A)Lerp / RailScalarLerp: Color + (Color2 - Color) * s.
            result = a + (b - a) * c.x;
        } else if (op == 13u) {
            // RailTeamColor: owner's team colour (runtime constant).
            result = vec4<f32>(input.team_color_use.rgb, 1.0);
        }
        rail_regs[destination] = result;
    }

    let header = material.rail_header[0];
    let diffuse = rail_fetch(header.z & 0xffffu);
    let emissive = rail_fetch(header.z >> 16u);
    var alpha = rail_fetch(header.w & 0xffffu).x;
    // The compiled retail surface multiplies colour and alpha by the
    // interpolated vertex colour (v4); RailAlphaTest compares
    // Alpha_Scalar * vertex alpha with its threshold.
    let vertex_color = input.vertex_color;
    if ((header.y & 1u) != 0u) {
        let tested = rail_fetch(material.rail_header[1].x).x * vertex_color.a;
        let threshold = rail_fetch(material.rail_header[1].y).x;
        if (tested - threshold < 0.0) {
            discard;
        }
    }
    // SurfaceBasic: unlit Diffuse + Emissive * EmissiveMultiplier.
    var color = (diffuse.rgb + emissive.rgb * material.operations.y) * vertex_color.rgb;
    alpha = alpha * vertex_color.a;
    color *= input.instance_tint.rgb;
    color = mix(color, surface_light(input).fog, retail_fog_density(input.world));
    let opacity = clamp(alpha * input.instance_tint.a, 0.0, 1.0);
    let authored_alpha = select(opacity, 1.0, material.factors.w < 0.5);
    let output_alpha = select(authored_alpha, opacity, input.instance_tint.a < 0.9999);
    return vec4<f32>(max(color, vec3<f32>(0.0)), output_alpha);
}

fn shade_actor(input: VertexOut) -> vec4<f32> {
    if (material.rail_header[0].x > 0u) {
        return shade_rail(input);
    }
    let geometric_normal = normalize(input.normal);

    // Diffuse slot 0. In retail M3 the diffuse texture alpha is also the
    // diffuse team-colour selector: alpha=0 chooses team colour, alpha=1 keeps
    // the authored diffuse colour. This is a layer-local operation, not the
    // old global (1-diffuse-alpha) tint that painted entire structures.
    let raw_diffuse = sample_layer_texture(diffuse_tex, input, 0u, geometric_normal);
    // Retail diffuse layers use the diffuse-team-colour mode, but that mode is
    // ignored for CHANNELSELECT_RGB. This is the missing distinction that made
    // fountains/gates become a single solid team colour in earlier rebuilds.
    var diffuse = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if (material.layer_meta[0].w != 0u) {
        diffuse = apply_layer_fresnel(
            compute_layer_color(
                vec4<f32>(linear_to_authored(raw_diffuse.rgb), raw_diffuse.a),
                0u,
                input.team_color_use,
                1u,
            ),
            input,
            geometric_normal,
            0u,
        );
    }
    // MADD team-colour UI cards (selection rings and equivalent feedback)
    // multiply a white authored bitmap by the owner's team colour. This is a
    // distinct graph operation from MAT_'s diffuse-alpha team selector.
    if (material.diffuse_flags.z != 0u && input.team_color_use.w > 0.001) {
        diffuse = vec4<f32>(diffuse.rgb * input.team_color_use.rgb, diffuse.a);
    }

    // Recovered PSMaterial.fx opacity path:
    // material/actor alpha * vertex alpha * AlphaMask * AlphaMask2.
    // Diffuse/decal/emissive alpha is NOT a generic fallback opacity source.
    var opacity = material.uv_transform.w;
    if (material.render_flags.y > 0.5) {
        opacity *= input.vertex_color.a;
    }
    // MAT_.additionalFlags 0x200 is the authored diffuse-alpha coverage
    // permutation. Battlefield of Eternity's Made5 cliff caps use it with no
    // AlphaMask layer; their transparent texels deliberately retain magenta
    // RGB padding, so ignoring Diffuse.A exposes that padding as solid strips.
    if (material.diffuse_flags.y != 0u) {
        opacity *= raw_diffuse.a;
    }
    // Compiled MADD intensity cards keep DDS alpha opaque and author coverage
    // as the contrast-adjusted RGB intensity. diffuse_flags.w is set only by
    // the proven graph topology, so ordinary MAT_ diffuse layers are unchanged.
    if (material.diffuse_flags.w != 0u) {
        let intensity = max(raw_diffuse.r, max(raw_diffuse.g, raw_diffuse.b));
        opacity *= clamp(
            intensity * material.diffuse_layer.x + material.diffuse_layer.y,
            0.0,
            1.0,
        ) * material.diffuse_layer.z;
    }
    if (material.layer_meta[2].w != 0u) {
        let a1 = apply_layer_fresnel(
            compute_layer_color(
                sample_layer_texture(alpha_tex, input, 2u, geometric_normal),
                2u,
                vec4<f32>(0.0),
                0u,
            ),
            input,
            geometric_normal,
            2u,
        );
        opacity *= a1.a;
    }
    if (material.layer_meta[3].w != 0u) {
        let a2 = apply_layer_fresnel(
            compute_layer_color(
                sample_layer_texture(alpha2_tex, input, 3u, geometric_normal),
                3u,
                vec4<f32>(0.0),
                0u,
            ),
            input,
            geometric_normal,
            3u,
        );
        opacity *= a2.a + 1e-8;
    }

    // The native blend stage consumes normalized coverage. LAYR multiply/add
    // is allowed to overshoot (Luxoria's foreground-cloud AlphaMask uses
    // 2*x-0.2), but negative or >1 source alpha must not reach framebuffer
    // blending. With many overlapping cloud cards a negative factor repeatedly
    // subtracts the destination and creates the large black polygons seen on
    // Sky Temple.
    opacity = clamp(opacity * input.instance_tint.a, 0.0, 1.0);

    if (opacity < max(0.01, material.factors.z)) {
        discard;
    }

    var base = diffuse.rgb;
    // PSMaterial.fx puts the diffuse layer on black by LAYEROP_ADD, that is times its alpha (which is one after the
    // team colour): the compiled shaders end the layer with `mad base, layer.rgb, layer.a, base`.
    if (material.diffuse_flags.x != 0u) {
        base = diffuse.rgb * diffuse.a;
    }
    if (material.layer_meta[1].w != 0u) {
        var decal_sample = sample_layer_texture(decal_tex, input, 1u, geometric_normal);
        decal_sample = apply_layer_fresnel(
            layer_math(vec4<f32>(linear_to_authored(decal_sample.rgb), decal_sample.a), 1u),
            input, geometric_normal, 1u);
        base = combine_layer(base, decal_sample, material.operations.x, input.team_color_use, 1.0);
    }

    var surface_normal = geometric_normal;
    if (material.layer_meta[6].w != 0u) {
        // Retail DecodeTextureNormal reads the raw DXN/DXT5nm texel. Do not
        // route the normal layer through ChooseChannel: CHANNELSELECT_RGB
        // intentionally forces alpha=1 and would destroy the packed X channel.
        let normal_raw = sample_layer_texture(normal_tex, input, 6u, geometric_normal);
        let xy = vec2<f32>(normal_raw.a, normal_raw.g) * 2.0 - 1.0;
        let tangent_normal = normalize(vec3<f32>(
            xy,
            sqrt(max(0.0, 1.0 - dot(xy, xy))),
        ));
        surface_normal = normalize(
            mat3x3<f32>(input.tangent.xyz, input.bitangent, input.normal)
                * tangent_normal
        );
    }

    let key_light = normalize(camera.directional_directions[0].xyz);
    let shadow_visibility = 1.0 - shadow_amount(input.shadow_clip);

    // PSMaterial.fx feeds material AO into Lighting(). It attenuates ambient
    // and Fill/Back, not the shadowed Key light or the whole final material.
    var ambient_occlusion = 1.0;
    if (material.layer_meta[11].w != 0u) {
        let ao_sample = apply_layer_fresnel(
            layer_math(sample_layer_texture(ao_tex, input, 11u, surface_normal), 11u),
            input, surface_normal, 11u);
        // GetLayerColor already performed ChooseChannel. Retail DecodeAOValue
        // consumes the resulting alpha directly.
        ambient_occlusion = clamp(ao_sample.a, 0.0, 1.0);
    }

    let surface = surface_light(input);
    var color = base;
    var lightmap_replaces_lighting = false;
    if (material.render_flags.z < 0.5) {
        var light_diffuse = diffuse_lighting(
            surface,
            surface_normal,
            ambient_occlusion,
            shadow_visibility,
        );
        // Retail PSMaterial.fx: an authored light map is sampled *2 and
        // replaces cLightDiffuse; it also suppresses the ordinary specular.
        if (material.layer_meta[12].w != 0u) {
            var lm = sample_layer_texture(lightmap_tex, input, 12u, surface_normal);
            lm = apply_layer_fresnel(
                layer_math(vec4<f32>(linear_to_authored(lm.rgb), lm.a), 12u),
                input, surface_normal, 12u);
            light_diffuse = lm.rgb * 2.0;
            lightmap_replaces_lighting = true;
        } else {
            // Exact same forward-equivalent local-light contribution as
            // before, but only when the lightmap does not replace lighting.
            light_diffuse += authored_point_lighting(input.world, surface_normal);
        }
        color = base * light_diffuse;
    }

    var glossiness = 1.0;
    var packed_reflection_mask = 1.0;
    if (material.render_flags.z < 0.5 && !lightmap_replaces_lighting && material.layer_meta[7].w != 0u) {
        let specular_sample = apply_layer_fresnel(
            layer_math(sample_layer_texture(specular_tex, input, 7u, surface_normal), 7u),
            input, surface_normal, 7u);
        // In the captured retail material pass t6 aliases the packed BC3
        // specular texture and its alpha is the environment reflection mask.
        packed_reflection_mask = clamp(specular_sample.a, 0.0, 1.0);
        // PSMaterial.fx keeps material SpecularMultiplier on the sampled
        // deferred-specular term. The light's specular RGB is a separate
        // p_vSpecColorSpecularity.rgb constant and MUST NOT be the Key diffuse RGB.
        var specular_mask = specular_sample.rgb * material.factors.y;
        // Retail standard-model VS computes/normalizes H per vertex; the PS
        // consumes the perspective-interpolated value without renormalizing.
        let half_vector = input.key_half_vector;

        // Exact retail MaterialSpecularity():
        //   no gloss layer -> base p_vSpecColorSpecularity.w
        //   gloss layer    -> GetLayerColor(gloss).a^2 * base specularity
        // 4.8.5 instead stretched the exponent through 0.25..4x, changing
        // highlight width and making stone/metal read like different materials.
        var exponent = max(material.factors.x, 0.0001);
        if (material.layer_meta[10].w != 0u) {
            let gloss_sample = apply_layer_fresnel(
                layer_math(sample_layer_texture(gloss_tex, input, 10u, surface_normal), 10u),
                input, surface_normal, 10u);
            glossiness = clamp(gloss_sample.a, 0.0, 1.0);
            exponent = max(glossiness * glossiness * material.factors.x, 0.0001);
        }

        // b_iFakeEnergyConservingSpec: the wider the highlight, the weaker.
        if ((material.diffuse_flags.x & MATERIAL_ENERGY_CONSERVING) != 0u) {
            let power = clamp(exponent, 1.0, 512.0);
            specular_mask *= clamp(-0.000004444 * power * power + 0.004333 * power + 0.0020834, 0.0, 1.0);
        }

        let ndotl = dot(surface_normal, key_light);
        let blinn = pow(max(dot(surface_normal, half_vector), 0.0), exponent)
            * select(0.0, 1.0, ndotl > 0.0)
            * shadow_visibility;
        color += specular_mask * surface.specular * blinn;
    }

    // The first emissive layer works on the lit colour when it multiplies or mixes. What it adds is gathered apart, the
    // second layer then works on that, and the sum is added times the emissive multiplier (PSMaterial.fx).
    var emissive = vec3<f32>(0.0);
    var emissive_adds = false;
    if (material.layer_meta[4].w != 0u) {
        var emission_sample = sample_layer_texture(emissive_tex, input, 4u, surface_normal);
        emission_sample = apply_layer_fresnel(
            layer_math(vec4<f32>(linear_to_authored(emission_sample.rgb), emission_sample.a), 4u),
            input, surface_normal, 4u);
        if (layer_replaces(material.operations.z)) {
            color = combine_layer(color, emission_sample, material.operations.z, input.team_color_use, 1.0);
        } else {
            emissive = combine_layer(emissive, emission_sample, material.operations.z, input.team_color_use, 1.0);
            emissive_adds = true;
        }
    }
    if (material.layer_meta[5].w != 0u) {
        var emission2_sample = sample_layer_texture(emissive2_tex, input, 5u, surface_normal);
        emission2_sample = apply_layer_fresnel(
            layer_math(vec4<f32>(linear_to_authored(emission2_sample.rgb), emission2_sample.a), 5u),
            input, surface_normal, 5u);
        if (!emissive_adds && layer_replaces(material.operations.w)) {
            color = combine_layer(color, emission2_sample, material.operations.w, input.team_color_use, 1.0);
        } else {
            emissive = combine_layer(emissive, emission2_sample, material.operations.w, input.team_color_use, 1.0);
            emissive_adds = true;
        }
    }
    if (emissive_adds) {
        color += emissive * material.operations.y;
    }

    // Retail material capture: t5 is a true 128x128×6 TEXTURECUBE and the
    // packed specular texture alpha (t6.A, often the same resource as t4)
    // is the reflection multiplier. 4.8.2 flattened the cube to face zero and
    // then invented a 2D spherical/Fresnel scale, so metal/stone reflections
    // were both directionally wrong and much too weak.
    if (material.layer_meta[8].w != 0u) {
        let env_direction = environment_cube_direction(input, surface_normal);
        var env_sample = vec4<f32>(0.0);
        if ((material.diffuse_flags.x & MATERIAL_ENERGY_CONSERVING) != 0u) {
            // b_iBlurEnvironmentMap: the duller the surface, the smaller the image it reflects. How fast the image goes
            // by is told by the normal map's coordinate, without one by the eye's direction.
            let env_size = vec2<f32>(textureDimensions(environment_tex));
            var place = vec3<f32>(0.0);
            if (material.layer_meta[6].w != 0u) {
                place = vec3<f32>(layer_uv_for(input, 6u, geometric_normal), 0.0);
            } else {
                place = normalize(input.world - camera.camera_position.xyz) * 0.25;
            }
            let along_x = dpdx(place * env_size.x);
            let along_y = dpdy(place * env_size.y);
            let env_level = max(0.0, 0.5 * log2(max(dot(along_x, along_x), dot(along_y, along_y))));
            let level = env_level + f32(textureNumLevels(environment_tex) - 1u) * (1.0 - glossiness);
            env_sample = textureSampleLevel(environment_tex, material_sampler, env_direction, level);
        } else {
            env_sample = textureSampleBias(environment_tex, material_sampler, env_direction, -0.75);
        }
        env_sample = apply_layer_fresnel(
            layer_math(vec4<f32>(linear_to_authored(env_sample.rgb), env_sample.a), 8u),
            input, surface_normal, 8u);
        // Exact PSMaterial.fx EnvioMask semantics:
        // - without mask layer: cMaskValue = environment alpha
        // - with mask layer: preserve RGBA GetLayerColor result
        // - CHANNELSELECT_RGBA additionally premultiplies mask.rgb by mask.a
        // - then the whole mask is multiplied by environment alpha.
        //
        // 4.8.5 collapsed this to one scalar channel, discarding RGB mask
        // information and the environment sample's authored alpha.
        var env_mask_value = vec4<f32>(env_sample.a);
        if (material.layer_meta[9].w != 0u) {
            var mask_sample = apply_layer_fresnel(
                layer_math(sample_layer_texture(environment_mask_tex, input, 9u, surface_normal), 9u),
                input, surface_normal, 9u);
            if (material.layer_meta[9].z == 1u) {
                mask_sample = vec4<f32>(mask_sample.rgb * mask_sample.a, mask_sample.a);
            }
            env_mask_value = mask_sample * env_sample.a;
        }
        // PSMaterial.fx is explicit here: without EnvioMask,
        // cMaskValue = cColor.a. Do not additionally multiply by packed
        // Specular.A; that renderer-only term made unmasked reflective
        // materials too dark.

        // The captured Cursed Hollow standard-material permutation is additive
        // for the common ReflectCubic environment path. MOD/LERP permutations
        // remain tracked as a separate material-family/permutation task instead
        // of being guessed globally here.
        color += env_sample.rgb * env_mask_value.rgb;
    }

    // The vertices' colour tints the finished colour, the emissive and the reflection with it.
    if (material.render_flags.x > 0.5) {
        color *= clamp(input.vertex_color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    }

    // Preserve authored material colour. Previous viewer-only saturation, warm
    // gain and gamma were applied to every M3 and made the scene look as if it
    // used a different material set. sRGB decode/encode is handled by texture
    // and target formats, not by an artistic correction in this shader.
    if (material.render_flags.w > 0.5) {
        color = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    // CActor tint is applied to the composed material, including emissive
    // guide/reticle layers. Applying it only to diffuse leaves the shipped
    // white emissive cursor untouched instead of producing retail amber/green.
    color *= input.instance_tint.rgb;
    color = mix(color, surface.fog, retail_fog_density(input.world));

    let authored_alpha = select(opacity, 1.0, material.factors.w < 0.5);
    let output_alpha = select(authored_alpha, opacity, input.instance_tint.a < 0.9999);
    return vec4<f32>(max(color, vec3<f32>(0.0)), output_alpha);
}

fn actor_soft_depth_fade(input: VertexOut) -> f32 {
    let dims_u = textureDimensions(actor_scene_depth, 0);
    let dims = vec2<f32>(f32(dims_u.x), f32(dims_u.y));
    let max_pixel = vec2<i32>(i32(dims_u.x) - 1, i32(dims_u.y) - 1);
    let pixel = clamp(vec2<i32>(input.clip.xy), vec2<i32>(0), max_pixel);
    let scene_depth = textureLoad(actor_scene_depth, pixel, 0);

    // This pass samples the completed world depth without attaching it. Keep
    // the ordinary LESS_EQUAL test exact before applying the authored fade.
    if (input.clip.z > scene_depth + max(material.depth_params.z, 0.000001)) {
        discard;
    }

    let falloff = material.depth_params.x;
    if (material.depth_params.y < 0.5 || falloff <= 0.000001 || scene_depth >= 0.999999) {
        return 1.0;
    }

    let uv = input.clip.xy / max(dims, vec2<f32>(1.0));
    let ndc = vec4<f32>(
        uv.x * 2.0 - 1.0,
        1.0 - uv.y * 2.0,
        scene_depth,
        1.0,
    );
    let scene_h = actor_depth.inverse_view_projection * ndc;
    if (abs(scene_h.w) <= 0.000001) {
        return 1.0;
    }

    let scene_world = scene_h.xyz / scene_h.w;

    // PSMaterial.fx subtracts INTERPOLANT_ViewPos.y from the sampled linear
    // view-space depth. Reconstruct the pixel's near/far ray and project the
    // world-space separation onto it. This is equivalent for both perspective
    // and HotS' orthographic tactical camera; measuring distance from the eye
    // is not (and made Sky Temple's shallow aqueduct water disappear).
    let near_h = actor_depth.inverse_view_projection * vec4<f32>(ndc.xy, 0.0, 1.0);
    let far_h = actor_depth.inverse_view_projection * vec4<f32>(ndc.xy, 1.0, 1.0);
    if (abs(near_h.w) <= 0.000001 || abs(far_h.w) <= 0.000001) {
        return 1.0;
    }
    let near_world = near_h.xyz / near_h.w;
    let far_world = far_h.xyz / far_h.w;
    let ray_delta = far_world - near_world;
    if (length(ray_delta) <= 0.000001) {
        return 1.0;
    }
    let view_ray = normalize(ray_delta);
    let gap = max(dot(scene_world - input.world, view_ray), 0.0);
    return clamp(gap / falloff, 0.0, 1.0);
}

@fragment fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    return shade_actor(input);
}

@fragment fn fs_soft_main(input: VertexOut) -> @location(0) vec4<f32> {
    var color = shade_actor(input);
    let fade = actor_soft_depth_fade(input);
    // Alpha-blended depth-fade materials consume the factor through alpha.
    // Additive/modulate modes have no source-alpha attenuation in every
    // native blend equation, so fade RGB there as well.
    color = vec4<f32>(color.rgb, color.a * fade);
    if (material.factors.w >= 1.5) {
        color = vec4<f32>(color.rgb * fade, color.a);
    }
    return color;
}

fn projection_surface_input(input: VertexOut) -> VertexOut {
    let dims_u = textureDimensions(actor_scene_depth, 0);
    let dims = vec2<f32>(f32(dims_u.x), f32(dims_u.y));
    let max_pixel = vec2<i32>(i32(dims_u.x) - 1, i32(dims_u.y) - 1);
    let pixel = clamp(vec2<i32>(input.clip.xy), vec2<i32>(0), max_pixel);
    let scene_depth = textureLoad(actor_scene_depth, pixel, 0);
    if (scene_depth >= 0.999999) {
        discard;
    }

    let uv = input.clip.xy / max(dims, vec2<f32>(1.0));
    let scene_h = actor_depth.inverse_view_projection * vec4<f32>(
        uv.x * 2.0 - 1.0,
        1.0 - uv.y * 2.0,
        scene_depth,
        1.0,
    );
    if (abs(scene_h.w) <= 0.000001) {
        discard;
    }
    let scene_world = scene_h.xyz / scene_h.w;

    // Recover the card's affine UV map from its exact M3 varyings, then apply
    // it to the visible world point. The least-squares projection removes the
    // component normal to the card, which is the retail projector direction.
    let world_dx = dpdx(input.world);
    let world_dy = dpdy(input.world);
    let delta = scene_world - input.world;
    let gram_xx = dot(world_dx, world_dx);
    let gram_xy = dot(world_dx, world_dy);
    let gram_yy = dot(world_dy, world_dy);
    let determinant = gram_xx * gram_yy - gram_xy * gram_xy;
    if (abs(determinant) <= 0.00000001) {
        discard;
    }
    let rhs_x = dot(delta, world_dx);
    let rhs_y = dot(delta, world_dy);
    let offset_x = (rhs_x * gram_yy - rhs_y * gram_xy) / determinant;
    let offset_y = (gram_xx * rhs_y - gram_xy * rhs_x) / determinant;

    var projected = input;
    projected.uv0 += dpdx(input.uv0) * offset_x + dpdy(input.uv0) * offset_y;
    projected.uv1 += dpdx(input.uv1) * offset_x + dpdy(input.uv1) * offset_y;
    projected.uv2 += dpdx(input.uv2) * offset_x + dpdy(input.uv2) * offset_y;
    projected.uv3 += dpdx(input.uv3) * offset_x + dpdy(input.uv3) * offset_y;
    projected.local += dpdx(input.local) * offset_x + dpdy(input.local) * offset_y;
    projected.world = scene_world;
    projected.shadow_clip = camera.light_view_projection * vec4<f32>(scene_world, 1.0);
    return projected;
}

@fragment fn fs_projection_main(input: VertexOut) -> @location(0) vec4<f32> {
    return shade_actor(projection_surface_input(input));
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
