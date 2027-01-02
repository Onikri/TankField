use hots_import::{
    engine_assets::{MaterialAsset, TextureSlot, TANK_FIELD_ASSET_SCHEMA_REVISION},
    CatalogResolver,
};

const _: [(); 48] = [(); TANK_FIELD_ASSET_SCHEMA_REVISION as usize];

#[allow(dead_code)]
fn material_schema(material: &MaterialAsset) -> (u8, u8, u8, u32, u32, f32, f32) {
    (
        material.layer_operation,
        material.emissive_operation,
        material.emissive2_operation,
        material.render_flags,
        material.additional_flags,
        material.depth_blend_falloff,
        material.specular_multiplier,
    )
}

#[allow(dead_code)]
fn texture_slot_schema(layer: &TextureSlot) -> (u8, f32, f32, f32) {
    (
        layer.fresnel_type,
        layer.fresnel_exponent,
        layer.fresnel_min,
        layer.constant_color.w,
    )
}

#[allow(dead_code)]
fn catalog_schema(resolver: &CatalogResolver) {
    let _ = resolver.model_animation_paths("__tank_field_schema_probe__");
    let _ = resolver.water_render_parameters("__tank_field_schema_probe__");
    let _ = resolver.model_fixed_scale("__tank_field_schema_probe__");
}

fn main() {
    println!(
        "Tank Field schema probe OK: engine-assets revision {TANK_FIELD_ASSET_SCHEMA_REVISION}"
    );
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
