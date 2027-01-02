//! Translate every retail pixel shader in `shadercache_dx11.bin` to WGSL and
//! validate it with naga (the wgpu front end).
//!
//!   cargo run --release -p hots-import --example dxbc_survey -- <shadercache_dx11.bin> [dump <group> <ps>]
use hots_import::dxbc::{translate_pixel_shader, BindingPlan};
use hots_import::shader_cache::ShaderCache;
use std::collections::BTreeMap;

fn validate(wgsl: &str) -> Result<(), String> {
    let module = naga::front::wgsl::parse_str(wgsl).map_err(|e| e.emit_to_string(wgsl))?;
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&module)
        .map(|_| ())
        .map_err(|e| format!("{e:?}"))
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let bytes = std::fs::read(&args[0]).expect("shader cache");
    let cache = ShaderCache::parse(bytes).expect("parse cache");
    let plan = BindingPlan::default();
    if args.get(1).map(String::as_str) == Some("graphs") {
        // graphs <group> <ps>: graph hashes using that PS, and their PS in every group.
        let group: usize = args[2].parse().unwrap();
        let ps: usize = args[3].parse().unwrap();
        for (hash, entry) in &cache.groups[group].graphs {
            if !entry.permutations.iter().any(|p| usize::from(p.pixel_shader) == ps) {
                continue;
            }
            let per_group = cache
                .groups
                .iter()
                .map(|g| {
                    g.graphs
                        .get(hash)
                        .map(|e| e.permutations.iter().map(|p| p.pixel_shader).collect::<Vec<_>>())
                })
                .collect::<Vec<_>>();
            println!("{hash:08x} {per_group:?}");
        }
        return;
    }
    if args.get(1).map(String::as_str) == Some("records") {
        // records <group> <hash hex>: wiring text and binding records.
        let group: usize = args[2].parse().unwrap();
        let hash = u32::from_str_radix(&args[3], 16).unwrap();
        let entry = &cache.groups[group].graphs[&hash];
        println!("{}", entry.wiring);
        for name in args.get(4).map(|s| s.split(',').collect::<Vec<_>>()).unwrap_or_default() {
            if let Some((crc, module)) = cache.module_by_name(name) {
                let params = module.params.iter().enumerate().map(|(i, p)| format!("{i}:{}:{}", p.name, p.ty)).collect::<Vec<_>>();
                println!("module {name} {crc:08x} {params:?}");
            }
        }
        for p in entry.permutations.iter().filter(|p| p.pixel_shader != u16::MAX) {
            println!("ps={} cb={} tex={}", p.pixel_shader, p.constant_bytes, p.texture_count);
            for r in &p.records {
                println!("  root={} sub={} param={} off={} size={} inst={:08x}", r.root, r.sub, r.parameter, r.offset, r.size, r.instance_crc);
            }
        }
        return;
    }
    if args.get(1).map(String::as_str) == Some("layouts") {
        // layouts: per group, how many pixel shaders read which input registers.
        let mut families: BTreeMap<String, usize> = BTreeMap::new();
        for (g, group) in cache.groups.iter().enumerate() {
            let mut sets: BTreeMap<String, usize> = BTreeMap::new();
            for ps in 0..group.pixel_count as usize {
                let Ok(dxbc) = cache.pixel_shader(g, ps) else { continue };
                let Ok(shader) = translate_pixel_shader(&dxbc, &plan) else { continue };
                let key = shader.interface.inputs.iter().map(|(r, m, _)| format!("v{r}.{m:x}")).collect::<Vec<_>>().join(" ");
                *sets.entry(key).or_default() += 1;
            }
            println!("group {g}: {} shaders, {} input layouts", group.pixel_count, sets.len());
            let mut top = sets.into_iter().collect::<Vec<_>>();
            top.sort_by(|a, b| b.1.cmp(&a.1));
            for (key, n) in top.iter().take(12) {
                println!("  {n:5}  {key}");
            }
            for entry in group.graphs.values() {
                let family = ["MaterialParticle", "MaterialSplat", "MaterialSimple", "MaterialMedium", "Material"]
                    .iter()
                    .find(|f| entry.wiring.starts_with(*f))
                    .copied()
                    .unwrap_or("?");
                let rail = entry.wiring.contains('[');
                *families.entry(format!("g{g} {family} {}", if rail { "rail" } else { "fragment" })).or_default() += 1;
            }
        }
        for (k, n) in families {
            println!("{n:6}  {k}");
        }
        return;
    }
    if args.get(1).map(String::as_str) == Some("wirings") {
        // wirings <group> <n>: hash and wiring text of the first n graphs.
        let group: usize = args[2].parse().unwrap();
        let n: usize = args[3].parse().unwrap();
        for (hash, entry) in cache.groups[group].graphs.iter().take(n) {
            println!("{hash:08x}	{}", entry.wiring);
        }
        return;
    }
    if args.get(1).map(String::as_str) == Some("blob") {
        // blob <group> <ps> <out>: raw DXBC
        let group: usize = args[2].parse().unwrap();
        let ps: usize = args[3].parse().unwrap();
        std::fs::write(&args[4], cache.pixel_shader(group, ps).expect("blob")).unwrap();
        return;
    }
    if args.get(1).map(String::as_str) == Some("vblob") {
        // vblob <group> <vs> <out>: raw vertex-shader DXBC
        let group: usize = args[2].parse().unwrap();
        let vs: usize = args[3].parse().unwrap();
        std::fs::write(&args[4], cache.blob(group, vs).expect("blob")).unwrap();
        return;
    }
    if args.get(1).map(String::as_str) == Some("dump") {
        let group: usize = args[2].parse().unwrap();
        let ps: usize = args[3].parse().unwrap();
        let dxbc = cache.pixel_shader(group, ps).expect("blob");
        let shader = translate_pixel_shader(&dxbc, &plan).expect("translate");
        println!("{}", shader.wgsl);
        println!("// interface {:?}", shader.interface);
        if let Err(error) = validate(&shader.wgsl) {
            println!("// VALIDATION: {error}");
        }
        return;
    }
    let mut translated = 0;
    let mut valid = 0;
    let mut translate_errors: BTreeMap<String, usize> = BTreeMap::new();
    let mut validate_errors: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for (group_index, group) in cache.groups.iter().enumerate() {
        println!(
            "group {group_index}: graphs={} vs={} ps={}",
            group.graphs.len(),
            group.vertex_count,
            group.pixel_count
        );
        for ps in 0..group.pixel_count as usize {
            let dxbc = match cache.pixel_shader(group_index, ps) {
                Ok(dxbc) => dxbc,
                Err(error) => {
                    *translate_errors.entry(format!("blob: {error}")).or_default() += 1;
                    continue;
                }
            };
            match translate_pixel_shader(&dxbc, &plan) {
                Ok(shader) => {
                    translated += 1;
                    match validate(&shader.wgsl) {
                        Ok(()) => valid += 1,
                        Err(error) => {
                            let key = error.lines().find(|l| l.contains("error")).unwrap_or(&error).chars().take(140).collect::<String>();
                            let entry = validate_errors.entry(key).or_insert((0, format!("g{group_index} ps{ps}")));
                            entry.0 += 1;
                        }
                    }
                }
                Err(error) => *translate_errors.entry(error.0).or_default() += 1,
            }
        }
    }
    println!("translated={translated} valid={valid}");
    for (error, count) in &translate_errors {
        println!("TRANSLATE {count:6} {error}");
    }
    for (error, (count, example)) in &validate_errors {
        println!("VALIDATE {count:6} [{example}] {error}");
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
