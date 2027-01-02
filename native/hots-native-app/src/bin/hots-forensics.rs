use hots_formats::{
    stormmap::{
        parse_catalog, parse_catalog_includes, parse_placed_objects, parse_water, TerrainDocument,
    },
    M3Document,
};
use hots_game_data::{
    discover_installation, locate_stormmap_slug, map_mod_order, AssetPath, AssetStorage,
    CascAssetStorage, StormMapStorage, BASE_MODS,
};
use hots_import::engine_assets::{
    AnimatedProperty, EffectAsset, MaterialAsset, ParticleEmitterAsset, RibbonEmitterAsset,
    TextureSlot, PARTICLE_EMISSION_RATE_TARGET_BASE, PARTICLE_SPEED_MAX_TARGET_BASE,
    PARTICLE_SPEED_MIN_TARGET_BASE,
};
use hots_import::{CatalogResolver, MapImporter, ModelImporter};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    env,
    error::Error,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug)]
struct Options {
    out: Option<PathBuf>,
    all_m3: bool,
    quick: bool,
    filter: Option<String>,
    max_m3: usize,
    map: Option<String>,
    all_maps: bool,
    texture_metadata: bool,
    raw_prefix_bytes: usize,
}

#[derive(Serialize)]
struct Summary {
    generated_unix: u64,
    install: String,
    build_version: String,
    build_key: String,
    indexed_paths: usize,
    total_indexed_bytes: u64,
    extension_counts: BTreeMap<String, u64>,
    extension_bytes: BTreeMap<String, u64>,
    deep_scan_requested: bool,
    m3_candidates: usize,
    m3_scanned: usize,
    m3_parse_ok: usize,
    m3_import_ok: usize,
    m3_failures: usize,
    m3a_scanned: usize,
    m3a_parse_ok: usize,
    game_data_xml_scanned: usize,
    game_data_xml_parsed: usize,
    game_data_records: usize,
    maps_requested: usize,
    maps_scanned: usize,
    texture_metadata_scanned: usize,
    texture_metadata_ok: usize,
    output_dir: String,
}

#[derive(Serialize)]
struct SectionReport {
    tag: String,
    version: u32,
    count: u32,
    stored_bytes: u32,
}

#[derive(Serialize)]
struct LayerReport {
    semantic: String,
    logical_path: String,
    uv_set: u8,
    channel: u8,
    alpha_factor: f32,
    flags: u32,
    color_multiply: f32,
    color_add: f32,
    constant_color: [f32; 4],
    uv_offset: [f32; 2],
    uv_angle: f32,
    uv_tiling: [f32; 2],
    flipbook_rows: u16,
    flipbook_columns: u16,
    flipbook_frame: u16,
}

#[derive(Serialize)]
struct MaterialReport {
    slot: usize,
    source_family: u8,
    blend_mode: u8,
    layer_operation: u8,
    emissive_operation: u8,
    emissive2_operation: u8,
    render_flags: u32,
    additional_flags: u32,
    depth_blend_falloff: f32,
    cutout: f32,
    two_sided: bool,
    use_vertex_color: bool,
    use_vertex_alpha: bool,
    specularity: f32,
    specular_multiplier: f32,
    emissive_multiplier: f32,
    graph_data_bytes: usize,
    graph_prefix_hex: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    graph_hex: Option<String>,
    layers: Vec<LayerReport>,
}

#[derive(Serialize)]
struct SubmeshReport {
    material_slot: u16,
    source_region: u32,
    index_count: u32,
    vertex_alpha_min: f32,
    vertex_alpha_max: f32,
    vertex_alpha_average: f32,
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
}

#[derive(Serialize)]
struct ParticleReport {
    source_index: u16,
    material_slot: u32,
    bone_index: u16,
    max_particles: u32,
    emission_rate: f32,
    emission_count: i16,
    world_space: bool,
    simulate_init: bool,
    speed: [f32; 2],
    emission_angles: [f32; 2],
    emission_spreads: [f32; 2],
    lifespan: [f32; 2],
    randomize_speed: bool,
    randomize_lifespan: bool,
    randomize_size: bool,
    randomize_color: bool,
    acceleration: [f32; 3],
    drag: f32,
    area_type: u32,
    emission_type: u32,
    area_size: [f32; 3],
    area_radius: f32,
    sizes: [[f32; 3]; 2],
    colors: [[f32; 4]; 6],
    color_middle: f32,
    alpha_middle: f32,
    size_middle: f32,
    atlas_columns: u16,
    atlas_rows: u16,
    atlas_frames: [u8; 4],
    phase1_length: f32,
    particle_type: u32,
    length_width_ratio: f32,
    flags: u32,
}

#[derive(Serialize)]
struct RibbonReport {
    material_slot: u32,
    bone_index: u16,
    speed: f32,
    lifespan: f32,
    gravity: f32,
    size: [f32; 3],
    colors: [[f32; 4]; 3],
    ribbon_type: u32,
    divisions: f32,
    sides: u32,
    length: f32,
    flags: u32,
}

#[derive(Serialize)]
struct ParticleTrackReport {
    clip: String,
    duration_seconds: f32,
    target: u32,
    target_kind: String,
    source_index: u32,
    property: String,
    times: Vec<f32>,
    values: Vec<[f32; 4]>,
}

#[derive(Serialize)]
struct AnimationTrackReport {
    target: u32,
    property: String,
    times: Vec<f32>,
    values: Vec<[f32; 4]>,
}

#[derive(Serialize)]
struct AnimationClipReport {
    name: String,
    duration_seconds: f32,
    tracks: Vec<AnimationTrackReport>,
}

#[derive(Serialize)]
struct RawRenderSection {
    tag: String,
    version: u32,
    count: u32,
    bytes: u32,
    hex: String,
}

#[derive(Serialize)]
struct M3Report {
    path: String,
    bytes: u64,
    model_version: Option<u32>,
    vertex_flags: Option<u32>,
    sections: Vec<SectionReport>,
    material_reference_count: Option<u32>,
    standard_material_count: Option<u32>,
    displacement_material_count: Option<u32>,
    composite_material_count: Option<u32>,
    terrain_material_count: Option<u32>,
    volume_material_count: Option<u32>,
    creep_material_count: Option<u32>,
    volume_noise_material_count: Option<u32>,
    reflection_material_count: Option<u32>,
    lens_flare_material_count: Option<u32>,
    buffer_material_count: Option<u32>,
    particle_count_raw: Option<u32>,
    ribbon_count_raw: Option<u32>,
    light_count_raw: Option<u32>,
    parse_error: Option<String>,
    import_error: Option<String>,
    mesh_count: usize,
    material_count: usize,
    animation_count: usize,
    effect_count: usize,
    materials: Vec<MaterialReport>,
    submeshes: Vec<SubmeshReport>,
    animations: Vec<AnimationClipReport>,
    particles: Vec<ParticleReport>,
    ribbons: Vec<RibbonReport>,
    particle_tracks: Vec<ParticleTrackReport>,
    raw_render_sections: Vec<RawRenderSection>,
}

#[derive(Serialize)]
struct FailureReport {
    path: String,
    stage: String,
    error: String,
}

#[derive(Serialize)]
struct WaterReport {
    water_id: String,
    bounds: [f32; 4],
    catalog_height: Option<f32>,
}

#[derive(Serialize)]
struct ObjectReport {
    id: u64,
    kind: String,
    object_type: String,
    position: [f32; 3],
    variation: u32,
    player: u32,
    resolved_actor: Option<String>,
    resolved_model: Option<String>,
    resolved_path: Option<String>,
    created_paths: Vec<String>,
}

#[derive(Serialize)]
struct StormMapReport {
    slug: String,
    battleground: String,
    path: String,
    catalog_records: usize,
    catalog_classes: usize,
    dependencies: Vec<String>,
    terrain_width: Option<u32>,
    terrain_height: Option<u32>,
    terrain_standard_height: Option<f32>,
    terrain_texture_ids: Vec<String>,
    object_count: usize,
    owner_histogram: BTreeMap<u32, usize>,
    objects: Vec<ObjectReport>,
    water: Vec<WaterReport>,
    errors: Vec<String>,
}

#[derive(Serialize)]
struct TextureMetadataReport {
    logical_path: String,
    resolved_path: Option<String>,
    references: u64,
    file_size: Option<u64>,
    width: Option<u32>,
    height: Option<u32>,
    mip_levels: Option<u32>,
    array_layers: Option<u32>,
    format: Option<String>,
    inspect_ok: bool,
    error: Option<String>,
}

#[derive(Default)]
struct ScopedCatalogStats {
    discovered: usize,
    loaded: usize,
    failed: usize,
    manifests: usize,
    direct_catalogs: usize,
}

const FORENSICS_MAPS: &[&str] = &[
    "battlefield-of-eternity",
    "braxis-holdout",
    "alterac-pass",
    "cursed-hollow",
    "garden-of-terror",
    "tomb-of-the-spider-queen",
    "sky-temple",
    "hanamura-temple",
    "volskaya-foundry",
    "warhead-junction",
    "blackhearts-bay",
    "infernal-shrines",
    "dragon-shire",
    "towers-of-doom",
    "haunted-mines",
];

fn main() {
    if let Err(error) = run() {
        eprintln!("[hots-forensics] ERROR: {error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let options = parse_options()?;
    let install = discover_installation()?;
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.join("../..");
    let cache_root = repo_root.join(".codex-local/cache/casc-index");
    let storage = CascAssetStorage::open(install.root(), &install.build().build_key, &cache_root)?;

    let generated_unix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let out_dir = options.out.unwrap_or_else(|| {
        repo_root.join("hots-forensics").join(format!(
            "{}-{}",
            sanitize(&install.build().version),
            generated_unix
        ))
    });
    fs::create_dir_all(&out_dir)?;

    println!("[hots-forensics] install={}", install.root().display());
    println!("[hots-forensics] build={}", install.build().version);
    println!("[hots-forensics] indexed={}", storage.catalog().len());
    println!("[hots-forensics] output={}", out_dir.display());

    let mut extension_counts = BTreeMap::<String, u64>::new();
    let mut extension_bytes = BTreeMap::<String, u64>::new();
    let mut total_indexed_bytes = 0_u64;
    let inventory_file = File::create(out_dir.join("inventory.csv"))?;
    let mut inventory = BufWriter::new(inventory_file);
    let render_file = File::create(out_dir.join("render-assets.csv"))?;
    let mut render_assets = BufWriter::new(render_file);
    writeln!(
        inventory,
        "path,size,locale_flags,content_flags,content_key,encoded_key,render_kind"
    )?;
    writeln!(
        render_assets,
        "path,size,render_kind,content_key,encoded_key"
    )?;
    for entry in storage.catalog().entries() {
        total_indexed_bytes = total_indexed_bytes.saturating_add(entry.file_size);
        let ext = extension(entry.path.as_str());
        *extension_counts.entry(ext.clone()).or_default() += 1;
        *extension_bytes.entry(ext).or_default() += entry.file_size;
        let kind = render_kind(entry.path.as_str());
        writeln!(
            inventory,
            "\"{}\",{},{},{},{},{},{}",
            entry.path.as_str().replace('"', "\"\""),
            entry.file_size,
            entry.locale_flags,
            entry.content_flags,
            hex16(&entry.content_key),
            hex16(&entry.encoded_key),
            kind,
        )?;
        if kind != "other" {
            writeln!(
                render_assets,
                "\"{}\",{},{},{},{}",
                entry.path.as_str().replace('"', "\"\""),
                entry.file_size,
                kind,
                hex16(&entry.content_key),
                hex16(&entry.encoded_key),
            )?;
        }
    }
    inventory.flush()?;
    render_assets.flush()?;
    write_json(
        &out_dir.join("extension-counts.json"),
        &(&extension_counts, &extension_bytes),
    )?;

    // Global GameData coverage is intentionally an inventory view: every installed
    // GameData XML contributes to class/version coverage. Exact per-map actor/model
    // resolution below uses the dependency-scoped resolver in retail override order.
    let (_global_resolver, game_data_xml_scanned, game_data_xml_parsed, game_data_records) =
        build_catalog_resolver(&storage, &out_dir)?;

    let requested_maps = if options.all_maps {
        FORENSICS_MAPS
            .iter()
            .map(|value| (*value).to_owned())
            .collect::<Vec<_>>()
    } else {
        vec![options
            .map
            .clone()
            .unwrap_or_else(|| "cursed-hollow".to_owned())]
    };
    let maps_dir = out_dir.join("maps");
    fs::create_dir_all(&maps_dir)?;
    let mut maps_scanned = 0usize;
    for slug in &requested_maps {
        match inspect_stormmap(&install, &storage, slug) {
            Ok(report) => {
                write_json(&maps_dir.join(format!("{}.json", sanitize(slug))), &report)?;
                maps_scanned += 1;
            }
            Err(error) => {
                write_json(
                    &maps_dir.join(format!("{}-error.json", sanitize(slug))),
                    &serde_json::json!({"slug": slug, "error": error.to_string()}),
                )?;
            }
        }
    }

    let candidates = storage
        .catalog()
        .entries()
        .filter(|entry| {
            let path = entry.path.as_str();
            (path.ends_with(".m3") || path.ends_with(".m3a"))
                && options
                    .filter
                    .as_ref()
                    .map(|needle| path.contains(needle))
                    .unwrap_or(true)
        })
        .map(|entry| (entry.path.clone(), entry.file_size))
        .collect::<Vec<_>>();
    let m3_candidates = candidates
        .iter()
        .filter(|(p, _)| p.as_str().ends_with(".m3"))
        .count();

    let deep_scan = !options.quick && options.all_m3;
    let mut m3_scanned = 0_usize;
    let mut m3_parse_ok = 0_usize;
    let mut m3_import_ok = 0_usize;
    let mut m3_failures = 0_usize;
    let mut m3a_scanned = 0_usize;
    let mut m3a_parse_ok = 0_usize;
    let mut section_versions = BTreeMap::<String, u64>::new();
    let mut texture_references = BTreeMap::<String, u64>::new();
    let mut texture_metadata_scanned = 0usize;
    let mut texture_metadata_ok = 0usize;

    if deep_scan {
        let mut m3_writer = BufWriter::new(File::create(out_dir.join("m3.jsonl"))?);
        let mut failures_writer = BufWriter::new(File::create(out_dir.join("failures.jsonl"))?);
        let mut m3_seen = 0_usize;
        for (path, size) in candidates {
            if path.as_str().ends_with(".m3") {
                if options.max_m3 != 0 && m3_seen >= options.max_m3 {
                    continue;
                }
                m3_seen += 1;
                m3_scanned += 1;
                if m3_scanned % 100 == 0 {
                    println!("[hots-forensics] M3 {m3_scanned}/{m3_candidates}");
                }
                match inspect_m3(
                    &storage,
                    &path,
                    size,
                    &mut section_versions,
                    &mut texture_references,
                    options.raw_prefix_bytes,
                ) {
                    Ok((report, parsed, imported)) => {
                        if parsed {
                            m3_parse_ok += 1;
                        }
                        if imported {
                            m3_import_ok += 1;
                        }
                        if report.parse_error.is_some() || report.import_error.is_some() {
                            m3_failures += 1;
                        }
                        serde_json::to_writer(&mut m3_writer, &report)?;
                        writeln!(m3_writer)?;
                    }
                    Err(error) => {
                        m3_failures += 1;
                        serde_json::to_writer(
                            &mut failures_writer,
                            &FailureReport {
                                path: path.to_string(),
                                stage: "open".into(),
                                error: error.to_string(),
                            },
                        )?;
                        writeln!(failures_writer)?;
                    }
                }
            } else if path.as_str().ends_with(".m3a") {
                m3a_scanned += 1;
                match storage.open(&path) {
                    Ok(blob) => match M3Document::parse(blob) {
                        Ok(document) => {
                            m3a_parse_ok += 1;
                            for section in document.sections() {
                                *section_versions
                                    .entry(format!(
                                        "{}:v{}",
                                        tag_string(section.tag),
                                        section.version
                                    ))
                                    .or_default() += section.count.max(1) as u64;
                            }
                        }
                        Err(error) => {
                            serde_json::to_writer(
                                &mut failures_writer,
                                &FailureReport {
                                    path: path.to_string(),
                                    stage: "m3a-parse".into(),
                                    error: error.to_string(),
                                },
                            )?;
                            writeln!(failures_writer)?;
                        }
                    },
                    Err(error) => {
                        serde_json::to_writer(
                            &mut failures_writer,
                            &FailureReport {
                                path: path.to_string(),
                                stage: "m3a-open".into(),
                                error: error.to_string(),
                            },
                        )?;
                        writeln!(failures_writer)?;
                    }
                }
            }
        }
        m3_writer.flush()?;
        failures_writer.flush()?;
        write_json(&out_dir.join("m3-section-versions.json"), &section_versions)?;
        let texture_resolution = texture_references
            .iter()
            .map(|(path, refs)| {
                let resolved = storage.catalog().resolve_virtual(path);
                (
                    path.clone(),
                    serde_json::json!({
                        "references": refs,
                        "resolved": resolved.is_some(),
                        "resolved_path": resolved.map(|e| e.path.to_string()),
                        "bytes": resolved.map(|e| e.file_size),
                    }),
                )
            })
            .collect::<BTreeMap<_, _>>();
        write_json(
            &out_dir.join("texture-references.json"),
            &texture_resolution,
        )?;

        if options.texture_metadata {
            let mut writer = BufWriter::new(File::create(out_dir.join("texture-metadata.jsonl"))?);
            let unique_textures = texture_references.len();
            println!(
                "[hots-forensics] decoding metadata for {unique_textures} referenced textures..."
            );
            for (logical_path, references) in &texture_references {
                texture_metadata_scanned += 1;
                if texture_metadata_scanned % 250 == 0 {
                    println!(
                        "[hots-forensics] texture metadata {}/{}",
                        texture_metadata_scanned, unique_textures
                    );
                }
                let resolved = storage.catalog().resolve_virtual(logical_path);
                let mut report = TextureMetadataReport {
                    logical_path: logical_path.clone(),
                    resolved_path: resolved.map(|entry| entry.path.to_string()),
                    references: *references,
                    file_size: resolved.map(|entry| entry.file_size),
                    width: None,
                    height: None,
                    mip_levels: None,
                    array_layers: None,
                    format: None,
                    inspect_ok: false,
                    error: None,
                };
                if let Some(entry) = resolved {
                    match storage.open(&entry.path) {
                        Ok(blob) => match hots_formats::dds::inspect_metadata(&blob) {
                            Ok(metadata) => {
                                report.width = Some(metadata.width);
                                report.height = Some(metadata.height);
                                report.mip_levels = Some(metadata.mipmaps);
                                report.array_layers = Some(metadata.layers);
                                report.format = Some(metadata.format);
                                report.inspect_ok = true;
                                texture_metadata_ok += 1;
                            }
                            Err(error) => report.error = Some(error.to_string()),
                        },
                        Err(error) => report.error = Some(error.to_string()),
                    }
                } else {
                    report.error = Some("unresolved virtual texture path".to_owned());
                }
                serde_json::to_writer(&mut writer, &report)?;
                writeln!(writer)?;
            }
            writer.flush()?;
        }
    } else {
        println!("[hots-forensics] deep M3 scan skipped (use --all-m3)");
    }

    let summary = Summary {
        generated_unix,
        install: install.root().display().to_string(),
        build_version: install.build().version.clone(),
        build_key: install.build().build_key.clone(),
        indexed_paths: storage.catalog().len(),
        total_indexed_bytes,
        extension_counts,
        extension_bytes,
        deep_scan_requested: deep_scan,
        m3_candidates,
        m3_scanned,
        m3_parse_ok,
        m3_import_ok,
        m3_failures,
        m3a_scanned,
        m3a_parse_ok,
        game_data_xml_scanned,
        game_data_xml_parsed,
        game_data_records,
        maps_requested: requested_maps.len(),
        maps_scanned,
        texture_metadata_scanned,
        texture_metadata_ok,
        output_dir: out_dir.display().to_string(),
    };
    write_json(&out_dir.join("summary.json"), &summary)?;
    println!("[hots-forensics] DONE: {}", out_dir.display());
    Ok(())
}

fn parse_options() -> Result<Options, Box<dyn Error>> {
    let mut options = Options {
        out: None,
        all_m3: false,
        quick: false,
        filter: None,
        max_m3: 0,
        map: None,
        all_maps: false,
        texture_metadata: false,
        raw_prefix_bytes: 1024,
    };
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--all-m3" => options.all_m3 = true,
            "--quick" => options.quick = true,
            "--out" => options.out = Some(PathBuf::from(args.next().ok_or("--out requires path")?)),
            "--filter" => {
                options.filter = Some(
                    args.next()
                        .ok_or("--filter requires text")?
                        .replace('\\', "/")
                        .to_ascii_lowercase(),
                )
            }
            "--max-m3" => {
                options.max_m3 = args.next().ok_or("--max-m3 requires number")?.parse()?
            }
            "--map" => {
                options.map = Some(
                    args.next()
                        .ok_or("--map requires slug")?
                        .to_ascii_lowercase(),
                )
            }
            "--all-maps" => options.all_maps = true,
            "--texture-metadata" => options.texture_metadata = true,
            "--raw-prefix" => {
                options.raw_prefix_bytes = args
                    .next()
                    .ok_or("--raw-prefix requires byte count")?
                    .parse()?
            }
            "--help" | "-h" => {
                println!("hots-forensics [--all-m3] [--texture-metadata] [--all-maps | --map SLUG] [--quick] [--out DIR] [--filter TEXT] [--max-m3 N] [--raw-prefix BYTES]");
                std::process::exit(0);
            }
            unknown => return Err(format!("unknown argument: {unknown}").into()),
        }
    }
    if options.all_m3 && !options.quick && options.filter.is_none() {
        // The full corpus is intended to answer texture-resolution/mip questions,
        // so include metadata unless the caller explicitly chose --quick. A
        // filtered model probe should stay focused and must not decode all DDS
        // metadata as an unrelated side effect.
        options.texture_metadata = true;
    }
    Ok(options)
}

fn build_catalog_resolver(
    storage: &CascAssetStorage,
    out_dir: &Path,
) -> Result<(CatalogResolver, usize, usize, usize), Box<dyn Error>> {
    let mut resolver = CatalogResolver::default();
    let mut scanned = 0_usize;
    let mut parsed = 0_usize;
    let mut records_total = 0_usize;
    let mut errors = Vec::<FailureReport>::new();

    let paths = storage
        .catalog()
        .entries()
        .filter(|entry| {
            let path = entry.path.as_str();
            path.ends_with(".xml") && path.contains("/gamedata/")
        })
        .map(|entry| entry.path.clone())
        .collect::<Vec<_>>();

    for path in paths {
        scanned += 1;
        match storage.open(&path) {
            Ok(blob) => match parse_catalog(&blob) {
                Ok(records) => {
                    parsed += 1;
                    records_total += records.len();
                    resolver.push(&records);
                }
                Err(error) => errors.push(FailureReport {
                    path: path.to_string(),
                    stage: "gamedata-parse".into(),
                    error: error.to_string(),
                }),
            },
            Err(error) => errors.push(FailureReport {
                path: path.to_string(),
                stage: "gamedata-open".into(),
                error: error.to_string(),
            }),
        }
    }
    write_json(&out_dir.join("gamedata-errors.json"), &errors)?;
    let coverage = resolver
        .class_coverage()
        .into_iter()
        .map(|(class, count)| (class.to_string(), count))
        .collect::<BTreeMap<_, _>>();
    write_json(&out_dir.join("gamedata-class-coverage.json"), &coverage)?;
    Ok((resolver, scanned, parsed, records_total))
}

fn battleground_id(slug: &str) -> String {
    let requested = slug
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect::<String>();
    match requested.as_str() {
        "gardenofterror" => "hauntedwoods".to_owned(),
        "infernalshrines" => "shrines".to_owned(),
        "skytemple" => "controlpoints".to_owned(),
        "tombofthespiderqueen" => "crypts".to_owned(),
        "hanamuratemple" => "hanamura".to_owned(),
        "volskayafoundry" => "volskaya".to_owned(),
        _ => requested,
    }
}

fn casc_path_exists(storage: &CascAssetStorage, path: &str) -> bool {
    storage.catalog().resolve_virtual(path).is_some()
}

fn load_scoped_catalog_document(
    storage: &CascAssetStorage,
    resolver: &mut CatalogResolver,
    path: &str,
    scope_root: &str,
    visited: &mut HashSet<String>,
    stats: &mut ScopedCatalogStats,
) {
    let canonical = path.replace('\\', "/").to_ascii_lowercase();
    if !visited.insert(canonical.clone()) {
        return;
    }
    stats.discovered += 1;

    let Ok(asset_path) = AssetPath::new(&canonical) else {
        stats.failed += 1;
        return;
    };
    let Ok(blob) = storage.open(&asset_path) else {
        stats.failed += 1;
        return;
    };

    if let Ok(includes) = parse_catalog_includes(&blob) {
        if !includes.is_empty() {
            stats.manifests += 1;
        }
        for include in includes.iter() {
            let include = include.replace('\\', "/");
            let include_path = if include.to_ascii_lowercase().starts_with("mods/") {
                include
            } else {
                format!("{scope_root}{include}")
            };
            load_scoped_catalog_document(
                storage,
                resolver,
                &include_path,
                scope_root,
                visited,
                stats,
            );
        }
    }

    match parse_catalog(&blob) {
        Ok(records) => {
            if !records.is_empty() {
                resolver.push(&records);
            }
            stats.loaded += 1;
        }
        Err(_) => stats.failed += 1,
    }
}

fn load_scoped_catalog_scope(
    storage: &CascAssetStorage,
    resolver: &mut CatalogResolver,
    scope_root: &str,
    visited: &mut HashSet<String>,
    stats: &mut ScopedCatalogStats,
) {
    let scope_root = scope_root.replace('\\', "/").to_ascii_lowercase();
    let game_data_prefix = format!("{scope_root}gamedata/");

    // Direct Base.StormData/GameData/*.xml files are part of the mod even when
    // GameData.xml also exists. Load them first, then ordered includes.
    let mut direct_paths = storage
        .catalog()
        .entries()
        .filter_map(|entry| {
            let path = entry.path.as_str().replace('\\', "/").to_ascii_lowercase();
            if !path.starts_with(&game_data_prefix) || !path.ends_with(".xml") {
                return None;
            }
            let relative = &path[game_data_prefix.len()..];
            (!relative.contains('/')).then_some(path)
        })
        .collect::<Vec<_>>();
    direct_paths.sort();
    direct_paths.dedup();

    for path in direct_paths {
        let was_visited = visited.contains(&path);
        load_scoped_catalog_document(storage, resolver, &path, &scope_root, visited, stats);
        if !was_visited {
            stats.direct_catalogs += 1;
        }
    }

    let manifest = format!("{scope_root}gamedata.xml");
    if casc_path_exists(storage, &manifest) {
        load_scoped_catalog_document(storage, resolver, &manifest, &scope_root, visited, stats);
        return;
    }

    // Map mods sometimes have nested GameData XML but no include manifest.
    let mut paths = storage
        .catalog()
        .entries()
        .filter_map(|entry| {
            let path = entry.path.as_str().replace('\\', "/").to_ascii_lowercase();
            (path.starts_with(&game_data_prefix) && path.ends_with(".xml")).then_some(path)
        })
        .collect::<Vec<_>>();
    paths.sort();
    paths.dedup();
    for path in paths {
        load_scoped_catalog_document(storage, resolver, &path, &scope_root, visited, stats);
    }
}

/// GameData roots of the mods the map runs on, in the engine's load order.
fn map_mod_scopes(storage: &CascAssetStorage, map: &StormMapStorage) -> Result<Vec<String>, Box<dyn Error>> {
    Ok(map_mod_order(storage, map)?.into_iter().map(|package| format!("{package}/base.stormdata/")).collect())
}

fn load_stormmap_catalog_overrides(map: &StormMapStorage, resolver: &mut CatalogResolver) -> usize {
    let direct_names = [
        "ActorData.xml",
        "ModelData.xml",
        "UnitData.xml",
        "TerrainData.xml",
        "TerrainTexData.xml",
        "WaterData.xml",
        "DoodadData.xml",
    ];

    let mut loaded = 0usize;
    for prefix in ["Base.StormData/GameData/", "GameData/"] {
        for name in direct_names {
            let member = format!("{prefix}{name}");
            let Ok(blob) = map.read_member(&member) else {
                continue;
            };
            if let Ok(records) = parse_catalog(&blob) {
                if !records.is_empty() {
                    resolver.push(&records);
                }
                loaded += 1;
            }
        }
    }

    for root in ["Base.StormData/GameData.xml", "GameData.xml"] {
        let Ok(blob) = map.read_member(root) else {
            continue;
        };
        let Ok(includes) = parse_catalog_includes(&blob) else {
            continue;
        };
        let base = root.strip_suffix("GameData.xml").unwrap_or("");
        for include in includes.iter() {
            let member = format!("{base}{}", include.replace('\\', "/"));
            if let Ok(blob) = map.read_member(&member) {
                if let Ok(records) = parse_catalog(&blob) {
                    if !records.is_empty() {
                        resolver.push(&records);
                    }
                    loaded += 1;
                }
            }
        }
        break;
    }

    loaded
}

fn build_scoped_map_resolver(
    storage: &CascAssetStorage,
    map: &StormMapStorage,
) -> Result<(CatalogResolver, Vec<String>, ScopedCatalogStats), Box<dyn Error>> {
    let mut scopes = Vec::<String>::new();
    let mut scope_seen = HashSet::<String>::new();
    let mut push_scope = |scope: String| {
        let canonical = scope.replace('\\', "/").to_ascii_lowercase();
        if scope_seen.insert(canonical.clone()) {
            scopes.push(canonical);
        }
    };

    for package in BASE_MODS {
        push_scope(format!("{package}/base.stormdata/"));
    }
    for scope in map_mod_scopes(storage, map)? {
        push_scope(scope);
    }

    let mut resolver = CatalogResolver::default();
    let mut visited = HashSet::new();
    let mut stats = ScopedCatalogStats::default();
    for scope in &scopes {
        load_scoped_catalog_scope(storage, &mut resolver, scope, &mut visited, &mut stats);
    }

    let _ = load_stormmap_catalog_overrides(map, &mut resolver);
    Ok((resolver, scopes, stats))
}

fn inspect_stormmap(
    install: &hots_game_data::GameInstall,
    storage: &CascAssetStorage,
    slug: &str,
) -> Result<StormMapReport, Box<dyn Error>> {
    let battleground = battleground_id(slug);
    let map_path = locate_stormmap_slug(install.root(), slug)?;
    let map = StormMapStorage::open(&map_path)?;
    let (resolver, scopes, _stats) = build_scoped_map_resolver(storage, &map)?;
    let mut errors = Vec::new();

    let terrain = match (
        map.read_member("t3Terrain.xml"),
        map.read_member("t3HeightMap"),
    ) {
        (Ok(xml), Ok(height)) => TerrainDocument::parse(&xml, &height)
            .map_err(|e| e.to_string())
            .ok(),
        (Err(e), _) | (_, Err(e)) => {
            errors.push(e.to_string());
            None
        }
    };
    let objects = match map.read_member("Objects") {
        Ok(blob) => parse_placed_objects(&blob)
            .map(|v| v.to_vec())
            .unwrap_or_else(|e| {
                errors.push(e.to_string());
                Vec::new()
            }),
        Err(e) => {
            errors.push(e.to_string());
            Vec::new()
        }
    };
    let water = match map.read_member("t3Water") {
        Ok(blob) => parse_water(&blob).map(|v| v.to_vec()).unwrap_or_else(|e| {
            errors.push(e.to_string());
            Vec::new()
        }),
        Err(e) => {
            // A map without water is valid; record it only as diagnostic data.
            errors.push(e.to_string());
            Vec::new()
        }
    };

    let map_asset = terrain
        .as_ref()
        .and_then(|terrain| MapImporter::import(terrain, &objects, &water).ok());
    let mut owner_histogram = BTreeMap::new();
    let mut object_reports = Vec::with_capacity(objects.len());

    for (index, object) in objects.iter().enumerate() {
        *owner_histogram.entry(object.player).or_default() += 1;
        let actor = map_asset.as_ref().and_then(|asset| asset.actors.get(index));
        let resolved = actor.and_then(|actor| resolver.resolve(actor));
        let created_paths = actor
            .map(|actor| {
                resolver
                    .resolve_with_created(actor)
                    .into_iter()
                    .map(|item| item.virtual_model_path.to_string())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        object_reports.push(ObjectReport {
            id: object.id,
            kind: format!("{:?}", object.kind),
            object_type: object.object_type.to_string(),
            position: object.position,
            variation: object.variation,
            player: object.player,
            resolved_actor: resolved.as_ref().map(|r| r.actor_id.to_string()),
            resolved_model: resolved.as_ref().map(|r| r.model_id.to_string()),
            resolved_path: resolved.as_ref().map(|r| r.virtual_model_path.to_string()),
            created_paths,
        });
    }

    let water_reports = water
        .iter()
        .map(|region| WaterReport {
            water_id: region.water_id.to_string(),
            bounds: region.bounds,
            catalog_height: resolver.water_height(&region.water_id),
        })
        .collect();

    let coverage = resolver.class_coverage();

    Ok(StormMapReport {
        slug: slug.to_owned(),
        battleground,
        path: map_path.display().to_string(),
        catalog_records: resolver.raw_record_count(),
        catalog_classes: coverage.len(),
        dependencies: scopes,
        terrain_width: terrain.as_ref().map(|v| v.width),
        terrain_height: terrain.as_ref().map(|v| v.height),
        terrain_standard_height: terrain.as_ref().map(|v| v.standard_height),
        terrain_texture_ids: terrain
            .as_ref()
            .map(|v| v.texture_ids.iter().map(ToString::to_string).collect())
            .unwrap_or_default(),
        object_count: objects.len(),
        owner_histogram,
        objects: object_reports,
        water: water_reports,
        errors,
    })
}

fn inspect_m3(
    storage: &CascAssetStorage,
    path: &AssetPath,
    size: u64,
    section_versions: &mut BTreeMap<String, u64>,
    texture_references: &mut BTreeMap<String, u64>,
    raw_prefix_bytes: usize,
) -> Result<(M3Report, bool, bool), Box<dyn Error>> {
    let blob = storage.open(path)?;
    let document = match M3Document::parse(blob) {
        Ok(document) => document,
        Err(error) => {
            return Ok((
                M3Report {
                    path: path.to_string(),
                    bytes: size,
                    model_version: None,
                    vertex_flags: None,
                    sections: Vec::new(),
                    material_reference_count: None,
                    standard_material_count: None,
                    displacement_material_count: None,
                    composite_material_count: None,
                    terrain_material_count: None,
                    volume_material_count: None,
                    creep_material_count: None,
                    volume_noise_material_count: None,
                    reflection_material_count: None,
                    lens_flare_material_count: None,
                    buffer_material_count: None,
                    particle_count_raw: None,
                    ribbon_count_raw: None,
                    light_count_raw: None,
                    parse_error: Some(error.to_string()),
                    import_error: None,
                    mesh_count: 0,
                    material_count: 0,
                    animation_count: 0,
                    effect_count: 0,
                    materials: Vec::new(),
                    submeshes: Vec::new(),
                    animations: Vec::new(),
                    particles: Vec::new(),
                    ribbons: Vec::new(),
                    particle_tracks: Vec::new(),
                    raw_render_sections: Vec::new(),
                },
                false,
                false,
            ));
        }
    };

    let sections = document
        .sections()
        .iter()
        .map(|section| {
            *section_versions
                .entry(format!("{}:v{}", tag_string(section.tag), section.version))
                .or_default() += section.count.max(1) as u64;
            SectionReport {
                tag: tag_string(section.tag),
                version: section.version,
                count: section.count,
                stored_bytes: section.stored_bytes,
            }
        })
        .collect::<Vec<_>>();

    let model = document.model_view().ok();
    let raw_model_version = document
        .sections()
        .get(document.model().index.0 as usize)
        .map(|section| section.version);
    let raw_render_sections = document
        .sections()
        .iter()
        .enumerate()
        .filter_map(|(index, section)| {
            if !is_render_critical_tag(section.tag) || section.stored_bytes == 0 {
                return None;
            }
            let bytes = document
                .section(hots_formats::SectionIndex(index as u32))
                .ok()?;
            Some(RawRenderSection {
                tag: tag_string(section.tag),
                version: section.version,
                count: section.count,
                bytes: section.stored_bytes,
                hex: hex_prefix(bytes, raw_prefix_bytes),
            })
        })
        .collect::<Vec<_>>();
    let mut report = M3Report {
        path: path.to_string(),
        bytes: size,
        model_version: model.as_ref().map(|m| m.version).or(raw_model_version),
        vertex_flags: model.as_ref().map(|m| m.vertex_flags),
        sections,
        material_reference_count: model.as_ref().map(|m| m.material_references.entries),
        standard_material_count: model.as_ref().map(|m| m.standard_materials.entries),
        displacement_material_count: model.as_ref().map(|m| m.displacement_materials.entries),
        composite_material_count: model.as_ref().map(|m| m.composite_materials.entries),
        terrain_material_count: model.as_ref().map(|m| m.terrain_materials.entries),
        volume_material_count: model.as_ref().map(|m| m.volume_materials.entries),
        creep_material_count: model.as_ref().map(|m| m.creep_materials.entries),
        volume_noise_material_count: model
            .as_ref()
            .and_then(|m| m.volume_noise_materials.map(|r| r.entries)),
        reflection_material_count: model
            .as_ref()
            .and_then(|m| m.reflection_materials.map(|r| r.entries)),
        lens_flare_material_count: model
            .as_ref()
            .and_then(|m| m.lens_flare_materials.map(|r| r.entries)),
        buffer_material_count: model
            .as_ref()
            .and_then(|m| m.buffer_materials.map(|r| r.entries)),
        particle_count_raw: model.as_ref().map(|m| m.particles.entries),
        ribbon_count_raw: model.as_ref().map(|m| m.ribbons.entries),
        light_count_raw: model.as_ref().map(|m| m.lights.entries),
        parse_error: None,
        import_error: None,
        mesh_count: 0,
        material_count: 0,
        animation_count: 0,
        effect_count: 0,
        materials: Vec::new(),
        submeshes: Vec::new(),
        animations: Vec::new(),
        particles: Vec::new(),
        ribbons: Vec::new(),
        particle_tracks: Vec::new(),
        raw_render_sections,
    };

    match ModelImporter::import(&document) {
        Ok(imported) => {
            report.mesh_count = imported.asset.meshes.len();
            report.material_count = imported.asset.materials.len();
            report.animation_count = imported.asset.animations.len();
            report.effect_count = imported.asset.effects.len();
            for handle in imported.asset.meshes.iter() {
                if let Some(mesh) = imported.meshes.get(handle) {
                    report.submeshes.extend(submesh_reports(&mesh));
                }
            }
            for (slot, handle) in imported.asset.materials.iter().enumerate() {
                if let Some(material) = imported.materials.get(handle) {
                    for layer in material.layers.iter() {
                        *texture_references
                            .entry(layer.logical_path.to_string())
                            .or_default() += 1;
                    }
                    report.materials.push(material_report(slot, &material));
                }
            }
            for handle in imported.asset.effects.iter() {
                if let Some(effect) = imported.effects.get(handle) {
                    match effect.as_ref() {
                        EffectAsset::Particle(particle) => {
                            report.particles.push(particle_report(particle))
                        }
                        EffectAsset::Ribbon(ribbon) => report.ribbons.push(ribbon_report(ribbon)),
                        EffectAsset::Light(_) => {}
                    }
                }
            }
            for handle in imported.asset.animations.iter() {
                if let Some(clip) = imported.animations.get(handle) {
                    report.animations.push(AnimationClipReport {
                        name: clip.name.to_string(),
                        duration_seconds: clip.duration_seconds,
                        tracks: clip
                            .tracks
                            .iter()
                            .map(|track| AnimationTrackReport {
                                target: track.target.0,
                                property: animated_property(track.property).to_owned(),
                                times: track.times.to_vec(),
                                values: track.values.iter().map(|value| value.to_array()).collect(),
                            })
                            .collect(),
                    });
                    for track in clip.tracks.iter() {
                        if let Some((kind, source_index)) = particle_target(track.target.0) {
                            report.particle_tracks.push(ParticleTrackReport {
                                clip: clip.name.to_string(),
                                duration_seconds: clip.duration_seconds,
                                target: track.target.0,
                                target_kind: kind.to_owned(),
                                source_index,
                                property: animated_property(track.property).to_owned(),
                                times: track.times.to_vec(),
                                values: track.values.iter().map(|v| v.to_array()).collect(),
                            });
                        }
                    }
                }
            }
            Ok((report, true, true))
        }
        Err(error) => {
            report.import_error = Some(error.to_string());
            Ok((report, true, false))
        }
    }
}

fn submesh_reports(mesh: &hots_import::engine_assets::MeshAsset) -> Vec<SubmeshReport> {
    mesh.submeshes
        .iter()
        .map(|submesh| {
            let first = submesh.first_index as usize;
            let end = first
                .saturating_add(submesh.index_count as usize)
                .min(mesh.indices.len());
            let mut alpha_min = f32::INFINITY;
            let mut alpha_max = f32::NEG_INFINITY;
            let mut alpha_sum = 0.0_f32;
            let mut count = 0_usize;
            let mut bounds_min = [f32::INFINITY; 3];
            let mut bounds_max = [f32::NEG_INFINITY; 3];
            for index in &mesh.indices[first..end] {
                let Some(vertex) = mesh.vertices.get(*index as usize) else {
                    continue;
                };
                let alpha = vertex.color.w;
                alpha_min = alpha_min.min(alpha);
                alpha_max = alpha_max.max(alpha);
                alpha_sum += alpha;
                count += 1;
                for axis in 0..3 {
                    bounds_min[axis] = bounds_min[axis].min(vertex.position[axis]);
                    bounds_max[axis] = bounds_max[axis].max(vertex.position[axis]);
                }
            }
            if count == 0 {
                alpha_min = 1.0;
                alpha_max = 1.0;
                bounds_min = [0.0; 3];
                bounds_max = [0.0; 3];
            }
            SubmeshReport {
                material_slot: submesh.material_slot,
                source_region: submesh.source_region,
                index_count: submesh.index_count,
                vertex_alpha_min: alpha_min,
                vertex_alpha_max: alpha_max,
                vertex_alpha_average: alpha_sum / count.max(1) as f32,
                bounds_min,
                bounds_max,
            }
        })
        .collect()
}

fn material_report(slot: usize, material: &MaterialAsset) -> MaterialReport {
    MaterialReport {
        slot,
        source_family: material.source_family,
        blend_mode: material.blend_mode,
        layer_operation: material.layer_operation,
        emissive_operation: material.emissive_operation,
        emissive2_operation: material.emissive2_operation,
        render_flags: material.render_flags,
        additional_flags: material.additional_flags,
        depth_blend_falloff: material.depth_blend_falloff,
        cutout: material.cutout,
        two_sided: material.two_sided,
        use_vertex_color: material.use_vertex_color,
        use_vertex_alpha: material.use_vertex_alpha,
        specularity: material.specularity,
        specular_multiplier: material.specular_multiplier,
        emissive_multiplier: material.emissive_multiplier,
        graph_data_bytes: material.graph_data.len(),
        graph_prefix_hex: hex_prefix(&material.graph_data, 96),
        // MADD is the modern node/buffer material family. Its opaque graph
        // payload is the only source of texture roles and blend semantics, so
        // retain it in forensic reports until that graph is fully decoded.
        graph_hex: (material.source_family == 12)
            .then(|| hex_prefix(&material.graph_data, usize::MAX)),
        layers: material.layers.iter().map(layer_report).collect(),
    }
}

fn layer_report(layer: &TextureSlot) -> LayerReport {
    LayerReport {
        semantic: format!("{:?}", layer.semantic),
        logical_path: layer.logical_path.to_string(),
        uv_set: layer.uv_set,
        channel: layer.channel,
        alpha_factor: layer.alpha_factor,
        flags: layer.flags,
        color_multiply: layer.color_multiply,
        color_add: layer.color_add,
        constant_color: layer.constant_color.to_array(),
        uv_offset: layer.uv_offset.to_array(),
        uv_angle: layer.uv_angle,
        uv_tiling: layer.uv_tiling.to_array(),
        flipbook_rows: layer.flipbook_rows,
        flipbook_columns: layer.flipbook_columns,
        flipbook_frame: layer.flipbook_frame,
    }
}

fn particle_report(p: &ParticleEmitterAsset) -> ParticleReport {
    ParticleReport {
        source_index: p.source_index,
        material_slot: p.material.index,
        bone_index: p.bone_index,
        max_particles: p.max_particles,
        emission_rate: p.emission_rate,
        emission_count: p.emission_count,
        world_space: p.world_space,
        simulate_init: p.simulate_init,
        speed: p.speed,
        emission_angles: p.emission_angles,
        emission_spreads: p.emission_spreads,
        lifespan: p.lifespan,
        randomize_speed: p.randomize_speed,
        randomize_lifespan: p.randomize_lifespan,
        randomize_size: p.randomize_size,
        randomize_color: p.randomize_color,
        acceleration: p.acceleration.to_array(),
        drag: p.drag,
        area_type: p.area_type,
        emission_type: p.emission_type,
        area_size: p.area_size.to_array(),
        area_radius: p.area_radius,
        sizes: [p.sizes[0].to_array(), p.sizes[1].to_array()],
        colors: [
            p.colors[0].to_array(),
            p.colors[1].to_array(),
            p.colors[2].to_array(),
            p.colors[3].to_array(),
            p.colors[4].to_array(),
            p.colors[5].to_array(),
        ],
        color_middle: p.color_middle,
        alpha_middle: p.alpha_middle,
        size_middle: p.size_middle,
        atlas_columns: p.atlas_columns,
        atlas_rows: p.atlas_rows,
        atlas_frames: p.atlas_frames,
        phase1_length: p.phase1_length,
        particle_type: p.particle_type,
        length_width_ratio: p.length_width_ratio,
        flags: p.flags,
    }
}

fn ribbon_report(r: &RibbonEmitterAsset) -> RibbonReport {
    RibbonReport {
        material_slot: r.material.index,
        bone_index: r.bone_index,
        speed: r.speed,
        lifespan: r.lifespan,
        gravity: r.gravity,
        size: r.size.to_array(),
        colors: [
            r.colors[0].to_array(),
            r.colors[1].to_array(),
            r.colors[2].to_array(),
        ],
        ribbon_type: r.ribbon_type,
        divisions: r.divisions,
        sides: r.sides,
        length: r.length,
        flags: r.flags,
    }
}

fn particle_target(target: u32) -> Option<(&'static str, u32)> {
    if (PARTICLE_EMISSION_RATE_TARGET_BASE..PARTICLE_SPEED_MIN_TARGET_BASE).contains(&target) {
        Some(("emission_rate", target - PARTICLE_EMISSION_RATE_TARGET_BASE))
    } else if (PARTICLE_SPEED_MIN_TARGET_BASE..PARTICLE_SPEED_MAX_TARGET_BASE).contains(&target) {
        Some(("speed_min", target - PARTICLE_SPEED_MIN_TARGET_BASE))
    } else if target >= PARTICLE_SPEED_MAX_TARGET_BASE
        && target < PARTICLE_SPEED_MAX_TARGET_BASE + 0x0100_0000
    {
        Some(("speed_max", target - PARTICLE_SPEED_MAX_TARGET_BASE))
    } else {
        None
    }
}

fn animated_property(value: AnimatedProperty) -> &'static str {
    match value {
        AnimatedProperty::Translation => "translation",
        AnimatedProperty::Rotation => "rotation",
        AnimatedProperty::Scale => "scale",
        AnimatedProperty::Visibility => "visibility",
        AnimatedProperty::Scalar => "scalar",
    }
}

fn is_render_critical_tag(tag: [u8; 4]) -> bool {
    matches!(
        &tag,
        b"MATM"
            | b"MAT_"
            | b"LAYR"
            | b"DIS_"
            | b"CMP_"
            | b"CMS_"
            | b"TER_"
            | b"VOL_"
            | b"CREP"
            | b"VON_"
            | b"STBM"
            | b"REF_"
            | b"LFLR"
            | b"MADD"
            | b"PAR_"
            | b"RIB_"
            | b"LITE"
            | b"SEQS"
            | b"STS_"
            | b"STC_"
            | b"STG_"
            | b"SDEV"
            | b"SDU6"
            | b"SDFG"
            | b"SDS6"
            | b"SDR3"
            | b"SD2V"
            | b"SD3V"
            | b"SD4Q"
            | b"SDCC"
            | b"SDMB"
            | b"FLAG"
    )
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), Box<dyn Error>> {
    let writer = BufWriter::new(File::create(path)?);
    serde_json::to_writer_pretty(writer, value)?;
    Ok(())
}

fn hex16(bytes: &[u8; 16]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn render_kind(path: &str) -> &'static str {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    if lower.ends_with(".m3") {
        "m3-model"
    } else if lower.ends_with(".m3a") {
        "m3-animation"
    } else if lower.ends_with(".dds") {
        "dds-texture"
    } else if lower.ends_with(".xml") && lower.contains("/gamedata/") {
        "gamedata-xml"
    } else if lower.ends_with(".xml") {
        "xml"
    } else if lower.ends_with(".stormmap") {
        "stormmap"
    } else if lower.ends_with(".stormmod") {
        "stormmod"
    } else if lower.ends_with(".ogg") || lower.ends_with(".wav") {
        "audio"
    } else if lower.contains("shader") || lower.ends_with(".fx") || lower.ends_with(".fxh") {
        "shader-source-or-data"
    } else {
        "other"
    }
}

fn extension(path: &str) -> String {
    Path::new(path)
        .extension()
        .and_then(|v| v.to_str())
        .map(|v| format!(".{}", v.to_ascii_lowercase()))
        .unwrap_or_else(|| "<none>".to_owned())
}

fn tag_string(tag: [u8; 4]) -> String {
    String::from_utf8_lossy(&tag).into_owned()
}

fn hex_prefix(bytes: &[u8], max: usize) -> String {
    bytes.iter().take(max).map(|b| format!("{b:02x}")).collect()
}

fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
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
