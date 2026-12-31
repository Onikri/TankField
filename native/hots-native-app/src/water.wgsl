struct Camera {
    view_projection: mat4x4<f32>,
    light_view_projection: mat4x4<f32>,
    // xyz camera position, w shared scene clock
    camera_position: vec4<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var reflection_cube: texture_cube<f32>;
@group(1) @binding(1) var reflection_sampler: sampler;

struct WaterIn {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) authored_color: vec4<f32>,
    // xy = CWater State.UvRate, z = Specularity, w = SpecularScaler
    @location(3) flow_spec: vec4<f32>,
    // x = ReflectionDistortion, y = RefractionDistortion,
    // z = MinReflection, w = ReflectivityPower
    @location(4) optics: vec4<f32>,
    // x = local water depth, y = distance to coarse t3Water outer edge
    @location(5) shore: vec2<f32>,
    @location(6) tiling_freq: vec4<f32>,
    @location(7) scroll_vectors: vec4<f32>,
    // x = State.UvRotate, y = ReceiveShadows
    @location(8) water_state: vec4<f32>,
};

struct WaterOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) authored_color: vec4<f32>,
    @location(3) flow_spec: vec4<f32>,
    @location(4) optics: vec4<f32>,
    @location(5) shore: vec2<f32>,
    @location(6) tiling_freq: vec4<f32>,
    @location(7) scroll_vectors: vec4<f32>,
    @location(8) water_state: vec4<f32>,
};

fn rotate_uv(uv: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2<f32>(uv.x * c - uv.y * s, uv.x * s + uv.y * c);
}

fn wave_height(
    map_position: vec2<f32>,
    t: f32,
    tiling_freq: vec4<f32>,
    scroll_vectors: vec4<f32>,
    state: vec4<f32>,
    reflection_distortion: f32,
) -> f32 {
    // CWater carries two independently tiled/scrolled native wave layers.
    // TextureKey=DefaultWater is an engine-procedural resource in the retail
    // CASC (there is no file payload), so retain the two authored transforms
    // and evaluate their height carriers directly.
    let drift = state.xy * t;
    let uv0 = rotate_uv(
        map_position * tiling_freq.xy + scroll_vectors.xy * t + drift,
        state.z,
    );
    let uv1 = rotate_uv(
        map_position * tiling_freq.zw + scroll_vectors.zw * t - drift,
        -state.z,
    );
    let distortion_scale = clamp(reflection_distortion / 0.184, 0.12, 2.0);
    let tau = 6.28318530718;
    let w0 = sin((uv0.x + uv0.y * 0.37) * tau) * 0.030;
    let w1 = sin((uv1.x * -0.41 + uv1.y) * tau) * 0.022;
    let w2 = cos((uv0.x - uv1.y) * tau * 1.7) * 0.010;
    return (w0 + w1 + w2) * distortion_scale;
}

fn renderer_to_hots_direction(v: vec3<f32>) -> vec3<f32> {
    // Native renderer basis = (HotS X, HotS Z, -HotS Y).
    return vec3<f32>(v.x, -v.z, v.y);
}

@vertex fn vs_water(input: WaterIn) -> WaterOut {
    var out: WaterOut;
    let t = camera.camera_position.w;
    let ripple = wave_height(
        input.uv,
        t,
        input.tiling_freq,
        input.scroll_vectors,
        vec4<f32>(input.flow_spec.xy, input.water_state.x, input.water_state.y),
        input.optics.x,
    );
    let world = input.position + vec3<f32>(0.0, ripple, 0.0);
    out.world = world;
    out.uv = input.uv;
    out.authored_color = input.authored_color;
    out.flow_spec = input.flow_spec;
    out.optics = input.optics;
    out.shore = input.shore;
    out.tiling_freq = input.tiling_freq;
    out.scroll_vectors = input.scroll_vectors;
    out.water_state = input.water_state;
    out.clip = camera.view_projection * vec4<f32>(world, 1.0);
    return out;
}

@fragment fn fs_water(input: WaterOut) -> @location(0) vec4<f32> {
    let t = camera.camera_position.w;
    let eps = 0.08;
    let state = vec4<f32>(input.flow_spec.xy, input.water_state.x, input.water_state.y);
    let center = wave_height(input.uv, t, input.tiling_freq, input.scroll_vectors, state, input.optics.x);
    let hx = wave_height(input.uv + vec2<f32>(eps, 0.0), t, input.tiling_freq, input.scroll_vectors, state, input.optics.x) - center;
    let hz = wave_height(input.uv + vec2<f32>(0.0, eps), t, input.tiling_freq, input.scroll_vectors, state, input.optics.x) - center;
    let normal = normalize(vec3<f32>(-hx / eps, 1.0, -hz / eps));
    let view_direction = normalize(camera.camera_position.xyz - input.world);

    // CWater exposes both a minimum reflection and the Fresnel exponent.
    let ndotv = clamp(dot(normal, view_direction), 0.0, 1.0);
    let reflectivity_power = max(input.optics.w, 0.01);
    let fresnel_shape = pow(1.0 - ndotv, reflectivity_power);
    let min_reflection = clamp(input.optics.z, 0.0, 1.0);
    let fresnel = clamp(min_reflection + (1.0 - min_reflection) * fresnel_shape, 0.0, 1.0);

    let native_uv0 = rotate_uv(input.uv * input.tiling_freq.xy + input.scroll_vectors.xy * t, input.water_state.x);
    let native_uv1 = rotate_uv(input.uv * input.tiling_freq.zw + input.scroll_vectors.zw * t, -input.water_state.x);
    let flow0 = 0.5 + 0.5 * sin((native_uv0.x + native_uv0.y * 0.37) * 6.28318530718);
    let flow1 = 0.5 + 0.5 * cos((native_uv1.x * -0.41 + native_uv1.y) * 6.28318530718);
    let shimmer = clamp(flow0 * 0.58 + flow1 * 0.42, 0.0, 1.0);

    // Use the game-authored CWater State.Color as the optical basis instead of
    // a hard-coded cyan material. Alpha is preserved below as authored opacity.
    let authored = clamp(input.authored_color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let deep = authored * 0.25;
    let shallow = authored * (0.58 + shimmer * 0.20) + vec3<f32>(0.008, 0.015, 0.020);
    let eye_to_vertex = normalize(input.world - camera.camera_position.xyz);
    let reflected_direction = renderer_to_hots_direction(reflect(eye_to_vertex, normal));
    let reflected = textureSampleBias(
        reflection_cube,
        reflection_sampler,
        reflected_direction,
        -0.5,
    ).rgb;

    var color = mix(deep, shallow, 0.42 + shimmer * 0.18);
    color = mix(color, reflected, fresnel * 0.52);

    // Approximate the authored specular lobe from CWater State.Specularity and
    // SpecularScaler. This stays data-driven until the original water.fx pass
    // is translated directly.
    let light_direction = normalize(vec3<f32>(0.35, 0.82, -0.45));
    let half_direction = normalize(light_direction + view_direction);
    let spec_power = clamp(input.flow_spec.z, 1.0, 512.0);
    let specular = pow(clamp(dot(normal, half_direction), 0.0, 1.0), spec_power)
        * max(input.flow_spec.w, 0.0);
    color = color + vec3<f32>(specular);

    // RefractionDistortion controls the small moving brightness variation. It
    // must not become an opaque terrain-sized rectangle when the parameter is
    // large; keep it bounded and subordinate to authored alpha.
    let refraction_glint = shimmer * clamp(input.optics.y * 8.0, 0.0, 0.16);
    color = color + authored * refraction_glint;

    // t3Water occupancy is authored as coarse rectangles. The retail water
    // pass hides those bounds with shoreline/refraction treatment; without it
    // they show up as obvious cyan squares. Fade where the water meets terrain
    // and at an outer occupancy edge, and keep CWater colour translucent.
    // t3Water regions are coarse authored rectangles. Geometry clipping already
    // removes terrain-covered fragments; never fade the *outer map-side* edge to
    // zero, otherwise the rivers appear to vanish at the sides of Cursed Hollow.
    // Keep only a gentle shoreline/depth softening here.
    let depth_fade = mix(0.58, 1.0, smoothstep(0.015, 0.55, input.shore.x));
    let edge_soft = mix(0.78, 1.0, smoothstep(0.04, 0.90, input.shore.y));
    let authored_alpha = clamp(input.authored_color.a, 0.08, 0.80);
    let optical_alpha = authored_alpha * 0.56 + fresnel * 0.12 + refraction_glint * 0.18;
    let alpha = clamp(optical_alpha * depth_fade * edge_soft, 0.035, 0.62);
    return vec4<f32>(max(color, vec3<f32>(0.0)), alpha);
}
