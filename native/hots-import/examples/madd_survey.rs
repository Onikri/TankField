//! Diagnostic: dump and survey compiled MADD (source family 12) material
//! graphs straight from the installed retail CASC. Read-only.
//!
//!   cargo run --release -p hots-import --example madd_survey -- dump <m3 logical path>
//!   cargo run --release -p hots-import --example madd_survey -- survey <prefix> [<prefix>...]
//!
//! Every root node is a parameter group: u32 count, u64 name-CRC table,
//! u64 u16-size table, u64 (third table), u64 value-pointer table.
use hots_formats::M3Document;
use hots_game_data::{discover_installation, AssetPath, AssetStorage, CascAssetStorage};
use hots_import::ModelImporter;
use std::collections::BTreeMap;

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
fn u64_at(b: &[u8], o: usize) -> Option<usize> {
    Some(u64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?) as usize)
}
fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}

struct Group {
    names: Vec<u32>,
    sizes: Vec<u16>,
    third: Vec<u8>,
    values: Vec<Vec<u8>>,
}

fn roots(graph: &[u8]) -> Option<Vec<usize>> {
    let count = u32_at(graph, 0)? as usize;
    if count > 128 {
        return None;
    }
    let table = u64_at(graph, 12)?;
    (0..count).map(|i| u64_at(graph, table + i * 8)).collect()
}

fn group(graph: &[u8], node: usize) -> Option<Group> {
    let count = u32_at(graph, node)? as usize;
    if count > 64 {
        return None;
    }
    let names = u64_at(graph, node + 4)?;
    let sizes = u64_at(graph, node + 12)?;
    let third = u64_at(graph, node + 20)?;
    let values = u64_at(graph, node + 28)?;
    let mut g = Group { names: vec![], sizes: vec![], third: vec![], values: vec![] };
    for i in 0..count {
        g.names.push(u32_at(graph, names + i * 4)?);
        let size = u16_at(graph, sizes + i * 2)?;
        g.sizes.push(size);
        g.third.push(*graph.get(third + i).unwrap_or(&0xff));
        let start = u64_at(graph, values + i * 8)?;
        g.values.push(graph.get(start..start + size as usize).map(<[u8]>::to_vec).unwrap_or_else(|| format!("BAD@{start:x}").into_bytes()));
    }
    Some(g)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join("")
}

fn floats(b: &[u8]) -> String {
    b.chunks_exact(4)
        .map(|c| {
            let v = f32::from_le_bytes(c.try_into().unwrap());
            let u = u32::from_le_bytes(c.try_into().unwrap());
            if v.is_finite() && (v == 0.0 || (v.abs() > 1e-6 && v.abs() < 1e7)) {
                format!("{v}")
            } else {
                format!("#{u:x}")
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn open() -> CascAssetStorage {
    let install = discover_installation().expect("install");
    let cache = std::env::var("MADD_CASC_CACHE").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local/cache/casc-index").to_owned()
    });
    CascAssetStorage::open(install.root(), &install.build().build_key, cache).expect("casc")
}

fn load(storage: &CascAssetStorage, path: &str) -> Option<hots_import::ImportedModel> {
    let path = AssetPath::new(path).ok()?;
    let blob = storage.open(&path).ok()?;
    let document = M3Document::parse(blob).ok()?;
    match ModelImporter::import(&document) {
        Ok(model) => Some(model),
        Err(error) => {
            eprintln!("IMPORTERR	{}	{error}", path.as_str());
            None
        }
    }
}

fn signature(graph: &[u8]) -> Option<(String, String)> {
    let nodes = roots(graph)?;
    let mut kinds = vec![];
    let mut names = vec![];
    for node in nodes {
        let g = group(graph, node)?;
        kinds.push(g.names.len().to_string());
        names.push(g.names.iter().map(|n| format!("{n:08x}")).collect::<Vec<_>>().join("+"));
    }
    Some((kinds.join(","), names.join(" ")))
}

/// `(offset, size, type, "Module.Parameter", authored bytes)` of every constant
/// the material's permutation in shader `group` binds.
fn constant_names(
    cache: &hots_import::shader_cache::ShaderCache,
    group: usize,
    material: &hots_import::engine_assets::MaterialAsset,
) -> Vec<(u16, u32, u16, String, String)> {
    use hots_import::dxbc_material::{fragment_graph_hash, MaddIdentity};
    let graph = &material.graph_data[..];
    let hash = match MaddIdentity::split(graph).map(|(identity, _)| identity.graph_hash) {
        Some(0) => fragment_graph_hash(cache, graph),
        hash => hash,
    };
    let permutation = hash
        .and_then(|hash| cache.groups[group].graphs.get(&hash))
        .and_then(|entry| entry.permutations.iter().find(|p| p.pixel_shader != u16::MAX));
    let (Some(permutation), Some(modules), Some(nodes)) = (permutation, u64_at(graph, 4), roots(graph)) else {
        return Vec::new();
    };
    permutation
        .records
        .iter()
        .filter(|record| record.size != 1)
        .filter_map(|record| {
            let root = usize::from(record.root);
            let module = cache.module(u32_at(graph, modules + root * 4)?)?;
            let param = module.params.get(usize::from(record.sub))?;
            let value = self::group(graph, *nodes.get(root)?)
                .and_then(|g| g.names.iter().position(|n| *n == param.crc).map(|i| hex(&g.values[i])))
                .unwrap_or_default();
            Some((record.offset, record.size as u32, param.ty as u16, format!("{}.{}", module.name, param.name), value))
        })
        .collect()
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let storage = open();
    if let Ok(cache) = storage.open(
        &AssetPath::new("mods/core.stormmod/base.stormdata/shadercache_dx11.bin").unwrap(),
    ) {
        match hots_import::rail_material::RailShaderIndex::parse(cache.bytes()) {
            Ok(index) => {
                eprintln!("rail shader index: {} graphs", index.len());
                hots_import::rail_material::install_rail_shader_index(std::sync::Arc::new(index));
            }
            Err(error) => eprintln!("rail shader index: {error}"),
        }
    }
    match args.first().map(String::as_str) {
        Some("rail") => {
            for path in &args[1..] {
                let Some(model) = load(&storage, path) else { continue };
                if std::env::var_os("RAIL_PAR_DEBUG").is_some() {
                    for handle in model.asset.effects.iter() {
                        if let Some(hots_import::engine_assets::EffectAsset::Particle(emitter)) = model.effects.get(handle).as_deref() {
                            println!("PAR {:#?}", emitter);
                        }
                    }
                    for handle in model.asset.animations.iter() {
                        if let Some(clip) = model.animations.get(handle) {
                            for track in clip.tracks.iter() {
                                if track.target.0 >= 0x4000_0000 && track.target.0 < 0x4300_0000 {
                                    println!("par track clip={} target={:#x} {:?} t={:?} v={:?}", clip.name, track.target.0, track.property, track.times, track.values);
                                }
                            }
                        }
                    }
                }
                for handle in model.asset.effects.iter() {
                    if let Some(hots_import::engine_assets::EffectAsset::Particle(emitter)) = model.effects.get(handle).as_deref() {
                        let slot = model.asset.materials.iter().position(|m| *m == emitter.material);
                        println!(
                            "particle source={} material_slot={slot:?} rate={} count={} init={} life={:?} atlas={}x{} frames={:?} type={} colors={:?} sizes={:?} speed={:?} area={:?} r={} flags={:#x} accel={:?}",
                            emitter.source_index, emitter.emission_rate, emitter.emission_count, emitter.simulate_init,
                            emitter.lifespan, emitter.atlas_columns, emitter.atlas_rows, emitter.atlas_frames,
                            emitter.particle_type, emitter.colors, emitter.sizes, emitter.speed, emitter.area_size, emitter.area_radius, emitter.flags, emitter.acceleration
                        );
                    }
                }
                for handle in model.asset.animations.iter() {
                    if let Some(clip) = model.animations.get(handle) {
                        for track in clip.tracks.iter() {
                            if track.target.0 >= hots_import::rail_material::RAIL_CONSTANT_TARGET_BASE
                                && track.target.0 < hots_import::rail_material::RAIL_CONSTANT_TARGET_BASE + 0x0100_0000
                            {
                                println!(
                                    "rail track clip={} target={:#x} {:?} keys={:?} values={:?}",
                                    clip.name, track.target.0, track.property, track.times, track.values
                                );
                            }
                        }
                    }
                }
                for mesh_handle in model.asset.meshes.iter() {
                    let Some(mesh) = model.meshes.get(mesh_handle) else { continue };
                    for submesh in mesh.submeshes.iter() {
                        let start = submesh.first_index as usize;
                        let indices = &mesh.indices[start..start + submesh.index_count as usize];
                        let mut lo = [[f32::MAX; 2]; 4];
                        let mut hi = [[f32::MIN; 2]; 4];
                        let (mut alo, mut ahi) = (f32::MAX, f32::MIN);
                        for &index in indices {
                            let vertex = &mesh.vertices[index as usize];
                            for channel in 0..4 {
                                for axis in 0..2 {
                                    lo[channel][axis] = lo[channel][axis].min(vertex.uv[channel][axis]);
                                    hi[channel][axis] = hi[channel][axis].max(vertex.uv[channel][axis]);
                                }
                            }
                            alo = alo.min(vertex.color.w);
                            ahi = ahi.max(vertex.color.w);
                        }
                        println!(
                            "submesh slot={} tris={} uv lo={lo:?} hi={hi:?} vertex alpha {alo}..{ahi}",
                            submesh.material_slot,
                            submesh.index_count / 3
                        );
                    }
                }
                for (slot, handle) in model.asset.materials.iter().enumerate() {
                    let Some(material) = model.materials.get(handle) else { continue };
                    if material.source_family != 12 {
                        continue;
                    }
                    let program = hots_import::rail_material::RailProgram::from_material(&material);
                    println!(
                        "slot {slot}: blend={} falloff={} layers={:?} rail={}",
                        material.blend_mode,
                        material.depth_blend_falloff,
                        material.layers.iter().map(|l| (format!("{:?}", l.semantic), l.logical_path.to_string())).collect::<Vec<_>>(),
                        program.is_some()
                    );
                    if let Some(program) = program {
                        println!("  header {:x?}", program.header);
                        for (i, code) in program.code.iter().enumerate() {
                            println!("  {i:2}: op={} dst={} imm={} args={:04x} {:04x} {:04x} {:04x} {:04x} {:04x}", code[0] & 0xff, (code[0] >> 8) & 0xff, code[0] >> 16, code[1] & 0xffff, code[1] >> 16, code[2] & 0xffff, code[2] >> 16, code[3] & 0xffff, code[3] >> 16);
                        }
                        for (i, value) in program.consts.iter().enumerate() {
                            println!("  c{i}: {value:?}");
                        }
                        for binding in &program.bindings {
                            println!("  anim {:08x} -> c{} {:?}", binding.animation_id, binding.constant, binding.kind);
                        }
                    }
                }
            }
        }
        Some("dxbc") => {
            let blob = storage
                .open(&AssetPath::new("mods/core.stormmod/base.stormdata/shadercache_dx11.bin").unwrap())
                .expect("shader cache");
            let cache = hots_import::shader_cache::ShaderCache::parse(blob.bytes().to_vec()).expect("cache");
            let group: usize = std::env::var("DXBC_GROUP").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
            for path in &args[1..] {
                let Some(model) = load(&storage, path) else { continue };
                println!("== {path}");
                for (slot, handle) in model.asset.materials.iter().enumerate() {
                    let Some(material) = model.materials.get(handle) else { continue };
                    match hots_import::dxbc_material::plan(&cache, group, &material) {
                        Ok(Some(plan)) => {
                            println!("slot {slot}: ps={} cb={}B textures={:?} samplers={:?} anim={} unknown={:?}",
                                plan.pixel_shader, plan.constants.len(), plan.textures, plan.samplers, plan.animation.len(), plan.unknown);
                            println!("   animated={:?}", plan.animation.iter().map(|b| (b.offset, b.target)).collect::<Vec<_>>());
                            println!("   system={:?}", plan.system.iter().map(|b| (b.offset, b.size, b.value)).collect::<Vec<_>>());
                            println!("   params={:?}", constant_names(&cache, group, &material));
                            let floats = plan.constants.chunks(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<_>>();
                            for (i, row) in floats.chunks(4).enumerate() {
                                println!("   c{i}: {row:?}");
                            }
                            let dxbc = cache.pixel_shader(group, plan.pixel_shader).expect("ps");
                            match hots_import::dxbc::translate_pixel_shader(&dxbc, &hots_import::dxbc::BindingPlan::default()) {
                                Ok(shader) => println!("   translated: inputs={:?} outputs={:?}", shader.interface.inputs, shader.interface.outputs),
                                Err(error) => println!("   translate error {error}"),
                            }
                        }
                        Ok(None) => {
                            let names = hots_import::dxbc_material::graph_module_names(&cache, &material.graph_data);
                            println!("slot {slot}: no dxbc plan modules={names:?}");
                        }
                        Err(error) => println!("slot {slot}: plan error {error}"),
                    }
                }
            }
        }
        Some("railsurvey") => {
            let prefixes = &args[1..];
            let paths = storage
                .catalog()
                .entries()
                .map(|e| e.path.as_str().to_owned())
                .filter(|p| p.ends_with(".m3") && prefixes.iter().any(|x| p.contains(x.as_str())))
                .collect::<Vec<_>>();
            let (mut rail, mut hashed) = (0, 0);
            for path in paths {
                let Some(model) = load(&storage, &path) else { continue };
                for handle in model.asset.materials.iter() {
                    let Some(material) = model.materials.get(handle) else { continue };
                    if material.source_family != 12 {
                        continue;
                    }
                    let types = u64_at(&material.graph_data, 4).unwrap_or(0);
                    let first = u32_at(&material.graph_data, types).unwrap_or(0);
                    // RailConstantColor / RailUVSelect / RailTex ... first modules
                    let is_rail_like = hots_import::rail_material::RailProgram::from_material(&material).is_some();
                    if is_rail_like {
                        rail += 1;
                    }
                    if !is_rail_like && [0x8c559ab7u32, 0x0d357974, 0x22bd4618, 0x53b54bdd].contains(&first) {
                        hashed += 1;
                        println!("NOT COMPILED {path}");
                    }
                }
            }
            println!("compiled rail materials={rail} rail-looking but not compiled={hashed}");
        }
        Some("dump") => {
            for path in &args[1..] {
                let Some(model) = load(&storage, path) else {
                    println!("{path}: import failed");
                    continue;
                };
                for (slot, handle) in model.asset.materials.iter().enumerate() {
                    let Some(material) = model.materials.get(handle) else { continue };
                    if material.source_family != 12 {
                        println!("slot {slot}: family {}", material.source_family);
                        continue;
                    }
                    let graph = &material.graph_data;
                    println!(
                        "slot {slot}: family 12 blend={} cutout={} layers={:?} graph_len={}",
                        material.blend_mode,
                        material.cutout,
                        material.layers.iter().map(|l| (format!("{:?}", l.semantic), l.logical_path.to_string(), l.channel)).collect::<Vec<_>>(),
                        graph.len()
                    );
                    println!("  header {}", hex(&graph[..graph.len().min(40)]));
                    let Some(nodes) = roots(graph) else { continue };
                    let types = u64_at(graph, 4).unwrap_or(0);
                    for (index, node) in nodes.iter().enumerate() {
                        let ty = u32_at(graph, types + index * 4).unwrap_or(0);
                        let Some(g) = group(graph, *node) else {
                            println!("  root {index}: @{node} type={ty:08x} undecodable head={}", hex(&graph[*node..(*node + 36).min(graph.len())]));
                            continue;
                        };
                        println!("  root {index}: @{node} type={ty:08x} n={}", g.names.len());
                        for i in 0..g.names.len() {
                            println!(
                                "    {:08x} size={} t={} hex={} f=[{}]",
                                g.names[i], g.sizes[i], g.third[i], hex(&g.values[i]), floats(&g.values[i])
                            );
                        }
                    }
                    if args.iter().any(|a| a == "--raw") {
                        for (i, chunk) in graph.chunks(32).enumerate() {
                            println!("  {:05x}: {}", i * 32, hex(chunk));
                        }
                    }
                }
            }
        }
        Some("export") => {
            let blob = storage.open(&AssetPath::new(&args[1]).unwrap()).unwrap();
            std::fs::write(&args[2], blob.bytes()).unwrap();
        }
        Some("sect") => {
            let path = AssetPath::new(&args[1]).unwrap();
            let blob = storage.open(&path).unwrap();
            let document = M3Document::parse(blob).unwrap();
            for index in &args[2..] {
                let si: u32 = index.parse().unwrap();
                let meta = document.sections()[si as usize];
                let bytes = document.section(hots_formats::SectionIndex(si)).unwrap();
                println!("section {si} {} count={} v{} len={}", String::from_utf8_lossy(&meta.tag), meta.count, meta.version, bytes.len());
                for (i, chunk) in bytes.chunks(32).enumerate() {
                    println!("  {:05x}: {}  {}", i * 32, hex(chunk), String::from_utf8_lossy(chunk).replace(|c: char| !c.is_ascii_graphic(), "."));
                }
            }
        }
        Some("record") => {
            let path = AssetPath::new(&args[1]).unwrap();
            let blob = storage.open(&path).unwrap();
            let document = M3Document::parse(blob).unwrap();
            let sections = document.sections().to_vec();
            for (si, meta) in sections.iter().enumerate() {
                let tag = String::from_utf8_lossy(&meta.tag).to_string();
                if !tag.contains("MADD") && !tag.contains("DDAM") { continue; }
                let bytes = document.section(hots_formats::SectionIndex(si as u32)).unwrap();
                println!("section {si} {tag} count={} version={} bytes={}", meta.count, meta.version, bytes.len());
                let stride = bytes.len() / meta.count.max(1) as usize;
                for (ri, rec) in bytes.chunks(stride).enumerate().take(meta.count as usize) {
                    println!(" record {ri}: {}", hex(rec));
                    for o in (0..rec.len().saturating_sub(11)).step_by(4) {
                        let entries = u32_at(rec, o).unwrap();
                        let index = u32_at(rec, o + 4).unwrap() as usize;
                        if entries > 0 && index > 0 && index < sections.len() {
                            let t = &sections[index];
                            if t.count == entries {
                                println!("   ref@{o}: n={entries} -> section {index} {} v{}", String::from_utf8_lossy(&t.tag), t.version);
                            }
                        }
                    }
                }
            }
        }
        Some("survey") => {
            let prefixes = &args[1..];
            let mut counts: BTreeMap<(String, String), (usize, Vec<String>)> = BTreeMap::new();
            let mut models = 0;
            let mut mats = 0;
            let paths = storage
                .catalog()
                .entries()
                .map(|e| e.path.as_str().to_owned())
                .filter(|p| p.ends_with(".m3") && prefixes.iter().any(|x| p.starts_with(x.as_str()) || p.contains(x.as_str())))
                .collect::<Vec<_>>();
            for path in paths {
                let Some(model) = load(&storage, &path) else { continue };
                models += 1;
                for handle in model.asset.materials.iter() {
                    let Some(material) = model.materials.get(handle) else { continue };
                    if material.source_family != 12 {
                        continue;
                    }
                    mats += 1;
                    let sig = signature(&material.graph_data).unwrap_or(("?".into(), "?".into()));
                    if std::env::var_os("MADD_CHAN").is_some() {
                        if let Some(nodes) = roots(&material.graph_data) {
                            for node in nodes {
                                if let Some(g) = group(&material.graph_data, node) {
                                    for i in 0..g.names.len() {
                                        if matches!(g.names[i], 0x1cba15a0 | 0xdf7582e6 | 0xf1fe39b5 | 0x6db5d70f) && g.values[i].len() == 20 {
                                            eprintln!("CHAN	{:08x}	{}	{}	{}", g.names[i], material.blend_mode, hex(&g.values[i]), floats(&g.values[i][..16]));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if std::env::var_os("MADD_COVER").is_some() {
                        let decoded = material.layers.iter().any(|l| !matches!(l.semantic, hots_import::engine_assets::TextureSemantic::Resource) || l.logical_path.is_empty());
                        eprintln!("COVER	{}	{}	{}	{}", decoded, material.render_flags, material.cutout, path);
                    }
                    if std::env::var_os("MADD_LIST").is_some() {
                        let g = &material.graph_data;
                        let types = u64_at(g, 4).unwrap_or(0);
                        let n = u32_at(g, 0).unwrap_or(0) as usize;
                        let ts = (0..n.min(128)).map(|i| format!("{:08x}", u32_at(g, types + i * 4).unwrap_or(0))).collect::<Vec<_>>().join(",");
                        eprintln!("{path}	{}	{}	{ts}	{}", sig.0, sig.1, material.blend_mode);
                    }
                    let entry = counts.entry(sig).or_default();
                    entry.0 += 1;
                    if entry.1.len() < 3 {
                        entry.1.push(path.clone());
                    }
                }
            }
            let mut ranked = counts.into_iter().collect::<Vec<_>>();
            ranked.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
            println!("models={models} family12_materials={mats} topologies={}", ranked.len());
            for ((kinds, names), (count, examples)) in ranked {
                println!("{count:5} [{kinds}]\n      names {names}\n      e.g. {}", examples.join(" | "));
            }
        }
        _ => eprintln!("usage: madd_survey dump <path>... | survey <prefix>..."),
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
