struct Camera {
    view_projection: mat4x4<f32>,
    light_view_projection: mat4x4<f32>,
    camera_position: vec4<f32>,
    ambient_color: vec4<f32>,
    directional_colors: array<vec4<f32>, 3>,
    directional_directions: array<vec4<f32>, 3>,
    fog_color_density: vec4<f32>,
    fog_params: vec4<f32>,
    terrain_lighting: vec4<f32>,
    key_specular_color: vec4<f32>,
    environment_map_transform: array<vec4<f32>, 3>,
};

struct Material {
    factors: vec4<f32>,
    presence: vec4<f32>,
    presence2: vec4<f32>,
    channels: vec4<f32>,
    channels2: vec4<f32>,
    uv_sets: vec4<f32>,
    uv_sets2: vec4<f32>,
    operations: vec4<f32>,
    uv_transform: vec4<f32>,
    render_flags: vec4<f32>,
    special_params: vec4<f32>,
    diffuse_layer: vec4<f32>,
    diffuse_uv: vec4<f32>,
    diffuse_flags: vec4<u32>,
    layer_params: array<vec4<f32>, 14>,
    layer_uv: array<vec4<f32>, 14>,
    layer_meta: array<vec4<u32>, 14>,
    layer_flipbook: array<vec4<u32>, 14>,
    layer_color: array<vec4<f32>, 14>,
    layer_fresnel: array<vec4<f32>, 14>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(2) var strength_tex: texture_2d<f32>;
@group(1) @binding(6) var displacement_tex: texture_2d<f32>;
@group(1) @binding(8) var material_sampler: sampler;
@group(1) @binding(9) var<uniform> material: Material;
@group(2) @binding(0) var<storage, read> bone_palette: array<mat4x4<f32>>;

@group(3) @binding(0) var scene_source: texture_2d<f32>;
@group(3) @binding(1) var scene_sampler: sampler;
@group(3) @binding(2) var scene_depth: texture_depth_2d;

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
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv0: vec2<f32>,
    @location(1) uv1: vec2<f32>,
    @location(2) uv2: vec2<f32>,
    @location(3) uv3: vec2<f32>,
    @location(4) normal: vec3<f32>,
    @location(5) tangent: vec4<f32>,
    @location(6) world: vec3<f32>,
    @location(7) local: vec3<f32>,
    @location(8) screen_uv: vec2<f32>,
    @location(9) view_depth: f32,
};

@vertex fn vs_displacement(input: VertexIn) -> VertexOut {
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
    let local4 = skin * vec4<f32>(input.position, 1.0);
    let world4 = model * local4;
    out.clip = camera.view_projection * world4;
    out.uv0 = input.uv0;
    out.uv1 = input.uv1;
    out.uv2 = input.uv2;
    out.uv3 = input.uv3;
    out.normal = normalize((model * skin * vec4<f32>(input.normal, 0.0)).xyz);
    out.tangent = vec4<f32>(normalize((model * skin * vec4<f32>(input.tangent.xyz, 0.0)).xyz), input.tangent.w);
    out.world = world4.xyz;
    out.local = local4.xyz;
    let inv_w = 1.0 / max(abs(out.clip.w), 0.00001);
    out.screen_uv = vec2<f32>(out.clip.x * inv_w * 0.5 + 0.5, 0.5 - out.clip.y * inv_w * 0.5);
    out.view_depth = max(abs(out.clip.w), 0.0001);
    return out;
}

fn raw_uv(input: VertexOut, source: u32) -> vec2<f32> {
    if (source == 1u) { return input.uv1; }
    if (source == 9u) { return input.uv2; }
    if (source == 10u) { return input.uv3; }
    if (source == 4u) { return input.local.xz; }
    if (source == 5u) { return input.world.xz; }
    if (source == 11u) { return input.local.zy; }
    if (source == 12u) { return input.local.xy; }
    if (source == 13u) { return input.world.zy; }
    if (source == 14u) { return input.world.xy; }
    if (source == 15u) { return input.screen_uv; }
    return input.uv0;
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

fn layer_uv(input: VertexOut, slot: u32) -> vec2<f32> {
    let layer_meta_value = material.layer_meta[slot];
    var uv = raw_uv(input, layer_meta_value.y);
    let authored = material.layer_uv[slot];
    let params = material.layer_params[slot];
    uv = move_layer_uv(uv, authored, params.w, layer_meta_value.x);
    if ((layer_meta_value.x & 0x4u) != 0u) { uv.x = fract(uv.x); }
    else { uv.x = clamp(uv.x, 0.0, 1.0); }
    if ((layer_meta_value.x & 0x8u) != 0u) { uv.y = fract(uv.y); }
    else { uv.y = clamp(uv.y, 0.0, 1.0); }
    return uv;
}

fn choose_channel(texel: vec4<f32>, source: u32) -> vec4<f32> {
    if (source == 0u) { return vec4<f32>(texel.rgb, 1.0); }
    if (source == 1u) { return texel; }
    if (source == 2u) { return texel.aaaa; }
    if (source == 3u) { return texel.rrrr; }
    if (source == 4u) { return texel.gggg; }
    return texel.bbbb;
}

fn layer_math(texel: vec4<f32>, slot: u32) -> vec4<f32> {
    let meta_value = material.layer_meta[slot];
    let params = material.layer_params[slot];
    var source = texel;
    if ((meta_value.x & 0x400u) != 0u) {
        source = material.layer_color[slot];
    }
    var result = choose_channel(source, meta_value.z);
    result.a *= params.z;
    if ((meta_value.x & 0x10u) != 0u) {
        result = vec4<f32>(1.0) - result;
    }
    result = result * params.x + vec4<f32>(params.y);
    if ((meta_value.x & 0x20u) != 0u) {
        result = clamp(result, vec4<f32>(0.0), vec4<f32>(1.0));
    }
    return result;
}

@fragment fn fs_displacement(input: VertexOut) -> @location(0) vec4<f32> {
    let source_dims_u = textureDimensions(scene_source, 0);
    let source_dims = max(vec2<f32>(source_dims_u), vec2<f32>(1.0));
    let max_pixel = vec2<i32>(i32(source_dims_u.x) - 1, i32(source_dims_u.y) - 1);
    let current_pixel = clamp(vec2<i32>(input.clip.xy), vec2<i32>(0), max_pixel);
    let current_scene_depth = textureLoad(scene_depth, current_pixel, 0);

    // Equivalent to the normal depth-test portion of the retail single-pass
    // displacement path, but performed manually because scene_depth is sampled.
    if (input.clip.z > current_scene_depth + 0.00001) {
        discard;
    }

    let normal_layer = layer_math(
        textureSampleBias(displacement_tex, material_sampler, layer_uv(input, 6u), -0.75),
        6u,
    );
    // Retail Cursed Hollow normal layers are DXT5nm: X=A, Y=G.
    let normal_xy = vec2<f32>(normal_layer.a, normal_layer.g) * 2.0 - 1.0;
    let normal_z = sqrt(max(1.0 - min(dot(normal_xy, normal_xy), 1.0), 0.0));
    let tangent_world = normalize(input.tangent.xyz);
    let bitangent_world =
        normalize(cross(input.normal, tangent_world)) * input.tangent.w;
    let displaced_world_normal = normalize(
        tangent_world * normal_xy.x
            + bitangent_world * normal_xy.y
            + input.normal * normal_z,
    );

    let strength_layer = layer_math(
        textureSampleBias(strength_tex, material_sampler, layer_uv(input, 2u), -0.75),
        2u,
    );
    let strength = strength_layer.a * max(material.special_params.x, 0.0);

    // Fragment @builtin(position).xy is already in framebuffer pixels. Use it
    // directly instead of interpolating a vertex-computed screen UV. This is
    // the exact per-fragment back-buffer coordinate expected by the retail
    // screen-space displacement path.
    let base_uv = clamp(input.clip.xy / source_dims, vec2<f32>(0.0), vec2<f32>(1.0));
    // PSDisplacement converts the sampled tangent-space normal to world/view
    // space before using its screen-plane components. Reconstruct the screen
    // direction by projecting one unit along the decoded world normal.
    let projected_normal =
        camera.view_projection * vec4<f32>(input.world + displaced_world_normal, 1.0);
    let projected_w = max(abs(projected_normal.w), 0.00001);
    let projected_uv = vec2<f32>(
        projected_normal.x / projected_w * 0.5 + 0.5,
        0.5 - projected_normal.y / projected_w * 0.5,
    );
    let screen_delta = projected_uv - base_uv;
    var screen_direction = normal_xy;
    if (dot(screen_delta, screen_delta) > 0.00000001) {
        screen_direction = normalize(screen_delta);
    }

    // Convert authored strength to normalized back-buffer UV. The view-depth
    // attenuation mirrors the retail division by INTERPOLANT_ViewPos.y.
    let linear_view_depth = max(length(input.world - camera.camera_position.xyz), 0.0001);
    let offset_uv =
        screen_direction * strength / (source_dims * linear_view_depth);
    var displaced_uv = clamp(base_uv + offset_uv, vec2<f32>(0.0), vec2<f32>(1.0));

    // Retail distortionDepthFix cancels a displaced lookup when it would pull
    // an object that is in front of the distortion surface.
    let displaced_pixel = clamp(
        vec2<i32>(displaced_uv * source_dims),
        vec2<i32>(0),
        max_pixel,
    );
    let displaced_depth = textureLoad(scene_depth, displaced_pixel, 0);
    if (displaced_depth + 0.00001 < input.clip.z) {
        displaced_uv = base_uv;
    }

    return textureSampleLevel(scene_source, scene_sampler, displaced_uv, 0.0);
}
