// The glow and tone mapping passes of the game, from the pixel shaders of the
// captured frames: downsample 325958e83755, blur 6c6624168644, tone 187a2cf10fd6.

struct PostprocessUniform {
    // x=HDRExposure, y=HDRWhitePoint, z=HDRBloomThreshold, w=OperatorHDR
    hdr: vec4<f32>,
    inverse_view_projection: mat4x4<f32>,
    // x=min map X, y=min map Y, z=1/span X, w=1/span Y
    fog_world: vec4<f32>,
    // x=enabled, y=team, z=explored light, w=unexplored light
    fog_params: vec4<f32>,
};

// The scene for the downsample and the tone pass, a glow target for the blur.
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var<uniform> post: PostprocessUniform;
@group(0) @binding(3) var scene_depth: texture_depth_2d;
@group(0) @binding(4) var team_fog: texture_2d<f32>;
@group(0) @binding(5) var team_fog_sampler: sampler;
@group(0) @binding(6) var glow: texture_2d<f32>;
@group(0) @binding(7) var color_map: texture_3d<f32>;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex fn vs_fullscreen(@builtin(vertex_index) vertex_index: u32) -> VsOut {
    // One oversized triangle covers the full render target.
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0),
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(2.0, 1.0),
        vec2<f32>(0.0, -1.0),
    );
    var out: VsOut;
    out.clip = vec4<f32>(positions[vertex_index], 0.0, 1.0);
    out.uv = uvs[vertex_index];
    return out;
}

fn source_sample(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(source, linear_sampler, uv, 0.0);
}

// Into the quarter target: four linear taps of the scene, then what is above
// HDRBloomThreshold, in all four channels.
@fragment fn fs_glow_downsample(input: VsOut) -> @location(0) vec4<f32> {
    let texel = vec2<f32>(1.0) / vec2<f32>(textureDimensions(source));
    var sum = source_sample(input.uv + texel * vec2<f32>(-1.5, -1.5));
    sum += source_sample(input.uv + texel * vec2<f32>(0.5, -1.5));
    sum += source_sample(input.uv + texel * vec2<f32>(-1.5, 0.5));
    sum += source_sample(input.uv + texel * vec2<f32>(0.5, 0.5));
    return max(sum * 0.25 - vec4<f32>(post.hdr.z), vec4<f32>(0.0));
}

// The kernel is in texels of the glow target, whatever its size.
fn blur(uv: vec2<f32>, axis: vec2<f32>) -> vec4<f32> {
    // x=offset in texels, y=weight; the weight of the centre is 0x3e196672.
    var taps = array<vec2<f32>, 8>(
        vec2<f32>(-7.2583264, 0.0064421804),
        vec2<f32>(-5.3157359, 0.037748009),
        vec2<f32>(-3.3793783, 0.12819529),
        vec2<f32>(-1.4474603, 0.25271213),
        vec2<f32>( 1.4474603, 0.25271213),
        vec2<f32>( 3.3793783, 0.12819529),
        vec2<f32>( 5.3157359, 0.037748009),
        vec2<f32>( 7.2583264, 0.0064421804),
    );
    let texel = axis / vec2<f32>(textureDimensions(source));
    var sum = source_sample(uv) * 0.14980486;
    for (var index = 0; index < 8; index++) {
        let at = clamp(uv + texel * taps[index].x, vec2<f32>(0.0), vec2<f32>(1.0));
        sum += source_sample(at) * taps[index].y;
    }
    return sum;
}

@fragment fn fs_glow_blur_x(input: VsOut) -> @location(0) vec4<f32> {
    return blur(input.uv, vec2<f32>(1.0, 0.0));
}

@fragment fn fs_glow_blur_y(input: VsOut) -> @location(0) vec4<f32> {
    return blur(input.uv, vec2<f32>(0.0, 1.0));
}

fn retail_tonemap_luminance(source_luma: f32) -> f32 {
    let src = max(source_luma, 0.0);
    let exposure = max(post.hdr.x, 0.00001);
    let white_point = max(post.hdr.y, 0.00001);
    let hdr_operator = u32(round(post.hdr.w));

    if (hdr_operator == 0u) {
        let x = src * exposure;
        let scaled = x * (1.0 + x / (white_point * white_point));
        return scaled / (1.0 + x);
    }
    if (hdr_operator == 1u) {
        return 1.0 - exp(-exposure * src);
    }
    if (hdr_operator == 2u) {
        return log(src + 1.0) / max(log(exposure + 1.0), 0.00001);
    }
    if (hdr_operator == 3u) {
        return src;
    }

    // OperatorHDR=4 (Filmic), the only one the game's shader cache has.
    let x = pow(src, 2.2) * exposure;
    return (x * (12.3 * x + 0.5)) / max(x * (12.3 * x + 4.0) + 0.02, 0.00001);
}

fn gameplay_fog_light(uv: vec2<f32>) -> f32 {
    if (post.fog_params.x < 0.5) {
        return 1.0;
    }
    let dimensions = textureDimensions(scene_depth);
    let pixel = vec2<i32>(
        i32(min(u32(clamp(uv.x, 0.0, 1.0) * f32(dimensions.x)), dimensions.x - 1u)),
        i32(min(u32(clamp(uv.y, 0.0, 1.0) * f32(dimensions.y)), dimensions.y - 1u)),
    );
    let depth = textureLoad(scene_depth, pixel, 0);
    if (depth >= 0.999999) {
        return 1.0;
    }

    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let world_h = post.inverse_view_projection * clip;
    if (abs(world_h.w) < 0.000001) {
        return 1.0;
    }
    let world = world_h.xyz / world_h.w;
    let map_position = vec2<f32>(world.x, -world.z);
    let fog_uv = (map_position - post.fog_world.xy) * post.fog_world.zw;
    if (any(fog_uv < vec2<f32>(0.0)) || any(fog_uv > vec2<f32>(1.0))) {
        return 1.0;
    }

    // R8 state is 0=unexplored, 128=explored, 255=visible. A single bilinear
    // fetch only feathers one 0.25-unit gameplay cell and leaves the VBL mask
    // visibly stair-stepped. Retail presentation filters the deterministic
    // visibility result over several cells while preserving its exact source
    // and occlusion semantics. This compact 9-tap kernel produces a roughly
    // 1.5-world-unit transition without changing the simulation grid.
    let fog_size = textureDimensions(team_fog, 0);
    let fog_texel = vec2<f32>(1.0 / f32(fog_size.x), 1.0 / f32(fog_size.y));
    var state = textureSample(team_fog, team_fog_sampler, fog_uv).r * 0.28;
    state += textureSample(team_fog, team_fog_sampler, fog_uv + fog_texel * vec2<f32>( 3.0,  0.0)).r * 0.12;
    state += textureSample(team_fog, team_fog_sampler, fog_uv + fog_texel * vec2<f32>(-3.0,  0.0)).r * 0.12;
    state += textureSample(team_fog, team_fog_sampler, fog_uv + fog_texel * vec2<f32>( 0.0,  3.0)).r * 0.12;
    state += textureSample(team_fog, team_fog_sampler, fog_uv + fog_texel * vec2<f32>( 0.0, -3.0)).r * 0.12;
    state += textureSample(team_fog, team_fog_sampler, fog_uv + fog_texel * vec2<f32>( 5.0,  5.0)).r * 0.06;
    state += textureSample(team_fog, team_fog_sampler, fog_uv + fog_texel * vec2<f32>(-5.0,  5.0)).r * 0.06;
    state += textureSample(team_fog, team_fog_sampler, fog_uv + fog_texel * vec2<f32>( 5.0, -5.0)).r * 0.06;
    state += textureSample(team_fog, team_fog_sampler, fog_uv + fog_texel * vec2<f32>(-5.0, -5.0)).r * 0.06;
    let explored = smoothstep(0.08, 0.43, state);
    let visible = smoothstep(0.48, 0.90, state);
    let hidden_light = mix(post.fog_params.w, post.fog_params.z, explored);
    return mix(hidden_light, 1.0, visible);
}

// The target is plain UNORM, never sRGB: the value written here is already the
// display value, as in the game.
@fragment fn fs_tonemap(input: VsOut) -> @location(0) vec4<f32> {
    let fog_light = gameplay_fog_light(input.uv);

    // The scene is point sampled (same size as the target), the glow linearly.
    var colour = textureLoad(source, vec2<i32>(input.clip.xy), 0).rgb
        + textureSampleLevel(glow, linear_sampler, input.uv, 0.0).rgb;
    // The luminance weights of hdr.fx; very bright pixels lose saturation.
    let luma = abs(dot(colour, vec3<f32>(0.35, 0.50, 0.125)));
    var mapped = vec3<f32>(0.0);
    if (luma > 0.0) {
        colour += saturate((luma - 1.5) / luma) * (vec3<f32>(luma) - colour);
        mapped = colour * retail_tonemap_luminance(luma) / luma;
    }
    // The colour table of the map's light.
    let at = saturate(mapped + vec3<f32>(0.5 / 16.0));
    let graded = textureSampleLevel(color_map, linear_sampler, at, 0.0).rgb;

    // Gameplay fog is a translucent screen-space veil, applied to the finished
    // colour (our own stand-in, not the game's pass).
    let fog_amount = 1.0 - fog_light;
    let fog_tint = vec3<f32>(0.012, 0.020, 0.032) * fog_amount;
    let fogged = graded * fog_light + fog_tint;
    return vec4<f32>(max(fogged, vec3<f32>(0.0)), 1.0);
}
