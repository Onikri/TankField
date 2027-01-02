//! Retail MADD materials rendered with their own compiled pixel shader
//! (translated by [`crate::dxbc`]): the shader cache's binding records say
//! which graph parameter fills which constant-buffer bytes and texture slots.
//!
//! A record `(root, sub, offset, size)` names graph root `root` and parameter
//! `sub` of that root's module in the cache's BSDD/BPDD tables (the parameter
//! order there is the binding order, e.g. `SurfaceBasicDepthBlend`:
//! 0 MaterialAlpha, 1 EmissiveMultiplier, 2 NormalDepth). Records with
//! `size == 1` are texture slots (the first `texture_count` of them) and then
//! sampler slots.

use crate::madd_parameters::{layer_operation_constant, uv_selection_constant};
pub use crate::madd_parameters::{
    texture_size_constant, AnimatedRecord, ChannelSelection, Fresnel, UvTransform,
};
use crate::rail_material::{rail_animation_id, root_parameter};
use crate::shader_cache::ShaderCache;
use crate::{buffer_graph_offset, buffer_graph_roots, f32_at, u32_at};
use engine_assets::MaterialAsset;
use glam::Vec3;
use std::sync::Arc;

const IDENTITY_MAGIC: u32 = u32::from_le_bytes(*b"MDID");

/// Animation targets of retail-shader constants:
/// `DXBC_ANIMATION_TARGET_BASE + material_slot * DXBC_MAX_ANIMATED + index`
/// where `index` is the position in [`DxbcMaterialPlan::animation`].
pub const DXBC_ANIMATION_TARGET_BASE: u32 = 0x5B00_0000;
pub const DXBC_MAX_ANIMATED: usize = 256;

pub fn animation_target(material_slot: u32, index: usize) -> u32 {
    DXBC_ANIMATION_TARGET_BASE + material_slot * DXBC_MAX_ANIMATED as u32 + index as u32
}

static INSTALLED: std::sync::RwLock<Option<Arc<ShaderCache>>> = std::sync::RwLock::new(None);

/// The parsed retail shader cache (installed once by the renderer, before any
/// M3 import, so material animation tracks can be resolved).
pub fn install_shader_cache(cache: Arc<ShaderCache>) {
    if let Ok(mut slot) = INSTALLED.write() {
        *slot = Some(cache);
    }
}

pub fn installed_shader_cache() -> Option<Arc<ShaderCache>> {
    INSTALLED.read().ok().and_then(|slot| slot.clone())
}

/// Serialized identity of a MADD record, appended to `graph_data` by the
/// importer (the renderer needs it to find the shader cache entry).
#[derive(Debug, Clone, PartialEq)]
pub struct MaddIdentity {
    pub name: String,
    pub graph_hash: u32,
    /// Record float at 108: SurfaceBasic `EmissiveMultiplier` (proven on the
    /// running game's constant buffers: Deathwing Flames 2.0, Fire_Stream 1.0).
    pub emissive_multiplier: f32,
    /// Record word at 136.
    pub flags: u32,
    pub instance_crcs: Vec<u32>,
    pub resources: Vec<Option<Arc<str>>>,
}

impl MaddIdentity {
    pub(crate) fn append_to(&self, mut bytes: Vec<u8>) -> Vec<u8> {
        let start = bytes.len();
        let push = |bytes: &mut Vec<u8>, value: u32| bytes.extend_from_slice(&value.to_le_bytes());
        push(&mut bytes, self.name.len() as u32);
        bytes.extend_from_slice(self.name.as_bytes());
        push(&mut bytes, self.graph_hash);
        push(&mut bytes, self.emissive_multiplier.to_bits());
        push(&mut bytes, self.flags);
        push(&mut bytes, self.instance_crcs.len() as u32);
        for crc in &self.instance_crcs {
            push(&mut bytes, *crc);
        }
        push(&mut bytes, self.resources.len() as u32);
        for resource in &self.resources {
            let text = resource.as_deref().unwrap_or("");
            push(&mut bytes, text.len() as u32);
            bytes.extend_from_slice(text.as_bytes());
        }
        let size = (bytes.len() - start) as u32;
        push(&mut bytes, size);
        push(&mut bytes, IDENTITY_MAGIC);
        bytes
    }

    /// `(identity, graph data without the identity block)`.
    pub fn split(graph_data: &[u8]) -> Option<(Self, &[u8])> {
        let end = graph_data.len().checked_sub(8)?;
        if u32_at(graph_data, end + 4).ok()? != IDENTITY_MAGIC {
            return None;
        }
        let size = u32_at(graph_data, end).ok()? as usize;
        let start = end.checked_sub(size)?;
        let block = &graph_data[start..end];
        let mut at = 0;
        let mut word = || -> Option<u32> {
            let value = u32_at(block, at).ok()?;
            at += 4;
            Some(value)
        };
        let name_len = word()? as usize;
        let name = String::from_utf8_lossy(block.get(4..4 + name_len)?).into_owned();
        at = 4 + name_len;
        let word = |at: &mut usize| -> Option<u32> {
            let value = u32_at(block, *at).ok()?;
            *at += 4;
            Some(value)
        };
        let graph_hash = word(&mut at)?;
        let emissive_multiplier = f32::from_bits(word(&mut at)?);
        let flags = word(&mut at)?;
        let instance_count = word(&mut at)? as usize;
        let mut instance_crcs = Vec::with_capacity(instance_count.min(256));
        for _ in 0..instance_count {
            instance_crcs.push(word(&mut at)?);
        }
        let resource_count = word(&mut at)? as usize;
        let mut resources = Vec::with_capacity(resource_count.min(64));
        for _ in 0..resource_count {
            let len = word(&mut at)? as usize;
            let text = std::str::from_utf8(block.get(at..at + len)?).ok()?;
            at += len;
            resources.push((!text.is_empty()).then(|| Arc::from(text)));
        }
        Some((
            Self {
                name,
                graph_hash,
                emissive_multiplier,
                flags,
                instance_crcs,
                resources,
            },
            &graph_data[..start],
        ))
    }
}

/// Graph data with an identity block removed (other trailers parse the end).
pub fn strip_identity(graph_data: &[u8]) -> &[u8] {
    MaddIdentity::split(graph_data).map_or(graph_data, |(_, rest)| rest)
}

#[derive(Debug, Clone, PartialEq)]
pub enum TextureSource {
    Resource(Arc<str>),
    /// Opaque scene depth (`NormalDepth`, `.w` = linear view depth).
    SceneDepth,
    /// `RailLighting.ShadowMap`: the key light's shadow depth map.
    ShadowMap,
    White,
    Black,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnimationTarget {
    /// SDCC packed colour -> float4 at the offset.
    Color,
    /// SDR3 float -> one float at the offset.
    Float,
    /// One field of a stored record; the constant at the offset is made again
    /// of the record with all its fields moved.
    Record { component: u8, base: AnimatedRecord },
}

/// Constants the renderer fills from its own scene state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SystemValue {
    /// Key/Fill/Back as `(colour, direction to light)` float4 pairs.
    DirectionalLights,
    AmbientLight,
    SpecularLight,
    EyePos,
    /// A view-angle attenuation that turns with the camera or the object.
    Fresnel(Fresnel),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemBinding {
    pub offset: u32,
    pub size: u32,
    pub value: SystemValue,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnimationBinding {
    /// Index of `animation_id` in [`animation_slots`] for this material: the
    /// same in every shader group, so imported tracks address it.
    pub slot: u32,
    pub animation_id: u32,
    /// Byte offset in `cb0`.
    pub offset: u32,
    pub size: u32,
    pub target: AnimationTarget,
}

/// `EnvioTextureSize`: [`texture_size_constant`] of a texture as it is loaded.
#[derive(Debug, Clone, PartialEq)]
pub struct TextureSizeBinding {
    pub offset: u32,
    pub size: u32,
    pub texture: Option<Arc<str>>,
}

#[derive(Debug, Clone)]
pub struct DxbcMaterialPlan {
    pub group: usize,
    pub pixel_shader: usize,
    pub constants: Vec<u8>,
    pub textures: Vec<(u32, TextureSource)>,
    pub samplers: Vec<u32>,
    pub animation: Vec<AnimationBinding>,
    /// Parameters that had no converter (reported, written as zero).
    pub unknown: Vec<String>,
    /// The graph reads `RailTeamColor` (a per-instance value the shared
    /// constant buffer cannot hold).
    pub team_color: bool,
    /// Screen-space displacement graph (not drawable as a colour surface).
    pub distortion: bool,
    pub system: Vec<SystemBinding>,
    pub texture_sizes: Vec<TextureSizeBinding>,
}

fn put(constants: &mut [u8], offset: usize, values: &[f32], size: usize) {
    for (index, value) in values.iter().enumerate() {
        let at = offset + index * 4;
        if index * 4 >= size || at + 4 > constants.len() {
            break;
        }
        constants[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
}

/// Shader-cache key of a graph is the CRC32 of its wiring text. Records of
/// fragment-built graphs store 0 there; their wiring is the material family
/// followed by the fragment module names in root order (no brackets), e.g.
/// `MaterialMediumNormalLightingDeferred...MaterialFinalizeFogFOW`.
pub fn fragment_graph_hash(cache: &ShaderCache, graph: &[u8]) -> Option<u32> {
    let roots = buffer_graph_roots(graph).ok()?;
    let table = buffer_graph_offset(graph, 4).ok()?;
    let mut names = String::new();
    for root in 0..roots.len() {
        let crc = u32_at(graph, table + root * 4).ok()?;
        names.push_str(&cache.module(crc)?.name);
    }
    let known = |hash: u32| cache.groups.iter().any(|group| group.graphs.contains_key(&hash));
    ["", "Material", "MaterialSimple", "MaterialMedium", "MaterialParticle", "MaterialSplat"]
        .iter()
        .map(|family| crc32_text(&format!("{family}{names}")))
        .find(|hash| known(*hash))
}

/// Module names of a graph's roots (diagnostics).
pub fn graph_module_names(cache: &ShaderCache, graph: &[u8]) -> Vec<String> {
    let (Ok(roots), Ok(table)) = (buffer_graph_roots(graph), buffer_graph_offset(graph, 4)) else {
        return Vec::new();
    };
    (0..roots.len())
        .map(|root| {
            u32_at(graph, table + root * 4)
                .ok()
                .and_then(|crc| cache.module(crc).map(|m| m.name.clone()).or(Some(format!("{crc:08x}"))))
                .unwrap_or_default()
        })
        .collect()
}

fn crc32_text(text: &str) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for byte in text.bytes() {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Sorted animation ids of a material over the shader groups the renderer
/// uses (0 and 1), with whether each is a colour track.
pub fn animation_slots(cache: &ShaderCache, material: &MaterialAsset) -> Vec<(u32, bool)> {
    let mut slots = Vec::new();
    for group in 0..2 {
        if let Ok(Some(plan)) = plan_group(cache, group, material) {
            for binding in plan.animation {
                slots.push((binding.animation_id, binding.target == AnimationTarget::Color));
            }
        }
    }
    slots.sort_unstable();
    slots.dedup_by_key(|(id, _)| *id);
    slots
}

/// Build the binding plan of a family-12 material for shader-cache `group`.
pub fn plan(cache: &ShaderCache, group: usize, material: &MaterialAsset) -> Result<Option<DxbcMaterialPlan>, String> {
    let Some(mut plan) = plan_group(cache, group, material)? else {
        return Ok(None);
    };
    let slots = animation_slots(cache, material);
    for binding in &mut plan.animation {
        binding.slot = slots
            .binary_search_by_key(&binding.animation_id, |(id, _)| *id)
            .map_or(u32::MAX, |index| index as u32);
    }
    Ok(Some(plan))
}

fn plan_group(cache: &ShaderCache, group: usize, material: &MaterialAsset) -> Result<Option<DxbcMaterialPlan>, String> {
    if material.source_family != 12 {
        return Ok(None);
    }
    let Some((identity, _)) = MaddIdentity::split(&material.graph_data) else {
        return Ok(None);
    };
    let graph_hash = match identity.graph_hash {
        0 => match fragment_graph_hash(cache, &material.graph_data) {
            Some(hash) => hash,
            None => return Ok(None),
        },
        hash => hash,
    };
    let cache_group = cache.groups.get(group).ok_or("shader group")?;
    let Some(entry) = cache_group.graphs.get(&graph_hash) else {
        return Ok(None);
    };
    // 0xffff marks an empty permutation slot (its other fields are not valid).
    let Some(permutation) = entry.permutations.iter().find(|p| p.pixel_shader != u16::MAX) else {
        return Ok(None);
    };
    let graph = &material.graph_data[..];
    let roots = buffer_graph_roots(graph).map_err(|e| e.to_string())?;
    let table = buffer_graph_offset(graph, 4).map_err(|e| e.to_string())?;
    let module_of = |root: usize| u32_at(graph, table + root * 4).ok();
    let mut constants = vec![0_u8; usize::from(permutation.constant_bytes).max(16)];
    let mut textures = Vec::new();
    let mut samplers = Vec::new();
    let mut animation = Vec::new();
    let mut unknown = Vec::new();
    let mut system = Vec::new();
    let mut texture_sizes = Vec::new();
    let module_name = |root: usize| module_of(root).and_then(|crc| cache.module(crc)).map(|m| m.name.as_str());
    let team_color = (0..roots.len()).any(|root| module_name(root) == Some("RailTeamColor"));
    // Displacement graphs belong to the distortion pass. (SplatPS graphs are
    // drawn: their first valid permutation renders the splat mesh itself,
    // fading by distance to SplatAttenuationPlane; no scene depth needed.)
    let distortion = (0..roots.len()).any(|root| module_name(root).is_some_and(|name| name.contains("Displacement")));
    // Whether the last bound normal texture is a file `*.dds`, which keeps the
    // normal in other channels. The game looks at the name of `TexNormal` of
    // any module and of `TexNorm` of `RailNormalTex` alone (0x129aa00).
    let packed_normal = permutation
        .records
        .iter()
        .filter(|record| record.size == 1)
        .take(usize::from(permutation.texture_count))
        .filter_map(|record| {
            let root = usize::from(record.root);
            let module = cache.module(module_of(root)?)?;
            let param = module.params.get(usize::from(record.sub))?;
            let marks = match param.name.as_str() {
                "TexNormal" => true,
                "TexNorm" => module.name == "RailNormalTex",
                _ => false,
            };
            let value = root_parameter(graph, roots.get(root)?.0, param.crc).ok()??;
            let path = identity.resources.get(u32_at(value, 0).ok()? as usize)?.as_deref()?;
            marks.then(|| path.to_ascii_lowercase().ends_with(".dds"))
        })
        .last()
        .unwrap_or(false);
    let mut texture_records = 0;
    for record in &permutation.records {
        let root = usize::from(record.root);
        let Some(module_crc) = module_of(root) else {
            return Err(format!("binding root {root} outside graph"));
        };
        let Some(module) = cache.module(module_crc) else {
            return Err(format!("unknown module {module_crc:08x}"));
        };
        let Some(param) = module.params.get(usize::from(record.sub)) else {
            return Err(format!("{}: no parameter {}", module.name, record.sub));
        };
        let node = roots.get(root).map(|(node, _)| *node);
        let value = node
            .and_then(|node| root_parameter(graph, node, param.crc).ok().flatten());
        let instance = identity.instance_crcs.get(root).copied().unwrap_or(0);
        // The texture a parameter of this root names in the resource table.
        let texture_of = |param: u32| -> Option<Arc<str>> {
            let value = node.and_then(|node| root_parameter(graph, node, param).ok().flatten())?;
            identity.resources.get(u32_at(value, 0).ok()? as usize)?.clone()
        };
        let anim = |component: &str| {
            rail_animation_id(&identity.name, &module.name, &param.name, component, instance)
        };
        if record.size == 1 {
            if texture_records < usize::from(permutation.texture_count) {
                texture_records += 1;
                let source = match (param.ty, value) {
                    (17 | 19, Some(value)) if value.len() >= 4 => {
                        let index = u32_at(value, 0).map_err(|e| e.to_string())? as usize;
                        match identity.resources.get(index).cloned().flatten() {
                            Some(path) => TextureSource::Resource(path),
                            None => TextureSource::White,
                        }
                    }
                    _ if param.name == "NormalDepth" => TextureSource::SceneDepth,
                    _ if param.name == "ShadowMap" => TextureSource::ShadowMap,
                    _ => TextureSource::White,
                };
                textures.push((u32::from(record.offset), source));
            } else {
                samplers.push(u32::from(record.offset));
            }
            continue;
        }
        let offset = usize::from(record.offset);
        let size = record.size as usize;
        let system_value = match param.name.as_str() {
            "DirectionalLights[6]" => Some(SystemValue::DirectionalLights),
            "AmbientLight" => Some(SystemValue::AmbientLight),
            "SpecularLight" => Some(SystemValue::SpecularLight),
            "EyePos" => Some(SystemValue::EyePos),
            _ => None,
        };
        if let Some(value) = system_value {
            system.push(SystemBinding {
                offset: offset as u32,
                size: size as u32,
                value,
            });
            continue;
        }
        let failed = |error: crate::ImportError| format!("{}.{}: {error}", module.name, param.name);
        let stored = value.unwrap_or(&[]);
        let animated_record = match param.ty {
            23 => Some(AnimatedRecord::Channel(ChannelSelection::decode(stored).map_err(failed)?)),
            26 => Some(AnimatedRecord::Uv(UvTransform::decode(stored).map_err(failed)?)),
            27 => Some(AnimatedRecord::Environment(UvTransform::decode(stored).map_err(failed)?)),
            _ => None,
        };
        if let Some(base) = animated_record {
            put(&mut constants, offset, &base.shader_constant(), size);
            for &(component, name) in base.components() {
                animation.push(AnimationBinding {
                    slot: 0,
                    animation_id: anim(name),
                    offset: offset as u32,
                    size: size as u32,
                    target: AnimationTarget::Record { component, base },
                });
            }
            continue;
        }
        match (param.name.as_str(), param.ty) {
            // Point lights / shadow helpers stay zero (no point lights; the
            // shadow map comes with its own matrix in cb1).
            ("NumLights" | "PointLights[6]" | "SoftShadowTapOffsets[6]" | "ShadowMatrix", _) => {}
            ("MaterialAlpha" | "HDRScaling" | "HDRScalingMaterial", _) => {
                put(&mut constants, offset, &[1.0], size)
            }
            ("EmissiveMultiplier", _) => {
                put(&mut constants, offset, &[identity.emissive_multiplier], size)
            }
            // (N.L scale, N.L bias, floor of the shadow) of bits 21 and 22 of
            // the record's flags (0x1299fe0).
            ("LightMADShadows", _) => {
                let flag = |bit: u32| identity.flags >> bit & 1 != 0;
                let (scale, bias) = if flag(21) { (2.0, -1.0) } else { (1.0, 0.0) };
                put(&mut constants, offset, &[scale, bias, f32::from(u8::from(flag(22)))], size);
            }
            // 0x129a2b0: the mark 0x129aa00 leaves on the material.
            ("NormalMapTypeSelection", _) => {
                put(&mut constants, offset, &[f32::from(u8::from(packed_normal))], size);
            }
            ("MaterialTint", _) => put(&mut constants, offset, &[1.0, 1.0, 1.0, 1.0], size),
            // Fog / fog of war stay neutral: FOWControl weights 0 and fog
            // flags 0 leave the material colour unchanged.
            ("FogColor" | "BlendModeInfo" | "FOWControl" | "FOWBlackMaskColor" | "FOWTransform", _) => {}
            (_, 24) => {
                let color = value
                    .filter(|value| value.len() == 4)
                    .map(|v| {
                        [
                            f32::from(v[2]) / 255.0,
                            f32::from(v[1]) / 255.0,
                            f32::from(v[0]) / 255.0,
                            f32::from(v[3]) / 255.0,
                        ]
                    })
                    .unwrap_or([1.0; 4]);
                put(&mut constants, offset, &color, size);
                animation.push(AnimationBinding {
                    slot: 0,
                    animation_id: anim(""),
                    offset: offset as u32,
                    size: 16,
                    target: AnimationTarget::Color,
                });
            }
            (_, 28) => {
                put(&mut constants, offset, &uv_selection_constant(u32_at(stored, 0).map_err(failed)?), size);
            }
            (_, 29) => {
                put(&mut constants, offset, &layer_operation_constant(u32_at(stored, 0).map_err(failed)?), size);
            }
            // The size of the texture the parameter before names (0x1298e00).
            (_, 32) => texture_sizes.push(TextureSizeBinding {
                offset: offset as u32,
                size: size as u32,
                texture: usize::from(record.sub)
                    .checked_sub(1)
                    .and_then(|previous| module.params.get(previous))
                    .and_then(|previous| texture_of(previous.crc)),
            }),
            (_, 30) => {
                let fresnel = Fresnel::decode(stored).map_err(failed)?;
                put(&mut constants, offset, &fresnel.shader_constant(Vec3::Y, Vec3::X), size);
                if fresnel.follows_camera() || fresnel.is_local() {
                    system.push(SystemBinding {
                        offset: offset as u32,
                        size: size as u32,
                        value: SystemValue::Fresnel(fresnel),
                    });
                }
            }
            (_, 0 | 2 | 3) => {
                let lanes = match param.ty {
                    0 => 1,
                    2 => 3,
                    _ => 4,
                };
                let mut values = [0.0_f32; 4];
                if let Some(v) = value {
                    for (lane, slot) in values.iter_mut().enumerate().take(lanes) {
                        *slot = f32_at(v, lane * 4).unwrap_or(0.0);
                    }
                }
                put(&mut constants, offset, &values[..lanes], size);
                for (lane, component) in ["X", "Y", "Z", "W"].iter().enumerate().take(lanes) {
                    animation.push(AnimationBinding {
                        slot: 0,
                        animation_id: anim(component),
                        offset: (offset + lane * 4) as u32,
                        size: 4,
                        target: AnimationTarget::Float,
                    });
                }
            }
            (name, ty) => unknown.push(format!(
                "{}.{name}:{ty} value={}",
                module.name,
                value
                    .map(|v| v.iter().map(|b| format!("{b:02x}")).collect::<String>())
                    .unwrap_or_default()
            )),
        }
    }
    Ok(Some(DxbcMaterialPlan {
        group,
        pixel_shader: usize::from(permutation.pixel_shader),
        constants,
        textures,
        samplers,
        animation,
        unknown,
        team_color,
        distortion,
        system,
        texture_sizes,
    }))
}

/// Recompute the `cb0` bytes for animated values: `(binding, value)` where
/// value is RGBA for colours and `.x` for floats and fields of records.
pub fn apply_animation(constants: &mut [u8], values: &[(&AnimationBinding, [f32; 4])]) {
    let mut records: Vec<(&AnimationBinding, AnimatedRecord)> = Vec::new();
    for (binding, value) in values {
        let offset = binding.offset as usize;
        match binding.target {
            AnimationTarget::Color => put(constants, offset, value, 16),
            AnimationTarget::Float => put(constants, offset, &value[..1], 4),
            AnimationTarget::Record { component, base } => {
                let index = match records.iter().position(|(first, _)| first.offset == binding.offset) {
                    Some(index) => index,
                    None => {
                        records.push((*binding, base));
                        records.len() - 1
                    }
                };
                records[index].1.set(component, value[0]);
            }
        }
    }
    for (binding, record) in records {
        put(constants, binding.offset as usize, &record.shader_constant(), binding.size as usize);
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
