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
