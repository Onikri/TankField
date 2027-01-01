# Загрузка игровых ресурсов

[Все разделы](README.md)

## [native/hots-loader/bootstrap/Cargo.toml](../../../native/hots-loader/bootstrap/Cargo.toml)

Состав пакета, зависимости и параметры Cargo


## [native/hots-loader/bootstrap/examples/dump_sound.rs](../../../native/hots-loader/bootstrap/examples/dump_sound.rs)

Dump the current ScriptCatalog Sound link order from the CASC install metadata.

- [L6](../../../native/hots-loader/bootstrap/examples/dump_sound.rs#L6) <code>fn main() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, unwrap_or, repo_root, join, open</code>

## [native/hots-loader/bootstrap/examples/inspect.rs](../../../native/hots-loader/bootstrap/examples/inspect.rs)

Standalone metadata/plan inspector for a real Base98785 &#96;.StormReplay&#96;.

- [L15](../../../native/hots-loader/bootstrap/examples/inspect.rs#L15) <code>fn main() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, default_schema_path, repo_root, join, next</code>

## [native/hots-loader/bootstrap/examples/run_replay.rs](../../../native/hots-loader/bootstrap/examples/run_replay.rs)

Загрузка игровых ресурсов

- [L4](../../../native/hots-loader/bootstrap/examples/run_replay.rs#L4) <code>fn run() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>args, skip, unwrap_or, parse, repo_root, let</code>
- [L50](../../../native/hots-loader/bootstrap/examples/run_replay.rs#L50) <code>fn main()</code> Вызовы и конструкции <code>stack_size, spawn, join, exit</code>

## [native/hots-loader/bootstrap/examples/run_through.rs](../../../native/hots-loader/bootstrap/examples/run_through.rs)

Run the pure-Rust Galaxy prototype from a real replay up to &#96;through_loop&#96;

- [L15](../../../native/hots-loader/bootstrap/examples/run_through.rs#L15) <code>fn main() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>stack_size, spawn, run, exit, join, map_err</code>
- [L26](../../../native/hots-loader/bootstrap/examples/run_through.rs#L26) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, unwrap_or, parse, repo_root, join</code>

## [native/hots-loader/bootstrap/src/lib.rs](../../../native/hots-loader/bootstrap/src/lib.rs)

Standalone replay bootstrap prototype for HotS Base98785.

Типы и модули <code>BootstrapResult, CacheHandle, PlayerInfo, MapSummary, AuthoredPlayer, MatchMetadata, LobbySlotInfo, LoopZeroSummary, EventCensus, MatchBundle, MapBundle, CatalogAssets, FixtureCase, StartupBuild, PreTickWorldSummary, StartupUnitSummary, GalaxyRunResult, PartialTicks, PartialFailure, InitStep, CrcWordStatus, tests</code>

- [L41](../../../native/hots-loader/bootstrap/src/lib.rs#L41) <code>fn err(message: impl Into&lt;String&gt;) -&gt; Box&lt;dyn Error&gt;</code>
- [L50](../../../native/hots-loader/bootstrap/src/lib.rs#L50) <code>pub fn repo_root() -&gt; PathBuf</code> Repository root: &#96;HOTS_REPO_ROOT&#96; or the first ancestor holding &#96;.codex-local&#96; and &#96;native/hots-formats&#96;. · Вызовы и конструкции <code>var_os, ancestors, join, is_dir, to_path_buf</code>
- [L66](../../../native/hots-loader/bootstrap/src/lib.rs#L66) <code>pub fn default_schema_path() -&gt; PathBuf</code> Default Base98785 protocol schema used by the local simulator. The file is the 94083 compatibility-probe schema; &#96;StormReplay::open&#96; with [&#96;SchemaPolicy::CompatibilityProbe&#96;] decodes Base98785 replays with it. · Вызовы и конструкции <code>repo_root, join</code>
- [L71](../../../native/hots-loader/bootstrap/src/lib.rs#L71) <code>pub fn default_cache_dir() -&gt; PathBuf</code> Default Battle.net map/mod cache. · Вызовы и конструкции <code>var_os, unwrap_or_else, join</code>
- [L80](../../../native/hots-loader/bootstrap/src/lib.rs#L80) <code>pub fn json_text(value: &amp;Value) -&gt; Option&lt;String&gt;</code> Decode the byte-array / string fields of &#96;replay.details&#96; and &#96;replay.initData&#96; (heroprotocol writes strings as arrays of byte values). · Вызовы и конструкции <code>as_str, as_array, as_u64, try_from, from_utf8_lossy, into_owned</code>
- [L215](../../../native/hots-loader/bootstrap/src/lib.rs#L215) <code>pub fn MatchBundle::open( replay_path: impl AsRef&lt;Path&gt;, schema_path: impl AsRef&lt;Path&gt;, cache_dir: Option&lt;&amp;Path&gt;, policy: SchemaPolicy, ) -&gt; BootstrapResult&lt;Self&gt;</code> Open a &#96;.StormReplay&#96; and resolve its map/dependency blobs from the Battle.net cache. &#96;cache_dir = None&#96; uses [&#96;default_cache_dir&#96;]. · Вызовы и конструкции <code>read, from_slice, open, map_err, err, display</code>
- [L245](../../../native/hots-loader/bootstrap/src/lib.rs#L245) <code>pub fn MatchBundle::build_startup_world(&amp;self, assets: &amp;CatalogAssets) -&gt; BootstrapResult&lt;StartupBuild&gt;</code> Build &#96;StartupWorld&#96; from the replay, resolved map and caller-provided catalog XML layers. This is the same path as &#96;stormreplay-startup&#96;, without the CASC &#96;--install-metadata&#96; layer and without compiling the Galaxy map script. · Вызовы и конструкции <code>read, from_executable, map_err, err, ok_or_else, insert</code>
- [L332](../../../native/hots-loader/bootstrap/src/lib.rs#L332) <code>fn install_cache_key(map: Option&lt;&amp;StormMapStorage&gt;, dependencies: &amp;[StormMapStorage]) -&gt; String</code> Вызовы и конструкции <code>chain, into_iter, filter_map, path, file_stem, to_str</code>
- [L357](../../../native/hots-loader/bootstrap/src/lib.rs#L357) <code>fn collect_ai_trees(root: &amp;Path, dir: &amp;Path, out: &amp;mut BTreeMap&lt;String, Blob&gt;) -&gt; BootstrapResult&lt;()&gt;</code> Вызовы и конструкции <code>is_dir, read_dir, path, collect_ai_trees, extension, to_str</code>
- [L395](../../../native/hots-loader/bootstrap/src/lib.rs#L395) <code>pub fn MapBundle::load(replay: &amp;StormReplay, cache_dir: &amp;Path) -&gt; BootstrapResult&lt;Self&gt;</code> Вызовы и конструкции <code>as_array, cloned, unwrap_or_default, enumerate, from_value, err</code>
- [L502](../../../native/hots-loader/bootstrap/src/lib.rs#L502) <code>fn map_summary( storage: &amp;StormMapStorage, details: &amp;Value, map_file: Option&lt;&amp;PathBuf&gt;, ) -&gt; BootstrapResult&lt;MapSummary&gt;</code> Вызовы и конструкции <code>read_member, parse, parse_map_details, parse_regions, is_ok, from_utf8</code>
- [L562](../../../native/hots-loader/bootstrap/src/lib.rs#L562) <code>fn extract_mod_paths(text: &amp;str) -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>find, or_else, rfind, is_whitespace, unwrap_or, trim</code>
- [L609](../../../native/hots-loader/bootstrap/src/lib.rs#L609) <code>pub fn CatalogAssets::from_fixture(fixture: impl AsRef&lt;Path&gt;, replay_stem: &amp;str) -&gt; BootstrapResult&lt;Self&gt;</code> Reconstruct the explicit catalog arguments of one fixture case in &#96;.codex-local/reports/galaxy-stock-fixture.json&#96;. &#96;--install-metadata&#96; (CASC core/heroesdata/hero-mod XMLs) and &#96;--mod-includes&#96; are not loaded here; the caller can add more layers to &#96;catalogs&#96; afterwards. · Вызовы и конструкции <code>from_slice, read, into_iter, find, file_stem, to_str</code>
- [L623](../../../native/hots-loader/bootstrap/src/lib.rs#L623) <code>pub fn CatalogAssets::from_args(args: &amp;[String]) -&gt; BootstrapResult&lt;Self&gt;</code> Вызовы и конструкции <code>as_str, ok_or_else, err, from_vec, read, display</code>
- [L705](../../../native/hots-loader/bootstrap/src/lib.rs#L705) <code>pub fn CatalogAssets::load_install_from_casc( &amp;mut self, view_root: impl AsRef&lt;Path&gt;, build_key: &amp;str, build: u32, map: Option&lt;&amp;StormMapStorage&gt;, dependencies: &amp;[StormMapStorage], ) -&gt; BootstrapResult&lt;()&gt;</code> Load the installed core/heroesdata/hero-mod metadata, &#96;.aitree&#96; files and catalog link order from a CASC view (for example &#96;.codex-local/casc-98785-view&#96;) through &#96;hots-game-data&#96;. This is the Rust equivalent of &#96;stormreplay-startup --install-metadata DIR --install-build-key KEY --mod-includes INCLUDES_XML ROOT&#96;. · Вызовы и конструкции <code>open, read_to_string, join, lines, nth, split</code>
- [L754](../../../native/hots-loader/bootstrap/src/lib.rs#L754) <code>pub fn CatalogAssets::load_install_from_casc_cached( &amp;mut self, view_root: impl AsRef&lt;Path&gt;, build_key: &amp;str, build: u32, map: Option&lt;&amp;StormMapStorage&gt;, dependencies: &amp;[StormMapStorage], cache_root: impl AsRef&lt;Path&gt;, ) -&gt; BootstrapResult&lt;()&gt;</code> Cached variant of [&#96;CatalogAssets::load_install_from_casc&#96;]. The 51 MB merged metadata parse dominates a cold CASC load (~45-55 s), so the derived install inputs are stored under &#96;cache_root/&lt;map-key&gt;/&#96; and reused by tests and repeated audits. Delete the directory or call the uncached method to force a fresh CASC read. · Вызовы и конструкции <code>join, install_cache_key, try_load_install_cache, load_install_from_casc, save_install_cache, display</code>
- [L775](../../../native/hots-loader/bootstrap/src/lib.rs#L775) <code>pub fn CatalogAssets::try_load_install_cache(&amp;mut self, dir: &amp;Path) -&gt; BootstrapResult&lt;bool&gt;</code> Вызовы и конструкции <code>join, is_file, from_slice, read, as_u64, from_vec</code>
- [L828](../../../native/hots-loader/bootstrap/src/lib.rs#L828) <code>pub fn CatalogAssets::save_install_cache(&amp;self, dir: &amp;Path) -&gt; BootstrapResult&lt;()&gt;</code> Вызовы и конструкции <code>create_dir_all, ok_or_else, err, write, join, bytes</code>
- [L867](../../../native/hots-loader/bootstrap/src/lib.rs#L867) <code>pub fn CatalogAssets::prepend_install_dump(&amp;mut self, dump_root: impl AsRef&lt;Path&gt;) -&gt; BootstrapResult&lt;usize&gt;</code> Prepend the core, heroesdata and hero-mod gamedata XMLs from an extracted &#96;.codex-local/install-98785-xml&#96; dump, in engine load order. &#96;stormreplay-startup --install-metadata&#96; normally merges these from CASC. · Вызовы и конструкции <code>join, collect_gamedata_xmls, sort, extend, is_dir, with_capacity</code>
- [L903](../../../native/hots-loader/bootstrap/src/lib.rs#L903) <code>pub fn CatalogAssets::prepend_core_defaults_from_dump(&amp;mut self, dump_root: impl AsRef&lt;Path&gt;) -&gt; BootstrapResult&lt;usize&gt;</code> Prepend the core mod&#x27;s base catalog XML files from an extracted &#96;.codex-local/install-98785-xml/mods/core.stormmod/base.stormdata/gamedata&#96; dump. They carry the class defaults (&#96;&lt;CEffectRemoveBehavior default=&quot;1&quot;&gt;&#96;, &#96;&lt;CUnit default=&quot;1&quot;&gt;&#96;, ...) that the fixture&#x27;s explicit startup-assets omit because &#96;stormreplay-startup --install · Вызовы и конструкции <code>join, read_dir, filter_map, path, filter, extension</code>
- [L924](../../../native/hots-loader/bootstrap/src/lib.rs#L924) <code>pub fn CatalogAssets::add_catalog_dir(&amp;mut self, dir: impl AsRef&lt;Path&gt;) -&gt; BootstrapResult&lt;usize&gt;</code> Вызовы и конструкции <code>read_dir, filter_map, path, filter, extension, to_str</code>
- [L957](../../../native/hots-loader/bootstrap/src/lib.rs#L957) <code>pub fn build_link_order_from_dump( dump_root: impl AsRef&lt;Path&gt;, includes_xml: Option&lt;&amp;Path&gt;, map: &amp;StormMapStorage, dependencies: &amp;[StormMapStorage], ) -&gt; BootstrapResult&lt;hots_formats::stormreplay::catalog_link_order::CatalogLinkOrder&gt;</code> Build the installed-mod catalog link order from an extracted &#96;.codex-local/install-98785-xml&#96; dump (the equivalent of &#96;stormreplay-startup --install-metadata ... --mod-includes ...&#96;, minus the CASC reader). The dump root has &#96;mods/core.stormmod&#96;, &#96;mods/heroesdata.stormmod&#96; and &#96;mods/heromods/&lt;name&gt;.stormmod&#96;. · Вызовы и конструкции <code>join, read_to_string, parse, root_element, children, filter</code>
- [L1046](../../../native/hots-loader/bootstrap/src/lib.rs#L1046) <code>fn collect_relative_xmls(root: &amp;Path, dir: &amp;Path, out: &amp;mut Vec&lt;PathBuf&gt;) -&gt; BootstrapResult&lt;()&gt;</code> Вызовы и конструкции <code>read_dir, path, is_dir, collect_relative_xmls, extension, to_str</code>
- [L1072](../../../native/hots-loader/bootstrap/src/lib.rs#L1072) <code>pub fn StartupBuild::into_native_world&lt;&#x27;a&gt;( &amp;&#x27;a self, abi: &amp;&#x27;a Abi, ) -&gt; BootstrapResult&lt;ReplayNativeWorld&lt;&#x27;a&gt;&gt;</code> Construct the pre-tick &#96;ReplayNativeWorld&#96; (placed units, vision grids, unit grid, game object, banks, clients, event registry). Does not run the map&#x27;s Galaxy script. · Вызовы и конструкции <code>map_err, err</code>
- [L1083](../../../native/hots-loader/bootstrap/src/lib.rs#L1083) <code>pub fn load_abi(path: impl AsRef&lt;Path&gt;) -&gt; BootstrapResult&lt;Abi&gt;</code> Load the Galaxy native ABI index used by &#96;stormreplay-startup&#96; (&#96;.codex-local/reports/galaxy-abi-98785.json&#96;). · Вызовы и конструкции <code>derive, serde, from_slice, read, err, as_bytes</code>
- [L1128](../../../native/hots-loader/bootstrap/src/lib.rs#L1128) <code>fn dependency_catalogs( dependency: &amp;StormMapStorage, catalogs: &amp;mut Vec&lt;Blob&gt;, user_data: &amp;mut Vec&lt;Blob&gt;, ) -&gt; BootstrapResult&lt;()&gt;</code> Вызовы и конструкции <code>read_member_bounded, from_utf8, bytes, lines, to_ascii_lowercase, replace</code>
- [L1155](../../../native/hots-loader/bootstrap/src/lib.rs#L1155) <code>pub fn metadata_of( replay_path: &amp;Path, replay: &amp;StormReplay, schema: &amp;ReplaySchema, map: &amp;MapBundle, ) -&gt; BootstrapResult&lt;MatchMetadata&gt;</code> Build the replay metadata (header, details, lobby, players, map cache handles, map summary and loop-zero inputs). · Вызовы и конструкции <code>lobby_slots, read_member, parse_map_details, into_iter, unwrap_or_default, let</code>
- [L1272](../../../native/hots-loader/bootstrap/src/lib.rs#L1272) <code>pub fn loop_zero_summary(replay: &amp;StormReplay, schema: &amp;ReplaySchema) -&gt; BootstrapResult&lt;LoopZeroSummary&gt;</code> Decode loop-zero game events (the startup inputs the engine applies before tick 1) and summarize their names/leaves/sounds/commands. · Вызовы и конструкции <code>game_ticks, next, transpose, ok_or_else, err, entry</code>
- [L1312](../../../native/hots-loader/bootstrap/src/lib.rs#L1312) <code>pub fn event_census( replay: &amp;StormReplay, schema: &amp;ReplaySchema, max_loop: Option&lt;u32&gt;, ) -&gt; BootstrapResult&lt;EventCensus&gt;</code> Decode game events up to &#96;max_loop&#96; (inclusive; &#96;None&#96; = whole replay) and return a compact census. This is a pure &#96;hots-formats&#96; decode, no engine. · Вызовы и конструкции <code>unwrap_or, game_ticks, entry, or_default, ends_with, as_array</code>
- [L1408](../../../native/hots-loader/bootstrap/src/lib.rs#L1408) <code>pub fn StartupBuild::pre_tick_summary(&amp;self, abi: &amp;Abi) -&gt; BootstrapResult&lt;PreTickWorldSummary&gt;</code> Inspect the pre-tick world: which of the 68 CRC subsystem words have a computable input at loop 0 with no Galaxy VM/map script executed yet. · Вызовы и конструкции <code>into_native_world, grid_crc, advance_grid_pass, partial_tick_state, as_object, cloned</code>
- [L1481](../../../native/hots-loader/bootstrap/src/lib.rs#L1481) <code>fn StartupBuild::galaxy_script_wrapper( libraries: &amp;[String], exists: impl Fn(&amp;str) -&gt; Result&lt;bool, String&gt;, computer_players: bool, ) -&gt; Result&lt;(String, Vec&lt;String&gt;), String&gt;</code> Вызовы и конструкции <code>exists, push_str</code>
- [L1509](../../../native/hots-loader/bootstrap/src/lib.rs#L1509) <code>pub fn StartupBuild::run_partial_ticks( &amp;self, bundle: &amp;MatchBundle, assets: &amp;CatalogAssets, abi: &amp;Abi, through_loop: u32, ) -&gt; BootstrapResult&lt;GalaxyRunResult&gt;</code> Compile the map&#x27;s Galaxy script and run map-init + the implemented portion of &#96;stormreplay-startup&#96; through &#96;through_loop&#96; inclusive. Returns collected &#96;partial_tick_state&#96; rows even when a later tick is blocked by an unimplemented native/world feature. · Вызовы и конструкции <code>run_partial_ticks_listening</code>
- [L1521](../../../native/hots-loader/bootstrap/src/lib.rs#L1521) <code>pub fn StartupBuild::run_partial_ticks_listening( &amp;self, bundle: &amp;MatchBundle, assets: &amp;CatalogAssets, abi: &amp;Abi, through_loop: u32, listened: &amp;[u32], ) -&gt; BootstrapResult&lt;GalaxyRunResult&gt;</code> The same; the ticks of the loops &#96;listened&#96; have in &#96;heard&#96; what every word of theirs was made of (&#96;hots_replay_core::sync_checksum::heard&#96;). · Вызовы и конструкции <code>ok_or_else, err, let, mod_libraries, extend, archive_source</code>
- [L1650](../../../native/hots-loader/bootstrap/src/lib.rs#L1650) <code>fn record_heard(tick: &amp;mut Value)</code> Ends the listening: what every word of the tick was made of. · Вызовы и конструкции <code>end, as_object, cloned, unwrap_or_default, try_from, as_u64</code>
- [L1669](../../../native/hots-loader/bootstrap/src/lib.rs#L1669) <code>fn partial_failure(ticks: &amp;[Value], leaves: &amp;[u8], blocker: String) -&gt; PartialFailure</code> Вызовы и конструкции <code>to_vec</code>
- [L1677](../../../native/hots-loader/bootstrap/src/lib.rs#L1677) <code>fn collect_partial_ticks( runtime: &amp;mut Runtime&lt;&#x27;_, ReplayNativeWorld&lt;&#x27;_&gt;&gt;, bundle: &amp;MatchBundle, _script_libraries: &amp;[String], signature: u32, init_error: &amp;Option&lt;String&gt;, through_loop: u32, soundtrack_links: Option&lt;&amp;Path&gt;, listened: &amp;[u32], ) -&gt; Result&lt;PartialTicks, PartialFailure&gt;</code> Вызовы и конструкции <code>world, loop_zero_leaves, to_vec, partial_failure, starting_clock, advance_initial_phase</code>
- [L2087](../../../native/hots-loader/bootstrap/src/lib.rs#L2087) <code>fn casc_install_metadata( casc: &amp;hots_game_data::CascAssetStorage, supplied: &amp;[Blob], core_unit: Option&lt;&amp;Blob&gt;, includes_xml: Option&lt;&amp;Path&gt;, _build: u32, map: Option&lt;&amp;StormMapStorage&gt;, dependencies: &amp;[StormMapStorage], ) -&gt; BootstrapResult&lt;( Blob, Option&lt;Blob&gt;, BTreeMap&lt;String, Blob&gt;, Option&lt;hots_formats::stormreplay::catalog_link_order::CatalogLinkOrder&gt;, )&gt;</code> Вызовы и конструкции <code>parse, root_element, children, filter, has_tag_name, filter_map</code>
- [L2374](../../../native/hots-loader/bootstrap/src/lib.rs#L2374) <code>fn collect_gamedata_xmls(dir: &amp;Path, out: &amp;mut Vec&lt;PathBuf&gt;) -&gt; BootstrapResult&lt;()&gt;</code> Вызовы и конструкции <code>read_dir, path, is_dir, collect_gamedata_xmls, extension, to_str</code>
- [L2395](../../../native/hots-loader/bootstrap/src/lib.rs#L2395) <code>fn source_file(path: &amp;Path) -&gt; io::Result&lt;String&gt;</code> Вызовы и конструкции <code>read_to_string</code>
- [L2406](../../../native/hots-loader/bootstrap/src/lib.rs#L2406) <code>fn archive_source(map: &amp;StormMapStorage, name: &amp;str) -&gt; BootstrapResult&lt;Option&lt;String&gt;&gt;</code> Вызовы и конструкции <code>read_member_bounded, from_utf8, bytes, trim, is_empty, Mpq</code>
- [L2422](../../../native/hots-loader/bootstrap/src/lib.rs#L2422) <code>fn find_source( map: &amp;StormMapStorage, dependencies: &amp;[StormMapStorage], roots: &amp;[PathBuf], name: &amp;str, ) -&gt; Result&lt;Option&lt;String&gt;, String&gt;</code> Вызовы и конструкции <code>components, all, Normal, once, chain, rev</code>
- [L2450](../../../native/hots-loader/bootstrap/src/lib.rs#L2450) <code>fn mod_libraries(includes: &amp;Path, root: &amp;Path) -&gt; BootstrapResult&lt;(Vec&lt;String&gt;, Vec&lt;PathBuf&gt;)&gt;</code> Вызовы и конструкции <code>read_to_string, parse, root_element, children, filter, has_tag_name</code>
- [L2504](../../../native/hots-loader/bootstrap/src/lib.rs#L2504) <code>pub fn memory_init_plan() -&gt; Vec&lt;InitStep&gt;</code> Complete initialization sequence needed before the first tick (&#96;0x132a9c0&#96; -&gt; &#96;0x983100&#96;). Derived from &#96;replay_open.py&#96;, &#96;replay_simulate.py&#96;, &#96;snapshot_host*.py&#96;, &#96;standalone_gaps.md&#96; and the &#96;world_start&#96; modules.
- [L2596](../../../native/hots-loader/bootstrap/src/lib.rs#L2596) <code>pub fn crc_words_status() -&gt; Vec&lt;CrcWordStatus&gt;</code> The 68 &#96;0x9708a0&#96; replay-mode subsystem words and the current state in &#96;native/hots-formats&#96; as measured by &#96;.codex-local/reports/sim-pipeline-claude/brief.json&#96; (2026-12-22): join=661 loops, eternal=781 loops, 61 words computed for both. · Вызовы и конструкции <code>let, find, unwrap_or</code>
- [L2638](../../../native/hots-loader/bootstrap/src/lib.rs#L2638) <code>pub fn crc_word_count() -&gt; usize</code> Convenience: test that every offset in [&#96;crc_words_status&#96;] is one of the authoritative 68 subsystem offsets. · Вызовы и конструкции <code>crc_words_status</code>
- [L2648](../../../native/hots-loader/bootstrap/src/lib.rs#L2648) <code>fn require_local_assets() -&gt; Option&lt;PathBuf&gt;</code> Вызовы и конструкции <code>repo_root, join, is_file, display</code>
- [L2659](../../../native/hots-loader/bootstrap/src/lib.rs#L2659) <code>fn crc_status_lists_all_68_subsystems()</code> Вызовы и конструкции <code>crc_words_status, crc_word_count, filter, count, contains</code>
- [L2675](../../../native/hots-loader/bootstrap/src/lib.rs#L2675) <code>fn reads_real_replay_metadata_map_and_players_without_snapshot()</code> Вызовы и конструкции <code>require_local_assets, join, default_schema_path, open, expect, is_empty</code>
- [L2714](../../../native/hots-loader/bootstrap/src/lib.rs#L2714) <code>fn replay_leftover_events(bundle: &amp;MatchBundle) -&gt; i64</code> Вызовы и конструкции <code>events, take, flatten</code>
- [L2727](../../../native/hots-loader/bootstrap/src/lib.rs#L2727) <code>fn reads_eternal_replay_metadata()</code> Вызовы и конструкции <code>require_local_assets, join, is_file, open, default_schema_path, expect</code>
- [L2758](../../../native/hots-loader/bootstrap/src/lib.rs#L2758) <code>fn builds_startup_world_and_pretick_state_from_assets()</code> Вызовы и конструкции <code>require_local_assets, join, is_file, open, default_schema_path, expect</code>
- [L2796](../../../native/hots-loader/bootstrap/src/lib.rs#L2796) <code>fn runs_galaxy_map_init_and_compares_first_ticks_with_xray_reference()</code> Вызовы и конструкции <code>require_local_assets, join, is_file, open, default_schema_path, expect</code>

## [native/hots-loader/cli/Cargo.toml](../../../native/hots-loader/cli/Cargo.toml)

Состав пакета, зависимости и параметры Cargo


## [native/hots-loader/cli/src/cache.rs](../../../native/hots-loader/cli/src/cache.rs)

On-disk cache for the heavy CASC/Galaxy bootstrap inputs.

Типы и модули <code>UncertainCatalog, LinkOrderInfo, GalaxyFileEntry, GalaxyRootEntry, CacheManifest, LoadTimings, CacheInfo, Pack, KeyInputs, KnownLengthsScanner</code>

- [L130](../../../native/hots-loader/cli/src/cache.rs#L130) <code>pub fn default_view_root() -&gt; PathBuf</code> Вызовы и конструкции <code>repo_root, join</code>
- [L135](../../../native/hots-loader/cli/src/cache.rs#L135) <code>pub fn default_cache_dir() -&gt; PathBuf</code> Override with &#96;--cache-dir&#96; / &#96;MatchLoader::cache_dir&#96;. · Вызовы и конструкции <code>repo_root, join</code>
- [L160](../../../native/hots-loader/cli/src/cache.rs#L160) <code>pub fn LinkOrderInfo::uncertain_count(&amp;self) -&gt; usize</code>
- [L239](../../../native/hots-loader/cli/src/cache.rs#L239) <code>pub fn Pack::new() -&gt; Self</code>
- [L245](../../../native/hots-loader/cli/src/cache.rs#L245) <code>pub fn Pack::insert(&amp;mut self, key: impl Into&lt;String&gt;, data: Vec&lt;u8&gt;)</code> Вызовы и конструкции <code>insert</code>
- [L249](../../../native/hots-loader/cli/src/cache.rs#L249) <code>pub fn Pack::insert_str(&amp;mut self, key: impl Into&lt;String&gt;, text: &amp;str)</code> Вызовы и конструкции <code>insert, as_bytes, to_vec</code>
- [L253](../../../native/hots-loader/cli/src/cache.rs#L253) <code>pub fn Pack::encode(&amp;self) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>sum, with_capacity, extend_from_slice, to_le_bytes, as_bytes</code>
- [L271](../../../native/hots-loader/cli/src/cache.rs#L271) <code>pub fn Pack::decode(bytes: &amp;[u8]) -&gt; LoadResult&lt;Self&gt;</code> Вызовы и конструкции <code>msg, from_le_bytes, try_into, saturating_sub, take, from_utf8</code>
- [L305](../../../native/hots-loader/cli/src/cache.rs#L305) <code>pub fn sha256_hex(bytes: &amp;[u8]) -&gt; String</code> Вызовы и конструкции <code>digest, with_capacity</code>
- [L314](../../../native/hots-loader/cli/src/cache.rs#L314) <code>fn hash_bytes(hasher: &amp;mut Sha256, tag: &amp;str, bytes: &amp;[u8])</code> Вызовы и конструкции <code>update, to_le_bytes, as_bytes</code>
- [L321](../../../native/hots-loader/cli/src/cache.rs#L321) <code>fn collect_tree(dir: &amp;Path, root: &amp;Path, out: &amp;mut Vec&lt;(String, PathBuf)&gt;) -&gt; LoadResult&lt;()&gt;</code> Вызовы и конструкции <code>read_dir, map_err, path, is_dir, collect_tree, strip_prefix</code>
- [L340](../../../native/hots-loader/cli/src/cache.rs#L340) <code>fn hash_tree(hasher: &amp;mut Sha256, dir: &amp;Path) -&gt; LoadResult&lt;()&gt;</code> Вызовы и конструкции <code>hash_bytes, is_dir, collect_tree, sort_by, cmp, read</code>
- [L369](../../../native/hots-loader/cli/src/cache.rs#L369) <code>pub fn cache_key(inputs: &amp;KeyInputs&lt;&#x27;_&gt;) -&gt; LoadResult&lt;String&gt;</code> Вызовы и конструкции <code>hash_bytes, to_string, as_bytes, to_string_lossy, replace, join</code>
- [L458](../../../native/hots-loader/cli/src/cache.rs#L458) <code>fn KnownLengthsScanner::write_str(&amp;mut self, chunk: &amp;str) -&gt; fmt::Result</code> Вызовы и конструкции <code>push_str, find, clear, drain</code>
- [L489](../../../native/hots-loader/cli/src/cache.rs#L489) <code>fn debug_known_lengths(order: &amp;CatalogLinkOrder) -&gt; Option&lt;BTreeMap&lt;u8, usize&gt;&gt;</code> Вызовы и конструкции <code>trim, is_empty, split, next, insert</code>
- [L506](../../../native/hots-loader/cli/src/cache.rs#L506) <code>fn xml_attr_escape(value: &amp;str) -&gt; LoadResult&lt;String&gt;</code> Вызовы и конструкции <code>with_capacity, chars, push_str, msg</code>
- [L530](../../../native/hots-loader/cli/src/cache.rs#L530) <code>fn valid_xml_name(name: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>chars, next, is_ascii_alphabetic, all, is_ascii_alphanumeric</code>
- [L539](../../../native/hots-loader/cli/src/cache.rs#L539) <code>fn uncertain_marker_id(reason: &amp;str, catalog: usize) -&gt; String</code> Вызовы и конструкции <code>strip_prefix, strip_suffix, starts_with, is_empty</code>
- [L555](../../../native/hots-loader/cli/src/cache.rs#L555) <code>pub fn canonical_link_order_xml(order: &amp;CatalogLinkOrder) -&gt; LoadResult&lt;(String, LinkOrderInfo)&gt;</code> Build a compact XML document that makes &#96;CatalogLinkBuilder&#96; recreate the same links, token maps, uncertain flags and known lengths in a fraction of the time needed to parse all installed module XMLs. · Вызовы и конструкции <code>dump, msg, debug_known_lengths, unwrap_or_default, enumerate, infer_known_len</code>
- [L669](../../../native/hots-loader/cli/src/cache.rs#L669) <code>fn infer_known_len(links: &amp;[std::sync::Arc&lt;str&gt;], reason: &amp;str) -&gt; usize</code> Вызовы и конструкции <code>rsplit, next, strip_suffix, position</code>
- [L682](../../../native/hots-loader/cli/src/cache.rs#L682) <code>pub fn load_order_from_canonical_xml(xml: &amp;str) -&gt; LoadResult&lt;CatalogLinkOrder&gt;</code> Вызовы и конструкции <code>insert, load_mod, map_err, msg, finish</code>
- [L692](../../../native/hots-loader/cli/src/cache.rs#L692) <code>pub fn verify_canonical_order( original: &amp;CatalogLinkOrder, rebuilt: &amp;CatalogLinkOrder, info: &amp;mut LinkOrderInfo, ) -&gt; LoadResult&lt;()&gt;</code> Вызовы и конструкции <code>dump, msg, zip, enumerate, is_some, links</code>
- [L766](../../../native/hots-loader/cli/src/cache.rs#L766) <code>pub fn encode_ai_trees(trees: &amp;BTreeMap&lt;String, Blob&gt;) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>sum, with_capacity, extend_from_slice, to_le_bytes, as_bytes, bytes</code>
- [L782](../../../native/hots-loader/cli/src/cache.rs#L782) <code>pub fn decode_ai_trees(bytes: &amp;[u8]) -&gt; LoadResult&lt;BTreeMap&lt;String, Blob&gt;&gt;</code> Вызовы и конструкции <code>msg, from_le_bytes, try_into, saturating_sub, take, from_utf8</code>
- [L810](../../../native/hots-loader/cli/src/cache.rs#L810) <code>pub fn collect_galaxy_roots(roots: &amp;[PathBuf]) -&gt; LoadResult&lt;Vec&lt;GalaxyRootEntry&gt;&gt;</code> Collect the files of each Galaxy source root for packing. · Вызовы и конструкции <code>enumerate, is_dir, collect_tree, sort_by, cmp, metadata</code>
- [L834](../../../native/hots-loader/cli/src/cache.rs#L834) <code>pub fn add_galaxy_roots_to_pack( pack: &amp;mut Pack, roots: &amp;[PathBuf], entries: &amp;[GalaxyRootEntry], ) -&gt; LoadResult&lt;()&gt;</code> Вызовы и конструкции <code>zip, join, read, map_err, insert</code>
- [L851](../../../native/hots-loader/cli/src/cache.rs#L851) <code>pub fn materialize_galaxy( entry_dir: &amp;Path, manifest: &amp;CacheManifest, pack: &amp;Pack, ) -&gt; LoadResult&lt;(Vec&lt;PathBuf&gt;, PathBuf, Option&lt;PathBuf&gt;)&gt;</code> Materialize cached Galaxy roots and the ABI JSON into the entry directory, returning paths for &#96;CatalogAssets&#96;. · Вызовы и конструкции <code>join, metadata, ok_or_else, msg, parent, create_dir_all</code>
- [L909](../../../native/hots-loader/cli/src/cache.rs#L909) <code>pub fn write_atomic(path: &amp;Path, bytes: &amp;[u8]) -&gt; LoadResult&lt;()&gt;</code> Вызовы и конструкции <code>parent, create_dir_all, map_err, with_extension, extension, to_str</code>
- [L928](../../../native/hots-loader/cli/src/cache.rs#L928) <code>pub fn write_cache_entry( entry_dir: &amp;Path, manifest: &amp;CacheManifest, pack: &amp;Pack, ) -&gt; LoadResult&lt;()&gt;</code> Вызовы и конструкции <code>create_dir_all, map_err, encode, join, write_atomic, sha256_hex</code>
- [L951](../../../native/hots-loader/cli/src/cache.rs#L951) <code>pub fn read_cache_entry( entry_dir: &amp;Path, expected_key: &amp;str, ) -&gt; LoadResult&lt;Option&lt;(CacheManifest, Pack)&gt;&gt;</code> Вызовы и конструкции <code>join, is_file, read, map_err, from_slice, sha256_hex</code>
- [L982](../../../native/hots-loader/cli/src/cache.rs#L982) <code>pub fn link_order_from_assets(assets: &amp;CatalogAssets) -&gt; LoadResult&lt;&amp;CatalogLinkOrder&gt;</code> Вызовы и конструкции <code>ok_or_else, msg</code>

## [native/hots-loader/cli/src/hsim.rs](../../../native/hots-loader/cli/src/hsim.rs)

&#96;.hsim&#96; writer matching the Base98785 host stream format.

Типы и модули <code>Frame, HsimWriter</code>

- [L41](../../../native/hots-loader/cli/src/hsim.rs#L41) <code>pub fn Frame::loop_index(&amp;self) -&gt; u32</code>
- [L45](../../../native/hots-loader/cli/src/hsim.rs#L45) <code>pub fn Frame::unit_count(&amp;self) -&gt; usize</code>
- [L49](../../../native/hots-loader/cli/src/hsim.rs#L49) <code>pub fn Frame::encoded_len(&amp;self) -&gt; usize</code>
- [L64](../../../native/hots-loader/cli/src/hsim.rs#L64) <code>pub fn HsimWriter&lt;W&gt;::new(mut out: W, variant: u32) -&gt; io::Result&lt;Self&gt;</code> Вызовы и конструкции <code>write_all, to_le_bytes</code>
- [L79](../../../native/hots-loader/cli/src/hsim.rs#L79) <code>pub fn HsimWriter&lt;W&gt;::variant(&amp;self) -&gt; u32</code>
- [L83](../../../native/hots-loader/cli/src/hsim.rs#L83) <code>pub fn HsimWriter&lt;W&gt;::frames_written(&amp;self) -&gt; u64</code>
- [L87](../../../native/hots-loader/cli/src/hsim.rs#L87) <code>pub fn HsimWriter&lt;W&gt;::last_time(&amp;self) -&gt; u32</code>
- [L91](../../../native/hots-loader/cli/src/hsim.rs#L91) <code>pub fn HsimWriter&lt;W&gt;::set_end_reason(&amp;mut self, reason: u32)</code>
- [L95](../../../native/hots-loader/cli/src/hsim.rs#L95) <code>pub fn HsimWriter&lt;W&gt;::push_frame( &amp;mut self, time: u32, checksum: u32, flags: u32, units: &amp;[u8], ) -&gt; io::Result&lt;()&gt;</code> Вызовы и конструкции <code>write_all, to_le_bytes</code>
- [L126](../../../native/hots-loader/cli/src/hsim.rs#L126) <code>pub fn HsimWriter&lt;W&gt;::push_loop( &amp;mut self, loop_index: u32, checksum: u32, flags: u32, units: &amp;[u8], ) -&gt; io::Result&lt;()&gt;</code> Вызовы и конструкции <code>push_frame</code>
- [L136](../../../native/hots-loader/cli/src/hsim.rs#L136) <code>pub fn HsimWriter&lt;W&gt;::finish_with(&amp;mut self, time: u32, reason: u32) -&gt; io::Result&lt;()&gt;</code> Вызовы и конструкции <code>write_all, to_le_bytes, flush</code>
- [L148](../../../native/hots-loader/cli/src/hsim.rs#L148) <code>pub fn HsimWriter&lt;W&gt;::finish(&amp;mut self) -&gt; io::Result&lt;()&gt;</code> Вызовы и конструкции <code>finish_with</code>
- [L152](../../../native/hots-loader/cli/src/hsim.rs#L152) <code>pub fn HsimWriter&lt;W&gt;::into_inner(self) -&gt; W</code>
- [L158](../../../native/hots-loader/cli/src/hsim.rs#L158) <code>pub fn HsimWriter&lt;BufWriter&lt;File&gt;&gt;::create(path: impl AsRef&lt;Path&gt;, variant: u32) -&gt; io::Result&lt;Self&gt;</code> Вызовы и конструкции <code>create</code>
- [L165](../../../native/hots-loader/cli/src/hsim.rs#L165) <code>pub fn parse_header(bytes: &amp;[u8]) -&gt; LoadResult&lt;(u32, u32, u32)&gt;</code> Parse the 20-byte header of a &#96;.hsim&#96; stream. · Вызовы и конструкции <code>msg, from_le_bytes, try_into</code>
- [L177](../../../native/hots-loader/cli/src/hsim.rs#L177) <code>pub fn parse_frame(bytes: &amp;[u8], offset: usize) -&gt; LoadResult&lt;Option&lt;(Frame, usize)&gt;&gt;</code> Parse one frame at &#96;offset&#96;, returning the frame and the next offset. · Вызовы и конструкции <code>saturating_sub, from_le_bytes, try_into, checked_mul, ok_or_else, msg</code>

## [native/hots-loader/cli/src/lib.rs](../../../native/hots-loader/cli/src/lib.rs)

Clean Rust loader for HotS Base98785 replays.

Типы и модули <code>cache, hsim, LoadResult, LoaderError, MatchLoader, LoadedMatch, BlockerInfo, TickSummary, GalaxyRunSummary, CrcComparison, HsimWriteOutcome, HsimStatusDocument</code>

- [L47](../../../native/hots-loader/cli/src/lib.rs#L47) <code>pub fn LoaderError::msg(message: impl Into&lt;String&gt;) -&gt; Self</code> Вызовы и конструкции <code>Message</code>
- [L51](../../../native/hots-loader/cli/src/lib.rs#L51) <code>pub fn LoaderError::io(path: impl AsRef&lt;Path&gt;, error: io::Error) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf, to_string</code>
- [L60](../../../native/hots-loader/cli/src/lib.rs#L60) <code>fn LoaderError::fmt(&amp;self, out: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>display, Message</code>
- [L72](../../../native/hots-loader/cli/src/lib.rs#L72) <code>fn LoaderError::from(error: io::Error) -&gt; Self</code> Вызовы и конструкции <code>to_string</code>
- [L81](../../../native/hots-loader/cli/src/lib.rs#L81) <code>fn LoaderError::from(error: serde_json::Error) -&gt; Self</code> Вызовы и конструкции <code>Message</code>
- [L86](../../../native/hots-loader/cli/src/lib.rs#L86) <code>fn absolutize(path: PathBuf) -&gt; PathBuf</code> Вызовы и конструкции <code>is_absolute, current_dir, join, components, as_os_str</code>
- [L107](../../../native/hots-loader/cli/src/lib.rs#L107) <code>fn boxed_error(context: impl fmt::Display, error: Box&lt;dyn Error&gt;) -&gt; LoaderError</code> Вызовы и конструкции <code>msg</code>
- [L113](../../../native/hots-loader/cli/src/lib.rs#L113) <code>fn run_on_big_stack&lt;T: Send&gt;( f: impl FnOnce() -&gt; LoadResult&lt;T&gt; + Send, ) -&gt; LoadResult&lt;T&gt;</code> Вызовы и конструкции <code>scope, name, stack_size, spawn_scoped, map_err, msg</code>
- [L149](../../../native/hots-loader/cli/src/lib.rs#L149) <code>pub fn MatchLoader::new(replay: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L170](../../../native/hots-loader/cli/src/lib.rs#L170) <code>pub fn MatchLoader::with_cache_dir(mut self, dir: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L175](../../../native/hots-loader/cli/src/lib.rs#L175) <code>pub fn MatchLoader::without_cache(mut self) -&gt; Self</code>
- [L180](../../../native/hots-loader/cli/src/lib.rs#L180) <code>pub fn MatchLoader::with_install_metadata(mut self, dir: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L185](../../../native/hots-loader/cli/src/lib.rs#L185) <code>pub fn MatchLoader::with_install_build_key(mut self, key: impl Into&lt;String&gt;) -&gt; Self</code>
- [L190](../../../native/hots-loader/cli/src/lib.rs#L190) <code>pub fn MatchLoader::with_schema(mut self, schema: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L195](../../../native/hots-loader/cli/src/lib.rs#L195) <code>pub fn MatchLoader::with_fixture(mut self, fixture: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L200](../../../native/hots-loader/cli/src/lib.rs#L200) <code>pub fn MatchLoader::with_catalog(mut self, catalog: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L205](../../../native/hots-loader/cli/src/lib.rs#L205) <code>pub fn MatchLoader::with_core_unit_catalog(mut self, catalog: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L210](../../../native/hots-loader/cli/src/lib.rs#L210) <code>pub fn MatchLoader::with_user_data(mut self, path: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L215](../../../native/hots-loader/cli/src/lib.rs#L215) <code>pub fn MatchLoader::with_galaxy_root(mut self, root: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L220](../../../native/hots-loader/cli/src/lib.rs#L220) <code>pub fn MatchLoader::with_native_index(mut self, path: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L225](../../../native/hots-loader/cli/src/lib.rs#L225) <code>pub fn MatchLoader::with_mod_includes(mut self, includes: impl AsRef&lt;Path&gt;, root: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L230](../../../native/hots-loader/cli/src/lib.rs#L230) <code>pub fn MatchLoader::with_soundtrack_links(mut self, path: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L235](../../../native/hots-loader/cli/src/lib.rs#L235) <code>pub fn MatchLoader::with_game_exe(mut self, path: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L240](../../../native/hots-loader/cli/src/lib.rs#L240) <code>pub fn MatchLoader::with_replay_cache_dir(mut self, dir: impl AsRef&lt;Path&gt;) -&gt; Self</code> Вызовы и конструкции <code>to_path_buf</code>
- [L245](../../../native/hots-loader/cli/src/lib.rs#L245) <code>fn MatchLoader::base_assets(&amp;self) -&gt; LoadResult&lt;CatalogAssets&gt;</code> Вызовы и конструкции <code>unwrap_or_else, repo_root, join, file_stem, to_str, unwrap_or</code>
- [L324](../../../native/hots-loader/cli/src/lib.rs#L324) <code>pub fn MatchLoader::load(&amp;self) -&gt; LoadResult&lt;LoadedMatch&gt;</code> Вызовы и конструкции <code>now, unwrap_or_else, open, as_deref, map_err, boxed_error</code>
- [L647](../../../native/hots-loader/cli/src/lib.rs#L647) <code>pub fn LoadedMatch::metadata(&amp;self) -&gt; &amp;MatchMetadata</code>
- [L651](../../../native/hots-loader/cli/src/lib.rs#L651) <code>pub fn LoadedMatch::replay(&amp;self) -&gt; &amp;StormReplay</code>
- [L655](../../../native/hots-loader/cli/src/lib.rs#L655) <code>pub fn LoadedMatch::startup(&amp;self) -&gt; &amp;StartupBuild</code>
- [L659](../../../native/hots-loader/cli/src/lib.rs#L659) <code>pub fn LoadedMatch::abi(&amp;self) -&gt; &amp;Abi</code>
- [L663](../../../native/hots-loader/cli/src/lib.rs#L663) <code>pub fn LoadedMatch::crc_words(&amp;self) -&gt; &amp;[CrcWordStatus]</code>
- [L670](../../../native/hots-loader/cli/src/lib.rs#L670) <code>pub fn LoadedMatch::run_partial_ticks(&amp;self, through_loop: u32) -&gt; LoadResult&lt;GalaxyRunResult&gt;</code> Run the Galaxy map script and the implemented partial tick loop through &#96;through_loop&#96; inclusive. Runs on a dedicated 64 MB stack because the native model recurses deeply at loop 0-2. · Вызовы и конструкции <code>run_on_big_stack, run_partial_ticks, map_err, boxed_error</code>
- [L682](../../../native/hots-loader/cli/src/lib.rs#L682) <code>pub fn LoadedMatch::blockers(&amp;self) -&gt; Vec&lt;BlockerInfo&gt;</code> Вызовы и конструкции <code>unwrap_or_default</code>
- [L724](../../../native/hots-loader/cli/src/lib.rs#L724) <code>pub fn LoadedMatch::tick_summaries(&amp;self, run: &amp;GalaxyRunResult) -&gt; Vec&lt;TickSummary&gt;</code>
- [L731](../../../native/hots-loader/cli/src/lib.rs#L731) <code>pub fn LoadedMatch::run_summary(&amp;self, run: &amp;GalaxyRunResult) -&gt; GalaxyRunSummary</code> Вызовы и конструкции <code>from_run</code>
- [L752](../../../native/hots-loader/cli/src/lib.rs#L752) <code>pub fn TickSummary::from_tick_value(tick: &amp;Value) -&gt; Self</code> Вызовы и конструкции <code>as_u64, unwrap_or, as_object, filter_map, unwrap_or_default</code>
- [L786](../../../native/hots-loader/cli/src/lib.rs#L786) <code>pub fn GalaxyRunSummary::from_run(run: &amp;GalaxyRunResult) -&gt; Self</code>
- [L812](../../../native/hots-loader/cli/src/lib.rs#L812) <code>pub fn compare_tick_to_xray_line(tick: &amp;Value, line: &amp;str, reference: &amp;str) -&gt; LoadResult&lt;CrcComparison&gt;</code> Compare a &#96;partial_tick_state&#96; (or xray) tick JSON with one xray JSONL line. · Вызовы и конструкции <code>from_str, as_object, ok_or_else, msg, as_array, from_str_radix</code>
- [L855](../../../native/hots-loader/cli/src/lib.rs#L855) <code>pub fn compare_tick_to_xray_file(tick: &amp;Value, path: impl AsRef&lt;Path&gt;) -&gt; LoadResult&lt;CrcComparison&gt;</code> Вызовы и конструкции <code>read_to_string, map_err, lines, next, ok_or_else, msg</code>
- [L901](../../../native/hots-loader/cli/src/lib.rs#L901) <code>pub fn write_hsim_or_status( out_path: impl AsRef&lt;Path&gt;, loaded: &amp;LoadedMatch, run: &amp;GalaxyRunResult, requested_through: u32, xray_reference: Option&lt;&amp;Path&gt;, ) -&gt; LoadResult&lt;HsimWriteOutcome&gt;</code> Write a full &#96;.hsim&#96; stream if the partial tick result carries complete 64-byte unit records. The current &#96;partial_tick_state&#96; does not, so this writes &#96;&lt;out&gt;.status.json&#96; with metadata, CRC summaries, timings and an explicit list of missing data; no frames are fabricated. · Вызовы и конструкции <code>find, as_u64, compare_tick_to_xray_file, display, to_string, filter_map</code>

## [native/hots-loader/cli/src/main.rs](../../../native/hots-loader/cli/src/main.rs)

Загрузка игровых ресурсов

Типы и модули <code>Cli</code>

- [L32](../../../native/hots-loader/cli/src/main.rs#L32) <code>fn Cli::parse() -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>args, skip, next, ok_or_else, as_str, path</code>
- [L129](../../../native/hots-loader/cli/src/main.rs#L129) <code>fn default_xray(replay: &amp;Path) -&gt; Option&lt;PathBuf&gt;</code> Вызовы и конструкции <code>file_name, to_string_lossy, to_ascii_lowercase, repo_root, join, contains</code>
- [L140](../../../native/hots-loader/cli/src/main.rs#L140) <code>fn run(cli: Cli) -&gt; Result&lt;(), bootstrap_replay::LoaderError&gt;</code> Вызовы и конструкции <code>with_cache_dir, without_cache, with_install_metadata, with_install_build_key, with_schema, with_fixture</code>
- [L399](../../../native/hots-loader/cli/src/main.rs#L399) <code>fn main()</code> Вызовы и конструкции <code>parse, exit, name, stack_size, spawn, run</code>

## [native/hots-loader/cli/tests/cache_hsim.rs](../../../native/hots-loader/cli/tests/cache_hsim.rs)

Загрузка игровых ресурсов

- [L13](../../../native/hots-loader/cli/tests/cache_hsim.rs#L13) <code>fn pack_roundtrip_preserves_entries()</code> Вызовы и конструкции <code>insert, insert_str, encode, decode, expect, to_vec</code>
- [L30](../../../native/hots-loader/cli/tests/cache_hsim.rs#L30) <code>fn ai_tree_pack_roundtrip()</code> Вызовы и конструкции <code>insert, from_vec, encode_ai_trees, decode_ai_trees, expect, bytes</code>
- [L43](../../../native/hots-loader/cli/tests/cache_hsim.rs#L43) <code>fn hsim_writer_layout_and_fend()</code> Вызовы и конструкции <code>push_frame, push_loop, set_end_reason, finish, into_inner, let</code>
- [L80](../../../native/hots-loader/cli/tests/cache_hsim.rs#L80) <code>fn hsim_writer_matches_real_ref_prefix_when_available()</code> Вызовы и конструкции <code>repo_root, join, is_file, display, open, read_exact</code>

## [native/hots-loader/cli/tests/real_replays.rs](../../../native/hots-loader/cli/tests/real_replays.rs)

Загрузка игровых ресурсов

Типы и модули <code>Expected</code>

- [L7](../../../native/hots-loader/cli/tests/real_replays.rs#L7) <code>fn repo_root() -&gt; PathBuf</code> Вызовы и конструкции <code>repo_root</code>
- [L11](../../../native/hots-loader/cli/tests/real_replays.rs#L11) <code>fn replay(name: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>repo_root, join</code>
- [L36](../../../native/hots-loader/cli/tests/real_replays.rs#L36) <code>fn check_loaded(expected: &amp;Expected, loaded: &amp;bootstrap_replay::LoadedMatch)</code> Вызовы и конструкции <code>metadata, filter, count, expect, blockers, is_empty</code>
- [L64](../../../native/hots-loader/cli/tests/real_replays.rs#L64) <code>fn load_or_populate(expected: &amp;Expected) -&gt; (bootstrap_replay::LoadedMatch, f64)</code> Вызовы и конструкции <code>replay, is_file, display, now, load, unwrap_or_else</code>
- [L79](../../../native/hots-loader/cli/tests/real_replays.rs#L79) <code>fn loads_real_join_and_eternal_metadata_from_cache()</code> Вызовы и конструкции <code>replay, is_file, display, let, load_or_populate, now</code>
- [L129](../../../native/hots-loader/cli/tests/real_replays.rs#L129) <code>fn cache_rerun_on_join_reports_hit_without_casc()</code> Вызовы и конструкции <code>replay, is_file, display, load, expect, check_loaded</code>
- [L157](../../../native/hots-loader/cli/tests/real_replays.rs#L157) <code>fn verify_ticks(expected: &amp;Expected, reference_name: &amp;str)</code> Вызовы и конструкции <code>replay, is_file, display, repo_root, join, load</code>
- [L234](../../../native/hots-loader/cli/tests/real_replays.rs#L234) <code>fn join_partial_ticks_match_xray_61_of_68()</code> Вызовы и конструкции <code>verify_ticks</code>
- [L240](../../../native/hots-loader/cli/tests/real_replays.rs#L240) <code>fn eternal_partial_ticks_match_xray_61_of_68()</code> Вызовы и конструкции <code>verify_ticks</code>
- [L245](../../../native/hots-loader/cli/tests/real_replays.rs#L245) <code>fn crc_status_contract()</code> Вызовы и конструкции <code>crc_words_status, filter, as_str, contains</code>

## [native/hots-loader/hsim/Cargo.toml](../../../native/hots-loader/hsim/Cargo.toml)

Состав пакета, зависимости и параметры Cargo


## [native/hots-loader/hsim/src/hsim.rs](../../../native/hots-loader/hsim/src/hsim.rs)

&#96;.hsim&#96; wire format: header, &#96;FSIM&#96; frames, 64-byte unit records, &#96;FEND&#96; trailer.

Типы и модули <code>HsimError, UnitRecord, HsimHeader, Frame, EndRecord, HsimRecord, HsimWriter, HsimReader, tests</code>

- [L31](../../../native/hots-loader/hsim/src/hsim.rs#L31) <code>fn HsimError::fmt(&amp;self, f: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>Format</code>
- [L42](../../../native/hots-loader/hsim/src/hsim.rs#L42) <code>fn HsimError::from(error: io::Error) -&gt; Self</code>
- [L92](../../../native/hots-loader/hsim/src/hsim.rs#L92) <code>fn u16_at(bytes: &amp;[u8], at: usize) -&gt; u16</code> Вызовы и конструкции <code>from_le_bytes</code>
- [L96](../../../native/hots-loader/hsim/src/hsim.rs#L96) <code>fn u32_at(bytes: &amp;[u8], at: usize) -&gt; u32</code> Вызовы и конструкции <code>from_le_bytes, try_into</code>
- [L100](../../../native/hots-loader/hsim/src/hsim.rs#L100) <code>fn i32_at(bytes: &amp;[u8], at: usize) -&gt; i32</code> Вызовы и конструкции <code>from_le_bytes, try_into</code>
- [L107](../../../native/hots-loader/hsim/src/hsim.rs#L107) <code>pub fn UnitRecord::from_bytes(bytes: &amp;[u8; UNIT_RECORD_SIZE]) -&gt; Self</code> Вызовы и конструкции <code>u16_at, u32_at, i32_at</code>
- [L132](../../../native/hots-loader/hsim/src/hsim.rs#L132) <code>pub fn UnitRecord::from_slice(bytes: &amp;[u8]) -&gt; Result&lt;Self, HsimError&gt;</code> Вызовы и конструкции <code>try_into, map_err, Format, from_bytes</code>
- [L142](../../../native/hots-loader/hsim/src/hsim.rs#L142) <code>pub fn UnitRecord::to_bytes(&amp;self) -&gt; [u8; UNIT_RECORD_SIZE]</code> Вызовы и конструкции <code>copy_from_slice, to_le_bytes</code>
- [L168](../../../native/hots-loader/hsim/src/hsim.rs#L168) <code>pub fn UnitRecord::decode_all(bytes: &amp;[u8]) -&gt; Result&lt;Vec&lt;Self&gt;, HsimError&gt;</code> Decodes a raw units blob; errors when its length is not a multiple of 64. · Вызовы и конструкции <code>Format, chunks_exact, from_bytes, try_into</code>
- [L181](../../../native/hots-loader/hsim/src/hsim.rs#L181) <code>pub fn UnitRecord::encode_all(records: &amp;[Self]) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>with_capacity, extend_from_slice, to_bytes</code>
- [L198](../../../native/hots-loader/hsim/src/hsim.rs#L198) <code>pub fn HsimHeader::new(variant: u32) -&gt; Self</code>
- [L206](../../../native/hots-loader/hsim/src/hsim.rs#L206) <code>pub fn HsimHeader::to_bytes(&amp;self) -&gt; [u8; HSIM_HEADER_SIZE]</code> Вызовы и конструкции <code>copy_from_slice, to_le_bytes</code>
- [L215](../../../native/hots-loader/hsim/src/hsim.rs#L215) <code>pub fn HsimHeader::from_bytes(bytes: &amp;[u8; HSIM_HEADER_SIZE]) -&gt; Result&lt;Self, HsimError&gt;</code> Вызовы и конструкции <code>Format, u32_at</code>
- [L252](../../../native/hots-loader/hsim/src/hsim.rs#L252) <code>pub fn Frame::loop_index(&amp;self) -&gt; u32</code>
- [L256](../../../native/hots-loader/hsim/src/hsim.rs#L256) <code>pub fn Frame::desync(&amp;self) -&gt; bool</code>
- [L260](../../../native/hots-loader/hsim/src/hsim.rs#L260) <code>pub fn Frame::unit_count(&amp;self) -&gt; usize</code>
- [L264](../../../native/hots-loader/hsim/src/hsim.rs#L264) <code>pub fn Frame::units_bytes(&amp;self) -&gt; &amp;[u8]</code>
- [L268](../../../native/hots-loader/hsim/src/hsim.rs#L268) <code>pub fn Frame::records(&amp;self) -&gt; Result&lt;Vec&lt;UnitRecord&gt;, HsimError&gt;</code> Вызовы и конструкции <code>decode_all</code>
- [L280](../../../native/hots-loader/hsim/src/hsim.rs#L280) <code>pub fn EndRecord::loop_index(&amp;self) -&gt; u32</code>
- [L302](../../../native/hots-loader/hsim/src/hsim.rs#L302) <code>pub fn HsimWriter&lt;W&gt;::new(mut out: W, variant: u32) -&gt; io::Result&lt;Self&gt;</code> Вызовы и конструкции <code>write_all, to_bytes</code>
- [L315](../../../native/hots-loader/hsim/src/hsim.rs#L315) <code>pub fn HsimWriter&lt;W&gt;::variant(&amp;self) -&gt; u32</code>
- [L319](../../../native/hots-loader/hsim/src/hsim.rs#L319) <code>pub fn HsimWriter&lt;W&gt;::frames_written(&amp;self) -&gt; u64</code>
- [L323](../../../native/hots-loader/hsim/src/hsim.rs#L323) <code>pub fn HsimWriter&lt;W&gt;::last_time(&amp;self) -&gt; u32</code>
- [L327](../../../native/hots-loader/hsim/src/hsim.rs#L327) <code>pub fn HsimWriter&lt;W&gt;::is_finished(&amp;self) -&gt; bool</code>
- [L331](../../../native/hots-loader/hsim/src/hsim.rs#L331) <code>pub fn HsimWriter&lt;W&gt;::set_end_reason(&amp;mut self, reason: u32)</code>
- [L337](../../../native/hots-loader/hsim/src/hsim.rs#L337) <code>pub fn HsimWriter&lt;W&gt;::push_frame( &amp;mut self, time: u32, checksum: u32, flags: u32, units_bytes: &amp;[u8], ) -&gt; io::Result&lt;()&gt;</code> Appends one &#96;FSIM&#96; frame. &#96;time&#96; is written verbatim as the game time (&#96;loop &lt;&lt; 8&#96;). &#96;units_bytes&#96; must be a whole number of 64-byte records; it is written verbatim. · Вызовы и конструкции <code>try_from, map_err, copy_from_slice, to_le_bytes, write_all</code>
- [L379](../../../native/hots-loader/hsim/src/hsim.rs#L379) <code>pub fn HsimWriter&lt;W&gt;::push_loop( &amp;mut self, loop_index: u32, checksum: u32, flags: u32, units_bytes: &amp;[u8], ) -&gt; io::Result&lt;()&gt;</code> Convenience for callers that index frames by loop; stores &#96;loop_index &lt;&lt; 8&#96;. · Вызовы и конструкции <code>push_frame</code>
- [L389](../../../native/hots-loader/hsim/src/hsim.rs#L389) <code>pub fn HsimWriter&lt;W&gt;::push_frame_records( &amp;mut self, time: u32, checksum: u32, flags: u32, records: &amp;[UnitRecord], ) -&gt; io::Result&lt;()&gt;</code> Вызовы и конструкции <code>encode_all, push_frame</code>
- [L401](../../../native/hots-loader/hsim/src/hsim.rs#L401) <code>pub fn HsimWriter&lt;W&gt;::finish(&amp;mut self) -&gt; io::Result&lt;()&gt;</code> Writes &#96;FEND&#96; with the last frame time and the configured end reason (default 0). · Вызовы и конструкции <code>finish_with</code>
- [L408](../../../native/hots-loader/hsim/src/hsim.rs#L408) <code>pub fn HsimWriter&lt;W&gt;::finish_with(&amp;mut self, time: u32, reason: u32) -&gt; io::Result&lt;()&gt;</code> Writes &#96;FEND&#96; with an explicit end game time and reason (0 replay ended, 1 tick limit, 2 error). · Вызовы и конструкции <code>copy_from_slice, to_le_bytes, write_all, flush</code>
- [L425](../../../native/hots-loader/hsim/src/hsim.rs#L425) <code>pub fn HsimWriter&lt;W&gt;::into_inner(self) -&gt; W</code>
- [L431](../../../native/hots-loader/hsim/src/hsim.rs#L431) <code>pub fn HsimWriter&lt;BufWriter&lt;File&gt;&gt;::create(path: impl AsRef&lt;Path&gt;, variant: u32) -&gt; io::Result&lt;Self&gt;</code> Вызовы и конструкции <code>create</code>
- [L445](../../../native/hots-loader/hsim/src/hsim.rs#L445) <code>fn read_up_to&lt;R: Read&gt;(reader: &amp;mut R, buf: &amp;mut [u8]) -&gt; io::Result&lt;usize&gt;</code> Вызовы и конструкции <code>read, kind</code>
- [L458](../../../native/hots-loader/hsim/src/hsim.rs#L458) <code>fn read_full&lt;R: Read&gt;(reader: &amp;mut R, buf: &amp;mut [u8], what: &amp;str) -&gt; Result&lt;(), HsimError&gt;</code> Вызовы и конструкции <code>read_up_to, Format</code>
- [L471](../../../native/hots-loader/hsim/src/hsim.rs#L471) <code>pub fn HsimReader&lt;R&gt;::new(reader: R) -&gt; Result&lt;Self, HsimError&gt;</code> Вызовы и конструкции <code>read_full, from_bytes</code>
- [L484](../../../native/hots-loader/hsim/src/hsim.rs#L484) <code>pub fn HsimReader&lt;R&gt;::header(&amp;self) -&gt; HsimHeader</code>
- [L488](../../../native/hots-loader/hsim/src/hsim.rs#L488) <code>pub fn HsimReader&lt;R&gt;::end_record(&amp;self) -&gt; Option&lt;EndRecord&gt;</code>
- [L492](../../../native/hots-loader/hsim/src/hsim.rs#L492) <code>pub fn HsimReader&lt;R&gt;::is_finished(&amp;self) -&gt; bool</code>
- [L498](../../../native/hots-loader/hsim/src/hsim.rs#L498) <code>pub fn HsimReader&lt;R&gt;::next_record(&amp;mut self) -&gt; Result&lt;Option&lt;HsimRecord&gt;, HsimError&gt;</code> Returns the next &#96;Frame&#96; or &#96;End&#96; record. Clean EOF after the last complete frame is allowed (the reference &#96;.hsim&#96; files end without &#96;FEND&#96;); partial records are errors. · Вызовы и конструкции <code>read_up_to, Format, from_le_bytes, read_full, u32_at, try_from</code>
- [L555](../../../native/hots-loader/hsim/src/hsim.rs#L555) <code>pub fn HsimReader&lt;R&gt;::next_frame(&amp;mut self) -&gt; Result&lt;Option&lt;Frame&gt;, HsimError&gt;</code> Convenience wrapper returning frames only; stops after &#96;End&#96;/EOF. · Вызовы и конструкции <code>next_record, Frame, End</code>
- [L562](../../../native/hots-loader/hsim/src/hsim.rs#L562) <code>pub fn HsimReader&lt;R&gt;::into_inner(self) -&gt; BufReader&lt;R&gt;</code>
- [L568](../../../native/hots-loader/hsim/src/hsim.rs#L568) <code>pub fn HsimReader&lt;File&gt;::open(path: impl AsRef&lt;Path&gt;) -&gt; Result&lt;Self, HsimError&gt;</code> Вызовы и конструкции <code>open</code>
- [L577](../../../native/hots-loader/hsim/src/hsim.rs#L577) <code>fn sample_record(seed: i32) -&gt; UnitRecord</code>
- [L603](../../../native/hots-loader/hsim/src/hsim.rs#L603) <code>fn unit_record_layout_and_roundtrip()</code> Вызовы и конструкции <code>sample_record, to_bytes, to_le_bytes, from_bytes, from_slice, is_err</code>
- [L623](../../../native/hots-loader/hsim/src/hsim.rs#L623) <code>fn writer_layout_matches_spec_and_reader_roundtrips()</code> Вызовы и конструкции <code>sample_record, to_bytes, to_vec, encode_all, push_frame, finish_with</code>
- [L701](../../../native/hots-loader/hsim/src/hsim.rs#L701) <code>fn writer_checks_units_length_and_finish_once()</code> Вызовы и конструкции <code>push_frame, unwrap_err, kind, set_end_reason, finish, is_finished</code>
- [L723](../../../native/hots-loader/hsim/src/hsim.rs#L723) <code>fn reader_accepts_stream_without_fend_and_rejects_truncation()</code> Вызовы и конструкции <code>to_bytes, to_vec, extend_from_slice, to_le_bytes, next_frame, is_none</code>

## [native/hots-loader/hsim/src/lib.rs](../../../native/hots-loader/hsim/src/lib.rs)

Clean Rust reader/writer for the &#96;.hsim&#96; simulation stream (HotS Base98785).

Типы и модули <code>hsim</code>


## [native/hots-loader/tick/Cargo.toml](../../../native/hots-loader/tick/Cargo.toml)

Состав пакета, зависимости и параметры Cargo


## [native/hots-loader/tick/src/bin/loader_tick.rs](../../../native/hots-loader/tick/src/bin/loader_tick.rs)

Загрузка игровых ресурсов

- [L5](../../../native/hots-loader/tick/src/bin/loader_tick.rs#L5) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, default_replay_path, next, as_str, ok_or</code>
- [L154](../../../native/hots-loader/tick/src/bin/loader_tick.rs#L154) <code>fn main()</code> Вызовы и конструкции <code>stack_size, spawn, run, exit, expect, join</code>

## [native/hots-loader/tick/src/hsim.rs](../../../native/hots-loader/tick/src/hsim.rs)

Rebuild &#96;.hsim&#96; frames from pure-world tick snapshots and fold the

Типы и модули <code>PendingLoopZero, FrameOutput, HsimBuild, TypeMap</code>

- [L34](../../../native/hots-loader/tick/src/hsim.rs#L34) <code>fn parse_game_sync(value: &amp;Value) -&gt; Option&lt;GameObjectSync&gt;</code> Вызовы и конструкции <code>try_from, as_u64</code>
- [L44](../../../native/hots-loader/tick/src/hsim.rs#L44) <code>fn game_sync_from_tick(tick: &amp;Value) -&gt; Option&lt;GameObjectSync&gt;</code> Вызовы и конструкции <code>as_array, as_u64, word</code>
- [L56](../../../native/hots-loader/tick/src/hsim.rs#L56) <code>fn replay_messages(probe: &amp;Probe) -&gt; Result&lt;(Vec&lt;ReplayMessage&gt;, BTreeMap&lt;u32, Vec&lt;ReplayMessage&gt;&gt;), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>game_ticks, replay_message, insert</code>
- [L76](../../../native/hots-loader/tick/src/hsim.rs#L76) <code>fn checksum_series( startup: &amp;ClientSync, initial_game: &amp;GameObjectSync, loop_zero: &amp;[ReplayMessage], by_loop: &amp;BTreeMap&lt;u32, Vec&lt;ReplayMessage&gt;&gt;, ticks: &amp;[Value], pending_loop_zero: PendingLoopZero, ) -&gt; Vec&lt;(u32, Result&lt;u32, String&gt;)&gt;</code> Вызовы и конструкции <code>to_vec, playback, as_u64, game_sync_from_tick, unwrap_or, frame</code>
- [L116](../../../native/hots-loader/tick/src/hsim.rs#L116) <code>pub fn TypeMap::load(path: &amp;Path) -&gt; Result&lt;Self, Box&lt;dyn std::error::Error&gt;&gt;</code> Load a &#96;snapshot_host&#96;/&#96;replay_simulate&#96; &#96;*.hsim.types.json&#96; table (&#96;{&quot;id&quot;: &quot;unitTypeCatalogName&quot;}&#96;) and invert it by name. · Вызовы и конструкции <code>from_slice, read, entry, or_insert</code>
- [L127](../../../native/hots-loader/tick/src/hsim.rs#L127) <code>pub fn TypeMap::id(&amp;self, name: &amp;str) -&gt; Option&lt;u32&gt;</code> Вызовы и конструкции <code>copied</code>
- [L132](../../../native/hots-loader/tick/src/hsim.rs#L132) <code>fn unit_record(unit: &amp;HsimUnit, types: Option&lt;&amp;TypeMap&gt;) -&gt; UnitRecord</code> Вызовы и конструкции <code>map_or, unwrap_or</code>
- [L163](../../../native/hots-loader/tick/src/hsim.rs#L163) <code>pub fn build_hsim( probe: &amp;Probe, types: Option&lt;&amp;TypeMap&gt;, pending_loop_zero: PendingLoopZero, seed_previous: Option&lt;u32&gt;, debug_checksums: bool, ) -&gt; Result&lt;HsimBuild, Box&lt;dyn std::error::Error&gt;&gt;</code> Build the &#96;.hsim&#96; stream from the collected tick snapshots. &#96;seed_previous&#96; is the frame-object checksum &#96;+0xa13c4&#96; already present before the first replay frame. A fresh &#96;ClientSync&#96; starts at &#96;0xFFFFFFFF&#96;; the &#96;w30longj&#96; snapshot carried a stale value (&#96;0x91870E51&#96;) from the host snapshot, so passing it reproduces the referen · Вызовы и конструкции <code>first, parse_game_sync, ok_or, let, replay_messages, unwrap_or</code>

## [native/hots-loader/tick/src/lib.rs](../../../native/hots-loader/tick/src/lib.rs)

The clean loader: a match of HotS Base98785 from its replay, map and catalogs, tick by tick, without a copy of the game&#x27;s

Типы и модули <code>hsim, Probe</code>

- [L14](../../../native/hots-loader/tick/src/lib.rs#L14) <code>pub fn default_schema_path() -&gt; PathBuf</code> Вызовы и конструкции <code>repo_root, join</code>
- [L18](../../../native/hots-loader/tick/src/lib.rs#L18) <code>pub fn default_replay_path(stem: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>repo_root, join</code>
- [L22](../../../native/hots-loader/tick/src/lib.rs#L22) <code>pub fn build_assets(bundle: &amp;MatchBundle) -&gt; Result&lt;CatalogAssets, Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>repo_root, join, from_fixture, is_dir, load_install_from_casc, prepend_install_dump</code>
- [L52](../../../native/hots-loader/tick/src/lib.rs#L52) <code>pub fn open_bundle(path: &amp;Path) -&gt; Result&lt;MatchBundle, Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>open, default_schema_path</code>
- [L61](../../../native/hots-loader/tick/src/lib.rs#L61) <code>pub fn run_bootstrap_probe( replay: &amp;Path, through: u32, listened: &amp;[u32], ) -&gt; Result&lt;Probe, Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>open_bundle, build_assets, build_startup_world, entry, or_insert, load_abi</code>
