struct Camera {
    view_projection: mat4x4<f32>,
    light_view_projection: mat4x4<f32>,
    // xyz = camera position, w = shared authored-effect clock in seconds
    camera_position: vec4<f32>,
    ambient_color: vec4<f32>,
    directional_colors: array<vec4<f32>, 3>,
    directional_directions: array<vec4<f32>, 3>,
    fog_color_density: vec4<f32>,
    // x=base height, y=density, z=height falloff, w=enabled
    fog_params: vec4<f32>,
    terrain_lighting: vec4<f32>,
};

struct ParticleEmitter {
    emitter: vec4<f32>,
    motion: vec4<f32>,
    acceleration_drag: vec4<f32>,
    area_radius: vec4<f32>,
    size_a: vec4<f32>,
    size_b: vec4<f32>,
    color_start: vec4<f32>,
    color_middle: vec4<f32>,
    color_end: vec4<f32>,
    color_start_b: vec4<f32>,
    color_middle_b: vec4<f32>,
    color_end_b: vec4<f32>,
    // columns, rows, phase-one duration, material texture channel
    atlas_shape: vec4<f32>,
    // phase-one start/end, phase-two start/end
    atlas_frames: vec4<f32>,
    // color midpoint, alpha midpoint, size midpoint, length/width ratio
    phase: vec4<f32>,
    // angle X/Y and spread X/Y in authored radians
    emission: vec4<f32>,
    // Columns of the emitter bone's bind-pose basis in renderer coordinates.
    rest_basis: array<vec4<f32>, 3>,
    // area type, emission type, particle type, M3 behavior flags
    modes: vec4<u32>,
    // randomize speed, lifetime, size and color
    randomization: vec4<f32>,
    // alpha cutoff, layer brightness, color multiply, color add
    material_params: vec4<f32>,
    // layer UV offset.xy and tiling.xy
    layer_uv0: vec4<f32>,
    // UV angle, static layer flipbook columns/rows/frame
    layer_uv1: vec4<f32>,
    // LAYR flags, UV source, M3 material blend mode, reserved
    layer_modes: vec4<u32>,
    // x = MAT_.depthBlendFalloff, y = soft-depth enabled, z = depth epsilon.
    depth_params: vec4<f32>,
    // emission rate, emit_count, spawn mode, local scene start time
    lifecycle: vec4<f32>,
    // AlphaMask, AlphaMask2, Normal, Specular, Emissive native LAYR state.
    secondary_params: array<vec4<f32>, 5>,
    secondary_uv: array<vec4<f32>, 5>,
    // flags, UV source, channel selector, presence
    secondary_meta: array<vec4<u32>, 5>,
    // rows, columns, default frame, reserved
    secondary_flipbook: array<vec4<u32>, 5>,
    // specularity, unshaded, emissive multiplier, emissive blend operation
    surface_params: vec4<f32>,
    // Compiled retail MADD "Rail" graph (hots_import::rail_material).
    // rail_header[0] = count, flags, diffuse | emissive << 16, alpha;
    // rail_header[1] = alpha-test value, alpha-test threshold.
    rail_header: array<vec4<u32>, 2>,
    rail_code: array<vec4<u32>, 64>,
    rail_consts: array<vec4<f32>, 64>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var particle_texture: texture_2d<f32>;
@group(1) @binding(1) var particle_sampler: sampler;
@group(1) @binding(2) var<uniform> emitter: ParticleEmitter;
@group(1) @binding(3) var particle_alpha_texture: texture_2d<f32>;
@group(1) @binding(4) var particle_alpha2_texture: texture_2d<f32>;
@group(1) @binding(5) var particle_normal_texture: texture_2d<f32>;
@group(1) @binding(6) var particle_specular_texture: texture_2d<f32>;
@group(1) @binding(7) var particle_emissive_texture: texture_2d<f32>;
@group(2) @binding(0) var<storage, read> bone_palette: array<mat4x4<f32>>;

struct ParticleDepth {
    inverse_view_projection: mat4x4<f32>,
};

@group(3) @binding(0) var particle_scene_depth: texture_depth_2d;
@group(3) @binding(1) var<uniform> particle_depth: ParticleDepth;

struct ParticleInstanceIn {
    @location(0) model_0: vec4<f32>,
    @location(1) model_1: vec4<f32>,
    @location(2) model_2: vec4<f32>,
    @location(3) model_3: vec4<f32>,
    @location(4) seed: vec4<f32>,
    @location(5) team_color_use: vec4<f32>,
    @location(6) runtime: vec4<f32>,
    @builtin(vertex_index) vertex_index: u32,
};

struct ParticleOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) base_uv: vec2<f32>,
    @location(3) particle_frame: f32,
    @location(4) world: vec3<f32>,
    @location(5) axis_right: vec3<f32>,
    @location(6) axis_up: vec3<f32>,
    @location(7) @interpolate(flat) team_color_use: vec4<f32>,
    // Normalized particle age (retail particle VS o6.w, RailParticleAgePass).
    @location(8) age: f32,
};

fn phased_float(start: f32, middle: f32, finish: f32, t: f32, midpoint: f32) -> f32 {
    if (t < midpoint) {
        return mix(start, middle, t / max(midpoint, 0.0001));
    }
    return mix(middle, finish, (t - midpoint) / max(1.0 - midpoint, 0.0001));
}

fn hash(value: f32) -> f32 {
    return fract(sin(value * 12.9898 + 78.233) * 43758.5453);
}

fn random_sphere(seed_a: f32, seed_b: f32) -> vec3<f32> {
    let z = seed_a * 2.0 - 1.0;
    let angle = seed_b * 6.28318530718;
    let ring = sqrt(max(0.0, 1.0 - z * z));
    return vec3<f32>(cos(angle) * ring, z, sin(angle) * ring);
}

fn bind_pose_vector(local: vec3<f32>) -> vec3<f32> {
    return emitter.rest_basis[0].xyz * local.x
        + emitter.rest_basis[1].xyz * local.y
        + emitter.rest_basis[2].xyz * local.z;
}

fn choose_channel(texel: vec4<f32>, source: f32) -> vec4<f32> {
    if (source < 0.5) { return vec4<f32>(texel.rgb, 1.0); }
    if (source < 1.5) { return texel; }
    if (source < 2.5) { return texel.aaaa; }
    if (source < 3.5) { return texel.rrrr; }
    if (source < 4.5) { return texel.gggg; }
    return texel.bbbb;
}

// Runtime D3D11 capture proves that particle opacity is a separate scalar
// expression. CHANNELSELECT_RGB means "RGB contributes colour" and does not
// imply that source texture alpha is coverage. Other compiled variants select
// A/R/G/B explicitly (for example R*R, G, or A*A masks).
fn choose_opacity_channel(texel: vec4<f32>, source: f32) -> f32 {
    if (source < 0.5) { return 1.0; }
    if (source < 2.5) { return texel.a; }
    if (source < 3.5) { return texel.r; }
    if (source < 4.5) { return texel.g; }
    return texel.b;
}

fn particle_layer_math(
    texel_in: vec4<f32>,
    source: f32,
    flags: u32,
    multiply_value: f32,
    add_value: f32,
    map_alpha: f32,
    rgb_alpha_fallback: bool,
) -> vec4<f32> {
    var result = choose_channel(texel_in, source);
    var opacity = choose_opacity_channel(texel_in, source);

    // Runtime capture proved RGB is not *universally* alpha-driven, but the
    // 4.9.3 corpus also contained unmasked particle cards whose authored RGB
    // layer stores coverage in the bitmap A channel. Keep that useful case
    // without contaminating materials that carry explicit AlphaMask layers.
    if (source < 0.5 && rgb_alpha_fallback) {
        opacity = texel_in.a;
    }
    result.a = opacity * map_alpha;

    // Retail layer order recovered from runtime bytecode and MAT_/LAYR:
    // channel -> mapAlpha -> invert -> multiply/add -> clamp.
    if ((flags & 0x10u) != 0u) {
        result = vec4<f32>(1.0) - result;
    }
    result = result * multiply_value + vec4<f32>(add_value);
    if ((flags & 0x20u) != 0u) {
        result = clamp(result, vec4<f32>(0.0), vec4<f32>(1.0));
    }
    return result;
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

fn transformed_layer_uv(base_uv: vec2<f32>) -> vec2<f32> {
    let flags = emitter.layer_modes.x;
    var uv = move_layer_uv(base_uv, emitter.layer_uv0, emitter.layer_uv1.x, flags);
    // Repeat must stay continuous until textureSample. Calling fract() here
    // creates a derivative discontinuity at every tile edge and produces the
    // wrong mip LOD (the rectangular particle-card borders fixed in 4.16.2).
    // The particle sampler is hardware Repeat, so only Clamp layers need work.
    if ((flags & 0x4u) == 0u) {
        uv.x = clamp(uv.x, 0.0, 1.0);
    }
    if ((flags & 0x8u) == 0u) {
        uv.y = clamp(uv.y, 0.0, 1.0);
    }
    return uv;
}

fn flipbook_uv(local_uv: vec2<f32>, columns: f32, rows: f32, frame_value: f32) -> vec2<f32> {
    let safe_columns = max(floor(columns), 1.0);
    let safe_rows = max(floor(rows), 1.0);
    let atlas_count = max(safe_columns * safe_rows, 1.0);
    // Retail PAR flipbook keys select a discrete cell. Nearest integer avoids
    // blending frame coordinates across neighboring atlas cells.
    let rounded_frame = floor(frame_value + 0.5);
    let frame = rounded_frame - floor(rounded_frame / atlas_count) * atlas_count;
    let cell = vec2<f32>(1.0 / safe_columns, 1.0 / safe_rows);
    let cell_xy = vec2<f32>(
        frame - floor(frame / safe_columns) * safe_columns,
        floor(frame / safe_columns),
    );
    return (cell_xy + local_uv) * cell;
}

fn secondary_layer_uv(base_uv: vec2<f32>, slot: u32, particle_frame: f32) -> vec2<f32> {
    let layer_meta_value = emitter.secondary_meta[slot];
    let params = emitter.secondary_params[slot];
    let authored = emitter.secondary_uv[slot];
    var uv = move_layer_uv(base_uv, authored, params.w, layer_meta_value.x);

    // LAYR address flags are defined in the layer's LOCAL UV domain. Apply
    // them before moving the coordinate into a particle-atlas cell. The old
    // renderer did this after flipbook placement, so a smoke AlphaMask with
    // uv_offset.y=-1 wrapped to a different 8x8 atlas row than Diffuse and
    // exposed the rectangular background of the BC3 card.
    // Preserve derivatives for Repeat layers; hardware sampler addressing
    // performs the wrap after LOD selection.
    if ((layer_meta_value.x & 0x4u) == 0u) {
        uv.x = clamp(uv.x, 0.0, 1.0);
    }
    if ((layer_meta_value.x & 0x8u) == 0u) {
        uv.y = clamp(uv.y, 0.0, 1.0);
    }

    let uses_particle_uv = layer_meta_value.y == 6u || (layer_meta_value.x & 0x100u) != 0u;
    if (uses_particle_uv) {
        uv = flipbook_uv(uv, emitter.atlas_shape.x, emitter.atlas_shape.y, particle_frame);
    } else {
        let flip = emitter.secondary_flipbook[slot];
        if (flip.x > 1u || flip.y > 1u) {
            let rows = max(f32(flip.x), 1.0);
            let columns = max(f32(flip.y), 1.0);
            let frame_count = rows * columns;
            let tick = floor(camera.camera_position.w * 24.0);
            let frame = f32(flip.z) + (tick - floor(tick / frame_count) * frame_count);
            uv = flipbook_uv(uv, columns, rows, frame);
        }
    }
    return uv;
}

fn secondary_layer_math(texel_in: vec4<f32>, slot: u32) -> vec4<f32> {
    let layer_meta_value = emitter.secondary_meta[slot];
    let params = emitter.secondary_params[slot];
    return particle_layer_math(
        texel_in,
        f32(layer_meta_value.z),
        layer_meta_value.x,
        params.x,
        params.y,
        params.z,
        false,
    );
}

fn secondary_alpha_value(texel_in: vec4<f32>, slot: u32) -> f32 {
    return secondary_layer_math(texel_in, slot).a;
}

fn combine_particle_layer(
    color: vec3<f32>,
    layer: vec4<f32>,
    operation: f32,
    team_color_use: vec4<f32>,
) -> vec3<f32> {
    if (operation < 0.5) { return color * layer.rgb; }
    if (operation < 1.5) { return color * layer.rgb * 2.0; }
    if (operation < 2.5) { return color + layer.rgb * layer.a; }
    if (operation < 3.5) { return mix(color, layer.rgb, layer.a); }
    if (operation < 4.5) {
        if (team_color_use.w <= 0.001) { return color; }
        return color + team_color_use.rgb * clamp(max(layer.a, 0.0), 0.0, 1.0);
    }
    if (operation < 5.5) {
        if (team_color_use.w <= 0.001) { return color; }
        return color + team_color_use.rgb * layer.a;
    }
    if (operation < 6.5) { return color + layer.rgb; }
    return color + layer.rgb * layer.a;
}

fn retail_particle_fog_density(world: vec3<f32>) -> f32 {
    if (camera.fog_params.w <= 0.0) { return 0.0; }
    let density = max(camera.fog_params.y, 0.0);
    let falloff = max(camera.fog_params.z, 0.0);
    let base_height = camera.fog_params.x;
    let view_vector = world - camera.camera_position.xyz;
    let distance_to_eye = length(view_vector);
    if (distance_to_eye <= 0.00001 || density <= 0.0) { return 0.0; }

    var integrated = density * distance_to_eye
        * exp(clamp((base_height - camera.camera_position.y) * falloff, -88.0, 88.0));
    if (abs(view_vector.y) > 0.01) {
        let t = falloff * view_vector.y;
        if (abs(t) > 0.000001) {
            let clamped_t = clamp(t, -88.0, 88.0);
            integrated *= (1.0 - exp(-clamped_t)) / clamped_t;
        }
    }
    return clamp(integrated, 0.0, 1.0);
}

@vertex fn vs_particle(input: ParticleInstanceIn) -> ParticleOut {
    var out: ParticleOut;
    let model = mat4x4<f32>(input.model_0, input.model_1, input.model_2, input.model_3);
    var skin = bone_palette[u32(max(emitter.emitter.w, 0.0))];
    // A recorded match lets every particle out by itself: x = its age, z = its matrix already has the bone at its
    // birth, w = how much is seen of the model.
    let single = input.runtime.y > 1.5;
    if (single && input.runtime.z > 0.5) {
        skin = mat4x4<f32>(
            vec4<f32>(1.0, 0.0, 0.0, 0.0),
            vec4<f32>(0.0, 1.0, 0.0, 0.0),
            vec4<f32>(0.0, 0.0, 1.0, 0.0),
            vec4<f32>(0.0, 0.0, 0.0, 1.0),
        );
    }

    let h0 = hash(input.seed.x * 19.17 + input.seed.y * 3.11 + 0.31);
    let h1 = hash(input.seed.y * 23.73 + input.seed.z * 5.19 + 0.53);
    let h2 = hash(input.seed.z * 29.41 + input.seed.w * 7.31 + 0.79);
    let h3 = hash(input.seed.w * 31.97 + input.seed.x * 9.17 + 1.07);

    var lifetime_mix = 0.0;
    if (emitter.randomization.y > 0.5) {
        lifetime_mix = input.seed.z;
    }
    let lifetime = max(mix(emitter.motion.z, emitter.motion.w, lifetime_mix), 0.001);
    let local_start = select(emitter.lifecycle.w, input.runtime.x, input.runtime.y > 0.5);
    let local_clock = max(camera.camera_position.w - local_start, 0.0);
    let init_burst = emitter.lifecycle.z > 0.5;
    var age = 0.0;
    var normalized_age = 0.0;
    var particle_alive = true;
    if (single) {
        age = input.runtime.x;
        particle_alive = age <= lifetime;
        normalized_age = clamp(age / lifetime, 0.0, 1.0);
    } else if (init_burst) {
        // simulate_init is an authored one-shot. Stagger the initial burst by a
        // small fraction of its lifetime so fountains/mist don't form one flat
        // synchronized card, then let it expire instead of wrapping forever.
        let burst_spread = min(0.10, lifetime * 0.12);
        age = local_clock - input.seed.x * burst_spread;
        particle_alive = age >= 0.0 && age <= lifetime;
        normalized_age = clamp(age / lifetime, 0.0, 1.0);
    } else {
        // Continuous emitters are represented as a steady-state ring. The
        // placement-local clock keeps newly revealed actors/effects from
        // inheriting arbitrary global age while retaining deterministic seeds.
        normalized_age = fract(local_clock / lifetime + input.seed.x);
        age = normalized_age * lifetime;
    }

    let area_type = emitter.modes.x;
    let area = emitter.area_radius.xyz;
    let radius = emitter.area_radius.w;
    let radial_angle = h0 * 6.28318530718;
    let radial_radius = sqrt(h1) * radius;
    var spawn_offset = vec3<f32>(0.0);
    if (area_type == 1u) {
        spawn_offset = vec3<f32>((h0 - 0.5) * area.x, 0.0, (h1 - 0.5) * area.z);
    } else if (area_type == 2u) {
        spawn_offset = random_sphere(h0, h1) * (pow(max(h2, 0.0001), 1.0 / 3.0) * radius);
    } else if (area_type == 3u) {
        spawn_offset = vec3<f32>((h0 - 0.5) * area.x, (h1 - 0.5) * area.y, (h2 - 0.5) * area.z);
    } else if (area_type == 4u) {
        spawn_offset = vec3<f32>(
            cos(radial_angle) * radial_radius,
            (h2 - 0.5) * area.y,
            sin(radial_angle) * radial_radius,
        );
    } else if (area_type == 5u) {
        spawn_offset = vec3<f32>(cos(radial_angle) * radial_radius, 0.0, sin(radial_angle) * radial_radius);
    }

    let angle_x = emitter.emission.x + (h2 - 0.5) * emitter.emission.z;
    let angle_y = emitter.emission.y + (h3 - 0.5) * emitter.emission.w;
    let cos_x = cos(angle_x);
    // M3 is Z-up; all other values in this shader use renderer Y-up.
    let authored_direction = vec3<f32>(
        sin(angle_y) * cos_x,
        -sin(angle_x),
        cos(angle_y) * cos_x,
    );
    var direction = vec3<f32>(authored_direction.x, authored_direction.z, -authored_direction.y);
    let emission_type = emitter.modes.y;
    if (emission_type == 1u) {
        direction = normalize(spawn_offset + vec3<f32>(0.00001, 0.0, 0.0));
        if (dot(spawn_offset, spawn_offset) < 0.000001) {
            direction = random_sphere(h2, h3);
        }
    } else if (emission_type == 2u) {
        direction = vec3<f32>(0.0, select(-1.0, 1.0, h3 >= 0.5), 0.0);
    } else if (emission_type == 3u) {
        direction = random_sphere(h2, h3);
    }

    // PAR_ volume and direction are local to emitter.bone. The skin matrix is
    // currentBone * inverseBind and therefore only supplies the animated
    // delta; apply the bind-pose bone basis before that delta.
    let bind_spawn = skin * vec4<f32>(
        emitter.emitter.xyz + bind_pose_vector(spawn_offset),
        1.0,
    );
    let animated_direction_raw = (skin * vec4<f32>(bind_pose_vector(direction), 0.0)).xyz;
    let animated_direction = normalize(animated_direction_raw + vec3<f32>(0.000001, 0.0, 0.0));
    var speed_mix = 0.0;
    if (emitter.randomization.x > 0.5) {
        speed_mix = input.seed.w;
    }
    let speed = mix(emitter.motion.x, emitter.motion.y, speed_mix);
    let drag = max(emitter.acceleration_drag.w, 0.0);
    var travel = speed * age;
    var drag_factor = 1.0;
    if (drag > 0.0001) {
        drag_factor = exp(-drag * age);
        travel = speed * (1.0 - drag_factor) / drag;
    }
    let animated_center = bind_spawn.xyz
        + animated_direction * travel
        + 0.5 * emitter.acceleration_drag.xyz * age * age;
    var world_center = (model * vec4<f32>(animated_center, 1.0)).xyz;
    let spawn_world = (model * vec4<f32>(bind_spawn.xyz, 1.0)).xyz;
    let velocity_object = animated_direction * speed * drag_factor + emitter.acceleration_drag.xyz * age;
    let velocity_world = (model * vec4<f32>(velocity_object, 0.0)).xyz;

    var size_mix = 0.0;
    if (emitter.randomization.z > 0.5) {
        size_mix = hash(input.seed.x * 37.13 + 1.1);
    }
    let sizes = mix(emitter.size_a.xyz, emitter.size_b.xyz, size_mix);
    let model_scale = max(length(model[0].xyz), max(length(model[1].xyz), length(model[2].xyz)));
    let size = max(
        phased_float(sizes.x, sizes.y, sizes.z, normalized_age, emitter.phase.z) * model_scale,
        0.001,
    );

    var color_mix = 0.0;
    if (emitter.randomization.w > 0.5) {
        color_mix = hash(input.seed.y * 41.37 + 0.9);
    }
    let color_start = mix(emitter.color_start, emitter.color_start_b, color_mix);
    let color_middle = mix(emitter.color_middle, emitter.color_middle_b, color_mix);
    let color_end = mix(emitter.color_end, emitter.color_end_b, color_mix);
    let rgb = vec3<f32>(
        phased_float(color_start.r, color_middle.r, color_end.r, normalized_age, emitter.phase.x),
        phased_float(color_start.g, color_middle.g, color_end.g, normalized_age, emitter.phase.x),
        phased_float(color_start.b, color_middle.b, color_end.b, normalized_age, emitter.phase.x),
    );
    let alpha = phased_float(
        color_start.a,
        color_middle.a,
        color_end.a,
        normalized_age,
        emitter.phase.y,
    );
    let runtime_opacity = select(
        select(1.0, input.runtime.w, single),
        clamp(-input.team_color_use.w, 0.0, 1.0),
        input.team_color_use.w < 0.0,
    );
    out.color = vec4<f32>(
        rgb,
        select(0.0, alpha, particle_alive) * runtime_opacity,
    );

    let toward_camera = normalize(camera.camera_position.xyz - world_center);
    var axis_right = cross(vec3<f32>(0.0, 1.0, 0.0), toward_camera);
    var axis_up = vec3<f32>(0.0, 1.0, 0.0);
    if (dot(axis_right, axis_right) > 0.0001) {
        axis_right = normalize(axis_right);
        axis_up = normalize(cross(toward_camera, axis_right));
    } else {
        axis_right = vec3<f32>(1.0, 0.0, 0.0);
    }
    var width = size;
    var height = size;
    let particle_type = emitter.modes.z;
    let ratio = max(emitter.phase.w, 0.01);
    if (particle_type == 6u) {
        height = size * ratio;
    } else if (particle_type == 1u && dot(velocity_world, velocity_world) > 0.000001) {
        let travel_direction = normalize(velocity_world);
        axis_right = cross(toward_camera, travel_direction);
        if (dot(axis_right, axis_right) > 0.0001) {
            axis_right = normalize(axis_right);
        } else {
            axis_right = vec3<f32>(1.0, 0.0, 0.0);
        }
        axis_up = travel_direction;
        // Retail speed-scaled particle VS (shader cache group 4, VS 292):
        // length = size * L * max(1, |v|), but never longer than the path
        // travelled since spawn: the streak trails from the particle back
        // toward its emission point. Without the cap the card is ~34x its
        // size for Deathwing Molten Flame (|v| ~ 17) and leaves the stream.
        let speed_now = length(velocity_world);
        let travelled = length(world_center - spawn_world);
        var stretched = size * ratio * max(1.0, speed_now);
        if (stretched > travelled) {
            stretched = max(travelled, size);
        }
        height = stretched;
        // Trail behind the particle: the leading edge stays on the particle.
        world_center = world_center - travel_direction * (0.5 * max(stretched - size, 0.0));
    } else if (particle_type == 7u && dot(velocity_world, velocity_world) > 0.000001) {
        // Emitter-oriented cards keep their authored travel direction as an
        // in-plane axis. Treating velocity as the plane normal turns smoke and
        // mist edge-on (and makes it look perpendicular to its host object).
        let travel_direction = normalize(velocity_world);
        let camera_plane_direction = travel_direction
            - toward_camera * dot(travel_direction, toward_camera);
        if (dot(camera_plane_direction, camera_plane_direction) > 0.0001) {
            axis_up = normalize(camera_plane_direction);
            axis_right = normalize(cross(toward_camera, axis_up));
        } else {
            axis_right = vec3<f32>(1.0, 0.0, 0.0);
            axis_up = normalize(cross(axis_right, toward_camera));
        }
    } else if (particle_type == 9u) {
        let ray = world_center - spawn_world;
        let ray_length = length(ray);
        if (ray_length > 0.0001) {
            let ray_direction = ray / ray_length;
            world_center = (world_center + spawn_world) * 0.5;
            axis_right = cross(toward_camera, ray_direction);
            if (dot(axis_right, axis_right) > 0.0001) {
                axis_right = normalize(axis_right);
            } else {
                axis_right = vec3<f32>(1.0, 0.0, 0.0);
            }
            axis_up = ray_direction;
            width = size * ratio;
            height = max(size, ray_length);
        }
    }

    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-0.5, -0.5),
        vec2<f32>( 0.5, -0.5),
        vec2<f32>( 0.5,  0.5),
        vec2<f32>(-0.5, -0.5),
        vec2<f32>( 0.5,  0.5),
        vec2<f32>(-0.5,  0.5),
    );
    let corner = corners[input.vertex_index];
    let world = world_center + axis_right * corner.x * width + axis_up * corner.y * height;
    out.clip = camera.view_projection * vec4<f32>(world, 1.0);

    let base_uv = corner * vec2<f32>(1.0, -1.0) + vec2<f32>(0.5);
    out.base_uv = base_uv;
    out.world = world;
    out.axis_right = axis_right;
    out.axis_up = axis_up;
    out.team_color_use = vec4<f32>(
        input.team_color_use.rgb,
        max(input.team_color_use.w, 0.0),
    );

    // PAR_ owns the particle-frame timeline; each LAYR independently decides
    // whether it consumes this frame (UV source 6 / particle flipbook flag).
    let columns = max(floor(emitter.atlas_shape.x), 1.0);
    let rows = max(floor(emitter.atlas_shape.y), 1.0);
    let phase_one_length = emitter.atlas_shape.z;
    var frame_phase = emitter.atlas_frames.y;
    if (phase_one_length >= 1.0 || normalized_age <= phase_one_length) {
        frame_phase = mix(
            emitter.atlas_frames.x,
            emitter.atlas_frames.y,
            normalized_age / max(phase_one_length, 0.001),
        );
    } else {
        frame_phase = mix(
            emitter.atlas_frames.z,
            emitter.atlas_frames.w,
            (normalized_age - phase_one_length) / max(1.0 - phase_one_length, 0.001),
        );
    }
    let atlas_count = max(columns * rows, 1.0);
    var random_frame = 0.0;
    if ((emitter.modes.w & 0x10000u) != 0u) {
        random_frame = floor(hash(input.seed.z * 43.11 + 1.31) * atlas_count);
    }
    let raw_frame = floor(frame_phase + 0.5) + random_frame;
    out.particle_frame = raw_frame;
    out.age = normalized_age;

    out.uv = primary_layer_uv(base_uv, raw_frame);
    return out;
}

fn primary_layer_uv(base_uv: vec2<f32>, particle_frame: f32) -> vec2<f32> {
    let local_uv = transformed_layer_uv(base_uv);
    let uses_particle_uv = emitter.layer_modes.y == 6u
        || (emitter.layer_modes.x & 0x100u) != 0u;
    if (uses_particle_uv) {
        return flipbook_uv(local_uv, emitter.atlas_shape.x, emitter.atlas_shape.y, particle_frame);
    }
    if (emitter.layer_uv1.y > 1.0 || emitter.layer_uv1.z > 1.0) {
        let layer_frame_count = max(emitter.layer_uv1.y * emitter.layer_uv1.z, 1.0);
        let layer_tick = floor(camera.camera_position.w * 24.0);
        let animated_layer_frame = emitter.layer_uv1.w
            + (layer_tick - floor(layer_tick / layer_frame_count) * layer_frame_count);
        return flipbook_uv(
            local_uv,
            emitter.layer_uv1.y,
            emitter.layer_uv1.z,
            animated_layer_frame,
        );
    }
    return local_uv;
}

struct RibbonVertexIn {
    // xyz = world position, w = half width
    @location(0) position_width: vec4<f32>,
    // xyz = direction of the ribbon, w = side (-1/+1)
    @location(1) tangent_side: vec4<f32>,
    // xy = UV, z = the part of its life the point has behind it
    @location(2) uv_age: vec4<f32>,
    @location(3) color: vec4<f32>,
    @location(4) team_color_use: vec4<f32>,
};

// A ribbon shows its material the way a particle card does.
@vertex fn vs_ribbon(input: RibbonVertexIn) -> ParticleOut {
    var out: ParticleOut;
    let toward_camera = normalize(camera.camera_position.xyz - input.position_width.xyz);
    var right = cross(toward_camera, input.tangent_side.xyz);
    if (dot(right, right) > 0.0001) {
        right = normalize(right);
    } else {
        right = vec3<f32>(1.0, 0.0, 0.0);
    }
    out.world = input.position_width.xyz
        + right * input.tangent_side.w * input.position_width.w;
    out.clip = camera.view_projection * vec4<f32>(out.world, 1.0);
    out.base_uv = input.uv_age.xy;
    out.uv = primary_layer_uv(input.uv_age.xy, 0.0);
    out.color = input.color;
    out.particle_frame = 0.0;
    out.axis_right = right;
    out.axis_up = input.tangent_side.xyz;
    out.team_color_use = input.team_color_use;
    out.age = input.uv_age.z;
    return out;
}

fn particle_soft_depth_fade(input: ParticleOut) -> f32 {
    let dims_u = textureDimensions(particle_scene_depth, 0);
    let dims = vec2<f32>(f32(dims_u.x), f32(dims_u.y));
    let max_pixel = vec2<i32>(i32(dims_u.x) - 1, i32(dims_u.y) - 1);
    let pixel = clamp(vec2<i32>(input.clip.xy), vec2<i32>(0), max_pixel);
    let scene_depth = textureLoad(particle_scene_depth, pixel, 0);

    // Particle pass samples the already-completed opaque/world depth instead
    // of attaching it, so reproduce the retail LESS_EQUAL rejection manually.
    if (input.clip.z > scene_depth + max(emitter.depth_params.z, 0.000001)) {
        discard;
    }

    let falloff = emitter.depth_params.x;
    if (emitter.depth_params.y < 0.5 || falloff <= 0.000001 || scene_depth >= 0.999999) {
        return 1.0;
    }

    let uv = input.clip.xy / max(dims, vec2<f32>(1.0));
    let ndc = vec4<f32>(
        uv.x * 2.0 - 1.0,
        1.0 - uv.y * 2.0,
        scene_depth,
        1.0,
    );
    let scene_h = particle_depth.inverse_view_projection * ndc;
    if (abs(scene_h.w) <= 0.000001) {
        return 1.0;
    }

    let scene_world = scene_h.xyz / scene_h.w;
    let near_h = particle_depth.inverse_view_projection * vec4<f32>(ndc.xy, 0.0, 1.0);
    let far_h = particle_depth.inverse_view_projection * vec4<f32>(ndc.xy, 1.0, 1.0);
    if (abs(near_h.w) <= 0.000001 || abs(far_h.w) <= 0.000001) {
        return 1.0;
    }
    let near_world = near_h.xyz / near_h.w;
    let far_world = far_h.xyz / far_h.w;
    let ray_delta = far_world - near_world;
    if (length(ray_delta) <= 0.000001) {
        return 1.0;
    }
    // Exact PSMaterial.fx semantics in world-space form:
    // sampled linear view depth - INTERPOLANT_ViewPos.y.
    let view_ray = normalize(ray_delta);
    let gap = max(dot(scene_world - input.world, view_ray), 0.0);
    return clamp(gap / falloff, 0.0, 1.0);
}

// --- Retail MADD "Rail" graphs -------------------------------------------
// Same register program as direct_model.wgsl (hots_import::rail_material).
var<private> rail_regs: array<vec4<f32>, 24>;

fn rail_fetch(code: u32) -> vec4<f32> {
    let index = code & 0x7fu;
    var value = rail_regs[min(index, 23u)];
    if ((code & 0x80u) != 0u) {
        value = emitter.rail_consts[min(index, 63u)];
    }
    let swizzle = (code >> 8u) & 7u;
    if (swizzle == 1u) { return value.xxxx; }
    if (swizzle == 2u) { return value.yyyy; }
    if (swizzle == 3u) { return value.zzzz; }
    if (swizzle == 4u) { return value.wwww; }
    return value;
}

// Retail particle VS fills the four UV channels with the card UV or, for
// flipbook emitters, the PAR_ atlas cell. The per-channel mode is runtime
// state, so every channel follows the emitter's atlas here.
fn rail_particle_uv(input: ParticleOut) -> vec2<f32> {
    let columns = max(floor(emitter.atlas_shape.x), 1.0);
    let rows = max(floor(emitter.atlas_shape.y), 1.0);
    if (columns * rows > 1.0) {
        return flipbook_uv(input.base_uv, columns, rows, input.particle_frame);
    }
    return input.base_uv;
}

// RailTex slot n -> rail_material::RAIL_TEXTURE_SEMANTICS[n].
fn rail_sample(slot: u32, uv: vec2<f32>) -> vec4<f32> {
    if (slot == 1u) { return textureSampleBias(particle_alpha_texture, particle_sampler, uv, -0.75); }
    if (slot == 2u) { return textureSampleBias(particle_alpha2_texture, particle_sampler, uv, -0.75); }
    if (slot == 3u) { return textureSampleBias(particle_emissive_texture, particle_sampler, uv, -0.75); }
    if (slot == 4u) { return textureSampleBias(particle_specular_texture, particle_sampler, uv, -0.75); }
    if (slot == 5u) { return textureSampleBias(particle_normal_texture, particle_sampler, uv, -0.75); }
    return textureSampleBias(particle_texture, particle_sampler, uv, -0.75);
}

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

fn shade_particle_rail(input: ParticleOut) -> vec4<f32> {
    let channel_uv = rail_particle_uv(input);
    let count = min(emitter.rail_header[0].x, 64u);
    for (var i = 0u; i < count; i = i + 1u) {
        let instruction = emitter.rail_code[i];
        let op = instruction.x & 0xffu;
        let destination = min((instruction.x >> 8u) & 0xffu, 23u);
        let immediate = instruction.x >> 16u;
        let a = rail_fetch(instruction.y & 0xffffu);
        let b = rail_fetch(instruction.y >> 16u);
        let c = rail_fetch(instruction.z & 0xffffu);
        let d = rail_fetch(instruction.z >> 16u);
        var result = a;
        if (op == 1u) {
            result = vec4<f32>(channel_uv, 0.0, 1.0);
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
            result = vec4<f32>(input.age);
        } else if (op == 12u) {
            // RailRGB(A)Lerp / RailScalarLerp: Color + (Color2 - Color) * s.
            result = a + (b - a) * c.x;
        } else if (op == 13u) {
            // RailTeamColor: owner's team colour (runtime constant).
            result = vec4<f32>(input.team_color_use.rgb, 1.0);
        }
        rail_regs[destination] = result;
    }

    let header = emitter.rail_header[0];
    let diffuse = rail_fetch(header.z & 0xffffu);
    let emissive = rail_fetch(header.z >> 16u);
    var alpha = rail_fetch(header.w & 0xffffu).x;
    // Particle colour over life is the retail particle VS colour (v4).
    let vertex_color = input.color;
    if ((header.y & 1u) != 0u) {
        let tested = rail_fetch(emitter.rail_header[1].x).x * vertex_color.a;
        let threshold = rail_fetch(emitter.rail_header[1].y).x;
        if (tested - threshold < 0.0) {
            discard;
        }
    }
    let soft_depth = particle_soft_depth_fade(input);
    // SurfaceBasic: unlit Diffuse + Emissive * EmissiveMultiplier.
    var color = vec4<f32>(
        (diffuse.rgb + emissive.rgb * emitter.surface_params.z) * vertex_color.rgb,
        clamp(alpha * vertex_color.a, 0.0, 1.0) * soft_depth,
    );
    if (color.a <= 0.0001) {
        discard;
    }
    color = vec4<f32>(
        mix(color.rgb, camera.fog_color_density.rgb, retail_particle_fog_density(input.world)),
        color.a,
    );
    if (emitter.layer_modes.z == 2u) {
        color = vec4<f32>(color.rgb * color.a, color.a);
    }
    return color;
}

@fragment fn fs_particle(input: ParticleOut) -> @location(0) vec4<f32> {
    if (emitter.rail_header[0].x > 0u) {
        return shade_particle_rail(input);
    }
    let raw_primary = textureSampleBias(particle_texture, particle_sampler, input.uv, -0.75);
    let layer_flags = emitter.layer_modes.x;

    let has_explicit_alpha_mask =
        emitter.secondary_meta[0].w != 0u || emitter.secondary_meta[1].w != 0u;

    // 4.11 hybrid rule:
    // - explicit A/R/G/B selectors stay exact;
    // - RGB does NOT imply alpha in general;
    // - but an unmasked RGB particle card may use its own bitmap A as coverage.
    // This preserves the useful 4.9.3 behavior without breaking the captured
    // R*R / G / A*A mask families.
    let sampled = particle_layer_math(
        raw_primary,
        emitter.atlas_shape.w,
        layer_flags,
        emitter.material_params.y,
        emitter.material_params.z,
        emitter.material_params.w,
        emitter.atlas_shape.w < 0.5 && !has_explicit_alpha_mask,
    );

    var material_alpha = 1.0;
    if (emitter.secondary_meta[0].w != 0u) {
        let uv = secondary_layer_uv(input.base_uv, 0u, input.particle_frame);
        material_alpha *= secondary_alpha_value(
            textureSampleBias(particle_alpha_texture, particle_sampler, uv, -0.75),
            0u,
        );
    }
    if (emitter.secondary_meta[1].w != 0u) {
        let uv = secondary_layer_uv(input.base_uv, 1u, input.particle_frame);
        material_alpha *= secondary_alpha_value(
            textureSampleBias(particle_alpha2_texture, particle_sampler, uv, -0.75),
            1u,
        );
    }

    let soft_depth = particle_soft_depth_fade(input);
    let primary_is_diffuse = (emitter.layer_modes.w & 0x100u) != 0u;
    let primary_operation = f32(emitter.layer_modes.w & 0xffu);
    var primary_rgb = sampled.rgb;
    if (primary_is_diffuse) {
        primary_rgb = combine_particle_layer(
            vec3<f32>(0.0),
            sampled,
            primary_operation,
            input.team_color_use,
        );
    }
    var color = vec4<f32>(
        primary_rgb * input.color.rgb,
        sampled.a * input.color.a * material_alpha * soft_depth,
    );

    // Normal/specular are real, frequently-authored particle layers in HotS.
    // Apply them only to shaded materials; emissive/unshaded effects retain
    // their source colour while water/mist cards gain authored highlights.
    if (emitter.surface_params.y < 0.5 && emitter.secondary_meta[2].w != 0u) {
        let normal_uv = secondary_layer_uv(input.base_uv, 2u, input.particle_frame);
        let normal_sample = secondary_layer_math(textureSampleBias(particle_normal_texture, particle_sampler, normal_uv, -0.75), 2u);
        let packed_x = select(normal_sample.r, normal_sample.a, abs(normal_sample.a - 1.0) > 0.001);
        let xy = vec2<f32>(packed_x, normal_sample.g) * 2.0 - 1.0;
        let tangent_normal = normalize(vec3<f32>(xy, sqrt(max(0.0, 1.0 - dot(xy, xy)))));
        let tangent = normalize(input.axis_right);
        let bitangent = normalize(input.axis_up);
        let geometric = normalize(cross(tangent, bitangent));
        let surface_normal = normalize(mat3x3<f32>(tangent, bitangent, geometric) * tangent_normal);
        let light = normalize(camera.directional_directions[0].xyz);
        let lambert = max(dot(surface_normal, light), 0.0);
        let diffuse_light = camera.ambient_color.rgb
            + camera.directional_colors[0].rgb * lambert;
        color = vec4<f32>(color.rgb * diffuse_light, color.a);

        if (emitter.secondary_meta[3].w != 0u) {
            let spec_uv = secondary_layer_uv(input.base_uv, 3u, input.particle_frame);
            let spec_sample = secondary_layer_math(textureSampleBias(particle_specular_texture, particle_sampler, spec_uv, -0.75), 3u);
            let spec_mask = spec_sample.rgb;
            let view = normalize(camera.camera_position.xyz - input.world);
            let half_vector = normalize(light + view);
            let exponent = clamp(emitter.surface_params.x, 2.0, 512.0);
            let highlight = pow(max(dot(surface_normal, half_vector), 0.0), exponent);
            color = vec4<f32>(
                color.rgb + spec_mask * camera.directional_colors[0].rgb * highlight,
                color.a,
            );
        }
    }

    // v0.3 retail capture links campfire smoke/fire directly to materials
    // whose Diffuse and Emissive are independent samples of the same atlas
    // with distinct multiply/add values. Apply the authored emissive layer
    // instead of treating every particle as diffuse-only.
    if (emitter.secondary_meta[4].w != 0u) {
        let emissive_uv = secondary_layer_uv(input.base_uv, 4u, input.particle_frame);
        let emission = secondary_layer_math(
            textureSampleBias(particle_emissive_texture, particle_sampler, emissive_uv, -0.75),
            4u,
        );
        let emissive_operation = emitter.surface_params.w;
        if (emissive_operation < 0.5
            || (emissive_operation >= 1.0 && emissive_operation < 2.0)
            || (emissive_operation >= 3.0 && emissive_operation < 4.0)) {
            color = vec4<f32>(
                combine_particle_layer(
                    color.rgb,
                    emission,
                    emissive_operation,
                    input.team_color_use,
                ),
                color.a,
            );
        } else {
            let emissive_bucket = combine_particle_layer(
                vec3<f32>(0.0),
                emission,
                emissive_operation,
                input.team_color_use,
            );
            color = vec4<f32>(
                color.rgb + emissive_bucket * emitter.surface_params.z,
                color.a,
            );
        }
    }

    if (color.a <= 0.0001 || color.a < emitter.material_params.x) {
        discard;
    }

    // Retail particle VS/PS constant blocks carry the same Cursed Hollow
    // exponential height-fog state as world materials. Keep alpha unchanged.
    color = vec4<f32>(
        mix(color.rgb, camera.fog_color_density.rgb, retail_particle_fog_density(input.world)),
        color.a,
    );

    // M3 blendMode 2 is hardware ONE / ONE. Hardware alpha therefore cannot
    // hide RGB garbage by itself. Captured retail ONE/ONE particle shaders
    // scale their output RGB by a processed opacity/mask before returning.
    // Do the same here using the complete final opacity expression.
    if (emitter.layer_modes.z == 2u) {
        color = vec4<f32>(color.rgb * color.a, color.a);
    }

    return color;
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
