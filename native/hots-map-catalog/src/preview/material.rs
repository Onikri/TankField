use bytemuck::{Pod, Zeroable};
use engine_assets::{MaterialAsset, TextureSemantic as Sem, TextureSlot};
use hots_import::rail_material::RailProgram;

pub const LAYERS: [Sem; 14] = [
    Sem::Diffuse,
    Sem::Decal,
    Sem::AlphaMask,
    Sem::AlphaMask2,
    Sem::Emissive,
    Sem::Emissive2,
    Sem::Normal,
    Sem::Specular,
    Sem::Environment,
    Sem::EnvironmentMask,
    Sem::Gloss,
    Sem::AmbientOcclusion,
    Sem::LightMap,
    Sem::Height,
];

pub fn layer(material: &MaterialAsset, semantic: Sem) -> Option<&TextureSlot> {
    let get = |kind| material.layers.iter().find(|layer| layer.semantic == kind);
    get(semantic).or_else(|| {
        if semantic == Sem::Diffuse {
            get(Sem::Resource)
        } else {
            None
        }
    })
}

// Matches the Material uniform of direct_model.wgsl. The importer resolves
// authored layer CRCs and compiles the graph identified by its serialized hash.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Uniform {
    factors: [f32; 4],
    presence: [[f32; 4]; 2],
    channels: [[f32; 4]; 2],
    uv_sets: [[f32; 4]; 2],
    operations: [f32; 4],
    uv_transform: [f32; 4],
    flags: [f32; 4],
    diffuse: [f32; 4],
    diffuse_uv: [f32; 4],
    diffuse_flags: [u32; 4],
    depth: [f32; 4],
    params: [[f32; 4]; 14],
    uv: [[f32; 4]; 14],
    meta: [[u32; 4]; 14],
    flipbook: [[u32; 4]; 14],
    color: [[f32; 4]; 14],
    fresnel: [[f32; 4]; 14],
    header: [[u32; 4]; 2],
    code: [[u32; 4]; 64],
    constants: [[f32; 4]; 64],
}

impl Uniform {
    pub fn flags_of(&self, layer: usize) -> u32 {
        self.meta[layer][0]
    }

    /// What a clip says of a layer: where it is moved, how often it repeats; how strong, how much is added, how much is seen, how it is turned.
    pub fn change(
        &mut self,
        layer: usize,
        offset: Option<[f32; 2]>,
        tiling: Option<[f32; 2]>,
        values: [Option<f32>; 4],
    ) {
        if let Some(offset) = offset {
            self.uv[layer][..2].copy_from_slice(&offset);
        }
        if let Some(tiling) = tiling {
            self.uv[layer][2..].copy_from_slice(&tiling);
        }
        for (place, value) in self.params[layer].iter_mut().zip(values) {
            *place = value.unwrap_or(*place);
        }
        if layer == 0 {
            self.diffuse = self.params[0];
            self.diffuse_uv = self.uv[0];
        }
    }

    pub fn from(material: &MaterialAsset) -> Result<Self, String> {
        let mut u = Self::zeroed();
        let flags = material.render_flags;
        let extra = material.additional_flags;
        let graph = material.source_family == 12;
        u.factors = [
            material.specularity,
            material.specular_multiplier,
            material.cutout,
            material.blend_mode as f32,
        ];
        u.operations = [
            material.layer_operation as f32,
            material.emissive_multiplier,
            material.emissive_operation as f32,
            material.emissive2_operation as f32,
        ];
        u.flags = [
            material.use_vertex_color as u8 as f32,
            material.use_vertex_alpha as u8 as f32,
            (flags & 0x10 != 0) as u8 as f32,
            (flags & 0x40000000 != 0) as u8 as f32,
        ];
        u.diffuse_flags = [
            if material.source_family == 1 {
                1 | (u32::from(flags & 0x800 != 0) << 1)
            } else {
                0
            },
            u32::from(extra & 0x200 != 0),
            u32::from(
                graph && extra & engine_assets::MATERIAL_ADDITIONAL_BUFFER_TEAM_COLOR_MULTIPLY != 0,
            ),
            u32::from(
                graph
                    && extra & engine_assets::MATERIAL_ADDITIONAL_BUFFER_PRIMARY_RGB_COVERAGE != 0,
            ),
        ];
        u.params.fill([1., 0., 1., 0.]);
        u.uv.fill([0., 0., 1., 1.]);
        u.color.fill([1.; 4]);
        u.fresnel.fill([0., 4., 0., 1.]);
        for (i, semantic) in LAYERS.iter().enumerate() {
            let Some(l) = layer(material, *semantic) else {
                continue;
            };
            if i < 8 {
                u.presence[i / 4][i % 4] = 1.;
                u.channels[i / 4][i % 4] = l.channel as f32;
                u.uv_sets[i / 4][i % 4] = l.uv_set as f32;
            }
            u.params[i] = [
                if l.flags & 128 != 0 {
                    l.color_multiply
                } else {
                    1.
                },
                if l.flags & 64 != 0 { l.color_add } else { 0. },
                l.alpha_factor,
                l.uv_angle,
            ];
            let tiling = l
                .uv_tiling
                .to_array()
                .map(|t| if t.abs() < 0.000001 { 1. } else { t });
            u.uv[i] = [l.uv_offset.x, l.uv_offset.y, tiling[0], tiling[1]];
            u.meta[i] = [
                l.flags | (u32::from(graph) << 31),
                l.uv_set.into(),
                l.channel.into(),
                1,
            ];
            u.flipbook[i] = [
                l.flipbook_rows.into(),
                l.flipbook_columns.into(),
                l.flipbook_frame.into(),
                0,
            ];
            u.color[i] = l.constant_color.to_array();
            u.fresnel[i] = [
                l.fresnel_type as f32,
                l.fresnel_exponent,
                l.fresnel_min,
                l.fresnel_max_offset,
            ];
        }
        u.uv_transform = [1., 0., u.presence[0][0], 1.];
        u.diffuse = u.params[0];
        u.diffuse_uv = u.uv[0];
        if graph {
            let program =
                RailProgram::from_material(material).ok_or("MADD graph has no compiled shader")?;
            u.header = program.header;
            u.code[..program.code.len()].copy_from_slice(&program.code);
            u.constants[..program.consts.len()].copy_from_slice(&program.consts);
        }
        Ok(u)
    }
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
