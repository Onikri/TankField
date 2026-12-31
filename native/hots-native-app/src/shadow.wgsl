struct Camera {
    view_projection: mat4x4<f32>,
    light_view_projection: mat4x4<f32>,
    camera_position: vec4<f32>,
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
@group(1) @binding(0) var<storage, read> bone_palette: array<mat4x4<f32>>;

// Reuse the normal actor material bind group for alpha-tested shadow casters.
// Retail shadow capture contains pixel-shader permutations rather than a pure
// depth-only pass, which is required for foliage/fence/cloth cutouts.
@group(2) @binding(2) var alpha_tex: texture_2d<f32>;
@group(2) @binding(3) var alpha2_tex: texture_2d<f32>;
@group(2) @binding(8) var material_sampler: sampler;
@group(2) @binding(9) var<uniform> material: Material;

struct ShadowVertexIn {
    @location(0) position: vec3<f32>,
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
};

struct ShadowVertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv0: vec2<f32>,
    @location(1) uv1: vec2<f32>,
    @location(2) uv2: vec2<f32>,
    @location(3) uv3: vec2<f32>,
    @location(4) local: vec3<f32>,
    @location(5) world: vec3<f32>,
    @location(6) vertex_alpha: f32,
};

@vertex fn vs_shadow(input: ShadowVertexIn) -> ShadowVertexOut {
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
    var out: ShadowVertexOut;
    out.clip = camera.light_view_projection * world;
    out.uv0 = input.uv0;
    out.uv1 = input.uv1;
    out.uv2 = input.uv2;
    out.uv3 = input.uv3;
    out.local = local.xyz;
    out.world = world.xyz;
    out.vertex_alpha = input.vertex_color.a;
    return out;
}

fn shadow_raw_uv(input: ShadowVertexOut, source: u32) -> vec2<f32> {
    if (source == 1u) { return input.uv1; }
    if (source == 9u) { return input.uv2; }
    if (source == 10u) { return input.uv3; }
    if (source == 4u) { return input.local.xz; }
    if (source == 5u) { return input.world.xz; }
    if (source == 11u) { return input.local.zy; }
    if (source == 12u) { return input.local.xy; }
    if (source == 13u) { return input.world.zy; }
    if (source == 14u) { return input.world.xy; }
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

fn shadow_layer_uv(input: ShadowVertexOut, slot: u32) -> vec2<f32> {
    let layer_info = material.layer_meta[slot];
    var uv = shadow_raw_uv(input, layer_info.y);
    uv = uv * material.uv_transform.x + vec2<f32>(material.uv_transform.y);

    let authored = material.layer_uv[slot];
    let params = material.layer_params[slot];
    uv = move_layer_uv(uv, authored, params.w, layer_info.x);

    let flags = layer_info.x;
    // Apply local wrap/clamp before any atlas mapping so offsets such as -1
    // stay within the authored layer rather than jumping to a neighbour cell.
    if ((flags & 0x4u) != 0u) { uv.x = fract(uv.x); } else { uv.x = clamp(uv.x, 0.0, 1.0); }
    if ((flags & 0x8u) != 0u) { uv.y = fract(uv.y); } else { uv.y = clamp(uv.y, 0.0, 1.0); }

    let flip = material.layer_flipbook[slot];
    if (flip.x > 1u || flip.y > 1u) {
        uv = flipbook_uv(uv, flip.x, flip.y, flip.z);
    }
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

fn shadow_layer_alpha(texel: vec4<f32>, slot: u32) -> f32 {
    let params = material.layer_params[slot];
    let layer_info = material.layer_meta[slot];
    var layer_source = texel;
    if ((layer_info.x & 0x400u) != 0u) {
        layer_source = material.layer_color[slot];
    }
    var result = choose_channel(layer_source, layer_info.z);
    result.a *= params.z;
    if ((layer_info.x & 0x10u) != 0u) {
        result = vec4<f32>(1.0) - result;
    }
    result = result * params.x + vec4<f32>(params.y);
    if ((layer_info.x & 0x20u) != 0u) {
        result = clamp(result, vec4<f32>(0.0), vec4<f32>(1.0));
    }
    return result.a;
}

@fragment fn fs_shadow(input: ShadowVertexOut) {
    var opacity = material.uv_transform.w;
    if (material.render_flags.y > 0.5) {
        opacity *= input.vertex_alpha;
    }
    if (material.layer_meta[2].w != 0u) {
        opacity *= shadow_layer_alpha(
            textureSampleBias(alpha_tex, material_sampler, shadow_layer_uv(input, 2u), -0.75),
            2u,
        );
    }
    if (material.layer_meta[3].w != 0u) {
        opacity *= shadow_layer_alpha(
            textureSampleBias(alpha2_tex, material_sampler, shadow_layer_uv(input, 3u), -0.75),
            3u,
        );
    }

    if (opacity < max(0.01, material.factors.z)) {
        discard;
    }
}
