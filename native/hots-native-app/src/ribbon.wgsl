struct Camera {
    view_projection: mat4x4<f32>,
    light_view_projection: mat4x4<f32>,
    camera_position: vec4<f32>,
};

struct RibbonMaterial {
    channel: vec4<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var ribbon_texture: texture_2d<f32>;
@group(1) @binding(1) var ribbon_sampler: sampler;
@group(1) @binding(2) var<uniform> material: RibbonMaterial;

struct RibbonVertexIn {
    @location(0) position_width: vec4<f32>,
    @location(1) tangent_side: vec4<f32>,
    @location(2) uv_pad: vec4<f32>,
    @location(3) color: vec4<f32>,
};

struct RibbonVertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

fn choose_channel(texel: vec4<f32>, source: f32) -> vec4<f32> {
    if (source < 0.5) { return vec4<f32>(texel.rgb, 1.0); }
    if (source < 1.5) { return texel; }
    if (source < 2.5) { return texel.aaaa; }
    if (source < 3.5) { return texel.rrrr; }
    if (source < 4.5) { return texel.gggg; }
    return texel.bbbb;
}

@vertex fn vs_ribbon(input: RibbonVertexIn) -> RibbonVertexOut {
    var out: RibbonVertexOut;
    let toward_camera = normalize(camera.camera_position.xyz - input.position_width.xyz);
    var right = cross(toward_camera, input.tangent_side.xyz);
    if (dot(right, right) > 0.0001) {
        right = normalize(right);
    } else {
        right = vec3<f32>(1.0, 0.0, 0.0);
    }
    let world = input.position_width.xyz
        + right * input.tangent_side.w * input.position_width.w;
    out.clip = camera.view_projection * vec4<f32>(world, 1.0);
    out.uv = input.uv_pad.xy;
    out.color = input.color;
    return out;
}

@fragment fn fs_ribbon(input: RibbonVertexOut) -> @location(0) vec4<f32> {
    let sampled = choose_channel(
        textureSampleBias(ribbon_texture, ribbon_sampler, input.uv, -0.75),
        material.channel.x,
    );
    let color = sampled * input.color;
    if (color.a < 0.015) {
        discard;
    }
    return color;
}
