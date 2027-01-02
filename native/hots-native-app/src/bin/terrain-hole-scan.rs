use glam::{Mat4, Vec2, Vec3};
use hots_formats::stormmap::{
    parse_catalog, parse_catalog_includes, parse_placed_objects, parse_water, TerrainCellFlags,
    TerrainCliffLevels, TerrainDocument,
};
use hots_formats::M3Document;
use hots_game_data::{
    discover_installation, map_mod_order, AssetPath, AssetStorage, CascAssetStorage, StormMapStorage,
    BASE_MODS,
};
use hots_import::{CatalogResolver, MapImporter, ModelImporter};
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SCANNER_VERSION: &str = "1.2.1-actor-variation+resolved-transform";

#[derive(Debug)]
struct Options {
    out: Option<PathBuf>,
    map_filter: Option<String>,
    include_actor_candidates: bool,
    max_actor_models_per_map: usize,
}

#[derive(Default)]
struct ScopedCatalogStats {
    discovered: usize,
    loaded: usize,
    failed: usize,
    manifests: usize,
    direct_catalogs: usize,
}

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
struct Q3(i64, i64, i64);

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
struct Q2(i64, i64);

#[derive(Debug, Clone)]
struct Loop2 {
    points: Vec<Vec2>,
    signed_area: f32,
}

#[derive(Serialize)]
struct CorpusSummary {
    scanner_version: String,
    generated_unix: u64,
    install_root: String,
    build_version: String,
    discovered_stormmaps: usize,
    scanned_maps: usize,
    failed_maps: usize,
    lfct_components: usize,
    terrain_object_placements: usize,
    terrain_object_resolved: usize,
    terrain_object_loops: usize,
    actor_candidate_placements: usize,
    outside_playable_candidates: usize,
    output_dir: String,
}

#[derive(Serialize)]
struct MapSummary {
    map_id: String,
    file_name: String,
    source_path: String,
    battleground: String,
    terrain_dims: [u32; 2],
    quad_dims: [u32; 2],
    terrain_offset: [f32; 3],
    terrain_scale: [f32; 3],
    world_bounds_xy: [f32; 4],
    standard_height: f32,
    tile_set: String,
    dependencies: Vec<String>,
    catalog_records: usize,
    lfct_present: bool,
    lfct_hole_cells: usize,
    lfct_components: usize,
    cliff_level_present: bool,
    cliff_level_range: Option<[u16; 2]>,
    cliff_cells: usize,
    terrain_object_placements: usize,
    terrain_object_resolved: usize,
    terrain_object_unresolved: usize,
    actor_placements: usize,
    actor_candidate_placements: usize,
    outside_component_count: usize,
    outside_playable_candidates: usize,
    warnings: Vec<String>,
}

#[derive(Serialize)]
struct CellComponentReport {
    classification: String,
    component_id: usize,
    cell_count: usize,
    grid_bounds: [u32; 4],
    world_bounds_xy: [f32; 4],
    touches_map_border: bool,
    polygon_loops: Vec<Vec<[f32; 2]>>,
}

#[derive(Serialize)]
struct CliffCellReport {
    classification: String,
    index: u32,
    grid_xy: [u32; 2],
    flags: u32,
    cliff_set: u32,
    variant: u32,
    cliff_set_name: Option<String>,
}

#[derive(Serialize)]
struct BoundaryLoopReport {
    loop_id: usize,
    role: String,
    signed_area: f32,
    abs_area: f32,
    vertex_count: usize,
    bounds_xy: [f32; 4],
    points_xy: Vec<[f32; 2]>,
}

#[derive(Serialize)]
struct TerrainObjectReport {
    classification: String,
    placement_index: usize,
    name: String,
    position_xyz: [f32; 3],
    rotation_quarters: u32,
    model_path: Option<String>,
    definition_source: String,
    cells_across: Option<u32>,
    cells_down: Option<u32>,
    model_resolved: bool,
    import_ok: bool,
    terrain_material_triangles: usize,
    composite_material_triangles: usize,
    boundary_edges: usize,
    boundary_loops: Vec<BoundaryLoopReport>,
    error: Option<String>,
}

#[derive(Serialize)]
struct ActorCandidateReport {
    classification: String,
    source_id: u64,
    actor_id: String,
    /// Model path authored by the CModel/catalog before the StormMap variation
    /// selector is applied.
    catalog_model_path: String,
    /// Final M3 selected with the same numeric-family rules as the renderer.
    model_path: String,
    model_variation: u32,
    owner: u32,
    world_origin: [f32; 3],
    /// Literal open boundaries of the imported mesh projection. Useful for
    /// diagnostics, but a closed solid frame can legitimately have none.
    near_terrain_boundary_loops: Vec<BoundaryLoopReport>,
    /// Exact intersections of the authored M3 with its local terrain plane
    /// (M3 Z=0). These are substantially stronger evidence for a frame opening
    /// than arbitrary nested top-down mesh boundaries.
    terrain_plane_loops: Vec<BoundaryLoopReport>,
    all_boundary_loop_count: usize,
    terrain_plane_loop_count: usize,
    reason: String,
}

#[derive(Serialize)]
struct OutsideComponentReport {
    classification: String,
    component_id: usize,
    cell_count: usize,
    actor_count: usize,
    touches_map_border: bool,
    candidate_outside_playable: bool,
    grid_bounds: [u32; 4],
    world_bounds_xy: [f32; 4],
    polygon_loops: Vec<Vec<[f32; 2]>>,
}

#[derive(Serialize)]
struct UnresolvedReport {
    classification: String,
    category: String,
    id: String,
    detail: String,
}

#[derive(Default)]
struct ScanTotals {
    maps: usize,
    failures: usize,
    lfct_components: usize,
    terrain_object_placements: usize,
    terrain_object_resolved: usize,
    terrain_object_loops: usize,
    actor_candidates: usize,
    outside_candidates: usize,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("[terrain-hole-scan] ERROR: {error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let options = parse_options()?;
    let install = discover_installation()?;
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let native_root = manifest_dir.join("../..");
    let cache_root = native_root.join(".codex-local/cache/casc-index");
    let mut casc = CascAssetStorage::open(install.root(), &install.build().build_key, &cache_root)?;

    let generated_unix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let out_dir = options.out.clone().unwrap_or_else(|| {
        native_root.join("terrain-hole-corpus").join(format!(
            "{}-{}",
            sanitize(&install.build().version),
            generated_unix
        ))
    });
    fs::create_dir_all(&out_dir)?;

    let mut stormmaps = discover_stormmaps(install.root(), manifest_dir)?;
    if let Some(filter) = options.map_filter.as_ref() {
        let wanted = normalize_name(filter);
        stormmaps.retain(|path| {
            path.file_stem()
                .and_then(|value| value.to_str())
                .map(normalize_name)
                .is_some_and(|value| value.contains(&wanted))
        });
    }
    if stormmaps.is_empty() {
        return Err("no .stormmap files found; set HOTS_STORMMAP_DIR to the directory containing retail maps".into());
    }

    // Some retail maps omit a data StormMod from DocumentInfo even though the
    // TerrainObject records are supplied by a shared tileset/data package. The
    // renderer already has map-family/tileset recovery for those cases. For a
    // forensic scanner, build a read-only exact-id fallback from installed
    // ModelData/TerrainData XMLs so authored CCliffDoodad placements never
    // become "unknown" merely because dependency metadata is incomplete.
    let (global_terrain_resolver, global_catalog_files) =
        build_global_terrain_object_resolver(&casc);

    println!("[terrain-hole-scan] scanner={SCANNER_VERSION}");
    println!("[terrain-hole-scan] install={}", install.root().display());
    println!("[terrain-hole-scan] build={}", install.build().version);
    println!("[terrain-hole-scan] maps={}", stormmaps.len());
    println!("[terrain-hole-scan] global_terrain_catalog_files={global_catalog_files}");
    println!("[terrain-hole-scan] out={}", out_dir.display());

    let maps_root = out_dir.join("maps");
    fs::create_dir_all(&maps_root)?;
    let mut totals = ScanTotals::default();
    let mut corpus_csv = BufWriter::new(File::create(out_dir.join("map-summary.csv"))?);
    writeln!(corpus_csv, "map_id,file_name,terrain_w,terrain_h,lfct_holes,lfct_components,cliff_cells,terrain_objects,terrain_objects_resolved,actor_candidates,outside_candidates")?;

    let mut used_map_ids = HashMap::<String, usize>::new();
    for (index, map_path) in stormmaps.iter().enumerate() {
        let base_map_id = map_path
            .file_stem()
            .and_then(|value| value.to_str())
            .map(sanitize)
            .unwrap_or_else(|| format!("map-{index}"));
        let occurrence = used_map_ids.entry(base_map_id.clone()).or_default();
        *occurrence += 1;
        let map_id = if *occurrence == 1 {
            base_map_id.clone()
        } else {
            format!("{base_map_id}-{}", *occurrence)
        };
        println!(
            "[terrain-hole-scan] {}/{} {}",
            index + 1,
            stormmaps.len(),
            map_path.display()
        );
        let map_out = maps_root.join(&map_id);
        fs::create_dir_all(&map_out)?;
        match scan_map(
            &mut casc,
            &global_terrain_resolver,
            map_path,
            &map_id,
            &base_map_id,
            &map_out,
            &options,
        ) {
            Ok((summary, map_totals)) => {
                totals.maps += 1;
                totals.lfct_components += map_totals.lfct_components;
                totals.terrain_object_placements += map_totals.terrain_object_placements;
                totals.terrain_object_resolved += map_totals.terrain_object_resolved;
                totals.terrain_object_loops += map_totals.terrain_object_loops;
                totals.actor_candidates += map_totals.actor_candidates;
                totals.outside_candidates += map_totals.outside_candidates;
                write_json(&map_out.join("summary.json"), &summary)?;
                writeln!(
                    corpus_csv,
                    "\"{}\",\"{}\",{},{},{},{},{},{},{},{},{}",
                    csv_escape(&summary.map_id),
                    csv_escape(&summary.file_name),
                    summary.terrain_dims[0],
                    summary.terrain_dims[1],
                    summary.lfct_hole_cells,
                    summary.lfct_components,
                    summary.cliff_cells,
                    summary.terrain_object_placements,
                    summary.terrain_object_resolved,
                    summary.actor_candidate_placements,
                    summary.outside_playable_candidates,
                )?;
            }
            Err(error) => {
                totals.failures += 1;
                write_json(
                    &map_out.join("error.json"),
                    &serde_json::json!({"map": map_path.display().to_string(), "error": error.to_string()}),
                )?;
            }
        }
    }
    corpus_csv.flush()?;

    let summary = CorpusSummary {
        scanner_version: SCANNER_VERSION.to_owned(),
        generated_unix,
        install_root: install.root().display().to_string(),
        build_version: install.build().version.clone(),
        discovered_stormmaps: stormmaps.len(),
        scanned_maps: totals.maps,
        failed_maps: totals.failures,
        lfct_components: totals.lfct_components,
        terrain_object_placements: totals.terrain_object_placements,
        terrain_object_resolved: totals.terrain_object_resolved,
        terrain_object_loops: totals.terrain_object_loops,
        actor_candidate_placements: totals.actor_candidates,
        outside_playable_candidates: totals.outside_candidates,
        output_dir: out_dir.display().to_string(),
    };
    write_json(&out_dir.join("corpus-summary.json"), &summary)?;
    write_readme(&out_dir)?;
    println!("[terrain-hole-scan] DONE {}", out_dir.display());
    Ok(())
}

#[derive(Default)]
struct MapTotals {
    lfct_components: usize,
    terrain_object_placements: usize,
    terrain_object_resolved: usize,
    terrain_object_loops: usize,
    actor_candidates: usize,
    outside_candidates: usize,
}

fn scan_map(
    casc: &mut CascAssetStorage,
    global_terrain_resolver: &CatalogResolver,
    map_path: &Path,
    map_id: &str,
    catalog_key: &str,
    out_dir: &Path,
    options: &Options,
) -> Result<(MapSummary, MapTotals), Box<dyn Error>> {
    let map = StormMapStorage::open(map_path)?;
    let terrain_xml = read_first(&map, &["t3Terrain.xml", "Base.StormData/t3Terrain.xml"])
        .ok_or("t3Terrain.xml missing")?;
    let height_map = read_first(&map, &["t3HeightMap", "Base.StormData/t3HeightMap"])
        .ok_or("t3HeightMap missing")?;
    let terrain = TerrainDocument::parse(&terrain_xml, &height_map)?;

    let cell_flags = read_first(&map, &["t3CellFlags", "Base.StormData/t3CellFlags"])
        .and_then(|blob| TerrainCellFlags::parse(&blob).ok());
    let cliff_levels = read_first(
        &map,
        &["t3SyncCliffLevel", "Base.StormData/t3SyncCliffLevel"],
    )
    .and_then(|blob| TerrainCliffLevels::parse(&blob).ok());
    let objects = read_first(&map, &["Objects", "Base.StormData/Objects"])
        .and_then(|blob| parse_placed_objects(&blob).ok().map(|value| value.to_vec()))
        .unwrap_or_default();
    let water = read_first(&map, &["t3Water", "Base.StormData/t3Water"])
        .and_then(|blob| parse_water(&blob).ok().map(|value| value.to_vec()))
        .unwrap_or_default();

    let battleground = normalize_name(catalog_key);
    let (resolver, dependencies, _catalog_stats) =
        build_scoped_map_resolver(casc, &map)?;

    // Model paths stored in GameData are *virtual* Assets/... paths. Retail
    // resolves them through the active StormMod dependency mounts, not as
    // literal CASC logical paths. The first scanner used AssetCatalog's broad
    // suffix lookup only for the existence check and then called casc.open()
    // with the virtual path, so every TerrainObject M3 failed to import even
    // though the renderer could load the same model. Install the exact map
    // dependency mounts before any TerrainObject/actor M3 inspection.
    let asset_mounts = asset_mounts_from_catalog_scopes(&dependencies);
    casc.set_virtual_mounts(asset_mounts.iter().map(String::as_str));
    println!(
        "[terrain-hole-scan] map={} asset_mounts={} [{}]",
        map_id,
        casc.virtual_mounts().len(),
        casc.virtual_mounts().join(",")
    );

    let map_asset = MapImporter::import_with_terrain_metadata(
        &terrain,
        cell_flags.as_ref(),
        cliff_levels.as_ref(),
        &objects,
        &water,
    )?;

    let quad_w = terrain.width.saturating_sub(1) as usize;
    let quad_h = terrain.height.saturating_sub(1) as usize;
    let world_bounds_xy = [
        terrain.offset[0],
        terrain.offset[1],
        terrain.offset[0] + quad_w as f32 * terrain.scale[0],
        terrain.offset[1] + quad_h as f32 * terrain.scale[1],
    ];
    let mut warnings = Vec::<String>::new();
    let mut totals = MapTotals::default();
    let mut unresolved = Vec::<UnresolvedReport>::new();

    // 1) Authoritative LFCT holes.
    let mut lfct_components = Vec::<CellComponentReport>::new();
    if let Some(flags) = cell_flags.as_ref() {
        let mut mask = vec![false; quad_w.saturating_mul(quad_h)];
        for y in 0..quad_h.min(flags.height as usize) {
            for x in 0..quad_w.min(flags.width as usize) {
                if flags.is_hidden(x, y) {
                    mask[y * quad_w + x] = true;
                }
            }
        }
        lfct_components = mask_components(&mask, quad_w, quad_h, &terrain, "lfct_authoritative");
    }
    totals.lfct_components = lfct_components.len();
    write_jsonl(&out_dir.join("lfct-components.jsonl"), &lfct_components)?;
    if let Some(flags) = cell_flags.as_ref() {
        let mut writer = BufWriter::new(File::create(out_dir.join("lfct-hole-cells.csv"))?);
        writeln!(writer, "x,y,raw_flags,world_x,world_y")?;
        for y in 0..quad_h.min(flags.height as usize) {
            for x in 0..quad_w.min(flags.width as usize) {
                if !flags.is_hidden(x, y) {
                    continue;
                }
                let raw = flags.cell(x, y).unwrap_or(0);
                writeln!(
                    writer,
                    "{},{},{},{:.6},{:.6}",
                    x,
                    y,
                    raw,
                    terrain.offset[0] + (x as f32 + 0.5) * terrain.scale[0],
                    terrain.offset[1] + (y as f32 + 0.5) * terrain.scale[1],
                )?;
            }
        }
        writer.flush()?;
    }

    // 2) Authored cliff cells.
    let cliff_set_names = terrain
        .cliff_sets
        .iter()
        .map(|entry| (entry.index, entry.name.to_string()))
        .collect::<HashMap<_, _>>();
    let cliff_cells = terrain
        .cliff_cells
        .iter()
        .map(|cell| {
            let x = if quad_w == 0 {
                0
            } else {
                cell.index as usize % quad_w
            } as u32;
            let y = if quad_w == 0 {
                0
            } else {
                cell.index as usize / quad_w
            } as u32;
            CliffCellReport {
                classification: "cliff_authored".to_owned(),
                index: cell.index,
                grid_xy: [x, y],
                flags: cell.flags,
                cliff_set: cell.cliff_set,
                variant: cell.variant,
                cliff_set_name: cliff_set_names.get(&cell.cliff_set).cloned(),
            }
        })
        .collect::<Vec<_>>();
    write_jsonl(&out_dir.join("cliff-cells.jsonl"), &cliff_cells)?;

    // 3) Authoritative TerrainObject placements + exact M3 topology.
    let mut terrain_object_reports = Vec::<TerrainObjectReport>::new();
    let mut model_cache = HashMap::<String, Result<ModelTopology, String>>::new();
    for (placement_index, placement) in terrain.terrain_objects.iter().enumerate() {
        totals.terrain_object_placements += 1;
        let mut report = TerrainObjectReport {
            classification: "authoritative_terrainobject".to_owned(),
            placement_index,
            name: placement.name.to_string(),
            position_xyz: placement.position,
            rotation_quarters: placement.rotation,
            model_path: None,
            definition_source: "unresolved".to_owned(),
            cells_across: None,
            cells_down: None,
            model_resolved: false,
            import_ok: false,
            terrain_material_triangles: 0,
            composite_material_triangles: 0,
            boundary_edges: 0,
            boundary_loops: Vec::new(),
            error: None,
        };
        let scoped_definition = resolver.terrain_object_definition(&placement.name);
        let global_definition = scoped_definition
            .is_none()
            .then(|| global_terrain_resolver.terrain_object_definition(&placement.name))
            .flatten();
        let definition_source = if scoped_definition.is_some() {
            "scoped"
        } else if global_definition.is_some() {
            "global_exact_id_fallback"
        } else {
            "unresolved"
        };
        let Some(definition) = scoped_definition.or(global_definition) else {
            report.error = Some(
                "TerrainObject catalog record unresolved after global exact-id fallback".to_owned(),
            );
            unresolved.push(UnresolvedReport {
                classification: "unresolved".to_owned(),
                category: "terrain_object_catalog".to_owned(),
                id: placement.name.to_string(),
                detail: format!("placement_index={placement_index}; scoped+global lookup failed"),
            });
            terrain_object_reports.push(report);
            continue;
        };
        report.definition_source = definition_source.to_owned();
        report.cells_across = Some(definition.cells_across);
        report.cells_down = Some(definition.cells_down);
        let model_path = definition.model.replace('\\', "/");
        report.model_path = Some(model_path.clone());
        report.model_resolved = casc.resolve_virtual(&model_path).is_some()
            || casc.catalog().resolve_virtual(&model_path).is_some();
        if !report.model_resolved {
            report.error = Some("TerrainObject M3 unresolved in CASC".to_owned());
            unresolved.push(UnresolvedReport {
                classification: "unresolved".to_owned(),
                category: "terrain_object_m3".to_owned(),
                id: placement.name.to_string(),
                detail: model_path,
            });
            terrain_object_reports.push(report);
            continue;
        }
        let topology = model_cache
            .entry(model_path.clone())
            .or_insert_with(|| inspect_model_topology(casc, &model_path, true));
        match topology {
            Ok(topology) => {
                totals.terrain_object_resolved += 1;
                report.import_ok = true;
                report.terrain_material_triangles = topology.terrain_triangles;
                report.composite_material_triangles = topology.composite_triangles;
                report.boundary_edges = topology.boundary_edges;
                let transformed =
                    transform_terrain_object_loops(&topology.loops, placement, &terrain);
                totals.terrain_object_loops += transformed.len();
                report.boundary_loops = loop_reports(&transformed);
            }
            Err(error) => {
                report.error = Some(error.clone());
                unresolved.push(UnresolvedReport {
                    classification: "unresolved".to_owned(),
                    category: "terrain_object_import".to_owned(),
                    id: placement.name.to_string(),
                    detail: error.clone(),
                });
            }
        }
        terrain_object_reports.push(report);
    }
    write_jsonl(
        &out_dir.join("terrain-objects.jsonl"),
        &terrain_object_reports,
    )?;

    // 4) Ordinary actor M3s are diagnostic only. Never promote nested loops to
    // authoritative terrain holes here. The corpus exists so we can later
    // compare them with authored TerrainObject/LFCT/cliff evidence.
    let mut actor_reports = Vec::<ActorCandidateReport>::new();
    if options.include_actor_candidates {
        let mut actor_model_cache = HashMap::<String, Result<ModelTopology, String>>::new();
        let mut inspected_unique = HashSet::<String>::new();
        let mut failed_actor_models = HashSet::<String>::new();
        for actor in map_asset.actors.iter() {
            let Some(resolved) = resolver.resolve(actor) else {
                continue;
            };
            let catalog_model_path = resolved.virtual_model_path.replace('\\', "/");
            let variation = resolved.instance.variation;
            let Some(model_path) = select_actor_variation(casc, &catalog_model_path, variation)
            else {
                let failure_key =
                    format!("{}#{}", catalog_model_path.to_ascii_lowercase(), variation);
                if failed_actor_models.insert(failure_key) {
                    unresolved.push(UnresolvedReport {
                        classification: "unresolved".to_owned(),
                        category: "actor_m3_resolve".to_owned(),
                        id: resolved.actor_id.to_string(),
                        detail: format!(
                            "catalog_model={catalog_model_path}; variation={variation}; no exact/base/compact numeric-family M3 found"
                        ),
                    });
                }
                continue;
            };
            if options.max_actor_models_per_map != 0
                && !inspected_unique.contains(&model_path)
                && inspected_unique.len() >= options.max_actor_models_per_map
            {
                continue;
            }
            inspected_unique.insert(model_path.clone());
            let topology_result = actor_model_cache
                .entry(model_path.clone())
                .or_insert_with(|| inspect_model_topology(casc, &model_path, false));
            let topology = match topology_result {
                Ok(topology) => topology,
                Err(error) => {
                    if failed_actor_models.insert(model_path.clone()) {
                        unresolved.push(UnresolvedReport {
                            classification: "unresolved".to_owned(),
                            category: "actor_m3_import".to_owned(),
                            id: resolved.actor_id.to_string(),
                            detail: format!(
                                "catalog_model={catalog_model_path}; variation={variation}; selected={model_path}: {error}"
                            ),
                        });
                    }
                    continue;
                }
            };

            let near = topology
                .loops
                .iter()
                .filter(|loop2| loop2.points.len() >= 3 && loop2.signed_area.abs() >= 0.5)
                .cloned()
                .collect::<Vec<_>>();
            let mut filtered = transform_actor_loops(&near, resolved.instance.transform)
                .into_iter()
                .filter(|loop2| (0.5..=400.0).contains(&loop2.signed_area.abs()))
                .collect::<Vec<_>>();
            filtered.sort_by(|a, b| b.signed_area.abs().total_cmp(&a.signed_area.abs()));
            filtered.truncate(64);

            // Stronger diagnostic: intersect the actual model geometry with
            // the authored local terrain plane (M3 Z=0). A closed metal frame
            // may have zero literal mesh boundary edges while still producing
            // two clean plane loops (outer rail + inner opening). This is the
            // evidence the 1.1.x corpus was missing for several Braxis shafts.
            let plane_local = topology
                .terrain_plane_loops
                .iter()
                .filter(|loop2| loop2.points.len() >= 3 && loop2.signed_area.abs() >= 0.5)
                .cloned()
                .collect::<Vec<_>>();
            let mut plane_world = transform_actor_loops(&plane_local, resolved.instance.transform)
                .into_iter()
                .filter(|loop2| (0.5..=400.0).contains(&loop2.signed_area.abs()))
                .collect::<Vec<_>>();
            plane_world.sort_by(|a, b| b.signed_area.abs().total_cmp(&a.signed_area.abs()));
            plane_world.truncate(64);

            if filtered.is_empty() && plane_world.is_empty() {
                continue;
            }
            totals.actor_candidates += 1;
            let origin = resolved.instance.transform.w_axis.truncate();
            actor_reports.push(ActorCandidateReport {
                classification: "actor_candidate_only".to_owned(),
                source_id: actor.source_id,
                actor_id: actor.actor_id.to_string(),
                catalog_model_path,
                model_path,
                model_variation: variation,
                owner: actor.owner,
                world_origin: [origin.x, origin.y, origin.z],
                near_terrain_boundary_loops: loop_reports(&filtered),
                terrain_plane_loops: loop_reports(&plane_world),
                all_boundary_loop_count: topology.loops.len(),
                terrain_plane_loop_count: topology.terrain_plane_loops.len(),
                reason: "ordinary actor M3 geometry is diagnostic only; terrain_plane_loops are stronger authored frame evidence but still require map/LFCT/cliff/TerrainObject/GameData correlation before cutting".to_owned(),
            });
        }
    }
    write_jsonl(&out_dir.join("actor-candidates.jsonl"), &actor_reports)?;

    // 5) Candidate terrain beyond playable field: component analysis of base
    // terrain after authoritative LFCT + authored cliff-cell barriers. We mark
    // this as candidate_only because retail playable bounds are not encoded by
    // the same primitive on every battleground.
    let outside_reports =
        outside_components(&terrain, cell_flags.as_ref(), map_asset.actors.as_ref());
    totals.outside_candidates = outside_reports
        .iter()
        .filter(|entry| entry.candidate_outside_playable)
        .count();
    write_jsonl(
        &out_dir.join("outside-playable-candidates.jsonl"),
        &outside_reports,
    )?;

    write_jsonl(&out_dir.join("unresolved.jsonl"), &unresolved)?;

    if terrain.terrain_objects.is_empty() && actor_reports.len() > 20 {
        warnings.push("many actor_candidate_only loops but no authored TerrainObject placements; do not use actor loops as cuts without additional evidence".to_owned());
    }

    let summary = MapSummary {
        map_id: map_id.to_owned(),
        file_name: map_path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_owned(),
        source_path: map_path.display().to_string(),
        battleground,
        terrain_dims: [terrain.width, terrain.height],
        quad_dims: [quad_w as u32, quad_h as u32],
        terrain_offset: terrain.offset,
        terrain_scale: terrain.scale,
        world_bounds_xy,
        standard_height: terrain.standard_height,
        tile_set: terrain.tile_set.to_string(),
        dependencies,
        catalog_records: resolver.raw_record_count(),
        lfct_present: cell_flags.is_some(),
        lfct_hole_cells: cell_flags
            .as_ref()
            .map_or(0, TerrainCellFlags::hidden_count),
        lfct_components: lfct_components.len(),
        cliff_level_present: cliff_levels.is_some(),
        cliff_level_range: cliff_levels.as_ref().map(TerrainCliffLevels::decoded_range),
        cliff_cells: terrain.cliff_cells.len(),
        terrain_object_placements: terrain.terrain_objects.len(),
        terrain_object_resolved: totals.terrain_object_resolved,
        terrain_object_unresolved: terrain
            .terrain_objects
            .len()
            .saturating_sub(totals.terrain_object_resolved),
        actor_placements: map_asset.actors.len(),
        actor_candidate_placements: actor_reports.len(),
        outside_component_count: outside_reports.len(),
        outside_playable_candidates: totals.outside_candidates,
        warnings,
    };

    Ok((summary, totals))
}

/// Select the placed StormMap variation exactly like the renderer does. HotS
/// CModel records frequently point at a family stem/default while the placed
/// doodad stores the concrete variation separately. Scanning only the catalog
/// path made Braxis `SCBraxis_Shafts_01..07` disappear from the corpus because
/// the unsuffixed family file is not the rendered M3.
fn select_actor_variation(
    storage: &CascAssetStorage,
    base: &str,
    variation: u32,
) -> Option<String> {
    let base = base.replace('\\', "/");
    let (stem, extension) = base.rsplit_once('.').unwrap_or((&base, "m3"));
    let numeric_family = stem.rsplit_once('_').filter(|(_, suffix)| {
        suffix.len() == 2 && suffix.chars().all(|value| value.is_ascii_digit())
    });

    // Variation 0 preserves an explicitly authored numeric default such as
    // `_01.m3` instead of silently rewriting it to `_00.m3`.
    if variation == 0 && storage.resolve_virtual(&base).is_some() {
        return Some(base);
    }

    let family_stem = numeric_family.map(|(family, _)| family).unwrap_or(stem);
    let requested = format!("{family_stem}_{variation:02}.{extension}");
    if storage.resolve_virtual(&requested).is_some() {
        return Some(requested);
    }

    // Mirror the renderer's verified compact-family recovery. Several HotS
    // maps request a rolling selector larger than the physically stored family
    // (for example two authored siblings with map variations 0..3).
    let mut siblings = Vec::<(u32, String)>::new();
    for index in 0u32..=99 {
        let candidate = format!("{family_stem}_{index:02}.{extension}");
        if storage.resolve_virtual(&candidate).is_some() {
            siblings.push((index, candidate));
        }
    }
    let compact_from_zero = siblings
        .iter()
        .enumerate()
        .all(|(position, (index, _))| *index == position as u32);
    if storage.resolve_virtual(&base).is_none() && siblings.len() >= 2 && compact_from_zero {
        return Some(siblings[variation as usize % siblings.len()].1.clone());
    }
    if siblings.len() == 1 {
        return Some(siblings.remove(0).1);
    }

    storage.resolve_virtual(&base).map(|_| base)
}

#[derive(Clone)]
struct ModelTopology {
    loops: Vec<Loop2>,
    terrain_plane_loops: Vec<Loop2>,
    boundary_edges: usize,
    terrain_triangles: usize,
    composite_triangles: usize,
}

fn inspect_model_topology(
    casc: &CascAssetStorage,
    model_path: &str,
    terrain_only: bool,
) -> Result<ModelTopology, String> {
    let blob = match casc.open_virtual(model_path) {
        Ok(blob) => blob,
        Err(virtual_error) => {
            let Some(entry) = casc.catalog().resolve_virtual(model_path) else {
                return Err(format!("virtual asset {model_path}: {virtual_error}"));
            };
            casc.open(&entry.path).map_err(|physical_error| {
                format!(
                    "virtual asset {model_path}: {virtual_error}; global catalog path {}: {physical_error}",
                    entry.path.as_str()
                )
            })?
        }
    };
    let document = M3Document::parse(blob).map_err(|error| error.to_string())?;
    let imported = ModelImporter::import(&document).map_err(|error| error.to_string())?;
    let mut triangles = Vec::<[Vec3; 3]>::new();
    let mut terrain_triangles = 0usize;
    let mut composite_triangles = 0usize;

    for mesh_handle in imported.asset.meshes.iter() {
        let Some(mesh) = imported.meshes.get(mesh_handle) else {
            continue;
        };
        for submesh in mesh.submeshes.iter() {
            if submesh.is_projection {
                continue;
            }
            let Some(material) = imported
                .asset
                .materials
                .get(submesh.material_slot as usize)
                .and_then(|handle| imported.materials.get(handle))
            else {
                continue;
            };
            let family = material.source_family;
            if terrain_only && !matches!(family, 3 | 4) {
                continue;
            }
            let first = submesh.first_index as usize;
            let end = first
                .saturating_add(submesh.index_count as usize)
                .min(mesh.indices.len());
            for tri in mesh.indices[first..end].chunks_exact(3) {
                let Some(a) = mesh.vertices.get(tri[0] as usize) else {
                    continue;
                };
                let Some(b) = mesh.vertices.get(tri[1] as usize) else {
                    continue;
                };
                let Some(c) = mesh.vertices.get(tri[2] as usize) else {
                    continue;
                };
                if family == 4 {
                    terrain_triangles += 1;
                } else if family == 3 {
                    composite_triangles += 1;
                }
                triangles.push([a.position, b.position, c.position]);
            }
        }
    }
    let (loops, boundary_edges) = boundary_loops_from_triangles(&triangles);
    let terrain_plane_loops = terrain_plane_intersection_loops(&triangles);
    Ok(ModelTopology {
        loops,
        terrain_plane_loops,
        boundary_edges,
        terrain_triangles,
        composite_triangles,
    })
}

fn q2(value: Vec2) -> Q2 {
    const Q: f32 = 4096.0;
    Q2((value.x * Q).round() as i64, (value.y * Q).round() as i64)
}

/// Intersect imported M3 triangles with the model-local authored terrain plane
/// (M3 Z=0). The resulting closed contours are exported as diagnostic evidence
/// for ordinary doodads. This avoids the 1.1.x failure mode where a watertight
/// solid frame had no literal open mesh boundary and therefore vanished from
/// actor-candidates even though retail visibly uses its inner rail as a hole.
fn terrain_plane_intersection_loops(triangles: &[[Vec3; 3]]) -> Vec<Loop2> {
    const EPS_Z: f32 = 1.0e-4;
    const EPS_LEN2: f32 = 1.0e-8;

    let mut segments = Vec::<(Vec2, Vec2)>::new();
    let mut coplanar = Vec::<[Vec3; 3]>::new();
    for tri in triangles {
        let distances = [tri[0].z, tri[1].z, tri[2].z];
        if distances.iter().all(|d| d.abs() <= EPS_Z) {
            coplanar.push(*tri);
            continue;
        }
        let mut points = Vec::<Vec2>::new();
        for i in 0..3 {
            let a = tri[i];
            let b = tri[(i + 1) % 3];
            let da = a.z;
            let db = b.z;
            if da.abs() <= EPS_Z {
                points.push(Vec2::new(a.x, a.y));
            }
            if (da < -EPS_Z && db > EPS_Z) || (da > EPS_Z && db < -EPS_Z) {
                let t = da / (da - db);
                let p = a + (b - a) * t;
                points.push(Vec2::new(p.x, p.y));
            }
        }
        points.retain(|p| p.is_finite());
        points.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
        points.dedup_by(|a, b| a.distance_squared(*b) <= EPS_LEN2);
        if points.len() == 2 && points[0].distance_squared(points[1]) > EPS_LEN2 {
            segments.push((points[0], points[1]));
        }
    }

    // Horizontal triangles authored exactly on Z=0 need their own boundary
    // extraction; a pure edge-crossing test would otherwise produce 3 points
    // and drop them.
    let (mut loops, _) = boundary_loops_from_triangles(&coplanar);
    if segments.is_empty() {
        loops.sort_by(|a, b| b.signed_area.abs().total_cmp(&a.signed_area.abs()));
        return loops;
    }

    let mut point_ids = HashMap::<Q2, usize>::new();
    let mut points = Vec::<Vec2>::new();
    let mut edges = HashMap::<(usize, usize), usize>::new();
    for (a, b) in segments {
        let mut ids = [0usize; 2];
        for (slot, point) in [a, b].into_iter().enumerate() {
            let key = q2(point);
            ids[slot] = *point_ids.entry(key).or_insert_with(|| {
                let id = points.len();
                points.push(point);
                id
            });
        }
        if ids[0] == ids[1] {
            continue;
        }
        let edge = (ids[0].min(ids[1]), ids[0].max(ids[1]));
        *edges.entry(edge).or_default() += 1;
    }
    // Identical segment pairs can appear at material/REGN seams. Collapse
    // them to one geometric segment; do not parity-cancel, because two
    // coincident authored surfaces still describe the same real frame rail.
    let boundary = edges.into_keys().collect::<Vec<_>>();
    let mut adjacency = HashMap::<usize, Vec<usize>>::new();
    for &(a, b) in &boundary {
        adjacency.entry(a).or_default().push(b);
        adjacency.entry(b).or_default().push(a);
    }
    let mut unused = boundary.iter().copied().collect::<HashSet<_>>();
    while let Some(&(start_a, start_b)) = unused.iter().next() {
        let mut ids = vec![start_a, start_b];
        unused.remove(&(start_a.min(start_b), start_a.max(start_b)));
        let mut previous = start_a;
        let mut current = start_b;
        let mut guard = 0usize;
        while current != start_a && guard < boundary.len().saturating_add(16) {
            guard += 1;
            let Some(nexts) = adjacency.get(&current) else {
                break;
            };
            let next = nexts.iter().copied().find(|candidate| {
                if *candidate == previous {
                    return false;
                }
                unused.contains(&(current.min(*candidate), current.max(*candidate)))
            });
            let Some(candidate) = next else { break };
            unused.remove(&(current.min(candidate), current.max(candidate)));
            previous = current;
            current = candidate;
            ids.push(current);
        }
        if current != start_a || ids.len() < 4 {
            continue;
        }
        ids.pop();
        let polygon = ids
            .iter()
            .filter_map(|id| points.get(*id).copied())
            .collect::<Vec<_>>();
        if polygon.len() < 3 {
            continue;
        }
        let area = polygon_signed_area(&polygon);
        if area.abs() >= 0.0001 {
            loops.push(Loop2 {
                points: polygon,
                signed_area: area,
            });
        }
    }
    loops.sort_by(|a, b| b.signed_area.abs().total_cmp(&a.signed_area.abs()));
    loops
}

fn q3(value: Vec3) -> Q3 {
    const Q: f32 = 4096.0;
    Q3(
        (value.x * Q).round() as i64,
        (value.y * Q).round() as i64,
        (value.z * Q).round() as i64,
    )
}

fn boundary_loops_from_triangles(triangles: &[[Vec3; 3]]) -> (Vec<Loop2>, usize) {
    let mut canonical = HashMap::<Q3, usize>::new();
    let mut points = Vec::<Vec3>::new();
    let mut edge_counts = HashMap::<(usize, usize), usize>::new();
    for tri in triangles {
        let mut ids = [0usize; 3];
        for (slot, point) in tri.iter().copied().enumerate() {
            let key = q3(point);
            ids[slot] = *canonical.entry(key).or_insert_with(|| {
                let id = points.len();
                points.push(point);
                id
            });
        }
        for (a, b) in [(ids[0], ids[1]), (ids[1], ids[2]), (ids[2], ids[0])] {
            if a == b {
                continue;
            }
            let edge = if a < b { (a, b) } else { (b, a) };
            *edge_counts.entry(edge).or_default() += 1;
        }
    }
    let boundary = edge_counts
        .into_iter()
        .filter_map(|(edge, count)| (count == 1).then_some(edge))
        .collect::<Vec<_>>();
    let mut adjacency = HashMap::<usize, Vec<usize>>::new();
    for &(a, b) in &boundary {
        adjacency.entry(a).or_default().push(b);
        adjacency.entry(b).or_default().push(a);
    }
    let mut unused = boundary
        .iter()
        .map(|&(a, b)| if a < b { (a, b) } else { (b, a) })
        .collect::<HashSet<_>>();
    let mut loops = Vec::<Loop2>::new();
    while let Some(&(start_a, start_b)) = unused.iter().next() {
        let mut ids = vec![start_a, start_b];
        unused.remove(&(start_a.min(start_b), start_a.max(start_b)));
        let mut previous = start_a;
        let mut current = start_b;
        let mut guard = 0usize;
        while current != start_a && guard < boundary.len().saturating_add(8) {
            guard += 1;
            let Some(nexts) = adjacency.get(&current) else {
                break;
            };
            let mut next = None;
            for &candidate in nexts {
                if candidate == previous {
                    continue;
                }
                let edge = (current.min(candidate), current.max(candidate));
                if unused.contains(&edge) {
                    next = Some(candidate);
                    break;
                }
            }
            let Some(candidate) = next else { break };
            unused.remove(&(current.min(candidate), current.max(candidate)));
            previous = current;
            current = candidate;
            ids.push(current);
        }
        if current != start_a || ids.len() < 4 {
            continue;
        }
        ids.pop();
        let polygon = ids
            .iter()
            .filter_map(|&id| points.get(id))
            .map(|point| Vec2::new(point.x, point.y))
            .collect::<Vec<_>>();
        if polygon.len() < 3 {
            continue;
        }
        let area = polygon_signed_area(&polygon);
        if area.abs() < 0.0001 {
            continue;
        }
        loops.push(Loop2 {
            points: polygon,
            signed_area: area,
        });
    }
    loops.sort_by(|a, b| b.signed_area.abs().total_cmp(&a.signed_area.abs()));
    (loops, boundary.len())
}

fn transform_terrain_object_loops(
    loops: &[Loop2],
    placement: &hots_formats::stormmap::TerrainObjectPlacement,
    terrain: &TerrainDocument,
) -> Vec<Loop2> {
    let angle = placement.rotation as f32 * std::f32::consts::FRAC_PI_2;
    let c = angle.cos();
    let s = angle.sin();
    loops
        .iter()
        .map(|loop2| {
            let points = loop2
                .points
                .iter()
                .map(|p| {
                    let sx = p.x * terrain.scale[0];
                    let sy = p.y * terrain.scale[1];
                    Vec2::new(
                        placement.position[0] + sx * c + sy * s,
                        placement.position[1] - sx * s + sy * c,
                    )
                })
                .collect::<Vec<_>>();
            Loop2 {
                signed_area: polygon_signed_area(&points),
                points,
            }
        })
        .collect()
}

fn transform_actor_loops(loops: &[Loop2], transform: Mat4) -> Vec<Loop2> {
    loops
        .iter()
        .map(|loop2| {
            let points = loop2
                .points
                .iter()
                .map(|p| {
                    let world = transform.transform_point3(Vec3::new(p.x, 0.0, -p.y));
                    Vec2::new(world.x, -world.z)
                })
                .collect::<Vec<_>>();
            Loop2 {
                signed_area: polygon_signed_area(&points),
                points,
            }
        })
        .collect()
}

fn loop_reports(loops: &[Loop2]) -> Vec<BoundaryLoopReport> {
    if loops.is_empty() {
        return Vec::new();
    }
    let mut sorted = loops.to_vec();
    sorted.sort_by(|a, b| b.signed_area.abs().total_cmp(&a.signed_area.abs()));
    let outer = sorted.first().map(|entry| entry.points.clone());
    sorted
        .into_iter()
        .enumerate()
        .map(|(loop_id, loop2)| {
            let center = polygon_centroid(&loop2.points);
            let role = if loop_id == 0 {
                "outer_candidate"
            } else if outer
                .as_ref()
                .is_some_and(|polygon| point_in_polygon(center, polygon))
            {
                "inner_candidate"
            } else {
                "separate_component"
            };
            BoundaryLoopReport {
                loop_id,
                role: role.to_owned(),
                signed_area: loop2.signed_area,
                abs_area: loop2.signed_area.abs(),
                vertex_count: loop2.points.len(),
                bounds_xy: polygon_bounds(&loop2.points),
                points_xy: loop2.points.iter().map(|p| [p.x, p.y]).collect(),
            }
        })
        .collect()
}

fn mask_components(
    mask: &[bool],
    width: usize,
    height: usize,
    terrain: &TerrainDocument,
    classification: &str,
) -> Vec<CellComponentReport> {
    if width == 0 || height == 0 || mask.len() != width * height {
        return Vec::new();
    }
    let mut visited = vec![false; mask.len()];
    let mut reports = Vec::new();
    for start in 0..mask.len() {
        if !mask[start] || visited[start] {
            continue;
        }
        let mut queue = VecDeque::from([start]);
        visited[start] = true;
        let mut cells = Vec::<(usize, usize)>::new();
        while let Some(slot) = queue.pop_front() {
            let x = slot % width;
            let y = slot / width;
            cells.push((x, y));
            for (nx, ny) in neighbors4(x, y, width, height) {
                let next = ny * width + nx;
                if mask[next] && !visited[next] {
                    visited[next] = true;
                    queue.push_back(next);
                }
            }
        }
        let loops_grid = cell_union_loops(&cells);
        let loops_world = loops_grid
            .iter()
            .map(|polygon| {
                polygon
                    .iter()
                    .map(|p| {
                        [
                            terrain.offset[0] + p[0] * terrain.scale[0],
                            terrain.offset[1] + p[1] * terrain.scale[1],
                        ]
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let min_x = cells.iter().map(|v| v.0).min().unwrap_or(0);
        let min_y = cells.iter().map(|v| v.1).min().unwrap_or(0);
        let max_x = cells.iter().map(|v| v.0).max().unwrap_or(0);
        let max_y = cells.iter().map(|v| v.1).max().unwrap_or(0);
        reports.push(CellComponentReport {
            classification: classification.to_owned(),
            component_id: reports.len(),
            cell_count: cells.len(),
            grid_bounds: [
                min_x as u32,
                min_y as u32,
                max_x as u32 + 1,
                max_y as u32 + 1,
            ],
            world_bounds_xy: [
                terrain.offset[0] + min_x as f32 * terrain.scale[0],
                terrain.offset[1] + min_y as f32 * terrain.scale[1],
                terrain.offset[0] + (max_x + 1) as f32 * terrain.scale[0],
                terrain.offset[1] + (max_y + 1) as f32 * terrain.scale[1],
            ],
            touches_map_border: cells
                .iter()
                .any(|&(x, y)| x == 0 || y == 0 || x + 1 == width || y + 1 == height),
            polygon_loops: loops_world,
        });
    }
    reports
}

fn outside_components(
    terrain: &TerrainDocument,
    cell_flags: Option<&TerrainCellFlags>,
    actors: &[hots_import::engine_assets::MapActorInstance],
) -> Vec<OutsideComponentReport> {
    let width = terrain.width.saturating_sub(1) as usize;
    let height = terrain.height.saturating_sub(1) as usize;
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let mut blocked = vec![false; width * height];
    if let Some(flags) = cell_flags {
        for y in 0..height.min(flags.height as usize) {
            for x in 0..width.min(flags.width as usize) {
                if flags.is_hidden(x, y) {
                    blocked[y * width + x] = true;
                }
            }
        }
    }
    // Cliff cells are authored terrain transitions. Treat their cells as
    // separators only for this candidate connectivity analysis; this report is
    // diagnostic and is never promoted to an authoritative cut automatically.
    for cell in terrain.cliff_cells.iter() {
        let index = cell.index as usize;
        if index < blocked.len() {
            blocked[index] = true;
        }
    }

    let mut actor_cells = HashMap::<usize, usize>::new();
    for actor in actors {
        let origin = actor.transform.w_axis.truncate();
        if terrain.scale[0].abs() <= f32::EPSILON || terrain.scale[1].abs() <= f32::EPSILON {
            continue;
        }
        let gx = ((origin.x - terrain.offset[0]) / terrain.scale[0]).floor() as isize;
        let gy = (((-origin.z) - terrain.offset[1]) / terrain.scale[1]).floor() as isize;
        if gx >= 0 && gy >= 0 && gx < width as isize && gy < height as isize {
            *actor_cells
                .entry(gy as usize * width + gx as usize)
                .or_default() += 1;
        }
    }

    let mut visited = vec![false; blocked.len()];
    let mut components = Vec::<(Vec<(usize, usize)>, usize, bool)>::new();
    for start in 0..blocked.len() {
        if blocked[start] || visited[start] {
            continue;
        }
        let mut queue = VecDeque::from([start]);
        visited[start] = true;
        let mut cells = Vec::new();
        let mut actor_count = 0usize;
        let mut touches_border = false;
        while let Some(slot) = queue.pop_front() {
            let x = slot % width;
            let y = slot / width;
            cells.push((x, y));
            actor_count += actor_cells.get(&slot).copied().unwrap_or(0);
            touches_border |= x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            for (nx, ny) in neighbors4(x, y, width, height) {
                let next = ny * width + nx;
                if !blocked[next] && !visited[next] {
                    visited[next] = true;
                    queue.push_back(next);
                }
            }
        }
        components.push((cells, actor_count, touches_border));
    }
    let largest = components
        .iter()
        .map(|(cells, _, _)| cells.len())
        .max()
        .unwrap_or(0);
    components
        .into_iter()
        .enumerate()
        .map(|(component_id, (cells, actor_count, touches_border))| {
            let min_x = cells.iter().map(|v| v.0).min().unwrap_or(0);
            let min_y = cells.iter().map(|v| v.1).min().unwrap_or(0);
            let max_x = cells.iter().map(|v| v.0).max().unwrap_or(0);
            let max_y = cells.iter().map(|v| v.1).max().unwrap_or(0);
            let loops = cell_union_loops(&cells)
                .into_iter()
                .map(|polygon| {
                    polygon
                        .into_iter()
                        .map(|p| {
                            [
                                terrain.offset[0] + p[0] * terrain.scale[0],
                                terrain.offset[1] + p[1] * terrain.scale[1],
                            ]
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let candidate = touches_border && actor_count == 0 && cells.len() < largest;
            OutsideComponentReport {
                classification: "outside_playable_candidate".to_owned(),
                component_id,
                cell_count: cells.len(),
                actor_count,
                touches_map_border: touches_border,
                candidate_outside_playable: candidate,
                grid_bounds: [
                    min_x as u32,
                    min_y as u32,
                    max_x as u32 + 1,
                    max_y as u32 + 1,
                ],
                world_bounds_xy: [
                    terrain.offset[0] + min_x as f32 * terrain.scale[0],
                    terrain.offset[1] + min_y as f32 * terrain.scale[1],
                    terrain.offset[0] + (max_x + 1) as f32 * terrain.scale[0],
                    terrain.offset[1] + (max_y + 1) as f32 * terrain.scale[1],
                ],
                polygon_loops: loops,
            }
        })
        .collect()
}

fn cell_union_loops(cells: &[(usize, usize)]) -> Vec<Vec<[f32; 2]>> {
    let set = cells.iter().copied().collect::<HashSet<_>>();
    let mut directed = Vec::<((i32, i32), (i32, i32))>::new();
    for &(x, y) in cells {
        let x = x as i32;
        let y = y as i32;
        if !set.contains(&((x - 1).max(0) as usize, y as usize)) || x == 0 {
            directed.push(((x, y + 1), (x, y)));
        }
        if !set.contains(&((x + 1) as usize, y as usize)) {
            directed.push(((x + 1, y), (x + 1, y + 1)));
        }
        if !set.contains(&(x as usize, (y - 1).max(0) as usize)) || y == 0 {
            directed.push(((x, y), (x + 1, y)));
        }
        if !set.contains(&(x as usize, (y + 1) as usize)) {
            directed.push(((x + 1, y + 1), (x, y + 1)));
        }
    }
    let mut next_map = HashMap::<(i32, i32), Vec<(i32, i32)>>::new();
    let mut edges = HashSet::<((i32, i32), (i32, i32))>::new();
    for &(a, b) in &directed {
        next_map.entry(a).or_default().push(b);
        edges.insert((a, b));
    }
    let mut loops = Vec::new();
    while let Some(&(start, next)) = edges.iter().next() {
        let mut polygon = vec![start, next];
        edges.remove(&(start, next));
        let mut current = next;
        let mut guard = 0usize;
        while current != start && guard < directed.len().saturating_add(8) {
            guard += 1;
            let Some(candidates) = next_map.get(&current) else {
                break;
            };
            let Some(candidate) = candidates
                .iter()
                .copied()
                .find(|candidate| edges.contains(&(current, *candidate)))
            else {
                break;
            };
            edges.remove(&(current, candidate));
            current = candidate;
            polygon.push(current);
        }
        if current == start && polygon.len() >= 4 {
            polygon.pop();
            loops.push(
                polygon
                    .into_iter()
                    .map(|(x, y)| [x as f32, y as f32])
                    .collect::<Vec<_>>(),
            );
        }
    }
    loops
}

fn neighbors4(x: usize, y: usize, width: usize, height: usize) -> Vec<(usize, usize)> {
    let mut result = Vec::with_capacity(4);
    if x > 0 {
        result.push((x - 1, y));
    }
    if x + 1 < width {
        result.push((x + 1, y));
    }
    if y > 0 {
        result.push((x, y - 1));
    }
    if y + 1 < height {
        result.push((x, y + 1));
    }
    result
}

fn polygon_signed_area(points: &[Vec2]) -> f32 {
    if points.len() < 3 {
        return 0.0;
    }
    let mut area = 0.0;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        area += a.x * b.y - b.x * a.y;
    }
    area * 0.5
}

fn polygon_centroid(points: &[Vec2]) -> Vec2 {
    if points.is_empty() {
        return Vec2::ZERO;
    }
    points.iter().copied().fold(Vec2::ZERO, |sum, p| sum + p) / points.len() as f32
}

fn polygon_bounds(points: &[Vec2]) -> [f32; 4] {
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);
    for p in points {
        min = min.min(*p);
        max = max.max(*p);
    }
    if !min.is_finite() || !max.is_finite() {
        [0.0; 4]
    } else {
        [min.x, min.y, max.x, max.y]
    }
}

fn point_in_polygon(point: Vec2, polygon: &[Vec2]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let a = polygon[i];
        let b = polygon[j];
        let dy = b.y - a.y;
        let denom = if dy.abs() < 1e-8 { 1e-8 } else { dy };
        let crosses = (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / denom + a.x;
        if crosses {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn parse_options() -> Result<Options, Box<dyn Error>> {
    let mut options = Options {
        out: None,
        map_filter: None,
        include_actor_candidates: true,
        max_actor_models_per_map: 0,
    };
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => options.out = Some(PathBuf::from(args.next().ok_or("--out requires path")?)),
            "--map" => options.map_filter = Some(args.next().ok_or("--map requires text")?),
            "--no-actor-candidates" => options.include_actor_candidates = false,
            "--max-actor-models" => {
                options.max_actor_models_per_map = args
                    .next()
                    .ok_or("--max-actor-models requires number")?
                    .parse()?
            }
            "--help" | "-h" => {
                println!("terrain-hole-scan [--out DIR] [--map TEXT] [--no-actor-candidates] [--max-actor-models N]");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
    }
    Ok(options)
}

fn discover_stormmaps(
    game_root: &Path,
    manifest_dir: &Path,
) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut roots = Vec::<PathBuf>::new();
    if let Some(root) = env::var_os("HOTS_STORMMAP_DIR") {
        roots.push(PathBuf::from(root));
    }
    roots.push(game_root.join("Maps"));
    roots.push(game_root.join("maps"));
    roots.push(manifest_dir.join("../../..").join("hots_release_stormmaps"));
    roots.push(manifest_dir.join("../../../hots_release_stormmaps"));
    let mut files = Vec::<PathBuf>::new();
    let mut seen = HashSet::<PathBuf>::new();
    for root in roots {
        collect_stormmaps(&root, 0, &mut files, &mut seen);
    }
    files.sort();
    Ok(files)
}

fn collect_stormmaps(
    root: &Path,
    depth: usize,
    out: &mut Vec<PathBuf>,
    seen: &mut HashSet<PathBuf>,
) {
    if depth > 5 || !root.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_stormmaps(&path, depth + 1, out, seen);
            continue;
        }
        let is_map = path
            .extension()
            .and_then(|v| v.to_str())
            .is_some_and(|v| v.eq_ignore_ascii_case("stormmap"));
        if !is_map {
            continue;
        }
        let canonical = path.canonicalize().unwrap_or(path);
        if seen.insert(canonical.clone()) {
            out.push(canonical);
        }
    }
}

fn read_first(map: &StormMapStorage, names: &[&str]) -> Option<hots_game_data::Blob> {
    names.iter().find_map(|name| map.read_member(name).ok())
}

fn normalize_name(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn sanitize(value: &str) -> String {
    let value = value.replace('\\', "/");
    let mut result = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
            result.push(ch);
        } else {
            result.push('-');
        }
    }
    result.trim_matches('-').to_ascii_lowercase()
}

fn csv_escape(value: &str) -> String {
    value.replace('"', "\"\"")
}

fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<(), Box<dyn Error>> {
    let file = File::create(path)?;
    serde_json::to_writer_pretty(BufWriter::new(file), value)?;
    Ok(())
}

fn write_jsonl<T: Serialize>(path: &Path, values: &[T]) -> Result<(), Box<dyn Error>> {
    let mut writer = BufWriter::new(File::create(path)?);
    for value in values {
        serde_json::to_writer(&mut writer, value)?;
        writeln!(writer)?;
    }
    writer.flush()?;
    Ok(())
}

fn write_readme(out_dir: &Path) -> Result<(), Box<dyn Error>> {
    fs::write(
        out_dir.join("README.txt"),
        r#"Tank Field terrain-hole corpus scanner

Files per map:
  summary.json                    map-level terrain/cut statistics
  lfct-components.jsonl           AUTHORITATIVE LFCT hole components + polygons
  cliff-cells.jsonl               AUTHORITATIVE t3Terrain cliff cells
  terrain-objects.jsonl           AUTHORITATIVE TerrainObject placements + resolved TER_/CMP_ M3 loops
  actor-candidates.jsonl          DIAGNOSTIC ordinary actor M3 boundary + exact Z=0 terrain-plane loops
  outside-playable-candidates.jsonl  candidate edge components for later out-of-playfield trimming
  unresolved.jsonl                missing catalog/M3/import evidence

Classification policy:
  lfct_authoritative           safe source from t3CellFlags
  cliff_authored               authored cliff data; requires retail cliff semantics when converting to cuts
  authoritative_terrainobject  safe placement source from t3Terrain.xml + TerrainObjectData
  actor_candidate_only         geometry evidence only; Z=0 loops are stronger evidence but NOT a cut by themselves
  outside_playable_candidate   heuristic connectivity report only; verify before applying
  unresolved                   missing data that must be investigated

Important: this scanner intentionally does NOT promote arbitrary nested M3 loops to terrain holes.
That mistake is what caused large false cuts on maps such as Warhead Junction.
"#,
    )?;
    Ok(())
}

// --- Dependency-scoped GameData resolver. Mirrors hots-forensics so map-local
// overrides win over shared data in the same order as the renderer. ---

/// Build a forensic fallback for exact TerrainObject ids from installed
/// GameData. This is intentionally *not* used to resolve ordinary actors or
/// rendering overrides: it only fills missing CCliffDoodad/TerrainObjectData
/// records already authored in t3Terrain.xml.
fn build_global_terrain_object_resolver(storage: &CascAssetStorage) -> (CatalogResolver, usize) {
    let mut resolver = CatalogResolver::default();
    let mut paths = storage
        .catalog()
        .entries()
        .filter_map(|entry| {
            let path = entry.path.as_str().replace('\\', "/").to_ascii_lowercase();
            if !path.contains("/base.stormdata/gamedata/") || !path.ends_with(".xml") {
                return None;
            }
            // TerrainObjectData records are frequently in tileset-specific
            // *ModelData.xml files, while some packages keep them in terrain
            // data. Restricting to these families keeps the one-time fallback
            // scan small and avoids inventing global actor override semantics.
            let file_name = path.rsplit('/').next().unwrap_or_default();
            (file_name.contains("modeldata")
                || file_name.contains("terraindata")
                || file_name.contains("terrainobject"))
            .then_some(path)
        })
        .collect::<Vec<_>>();
    paths.sort();
    paths.dedup();
    let mut loaded = 0usize;
    for path in paths {
        let Ok(asset_path) = AssetPath::new(&path) else {
            continue;
        };
        let Ok(blob) = storage.open(&asset_path) else {
            continue;
        };
        let Ok(records) = parse_catalog(&blob) else {
            continue;
        };
        if records.is_empty() {
            continue;
        }
        resolver.push(&records);
        loaded += 1;
    }
    (resolver, loaded)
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
    loaded
}

fn asset_mounts_from_catalog_scopes(scopes: &[String]) -> Vec<String> {
    let mut catalog_scopes = Vec::<String>::new();
    let mut seen_scopes = HashSet::<String>::new();
    let mut push_scope = |scope: String| {
        let scope = scope.replace('\\', "/").to_ascii_lowercase();
        if seen_scopes.insert(scope.clone()) {
            catalog_scopes.push(scope);
        }
    };
    // Mandatory shared layers are implicit for many older StormMaps and are
    // therefore always part of the active asset graph.
    for package in BASE_MODS {
        push_scope(format!("{package}/base.stormdata/"));
    }
    for scope in scopes {
        push_scope(scope.clone());
    }

    let mut mounts = Vec::<String>::new();
    let mut mounted = HashSet::<String>::new();
    for scope in catalog_scopes {
        let Some(prefix) = scope.strip_suffix("base.stormdata/") else {
            continue;
        };
        // Match SceneResources::active_map_asset_mounts(): visual payloads may
        // live in Base.StormAssets, Base.StormData, or directly at StormMod root.
        for mount in [
            format!("{prefix}base.stormassets/"),
            scope.clone(),
            prefix.to_owned(),
        ] {
            if mounted.insert(mount.clone()) {
                mounts.push(mount);
            }
        }
    }
    mounts
}

fn build_scoped_map_resolver(
    storage: &CascAssetStorage,
    map: &StormMapStorage,
) -> Result<(CatalogResolver, Vec<String>, ScopedCatalogStats), Box<dyn Error>> {
    let mut resolver = CatalogResolver::default();
    let mut visited = HashSet::new();
    let mut stats = ScopedCatalogStats::default();
    for package in BASE_MODS {
        let scope = format!("{package}/base.stormdata/");
        load_scoped_catalog_scope(storage, &mut resolver, &scope, &mut visited, &mut stats);
    }
    let scopes = map_mod_scopes(storage, map)?;
    for scope in &scopes {
        load_scoped_catalog_scope(storage, &mut resolver, scope, &mut visited, &mut stats);
    }
    let _ = load_stormmap_catalog_overrides(map, &mut resolver);
    Ok((resolver, scopes, stats))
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
