// Scene camera and the light of the map: included in front of every shader
// that lights models or terrain (`direct_model.wgsl`, retail MADD shaders).
//
// A map can change the light in parts of it. The four channels of its
// `LightingMap.tga` weigh four light setups (`CLight` LightRegions, see
// `light_info.rs`), and the engine uses them in two ways:
//  - per pixel (`b_UseLightingRegions`, lighting.fx BlendLightSetup): terrain,
//    terrain objects and cliffs;
//  - one light for a whole object, blended on the CPU at the origin of the
//    model (`0x11e1d30`): every other lit material.

struct LightSetup {
    ambient: vec4<f32>,
    // Key specular colour and multiplier.
    specular: vec4<f32>,
    // Key, Fill, Back diffuse colour and multiplier.
    directional: array<vec4<f32>, 3>,
    fog: vec4<f32>,
};

struct Camera {
    view_projection: mat4x4<f32>,
    light_view_projection: mat4x4<f32>,
    camera_position: vec4<f32>,
    ambient_color: vec4<f32>,
    directional_colors: array<vec4<f32>, 3>,
    directional_directions: array<vec4<f32>, 3>,
    fog_color_density: vec4<f32>,
    // x=start height, y=density, z=falloff, w=enabled
    fog_params: vec4<f32>,
    // x=terrain specular exponent, y=TerrainHDRDiffuse, z=TerrainHDRSpecular, w=shadow penumbra
    terrain_lighting: vec4<f32>,
    // Exact retail Key specular RGB (p_vSpecColorSpecularity.rgb).
    key_specular_color: vec4<f32>,
    // Exact retail p_mEnvironmentMapTransform, three float4 rows.
    environment_map_transform: array<vec4<f32>, 3>,
    light_setups: array<LightSetup, 4>,
    // Map rectangle of the light region texture: min X, min Y, 1/width,
    // 1/height in StormMap XY.
    light_region_world: vec4<f32>,
    // x=the map has a light region texture.
    light_region_flags: vec4<f32>,
    // VSUVMapping.fx p_vTerrainTiling: authored world-XY frequency + offset.
    terrain_uv_mapping: vec4<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(3) var light_region_tex: texture_2d<f32>;
@group(0) @binding(4) var light_region_sampler: sampler;

// Colours as the lighting equations take them; the directions are the same
// everywhere on the map.
struct SurfaceLight {
    ambient: vec3<f32>,
    specular: vec3<f32>,
    // Key, Fill, Back.
    directional: array<vec3<f32>, 3>,
    fog: vec3<f32>,
};

fn map_light() -> SurfaceLight {
    var light: SurfaceLight;
    light.ambient = camera.ambient_color.rgb;
    light.specular = camera.key_specular_color.rgb;
    for (var index = 0u; index < 3u; index = index + 1u) {
        light.directional[index] = camera.directional_colors[index].rgb;
    }
    light.fog = camera.fog_color_density.rgb;
    return light;
}

// Renderer axes are (StormMap X, height, -StormMap Y); the texture's first row
// is the top edge of the map.
fn light_region_uv(world: vec3<f32>) -> vec2<f32> {
    let map = (vec2<f32>(world.x, -world.z) - camera.light_region_world.xy) * camera.light_region_world.zw;
    return vec2<f32>(map.x, 1.0 - map.y);
}

// The weights are used as they are: no normalization, no clamp.
fn pixel_light(world: vec3<f32>) -> SurfaceLight {
    if (camera.light_region_flags.x < 0.5) {
        return map_light();
    }
    let weights = textureSampleLevel(light_region_tex, light_region_sampler, light_region_uv(world), 0.0);
    var light: SurfaceLight;
    for (var setup = 0u; setup < 4u; setup = setup + 1u) {
        let weight = weights[setup];
        light.ambient += camera.light_setups[setup].ambient.rgb * weight;
        let specular = camera.light_setups[setup].specular;
        light.specular += specular.rgb * (specular.a * weight);
        for (var index = 0u; index < 3u; index = index + 1u) {
            let directional = camera.light_setups[setup].directional[index];
            light.directional[index] += directional.rgb * (directional.a * weight);
        }
        light.fog += camera.light_setups[setup].fog.rgb * weight;
    }
    return light;
}

// `0xcbc300`: bilinear between texel corners (no half-texel shift) of the
// position clamped to the map. `origin` is the translation of the model.
fn object_region_weights(origin: vec3<f32>) -> vec4<f32> {
    if (camera.light_region_flags.x < 0.5) {
        return vec4<f32>(0.0);
    }
    let size = vec2<i32>(textureDimensions(light_region_tex, 0));
    let position = clamp(light_region_uv(origin), vec2<f32>(0.0), vec2<f32>(1.0)) * vec2<f32>(size);
    let last = size - vec2<i32>(1);
    let near = min(vec2<i32>(position), last);
    let far = min(near + vec2<i32>(1), last);
    let part = position - vec2<f32>(near);
    return mix(
        mix(
            textureLoad(light_region_tex, near, 0),
            textureLoad(light_region_tex, vec2<i32>(far.x, near.y), 0),
            part.x,
        ),
        mix(
            textureLoad(light_region_tex, vec2<i32>(near.x, far.y), 0),
            textureLoad(light_region_tex, far, 0),
            part.x,
        ),
        part.y,
    );
}

// `0x11e1d30`: colours and multipliers are blended apart and the colours are
// limited to 1, except the ambient one and the fog.
fn object_light(weights: vec4<f32>) -> SurfaceLight {
    var light = map_light();
    if (camera.light_region_flags.x < 0.5) {
        return light;
    }
    var ambient = vec3<f32>(0.0);
    var fog = vec3<f32>(0.0);
    var specular = vec4<f32>(0.0);
    var directional: array<vec4<f32>, 3>;
    for (var setup = 0u; setup < 4u; setup = setup + 1u) {
        let weight = weights[setup];
        ambient += camera.light_setups[setup].ambient.rgb * weight;
        fog += camera.light_setups[setup].fog.rgb * weight;
        specular += camera.light_setups[setup].specular * weight;
        for (var index = 0u; index < 3u; index = index + 1u) {
            directional[index] += camera.light_setups[setup].directional[index] * weight;
        }
    }
    light.ambient = ambient;
    light.fog = fog;
    light.specular = min(specular.rgb, vec3<f32>(1.0)) * specular.a;
    for (var index = 0u; index < 3u; index = index + 1u) {
        light.directional[index] = min(directional[index].rgb, vec3<f32>(1.0)) * directional[index].a;
    }
    return light;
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
