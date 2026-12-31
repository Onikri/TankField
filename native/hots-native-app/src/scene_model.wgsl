struct Camera { view_projection: mat4x4<f32> };
struct Model { transform: mat4x4<f32>, tint: vec4<f32> };
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var<uniform> model: Model;
@group(1) @binding(0) var diffuse_texture: texture_2d<f32>;
@group(1) @binding(1) var diffuse_sampler: sampler;
struct ModelInput { @location(0) position: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) normal: vec3<f32> };
struct ModelOutput { @builtin(position) clip_position: vec4<f32>, @location(0) lighting: f32, @location(1) uv: vec2<f32> };
@vertex fn vs_model(input: ModelInput) -> ModelOutput {
    var output: ModelOutput;
    output.clip_position = camera.view_projection * model.transform * vec4<f32>(input.position, 1.0);
    let normal = normalize((model.transform * vec4<f32>(input.normal, 0.0)).xyz);
    output.lighting = max(dot(normal, normalize(vec3<f32>(0.5, 0.8, 0.35))), 0.18);
    output.uv = input.uv;
    return output;
}
@fragment fn fs_model(input: ModelOutput) -> @location(0) vec4<f32> {
    let color = textureSample(diffuse_texture, diffuse_sampler, input.uv);
    if color.a < 0.08 { discard; }
    return vec4<f32>(color.rgb * input.lighting, color.a * model.tint.a);
}
