use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    env, fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Default, Clone)]
struct VsColorInfo {
    present: bool,
    used: bool,
    register: Option<u32>,
    arithmetic_uses: usize,
}

#[derive(Debug, Default, Clone)]
struct PsResourceUsage {
    sampled_slots: BTreeSet<u64>,
    texture2d_slots: BTreeSet<u64>,
    cube_slots: BTreeSet<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct ResourceKey {
    id: u64,
    srv_dim: u64,
    width: u64,
    height: u64,
    mips: u64,
    array: u64,
    format: u64,
    misc: u64,
    bind: u64,
}

#[derive(Debug, Default, Clone)]
struct Candidate {
    id: u64,
    srv_dim: u64,
    width: u64,
    height: u64,
    mips: u64,
    array: u64,
    format: u64,
    misc: u64,
    bind: u64,
    main_draws: usize,
    color_vs_draws: usize,
    frames: BTreeSet<u64>,
    ps: BTreeSet<u64>,
    vs: BTreeSet<u64>,
    slots: BTreeMap<u64, usize>,
    ps_slots: BTreeMap<(u64, u64), usize>,
}

fn find_named(root: &Path, name: &str) -> Option<PathBuf> {
    let direct = root.join(name);
    if direct.exists() {
        return Some(direct);
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().and_then(|v| v.to_str()) == Some(name) {
                return Some(path);
            }
        }
    }
    None
}

fn is_draw_object(value: &Value) -> bool {
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .or_else(|| value.get("event").and_then(Value::as_str))
        .or_else(|| value.get("kind").and_then(Value::as_str));
    let named_draw = kind.is_some_and(|v| v.eq_ignore_ascii_case("draw") || v.starts_with("Draw"));
    let structural_draw = value.pointer("/vs/shader").is_some()
        && value.pointer("/ps/shader").is_some()
        && (value.pointer("/omrs/rt").is_some() || value.pointer("/ps/srv").is_some());
    named_draw && structural_draw || structural_draw
}

fn extract_draw_value(value: Value) -> Option<Value> {
    if is_draw_object(&value) {
        return Some(value);
    }
    if let Some(object) = value.as_object() {
        for key in ["payload", "data", "draw", "state", "event_data"] {
            if let Some(child) = object.get(key) {
                if is_draw_object(child) {
                    return Some(child.clone());
                }
            }
        }
    }
    None
}

fn plausible_event_file(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(ext.as_str(), "jsonl" | "ndjson" | "json" | "log" | "txt")
        && !name.ends_with(".reflect.txt")
        && !name.ends_with(".asm")
}

fn collect_event_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                // Shader assembly trees are enormous and cannot contain draw JSON.
                if path.file_name().and_then(|v| v.to_str()) != Some("shaders") {
                    stack.push(path);
                }
            } else if plausible_event_file(&path) {
                out.push(path);
            }
        }
    }
    out
}

fn score_event_file(path: &Path) -> (usize, usize) {
    let Ok(file) = fs::File::open(path) else {
        return (0, 0);
    };
    let reader = BufReader::new(file);
    let mut draw_lines = 0usize;
    let mut json_lines = 0usize;

    // EARLY FULL can create thousands of shader/input-layout events before the
    // first captured frame. The 4.19.2 2500-line sample therefore produced a
    // false negative for a perfectly valid events.jsonl. Scan far enough to
    // cross that preamble, but stop early once the file is proven to contain
    // real draw-state records.
    for line in reader.lines().take(100_000).flatten() {
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.starts_with('{') {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
            json_lines += 1;
            if extract_draw_value(value).is_some() {
                draw_lines += 1;
                if draw_lines >= 32 {
                    break;
                }
            }
        }
    }
    (draw_lines, json_lines)
}

fn has_draw_records(path: &Path) -> bool {
    score_event_file(path).0 > 0
}

fn discover_draw_stream(root: &Path) -> Result<(PathBuf, String), Box<dyn std::error::Error>> {
    if let Some(compact) = find_named(root, "draw_pipeline_compact.jsonl") {
        return Ok((compact, "compact".to_string()));
    }

    // This is the canonical raw EARLY FULL format. The original
    // analyze_capture.py loads this exact file and filters type == "draw".
    // Prefer it explicitly instead of trying to infer its schema from a short
    // prefix that can consist entirely of shader creation events.
    if let Some(events) = find_named(root, "events.jsonl") {
        if has_draw_records(&events) {
            return Ok((events, "early-full events.jsonl".to_string()));
        }
    }

    // Unknown/raw captures: fall back to content-based discovery.
    let mut ranked = Vec::<(usize, usize, usize, PathBuf)>::new();
    for path in collect_event_files(root) {
        let (draw_lines, json_lines) = score_event_file(&path);
        if draw_lines == 0 {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let name_bonus = usize::from(name.contains("draw")) * 100
            + usize::from(name.contains("pipeline")) * 50
            + usize::from(name.contains("event")) * 20
            + usize::from(name.contains("capture")) * 10;
        ranked.push((draw_lines, name_bonus, json_lines, path));
    }
    ranked.sort_by_key(|(draws, bonus, json, _)| std::cmp::Reverse((*draws, *bonus, *json)));
    if let Some((draws, _, _, path)) = ranked.into_iter().next() {
        return Ok((
            path.clone(),
            format!("raw-auto ({} draw records in sample)", draws),
        ));
    }

    let mut inventory = collect_event_files(root)
        .into_iter()
        .filter_map(|p| p.strip_prefix(root).ok().map(|v| v.display().to_string()))
        .collect::<Vec<_>>();
    inventory.sort();
    let preview = inventory
        .into_iter()
        .take(80)
        .collect::<Vec<_>>()
        .join("\n  ");
    Err(format!(
        "No draw stream found. Compact file is absent and no raw JSONL/TXT file contained draw-state records. Candidate text files:\n  {}",
        preview
    ).into())
}

fn read_draws(path: &Path) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);
    let mut draws = Vec::<Value>::new();
    let mut bad_json = 0usize;
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.starts_with('{') {
            continue;
        }
        match serde_json::from_str::<Value>(trimmed) {
            Ok(value) => {
                if let Some(draw) = extract_draw_value(value) {
                    draws.push(draw);
                }
            }
            Err(_) => bad_json += 1,
        }
    }
    if draws.is_empty() {
        return Err(format!(
            "Selected draw stream {} contained no usable draw records (bad_json={bad_json})",
            path.display()
        )
        .into());
    }
    Ok(draws)
}

fn find_shader_dir(root: &Path) -> Option<PathBuf> {
    let direct = root.join("shaders");
    if direct.is_dir() {
        return Some(direct);
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().and_then(|v| v.to_str()) == Some("shaders") {
                    return Some(path);
                }
                stack.push(path);
            }
        }
    }
    None
}

fn shader_id_from_name(path: &Path, prefix: &str) -> Option<u64> {
    let name = path.file_name()?.to_str()?;
    let rest = name.strip_prefix(prefix)?;
    rest.split('_').next()?.parse().ok()
}

fn parse_vs_color_usage(shader_dir: &Path) -> HashMap<u64, VsColorInfo> {
    let mut out = HashMap::new();
    let Ok(entries) = fs::read_dir(shader_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(id) = shader_id_from_name(&path, "VS_") else {
            continue;
        };
        if path.extension().and_then(|v| v.to_str()) != Some("asm") {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        let text = String::from_utf8_lossy(&bytes).replace('\0', "");
        let input = text.split("// Output signature:").next().unwrap_or(&text);
        let mut info = VsColorInfo::default();
        for line in input.lines() {
            let trimmed = line.trim();
            if !trimmed.starts_with("// COLOR") {
                continue;
            }
            let parts = trimmed.split_whitespace().collect::<Vec<_>>();
            // // COLOR 0 xyzw 4 NONE float xyzw
            if parts.len() < 7 || parts.get(2) != Some(&"0") {
                continue;
            }
            info.present = true;
            info.register = parts.get(4).and_then(|v| v.parse().ok());
            info.used = parts.len() >= 8 && !parts[7].is_empty();
            break;
        }
        if let Some(reg) = info.register {
            let token = format!("v{reg}");
            info.arithmetic_uses = text
                .lines()
                .filter(|line| {
                    let line = line.trim();
                    !line.starts_with("//")
                        && !line.starts_with("dcl_input")
                        && (line.contains(&format!("{token}."))
                            || line.contains(&format!("{token},"))
                            || line.ends_with(&token))
                })
                .count();
        }
        out.insert(id, info);
    }
    out
}

fn parse_ps_resource_usage(shader_dir: &Path) -> HashMap<u64, PsResourceUsage> {
    let mut out = HashMap::new();
    let Ok(entries) = fs::read_dir(shader_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(id) = shader_id_from_name(&path, "PS_") else {
            continue;
        };
        if path.extension().and_then(|v| v.to_str()) != Some("asm") {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        let text = String::from_utf8_lossy(&bytes).replace('\0', "");
        let mut info = PsResourceUsage::default();

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("dcl_resource_texture2d") {
                if let Some(slot) = extract_t_slot(trimmed) {
                    info.texture2d_slots.insert(slot);
                }
            } else if trimmed.starts_with("dcl_resource_texturecube") {
                if let Some(slot) = extract_t_slot(trimmed) {
                    info.cube_slots.insert(slot);
                }
            }

            // Count only resource slots that are actually consumed by a texture
            // instruction. D3D11 keeps stale SRVs bound across draw calls, so the
            // context binding table alone is not evidence that the current PS
            // uses a resource.
            let lower = trimmed.to_ascii_lowercase();
            let texture_op = lower.starts_with("sample")
                || lower.contains(": sample")
                || lower.starts_with("ld ")
                || lower.contains(": ld ")
                || lower.starts_with("gather")
                || lower.contains(": gather");
            if texture_op {
                if let Some(slot) = extract_t_slot(trimmed) {
                    info.sampled_slots.insert(slot);
                }
            }
        }
        out.insert(id, info);
    }
    out
}

fn extract_t_slot(line: &str) -> Option<u64> {
    let bytes = line.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] != b't' {
            continue;
        }
        if i > 0 {
            let p = bytes[i - 1];
            if p.is_ascii_alphanumeric() || p == b'_' {
                continue;
            }
        }
        let mut j = i + 1;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j == i + 1 {
            continue;
        }
        if j < bytes.len() {
            let n = bytes[j];
            if n.is_ascii_alphanumeric() || n == b'_' {
                continue;
            }
        }
        return line[i + 1..j].parse().ok();
    }
    None
}

fn u(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn main_rt_size(draws: &[Value]) -> (u64, u64) {
    let mut counts = HashMap::<(u64, u64), usize>::new();
    for draw in draws {
        let Some(rt) = draw.pointer("/omrs/rt/0/res") else {
            continue;
        };
        let w = u(rt, "w");
        let h = u(rt, "h");
        if w == 0 || h == 0 || w == h {
            continue;
        }
        *counts.entry((w, h)).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .max_by_key(|((w, h), count)| (*count, w.saturating_mul(*h)))
        .map(|(size, _)| size)
        .unwrap_or((0, 0))
}

fn candidate_line(c: &Candidate) -> String {
    let descriptor_key = format!(
        "{}:{}x{}:m{}:a{}:f{}:misc{}:bind{}:srv{}",
        c.id, c.width, c.height, c.mips, c.array, c.format, c.misc, c.bind, c.srv_dim
    );
    let slots = c
        .slots
        .iter()
        .map(|(slot, count)| format!("t{slot}:{count}"))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
        descriptor_key,
        c.id,
        c.srv_dim,
        c.width,
        c.height,
        c.mips,
        c.array,
        c.format,
        c.misc,
        c.bind,
        c.main_draws,
        c.color_vs_draws,
        c.frames.len(),
        c.ps.len(),
        c.vs.len(),
        slots,
    )
}

fn shader_asm(shader_dir: &Path, stage: &str, id: u64) -> Option<String> {
    let prefix = format!("{stage}_{id}_");
    let entries = fs::read_dir(shader_dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name()?.to_str()?;
        if name.starts_with(&prefix) && name.ends_with(".asm") {
            let bytes = fs::read(path).ok()?;
            return Some(String::from_utf8_lossy(&bytes).replace('\0', ""));
        }
    }
    None
}

fn sample_context(text: &str, slot: u64) -> Vec<String> {
    let lines = text.lines().collect::<Vec<_>>();
    let needle = format!("t{slot}.");
    let mut out = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.contains("sample") && line.contains(&needle) {
            let start = index.saturating_sub(18);
            let end = (index + 5).min(lines.len());
            out.push(lines[start..end].join("\n"));
        }
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = env::args().collect::<Vec<_>>();
    if args.len() < 3 {
        eprintln!("usage: retail-lighting-analyzer <capture-folder> <output-folder>");
        std::process::exit(2);
    }
    let capture = PathBuf::from(&args[1]);
    let output = PathBuf::from(&args[2]);
    fs::create_dir_all(&output)?;

    let (pipeline, capture_mode) = discover_draw_stream(&capture)?;
    let shader_dir = find_shader_dir(&capture).ok_or("shaders directory not found in capture")?;
    println!(
        "[INFO] draw stream: {} ({})",
        pipeline.display(),
        capture_mode
    );
    let draws = read_draws(&pipeline)?;

    let vs_colors = parse_vs_color_usage(&shader_dir);
    let ps_usage = parse_ps_resource_usage(&shader_dir);
    let main_size = main_rt_size(&draws);
    let mut stale_bound_srvs_dropped = 0usize;
    let mut active_sampled_srvs = 0usize;
    // D3D11 object IDs in EARLY FULL are allocation IDs, not eternal resource
    // identities. HotS can destroy a resource and later reuse the same numeric
    // ID for a completely different descriptor. Group by the full SRV/resource
    // descriptor instead of by id alone.
    let mut candidates = HashMap::<ResourceKey, Candidate>::new();

    for draw in &draws {
        let frame = u(draw, "frame");
        let vs_id = draw
            .pointer("/vs/shader")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let ps_id = draw
            .pointer("/ps/shader")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let rt = draw.pointer("/omrs/rt/0/res");
        let is_main = rt.is_some_and(|r| (u(r, "w"), u(r, "h")) == main_size);
        if !is_main {
            continue;
        }
        let color_vs = vs_colors.get(&vs_id).is_some_and(|v| v.present && v.used);
        let sampled_slots = ps_usage.get(&ps_id).map(|v| &v.sampled_slots);
        let Some(srvs) = draw.pointer("/ps/srv").and_then(Value::as_array) else {
            continue;
        };
        for srv in srvs {
            let slot = u(srv, "slot");
            if !sampled_slots.is_some_and(|slots| slots.contains(&slot)) {
                stale_bound_srvs_dropped += 1;
                continue;
            }
            active_sampled_srvs += 1;
            let Some(res) = srv.get("res") else { continue };
            let id = u(res, "id");
            if id == 0 {
                continue;
            }
            let key = ResourceKey {
                id,
                srv_dim: u(srv, "dim"),
                width: u(res, "w"),
                height: u(res, "h"),
                mips: u(res, "mips"),
                array: u(res, "array"),
                format: u(res, "format"),
                misc: u(res, "misc"),
                bind: u(res, "bind"),
            };
            let entry = candidates.entry(key).or_insert_with(|| Candidate {
                id: key.id,
                srv_dim: key.srv_dim,
                width: key.width,
                height: key.height,
                mips: key.mips,
                array: key.array,
                format: key.format,
                misc: key.misc,
                bind: key.bind,
                ..Candidate::default()
            });
            entry.main_draws += 1;
            if color_vs {
                entry.color_vs_draws += 1;
            }
            entry.frames.insert(frame);
            entry.ps.insert(ps_id);
            entry.vs.insert(vs_id);
            *entry.slots.entry(slot).or_insert(0) += 1;
            *entry.ps_slots.entry((ps_id, slot)).or_insert(0) += 1;
        }
    }

    let mut cubes = candidates
        .values()
        .filter(|c| c.srv_dim == 9)
        .cloned()
        .collect::<Vec<_>>();
    cubes.sort_by_key(|c| std::cmp::Reverse((c.main_draws, c.ps.len(), c.frames.len())));

    let mut tex512 = candidates
        .values()
        .filter(|c| c.srv_dim == 4 && c.width == 512 && c.height == 512)
        .cloned()
        .collect::<Vec<_>>();
    tex512.sort_by_key(|c| std::cmp::Reverse((c.main_draws, c.ps.len(), c.frames.len())));

    let mut shared2d = candidates
        .values()
        .filter(|c| c.srv_dim == 4 && c.bind == 8 && c.width > 1 && c.height > 1)
        .cloned()
        .collect::<Vec<_>>();
    shared2d.sort_by_key(|c| std::cmp::Reverse((c.ps.len(), c.main_draws, c.frames.len())));

    let header = "resource_key\tresource_id\tsrv_dim\twidth\theight\tmips\tarray\tformat\tmisc\tbind\tmain_draws\tcolor_vs_draws\tframes\tdistinct_ps\tdistinct_vs\tslots\n";
    let mut cube_tsv = fs::File::create(output.join("cube_candidates.tsv"))?;
    cube_tsv.write_all(header.as_bytes())?;
    for c in &cubes {
        cube_tsv.write_all(candidate_line(c).as_bytes())?;
    }
    let mut tex_tsv = fs::File::create(output.join("texture2d_512_candidates.tsv"))?;
    tex_tsv.write_all(header.as_bytes())?;
    for c in &tex512 {
        tex_tsv.write_all(candidate_line(c).as_bytes())?;
    }
    let mut shared_tsv = fs::File::create(output.join("active_shared_texture2d_candidates.tsv"))?;
    shared_tsv.write_all(header.as_bytes())?;
    for c in &shared2d {
        shared_tsv.write_all(candidate_line(c).as_bytes())?;
    }

    let mut ps_tsv = fs::File::create(output.join("ps_sampled_resource_slots.tsv"))?;
    writeln!(ps_tsv, "ps_id\tsampled_slots\ttexture2d_slots\tcube_slots")?;
    let mut ps_ids = ps_usage.keys().copied().collect::<Vec<_>>();
    ps_ids.sort_unstable();
    for id in ps_ids {
        let info = &ps_usage[&id];
        let sampled = info
            .sampled_slots
            .iter()
            .map(|v| format!("t{v}"))
            .collect::<Vec<_>>()
            .join(",");
        let tex2d = info
            .texture2d_slots
            .iter()
            .map(|v| format!("t{v}"))
            .collect::<Vec<_>>()
            .join(",");
        let cubes = info
            .cube_slots
            .iter()
            .map(|v| format!("t{v}"))
            .collect::<Vec<_>>()
            .join(",");
        writeln!(ps_tsv, "{}\t{}\t{}\t{}", id, sampled, tex2d, cubes)?;
    }

    let mut vs_tsv = fs::File::create(output.join("vs_color0_usage.tsv"))?;
    writeln!(
        vs_tsv,
        "vs_id\tcolor0_present\tcolor0_used_signature\tregister\tarithmetic_uses"
    )?;
    let mut ids = vs_colors.keys().copied().collect::<Vec<_>>();
    ids.sort_unstable();
    for id in ids {
        let i = &vs_colors[&id];
        writeln!(
            vs_tsv,
            "{}\t{}\t{}\t{}\t{}",
            id,
            i.present,
            i.used,
            i.register.map(|v| v.to_string()).unwrap_or_default(),
            i.arithmetic_uses
        )?;
    }

    let mut contexts = fs::File::create(output.join("cube_sample_context.txt"))?;
    for c in cubes.iter().take(12) {
        writeln!(
            contexts,
            "========== RESOURCE {} {}x{}x{} mips={} fmt={} misc={} bind={} srv_dim={} =========",
            c.id, c.width, c.height, c.array, c.mips, c.format, c.misc, c.bind, c.srv_dim
        )?;
        let mut ps_slots = c.ps_slots.iter().collect::<Vec<_>>();
        ps_slots.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
        for ((ps, slot), count) in ps_slots.into_iter().take(5) {
            writeln!(contexts, "-- PS {} slot t{} draws={} --", ps, slot, count)?;
            if let Some(asm) = shader_asm(&shader_dir, "PS", *ps) {
                let ctx = sample_context(&asm, *slot);
                if ctx.is_empty() {
                    writeln!(contexts, "(no direct sample instruction found)")?;
                } else {
                    for text in ctx.into_iter().take(2) {
                        writeln!(contexts, "{}\n", text)?;
                    }
                }
            }
        }
    }

    // Report numeric IDs that were reused for multiple incompatible descriptors.
    // This is the exact bug that contaminated 4.19.3 candidate aggregation.
    let mut by_id = BTreeMap::<u64, BTreeSet<(u64, u64, u64, u64, u64, u64, u64, u64)>>::new();
    for c in candidates.values() {
        by_id.entry(c.id).or_default().insert((
            c.srv_dim, c.width, c.height, c.mips, c.array, c.format, c.misc, c.bind,
        ));
    }
    let mut collision_tsv = fs::File::create(output.join("resource_id_collisions.tsv"))?;
    writeln!(collision_tsv, "resource_id\tdescriptor_count\tdescriptors")?;
    let mut collision_count = 0usize;
    for (id, descs) in &by_id {
        if descs.len() <= 1 {
            continue;
        }
        collision_count += 1;
        let text = descs
            .iter()
            .map(|d| {
                format!(
                    "srv{}:{}x{}:m{}:a{}:f{}:misc{}:bind{}",
                    d.0, d.1, d.2, d.3, d.4, d.5, d.6, d.7
                )
            })
            .collect::<Vec<_>>()
            .join(" | ");
        writeln!(collision_tsv, "{}\t{}\t{}", id, descs.len(), text)?;
    }

    let color_present = vs_colors.values().filter(|v| v.present).count();
    let color_used = vs_colors.values().filter(|v| v.present && v.used).count();
    let mut report = String::new();
    report.push_str("# HotS retail lighting capture analysis\n\n");
    report.push_str(&format!("- Draw source: **{}**\n", pipeline.display()));
    report.push_str(&format!("- Capture mode: **{}**\n", capture_mode));
    report.push_str(&format!("- Draws parsed: **{}**\n", draws.len()));
    report.push_str(&format!(
        "- Active sampled PS SRV occurrences: **{}**\n",
        active_sampled_srvs
    ));
    report.push_str(&format!(
        "- Stale bound SRV occurrences discarded: **{}**\n",
        stale_bound_srvs_dropped
    ));
    report.push_str(&format!(
        "- Main render target selected: **{}×{}**\n",
        main_size.0, main_size.1
    ));
    report.push_str(&format!(
        "- VS shaders with COLOR0 input: **{}**\n",
        color_present
    ));
    report.push_str(&format!(
        "- VS shaders whose COLOR0 signature is consumed: **{}**\n",
        color_used
    ));
    report.push_str(&format!(
        "- Actively sampled TextureCube resources on main draws: **{}**\n",
        cubes.len()
    ));
    report.push_str(&format!(
        "- Actively sampled 512×512 Texture2D descriptor identities on main draws: **{}**\n",
        tex512.len()
    ));
    report.push_str(&format!(
        "- Numeric D3D resource IDs reused with incompatible descriptors: **{}**\n\n",
        collision_count
    ));
    report.push_str("## Important interpretation rules\n\n");
    report.push_str("Candidate resources are counted only when the current DXBC pixel shader actually executes a texture instruction against that `tN` slot. D3D11 context state keeps stale SRVs bound across draws; those bindings are discarded.\n\n");
    report.push_str("Resource identity is keyed by `(id + SRV dimension + size + mips + array + format + misc + bind)`. EARLY FULL numeric IDs can be reused after resource destruction, so grouping by `resource_id` alone is invalid. See `resource_id_collisions.tsv`.\n\n");
    report.push_str("`model.fx` uses model COLOR0.rgb as lighting-region weights only in the vertex-lighting path and reconstructs A as `1-R-G-B`. `PSLighting.fx` samples `p_sLightingRegions` only for the per-pixel `VERTEXLIGHTING_NONE` path. Therefore the mere presence of a 512×512 texture does **not** prove it is the lighting-region map.\n\n");
    report.push_str("Likewise, a cube bound on many models is not automatically `p_sAmbientEnvironmentTexture`: material Environment/Reflection also uses TextureCube. Inspect `cube_sample_context.txt`. A reflection path normally constructs a reflected eye vector before `sample`; ambient environment samples the world normal directly.\n\n");
    report.push_str("## Top cube candidates\n\n");
    report.push_str(
        "|res|size|mips|main draws|frames|PS|slots|\n|---:|---|---:|---:|---:|---:|---|\n",
    );
    for c in cubes.iter().take(12) {
        let slots = c
            .slots
            .iter()
            .map(|(s, n)| format!("t{s}:{n}"))
            .collect::<Vec<_>>()
            .join(", ");
        report.push_str(&format!(
            "|{}|{}×{}×{}|{}|{}|{}|{}|{}|\n",
            c.id,
            c.width,
            c.height,
            c.array,
            c.mips,
            c.main_draws,
            c.frames.len(),
            c.ps.len(),
            slots
        ));
    }
    report.push_str("\n## Top 512×512 Texture2D candidates\n\n");
    report.push_str(
        "|res|mips|format|main draws|frames|PS|slots|\n|---:|---:|---:|---:|---:|---:|---|\n",
    );
    for c in tex512.iter().take(16) {
        let slots = c
            .slots
            .iter()
            .map(|(s, n)| format!("t{s}:{n}"))
            .collect::<Vec<_>>()
            .join(", ");
        report.push_str(&format!(
            "|{}|{}|{}|{}|{}|{}|{}|\n",
            c.id,
            c.mips,
            c.format,
            c.main_draws,
            c.frames.len(),
            c.ps.len(),
            slots
        ));
    }
    report.push_str("\n## Files to inspect next\n\n- `cube_sample_context.txt`\n- `cube_candidates.tsv`\n- `texture2d_512_candidates.tsv`\n- `active_shared_texture2d_candidates.tsv`\n- `ps_sampled_resource_slots.tsv`\n- `resource_id_collisions.tsv`\n- `vs_color0_usage.tsv`\n\nUpload this analysis together with the Tank Field runtime log. The runtime log contains `model_vertex_lighting_probe` lines with the actual imported M3 COLOR0 distributions.\n");
    fs::write(output.join("LIGHTING_PROBE_REPORT.md"), report)?;

    println!("[OK] parsed {} draws", draws.len());
    println!("[OK] main RT {}x{}", main_size.0, main_size.1);
    println!(
        "[OK] report: {}",
        output.join("LIGHTING_PROBE_REPORT.md").display()
    );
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
