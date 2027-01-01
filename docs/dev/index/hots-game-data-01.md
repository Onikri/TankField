# Каталог игровых объектов и зависимостей

[Все разделы](README.md)

## [native/hots-game-data/Cargo.toml](../../../native/hots-game-data/Cargo.toml)

a program for other computers: nothing is looked for in the folder it was built in


## [native/hots-game-data/build.rs](../../../native/hots-game-data/build.rs)

Каталог игровых объектов и зависимостей

- [L3](../../../native/hots-game-data/build.rs#L3) <code>fn main()</code> Вызовы и конструкции <code>var, as_deref, var_os, ancestors, nth, expect</code>

## [native/hots-game-data/src/bin/casc-query.rs](../../../native/hots-game-data/src/bin/casc-query.rs)

Каталог игровых объектов и зависимостей

- [L4](../../../native/hots-game-data/src/bin/casc-query.rs#L4) <code>fn main() -&gt; ExitCode</code> Вызовы и конструкции <code>run</code>
- [L14](../../../native/hots-game-data/src/bin/casc-query.rs#L14) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, is_empty, discover_installation, var_os, unwrap_or_else</code>

## [native/hots-game-data/src/bin/hots-casc-query.rs](../../../native/hots-game-data/src/bin/hots-casc-query.rs)

Каталог игровых объектов и зависимостей

- [L14](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L14) <code>fn main()</code> Вызовы и конструкции <code>exit</code>
- [L22](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L22) <code>fn main()</code> Вызовы и конструкции <code>run, exit</code>
- [L30](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L30) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, is_empty, any, print_help, take_option</code>
- [L91](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L91) <code>fn print_help()</code>
- [L124](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L124) <code>fn take_option(args: &amp;mut Vec&lt;String&gt;, name: &amp;str) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>position, remove</code>
- [L134](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L134) <code>fn option_value&lt;&#x27;a&gt;(args: &amp;&#x27;a [String], name: &amp;str) -&gt; Option&lt;&amp;&#x27;a str&gt;</code> Вызовы и конструкции <code>position</code>
- [L142](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L142) <code>fn option_usize(args: &amp;[String], name: &amp;str, default: usize) -&gt; Result&lt;usize, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>option_value, map_err</code>
- [L152](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L152) <code>fn default_cache_root() -&gt; PathBuf</code> Вызовы и конструкции <code>var_os, join, temp_dir</code>
- [L161](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L161) <code>fn command_info( install: &amp;GameInstall, casc: &amp;CascAssetStorage, cache_root: &amp;Path, ) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>root, display, build, catalog, index_path</code>
- [L176](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L176) <code>fn game_data_entries&lt;&#x27;a&gt;( casc: &amp;&#x27;a CascAssetStorage, ) -&gt; impl Iterator&lt;Item = &amp;&#x27;a hots_game_data::CatalogEntry&gt; + &#x27;a</code> Вызовы и конструкции <code>catalog, entries, filter, as_str, ends_with, contains</code>
- [L186](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L186) <code>fn command_paths(casc: &amp;CascAssetStorage, needle: &amp;str)</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, game_data_entries, is_empty, as_str, contains</code>
- [L196](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L196) <code>fn command_paths_all(casc: &amp;CascAssetStorage, needle: &amp;str)</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, catalog, entries, is_empty, as_str</code>
- [L206](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L206) <code>fn command_cat(casc: &amp;CascAssetStorage, path: &amp;str) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>open, from_utf8, bytes</code>
- [L215](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L215) <code>fn command_grep( casc: &amp;CascAssetStorage, needle: &amp;str, limit: usize, context: usize, ) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>to_ascii_lowercase, game_data_entries, open, from_utf8, bytes, contains</code>
- [L283](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L283) <code>fn command_record( casc: &amp;CascAssetStorage, id: &amp;str, class: Option&lt;&amp;str&gt;, limit: usize, ) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>to_ascii_lowercase, game_data_entries, open, from_utf8, bytes, contains</code>
- [L329](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L329) <code>fn extract_catalog_records&lt;&#x27;a&gt;(text: &amp;&#x27;a str, id: &amp;str, class: Option&lt;&amp;str&gt;) -&gt; Vec&lt;&amp;&#x27;a str&gt;</code> Вызовы и конструкции <code>to_ascii_lowercase, find, rfind, sort_unstable, dedup, as_bytes</code>
- [L388](../../../native/hots-game-data/src/bin/hots-casc-query.rs#L388) <code>fn command_export_search_area( casc: &amp;CascAssetStorage, output: &amp;Path, ) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>create_dir_all, game_data_entries, open, from_utf8, bytes, to_ascii_lowercase</code>

## [native/hots-game-data/src/bin/stormmap-probe.rs](../../../native/hots-game-data/src/bin/stormmap-probe.rs)

Каталог игровых объектов и зависимостей

- [L4](../../../native/hots-game-data/src/bin/stormmap-probe.rs#L4) <code>fn main() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>discover_installation, args, skip, next, unwrap_or_else, is_file</code>

## [native/hots-game-data/src/blob.rs](../../../native/hots-game-data/src/blob.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>BlobId, Blob, AssetPath, AssetPathError, AssetStorage, tests</code>

- [L8](../../../native/hots-game-data/src/blob.rs#L8) <code>fn BlobId::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code>
- [L23](../../../native/hots-game-data/src/blob.rs#L23) <code>pub fn Blob::from_vec(bytes: Vec&lt;u8&gt;) -&gt; Self</code> Вызовы и конструкции <code>BlobId, digest</code>
- [L31](../../../native/hots-game-data/src/blob.rs#L31) <code>pub fn Blob::id(&amp;self) -&gt; BlobId</code>
- [L34](../../../native/hots-game-data/src/blob.rs#L34) <code>pub fn Blob::bytes(&amp;self) -&gt; &amp;[u8]</code>
- [L37](../../../native/hots-game-data/src/blob.rs#L37) <code>pub fn Blob::shared_bytes(&amp;self) -&gt; Arc&lt;[u8]&gt;</code>
- [L40](../../../native/hots-game-data/src/blob.rs#L40) <code>pub fn Blob::len(&amp;self) -&gt; usize</code>
- [L43](../../../native/hots-game-data/src/blob.rs#L43) <code>pub fn Blob::is_empty(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_empty</code>
- [L47](../../../native/hots-game-data/src/blob.rs#L47) <code>pub(crate) fn Blob::from_shared(id: BlobId, bytes: Arc&lt;[u8]&gt;) -&gt; Self</code>
- [L55](../../../native/hots-game-data/src/blob.rs#L55) <code>pub(crate) fn Blob::from_casc_content_key(bytes: Vec&lt;u8&gt;, content_key: [u8; 16]) -&gt; Self</code> Builds a blob whose identity comes from CASC&#x27;s authored 128-bit content key. CASC has already content-addressed and verified this payload, so hashing every M3/DDS byte with SHA-256 again only adds a full CPU/memory pass during scene loading. · Вызовы и конструкции <code>copy_from_slice, into_iter, enumerate, BlobId</code>
- [L74](../../../native/hots-game-data/src/blob.rs#L74) <code>pub fn AssetPath::new(value: impl AsRef&lt;str&gt;) -&gt; Result&lt;Self, AssetPathError&gt;</code> Вызовы и конструкции <code>trim, replace, trim_start_matches, to_ascii_lowercase, is_empty, as_bytes</code>
- [L93](../../../native/hots-game-data/src/blob.rs#L93) <code>pub fn AssetPath::as_str(&amp;self) -&gt; &amp;str</code>
- [L96](../../../native/hots-game-data/src/blob.rs#L96) <code>pub fn AssetPath::casc_name(&amp;self) -&gt; String</code> Вызовы и конструкции <code>replace</code>
- [L102](../../../native/hots-game-data/src/blob.rs#L102) <code>fn AssetPath::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>write_str</code>
- [L108](../../../native/hots-game-data/src/blob.rs#L108) <code>fn AssetPath::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>write_str</code>
- [L121](../../../native/hots-game-data/src/blob.rs#L121) <code>fn AssetPathError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>write_str</code>
- [L134](../../../native/hots-game-data/src/blob.rs#L134) <code>fn open(&amp;self, path: &amp;AssetPath) -&gt; Result&lt;Blob, Self::Error&gt;;</code>
- [L142](../../../native/hots-game-data/src/blob.rs#L142) <code>fn normalizes_asset_paths()</code> Вызовы и конструкции <code>as_str</code>
- [L148](../../../native/hots-game-data/src/blob.rs#L148) <code>fn content_address_is_stable()</code> Вызовы и конструкции <code>from_vec</code>

## [native/hots-game-data/src/blte.rs](../../../native/hots-game-data/src/blte.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>Block, BlockState, BlteReader, BlteError, tests</code>

- [L35](../../../native/hots-game-data/src/blte.rs#L35) <code>pub fn BlteReader&lt;R&gt;::new(mut source: R) -&gt; Result&lt;Self, BlteError&gt;</code> Вызовы и конструкции <code>seek, End, map_err, Start, read_exact, InvalidMagic</code>
- [L109](../../../native/hots-game-data/src/blte.rs#L109) <code>pub fn BlteReader&lt;R&gt;::len(&amp;self) -&gt; u64</code>
- [L113](../../../native/hots-game-data/src/blte.rs#L113) <code>pub fn BlteReader&lt;R&gt;::is_empty(&amp;self) -&gt; bool</code>
- [L117](../../../native/hots-game-data/src/blte.rs#L117) <code>fn BlteReader&lt;R&gt;::load_block(&amp;mut self, index: usize, within: u64) -&gt; Result&lt;(), BlteError&gt;</code> Вызовы и конструкции <code>ok_or, seek, Start, map_err, read_exact, saturating_sub</code>
- [L164](../../../native/hots-game-data/src/blte.rs#L164) <code>fn BlteReader&lt;R&gt;::locate(&amp;self, position: u64) -&gt; Option&lt;(usize, u64)&gt;</code> Вызовы и конструкции <code>enumerate, find_map, then_some</code>
- [L174](../../../native/hots-game-data/src/blte.rs#L174) <code>fn BlteReader&lt;R&gt;::read(&amp;mut self, mut buffer: &amp;mut [u8]) -&gt; io::Result&lt;usize&gt;</code> Вызовы и конструкции <code>is_empty, let, locate, ok_or_else, load_block, map_err</code>
- [L211](../../../native/hots-game-data/src/blte.rs#L211) <code>fn BlteReader&lt;R&gt;::seek(&amp;mut self, position: SeekFrom) -&gt; io::Result&lt;u64&gt;</code> Вызовы и конструкции <code>Start, End, Current, contains</code>
- [L229](../../../native/hots-game-data/src/blte.rs#L229) <code>fn read_u32_be(reader: &amp;mut impl Read) -&gt; Result&lt;u32, BlteError&gt;</code> Вызовы и конструкции <code>read_exact, map_err, from_be_bytes</code>
- [L248](../../../native/hots-game-data/src/blte.rs#L248) <code>fn BlteError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>fmt, InvalidMagic, InvalidHeader, write_str</code>
- [L279](../../../native/hots-game-data/src/blte.rs#L279) <code>fn reads_single_uncompressed_block()</code> Вызовы и конструкции <code>to_vec, read_to_string</code>

## [native/hots-game-data/src/build_info.rs](../../../native/hots-game-data/src/build_info.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>BuildInfo, BuildInfoError, tests</code>

- [L13](../../../native/hots-game-data/src/build_info.rs#L13) <code>pub fn BuildInfo::read(path: impl AsRef&lt;Path&gt;) -&gt; Result&lt;Self, BuildInfoError&gt;</code> Вызовы и конструкции <code>read_to_string, map_err, parse</code>
- [L18](../../../native/hots-game-data/src/build_info.rs#L18) <code>pub fn BuildInfo::parse(text: &amp;str) -&gt; Result&lt;Self, BuildInfoError&gt;</code> Вызовы и конструкции <code>lines, filter, trim, is_empty, next, ok_or</code>
- [L55](../../../native/hots-game-data/src/build_info.rs#L55) <code>pub fn BuildInfo::build_number(&amp;self) -&gt; Option&lt;u32&gt;</code> Вызовы и конструкции <code>rsplit, next, parse</code>
- [L60](../../../native/hots-game-data/src/build_info.rs#L60) <code>fn field&lt;&#x27;a&gt;(columns: &amp;[&amp;str], values: &amp;&#x27;a [&amp;str], name: &amp;str) -&gt; Option&lt;&amp;&#x27;a str&gt;</code> Вызовы и конструкции <code>position, copied</code>
- [L74](../../../native/hots-game-data/src/build_info.rs#L74) <code>fn BuildInfoError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>write_str, MissingField</code>
- [L89](../../../native/hots-game-data/src/build_info.rs#L89) <code>fn BuildInfoError::from(value: io::Error) -&gt; Self</code>
- [L99](../../../native/hots-game-data/src/build_info.rs#L99) <code>fn parses_active_hots_build()</code> Вызовы и конструкции <code>parse, expect, build_number</code>

## [native/hots-game-data/src/casclib.rs](../../../native/hots-game-data/src/casclib.rs)

Safe, streaming access to CASC files by their original logical game path.

Типы и модули <code>CascHandle, CascFindData, CascFileRecord, LogicalCascStorage, LogicalCascFile, CascLibError</code>

- [L95](../../../native/hots-game-data/src/casclib.rs#L95) <code>pub fn LogicalCascStorage::open(root: impl AsRef&lt;Path&gt;) -&gt; Result&lt;Self, CascLibError&gt;</code> Вызовы и конструкции <code>as_os_str, encode_wide, null_mut, CascOpenStorage, as_ptr, is_null</code>
- [L113](../../../native/hots-game-data/src/casclib.rs#L113) <code>pub fn LogicalCascStorage::root(&amp;self) -&gt; &amp;Path</code>
- [L117](../../../native/hots-game-data/src/casclib.rs#L117) <code>pub fn LogicalCascStorage::open_file(&amp;self, logical_path: &amp;str) -&gt; Result&lt;LogicalCascFile, CascLibError&gt;</code> Вызовы и конструкции <code>replace, map_err, null_mut, CascOpenFile, as_ptr, cast</code>
- [L153](../../../native/hots-game-data/src/casclib.rs#L153) <code>pub fn LogicalCascStorage::enumerate(&amp;self) -&gt; Result&lt;Vec&lt;CascFileRecord&gt;, CascLibError&gt;</code> Вызовы и конструкции <code>expect, zeroed, CascFindFirstFile, as_ptr, null, is_null</code>
- [L191](../../../native/hots-game-data/src/casclib.rs#L191) <code>pub(crate) fn LogicalCascStorage::open_with_content_key( &amp;self, path: &amp;AssetPath, content_key: [u8; 16], ) -&gt; Result&lt;Blob, CascLibError&gt;</code> Вызовы и конструкции <code>open_file, casc_name, try_from, map_err, AssetTooLarge, with_capacity</code>
- [L208](../../../native/hots-game-data/src/casclib.rs#L208) <code>fn LogicalCascStorage::open(&amp;self, path: &amp;AssetPath) -&gt; Result&lt;Blob, Self::Error&gt;</code> Вызовы и конструкции <code>open_file, casc_name, try_from, map_err, AssetTooLarge, with_capacity</code>
- [L219](../../../native/hots-game-data/src/casclib.rs#L219) <code>fn LogicalCascStorage::drop(&amp;mut self)</code> Вызовы и конструкции <code>is_null, CascCloseStorage</code>
- [L235](../../../native/hots-game-data/src/casclib.rs#L235) <code>pub fn LogicalCascFile::len(&amp;self) -&gt; u64</code>
- [L239](../../../native/hots-game-data/src/casclib.rs#L239) <code>pub fn LogicalCascFile::is_empty(&amp;self) -&gt; bool</code>
- [L245](../../../native/hots-game-data/src/casclib.rs#L245) <code>fn LogicalCascFile::read(&amp;mut self, buffer: &amp;mut [u8]) -&gt; io::Result&lt;usize&gt;</code> Вызовы и конструкции <code>is_empty, min, CascReadFile, as_mut_ptr, cast, other</code>
- [L274](../../../native/hots-game-data/src/casclib.rs#L274) <code>fn LogicalCascFile::seek(&amp;mut self, position: SeekFrom) -&gt; io::Result&lt;u64&gt;</code> Вызовы и конструкции <code>let, Start, try_from, map_err, Current, End</code>
- [L299](../../../native/hots-game-data/src/casclib.rs#L299) <code>fn LogicalCascFile::drop(&amp;mut self)</code> Вызовы и конструкции <code>is_null, CascCloseFile</code>
- [L317](../../../native/hots-game-data/src/casclib.rs#L317) <code>fn CascLibError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>write_str, AssetTooLarge, fmt</code>
- [L340](../../../native/hots-game-data/src/casclib.rs#L340) <code>fn last_error() -&gt; u32</code> Вызовы и конструкции <code>GetCascError</code>

## [native/hots-game-data/src/catalog.rs](../../../native/hots-game-data/src/catalog.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>CascIoMetrics, CatalogEntry, AssetCatalog, CascAssetStorage, ResidentBlobEntry, ResidentBlobCache, CatalogError</code>

- [L27](../../../native/hots-game-data/src/catalog.rs#L27) <code>pub fn reset_casc_io_metrics()</code> Вызовы и конструкции <code>store</code>
- [L33](../../../native/hots-game-data/src/catalog.rs#L33) <code>pub fn casc_io_metrics() -&gt; CascIoMetrics</code> Вызовы и конструкции <code>load</code>
- [L63](../../../native/hots-game-data/src/catalog.rs#L63) <code>pub fn AssetCatalog::load_or_build( storage: &amp;LogicalCascStorage, build_key: &amp;str, cache_root: impl AsRef&lt;Path&gt;, ) -&gt; Result&lt;Self, CatalogError&gt;</code> Вызовы и конструкции <code>create_dir_all, map_err, chars, filter, is_ascii_hexdigit, join</code>
- [L95](../../../native/hots-game-data/src/catalog.rs#L95) <code>pub fn AssetCatalog::get(&amp;self, path: &amp;AssetPath) -&gt; Option&lt;&amp;CatalogEntry&gt;</code>
- [L98](../../../native/hots-game-data/src/catalog.rs#L98) <code>pub fn AssetCatalog::len(&amp;self) -&gt; usize</code>
- [L101](../../../native/hots-game-data/src/catalog.rs#L101) <code>pub fn AssetCatalog::is_empty(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_empty</code>
- [L104](../../../native/hots-game-data/src/catalog.rs#L104) <code>pub fn AssetCatalog::build_key(&amp;self) -&gt; &amp;str</code>
- [L107](../../../native/hots-game-data/src/catalog.rs#L107) <code>pub fn AssetCatalog::index_path(&amp;self) -&gt; &amp;Path</code>
- [L114](../../../native/hots-game-data/src/catalog.rs#L114) <code>pub fn AssetCatalog::entries(&amp;self) -&gt; impl Iterator&lt;Item = &amp;CatalogEntry&gt;</code> Iterates the persisted metadata index only. The returned entries do not open or decompress CASC payloads, so callers can build dependency/state registries in one pass without copying game assets. · Вызовы и конструкции <code>values</code>
- [L122](../../../native/hots-game-data/src/catalog.rs#L122) <code>pub fn AssetCatalog::find_prefix&lt;&#x27;a&gt;(&amp;&#x27;a self, prefix: &amp;str) -&gt; impl Iterator&lt;Item = &amp;&#x27;a CatalogEntry&gt; + &#x27;a</code> Iterates one normalized logical-path prefix by seeking directly into the persisted BTree index. Scene loading previously scanned all CASC metadata for every active mod scope, multiplying work by the number of dependencies even though paths are already sorted. · Вызовы и конструкции <code>trim, replace, trim_start_matches, to_ascii_lowercase, unwrap_or_else, expect</code>
- [L137](../../../native/hots-game-data/src/catalog.rs#L137) <code>pub fn AssetCatalog::find_suffix&lt;&#x27;a&gt;(&amp;&#x27;a self, suffix: &amp;str) -&gt; impl Iterator&lt;Item = &amp;&#x27;a CatalogEntry&gt; + &#x27;a</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, values, filter, as_str, ends_with</code>
- [L147](../../../native/hots-game-data/src/catalog.rs#L147) <code>pub fn AssetCatalog::find_contains&lt;&#x27;a&gt;( &amp;&#x27;a self, needle: &amp;str, ) -&gt; impl Iterator&lt;Item = &amp;&#x27;a CatalogEntry&gt; + &#x27;a</code> Searches the persisted metadata catalog without touching the CASC archive payloads. This is intended for diagnostics and dependency discovery; runtime loading should resolve exact virtual paths. · Вызовы и конструкции <code>replace, to_ascii_lowercase, values, filter, as_str, contains</code>
- [L160](../../../native/hots-game-data/src/catalog.rs#L160) <code>pub fn AssetCatalog::resolve_virtual(&amp;self, virtual_path: &amp;str) -&gt; Option&lt;&amp;CatalogEntry&gt;</code> Resolves an authored virtual asset path using the game&#x27;s mod mount precedence. The exact indexed path is returned; no filesystem copy is created and no suffix-wide archive scan is repeated after catalog load. · Вызовы и конструкции <code>replace, to_ascii_lowercase, values, find, as_str, ends_with</code>
- [L189](../../../native/hots-game-data/src/catalog.rs#L189) <code>fn AssetCatalog::write(&amp;self) -&gt; Result&lt;(), CatalogError&gt;</code> Вызовы и конструкции <code>with_extension, create, map_err, fast, write_all, write_bytes</code>
- [L225](../../../native/hots-game-data/src/catalog.rs#L225) <code>fn AssetCatalog::read(index_path: &amp;Path, expected_build_key: &amp;str) -&gt; Result&lt;Self, CatalogError&gt;</code> Вызовы и конструкции <code>open, map_err, with_capacity, read_exact, Invalid, from_utf8</code>
- [L319](../../../native/hots-game-data/src/catalog.rs#L319) <code>fn ResidentBlobCache::new() -&gt; Self</code>
- [L327](../../../native/hots-game-data/src/catalog.rs#L327) <code>fn ResidentBlobCache::get(&amp;mut self, key: &amp;[u8; 16]) -&gt; Option&lt;(BlobId, Arc&lt;[u8]&gt;)&gt;</code> Вызовы и конструкции <code>get_mut, wrapping_add, max</code>
- [L334](../../../native/hots-game-data/src/catalog.rs#L334) <code>fn ResidentBlobCache::insert(&amp;mut self, key: [u8; 16], id: BlobId, bytes: Arc&lt;[u8]&gt;)</code> Вызовы и конструкции <code>wrapping_add, max, remove, saturating_sub, saturating_add, insert</code>
- [L368](../../../native/hots-game-data/src/catalog.rs#L368) <code>fn retain_resident_blob(path: &amp;AssetPath, file_size: u64) -&gt; bool</code> Вызовы и конструкции <code>as_str, ends_with</code>
- [L378](../../../native/hots-game-data/src/catalog.rs#L378) <code>fn catalog_virtual_asset_key(path: &amp;str) -&gt; Option&lt;&amp;str&gt;</code> Вызовы и конструкции <code>rfind, starts_with, ends_with, then_some</code>
- [L406](../../../native/hots-game-data/src/catalog.rs#L406) <code>fn build_unique_virtual_asset_index(catalog: &amp;AssetCatalog) -&gt; HashMap&lt;String, Option&lt;AssetPath&gt;&gt;</code> Вызовы и конструкции <code>entries, catalog_virtual_asset_key, as_str, entry, Vacant, insert</code>
- [L432](../../../native/hots-game-data/src/catalog.rs#L432) <code>pub fn CascAssetStorage::open( game_root: impl AsRef&lt;Path&gt;, build_key: &amp;str, cache_root: impl AsRef&lt;Path&gt;, ) -&gt; Result&lt;Self, CatalogError&gt;</code> Вызовы и конструкции <code>open, map_err, load_or_build, build_unique_virtual_asset_index</code>
- [L450](../../../native/hots-game-data/src/catalog.rs#L450) <code>pub fn CascAssetStorage::set_virtual_mounts&lt;I, S&gt;(&amp;mut self, mounts: I) where I: IntoIterator&lt;Item = S&gt;, S: AsRef&lt;str&gt;,</code> Вызовы и конструкции <code>trim, replace, trim_start_matches, to_ascii_lowercase, ends_with, is_empty</code>
- [L473](../../../native/hots-game-data/src/catalog.rs#L473) <code>pub fn CascAssetStorage::virtual_mounts(&amp;self) -&gt; &amp;[String]</code>
- [L477](../../../native/hots-game-data/src/catalog.rs#L477) <code>pub fn CascAssetStorage::resolve_virtual(&amp;self, virtual_path: &amp;str) -&gt; Option&lt;&amp;CatalogEntry&gt;</code> Вызовы и конструкции <code>trim, replace, trim_start_matches, to_ascii_lowercase, rev</code>
- [L509](../../../native/hots-game-data/src/catalog.rs#L509) <code>pub fn CascAssetStorage::catalog(&amp;self) -&gt; &amp;AssetCatalog</code>
- [L513](../../../native/hots-game-data/src/catalog.rs#L513) <code>pub fn CascAssetStorage::accessed_paths(&amp;self) -&gt; Vec&lt;AssetPath&gt;</code> Вызовы и конструкции <code>lock, expect, cloned</code>
- [L522](../../../native/hots-game-data/src/catalog.rs#L522) <code>pub fn CascAssetStorage::open_virtual(&amp;self, virtual_path: &amp;str) -&gt; Result&lt;Blob, CatalogError&gt;</code> Вызовы и конструкции <code>resolve_virtual, ok_or_else, Missing, unwrap_or_else, expect, open</code>
- [L539](../../../native/hots-game-data/src/catalog.rs#L539) <code>fn CascAssetStorage::open(&amp;self, path: &amp;AssetPath) -&gt; Result&lt;Blob, Self::Error&gt;</code> Вызовы и конструкции <code>ok_or_else, Missing, lock, expect, insert, fetch_add</code>
- [L574](../../../native/hots-game-data/src/catalog.rs#L574) <code>fn from_record(record: CascFileRecord) -&gt; CatalogEntry</code>
- [L585](../../../native/hots-game-data/src/catalog.rs#L585) <code>fn write_bytes(writer: &amp;mut impl Write, bytes: &amp;[u8]) -&gt; Result&lt;(), CatalogError&gt;</code> Вызовы и конструкции <code>try_from, map_err, Invalid, write_all, to_le_bytes</code>
- [L594](../../../native/hots-game-data/src/catalog.rs#L594) <code>fn read_bytes(reader: &amp;mut impl Read) -&gt; Result&lt;Vec&lt;u8&gt;, CatalogError&gt;</code> Вызовы и конструкции <code>read_u32, Invalid, read_exact, map_err</code>
- [L604](../../../native/hots-game-data/src/catalog.rs#L604) <code>fn read_u32(reader: &amp;mut impl Read) -&gt; Result&lt;u32, CatalogError&gt;</code> Вызовы и конструкции <code>read_exact, map_err, from_le_bytes</code>
- [L610](../../../native/hots-game-data/src/catalog.rs#L610) <code>fn read_u64(reader: &amp;mut impl Read) -&gt; Result&lt;u64, CatalogError&gt;</code> Вызовы и конструкции <code>read_exact, map_err, from_le_bytes</code>
- [L626](../../../native/hots-game-data/src/catalog.rs#L626) <code>fn CatalogError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>Casc, fmt, Path, Missing, Invalid</code>

## [native/hots-game-data/src/config.rs](../../../native/hots-game-data/src/config.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>CascKey, ContentLocation, BuildConfig, ConfigError, tests</code>

- [L13](../../../native/hots-game-data/src/config.rs#L13) <code>pub fn CascKey::from_bytes(bytes: [u8; 16]) -&gt; Self</code> Вызовы и конструкции <code>Self</code>
- [L19](../../../native/hots-game-data/src/config.rs#L19) <code>pub fn CascKey::from_hex(value: &amp;str) -&gt; Result&lt;Self, ConfigError&gt;</code> Вызовы и конструкции <code>trim, InvalidKey, as_bytes, chunks_exact, enumerate, from_utf8</code>
- [L34](../../../native/hots-game-data/src/config.rs#L34) <code>pub fn CascKey::bytes(&amp;self) -&gt; &amp;[u8; 16]</code>
- [L38](../../../native/hots-game-data/src/config.rs#L38) <code>pub fn CascKey::prefix9(&amp;self) -&gt; [u8; 9]</code> Вызовы и конструкции <code>try_into, expect</code>
- [L44](../../../native/hots-game-data/src/config.rs#L44) <code>fn CascKey::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code>
- [L67](../../../native/hots-game-data/src/config.rs#L67) <code>pub fn BuildConfig::read(game_root: impl AsRef&lt;Path&gt;, build_key: &amp;str) -&gt; Result&lt;Self, ConfigError&gt;</code> Вызовы и конструкции <code>config_path, read_to_string, map_err, parse_values, parse_key</code>
- [L84](../../../native/hots-game-data/src/config.rs#L84) <code>pub fn BuildConfig::path(&amp;self) -&gt; &amp;Path</code>
- [L88](../../../native/hots-game-data/src/config.rs#L88) <code>pub fn BuildConfig::values(&amp;self, name: &amp;str) -&gt; Option&lt;&amp;[String]&gt;</code>
- [L93](../../../native/hots-game-data/src/config.rs#L93) <code>fn config_path(game_root: &amp;Path, key: &amp;str) -&gt; Result&lt;PathBuf, ConfigError&gt;</code> Вызовы и конструкции <code>trim, to_ascii_lowercase, bytes, all, is_ascii_hexdigit, InvalidKey</code>
- [L106](../../../native/hots-game-data/src/config.rs#L106) <code>fn parse_values(text: &amp;str) -&gt; HashMap&lt;String, Vec&lt;String&gt;&gt;</code> Вызовы и конструкции <code>lines, filter_map, split, next, trim, is_empty</code>
- [L122](../../../native/hots-game-data/src/config.rs#L122) <code>fn parse_key( values: &amp;HashMap&lt;String, Vec&lt;String&gt;&gt;, name: &amp;&#x27;static str, index: usize, ) -&gt; Result&lt;CascKey, ConfigError&gt;</code> Вызовы и конструкции <code>ok_or, from_hex</code>
- [L142](../../../native/hots-game-data/src/config.rs#L142) <code>fn ConfigError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>InvalidKey</code>
- [L160](../../../native/hots-game-data/src/config.rs#L160) <code>fn parses_casc_key_without_reordering_bytes()</code> Вызовы и конструкции <code>from_hex, bytes, to_string</code>
- [L167](../../../native/hots-game-data/src/config.rs#L167) <code>fn parses_build_config_values()</code> Вызовы и конструкции <code>parse_values, parse_key, bytes</code>

## [native/hots-game-data/src/direct.rs](../../../native/hots-game-data/src/direct.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>DirectCascStorage, EncodedReader, DirectCascError</code>

- [L17](../../../native/hots-game-data/src/direct.rs#L17) <code>pub fn DirectCascStorage::open(game_root: impl AsRef&lt;Path&gt;, build_key: &amp;str) -&gt; Result&lt;Self, DirectCascError&gt;</code> Вызовы и конструкции <code>open, map_err, read</code>
- [L26](../../../native/hots-game-data/src/direct.rs#L26) <code>pub fn DirectCascStorage::archives(&amp;self) -&gt; &amp;GameStorage</code>
- [L30](../../../native/hots-game-data/src/direct.rs#L30) <code>pub fn DirectCascStorage::build(&amp;self) -&gt; &amp;BuildConfig</code>
- [L34](../../../native/hots-game-data/src/direct.rs#L34) <code>pub fn DirectCascStorage::index(&amp;self) -&gt; &amp;LocalIndex</code>
- [L40](../../../native/hots-game-data/src/direct.rs#L40) <code>pub fn DirectCascStorage::open_encoded(&amp;self, key: &amp;CascKey) -&gt; Result&lt;EncodedReader, DirectCascError&gt;</code> Opens the encoded BLTE container addressed by its CASC encoding key. The returned reader is a bounded view into the installed &#96;data.NNN&#96; file. · Вызовы и конструкции <code>ok_or_else, MissingKey, validate_local_header, checked_sub, ok_or, open_slice</code>
- [L67](../../../native/hots-game-data/src/direct.rs#L67) <code>pub fn DirectCascStorage::open_encoding_table(&amp;self) -&gt; Result&lt;EncodedReader, DirectCascError&gt;</code> Вызовы и конструкции <code>open_encoded</code>
- [L71](../../../native/hots-game-data/src/direct.rs#L71) <code>fn DirectCascStorage::validate_local_header( &amp;self, key: &amp;CascKey, location: IndexedFile, ) -&gt; Result&lt;(), DirectCascError&gt;</code> Вызовы и конструкции <code>read_range, map_err, try_from, expect, reverse, from_le_bytes</code>
- [L101](../../../native/hots-game-data/src/direct.rs#L101) <code>pub fn EncodedReader::key(&amp;self) -&gt; CascKey</code>
- [L105](../../../native/hots-game-data/src/direct.rs#L105) <code>pub fn EncodedReader::location(&amp;self) -&gt; IndexedFile</code>
- [L109](../../../native/hots-game-data/src/direct.rs#L109) <code>pub fn EncodedReader::encoded_len(&amp;self) -&gt; u64</code>
- [L115](../../../native/hots-game-data/src/direct.rs#L115) <code>fn EncodedReader::read(&amp;mut self, buffer: &amp;mut [u8]) -&gt; std::io::Result&lt;usize&gt;</code> Вызовы и конструкции <code>read</code>
- [L121](../../../native/hots-game-data/src/direct.rs#L121) <code>fn EncodedReader::seek(&amp;mut self, position: std::io::SeekFrom) -&gt; std::io::Result&lt;u64&gt;</code> Вызовы и конструкции <code>seek</code>
- [L136](../../../native/hots-game-data/src/direct.rs#L136) <code>fn DirectCascError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>Storage, fmt, Config, Index, MissingKey</code>

## [native/hots-game-data/src/discovery.rs](../../../native/hots-game-data/src/discovery.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>DiscoveryError</code>

- [L10](../../../native/hots-game-data/src/discovery.rs#L10) <code>pub fn discover_installation() -&gt; Result&lt;GameInstall, DiscoveryError&gt;</code> Вызовы и конструкции <code>candidate_installations, open, NotFound</code>
- [L20](../../../native/hots-game-data/src/discovery.rs#L20) <code>pub fn candidate_installations() -&gt; Vec&lt;PathBuf&gt;</code> Вызовы и конструкции <code>var_os, filter, is_empty, cfg, extend, told_by_battle_net</code>
- [L56](../../../native/hots-game-data/src/discovery.rs#L56) <code>fn told_by_battle_net() -&gt; Vec&lt;PathBuf&gt;</code> Battle.net keeps where it has put its games (paths with &quot;/&quot;, among other fields of its list): the ones that name this game. · Вызовы и конструкции <code>var_os, read, join, unwrap_or_default, from_utf8_lossy, into_owned</code>
- [L68](../../../native/hots-game-data/src/discovery.rs#L68) <code>pub(crate) fn validate_installation(root: &amp;Path) -&gt; Result&lt;(), DiscoveryError&gt;</code> Вызовы и конструкции <code>join, find, exists, to_path_buf</code>
- [L84](../../../native/hots-game-data/src/discovery.rs#L84) <code>fn normalize_for_comparison(path: &amp;Path) -&gt; String</code> Вызовы и конструкции <code>to_string_lossy, replace, to_ascii_lowercase</code>
- [L98](../../../native/hots-game-data/src/discovery.rs#L98) <code>fn DiscoveryError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>NotFound, write_str, display, BuildInfo, fmt</code>
- [L117](../../../native/hots-game-data/src/discovery.rs#L117) <code>fn DiscoveryError::from(value: BuildInfoError) -&gt; Self</code> Вызовы и конструкции <code>BuildInfo</code>

## [native/hots-game-data/src/encoding.rs](../../../native/hots-game-data/src/encoding.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>EncodingEntry, ContentPage, EncodingTable, EncodingError</code>

- [L30](../../../native/hots-game-data/src/encoding.rs#L30) <code>pub fn EncodingTable&lt;R&gt;::new(mut source: R) -&gt; Result&lt;Self, EncodingError&gt;</code> Вызовы и конструкции <code>seek, Start, map_err, read_exact, InvalidMagic, read_u8</code>
- [L104](../../../native/hots-game-data/src/encoding.rs#L104) <code>pub fn EncodingTable&lt;R&gt;::content_page_count(&amp;self) -&gt; usize</code>
- [L108](../../../native/hots-game-data/src/encoding.rs#L108) <code>pub fn EncodingTable&lt;R&gt;::resident_directory_bytes(&amp;self) -&gt; usize</code>
- [L112](../../../native/hots-game-data/src/encoding.rs#L112) <code>pub fn EncodingTable&lt;R&gt;::lookup(&amp;mut self, content_key: CascKey) -&gt; Result&lt;Option&lt;EncodingEntry&gt;, EncodingError&gt;</code> Вызовы и конструкции <code>partition_point, checked_sub, copied, seek, Start, map_err</code>
- [L161](../../../native/hots-game-data/src/encoding.rs#L161) <code>pub fn EncodingTable&lt;R&gt;::key_lengths(&amp;self) -&gt; (u8, u8)</code>
- [L166](../../../native/hots-game-data/src/encoding.rs#L166) <code>fn read_key(reader: &amp;mut impl Read) -&gt; Result&lt;CascKey, EncodingError&gt;</code> Вызовы и конструкции <code>read_exact, map_err, from_bytes</code>
- [L172](../../../native/hots-game-data/src/encoding.rs#L172) <code>fn read_u8(reader: &amp;mut impl Read) -&gt; Result&lt;u8, EncodingError&gt;</code> Вызовы и конструкции <code>read_exact, map_err</code>
- [L178](../../../native/hots-game-data/src/encoding.rs#L178) <code>fn read_u16_be(reader: &amp;mut impl Read) -&gt; Result&lt;u16, EncodingError&gt;</code> Вызовы и конструкции <code>read_exact, map_err, from_be_bytes</code>
- [L184](../../../native/hots-game-data/src/encoding.rs#L184) <code>fn read_u32_be(reader: &amp;mut impl Read) -&gt; Result&lt;u32, EncodingError&gt;</code> Вызовы и конструкции <code>read_exact, map_err, from_be_bytes</code>
- [L190](../../../native/hots-game-data/src/encoding.rs#L190) <code>fn read_u40_be(reader: &amp;mut impl Read) -&gt; Result&lt;u64, EncodingError&gt;</code> Вызовы и конструкции <code>read_exact, map_err, into_iter, fold</code>
- [L216](../../../native/hots-game-data/src/encoding.rs#L216) <code>fn EncodingError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>fmt, InvalidMagic, write_str</code>

## [native/hots-game-data/src/index.rs](../../../native/hots-game-data/src/index.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>IndexedFile, LocalIndex, IndexError, tests</code>

- [L27](../../../native/hots-game-data/src/index.rs#L27) <code>pub fn LocalIndex::read(game_root: impl AsRef&lt;Path&gt;) -&gt; Result&lt;Self, IndexError&gt;</code> Вызовы и конструкции <code>join, current_index_files, parse_index</code>
- [L37](../../../native/hots-game-data/src/index.rs#L37) <code>pub fn LocalIndex::get(&amp;self, key: &amp;CascKey) -&gt; Option&lt;IndexedFile&gt;</code> Вызовы и конструкции <code>prefix9, copied</code>
- [L41](../../../native/hots-game-data/src/index.rs#L41) <code>pub fn LocalIndex::len(&amp;self) -&gt; usize</code>
- [L45](../../../native/hots-game-data/src/index.rs#L45) <code>pub fn LocalIndex::is_empty(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_empty</code>
- [L49](../../../native/hots-game-data/src/index.rs#L49) <code>pub fn LocalIndex::files(&amp;self) -&gt; &amp;[PathBuf]</code>
- [L54](../../../native/hots-game-data/src/index.rs#L54) <code>fn current_index_files(data_root: &amp;Path) -&gt; Result&lt;Vec&lt;PathBuf&gt;, IndexError&gt;</code> Вызовы и конструкции <code>read_dir, map_err, path, file_name, to_str, strip_suffix</code>
- [L92](../../../native/hots-game-data/src/index.rs#L92) <code>fn parse_index(path: &amp;Path, entries: &amp;mut HashMap&lt;[u8; 9], IndexedFile&gt;) -&gt; Result&lt;(), IndexError&gt;</code> Вызовы и конструкции <code>open, map_err, read_u32_le, align, seek, Start</code>
- [L127](../../../native/hots-game-data/src/index.rs#L127) <code>fn read_u32_le(reader: &amp;mut impl Read) -&gt; Result&lt;u32, IndexError&gt;</code> Вызовы и конструкции <code>read_exact, map_err, from_le_bytes</code>
- [L133](../../../native/hots-game-data/src/index.rs#L133) <code>fn read_u32_be(reader: &amp;mut impl Read) -&gt; Result&lt;u32, IndexError&gt;</code> Вызовы и конструкции <code>read_exact, map_err, from_be_bytes</code>
- [L139](../../../native/hots-game-data/src/index.rs#L139) <code>fn align(value: u64, alignment: u64) -&gt; u64</code>
- [L151](../../../native/hots-game-data/src/index.rs#L151) <code>fn IndexError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>display</code>
- [L178](../../../native/hots-game-data/src/index.rs#L178) <code>fn aligns_index_sections()</code> Вызовы и конструкции <code>align</code>

## [native/hots-game-data/src/lib.rs](../../../native/hots-game-data/src/lib.rs)

Direct, zero-extraction access to an installed Heroes of the Storm build.

Типы и модули <code>blob, blte, build_info, casclib, catalog, config, direct, discovery, encoding, index, map_cache, mndx, mod_dependencies, older, packed_catalog, resolver, storage, stormmap, GameInstall</code>

- [L65](../../../native/hots-game-data/src/lib.rs#L65) <code>pub fn GameInstall::open(path: impl AsRef&lt;Path&gt;) -&gt; Result&lt;Self, DiscoveryError&gt;</code> Вызовы и конструкции <code>to_path_buf, validate_installation, read, join</code>
- [L72](../../../native/hots-game-data/src/lib.rs#L72) <code>pub fn GameInstall::root(&amp;self) -&gt; &amp;Path</code>
- [L76](../../../native/hots-game-data/src/lib.rs#L76) <code>pub fn GameInstall::build(&amp;self) -&gt; &amp;BuildInfo</code>
- [L80](../../../native/hots-game-data/src/lib.rs#L80) <code>pub fn GameInstall::open_storage(&amp;self) -&gt; Result&lt;GameStorage, StorageError&gt;</code> Вызовы и конструкции <code>open</code>
- [L84](../../../native/hots-game-data/src/lib.rs#L84) <code>pub fn GameInstall::open_build_config(&amp;self) -&gt; Result&lt;BuildConfig, ConfigError&gt;</code> Вызовы и конструкции <code>read</code>
- [L88](../../../native/hots-game-data/src/lib.rs#L88) <code>pub fn GameInstall::open_local_index(&amp;self) -&gt; Result&lt;LocalIndex, IndexError&gt;</code> Вызовы и конструкции <code>read</code>
- [L92](../../../native/hots-game-data/src/lib.rs#L92) <code>pub fn GameInstall::open_casc(&amp;self) -&gt; Result&lt;DirectCascStorage, DirectCascError&gt;</code> Вызовы и конструкции <code>open</code>
- [L96](../../../native/hots-game-data/src/lib.rs#L96) <code>pub fn GameInstall::open_asset_resolver(&amp;self) -&gt; Result&lt;AssetResolver, ResolverError&gt;</code> Вызовы и конструкции <code>open</code>
- [L101](../../../native/hots-game-data/src/lib.rs#L101) <code>pub fn GameInstall::open_logical_storage(&amp;self) -&gt; Result&lt;LogicalCascStorage, CascLibError&gt;</code> Вызовы и конструкции <code>open</code>

## [native/hots-game-data/src/map_cache.rs](../../../native/hots-game-data/src/map_cache.rs)

The game keeps the maps it has downloaded in Battle.net&#x27;s cache, each under the SHA-256 of its bytes. Which file a battleground has is what

- [L33](../../../native/hots-game-data/src/map_cache.rs#L33) <code>pub fn cached(digest: &amp;str) -&gt; Option&lt;PathBuf&gt;</code> A file of the cache by its SHA-256. · Вызовы и конструкции <code>var_os, map_or_else, join, filter, is_file</code>
- [L39](../../../native/hots-game-data/src/map_cache.rs#L39) <code>pub fn all() -&gt; impl Iterator&lt;Item = PathBuf&gt;</code> All of them that this computer has. · Вызовы и конструкции <code>filter_map, cached</code>
- [L43](../../../native/hots-game-data/src/map_cache.rs#L43) <code>pub fn cached_map(name: &amp;str) -&gt; Option&lt;PathBuf&gt;</code> The battleground&#x27;s file; &#96;name&#96; has only small letters and digits. None: the game has not downloaded it on this computer yet. · Вызовы и конструкции <code>cached, find</code>

## [native/hots-game-data/src/mndx.rs](../../../native/hots-game-data/src/mndx.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>MndxHeader, MndxError, tests</code>

- [L23](../../../native/hots-game-data/src/mndx.rs#L23) <code>pub fn MndxHeader::read(reader: &amp;mut (impl Read + Seek)) -&gt; Result&lt;Self, MndxError&gt;</code> Вызовы и конструкции <code>read_exact, map_err, InvalidMagic, read_u32_le, contains, let</code>
- [L59](../../../native/hots-game-data/src/mndx.rs#L59) <code>fn MndxHeader::validate(&amp;self) -&gt; Result&lt;(), MndxError&gt;</code>
- [L77](../../../native/hots-game-data/src/mndx.rs#L77) <code>fn read_u32_le(reader: &amp;mut impl Read) -&gt; Result&lt;u32, MndxError&gt;</code> Вызовы и конструкции <code>read_exact, map_err, from_le_bytes</code>
- [L103](../../../native/hots-game-data/src/mndx.rs#L103) <code>fn MndxError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>fmt, InvalidMagic</code>
- [L138](../../../native/hots-game-data/src/mndx.rs#L138) <code>fn parses_version_two_header()</code> Вызовы и конструкции <code>extend_from_slice, to_le_bytes, read</code>

## [native/hots-game-data/src/mod_dependencies.rs](../../../native/hots-game-data/src/mod_dependencies.rs)

The mods a StormMap runs on, in the order the engine loads them.

Типы и модули <code>ModOrderError, tests</code>

- [L28](../../../native/hots-game-data/src/mod_dependencies.rs#L28) <code>pub fn included_mods(casc: &amp;CascAssetStorage) -&gt; Result&lt;Vec&lt;String&gt;, ModOrderError&gt;</code> Root folders of the mods HeroesData brings into every match (the hero mods are among them), first loaded first. They load after [&#96;BASE_MODS&#96;] and before the mods of [&#96;map_mod_order&#96;]. Source: HeroesData&#x27;s &#96;Includes.xml&#96;, in the order of its &#96;Path&#96; lines. The engine creates a catalog&#x27;s links as the mods load (&#96;0x15facc0&#96;), so th · Вызовы и конструкции <code>Document, map_err, failed, to_string, open, include_paths</code>
- [L36](../../../native/hots-game-data/src/mod_dependencies.rs#L36) <code>fn include_paths(document: &amp;Blob) -&gt; Result&lt;Vec&lt;String&gt;, String&gt;</code> &#96;&lt;Includes id=&quot;Mods/HeroesData.StormMod&quot;&gt;&lt;Path value=&quot;Mods/HeroMods/Junkrat.StormMod&quot; /&gt;&#96;. · Вызовы и конструкции <code>from_utf8, bytes, map_err, to_string, parse, trim_start_matches</code>
- [L53](../../../native/hots-game-data/src/mod_dependencies.rs#L53) <code>pub fn map_mod_order( casc: &amp;CascAssetStorage, map: &amp;StormMapStorage, ) -&gt; Result&lt;Vec&lt;String&gt;, ModOrderError&gt;</code> Root folders of the mods &#96;map&#96; depends on (&#96;mods/….stormmod&#96;), first loaded first, the map itself not included. · Вызовы и конструкции <code>read_member, map_err, document_dependencies, Document, path, display</code>
- [L73](../../../native/hots-game-data/src/mod_dependencies.rs#L73) <code>fn dependency_order&lt;E&gt;( direct: Vec&lt;String&gt;, mut dependencies_of: impl FnMut(&amp;str) -&gt; Result&lt;Vec&lt;String&gt;, E&gt;, ) -&gt; Result&lt;Vec&lt;String&gt;, E&gt;</code> Вызовы и конструкции <code>FnMut, insert, dependencies_of, visit</code>
- [L103](../../../native/hots-game-data/src/mod_dependencies.rs#L103) <code>fn document_dependencies(document: &amp;Blob) -&gt; Result&lt;Vec&lt;String&gt;, String&gt;</code> &#96;&lt;DocInfo&gt;&lt;Dependencies&gt;&lt;Value&gt;bnet:Starcraft (Mod)/0.0/1330,file:Mods\…\starcraft.stormmod&lt;/Value&gt;&#96;. &#96;ModifiableDependencies&#96; next to it is not a dependency list: it names the mods the editor may write to. · Вызовы и конструкции <code>from_utf8, bytes, map_err, to_string, parse, trim_start_matches</code>
- [L131](../../../native/hots-game-data/src/mod_dependencies.rs#L131) <code>fn ModOrderError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>Map, Document</code>
- [L161](../../../native/hots-game-data/src/mod_dependencies.rs#L161) <code>fn order(direct: &amp;[&amp;str]) -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>dependency_order, owned, find, unwrap_or_default</code>
- [L172](../../../native/hots-game-data/src/mod_dependencies.rs#L172) <code>fn order_is_the_one_the_game_records_in_replays()</code> The expected lists are the replays&#x27; &#96;m_cacheHandles&#96;; the packages every match starts with come first there. · Вызовы и конструкции <code>order</code>
- [L194](../../../native/hots-game-data/src/mod_dependencies.rs#L194) <code>fn a_dependency_cycle_ends()</code> Вызовы и конструкции <code>dependency_order</code>
- [L203](../../../native/hots-game-data/src/mod_dependencies.rs#L203) <code>fn included_mods_keep_the_order_of_the_file()</code> The first lines of the file in builds 98785 and 98858: the order is the file&#x27;s, not the alphabet&#x27;s. · Вызовы и конструкции <code>from_vec, to_vec, include_paths, is_err</code>
- [L220](../../../native/hots-game-data/src/mod_dependencies.rs#L220) <code>fn reads_dependencies_and_not_the_editor_list()</code> Вызовы и конструкции <code>from_vec, Holdout, to_vec, document_dependencies</code>

## [native/hots-game-data/src/older.rs](../../../native/hots-game-data/src/older.rs)

A version of the game that is not the installed one, beside the installed one: nearly all of an earlier version&#x27;s data is still in the

Типы и модули <code>Version, Key9, Answer, Info, Index, Place, Servers, Kept, tests</code>

- [L26](../../../native/hots-game-data/src/older.rs#L26) <code>pub fn version(build: u32) -&gt; Option&lt;&amp;&#x27;static Version&gt;</code> Вызовы и конструкции <code>find</code>
- [L33](../../../native/hots-game-data/src/older.rs#L33) <code>fn text(error: impl std::fmt::Display) -&gt; String</code> Вызовы и конструкции <code>to_string</code>
- [L36](../../../native/hots-game-data/src/older.rs#L36) <code>fn hex(bytes: &amp;[u8]) -&gt; String</code>
- [L39](../../../native/hots-game-data/src/older.rs#L39) <code>fn of_hex(text: &amp;str) -&gt; Option&lt;Vec&lt;u8&gt;&gt;</code> Вызовы и конструкции <code>step_by, from_str_radix</code>
- [L42](../../../native/hots-game-data/src/older.rs#L42) <code>fn be(bytes: &amp;[u8]) -&gt; u64</code> Вызовы и конструкции <code>fold</code>
- [L45](../../../native/hots-game-data/src/older.rs#L45) <code>fn le32(bytes: &amp;[u8]) -&gt; u32</code> Вызовы и конструкции <code>from_le_bytes, try_into</code>
- [L48](../../../native/hots-game-data/src/older.rs#L48) <code>fn nine(key: &amp;[u8]) -&gt; Key9</code> Вызовы и конструкции <code>try_into</code>
- [L53](../../../native/hots-game-data/src/older.rs#L53) <code>fn data(root: &amp;Path) -&gt; PathBuf</code> The archive&#x27;s own path below the game&#x27;s folder. · Вызовы и конструкции <code>join</code>
- [L56](../../../native/hots-game-data/src/older.rs#L56) <code>fn config_file(root: &amp;Path, key: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>join</code>
- [L71](../../../native/hots-game-data/src/older.rs#L71) <code>fn info(game: &amp;Path, key: &amp;str) -&gt; Answer&lt;Info&gt;</code> Вызовы и конструкции <code>read_to_string, join, map_err, lines, next, ok_or</code>
- [L97](../../../native/hots-game-data/src/older.rs#L97) <code>fn Index::entries(&amp;self) -&gt; impl Iterator&lt;Item = &amp;[u8]&gt;</code> Вызовы и конструкции <code>le32, chunks_exact</code>
- [L102](../../../native/hots-game-data/src/older.rs#L102) <code>fn indices(game: &amp;Path) -&gt; Answer&lt;Vec&lt;Index&gt;&gt;</code> The newest index of each of the 16 buckets. · Вызовы и конструкции <code>read_dir, data, map_err, flatten, file_name, to_string_lossy</code>
- [L121](../../../native/hots-game-data/src/older.rs#L121) <code>fn place(entry: &amp;[u8]) -&gt; (u64, u64, usize)</code> Вызовы и конструкции <code>le32</code>
- [L135](../../../native/hots-game-data/src/older.rs#L135) <code>fn on_servers(game: &amp;Path, wanted: &amp;HashSet&lt;Key9&gt;) -&gt; Answer&lt;HashMap&lt;Key9, Place&gt;&gt;</code> Where the servers have these pieces: the tables of their archives, which the installation keeps. · Вызовы и конструкции <code>read_dir, join, map_err, flatten, file_name, to_string_lossy</code>
- [L170](../../../native/hots-game-data/src/older.rs#L170) <code>fn Servers&lt;&#x27;_&gt;::get(&amp;self, kind: &amp;str, name: &amp;str, part: Option&lt;(u64, u64)&gt;) -&gt; Answer&lt;Vec&lt;u8&gt;&gt;</code> &#96;kind&#96;: config, data; a part of the file, when it is given. · Вызовы и конструкции <code>trim_matches, sleep, from_secs, ask</code>
- [L185](../../../native/hots-game-data/src/older.rs#L185) <code>fn Servers&lt;&#x27;_&gt;::ask(&amp;self, host: &amp;str, path: &amp;str, part: Option&lt;(u64, u64)&gt;) -&gt; Answer&lt;Vec&lt;u8&gt;&gt;</code> Вызовы и конструкции <code>from_secs, to_socket_addrs, map_err, next, ok_or, connect_timeout</code>
- [L223](../../../native/hots-game-data/src/older.rs#L223) <code>fn Servers&lt;&#x27;_&gt;::piece(&amp;self, place: &amp;Place) -&gt; Answer&lt;Vec&lt;u8&gt;&gt;</code> One piece as it lies in an archive (BLTE), checked: its key is the MD5 of its table, which has the MD5 of each of its parts. · Вызовы и конструкции <code>unwrap_or_else, hex, div_ceil, min, let, scope</code>
- [L245](../../../native/hots-game-data/src/older.rs#L245) <code>fn is_whole(piece: &amp;[u8], key: &amp;[u8; 16]) -&gt; bool</code> Вызовы и конструкции <code>md5, chunks_exact, all, is_some_and</code>
- [L263](../../../native/hots-game-data/src/older.rs#L263) <code>fn unpacked(piece: &amp;[u8]) -&gt; Answer&lt;Vec&lt;u8&gt;&gt;</code> Вызовы и конструкции <code>map_err, read_to_end</code>
- [L274](../../../native/hots-game-data/src/older.rs#L274) <code>fn wanted(table: &amp;[u8], tags: &amp;str) -&gt; Answer&lt;Vec&lt;Key9&gt;&gt;</code> ---- what a version consists of The keys of all the installer would have on this computer: the version&#x27;s download table (&#96;DL&#96;), of its rows those that have a tag of every kind the installation asks for (&#96;.build.info&#96;, Tags: groups by &#96;:&#96;, a &#96;?&#96; behind those that need not be known). What is tagged &#96;code&#96; lies beside the archiv · Вызовы и конструкции <code>contains, let, div_ceil, ok_or, position, insert</code>
- [L313](../../../native/hots-game-data/src/older.rs#L313) <code>fn named(config: &amp;str, name: &amp;str) -&gt; Option&lt;([u8; 16], u64)&gt;</code> The second key of a name in a build&#x27;s configuration, that of the packed file, and its size. · Вызовы и конструкции <code>lines, find_map, strip_prefix, split_whitespace, nth, of_hex</code>
- [L318](../../../native/hots-game-data/src/older.rs#L318) <code>pub fn is_ready(game: &amp;Path, version: &amp;Version, folder: &amp;Path) -&gt; bool</code> Has the folder all of the version, for the installation as it is now? · Вызовы и конструкции <code>read_to_string, join, is_ok_and, stamp, is_some_and</code>
- [L322](../../../native/hots-game-data/src/older.rs#L322) <code>fn stamp(game: &amp;Path, version: &amp;Version) -&gt; Option&lt;String&gt;</code> The installation&#x27;s indices as they are, and the names of its archives: an update of the game changes them, and so does the game itself. · Вызовы и конструкции <code>read_dir, data, flatten, filter_map, let, file_name</code>
- [L336](../../../native/hots-game-data/src/older.rs#L336) <code>pub fn prepare(game: &amp;Path, version: &amp;Version, folder: &amp;Path, tell: &amp;(dyn Fn(u64, u64) + Sync)) -&gt; Answer&lt;()&gt;</code> Makes the folder for the version, or brings it up to date. &#96;tell&#96;: bytes that have come, and all that have to. · Вызовы и конструкции <code>create_dir_all, data, map_err, alone, is_ready, stamp</code>
- [L435](../../../native/hots-game-data/src/older.rs#L435) <code>pub fn forget(folders: &amp;Path, days: u64)</code> Takes away what &#96;prepare&#96; has made for versions nobody has asked for in &#96;days&#96;: &#96;folders&#96; has them as &#96;game-NUMBER&#96;. · Вызовы и конструкции <code>read_dir, into_iter, flatten, path, file_name, to_str</code>
- [L445](../../../native/hots-game-data/src/older.rs#L445) <code>fn read(file: &amp;Path, at: u64, size: usize) -&gt; std::io::Result&lt;Vec&lt;u8&gt;&gt;</code> Вызовы и конструкции <code>open, seek, Start, read_exact</code>
- [L452](../../../native/hots-game-data/src/older.rs#L452) <code>fn write(file: &amp;Path, bytes: &amp;[u8]) -&gt; Answer&lt;()&gt;</code> The whole file or none. · Вызовы и конструкции <code>with_extension, write, rename, map_err, display</code>
- [L457](../../../native/hots-game-data/src/older.rs#L457) <code>fn alone(folder: &amp;Path) -&gt; Answer&lt;std::fs::File&gt;</code> Only one program at a time makes the folder: the others wait. · Вызовы и конструкции <code>cfg, write, create, share_mode, open, join</code>
- [L479](../../../native/hots-game-data/src/older.rs#L479) <code>fn next_archive(game: &amp;Path) -&gt; Answer&lt;u64&gt;</code> The number behind the installation&#x27;s last archive: the client takes a gap between them for damage. · Вызовы и конструкции <code>read_dir, data, map_err, flatten, file_name, to_string_lossy</code>
- [L492](../../../native/hots-game-data/src/older.rs#L492) <code>fn Kept::open(folder: &amp;Path, number: u64) -&gt; Answer&lt;Self&gt;</code> The installation may have more archives than when this one was made: then it gets another number, which its heads tell too. · Вызовы и конструкции <code>data, join, next_archive, map_or, rename, path</code>
- [L519](../../../native/hots-game-data/src/older.rs#L519) <code>fn Kept::add(&amp;mut self, piece: &amp;[u8], key: &amp;[u8; 16]) -&gt; Answer&lt;()&gt;</code> Вызовы и конструкции <code>seek, Start, write_all, map_err, head_of</code>
- [L530](../../../native/hots-game-data/src/older.rs#L530) <code>fn head_of(key: &amp;[u8; 16], size: usize, at: u64) -&gt; [u8; HEAD]</code> The engine&#x27;s writer 0x19147a0 (decomp/scripts/casc_98785_overlay.py has checked it on the installation&#x27;s own entries). · Вызовы и конструкции <code>copy_from_slice, reverse, to_le_bytes, hash, enumerate</code>
- [L553](../../../native/hots-game-data/src/older.rs#L553) <code>fn hash(data: &amp;[u8], (first, second): (u32, u32)) -&gt; (u32, u32)</code> Bob Jenkins&#x27; lookup3, &#96;hashlittle2&#96;. · Вызовы и конструкции <code>wrapping_add, let, is_empty, div_ceil, chunks, enumerate</code>
- [L587](../../../native/hots-game-data/src/older.rs#L587) <code>fn md5(data: &amp;[u8]) -&gt; [u8; 16]</code> RFC 1321. · Вызовы и конструкции <code>from_fn, sin, abs, le32, let, wrapping_add</code>
- [L625](../../../native/hots-game-data/src/older.rs#L625) <code>fn sums_are_the_known_ones()</code> Вызовы и конструкции <code>hex, md5, hash</code>
- [L637](../../../native/hots-game-data/src/older.rs#L637) <code>fn an_older_version_is_made()</code> OLDER_FOLDER=... : makes the folder there, over the net (OLDER_BUILD, OLDER_KEY: of another version than 98785). · Вызовы и конструкции <code>let, discover_installation, var_os, var, zip, parse</code>
- [L651](../../../native/hots-game-data/src/older.rs#L651) <code>fn pieces_come_from_the_servers()</code> A text of 98785 in another language, out of the middle of an archive, and its list of libraries, a file of its own: 57 KB in all. · Вызовы и конструкции <code>discover_installation, info, root, version, nine, of_hex</code>
- [L664](../../../native/hots-game-data/src/older.rs#L664) <code>fn only_versions_nobody_asks_for_are_forgotten()</code> Вызовы и конструкции <code>temp_dir, join, now, from_secs, create_dir_all, data</code>
- [L681](../../../native/hots-game-data/src/older.rs#L681) <code>fn an_archive_gets_another_number()</code> Вызовы и конструкции <code>temp_dir, join, create_dir_all, data, open, add</code>
- [L700](../../../native/hots-game-data/src/older.rs#L700) <code>fn the_installation_is_what_the_table_asks_for()</code> The rows an installation of 98858 has are those the download table of its own version asks for. · Вызовы и конструкции <code>discover_installation, info, root, build, read_to_string, config_file</code>

## [native/hots-game-data/src/packed_catalog.rs](../../../native/hots-game-data/src/packed_catalog.rs)

Read-only logical asset storage used by packaged/mobile builds.

Типы и модули <code>CascIoMetrics, CatalogEntry, AssetCatalog, PackedRange, PackSource, AndroidChunk, CascAssetStorage, CatalogError</code>

- [L33](../../../native/hots-game-data/src/packed_catalog.rs#L33) <code>pub fn reset_casc_io_metrics()</code> Вызовы и конструкции <code>store</code>
- [L39](../../../native/hots-game-data/src/packed_catalog.rs#L39) <code>pub fn casc_io_metrics() -&gt; CascIoMetrics</code> Вызовы и конструкции <code>load</code>
- [L64](../../../native/hots-game-data/src/packed_catalog.rs#L64) <code>pub fn AssetCatalog::get(&amp;self, path: &amp;AssetPath) -&gt; Option&lt;&amp;CatalogEntry&gt;</code>
- [L68](../../../native/hots-game-data/src/packed_catalog.rs#L68) <code>pub fn AssetCatalog::len(&amp;self) -&gt; usize</code>
- [L72](../../../native/hots-game-data/src/packed_catalog.rs#L72) <code>pub fn AssetCatalog::is_empty(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_empty</code>
- [L76](../../../native/hots-game-data/src/packed_catalog.rs#L76) <code>pub fn AssetCatalog::build_key(&amp;self) -&gt; &amp;str</code>
- [L80](../../../native/hots-game-data/src/packed_catalog.rs#L80) <code>pub fn AssetCatalog::index_path(&amp;self) -&gt; &amp;Path</code>
- [L84](../../../native/hots-game-data/src/packed_catalog.rs#L84) <code>pub fn AssetCatalog::entries(&amp;self) -&gt; impl Iterator&lt;Item = &amp;CatalogEntry&gt;</code> Вызовы и конструкции <code>values</code>
- [L88](../../../native/hots-game-data/src/packed_catalog.rs#L88) <code>pub fn AssetCatalog::find_prefix&lt;&#x27;a&gt;(&amp;&#x27;a self, prefix: &amp;str) -&gt; impl Iterator&lt;Item = &amp;&#x27;a CatalogEntry&gt; + &#x27;a</code> Вызовы и конструкции <code>trim, replace, trim_start_matches, to_ascii_lowercase, unwrap_or_else, expect</code>
- [L103](../../../native/hots-game-data/src/packed_catalog.rs#L103) <code>pub fn AssetCatalog::find_suffix&lt;&#x27;a&gt;(&amp;&#x27;a self, suffix: &amp;str) -&gt; impl Iterator&lt;Item = &amp;&#x27;a CatalogEntry&gt; + &#x27;a</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, values, filter, as_str, ends_with</code>
- [L110](../../../native/hots-game-data/src/packed_catalog.rs#L110) <code>pub fn AssetCatalog::find_contains&lt;&#x27;a&gt;( &amp;&#x27;a self, needle: &amp;str, ) -&gt; impl Iterator&lt;Item = &amp;&#x27;a CatalogEntry&gt; + &#x27;a</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, values, filter, as_str, contains</code>
- [L120](../../../native/hots-game-data/src/packed_catalog.rs#L120) <code>pub fn AssetCatalog::resolve_virtual(&amp;self, virtual_path: &amp;str) -&gt; Option&lt;&amp;CatalogEntry&gt;</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, values, find, as_str, ends_with</code>
- [L179](../../../native/hots-game-data/src/packed_catalog.rs#L179) <code>pub fn CascAssetStorage::from_pack(bytes: &amp;&#x27;static [u8]) -&gt; Result&lt;Self, CatalogError&gt;</code> Вызовы и конструкции <code>from_reader, Embedded</code>
- [L189](../../../native/hots-game-data/src/packed_catalog.rs#L189) <code>pub fn CascAssetStorage::from_android_assets(manager: &amp;ndk::asset::AssetManager) -&gt; Result&lt;Self, CatalogError&gt;</code> Вызовы и конструкции <code>expect, open, length, checked_add, ok_or, Invalid</code>
- [L225](../../../native/hots-game-data/src/packed_catalog.rs#L225) <code>fn CascAssetStorage::from_reader( mut reader: impl Read, total_len: u64, source: PackSource, index_path: &amp;str, ) -&gt; Result&lt;Self, CatalogError&gt;</code> Вызовы и конструкции <code>Invalid, read_u32, read_string, map_err, read_u64, try_from</code>
- [L284](../../../native/hots-game-data/src/packed_catalog.rs#L284) <code>pub fn CascAssetStorage::set_virtual_mounts&lt;I, S&gt;(&amp;mut self, mounts: I) where I: IntoIterator&lt;Item = S&gt;, S: AsRef&lt;str&gt;,</code> Вызовы и конструкции <code>trim, replace, trim_start_matches, to_ascii_lowercase, ends_with, is_empty</code>
- [L307](../../../native/hots-game-data/src/packed_catalog.rs#L307) <code>pub fn CascAssetStorage::virtual_mounts(&amp;self) -&gt; &amp;[String]</code>
- [L311](../../../native/hots-game-data/src/packed_catalog.rs#L311) <code>pub fn CascAssetStorage::resolve_virtual(&amp;self, virtual_path: &amp;str) -&gt; Option&lt;&amp;CatalogEntry&gt;</code> Вызовы и конструкции <code>trim, replace, trim_start_matches, to_ascii_lowercase, rev</code>
- [L334](../../../native/hots-game-data/src/packed_catalog.rs#L334) <code>pub fn CascAssetStorage::catalog(&amp;self) -&gt; &amp;AssetCatalog</code>
- [L338](../../../native/hots-game-data/src/packed_catalog.rs#L338) <code>pub fn CascAssetStorage::open_virtual(&amp;self, virtual_path: &amp;str) -&gt; Result&lt;Blob, CatalogError&gt;</code> Вызовы и конструкции <code>resolve_virtual, ok_or_else, missing_path, open</code>
- [L350](../../../native/hots-game-data/src/packed_catalog.rs#L350) <code>fn CascAssetStorage::open(&amp;self, path: &amp;AssetPath) -&gt; Result&lt;Blob, Self::Error&gt;</code> Вызовы и конструкции <code>ok_or_else, Missing, lock, expect, insert, fetch_add</code>
- [L418](../../../native/hots-game-data/src/packed_catalog.rs#L418) <code>fn missing_path(path: &amp;str) -&gt; CatalogError</code> Вызовы и конструкции <code>Missing, unwrap_or_else, expect</code>
- [L424](../../../native/hots-game-data/src/packed_catalog.rs#L424) <code>fn catalog_virtual_asset_key(path: &amp;str) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, rfind, starts_with, ends_with, then_some</code>
- [L446](../../../native/hots-game-data/src/packed_catalog.rs#L446) <code>fn build_unique_virtual_asset_index(catalog: &amp;AssetCatalog) -&gt; HashMap&lt;String, Option&lt;AssetPath&gt;&gt;</code> Вызовы и конструкции <code>entries, catalog_virtual_asset_key, as_str, entry, Vacant, insert</code>
- [L471](../../../native/hots-game-data/src/packed_catalog.rs#L471) <code>fn read_exact_array&lt;const N: usize&gt;(reader: &amp;mut impl Read) -&gt; Result&lt;[u8; N], CatalogError&gt;</code> Вызовы и конструкции <code>read_exact</code>
- [L477](../../../native/hots-game-data/src/packed_catalog.rs#L477) <code>fn read_u32(reader: &amp;mut impl Read) -&gt; Result&lt;u32, CatalogError&gt;</code> Вызовы и конструкции <code>from_le_bytes</code>
- [L481](../../../native/hots-game-data/src/packed_catalog.rs#L481) <code>fn read_u64(reader: &amp;mut impl Read) -&gt; Result&lt;u64, CatalogError&gt;</code> Вызовы и конструкции <code>from_le_bytes</code>
- [L485](../../../native/hots-game-data/src/packed_catalog.rs#L485) <code>fn read_string(reader: &amp;mut impl Read) -&gt; Result&lt;String, CatalogError&gt;</code> Вызовы и конструкции <code>read_u32, Invalid, read_exact, from_utf8, map_err</code>
- [L507](../../../native/hots-game-data/src/packed_catalog.rs#L507) <code>fn CatalogError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>fmt, Path, Missing, Invalid</code>
- [L520](../../../native/hots-game-data/src/packed_catalog.rs#L520) <code>fn CatalogError::from(error: io::Error) -&gt; Self</code>

## [native/hots-game-data/src/resolver.rs](../../../native/hots-game-data/src/resolver.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>ResolvedAsset, AssetResolver, ResolverError</code>

- [L20](../../../native/hots-game-data/src/resolver.rs#L20) <code>pub fn AssetResolver::open(game_root: impl AsRef&lt;Path&gt;, build_key: &amp;str) -&gt; Result&lt;Self, ResolverError&gt;</code> Вызовы и конструкции <code>open, map_err, open_encoding_table</code>
- [L28](../../../native/hots-game-data/src/resolver.rs#L28) <code>pub fn AssetResolver::casc(&amp;self) -&gt; &amp;DirectCascStorage</code>
- [L32](../../../native/hots-game-data/src/resolver.rs#L32) <code>pub fn AssetResolver::encoding_page_count(&amp;self) -&gt; usize</code> Вызовы и конструкции <code>content_page_count</code>
- [L36](../../../native/hots-game-data/src/resolver.rs#L36) <code>pub fn AssetResolver::resident_directory_bytes(&amp;self) -&gt; usize</code> Вызовы и конструкции <code>resident_directory_bytes</code>
- [L40](../../../native/hots-game-data/src/resolver.rs#L40) <code>pub fn AssetResolver::open_content(&amp;mut self, content_key: CascKey) -&gt; Result&lt;ResolvedAsset, ResolverError&gt;</code> Вызовы и конструкции <code>lookup, map_err, ok_or, MissingContentKey, open_encoded, location</code>
- [L67](../../../native/hots-game-data/src/resolver.rs#L67) <code>pub fn AssetResolver::root_header(&amp;mut self) -&gt; Result&lt;MndxHeader, ResolverError&gt;</code> Вызовы и конструкции <code>build, open_content, read, map_err</code>
- [L89](../../../native/hots-game-data/src/resolver.rs#L89) <code>fn ResolverError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>Casc, fmt, Blte, Encoding, Mndx, MissingContentKey</code>

## [native/hots-game-data/src/storage.rs](../../../native/hots-game-data/src/storage.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>ArchiveSegment, GameStorage, SegmentReader, SegmentSlice, StorageError</code>

- [L23](../../../native/hots-game-data/src/storage.rs#L23) <code>pub fn GameStorage::open(game_root: impl AsRef&lt;Path&gt;) -&gt; Result&lt;Self, StorageError&gt;</code> Вызовы и конструкции <code>join, read_dir, map_err, file_name, to_string_lossy, strip_prefix</code>
- [L65](../../../native/hots-game-data/src/storage.rs#L65) <code>pub fn GameStorage::root(&amp;self) -&gt; &amp;Path</code>
- [L69](../../../native/hots-game-data/src/storage.rs#L69) <code>pub fn GameStorage::segments(&amp;self) -&gt; &amp;[ArchiveSegment]</code>
- [L73](../../../native/hots-game-data/src/storage.rs#L73) <code>pub fn GameStorage::total_bytes(&amp;self) -&gt; u64</code>
- [L77](../../../native/hots-game-data/src/storage.rs#L77) <code>pub fn GameStorage::open_segment(&amp;self, index: u16) -&gt; Result&lt;SegmentReader, StorageError&gt;</code> Вызовы и конструкции <code>filter, ok_or, MissingArchiveSegment, open, map_err</code>
- [L91](../../../native/hots-game-data/src/storage.rs#L91) <code>pub fn GameStorage::open_slice( &amp;self, segment: u16, offset: u64, length: u64, ) -&gt; Result&lt;SegmentSlice, StorageError&gt;</code> Вызовы и конструкции <code>filter, ok_or, MissingArchiveSegment, checked_add, try_from, unwrap_or</code>
- [L129](../../../native/hots-game-data/src/storage.rs#L129) <code>pub fn GameStorage::read_range( &amp;self, segment: u16, offset: u64, destination: &amp;mut [u8], ) -&gt; Result&lt;(), StorageError&gt;</code> Reads only the requested byte range from an installed archive segment. No persistent unpacked copy is created. · Вызовы и конструкции <code>open_segment, checked_add, ok_or, seek, Start, map_err</code>
- [L171](../../../native/hots-game-data/src/storage.rs#L171) <code>pub fn SegmentSlice::len(&amp;self) -&gt; u64</code>
- [L175](../../../native/hots-game-data/src/storage.rs#L175) <code>pub fn SegmentSlice::is_empty(&amp;self) -&gt; bool</code>
- [L181](../../../native/hots-game-data/src/storage.rs#L181) <code>fn SegmentSlice::read(&amp;mut self, buffer: &amp;mut [u8]) -&gt; io::Result&lt;usize&gt;</code> Вызовы и конструкции <code>saturating_sub, try_from, min, unwrap_or, read</code>
- [L191](../../../native/hots-game-data/src/storage.rs#L191) <code>fn SegmentSlice::seek(&amp;mut self, position: SeekFrom) -&gt; io::Result&lt;u64&gt;</code> Вызовы и конструкции <code>Start, End, Current, contains, seek</code>
- [L211](../../../native/hots-game-data/src/storage.rs#L211) <code>fn SegmentReader::read(&amp;mut self, buffer: &amp;mut [u8]) -&gt; io::Result&lt;usize&gt;</code> Вызовы и конструкции <code>saturating_sub, try_from, min, unwrap_or, read</code>
- [L221](../../../native/hots-game-data/src/storage.rs#L221) <code>fn SegmentReader::seek(&amp;mut self, position: SeekFrom) -&gt; io::Result&lt;u64&gt;</code> Вызовы и конструкции <code>Start, End, Current, contains, seek</code>
- [L253](../../../native/hots-game-data/src/storage.rs#L253) <code>fn StorageError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>fmt, NoArchiveSegments, display, MissingArchiveSegment, saturating_add</code>

## [native/hots-game-data/src/stormmap.rs](../../../native/hots-game-data/src/stormmap.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>StormMapStorage, StormMapError</code>

- [L19](../../../native/hots-game-data/src/stormmap.rs#L19) <code>pub fn StormMapStorage::open(path: impl AsRef&lt;Path&gt;) -&gt; Result&lt;Self, StormMapError&gt;</code> Вызовы и конструкции <code>to_path_buf, read, map_err, from_bytes</code>
- [L25](../../../native/hots-game-data/src/stormmap.rs#L25) <code>pub fn StormMapStorage::from_bytes(path: impl Into&lt;PathBuf&gt;, bytes: Vec&lt;u8&gt;) -&gt; Result&lt;Self, StormMapError&gt;</code> Вызовы и конструкции <code>load, map_err</code>
- [L33](../../../native/hots-game-data/src/stormmap.rs#L33) <code>pub fn StormMapStorage::path(&amp;self) -&gt; &amp;Path</code>
- [L37](../../../native/hots-game-data/src/stormmap.rs#L37) <code>pub fn StormMapStorage::read_member(&amp;self, name: &amp;str) -&gt; Result&lt;Blob, StormMapError&gt;</code> Вызовы и конструкции <code>read_member_bounded</code>
- [L41](../../../native/hots-game-data/src/stormmap.rs#L41) <code>pub fn StormMapStorage::read_member_bounded(&amp;self, name: &amp;str, max_size: usize) -&gt; Result&lt;Blob, StormMapError&gt;</code> Вызовы и конструкции <code>lock, map_err, open_file, kind, to_string, from_vec</code>
- [L75](../../../native/hots-game-data/src/stormmap.rs#L75) <code>fn StormMapStorage::open(&amp;self, path: &amp;AssetPath) -&gt; Result&lt;Blob, Self::Error&gt;</code> Вызовы и конструкции <code>read_member, as_str</code>
- [L82](../../../native/hots-game-data/src/stormmap.rs#L82) <code>pub fn locate_stormmap(game_root: &amp;Path, file_name: &amp;str) -&gt; Result&lt;PathBuf, StormMapError&gt;</code> Finds a map without copying it. Explicit configuration wins, followed by installation-adjacent and workspace-adjacent Blizzard map directories. · Вызовы и конструкции <code>var_os, join, extend, workspace_maps, into_iter, find</code>
- [L100](../../../native/hots-game-data/src/stormmap.rs#L100) <code>pub fn workspace_maps() -&gt; Option&lt;PathBuf&gt;</code> The maps beside this project&#x27;s folder; a program for other computers has none. · Вызовы и конструкции <code>cfg, not, join</code>
- [L107](../../../native/hots-game-data/src/stormmap.rs#L107) <code>fn normalized_map_name(value: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, filter, is_ascii_alphanumeric, to_ascii_lowercase</code>
- [L115](../../../native/hots-game-data/src/stormmap.rs#L115) <code>fn find_stormmap_by_slug(root: &amp;Path, wanted: &amp;str, depth: usize) -&gt; Option&lt;PathBuf&gt;</code> Вызовы и конструкции <code>is_dir, read_dir, flatten, path, find_stormmap_by_slug, extension</code>
- [L150](../../../native/hots-game-data/src/stormmap.rs#L150) <code>pub fn locate_stormmap_slug(game_root: &amp;Path, slug: &amp;str) -&gt; Result&lt;PathBuf, StormMapError&gt;</code> Locates a StormMap by the UI/web-style slug (&#96;cursed-hollow&#96;, &#96;battlefield-of-eternity&#96;, ...). Blizzard filenames use punctuation and capitalization inconsistently, so compare normalized alphanumeric stems instead of maintaining a brittle map-by-map filename table. · Вызовы и конструкции <code>normalized_map_name, is_empty, NotFound, as_str, var_os, extend</code>
- [L208](../../../native/hots-game-data/src/stormmap.rs#L208) <code>fn StormMapError::fmt(&amp;self, formatter: &amp;mut fmt::Formatter&lt;&#x27;_&gt;) -&gt; fmt::Result</code> Вызовы и конструкции <code>Mpq, fmt, NotFound, write_str</code>

## [native/hots-game-data/vendor/mpq/Cargo.toml](../../../native/hots-game-data/vendor/mpq/Cargo.toml)

Vendored copy of mpq 0.8.1 (crates.io, MIT/Apache-2.0, https://github.com/msierks/mpq-rust).


## [native/hots-game-data/vendor/mpq/src/archive.rs](../../../native/hots-game-data/vendor/mpq/src/archive.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>Header, UserDataHeader, Hash, Block, Archive, File</code>

- [L50](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L50) <code>pub fn Header::new(src: &amp;[u8; HEADER_SIZE_V1]) -&gt; Header</code> Вызовы и конструкции <code>read_u32, read_u16</code>
- [L77](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L77) <code>pub fn UserDataHeader::new(src: &amp;[u8]) -&gt; UserDataHeader</code> Вызовы и конструкции <code>read_u32</code>
- [L102](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L102) <code>pub fn Hash::new(src: &amp;[u8]) -&gt; Hash</code> Вызовы и конструкции <code>read_u32, read_u16</code>
- [L126](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L126) <code>pub fn Block::new(src: &amp;[u8]) -&gt; Block</code> Вызовы и конструкции <code>read_u32</code>
- [L147](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L147) <code>pub fn Archive::open&lt;P: AsRef&lt;Path&gt;&gt;(path: P) -&gt; Result&lt;Archive, Error&gt;</code> Вызовы и конструкции <code>open, expect, metadata, read_exact, load</code>
- [L155](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L155) <code>pub fn Archive::load(buf: Vec&lt;u8&gt;) -&gt; Result&lt;Archive, Error&gt;</code> Вызовы и конструкции <code>seek, Start, read_exact, starts_with, with_capacity, decrypt</code>
- [L252](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L252) <code>fn Archive::find_hash_slot(&amp;self, filename: &amp;str) -&gt; Option&lt;usize&gt;</code> Hash-table slot of &#96;filename&#96;, as the engine&#x27;s lookup &#96;0x1ed3a00&#96; finds it: start at &#96;hash(name, 0) &amp; (count - 1)&#96;; an empty start slot (&#96;block_index == 0xffffffff&#96;) means absent; walk &#96;index = (index + 1) &amp; mask&#96;, skipping deleted entries (&#96;0xfffffffe&#96;), until an empty slot or the start slot again. A slot matches when both name · Вызовы и конструкции <code>is_power_of_two, hash_string</code>
- [L284](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L284) <code>pub fn Archive::open_file(&amp;mut self, filename: &amp;str) -&gt; Result&lt;File, Error&gt;</code> Вызовы и конструкции <code>find_hash_slot, split, last, hash_string, seek, Start</code>
- [L380](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L380) <code>pub fn Archive::read_user_data(&amp;mut self) -&gt; Result&lt;Option&lt;Vec&lt;u8&gt;&gt;, Error&gt;</code> Вызовы и конструкции <code>seek, Start, read_exact</code>
- [L396](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L396) <code>fn Archive::fmt(&amp;self, f: &amp;mut fmt::Formatter) -&gt; fmt::Result</code>
- [L416](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L416) <code>pub fn File::size(&amp;self) -&gt; u32</code>
- [L421](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L421) <code>pub fn File::read(&amp;self, archive: &amp;mut Archive, buf: &amp;mut [u8]) -&gt; Result&lt;usize, Error&gt;</code> read data from file · Вызовы и конструкции <code>read_single_unit_file, read_sector_file</code>
- [L438](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L438) <code>fn File::read_sector_file(&amp;self, archive: &amp;mut Archive, out: &amp;mut [u8]) -&gt; Result&lt;usize, Error&gt;</code> Вызовы и конструкции <code>seek, Start, read_exact, decrypt, is_empty, from_value</code>
- [L505](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L505) <code>fn File::read_single_unit_file( &amp;self, buff_size: usize, file: &amp;mut Cursor&lt;Vec&lt;u8&gt;&gt;, offset: u64, out_buf: &amp;mut [u8], ) -&gt; Result&lt;usize, Error&gt;</code> Вызовы и конструкции <code>seek, Start, read_exact, decrypt, decompress, explode</code>
- [L536](../../../native/hots-game-data/vendor/mpq/src/archive.rs#L536) <code>pub fn File::extract&lt;P: AsRef&lt;Path&gt;&gt;(&amp;self, archive: &amp;mut Archive, path: P) -&gt; Result&lt;usize, Error&gt;</code> extract file from archive to the local filesystem · Вызовы и конструкции <code>size, read, create_dir_all, parent, exists, create</code>

## [native/hots-game-data/vendor/mpq/src/chain.rs](../../../native/hots-game-data/vendor/mpq/src/chain.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>Chain</code>

- [L12](../../../native/hots-game-data/vendor/mpq/src/chain.rs#L12) <code>pub fn Chain::new() -&gt; Self</code>
- [L16](../../../native/hots-game-data/vendor/mpq/src/chain.rs#L16) <code>pub fn Chain::size(&amp;self) -&gt; usize</code>
- [L20](../../../native/hots-game-data/vendor/mpq/src/chain.rs#L20) <code>pub fn Chain::add&lt;P: AsRef&lt;Path&gt;&gt;(&amp;mut self, path: P) -&gt; Result&lt;(), Error&gt;</code> Вызовы и конструкции <code>open, insert</code>
- [L29](../../../native/hots-game-data/vendor/mpq/src/chain.rs#L29) <code>pub fn Chain::read(&amp;mut self, filename: &amp;str) -&gt; Result&lt;Vec&lt;u8&gt;, Error&gt;</code> Вызовы и конструкции <code>iter_mut, open_file, size, read</code>
- [L51](../../../native/hots-game-data/vendor/mpq/src/chain.rs#L51) <code>pub fn Chain::list(&amp;mut self) -&gt; Result&lt;Vec&lt;String&gt;, Error&gt;</code> Вызовы и конструкции <code>iter_mut, open_file, size, read, from_utf8, extend</code>
- [L80](../../../native/hots-game-data/vendor/mpq/src/chain.rs#L80) <code>pub fn Chain::read_to_string(&amp;mut self, filename: &amp;str) -&gt; Result&lt;String, Error&gt;</code> Вызовы и конструкции <code>read, from_utf8</code>
- [L91](../../../native/hots-game-data/vendor/mpq/src/chain.rs#L91) <code>pub fn Chain::extract&lt;P: AsRef&lt;Path&gt;&gt;(&amp;mut self, filename: &amp;str, path: P) -&gt; Result&lt;usize, Error&gt;</code> extract file from archive to the local filesystem · Вызовы и конструкции <code>iter_mut, open_file, extract</code>

## [native/hots-game-data/vendor/mpq/src/compression.rs](../../../native/hots-game-data/vendor/mpq/src/compression.rs)

Каталог игровых объектов и зависимостей

- [L15](../../../native/hots-game-data/vendor/mpq/src/compression.rs#L15) <code>pub fn decompress(data: &amp;mut [u8], out: &amp;mut [u8]) -&gt; Result&lt;usize, Error&gt;</code> Вызовы и конструкции <code>copy, position, decompress, total_out, explode_block, iter_mut</code>
- [L99](../../../native/hots-game-data/vendor/mpq/src/compression.rs#L99) <code>pub fn explode(data: &amp;mut [u8], out: &amp;mut [u8]) -&gt; Result&lt;usize, Error&gt;</code> Вызовы и конструкции <code>explode_block, iter_mut, zip</code>

## [native/hots-game-data/vendor/mpq/src/crypt.rs](../../../native/hots-game-data/vendor/mpq/src/crypt.rs)

Каталог игровых объектов и зависимостей

Типы и модули <code>test</code>

- [L166](../../../native/hots-game-data/vendor/mpq/src/crypt.rs#L166) <code>pub fn hash_string(key: &amp;str, offset: u32) -&gt; u32</code> Вызовы и конструкции <code>replace, chars, to_uppercase, next, wrapping_add</code>
- [L184](../../../native/hots-game-data/vendor/mpq/src/crypt.rs#L184) <code>pub fn decrypt(data: &amp;mut [u8], mut seed: u32)</code> Вызовы и конструкции <code>wrapping_add, read_u32, write_u32</code>
- [L208](../../../native/hots-game-data/vendor/mpq/src/crypt.rs#L208) <code>fn hash()</code> Вызовы и конструкции <code>hash_string</code>

## [native/hots-game-data/vendor/mpq/src/lib.rs](../../../native/hots-game-data/vendor/mpq/src/lib.rs)

A library for reading MPQ archives

Типы и модули <code>archive, chain, compression, crypt</code>
