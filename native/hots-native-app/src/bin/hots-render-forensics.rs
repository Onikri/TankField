use glam::{Mat4, Vec2, Vec3};
use hots_formats::{
    stormmap::{
        parse_catalog, parse_catalog_includes, parse_placed_objects, parse_water, CatalogRecord,
        PlacedObjectKind, TerrainDocument,
    },
    M3Document, SectionReference,
};
use hots_game_data::{
    discover_installation, locate_stormmap, AssetPath, AssetStorage, CascAssetStorage,
    StormMapStorage, BASE_MODS,
};
use hots_import::{engine_assets::EffectAsset, CatalogResolver, MapImporter, ModelImporter};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    env,
    error::Error,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Map,
    Portal,
    FullText,
}

#[derive(Debug)]
struct Options {
    out: Option<PathBuf>,
    mode: Mode,
    queries: Vec<String>,
    max_text_hits: usize,
}

#[derive(Serialize)]
struct Summary {
    generated_unix: u64,
    install: String,
    build_version: String,
    build_key: String,
    indexed_paths: usize,
    stormmap: String,
    mode: String,
    scopes: Vec<String>,
    catalog_documents: usize,
    catalog_records: usize,
    map_objects: usize,
    resolved_actors: usize,
    unique_m3: usize,
    unique_textures: usize,
    text_hits: usize,
    output_dir: String,
}

#[derive(Debug, Clone, Serialize)]
struct CatalogDocumentReport {
    order: usize,
    source: String,
    scope: String,
    record_count: usize,
    includes: Vec<String>,
    open_error: Option<String>,
    parse_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct CatalogRecordReport {
    order: usize,
    source: String,
    class: String,
    id: String,
    parent: Option<String>,
    unit_name: Option<String>,
    fields: Vec<(String, String)>,
    actions: Vec<CatalogActionReport>,
}

#[derive(Debug, Clone, Serialize)]
struct CatalogActionReport {
    path: String,
    terms: String,
    send: String,
}

#[derive(Debug, Clone, Serialize)]
struct MapObjectReport {
    id: u64,
    kind: String,
    name: String,
    object_type: String,
    raw_position: [f32; 3],
    raw_rotation: f32,
    raw_pitch: f32,
    raw_roll: f32,
    raw_scale: [f32; 3],
    variation: u32,
    player: u32,
    height_offset: bool,
    height_absolute: bool,
    hidden: bool,
    no_create: bool,
    imported_native_translation: Option<[f32; 3]>,
    display_native_translation: Option<[f32; 3]>,
    resolved_actor: Option<String>,
    resolved_model: Option<String>,
    resolved_path: Option<String>,
    fixed_model_scale: Option<[f32; 3]>,
    m3a: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
struct PortalSocketReport {
    owner: u32,
    hall_object_id: u64,
    hall_raw_position: [f32; 3],
    hall_display_native: [f32; 3],
    nearest_platform_object_id: Option<u64>,
    platform_raw_position: Option<[f32; 3]>,
    platform_display_native: Option<[f32; 3]>,
    delta_raw_xy: Option<[f32; 2]>,
    delta_native_xz: Option<[f32; 2]>,
}

#[derive(Debug, Clone, Serialize)]
struct TextHit {
    term: String,
    source: String,
    line: usize,
    excerpt: String,
}

#[derive(Debug, Clone, Serialize)]
struct TextureReport {
    logical_path: String,
    resolved: bool,
    resolved_path: Option<String>,
    bytes: Option<u64>,
    dds_width: Option<u32>,
    dds_height: Option<u32>,
    dds_mips: Option<u32>,
    dds_fourcc: Option<String>,
    used_by: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
struct SectionReport {
    tag: String,
    version: u32,
    count: u32,
    bytes: u32,
}

#[derive(Debug, Clone, Serialize)]
struct RegionReport {
    division: usize,
    region: usize,
    version: u32,
    first_vertex: u32,
    vertex_count: u32,
    first_face: u32,
    face_count: u32,
    first_bone_lookup: u16,
    bone_lookup_count: u16,
    uv_multiply: f32,
    uv_offset: f32,
}

#[derive(Debug, Clone, Serialize)]
struct BatchReport {
    division: usize,
    batch: usize,
    region: u16,
    material_reference: u16,
}

#[derive(Debug, Clone, Serialize)]
struct UvBounds {
    channel: usize,
    min: [f32; 2],
    max: [f32; 2],
}

#[derive(Debug, Clone, Serialize)]
struct SubmeshReport {
    index: usize,
    first_index: u32,
    index_count: u32,
    material_slot: u16,
    position_min: [f32; 3],
    position_max: [f32; 3],
    uv_bounds: Vec<UvBounds>,
}

#[derive(Debug, Clone, Serialize)]
struct MeshReport {
    vertex_count: usize,
    index_count: usize,
    submeshes: Vec<SubmeshReport>,
}

#[derive(Debug, Clone, Serialize)]
struct LayerReport {
    semantic: String,
    logical_path: String,
    uv_set: u8,
    channel: u8,
    alpha_factor: f32,
    flags: u32,
    uv_wrap_x: bool,
    uv_wrap_y: bool,
    color_invert: bool,
    color_clamp: bool,
    color_add_enabled: bool,
    color_mult_enabled: bool,
    color_multiply: f32,
    color_add: f32,
    uv_offset: [f32; 2],
    uv_angle: f32,
    uv_tiling: [f32; 2],
    flipbook_rows: u16,
    flipbook_columns: u16,
    flipbook_frame: u16,
}

#[derive(Debug, Clone, Serialize)]
struct MaterialReport {
    slot: usize,
    source_family: u8,
    blend_mode: u8,
    layer_operation: u8,
    emissive_operation: u8,
    emissive2_operation: u8,
    render_flags: u32,
    geometry_visible: bool,
    two_sided: bool,
    unshaded: bool,
    no_shadows_cast: bool,
    no_shadows_receive: bool,
    cutout: f32,
    use_vertex_color: bool,
    use_vertex_alpha: bool,
    specularity: f32,
    emissive_multiplier: f32,
    layers: Vec<LayerReport>,
}

#[derive(Debug, Clone, Serialize)]
struct EffectSummary {
    particles: usize,
    ribbons: usize,
    lights: usize,
}

#[derive(Debug, Clone, Serialize)]
struct M3RenderReport {
    path: String,
    bytes: u64,
    model_version: Option<u32>,
    vertex_flags: Option<u32>,
    sections: Vec<SectionReport>,
    regions: Vec<RegionReport>,
    batches: Vec<BatchReport>,
    meshes: Vec<MeshReport>,
    materials: Vec<MaterialReport>,
    animation_names: Vec<String>,
    effect_summary: EffectSummary,
    parse_error: Option<String>,
    import_error: Option<String>,
    used_by: Vec<String>,
}

#[derive(Default)]
struct CatalogTrace {
    resolver: CatalogResolver,
    documents: Vec<CatalogDocumentReport>,
    records: Vec<CatalogRecordReport>,
    visited: HashSet<String>,
    order: usize,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("[hots-render-forensics] ERROR: {error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let options = parse_options()?;
    let install = discover_installation()?;
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.join("../..");
    let cache_root = repo_root.join(".codex-local/cache/casc-index");
    let casc = CascAssetStorage::open(install.root(), &install.build().build_key, &cache_root)?;
    let stormmap_path = locate_stormmap(install.root(), "Cursed.Hollow.stormmap")?;
    let stormmap = StormMapStorage::open(&stormmap_path)?;

    let generated_unix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let out_dir = options.out.unwrap_or_else(|| {
        repo_root.join("hots-render-forensics").join(format!(
            "{}-{}",
            sanitize(&install.build().version),
            generated_unix
        ))
    });
    fs::create_dir_all(&out_dir)?;

    println!("[render-forensics] install={}", install.root().display());
    println!("[render-forensics] build={}", install.build().version);
    println!("[render-forensics] stormmap={}", stormmap_path.display());
    println!("[render-forensics] output={}", out_dir.display());

    let document_info = read_first_member(
        &stormmap,
        &[
            "DocumentInfo",
            "DocumentInfo.xml",
            "Base.StormData/DocumentInfo",
            "Base.StormData\\DocumentInfo",
        ],
    );
    if let Some((name, bytes)) = &document_info {
        fs::write(out_dir.join("00-stormmap-documentinfo.txt"), bytes)?;
        println!("[render-forensics] DocumentInfo member={name}");
    }

    let declared_scopes = document_info
        .as_ref()
        .map(|(_, bytes)| dependency_scopes_from_text(bytes))
        .unwrap_or_default();
    let mut scopes = Vec::new();
    let mut seen_scopes = HashSet::new();
    for package in BASE_MODS {
        push_scope(&mut scopes, &mut seen_scopes, &format!("{package}/base.stormdata/"));
    }
    for scope in &declared_scopes {
        push_scope(&mut scopes, &mut seen_scopes, scope);
    }
    push_scope(
        &mut scopes,
        &mut seen_scopes,
        "mods/heroesmapmods/battlegroundmapmods/cursedhollow.stormmod/base.stormdata/",
    );
    write_json(&out_dir.join("01-dependency-scopes.json"), &scopes)?;

    let mut trace = CatalogTrace::default();
    for scope in &scopes {
        load_catalog_scope(&casc, &mut trace, scope);
    }
    load_stormmap_catalog_overrides(&stormmap, &mut trace);

    write_json(
        &out_dir.join("02-catalog-load-order.json"),
        &trace.documents,
    )?;
    write_jsonl(
        &out_dir.join("03-map-catalog-records.jsonl"),
        &trace.records,
    )?;

    let terrain = TerrainDocument::parse(
        &stormmap.read_member("t3Terrain.xml")?,
        &stormmap.read_member("t3HeightMap")?,
    )?;
    let objects = parse_placed_objects(&stormmap.read_member("Objects")?)?;
    let water = parse_water(&stormmap.read_member("t3Water")?)?;
    let mut imported_map = MapImporter::import(&terrain, &objects, &water)?;
    let imported_before_flip = imported_map.actors.clone();
    apply_cursed_hollow_coordinate_system(&mut imported_map);

    let imported_by_id = imported_before_flip
        .iter()
        .map(|actor| (actor.source_id, actor))
        .collect::<HashMap<_, _>>();
    let display_by_id = imported_map
        .actors
        .iter()
        .map(|actor| (actor.source_id, actor))
        .collect::<HashMap<_, _>>();

    let mut object_reports = Vec::with_capacity(objects.len());
    let mut resolved_actor_count = 0usize;
    let mut model_uses = HashMap::<String, BTreeSet<String>>::new();
    let mut model_ids_by_path = HashMap::<String, BTreeSet<String>>::new();

    for object in objects.iter() {
        let imported = imported_by_id.get(&object.id).copied();
        let display = display_by_id.get(&object.id).copied();
        let resolved = display.and_then(|actor| trace.resolver.resolve(actor));
        if let Some(resolved) = &resolved {
            resolved_actor_count += 1;
            let base_path = resolved
                .virtual_model_path
                .replace('\\', "/")
                .to_ascii_lowercase();
            let path = select_variation(&casc, &base_path, resolved.instance.variation)
                .unwrap_or(base_path);
            model_uses.entry(path.clone()).or_default().insert(format!(
                "{}:{}:{}",
                kind_name(object.kind),
                object.object_type,
                object.id
            ));
            model_ids_by_path
                .entry(path)
                .or_default()
                .insert(resolved.model_id.to_string());
        }
        object_reports.push(MapObjectReport {
            id: object.id,
            kind: kind_name(object.kind).to_owned(),
            name: object.name.to_string(),
            object_type: object.object_type.to_string(),
            raw_position: object.position,
            raw_rotation: object.rotation,
            raw_pitch: object.pitch,
            raw_roll: object.roll,
            raw_scale: object.scale,
            variation: object.variation,
            player: object.player,
            height_offset: object.height_offset,
            height_absolute: object.height_absolute,
            hidden: object.hidden,
            no_create: object.no_create,
            imported_native_translation: imported.map(|actor| translation(actor.transform)),
            display_native_translation: display.map(|actor| translation(actor.transform)),
            resolved_actor: resolved.as_ref().map(|value| value.actor_id.to_string()),
            resolved_model: resolved.as_ref().map(|value| value.model_id.to_string()),
            resolved_path: resolved.as_ref().map(|value| {
                let base = value
                    .virtual_model_path
                    .replace('\\', "/")
                    .to_ascii_lowercase();
                select_variation(&casc, &base, value.instance.variation).unwrap_or(base)
            }),
            fixed_model_scale: resolved
                .as_ref()
                .and_then(|value| trace.resolver.model_fixed_scale(&value.model_id)),
            m3a: resolved
                .as_ref()
                .map(|value| {
                    trace
                        .resolver
                        .model_animation_paths(&value.model_id)
                        .into_iter()
                        .map(|path| path.replace('\\', "/"))
                        .collect()
                })
                .unwrap_or_default(),
        });
    }
    write_jsonl(&out_dir.join("04-map-objects.jsonl"), &object_reports)?;

    let portal_sockets = build_portal_socket_report(&objects, &imported_map);
    write_json(
        &out_dir.join("05-portal-spawn-sockets.json"),
        &portal_sockets,
    )?;

    let mut focus_terms = default_queries(options.mode);
    for query in options.queries {
        if !query.trim().is_empty() {
            focus_terms.push(query.to_ascii_lowercase());
        }
    }
    focus_terms.sort();
    focus_terms.dedup();
    write_json(&out_dir.join("06-focus-terms.json"), &focus_terms)?;

    let focus_records = trace
        .records
        .iter()
        .filter(|record| record_matches(record, &focus_terms))
        .cloned()
        .collect::<Vec<_>>();
    write_jsonl(
        &out_dir.join("07-focus-catalog-records.jsonl"),
        &focus_records,
    )?;

    let mut explicit_m3 = explicit_focus_m3();
    for record in &focus_records {
        collect_m3_strings_record(record, &mut explicit_m3);
    }
    for (path, uses) in &model_uses {
        if options.mode == Mode::Map
            || options.mode == Mode::FullText
            || terms_match(path, &focus_terms)
        {
            explicit_m3.insert(path.clone());
        }
        if options.mode == Mode::Portal && uses.iter().any(|value| terms_match(value, &focus_terms))
        {
            explicit_m3.insert(path.clone());
        }
    }

    // Follow M3A companions of all map-resolved CModels. They contain material,
    // bone and particle animation targets that are otherwise easy to miss.
    let mut companion_paths = BTreeSet::<String>::new();
    for (path, model_ids) in &model_ids_by_path {
        if explicit_m3.contains(path) || options.mode == Mode::Map || options.mode == Mode::FullText
        {
            for model_id in model_ids {
                for companion in trace.resolver.model_animation_paths(model_id) {
                    companion_paths.insert(companion.replace('\\', "/").to_ascii_lowercase());
                }
            }
        }
    }
    write_json(
        &out_dir.join("08-animation-companions.json"),
        &companion_paths,
    )?;

    let mut texture_users = HashMap::<String, BTreeSet<String>>::new();
    let mut m3_reports = Vec::new();
    for path in explicit_m3.iter() {
        match inspect_m3(&casc, path, model_uses.get(path), &mut texture_users) {
            Ok(report) => m3_reports.push(report),
            Err(error) => m3_reports.push(M3RenderReport {
                path: path.clone(),
                bytes: 0,
                model_version: None,
                vertex_flags: None,
                sections: Vec::new(),
                regions: Vec::new(),
                batches: Vec::new(),
                meshes: Vec::new(),
                materials: Vec::new(),
                animation_names: Vec::new(),
                effect_summary: EffectSummary {
                    particles: 0,
                    ribbons: 0,
                    lights: 0,
                },
                parse_error: Some(error.to_string()),
                import_error: None,
                used_by: model_uses
                    .get(path)
                    .map(|set| set.iter().cloned().collect())
                    .unwrap_or_default(),
            }),
        }
    }
    write_jsonl(&out_dir.join("09-m3-render-recipes.jsonl"), &m3_reports)?;

    let mut textures = Vec::new();
    for (logical, users) in texture_users {
        textures.push(texture_report(&casc, logical, users)?);
    }
    textures.sort_by(|left, right| left.logical_path.cmp(&right.logical_path));
    write_jsonl(&out_dir.join("10-textures.jsonl"), &textures)?;

    let mut text_hits = Vec::<TextHit>::new();
    if options.mode == Mode::Portal || options.mode == Mode::FullText {
        scan_text_references(
            &casc,
            &scopes,
            options.mode == Mode::FullText,
            &focus_terms,
            options.max_text_hits,
            &mut text_hits,
        );
    }
    write_jsonl(&out_dir.join("11-text-references.jsonl"), &text_hits)?;

    write_risk_report(
        &out_dir.join("12-render-risk-report.txt"),
        &m3_reports,
        &portal_sockets,
    )?;

    let summary = Summary {
        generated_unix,
        install: install.root().display().to_string(),
        build_version: install.build().version.clone(),
        build_key: install.build().build_key.clone(),
        indexed_paths: casc.catalog().len(),
        stormmap: stormmap_path.display().to_string(),
        mode: mode_name(options.mode).to_owned(),
        scopes,
        catalog_documents: trace.documents.len(),
        catalog_records: trace.records.len(),
        map_objects: objects.len(),
        resolved_actors: resolved_actor_count,
        unique_m3: m3_reports.len(),
        unique_textures: textures.len(),
        text_hits: text_hits.len(),
        output_dir: out_dir.display().to_string(),
    };
    write_json(&out_dir.join("summary.json"), &summary)?;

    println!(
        "[render-forensics] catalog records={}",
        summary.catalog_records
    );
    println!(
        "[render-forensics] map actors resolved={}",
        summary.resolved_actors
    );
    println!("[render-forensics] M3 render recipes={}", summary.unique_m3);
    println!("[render-forensics] textures={}", summary.unique_textures);
    println!("[render-forensics] text hits={}", summary.text_hits);
    println!("[render-forensics] DONE: {}", out_dir.display());
    Ok(())
}

fn parse_options() -> Result<Options, Box<dyn Error>> {
    let mut options = Options {
        out: None,
        mode: Mode::Portal,
        queries: Vec::new(),
        max_text_hits: 20_000,
    };
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => options.out = Some(PathBuf::from(args.next().ok_or("--out requires DIR")?)),
            "--mode" => {
                options.mode = match args
                    .next()
                    .ok_or("--mode requires portal|map|full-text")?
                    .as_str()
                {
                    "portal" => Mode::Portal,
                    "map" => Mode::Map,
                    "full-text" => Mode::FullText,
                    other => return Err(format!("unknown mode: {other}").into()),
                }
            }
            "--query" => options
                .queries
                .push(args.next().ok_or("--query requires TEXT")?),
            "--max-text-hits" => {
                options.max_text_hits = args.next().ok_or("--max-text-hits requires N")?.parse()?
            }
            "--help" | "-h" => {
                println!("hots-render-forensics --mode portal|map|full-text [--query TEXT] [--out DIR] [--max-text-hits N]");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
    }
    Ok(options)
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Map => "map",
        Mode::Portal => "portal",
        Mode::FullText => "full-text",
    }
}

fn default_queries(mode: Mode) -> Vec<String> {
    let mut values = vec![
        "hallofstormslocationunit",
        "startingbase",
        "startingplatform",
        "ravencourt",
        "herorespawn",
        "vortex",
        "nexus",
        "portal",
        "hostsite",
        "siteop",
        "sop",
        "teamcolor",
    ];
    if mode != Mode::Portal {
        values.extend([
            "townmoonwell",
            "towntownhall",
            "gate",
            "forcefield",
            "barrier",
            "kingscore",
            "water",
            "fountain",
        ]);
    }
    values.into_iter().map(str::to_owned).collect()
}

fn explicit_focus_m3() -> BTreeSet<String> {
    [
        "assets/doodads/storm_effect_startingbase_base_vortex/storm_effect_startingbase_base_vortex.m3",
        "assets/effects/storm_effect_herorespawn_base/storm_effect_herorespawn_base.m3",
        "assets/doodads/storm_doodad_kingscrest_ravencourt_startingbase/storm_doodad_kingscrest_ravencourt_startingbase.m3",
        "assets/buildings/storm_building_kingscrest_manawell/storm_building_kingscrest_manawell.m3",
        "assets/buildings/storm_building_kingscrest_castleupgrade/storm_building_kingscrest_castleupgrade.m3",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

fn read_first_member(stormmap: &StormMapStorage, names: &[&str]) -> Option<(String, Vec<u8>)> {
    names.iter().find_map(|name| {
        stormmap
            .read_member(name)
            .ok()
            .map(|blob| ((*name).to_owned(), blob.bytes().to_vec()))
    })
}

fn dependency_scopes_from_text(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes)
        .replace('\\', "/")
        .to_ascii_lowercase();
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    let mut cursor = 0usize;
    while cursor < text.len() {
        let Some(relative) = text[cursor..].find("mods/") else {
            break;
        };
        let start = cursor + relative;
        let tail = &text[start..];
        let Some(end_rel) = tail.find(".stormmod") else {
            cursor = start + 5;
            continue;
        };
        let end = start + end_rel + ".stormmod".len();
        let value = text[start..end]
            .trim_matches(|ch: char| ch == '"' || ch == '\'' || ch.is_whitespace())
            .to_owned();
        let scope = format!("{value}/base.stormdata/");
        if seen.insert(scope.clone()) {
            result.push(scope);
        }
        cursor = end;
    }
    result
}

fn push_scope(scopes: &mut Vec<String>, seen: &mut HashSet<String>, scope: &str) {
    let canonical = scope.replace('\\', "/").to_ascii_lowercase();
    if seen.insert(canonical.clone()) {
        scopes.push(canonical);
    }
}

fn load_catalog_scope(casc: &CascAssetStorage, trace: &mut CatalogTrace, scope: &str) {
    let scope = scope.replace('\\', "/").to_ascii_lowercase();
    let prefix = format!("{scope}gamedata/");
    let mut direct = casc
        .catalog()
        .entries()
        .filter_map(|entry| {
            let path = entry.path.as_str().replace('\\', "/").to_ascii_lowercase();
            if !path.starts_with(&prefix) || !path.ends_with(".xml") {
                return None;
            }
            let relative = &path[prefix.len()..];
            (!relative.contains('/')).then_some(path)
        })
        .collect::<Vec<_>>();
    direct.sort();
    direct.dedup();
    for path in direct {
        load_catalog_document(casc, trace, &path, &scope);
    }
    let manifest = format!("{scope}gamedata.xml");
    if casc.catalog().resolve_virtual(&manifest).is_some() {
        load_catalog_document(casc, trace, &manifest, &scope);
    } else {
        let mut nested = casc
            .catalog()
            .entries()
            .filter_map(|entry| {
                let path = entry.path.as_str().replace('\\', "/").to_ascii_lowercase();
                (path.starts_with(&prefix) && path.ends_with(".xml")).then_some(path)
            })
            .collect::<Vec<_>>();
        nested.sort();
        nested.dedup();
        for path in nested {
            load_catalog_document(casc, trace, &path, &scope);
        }
    }
}

fn load_catalog_document(
    casc: &CascAssetStorage,
    trace: &mut CatalogTrace,
    path: &str,
    scope: &str,
) {
    let canonical = path.replace('\\', "/").to_ascii_lowercase();
    if !trace.visited.insert(canonical.clone()) {
        return;
    }
    let mut report = CatalogDocumentReport {
        order: trace.order,
        source: canonical.clone(),
        scope: scope.to_owned(),
        record_count: 0,
        includes: Vec::new(),
        open_error: None,
        parse_error: None,
    };
    trace.order += 1;

    let asset = match AssetPath::new(&canonical) {
        Ok(asset) => asset,
        Err(error) => {
            report.open_error = Some(error.to_string());
            trace.documents.push(report);
            return;
        }
    };
    let blob = match casc.open(&asset) {
        Ok(blob) => blob,
        Err(error) => {
            report.open_error = Some(error.to_string());
            trace.documents.push(report);
            return;
        }
    };
    if let Ok(includes) = parse_catalog_includes(&blob) {
        report.includes = includes.iter().map(|v| v.to_string()).collect();
        for include in includes.iter() {
            let include = include.replace('\\', "/");
            let nested = if include.to_ascii_lowercase().starts_with("mods/") {
                include
            } else {
                format!("{scope}{include}")
            };
            load_catalog_document(casc, trace, &nested, scope);
        }
    }
    match parse_catalog(&blob) {
        Ok(records) => {
            report.record_count = records.len();
            for record in records.iter() {
                trace
                    .records
                    .push(catalog_record_report(report.order, &canonical, record));
            }
            if !records.is_empty() {
                trace.resolver.push(&records);
            }
        }
        Err(error) => report.parse_error = Some(error.to_string()),
    }
    trace.documents.push(report);
}

fn load_stormmap_catalog_overrides(stormmap: &StormMapStorage, trace: &mut CatalogTrace) {
    let names = [
        "ActorData.xml",
        "ModelData.xml",
        "UnitData.xml",
        "TerrainData.xml",
        "TerrainTexData.xml",
        "WaterData.xml",
        "DoodadData.xml",
    ];
    for prefix in ["Base.StormData/GameData/", "GameData/"] {
        for name in names {
            let member = format!("{prefix}{name}");
            let Ok(blob) = stormmap.read_member(&member) else {
                continue;
            };
            load_stormmap_catalog_blob(trace, &member, &blob);
        }
    }
    for root in ["Base.StormData/GameData.xml", "GameData.xml"] {
        let Ok(blob) = stormmap.read_member(root) else {
            continue;
        };
        if let Ok(includes) = parse_catalog_includes(&blob) {
            let base = root.strip_suffix("GameData.xml").unwrap_or("");
            for include in includes.iter() {
                let member = format!("{base}{}", include.replace('\\', "/"));
                if let Ok(blob) = stormmap.read_member(&member) {
                    load_stormmap_catalog_blob(trace, &member, &blob);
                }
            }
        }
        break;
    }
}

fn load_stormmap_catalog_blob(trace: &mut CatalogTrace, member: &str, blob: &hots_game_data::Blob) {
    let source = format!("stormmap:{member}");
    let order = trace.order;
    trace.order += 1;
    let mut report = CatalogDocumentReport {
        order,
        source: source.clone(),
        scope: "stormmap-local".to_owned(),
        record_count: 0,
        includes: Vec::new(),
        open_error: None,
        parse_error: None,
    };
    match parse_catalog(blob) {
        Ok(records) => {
            report.record_count = records.len();
            for record in records.iter() {
                trace
                    .records
                    .push(catalog_record_report(order, &source, record));
            }
            if !records.is_empty() {
                trace.resolver.push(&records);
            }
        }
        Err(error) => report.parse_error = Some(error.to_string()),
    }
    trace.documents.push(report);
}

fn catalog_record_report(
    order: usize,
    source: &str,
    record: &CatalogRecord,
) -> CatalogRecordReport {
    CatalogRecordReport {
        order,
        source: source.to_owned(),
        class: record.class.to_string(),
        id: record.id.to_string(),
        parent: record.parent.as_ref().map(ToString::to_string),
        unit_name: record.unit_name.as_ref().map(ToString::to_string),
        fields: record
            .fields
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect(),
        actions: record
            .actions
            .iter()
            .map(|action| CatalogActionReport {
                path: action.path.to_string(),
                terms: action.terms.to_string(),
                send: action.send.to_string(),
            })
            .collect(),
    }
}

fn apply_cursed_hollow_coordinate_system(map: &mut hots_import::engine_assets::MapAsset) {
    let [_, min_y, _, max_y] = map.terrain.world_bounds;
    let actor_flip = Mat4::from_translation(Vec3::new(0.0, 0.0, -(min_y + max_y)))
        * Mat4::from_scale(Vec3::new(1.0, 1.0, -1.0));
    for actor in Arc::make_mut(&mut map.actors).iter_mut() {
        actor.transform = actor_flip * actor.transform;
    }
}

fn build_portal_socket_report(
    objects: &[hots_formats::stormmap::PlacedObject],
    imported_map: &hots_import::engine_assets::MapAsset,
) -> Vec<PortalSocketReport> {
    let mut result = Vec::new();
    let actor_by_id = imported_map
        .actors
        .iter()
        .map(|actor| (actor.source_id, actor))
        .collect::<HashMap<_, _>>();
    for object in objects.iter() {
        if object.kind != PlacedObjectKind::Unit
            || !object
                .object_type
                .eq_ignore_ascii_case("HallOfStormsLocationUnit")
        {
            continue;
        }
        let Some(hall_actor) = actor_by_id.get(&object.id).copied() else {
            continue;
        };
        let hall_native = translation(hall_actor.transform);
        let mut nearest: Option<(usize, f32)> = None;
        for (platform_index, platform) in objects.iter().enumerate() {
            if platform.kind != PlacedObjectKind::Doodad
                || !platform
                    .object_type
                    .eq_ignore_ascii_case("Storm_Doodad_KingsCrest_StartingPlatform")
            {
                continue;
            }
            let dx = platform.position[0] - object.position[0];
            let dy = platform.position[1] - object.position[1];
            let distance = dx * dx + dy * dy;
            if nearest.map_or(true, |(_, best)| distance < best) {
                nearest = Some((platform_index, distance));
            }
        }
        let (platform_id, platform_raw, platform_native, delta_raw, delta_native) =
            if let Some((platform_index, _)) = nearest {
                let platform = &objects[platform_index];
                let native = actor_by_id
                    .get(&platform.id)
                    .copied()
                    .map(|actor| translation(actor.transform));
                (
                    Some(platform.id),
                    Some(platform.position),
                    native,
                    Some([
                        platform.position[0] - object.position[0],
                        platform.position[1] - object.position[1],
                    ]),
                    native.map(|p| [p[0] - hall_native[0], p[2] - hall_native[2]]),
                )
            } else {
                (None, None, None, None, None)
            };
        result.push(PortalSocketReport {
            owner: object.player,
            hall_object_id: object.id,
            hall_raw_position: object.position,
            hall_display_native: hall_native,
            nearest_platform_object_id: platform_id,
            platform_raw_position: platform_raw,
            platform_display_native: platform_native,
            delta_raw_xy: delta_raw,
            delta_native_xz: delta_native,
        });
    }
    result
}

fn inspect_m3(
    casc: &CascAssetStorage,
    virtual_path: &str,
    uses: Option<&BTreeSet<String>>,
    texture_users: &mut HashMap<String, BTreeSet<String>>,
) -> Result<M3RenderReport, Box<dyn Error>> {
    let resolved = casc
        .catalog()
        .resolve_virtual(virtual_path)
        .ok_or_else(|| format!("M3 path not resolved: {virtual_path}"))?;
    let path = resolved.path.clone();
    let blob = casc.open(&path)?;
    let bytes_len = blob.bytes().len() as u64;
    let document = match M3Document::parse(blob) {
        Ok(document) => document,
        Err(error) => {
            return Ok(M3RenderReport {
                path: path.to_string(),
                bytes: bytes_len,
                model_version: None,
                vertex_flags: None,
                sections: Vec::new(),
                regions: Vec::new(),
                batches: Vec::new(),
                meshes: Vec::new(),
                materials: Vec::new(),
                animation_names: Vec::new(),
                effect_summary: EffectSummary {
                    particles: 0,
                    ribbons: 0,
                    lights: 0,
                },
                parse_error: Some(error.to_string()),
                import_error: None,
                used_by: uses
                    .map(|set| set.iter().cloned().collect())
                    .unwrap_or_default(),
            });
        }
    };
    let model = document.model_view().ok();
    let sections = document
        .sections()
        .iter()
        .map(|section| SectionReport {
            tag: String::from_utf8_lossy(&section.tag).into_owned(),
            version: section.version,
            count: section.count,
            bytes: section.stored_bytes,
        })
        .collect::<Vec<_>>();
    let (regions, batches) = model
        .as_ref()
        .map(|model| raw_regions_and_batches(&document, model.divisions))
        .transpose()?
        .unwrap_or_default();

    let mut report = M3RenderReport {
        path: path.to_string(),
        bytes: bytes_len,
        model_version: model.as_ref().map(|value| value.version),
        vertex_flags: model.as_ref().map(|value| value.vertex_flags),
        sections,
        regions,
        batches,
        meshes: Vec::new(),
        materials: Vec::new(),
        animation_names: Vec::new(),
        effect_summary: EffectSummary {
            particles: 0,
            ribbons: 0,
            lights: 0,
        },
        parse_error: None,
        import_error: None,
        used_by: uses
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default(),
    };

    match ModelImporter::import(&document) {
        Ok(imported) => {
            for handle in imported.asset.meshes.iter() {
                if let Some(mesh) = imported.meshes.get(handle) {
                    report.meshes.push(mesh_report(&mesh));
                }
            }
            for (slot, handle) in imported.asset.materials.iter().enumerate() {
                if let Some(material) = imported.materials.get(handle) {
                    for layer in material.layers.iter() {
                        texture_users
                            .entry(layer.logical_path.replace('\\', "/").to_ascii_lowercase())
                            .or_default()
                            .insert(format!("{}#material{}:{:?}", path, slot, layer.semantic));
                    }
                    report.materials.push(MaterialReport {
                        slot,
                        source_family: material.source_family,
                        blend_mode: material.blend_mode,
                        layer_operation: material.layer_operation,
                        emissive_operation: material.emissive_operation,
                        emissive2_operation: material.emissive2_operation,
                        render_flags: material.render_flags,
                        geometry_visible: material.render_flags & 0x8000_0000 != 0,
                        two_sided: material.two_sided,
                        unshaded: material.render_flags & 0x10 != 0,
                        no_shadows_cast: material.render_flags & 0x20 != 0,
                        no_shadows_receive: material.render_flags & 0x80 != 0,
                        cutout: material.cutout,
                        use_vertex_color: material.use_vertex_color,
                        use_vertex_alpha: material.use_vertex_alpha,
                        specularity: material.specularity,
                        emissive_multiplier: material.emissive_multiplier,
                        layers: material
                            .layers
                            .iter()
                            .map(|layer| LayerReport {
                                semantic: format!("{:?}", layer.semantic),
                                logical_path: layer.logical_path.to_string(),
                                uv_set: layer.uv_set,
                                channel: layer.channel,
                                alpha_factor: layer.alpha_factor,
                                flags: layer.flags,
                                uv_wrap_x: layer.flags & 0x4 != 0,
                                uv_wrap_y: layer.flags & 0x8 != 0,
                                color_invert: layer.flags & 0x10 != 0,
                                color_clamp: layer.flags & 0x20 != 0,
                                color_add_enabled: layer.flags & 0x40 != 0,
                                color_mult_enabled: layer.flags & 0x80 != 0,
                                color_multiply: layer.color_multiply,
                                color_add: layer.color_add,
                                uv_offset: layer.uv_offset.to_array(),
                                uv_angle: layer.uv_angle,
                                uv_tiling: layer.uv_tiling.to_array(),
                                flipbook_rows: layer.flipbook_rows,
                                flipbook_columns: layer.flipbook_columns,
                                flipbook_frame: layer.flipbook_frame,
                            })
                            .collect(),
                    });
                }
            }
            for handle in imported.asset.animations.iter() {
                if let Some(animation) = imported.animations.get(handle) {
                    report.animation_names.push(animation.name.to_string());
                }
            }
            for handle in imported.asset.effects.iter() {
                if let Some(effect) = imported.effects.get(handle) {
                    match effect.as_ref() {
                        EffectAsset::Particle(_) => report.effect_summary.particles += 1,
                        EffectAsset::Ribbon(_) => report.effect_summary.ribbons += 1,
                        EffectAsset::Light(_) => report.effect_summary.lights += 1,
                    }
                }
            }
        }
        Err(error) => report.import_error = Some(error.to_string()),
    }
    Ok(report)
}

fn mesh_report(mesh: &hots_import::engine_assets::MeshAsset) -> MeshReport {
    let mut submeshes = Vec::new();
    for (index, submesh) in mesh.submeshes.iter().enumerate() {
        let start = submesh.first_index as usize;
        let end = start
            .saturating_add(submesh.index_count as usize)
            .min(mesh.indices.len());
        let mut pmin = Vec3::splat(f32::INFINITY);
        let mut pmax = Vec3::splat(f32::NEG_INFINITY);
        let mut uv_min = [Vec2::splat(f32::INFINITY); 4];
        let mut uv_max = [Vec2::splat(f32::NEG_INFINITY); 4];
        let mut any = false;
        for vertex_index in mesh.indices[start..end].iter().copied() {
            let Some(vertex) = mesh.vertices.get(vertex_index as usize) else {
                continue;
            };
            any = true;
            pmin = pmin.min(vertex.position);
            pmax = pmax.max(vertex.position);
            for channel in 0..4 {
                uv_min[channel] = uv_min[channel].min(vertex.uv[channel]);
                uv_max[channel] = uv_max[channel].max(vertex.uv[channel]);
            }
        }
        if !any {
            pmin = Vec3::ZERO;
            pmax = Vec3::ZERO;
        }
        let uv_bounds = (0..4)
            .map(|channel| UvBounds {
                channel,
                min: if any {
                    uv_min[channel].to_array()
                } else {
                    [0.0, 0.0]
                },
                max: if any {
                    uv_max[channel].to_array()
                } else {
                    [0.0, 0.0]
                },
            })
            .collect();
        submeshes.push(SubmeshReport {
            index,
            first_index: submesh.first_index,
            index_count: submesh.index_count,
            material_slot: submesh.material_slot,
            position_min: pmin.to_array(),
            position_max: pmax.to_array(),
            uv_bounds,
        });
    }
    MeshReport {
        vertex_count: mesh.vertices.len(),
        index_count: mesh.indices.len(),
        submeshes,
    }
}

fn raw_regions_and_batches(
    document: &M3Document,
    divisions_ref: SectionReference,
) -> Result<(Vec<RegionReport>, Vec<BatchReport>), Box<dyn Error>> {
    let divisions = document.view(divisions_ref)?;
    let mut regions_out = Vec::new();
    let mut batches_out = Vec::new();
    for division_index in 0..divisions.meta.count as usize {
        let division = divisions.entry(division_index)?;
        let regions = document.view(reference(division, 12)?)?;
        let batches = document.view(reference(division, 24)?)?;
        for region_index in 0..regions.meta.count as usize {
            let bytes = regions.entry(region_index)?;
            let (
                first_vertex,
                vertex_count,
                first_face,
                face_count,
                first_bone,
                bone_count,
                uv_mul,
                uv_off,
            ) = match regions.meta.version {
                2 => (
                    u16_at(bytes, 4)? as u32,
                    u16_at(bytes, 6)? as u32,
                    u32_at(bytes, 8)?,
                    u32_at(bytes, 12)?,
                    u16_at(bytes, 18)?,
                    u16_at(bytes, 20)?,
                    16.0,
                    0.0,
                ),
                3 | 4 => (
                    u32_at(bytes, 8)?,
                    u32_at(bytes, 12)?,
                    u32_at(bytes, 16)?,
                    u32_at(bytes, 20)?,
                    u16_at(bytes, 26)?,
                    u16_at(bytes, 28)?,
                    16.0,
                    0.0,
                ),
                5 => (
                    u32_at(bytes, 8)?,
                    u32_at(bytes, 12)?,
                    u32_at(bytes, 16)?,
                    u32_at(bytes, 20)?,
                    u16_at(bytes, 26)?,
                    u16_at(bytes, 28)?,
                    f32_at(bytes, 40)?,
                    f32_at(bytes, 44)?,
                ),
                _ => continue,
            };
            regions_out.push(RegionReport {
                division: division_index,
                region: region_index,
                version: regions.meta.version,
                first_vertex,
                vertex_count,
                first_face,
                face_count,
                first_bone_lookup: first_bone,
                bone_lookup_count: bone_count,
                uv_multiply: uv_mul,
                uv_offset: uv_off,
            });
        }
        for batch_index in 0..batches.meta.count as usize {
            let bytes = batches.entry(batch_index)?;
            if batches.meta.version == 1 {
                batches_out.push(BatchReport {
                    division: division_index,
                    batch: batch_index,
                    region: u16_at(bytes, 4)?,
                    material_reference: u16_at(bytes, 10)?,
                });
            }
        }
    }
    Ok((regions_out, batches_out))
}

fn texture_report(
    casc: &CascAssetStorage,
    logical_path: String,
    users: BTreeSet<String>,
) -> Result<TextureReport, Box<dyn Error>> {
    let resolved = casc.catalog().resolve_virtual(&logical_path);
    let mut report = TextureReport {
        logical_path: logical_path.clone(),
        resolved: resolved.is_some(),
        resolved_path: resolved.map(|entry| entry.path.to_string()),
        bytes: resolved.map(|entry| entry.file_size),
        dds_width: None,
        dds_height: None,
        dds_mips: None,
        dds_fourcc: None,
        used_by: users.into_iter().collect(),
    };
    if let Some(entry) = resolved {
        if entry.path.as_str().ends_with(".dds") {
            if let Ok(blob) = casc.open(&entry.path) {
                let bytes = blob.bytes();
                if bytes.get(0..4) == Some(b"DDS ") && bytes.len() >= 128 {
                    report.dds_height = u32_at(bytes, 12).ok();
                    report.dds_width = u32_at(bytes, 16).ok();
                    report.dds_mips = u32_at(bytes, 28).ok();
                    if let Some(code) = bytes.get(84..88) {
                        report.dds_fourcc = Some(String::from_utf8_lossy(code).into_owned());
                    }
                }
            }
        }
    }
    Ok(report)
}

fn collect_m3_strings_record(record: &CatalogRecordReport, out: &mut BTreeSet<String>) {
    for (_, value) in &record.fields {
        collect_m3_strings(value, out);
    }
    for action in &record.actions {
        collect_m3_strings(&action.send, out);
    }
}

fn collect_m3_strings(value: &str, out: &mut BTreeSet<String>) {
    let normalized = value.replace('\\', "/").to_ascii_lowercase();
    for token in normalized.split(|ch: char| {
        ch.is_whitespace() || matches!(ch, '"' | '\'' | ',' | ';' | '(' | ')' | '[' | ']')
    }) {
        let token = token.trim_matches(|ch: char| ch == ':' || ch == '=');
        if token.ends_with(".m3") {
            out.insert(token.to_owned());
        }
    }
}

fn record_matches(record: &CatalogRecordReport, terms: &[String]) -> bool {
    let mut text =
        format!("{} {} {} ", record.class, record.id, record.source).to_ascii_lowercase();
    if let Some(parent) = &record.parent {
        text.push_str(&parent.to_ascii_lowercase());
        text.push(' ');
    }
    if let Some(unit) = &record.unit_name {
        text.push_str(&unit.to_ascii_lowercase());
        text.push(' ');
    }
    for (name, value) in &record.fields {
        text.push_str(&name.to_ascii_lowercase());
        text.push(' ');
        text.push_str(&value.to_ascii_lowercase());
        text.push(' ');
    }
    for action in &record.actions {
        text.push_str(&action.terms.to_ascii_lowercase());
        text.push(' ');
        text.push_str(&action.send.to_ascii_lowercase());
        text.push(' ');
    }
    terms_match(&text, terms)
}

fn terms_match(text: &str, terms: &[String]) -> bool {
    let lower = text.to_ascii_lowercase();
    terms.iter().any(|term| lower.contains(term))
}

fn scan_text_references(
    casc: &CascAssetStorage,
    scopes: &[String],
    global: bool,
    terms: &[String],
    max_hits: usize,
    hits: &mut Vec<TextHit>,
) {
    for entry in casc.catalog().entries() {
        if hits.len() >= max_hits {
            break;
        }
        let path = entry.path.as_str().replace('\\', "/").to_ascii_lowercase();
        if !(path.ends_with(".xml") || path.ends_with(".galaxy")) {
            continue;
        }
        if !global && !scopes.iter().any(|scope| path.starts_with(scope)) {
            continue;
        }
        let Ok(blob) = casc.open(&entry.path) else {
            continue;
        };
        let text = String::from_utf8_lossy(blob.bytes());
        for (line_index, line) in text.lines().enumerate() {
            if hits.len() >= max_hits {
                break;
            }
            let lower = line.to_ascii_lowercase();
            for term in terms {
                if lower.contains(term) {
                    hits.push(TextHit {
                        term: term.clone(),
                        source: path.clone(),
                        line: line_index + 1,
                        excerpt: line.trim().chars().take(600).collect(),
                    });
                    break;
                }
            }
        }
    }
}

fn write_risk_report(
    path: &Path,
    models: &[M3RenderReport],
    sockets: &[PortalSocketReport],
) -> Result<(), Box<dyn Error>> {
    let mut writer = BufWriter::new(File::create(path)?);
    writeln!(writer, "HotS render-forensics automatic risk report")?;
    writeln!(writer, "============================================")?;
    writeln!(writer)?;
    writeln!(writer, "PORTAL / SPAWN SOCKETS")?;
    for socket in sockets {
        writeln!(writer, "owner={} hall_raw={:?} hall_native={:?} platform_raw={:?} delta_raw_xy={:?} delta_native_xz={:?}",
            socket.owner, socket.hall_raw_position, socket.hall_display_native, socket.platform_raw_position, socket.delta_raw_xy, socket.delta_native_xz)?;
    }
    writeln!(writer)?;
    writeln!(writer, "M3 MATERIAL / UV RISKS")?;
    for model in models {
        if model.parse_error.is_some() || model.import_error.is_some() {
            writeln!(
                writer,
                "ERROR {} parse={:?} import={:?}",
                model.path, model.parse_error, model.import_error
            )?;
            continue;
        }
        let unusual_regions = model
            .regions
            .iter()
            .filter(|r| (r.uv_multiply - 16.0).abs() > 1.0e-5 || r.uv_offset.abs() > 1.0e-5)
            .count();
        let projected_uv_layers = model
            .materials
            .iter()
            .flat_map(|m| &m.layers)
            .filter(|l| l.uv_set > 3)
            .count();
        let alpha_layers = model
            .materials
            .iter()
            .flat_map(|m| &m.layers)
            .filter(|l| l.semantic.contains("Alpha"))
            .count();
        let emissive_only = model
            .materials
            .iter()
            .filter(|m| {
                let has_diffuse = m.layers.iter().any(|l| l.semantic == "Diffuse");
                let has_emissive = m
                    .layers
                    .iter()
                    .any(|l| l.semantic == "Emissive" || l.semantic == "Emissive2");
                !has_diffuse && has_emissive
            })
            .count();
        let transparent = model.materials.iter().filter(|m| m.blend_mode != 0).count();
        if unusual_regions != 0
            || projected_uv_layers != 0
            || alpha_layers != 0
            || emissive_only != 0
            || transparent != 0
        {
            writeln!(writer, "{}", model.path)?;
            writeln!(writer, "  unusual_REGN_uv={} projected/special_uv_layers={} alpha_layers={} emissive_only_materials={} nonopaque_materials={}",
                unusual_regions, projected_uv_layers, alpha_layers, emissive_only, transparent)?;
            for mesh in &model.meshes {
                for submesh in &mesh.submeshes {
                    let max_extent = submesh
                        .position_max
                        .iter()
                        .zip(submesh.position_min.iter())
                        .map(|(a, b)| a - b)
                        .fold(0.0f32, f32::max);
                    if max_extent > 15.0 {
                        writeln!(
                            writer,
                            "  large submesh #{} material={} extent={:.3} bounds={:?}..{:?}",
                            submesh.index,
                            submesh.material_slot,
                            max_extent,
                            submesh.position_min,
                            submesh.position_max
                        )?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn select_variation(casc: &CascAssetStorage, base: &str, variation: u32) -> Option<String> {
    if variation == 0 {
        return casc
            .catalog()
            .resolve_virtual(base)
            .map(|_| base.to_owned());
    }
    let normalized = base.replace('\\', "/").to_ascii_lowercase();
    let stem = normalized.strip_suffix(".m3")?;
    let candidate = format!("{stem}_{variation}.m3");
    if casc.catalog().resolve_virtual(&candidate).is_some() {
        return Some(candidate);
    }
    casc.catalog()
        .resolve_virtual(&normalized)
        .map(|_| normalized)
}

fn kind_name(kind: PlacedObjectKind) -> &'static str {
    match kind {
        PlacedObjectKind::Unit => "unit",
        PlacedObjectKind::Doodad => "doodad",
        PlacedObjectKind::Point => "point",
    }
}

fn translation(matrix: Mat4) -> [f32; 3] {
    matrix.w_axis.truncate().to_array()
}

fn reference(bytes: &[u8], offset: usize) -> Result<SectionReference, Box<dyn Error>> {
    Ok(SectionReference {
        entries: u32_at(bytes, offset)?,
        index: hots_formats::SectionIndex(u32_at(bytes, offset + 4)?),
        flags: u32_at(bytes, offset + 8)?,
    })
}

fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, Box<dyn Error>> {
    Ok(u16::from_le_bytes(
        bytes
            .get(offset..offset + 2)
            .ok_or("truncated u16")?
            .try_into()?,
    ))
}

fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, Box<dyn Error>> {
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or("truncated u32")?
            .try_into()?,
    ))
}

fn f32_at(bytes: &[u8], offset: usize) -> Result<f32, Box<dyn Error>> {
    Ok(f32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or("truncated f32")?
            .try_into()?,
    ))
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), Box<dyn Error>> {
    serde_json::to_writer_pretty(BufWriter::new(File::create(path)?), value)?;
    Ok(())
}

fn write_jsonl<T: Serialize>(path: &Path, values: &[T]) -> Result<(), Box<dyn Error>> {
    let mut writer = BufWriter::new(File::create(path)?);
    for value in values {
        serde_json::to_writer(&mut writer, value)?;
        writeln!(writer)?;
    }
    Ok(())
}

fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch
            } else {
                '_'
            }
        })
        .collect()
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
