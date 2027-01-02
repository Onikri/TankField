use hots_formats::M3Document;
use hots_game_data::Blob;
use hots_import::ModelImporter;
use serde::Serialize;
use std::{env, error::Error, fs, path::PathBuf};

#[derive(Serialize)]
struct LayerReport {
    semantic: String,
    path: String,
    uv_set: u8,
    channel: u8,
    alpha_factor: f32,
    flags: u32,
    color_multiply: f32,
    color_add: f32,
    uv_offset: [f32; 2],
    uv_angle: f32,
    uv_tiling: [f32; 2],
    constant_color: [f32; 4],
}

#[derive(Serialize)]
struct MaterialReport {
    slot: usize,
    graph_root_kinds: Option<Vec<u32>>,
    graph_node_metadata: Option<Vec<(usize, u32, String)>>,
    graph_parameter_layout: Option<Vec<(usize, u32, u16, String)>>,
    source_family: u8,
    blend_mode: u8,
    render_flags: u32,
    additional_flags: u32,
    cutout: f32,
    layer_paths: Vec<String>,
    layers: Vec<LayerReport>,
    graph_hex: String,
}

#[derive(Serialize)]
struct SubmeshReport {
    source_region: u32,
    material_slot: u16,
    source_family: Option<u8>,
    render_flags: Option<u32>,
    projection: bool,
    triangles: usize,
    bounds_xyz: [f32; 6],
    horizontal_triangles: usize,
    horizontal_area_xy: f64,
    horizontal_z: [f32; 2],
    vertex_alpha: [f32; 3],
    vertex_alpha_below_one: usize,
}

#[derive(Serialize)]
struct TrackReport {
    clip: String,
    duration_seconds: f32,
    target: u32,
    property: String,
    times: Vec<f32>,
    values: Vec<[f32; 4]>,
}

#[derive(Serialize)]
struct ModelReport {
    path: String,
    bytes: usize,
    model_version: u32,
    section_counts: Vec<String>,
    materials: Vec<MaterialReport>,
    submeshes: Vec<SubmeshReport>,
    material_tracks: Vec<TrackReport>,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("m3-terrain-semantics: {error}");
        std::process::exit(2);
    }
}

fn graph_node_metadata(graph: &[u8]) -> Option<Vec<(usize, u32, String)>> {
    let word = |offset: usize| Some(u32::from_le_bytes(graph.get(offset..offset.checked_add(4)?)?.try_into().ok()?));
    let pointer = |offset: usize| usize::try_from(u64::from_le_bytes(graph.get(offset..offset.checked_add(8)?)?.try_into().ok()?)).ok();
    if graph.is_empty() { return Some(Vec::new()); }
    let count = word(0)? as usize;
    if count > 64 { return None; }
    let table = pointer(12)?;
    let mut result = Vec::new();
    for index in 0..count {
        let node = pointer(table.checked_add(index.checked_mul(8)?)?)?;
        let kind = word(node)?;
        if kind == 0 { continue; }
        let metadata = pointer(node.checked_add(4)?)?;
        let prefix = graph.get(metadata..metadata.checked_add(16)?)?;
        result.push((index, kind, prefix.iter().map(|byte| format!("{byte:02x}")).collect()));
    }
    Some(result)
}

fn graph_parameter_layout(graph: &[u8]) -> Option<Vec<(usize, u32, u16, String)>> {
    let word = |o: usize| Some(u32::from_le_bytes(graph.get(o..o.checked_add(4)?)?.try_into().ok()?));
    let pointer = |o: usize| usize::try_from(u64::from_le_bytes(graph.get(o..o.checked_add(8)?)?.try_into().ok()?)).ok();
    if graph.is_empty() { return Some(Vec::new()); }
    let count = word(0)? as usize;
    if count > 64 { return None; }
    let table = pointer(12)?;
    let mut result = Vec::new();
    for index in 0..count {
        let node = pointer(table.checked_add(index.checked_mul(8)?)?)?;
        let parameters = word(node)? as usize;
        if parameters == 0 { continue; }
        if parameters > 64 { return None; }
        let names = pointer(node.checked_add(4)?)?;
        let sizes = pointer(node.checked_add(12)?)?;
        let payloads = pointer(node.checked_add(28)?)?;
        for p in 0..parameters {
            let id = word(names.checked_add(p.checked_mul(4)?)?)?;
            let size_offset = sizes.checked_add(p.checked_mul(2)?)?;
            let size = u16::from_le_bytes(graph.get(size_offset..size_offset.checked_add(2)?)?.try_into().ok()?);
            let payload = pointer(payloads.checked_add(p.checked_mul(8)?)?)?;
            let bytes = graph.get(payload..payload.checked_add(usize::from(size).min(32))?)?;
            result.push((index, id, size, bytes.iter().map(|b| format!("{b:02x}")).collect()));
        }
    }
    Some(result)
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    let direct_casc = args.first().is_some_and(|arg| arg == "--casc");
    if direct_casc {
        args.remove(0);
    }
    let paths = args.into_iter().map(PathBuf::from).collect::<Vec<_>>();
    if paths.is_empty() {
        return Err("usage: m3-terrain-semantics [--casc] <model.m3> [...]".into());
    }
    #[cfg(windows)]
    let casc = if direct_casc {
        let install = hots_game_data::discover_installation()?;
        let cache = env::var_os("TANK_FIELD_CACHE_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(".codex-local"))
            .join("cache/casc-index");
        Some(hots_game_data::CascAssetStorage::open(
            install.root(), &install.build().build_key, &cache,
        )?)
    } else {
        None
    };
    #[cfg(not(windows))]
    if direct_casc {
        return Err("--casc requires Windows and an installed retail game".into());
    }
    for path in paths {
        #[cfg(windows)]
        let blob = if let Some(casc) = &casc {
            use hots_game_data::AssetStorage;
            casc.open(&hots_game_data::AssetPath::new(path.to_string_lossy().as_ref())?)?
        } else {
            Blob::from_vec(fs::read(&path)?)
        };
        #[cfg(not(windows))]
        let blob = Blob::from_vec(fs::read(&path)?);
        let byte_count = blob.bytes().len();
        let document = M3Document::parse(blob)?;
        let model = document.model_view()?;
        eprintln!(
            "model version={} sections={}",
            model.version,
            document.sections().len()
        );
        for (index, section) in document.sections().iter().enumerate() {
            eprintln!(
                "section {index}: {} v{} count={} bytes={}",
                String::from_utf8_lossy(&section.tag),
                section.version,
                section.count,
                section.stored_bytes
            );
        }
        let model_entry = document.view(document.model())?.entry(0)?;
        // Read string references from the MADD header without assigning an
        // unverified meaning to a particular offset. CHAR also stores binary
        // graphs, so require valid printable text before reporting a string.
        if let Some(reference) = model.buffer_materials {
            let materials = document.view(reference)?;
            for slot in 0..materials.meta.count as usize {
                let entry = materials.entry(slot)?;
                for offset in (0..entry.len().saturating_sub(11)).step_by(4) {
                    let count = u32::from_le_bytes(entry[offset..offset + 4].try_into()?);
                    let index = u32::from_le_bytes(entry[offset + 4..offset + 8].try_into()?) as usize;
                    if count == 0 { continue; }
                    let Some(section) = document.sections().get(index) else { continue; };
                    if count > section.count { continue; }
                    eprintln!("MADD slot={slot} reference_offset={offset} tag={} section={index} count={count}", String::from_utf8_lossy(&section.tag));
                    if &section.tag == b"U32_" && count <= 32 {
                        let data = document.section(hots_formats::SectionIndex(index as u32))?;
                        let words = data.chunks_exact(4).take(count as usize)
                            .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap())).collect::<Vec<_>>();
                        eprintln!("MADD slot={slot} u32_reference_offset={offset} values={words:?}");
                    }
                    if &section.tag != b"CHAR" { continue; }
                    let bytes = document.section(hots_formats::SectionIndex(index as u32))?;
                    let Some(bytes) = bytes.get(..count as usize) else { continue; };
                    let Ok(text) = std::str::from_utf8(bytes) else { continue; };
                    let text = text.trim_end_matches('\0');
                    if text.is_empty() || text.chars().any(char::is_control) { continue; }
                    eprintln!("MADD slot={slot} string_reference_offset={offset} section={index} value={text:?}");
                }
            }
        }
        for offset in (0..model_entry.len().saturating_sub(11)).step_by(4) {
            let entries = u32::from_le_bytes(model_entry[offset..offset + 4].try_into()?);
            let index = u32::from_le_bytes(model_entry[offset + 4..offset + 8].try_into()?);
            let flags = u32::from_le_bytes(model_entry[offset + 8..offset + 12].try_into()?);
            if entries <= 128 && index < document.sections().len() as u32 {
                let tag = &document.sections()[index as usize].tag;
                eprintln!(
                    "candidate offset={offset} entries={entries} index={index} tag={} flags={flags:#x}",
                    String::from_utf8_lossy(tag)
                );
            }
        }
        for (name, reference) in [
            ("sequences", model.sequences),
            (
                "sequence_transformation_sets",
                model.sequence_transformation_sets,
            ),
            (
                "sequence_transformation_collections",
                model.sequence_transformation_collections,
            ),
            (
                "sequence_transformation_groups",
                model.sequence_transformation_groups,
            ),
            ("bones", model.bones),
            ("vertices", model.vertices),
            ("divisions", model.divisions),
            ("bone_lookup", model.bone_lookup),
            ("attachments", model.attachments),
            ("material_references", model.material_references),
            ("standard_materials", model.standard_materials),
            ("displacement_materials", model.displacement_materials),
            ("composite_materials", model.composite_materials),
            ("terrain_materials", model.terrain_materials),
            ("volume_materials", model.volume_materials),
            ("creep_materials", model.creep_materials),
            ("lights", model.lights),
            ("particles", model.particles),
            ("ribbons", model.ribbons),
            ("projections", model.projections),
            ("inverse_bind", model.inverse_bind),
        ] {
            eprintln!(
                "reference {name}: entries={} index={} flags={:#x}",
                reference.entries, reference.index.0, reference.flags
            );
        }
        let imported = ModelImporter::import(&document)?;
        let materials = imported
            .asset
            .materials
            .iter()
            .enumerate()
            .filter_map(|(slot, handle)| {
                let material = imported.materials.get(handle)?;
                Some(MaterialReport {
                    slot,
                    graph_root_kinds: hots_import::buffer_material_root_kinds(&material),
                    graph_node_metadata: graph_node_metadata(&material.graph_data),
                    graph_parameter_layout: graph_parameter_layout(&material.graph_data),
                    source_family: material.source_family,
                    blend_mode: material.blend_mode,
                    render_flags: material.render_flags,
                    additional_flags: material.additional_flags,
                    cutout: material.cutout,
                    layer_paths: material
                        .layers
                        .iter()
                        .map(|layer| format!("{:?}:{}", layer.semantic, layer.logical_path))
                        .collect(),
                    layers: material
                        .layers
                        .iter()
                        .map(|layer| LayerReport {
                            semantic: format!("{:?}", layer.semantic),
                            path: layer.logical_path.to_string(),
                            uv_set: layer.uv_set,
                            channel: layer.channel,
                            alpha_factor: layer.alpha_factor,
                            flags: layer.flags,
                            color_multiply: layer.color_multiply,
                            color_add: layer.color_add,
                            uv_offset: layer.uv_offset.to_array(),
                            uv_angle: layer.uv_angle,
                            uv_tiling: layer.uv_tiling.to_array(),
                            constant_color: layer.constant_color.to_array(),
                        })
                        .collect(),
                    graph_hex: material
                        .graph_data
                        .iter()
                        .take(64)
                        .map(|byte| format!("{byte:02x}"))
                        .collect(),
                })
            })
            .collect::<Vec<_>>();
        let mut submeshes = Vec::new();
        for handle in imported.asset.meshes.iter() {
            let Some(mesh) = imported.meshes.get(handle) else {
                continue;
            };
            for submesh in mesh.submeshes.iter() {
                let start = submesh.first_index as usize;
                let end = start.saturating_add(submesh.index_count as usize);
                let Some(indices) = mesh.indices.get(start..end) else {
                    continue;
                };
                let mut min = glam::Vec3::splat(f32::INFINITY);
                let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
                let mut horizontal_triangles = 0usize;
                let mut horizontal_area_xy = 0.0f64;
                let mut horizontal_min_z = f32::INFINITY;
                let mut horizontal_max_z = f32::NEG_INFINITY;
                let mut alpha_min = f32::INFINITY;
                let mut alpha_max = f32::NEG_INFINITY;
                let mut alpha_sum = 0.0f64;
                let mut alpha_count = 0usize;
                let mut alpha_below_one = 0usize;
                for triangle in indices.chunks_exact(3) {
                    let Some(a) = mesh.vertices.get(triangle[0] as usize).map(|v| v.position)
                    else {
                        continue;
                    };
                    let Some(b) = mesh.vertices.get(triangle[1] as usize).map(|v| v.position)
                    else {
                        continue;
                    };
                    let Some(c) = mesh.vertices.get(triangle[2] as usize).map(|v| v.position)
                    else {
                        continue;
                    };
                    min = min.min(a).min(b).min(c);
                    max = max.max(a).max(b).max(c);
                    for index in triangle {
                        if let Some(vertex) = mesh.vertices.get(*index as usize) {
                            let alpha = vertex.color.w;
                            alpha_min = alpha_min.min(alpha);
                            alpha_max = alpha_max.max(alpha);
                            alpha_sum += f64::from(alpha);
                            alpha_count += 1;
                            alpha_below_one += usize::from(alpha < 0.999);
                        }
                    }
                    let cross = (b - a).cross(c - a);
                    let length = cross.length();
                    if length > 1.0e-7 && cross.z.abs() / length >= 0.92 {
                        horizontal_triangles += 1;
                        horizontal_area_xy += 0.5 * f64::from(cross.z.abs());
                        horizontal_min_z = horizontal_min_z.min(a.z).min(b.z).min(c.z);
                        horizontal_max_z = horizontal_max_z.max(a.z).max(b.z).max(c.z);
                    }
                }
                let material = materials.get(submesh.material_slot as usize);
                submeshes.push(SubmeshReport {
                    source_region: submesh.source_region,
                    material_slot: submesh.material_slot,
                    source_family: material.map(|value| value.source_family),
                    render_flags: material.map(|value| value.render_flags),
                    projection: submesh.is_projection,
                    triangles: indices.len() / 3,
                    bounds_xyz: [min.x, min.y, min.z, max.x, max.y, max.z],
                    horizontal_triangles,
                    horizontal_area_xy,
                    horizontal_z: if horizontal_triangles == 0 {
                        [0.0, 0.0]
                    } else {
                        [horizontal_min_z, horizontal_max_z]
                    },
                    vertex_alpha: if alpha_count == 0 {
                        [0.0, 0.0, 0.0]
                    } else {
                        [
                            alpha_min,
                            alpha_max,
                            (alpha_sum / alpha_count as f64) as f32,
                        ]
                    },
                    vertex_alpha_below_one: alpha_below_one,
                });
            }
        }
        let section_counts = document
            .sections()
            .iter()
            .filter(|section| section.count != 0)
            .map(|section| {
                format!(
                    "{}:v{}x{}",
                    String::from_utf8_lossy(&section.tag),
                    section.version,
                    section.count
                )
            })
            .collect();
        let mut material_tracks = Vec::new();
        for handle in imported.asset.animations.iter() {
            let Some(clip) = imported.animations.get(handle) else {
                continue;
            };
            for track in clip
                .tracks
                .iter()
                .filter(|track| track.target.0 >= 0x5000_0000)
            {
                material_tracks.push(TrackReport {
                    clip: clip.name.to_string(),
                    duration_seconds: clip.duration_seconds,
                    target: track.target.0,
                    property: format!("{:?}", track.property),
                    times: track.times.to_vec(),
                    values: track.values.iter().map(|value| value.to_array()).collect(),
                });
            }
        }
        let report = ModelReport {
            path: path.display().to_string(),
            bytes: byte_count,
            model_version: model.version,
            section_counts,
            materials,
            submeshes,
            material_tracks,
        };
        println!("{}", serde_json::to_string(&report)?);
    }
    Ok(())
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
