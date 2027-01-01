# Поиск и описание карт

[Все разделы](README.md)

## [native/hots-map-catalog/Cargo.toml](../../../native/hots-map-catalog/Cargo.toml)

Состав пакета, зависимости и параметры Cargo


## [native/hots-map-catalog/examples/effects.rs](../../../native/hots-map-catalog/examples/effects.rs)

What the effects of the catalogue are made of and how they look: &#96;effects STATE [CACHE] [SHEET.png]&#96;.

- [L3](../../../native/hots-map-catalog/examples/effects.rs#L3) <code>fn main() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>discover_installation, map_err, to_string, args_os, nth, ok_or</code>

## [native/hots-map-catalog/examples/fresh.rs](../../../native/hots-map-catalog/examples/fresh.rs)

New maps from above, without the engine: &#96;fresh CASC_CACHE SHEET.png [FIRST_SEED]&#96;

- [L6](../../../native/hots-map-catalog/examples/fresh.rs#L6) <code>fn main() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>args, skip, parse, unwrap_or, discover_installation, map_err</code>

## [native/hots-map-catalog/examples/grounds.rs](../../../native/hots-map-catalog/examples/grounds.rs)

All the ground&#x27;s textures on one sheet: &#96;grounds STATE_FOLDER CASC_CACHE SHEET.png&#96;

- [L4](../../../native/hots-map-catalog/examples/grounds.rs#L4) <code>fn main() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>args, skip, discover_installation, map_err, to_string, open</code>

## [native/hots-map-catalog/examples/index.rs](../../../native/hots-map-catalog/examples/index.rs)

Поиск и описание карт

- [L1](../../../native/hots-map-catalog/examples/index.rs#L1) <code>fn main() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>discover_installation, map_err, to_string, args_os, nth, ok_or</code>

## [native/hots-map-catalog/examples/sets.rs](../../../native/hots-map-catalog/examples/sets.rs)

The sets of ground textures a map of one&#x27;s own can have: &#96;sets CASC_CACHE&#96;

- [L2](../../../native/hots-map-catalog/examples/sets.rs#L2) <code>fn main() -&gt; Result&lt;(), String&gt;</code> ! The sets of ground textures a map of one&#x27;s own can have: &#96;sets CASC_CACHE&#96; · Вызовы и конструкции <code>args, nth, ok_or, discover_installation, map_err, to_string</code>

## [native/hots-map-catalog/examples/sheet.rs](../../../native/hots-map-catalog/examples/sheet.rs)

Поиск и описание карт

- [L4](../../../native/hots-map-catalog/examples/sheet.rs#L4) <code>fn main() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>discover_installation, map_err, to_string, args_os, nth, ok_or</code>

## [native/hots-map-catalog/examples/stances.rs](../../../native/hots-map-catalog/examples/stances.rs)

What each animation of a model takes, against the whole model&#x27;s bounds: &#96;stances STATE CACHE [WORD]&#96;; without the word only a count of all models.

- [L3](../../../native/hots-map-catalog/examples/stances.rs#L3) <code>fn main() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>discover_installation, map_err, to_string, args_os, skip, let</code>

## [native/hots-map-catalog/examples/variants.rs](../../../native/hots-map-catalog/examples/variants.rs)

Decorations with all their models, a row for each: &#96;variants STATE_FOLDER CASC_CACHE SHEET.png NAME…&#96;. The names&#x27; beginnings may be left out.

- [L5](../../../native/hots-map-catalog/examples/variants.rs#L5) <code>fn main() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>args, skip, discover_installation, map_err, to_string, load</code>

## [native/hots-map-catalog/examples/waters.rs](../../../native/hots-map-catalog/examples/waters.rs)

&#96;waters CASC_CACHE&#96;: every water (CWater) the installed game has, as the map editor shows it.

- [L2](../../../native/hots-map-catalog/examples/waters.rs#L2) <code>fn main() -&gt; Result&lt;(), String&gt;</code> ! &#96;waters CASC_CACHE&#96;: every water (CWater) the installed game has, as the map editor shows it. · Вызовы и конструкции <code>args, nth, ok_or, discover_installation, map_err, to_string</code>

## [native/hots-map-catalog/src/connections.rs](../../../native/hots-map-catalog/src/connections.rs)

How the decorations are joined: by the ends of their models, by the step they stand with on the game&#x27;s own maps, and by the places the makers

Типы и модули <code>Body, Placed</code>

- [L15](../../../native/hots-map-catalog/src/connections.rs#L15) <code>fn body(document: M3Document) -&gt; Result&lt;Option&lt;Body&gt;, String&gt;</code> Вызовы и конструкции <code>import, map_err, to_string, first, to_array, to_vec</code>
- [L21](../../../native/hots-map-catalog/src/connections.rs#L21) <code>fn bodies(storage: &amp;CascAssetStorage, entries: &amp;mut [Entry], issues: &amp;mut Vec&lt;String&gt;)</code> The bodies of all models of the decorations, a few at once. · Вызовы и конструкции <code>iter_mut, filter, leak, into_boxed_str, entry, is_some</code>
- [L86](../../../native/hots-map-catalog/src/connections.rs#L86) <code>fn meets(entries: &amp;mut [Entry], maps: &amp;[Vec&lt;Placed&gt;])</code> Вызовы и конструкции <code>floor, enumerate, entry, square, or_default, flat_map</code>
- [L134](../../../native/hots-map-catalog/src/connections.rs#L134) <code>pub fn measure(storage: &amp;CascAssetStorage, entries: &amp;mut [Entry], maps: &amp;[PathBuf], issues: &amp;mut Vec&lt;String&gt;)</code> Вызовы и конструкции <code>bodies, filter, filter_map, enumerate, let, open</code>

## [native/hots-map-catalog/src/data.rs](../../../native/hots-map-catalog/src/data.rs)

Поиск и описание карт

Типы и модули <code>Data</code>

- [L17](../../../native/hots-map-catalog/src/data.rs#L17) <code>pub fn Data::read(storage: &amp;mut CascAssetStorage) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>to_vec, extend, included_mods, map_err, to_string, set_virtual_mounts</code>
- [L70](../../../native/hots-map-catalog/src/data.rs#L70) <code>fn Data::document(&amp;mut self, storage: &amp;CascAssetStorage, root: &amp;str, path: &amp;str)</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, insert, open_virtual, parse_catalog_includes, starts_with</code>
- [L102](../../../native/hots-map-catalog/src/data.rs#L102) <code>pub fn Data::learn(&amp;mut self, records: &amp;[CatalogRecord], path: &amp;str)</code> Вызовы и конструкции <code>entry, to_string, to_ascii_lowercase, or_default, filter, starts_with</code>
- [L128](../../../native/hots-map-catalog/src/data.rs#L128) <code>pub fn Data::field(&amp;self, class: &amp;str, id: &amp;str, field: &amp;str) -&gt; Option&lt;&amp;str&gt;</code> Вызовы и конструкции <code>insert, to_ascii_lowercase, rev, flat_map, find_map, then_some</code>
- [L149](../../../native/hots-map-catalog/src/data.rs#L149) <code>pub fn Data::has(&amp;self, class: &amp;str, id: &amp;str, field: &amp;str, value: &amp;str) -&gt; bool</code> Whether the thing&#x27;s own records (not its parent&#x27;s) carry this value of a repeated field. · Вызовы и конструкции <code>to_ascii_lowercase, is_some_and, flat_map, any</code>
- [L160](../../../native/hots-map-catalog/src/data.rs#L160) <code>pub fn Data::title(&amp;self, locale: &amp;str, family: &amp;str, id: &amp;str) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>to_ascii_lowercase, lookup, or_else, field, chars, trim</code>
- [L183](../../../native/hots-map-catalog/src/data.rs#L183) <code>pub fn variants(storage: &amp;CascAssetStorage, path: &amp;str, count: usize) -&gt; Vec&lt;(u16, Arc&lt;str&gt;)&gt;</code> Вызовы и конструкции <code>replace, let, rsplit_once, unwrap_or, filter, is_ok</code>

## [native/hots-map-catalog/src/grounds.rs](../../../native/hots-map-catalog/src/grounds.rs)

The textures the installed game has for the ground (&#96;CTerrainTex&#96;): what the map editor paints with. Only those of the packages every map has.

Типы и модули <code>Ground, Set</code>

- [L32](../../../native/hots-map-catalog/src/grounds.rs#L32) <code>fn world(name: &amp;str) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>to_ascii_lowercase, find, contains, map_or</code>
- [L36](../../../native/hots-map-catalog/src/grounds.rs#L36) <code>fn label(name: &amp;str, theme: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, rev, take_while, into_iter, trim_start_matches, rsplit</code>
- [L44](../../../native/hots-map-catalog/src/grounds.rs#L44) <code>pub fn read(storage: &amp;mut CascAssetStorage) -&gt; Result&lt;Vec&lt;Ground&gt;, String&gt;</code> Вызовы и конструкции <code>set_virtual_mounts, resolve_virtual, is_none, open_virtual, map_err, parse_catalog</code>
- [L85](../../../native/hots-map-catalog/src/grounds.rs#L85) <code>pub fn picture(storage: &amp;CascAssetStorage, path: &amp;str, side: usize) -&gt; Result&lt;Vec&lt;[u8; 3]&gt;, String&gt;</code> The picture as it lies on the ground, &#96;side&#96; pixels wide and high, in the color the file has. · Вызовы и конструкции <code>open_virtual, replace, to_ascii_lowercase, map_err, decode_rgba8, let</code>
- [L123](../../../native/hots-map-catalog/src/grounds.rs#L123) <code>pub fn sets(storage: &amp;mut CascAssetStorage) -&gt; Result&lt;Vec&lt;Set&gt;, String&gt;</code> Those of them whose textures are all in the installation. · Вызовы и конструкции <code>read, resolve_virtual, is_none, open_virtual, map_err, parse_catalog</code>

## [native/hots-map-catalog/src/labels.txt](../../../native/hots-map-catalog/src/labels.txt)

Текстовые данные и списки проекта


## [native/hots-map-catalog/src/lib.rs](../../../native/hots-map-catalog/src/lib.rs)

Placeable objects from the installed game, independent of the running match.

Типы и модули <code>connections, data, loan, names, shape, grounds, waters, Kind, Variant, Meet, Entry, Counts, Catalog, tests, preview</code>

- [L59](../../../native/hots-map-catalog/src/lib.rs#L59) <code>pub fn Variant::size(&amp;self) -&gt; Option&lt;[f32; 3]&gt;</code> Вызовы и конструкции <code>from_fn</code>
- [L117](../../../native/hots-map-catalog/src/lib.rs#L117) <code>pub fn open(game: &amp;GameInstall, cache: &amp;Path) -&gt; Result&lt;CascAssetStorage, String&gt;</code> Вызовы и конструкции <code>open, root, build, map_err, to_string</code>
- [L122](../../../native/hots-map-catalog/src/lib.rs#L122) <code>pub fn load(game: &amp;GameInstall, state: &amp;Path, casc_cache: &amp;Path) -&gt; Result&lt;Catalog, String&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner, build, join, read</code>
- [L155](../../../native/hots-map-catalog/src/lib.rs#L155) <code>fn bounds(bytes: &amp;[u8]) -&gt; Result&lt;([[f32; 3]; 2], f32), String&gt;</code> Вызовы и конструкции <code>inspect, map_err, to_string, model_section, ok_or, filter</code>
- [L179](../../../native/hots-map-catalog/src/lib.rs#L179) <code>fn at_rest(asset: &amp;M3Asset, model: usize, bytes: &amp;[u8]) -&gt; Option&lt;([[f32; 3]; 2], f32)&gt;</code> What the model takes while it plainly stands. The bounds of MODL are the union of those of all its animations (2114 of 2114 models of the installation, examples/stances.rs, 27.12.2026): a raven that also flies off had 17 by 37 cells of them. · Вызовы и конструкции <code>from_le_bytes, try_into, sections, word, find_map, starts_with</code>
- [L199](../../../native/hots-map-catalog/src/lib.rs#L199) <code>fn unit_kind(data: &amp;Data, name: &amp;str) -&gt; (Kind, bool, Option&lt;f32&gt;)</code> Вызовы и конструкции <code>gameplay, unit, nodes_at, filter, attribute, last</code>
- [L228](../../../native/hots-map-catalog/src/lib.rs#L228) <code>fn hides(data: &amp;Data, actor: &amp;str) -&gt; bool</code> The footprint sets &#96;ShrubVision&#96; on its cells. · Вызовы и конструкции <code>to_ascii_lowercase, is_some_and, flat_map, any, ends_with, attribute</code>
- [L237](../../../native/hots-map-catalog/src/lib.rs#L237) <code>fn cells(data: &amp;Data, actor: &amp;MapActorInstance) -&gt; Vec&lt;[i32; 2]&gt;</code> Вызовы и конструкции <code>footprint_for_instance, max, unwrap_or, enumerate, chars</code>
- [L259](../../../native/hots-map-catalog/src/lib.rs#L259) <code>fn build_index(storage: &amp;mut CascAssetStorage, folder: PathBuf) -&gt; Result&lt;Catalog, String&gt;</code> Вызовы и конструкции <code>read, keys, cloned, take, let, as_str</code>
- [L441](../../../native/hots-map-catalog/src/lib.rs#L441) <code>pub fn search(text: &amp;str) -&gt; String</code> Вызовы и конструкции <code>search</code>
- [L446](../../../native/hots-map-catalog/src/lib.rs#L446) <code>pub fn Entry::piece(&amp;self, variation: u16) -&gt; Option&lt;hots_map_project::joints::Piece&lt;&#x27;_&gt;&gt;</code> Вызовы и конструкции <code>as_deref, find</code>

## [native/hots-map-catalog/src/loan.rs](../../../native/hots-map-catalog/src/loan.rs)

The decorations of the game&#x27;s other battlegrounds. Their models lie in one storage with all the others, but what makes a decoration of a model

Типы и модули <code>Loan, Taken, Key, tests</code>

- [L34](../../../native/hots-map-catalog/src/loan.rs#L34) <code>fn read(text: &amp;str, from: &amp;str) -&gt; Vec&lt;Taken&gt;</code> Вызовы и конструкции <code>parse, root_element, children, filter_map, into_iter, find</code>
- [L50](../../../native/hots-map-catalog/src/loan.rs#L50) <code>fn family(path: &amp;str) -&gt; Option&lt;(String, Option&lt;usize&gt;)&gt;</code> &#96;…/storm_doodad_x_03.m3&#96; is the fourth of &#96;storm_doodad_x&#96;. · Вызовы и конструкции <code>replace, to_ascii_lowercase, rsplit, next, strip_suffix, rsplit_once</code>
- [L59](../../../native/hots-map-catalog/src/loan.rs#L59) <code>fn named(family: &amp;str) -&gt; String</code> &#96;storm_doodad_wcav_snowtree&#96; → &#96;Storm_Doodad_Wcav_Snowtree&#96;. · Вызовы и конструкции <code>split, chars, enumerate, to_ascii_uppercase, join</code>
- [L62](../../../native/hots-map-catalog/src/loan.rs#L62) <code>fn model_of(id: &amp;str, said: Option&lt;&amp;str&gt;) -&gt; String</code> Вызовы и конструкции <code>unwrap_or, replace</code>
- [L67](../../../native/hots-map-catalog/src/loan.rs#L67) <code>pub fn take(data: &amp;mut Data, storage: &amp;CascAssetStorage) -&gt; Loan</code> All of them; they are among the data afterwards. · Вызовы и конструкции <code>contains_key, to_ascii_lowercase, catalog, find_prefix, as_str, filter</code>
- [L159](../../../native/hots-map-catalog/src/loan.rs#L159) <code>fn names_of_models()</code> Вызовы и конструкции <code>family, named</code>
- [L165](../../../native/hots-map-catalog/src/loan.rs#L165) <code>fn a_definition_is_taken_as_it_is_written()</code> Вызовы и конструкции <code>read, as_str, as_deref</code>

## [native/hots-map-catalog/src/names.rs](../../../native/hots-map-catalog/src/names.rs)

Поиск и описание карт

- [L3](../../../native/hots-map-catalog/src/names.rs#L3) <code>pub fn words(name: &amp;str) -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>chars, peekable, next, is_alphanumeric, is_ascii_digit, is_uppercase</code>
- [L72](../../../native/hots-map-catalog/src/names.rs#L72) <code>pub fn theme(name: &amp;str, path: &amp;str) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>to_ascii_lowercase, replace, find, contains, map_or</code>
- [L83](../../../native/hots-map-catalog/src/names.rs#L83) <code>fn object_name(name: &amp;str) -&gt; String</code> The object&#x27;s own name without the mark of a decoration and the theme, its capitals kept: &#96;words&#96; splits by them. · Вызовы и конструкции <code>find, is_some_and, eq_ignore_ascii_case, map_or, split_once, trim_end_matches</code>
- [L101](../../../native/hots-map-catalog/src/names.rs#L101) <code>pub fn bush(label: &amp;str, cells: usize, theme: &amp;str) -&gt; String</code> The game&#x27;s data call its bushes curtains, for the leaves that hang around the edge of a map are made of them too. · Вызовы и конструкции <code>to_lowercase, find, map_or, trim_start_matches, starts_with, contains</code>
- [L112](../../../native/hots-map-catalog/src/names.rs#L112) <code>pub fn section(kind: Kind, name: &amp;str) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>object_name, to_ascii_lowercase, any, contains, has</code>
- [L216](../../../native/hots-map-catalog/src/names.rs#L216) <code>pub fn set(name: &amp;str, section: &amp;str) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>words, filter, as_str, bytes, all, is_ascii_digit</code>
- [L262](../../../native/hots-map-catalog/src/names.rs#L262) <code>fn written(object: &amp;str) -&gt; Option&lt;String&gt;</code> Written by hand for all the game&#x27;s decorations that have no name in its own texts; &#96;*&#96;: any ending, which stays as it is. · Вызовы и конструкции <code>chars, filter, is_alphanumeric, to_ascii_lowercase, lines, filter_map</code>
- [L270](../../../native/hots-map-catalog/src/names.rs#L270) <code>pub fn label(name: &amp;str, _section: &amp;str) -&gt; String</code> Вызовы и конструкции <code>written, object_name, words, as_str, lines, find_map</code>
- [L325](../../../native/hots-map-catalog/src/names.rs#L325) <code>pub fn search(text: &amp;str) -&gt; String</code> Вызовы и конструкции <code>to_lowercase, replace</code>

## [native/hots-map-catalog/src/preview/effects.rs](../../../native/hots-map-catalog/src/preview/effects.rs)

Pictures of what has no solid model: particles, lamps, fog and weather. The cards of a particle are let out one by one as the engine

Типы и модули <code>Uniform, Card, Emitter, Lamp, Scene, Kit, Pose</code>

- [L136](../../../native/hots-map-catalog/src/preview/effects.rs#L136) <code>fn hash(k: u32, salt: u32) -&gt; f32</code> Вызовы и конструкции <code>wrapping_mul</code>
- [L146](../../../native/hots-map-catalog/src/preview/effects.rs#L146) <code>fn sample(track: &amp;AnimationTrack, seconds: f32) -&gt; Option&lt;Vec4&gt;</code> Вызовы и конструкции <code>min, checked_sub, partition_point, let, max, clamp</code>
- [L164](../../../native/hots-map-catalog/src/preview/effects.rs#L164) <code>fn axes() -&gt; Mat4</code> Вызовы и конструкции <code>from_cols</code>
- [L169](../../../native/hots-map-catalog/src/preview/effects.rs#L169) <code>fn Emitter::life(&amp;self) -&gt; f32</code> Вызовы и конструкции <code>max</code>
- [L173](../../../native/hots-map-catalog/src/preview/effects.rs#L173) <code>fn Emitter::place(&amp;self, card: &amp;Card, n: u32) -&gt; Vec3</code> Where a card is, as &#96;vs_particle&#96; has it but with other chances: enough to know how much room the effect takes. · Вызовы и конструкции <code>hash, let, cos, sqrt, sin, around</code>
- [L207](../../../native/hots-map-catalog/src/preview/effects.rs#L207) <code>fn Emitter::size(&amp;self) -&gt; f32</code> The side of a square as big as a card, in metres. · Вызовы и конструкции <code>flatten, copied, fold, abs, max, sqrt</code>
- [L215](../../../native/hots-map-catalog/src/preview/effects.rs#L215) <code>fn Scene::value(&amp;self, target: u32, property: AnimatedProperty, seconds: f32) -&gt; Option&lt;Vec4&gt;</code> Вызовы и конструкции <code>rev, find_map, find, sample, rem_euclid, max</code>
- [L223](../../../native/hots-map-catalog/src/preview/effects.rs#L223) <code>fn Scene::worlds(&amp;self, seconds: f32) -&gt; Vec&lt;Mat4&gt;</code> Where the bones stand, in the model&#x27;s own axes. · Вызовы и конструкции <code>to_scale_rotation_translation, rem_euclid, max, let, get_mut, sample</code>
- [L246](../../../native/hots-map-catalog/src/preview/effects.rs#L246) <code>fn Scene::palette(&amp;self, seconds: f32) -&gt; Vec&lt;Mat4&gt;</code> Вызовы и конструкции <code>axes, worlds, into_iter, enumerate, copied, unwrap_or_default</code>
- [L252](../../../native/hots-map-catalog/src/preview/effects.rs#L252) <code>fn Scene::cards(&amp;self, emitter: &amp;Emitter, seconds: f32) -&gt; Vec&lt;Card&gt;</code> Вызовы и конструкции <code>life, palette, copied, unwrap_or_default, to_cols_array_2d, hash</code>
- [L294](../../../native/hots-map-catalog/src/preview/effects.rs#L294) <code>fn Scene::lights(&amp;self, seconds: f32) -&gt; Vec&lt;f32&gt;</code> Вызовы и конструкции <code>worlds, from_bits, basis, copied, unwrap_or_default, transform_point3</code>
- [L307](../../../native/hots-map-catalog/src/preview/effects.rs#L307) <code>fn Scene::follow(&amp;self, draw: &amp;Draw, seconds: f32) -&gt; material::Uniform</code> The materials of the solid parts as the clips have them at the moment. · Вызовы и конструкции <code>enumerate, material_layer_animation_slot, value, flags_of, change, tiles</code>
- [L328](../../../native/hots-map-catalog/src/preview/effects.rs#L328) <code>fn Scene::uniform(&amp;self, emitter: &amp;Emitter, seconds: f32) -&gt; Uniform</code> Вызовы и конструкции <code>enumerate, value, tiles, filter, each_mut, into_iter</code>
- [L363](../../../native/hots-map-catalog/src/preview/effects.rs#L363) <code>fn shrinking(device: &amp;Device, queue: &amp;Queue, mut pixels: RgbaImage) -&gt; TextureView</code> A texture with all its smaller ones: the paving goes far away. · Вызовы и конструкции <code>width, max, height, ilog2, create_texture, size</code>
- [L391](../../../native/hots-map-catalog/src/preview/effects.rs#L391) <code>fn stand(k: usize, skeleton: &amp;SkeletonAsset, pose: &amp;[Pose], worlds: &amp;mut [Option&lt;Mat4&gt;], depth: u16) -&gt; Mat4</code> Вызовы и конструкции <code>let, filter, map_or, stand, from_scale_rotation_translation</code>
- [L403](../../../native/hots-map-catalog/src/preview/effects.rs#L403) <code>fn tiles(value: f32) -&gt; f32</code> Вызовы и конструкции <code>abs</code>
- [L407](../../../native/hots-map-catalog/src/preview/effects.rs#L407) <code>fn blend(mode: u8) -&gt; Option&lt;BlendState&gt;</code> Вызовы и конструкции <code>both</code>
- [L424](../../../native/hots-map-catalog/src/preview/effects.rs#L424) <code>fn layers(material: &amp;MaterialAsset) -&gt; Option&lt;(TextureSlot, bool, [Option&lt;TextureSlot&gt;; 5])&gt;</code> &#96;EffectLayers&#96; of the client: which layers of a material a card shows. · Вызовы и конструкции <code>find, or_else, filter, cloned, is_none</code>
- [L435](../../../native/hots-map-catalog/src/preview/effects.rs#L435) <code>fn Studio::kit(&amp;mut self) -&gt; &amp;mut Kit</code> Вызовы и конструкции <code>is_none, create_bind_group_layout, let, buffer_of, entry, Sampler</code>
- [L479](../../../native/hots-map-catalog/src/preview/effects.rs#L479) <code>fn Studio::effect_pipeline(&amp;mut self, mode: u8) -&gt; RenderPipeline</code> Вызовы и конструкции <code>kit, entry, or_insert_with, create_render_pipeline, blend</code>
- [L511](../../../native/hots-map-catalog/src/preview/effects.rs#L511) <code>fn Studio::slot_view(&amp;mut self, slot: Option&lt;&amp;TextureSlot&gt;, absent: usize) -&gt; Result&lt;TextureView, String&gt;</code> Вызовы и конструкции <code>kit, round, to_array, texture, is_empty, view_of</code>
- [L523](../../../native/hots-map-catalog/src/preview/effects.rs#L523) <code>fn Studio::emitter(&amp;mut self, asset: &amp;ParticleEmitterAsset, model: &amp;ImportedModel, scene: &amp;Scene, bursts: Vec&lt;(f32, u32)&gt;) -&gt; Result&lt;Option&lt;Emitter&gt;, String&gt;</code> Вызовы и конструкции <code>flat_map, filter, is_finite, reduce, most, unwrap_or</code>
- [L636](../../../native/hots-map-catalog/src/preview/effects.rs#L636) <code>fn Studio::paving(&amp;mut self) -&gt; Result&lt;Prepared, String&gt;</code> Вызовы и конструкции <code>open_virtual, map_err, decode_rgba8, to_string, shrinking, from_raw</code>
- [L703](../../../native/hots-map-catalog/src/preview/effects.rs#L703) <code>fn Studio::scene(&amp;mut self, path: &amp;str) -&gt; Result&lt;Scene, String&gt;</code> Вызовы и конструкции <code>open_virtual, map_err, to_string, parse, import, filter_map</code>
- [L758](../../../native/hots-map-catalog/src/preview/effects.rs#L758) <code>fn Studio::frame(&amp;mut self, scene: &amp;mut Scene) -&gt; Result&lt;(), String&gt;</code> How near one has to come and how high the paving lies: first by where the cards fly, then what is drawn is measured. · Вызовы и конструкции <code>let, cos, sin, basis, worlds, copied</code>
- [L953](../../../native/hots-map-catalog/src/preview/effects.rs#L953) <code>fn Studio::shoot(&amp;mut self, scene: &amp;Scene, seconds: f32, is_seen: bool) -&gt; Result&lt;RgbaImage, String&gt;</code> &#96;is_seen&#96;: with the paving and the light of the picture; else over plain grey, to be measured. · Вызовы и конструкции <code>sin, cos, tan, map_or, basis, worlds</code>
- [L1048](../../../native/hots-map-catalog/src/preview/effects.rs#L1048) <code>pub fn Studio::effect(&amp;mut self, path: &amp;str, seconds: f32, size: u32) -&gt; Result&lt;RgbaImage, String&gt;</code> An effect so many seconds after the moment there is most to see of it. · Вызовы и конструкции <code>position, remove, scene, shoot, is_empty, is_none</code>

## [native/hots-map-catalog/src/preview/material.rs](../../../native/hots-map-catalog/src/preview/material.rs)

Поиск и описание карт

Типы и модули <code>Uniform</code>

- [L22](../../../native/hots-map-catalog/src/preview/material.rs#L22) <code>pub fn layer(material: &amp;MaterialAsset, semantic: Sem) -&gt; Option&lt;&amp;TextureSlot&gt;</code> Вызовы и конструкции <code>find, or_else</code>
- [L61](../../../native/hots-map-catalog/src/preview/material.rs#L61) <code>pub fn Uniform::flags_of(&amp;self, layer: usize) -&gt; u32</code>
- [L66](../../../native/hots-map-catalog/src/preview/material.rs#L66) <code>pub fn Uniform::change( &amp;mut self, layer: usize, offset: Option&lt;[f32; 2]&gt;, tiling: Option&lt;[f32; 2]&gt;, values: [Option&lt;f32&gt;; 4], )</code> What a clip says of a layer: where it is moved, how often it repeats; how strong, how much is added, how much is seen, how it is turned. · Вызовы и конструкции <code>copy_from_slice, iter_mut, zip, unwrap_or</code>
- [L88](../../../native/hots-map-catalog/src/preview/material.rs#L88) <code>pub fn Uniform::from(material: &amp;MaterialAsset) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>zeroed, fill, enumerate, layer, to_array, abs</code>

## [native/hots-map-catalog/src/preview/mod.rs](../../../native/hots-map-catalog/src/preview/mod.rs)

Small, independent render target for the map editor. The camera, light and

Типы и модули <code>effects, material, Vertex, Camera, Draw, Prepared, Studio</code>

- [L54](../../../native/hots-map-catalog/src/preview/mod.rs#L54) <code>fn basis(v: Vec3) -&gt; Vec3</code>
- [L58](../../../native/hots-map-catalog/src/preview/mod.rs#L58) <code>fn camera(vertices: &amp;[Vec3], angle: f32) -&gt; Camera</code> Вызовы и конструкции <code>cos, sin, normalize, cross, splat, dot</code>
- [L142](../../../native/hots-map-catalog/src/preview/mod.rs#L142) <code>fn image(device: &amp;Device, format: TextureFormat, size: u32, usage: TextureUsages) -&gt; Texture</code> Вызовы и конструкции <code>create_texture</code>
- [L159](../../../native/hots-map-catalog/src/preview/mod.rs#L159) <code>fn texture( device: &amp;Device, queue: &amp;Queue, width: u32, height: u32, data: &amp;[u8], cube: bool, ) -&gt; TextureView</code> Вызовы и конструкции <code>create_texture, write_texture, as_image_copy, create_view</code>
- [L202](../../../native/hots-map-catalog/src/preview/mod.rs#L202) <code>fn buffer(device: &amp;Device, usage: BufferUsages, data: &amp;[u8]) -&gt; Buffer</code> Вызовы и конструкции <code>create_buffer_init</code>
- [L210](../../../native/hots-map-catalog/src/preview/mod.rs#L210) <code>fn group( device: &amp;Device, pipeline: &amp;RenderPipeline, index: u32, items: &amp;[(u32, BindingResource&lt;&#x27;_&gt;)], ) -&gt; BindGroup</code> Вызовы и конструкции <code>create_bind_group, get_bind_group_layout</code>
- [L231](../../../native/hots-map-catalog/src/preview/mod.rs#L231) <code>pub fn Studio::new(game: &amp;GameInstall, cache: &amp;Path) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>open, installed_rail_shader_index, is_none, open_virtual, map_err, to_string</code>
- [L329](../../../native/hots-map-catalog/src/preview/mod.rs#L329) <code>fn Studio::pipeline(&amp;mut self, material: &amp;MaterialAsset) -&gt; RenderPipeline</code> Вызовы и конструкции <code>entry, or_insert_with, create_bind_group_layout, Sampler, layout, binding</code>
- [L378](../../../native/hots-map-catalog/src/preview/mod.rs#L378) <code>fn Studio::view( &amp;mut self, material: &amp;MaterialAsset, semantic: TextureSemantic, ) -&gt; Result&lt;TextureView, String&gt;</code> Вызовы и конструкции <code>layer, is_empty, view_of</code>
- [L395](../../../native/hots-map-catalog/src/preview/mod.rs#L395) <code>fn Studio::view_of(&amp;mut self, path: &amp;str, cube: bool) -&gt; Result&lt;TextureView, String&gt;</code> Вызовы и конструкции <code>open_virtual, map_err, to_string, decode_cube_rgba8, texture, concat</code>
- [L431](../../../native/hots-map-catalog/src/preview/mod.rs#L431) <code>fn Studio::draw( &amp;mut self, material: &amp;MaterialAsset, slot: u32, range: std::ops::Range&lt;u32&gt;, ) -&gt; Result&lt;Draw, String&gt;</code> Вызовы и конструкции <code>buffer, bytes_of, pipeline, view, Sampler, as_entire_binding</code>
- [L473](../../../native/hots-map-catalog/src/preview/mod.rs#L473) <code>fn Studio::prepare(&amp;mut self, path: &amp;str) -&gt; Result&lt;Prepared, String&gt;</code> Вызовы и конструкции <code>open_virtual, map_err, to_string, parse, import, first</code>
- [L601](../../../native/hots-map-catalog/src/preview/mod.rs#L601) <code>fn Studio::put( &amp;self, pass: &amp;mut RenderPass&lt;&#x27;_&gt;, model: &amp;Prepared, place: &amp;Buffer, camera: &amp;Buffer, bones: &amp;Buffer, lights: &amp;Buffer, )</code> Вызовы и конструкции <code>set_vertex_buffer, slice, set_index_buffer, set_pipeline, set_bind_group, group</code>
- [L657](../../../native/hots-map-catalog/src/preview/mod.rs#L657) <code>fn Studio::read(&amp;self, mut encoder: CommandEncoder) -&gt; Result&lt;RgbaImage, String&gt;</code> Вызовы и конструкции <code>copy_texture_to_buffer, as_image_copy, size, submit, finish, slice</code>
- [L687](../../../native/hots-map-catalog/src/preview/mod.rs#L687) <code>pub fn Studio::render(&amp;mut self, path: &amp;str, angle: f32, size: u32) -&gt; Result&lt;RgbaImage, String&gt;</code> Вызовы и конструкции <code>is_none_or, prepare, buffer, bytes_of, camera, create_command_encoder</code>

## [native/hots-map-catalog/src/shape.rs](../../../native/hots-map-catalog/src/shape.rs)

What a decoration is like as a body: over each little square of it the lowest and the highest of its mesh. What is put upon it stands on

Типы и модули <code>Shape, tests</code>

- [L26](../../../native/hots-map-catalog/src/shape.rs#L26) <code>pub fn Shape::of(points: &amp;[[f32; 3]], faces: &amp;[u32]) -&gt; Option&lt;Self&gt;</code> Вызовы и конструкции <code>filter_map, filter, all, is_finite, let, used</code>
- [L66](../../../native/hots-map-catalog/src/shape.rs#L66) <code>fn Shape::level(&amp;self, text: &amp;str, k: usize) -&gt; Option&lt;f32&gt;</code> Вызовы и конструкции <code>as_bytes, filter</code>
- [L70](../../../native/hots-map-catalog/src/shape.rs#L70) <code>pub fn Shape::span(&amp;self, k: usize) -&gt; Option&lt;[f32; 2]&gt;</code> The lowest and the highest of it over its square of such a number. · Вызовы и конструкции <code>level</code>
- [L73](../../../native/hots-map-catalog/src/shape.rs#L73) <code>fn Shape::square(&amp;self, at: [f32; 2]) -&gt; Option&lt;usize&gt;</code> Вызовы и конструкции <code>then_some, filter</code>
- [L77](../../../native/hots-map-catalog/src/shape.rs#L77) <code>pub fn Shape::size(&amp;self) -&gt; [f32; 2]</code> Вызовы и конструкции <code>max</code>
- [L81](../../../native/hots-map-catalog/src/shape.rs#L81) <code>pub fn Shape::sides(&amp;self, scale: f64) -&gt; [f64; 4]</code> Left, bottom, right, top of it, so many times larger. · Вызовы и конструкции <code>over</code>
- [L85](../../../native/hots-map-catalog/src/shape.rs#L85) <code>fn Shape::over(&amp;self, height: f32) -&gt; [f32; 4]</code> The box around what rises over a height: many models lie on a wide flat piece of their ground. · Вызовы и конструкции <code>let, filter, level, is_some_and, for_each, min</code>
- [L99](../../../native/hots-map-catalog/src/shape.rs#L99) <code>pub fn Shape::is_a_block(&amp;self) -&gt; bool</code> It takes nearly all of its box, and is no small thing: a wall, a crate, a house, a step. · Вызовы и конструкции <code>over, filter, level, is_some_and, count, max</code>
- [L105](../../../native/hots-map-catalog/src/shape.rs#L105) <code>pub fn Shape::top_at(&amp;self, at: [f32; 2]) -&gt; Option&lt;f32&gt;</code> The highest over a place of the model. · Вызовы и конструкции <code>level, square</code>
- [L109](../../../native/hots-map-catalog/src/shape.rs#L109) <code>pub fn Shape::stands_on(&amp;self, at: [f32; 2], radius: f32) -&gt; Option&lt;f32&gt;</code> What a thing with a base of such a radius would stand on there: the level that most of what is under it has, or higher. · Вызовы и конструкции <code>into_iter, filter_map, top_at, sort_by</code>
- [L118](../../../native/hots-map-catalog/src/shape.rs#L118) <code>pub fn Shape::in_the_way(&amp;self, scale: f32, height: f32) -&gt; impl Iterator&lt;Item = [f32; 2]&gt; + &#x27;_</code> The middles of the squares no one can walk through, when it is so many times larger. · Вызовы и конструкции <code>filter, level, zip, is_some_and</code>
- [L128](../../../native/hots-map-catalog/src/shape.rs#L128) <code>fn table() -&gt; Shape</code> A table: a board two by one at the height of one, on two legs at its ends. · Вызовы и конструкции <code>extend</code>
- [L139](../../../native/hots-map-catalog/src/shape.rs#L139) <code>fn a_bottle_stands_on_the_board()</code> Вызовы и конструкции <code>table, stands_on, abs</code>
- [L145](../../../native/hots-map-catalog/src/shape.rs#L145) <code>fn a_knee_meets_what_is_low_and_passes_under_what_is_high()</code> Вызовы и конструкции <code>table, in_the_way, count, all, abs</code>

## [native/hots-map-catalog/src/tests.rs](../../../native/hots-map-catalog/src/tests.rs)

Поиск и описание карт

- [L4](../../../native/hots-map-catalog/src/tests.rs#L4) <code>fn words_and_search()</code> Вызовы и конструкции <code>words, label, search, theme</code>
- [L23](../../../native/hots-map-catalog/src/tests.rs#L23) <code>fn joins_only_related_pieces()</code> Вызовы и конструкции <code>set, family</code>
- [L34](../../../native/hots-map-catalog/src/tests.rs#L34) <code>fn reads_model_extents_and_rejects_bad_data()</code> Вызовы и конструкции <code>copy_from_slice, to_le_bytes, enumerate, bounds, is_err</code>
- [L63](../../../native/hots-map-catalog/src/tests.rs#L63) <code>fn a_model_takes_what_it_takes_while_it_stands()</code> A raven stands on one cell and flies over forty. · Вызовы и конструкции <code>copy_from_slice, to_le_bytes, put, into_iter, enumerate, for_each</code>
- [L94](../../../native/hots-map-catalog/src/tests.rs#L94) <code>fn theme_does_not_classify_the_object()</code> Вызовы и конструкции <code>section, label</code>
- [L109](../../../native/hots-map-catalog/src/tests.rs#L109) <code>fn written_names_are_whole()</code> Вызовы и конструкции <code>lines, let, split_once, insert, trim_end_matches, chars</code>

## [native/hots-map-catalog/src/waters.rs](../../../native/hots-map-catalog/src/waters.rs)

How water looks in the installed game (&#96;CWater&#96;): what the map editor&#x27;s rivers are made of.

Типы и модули <code>Water</code>

- [L21](../../../native/hots-map-catalog/src/waters.rs#L21) <code>fn has_model(storage: &amp;CascAssetStorage, model: &amp;str) -&gt; Result&lt;bool, String&gt;</code> Lava is drawn by a model (&#96;LavaModel&#96;): whether the game has its file. The one of 98858 has an entry of lava, &#96;LavaTest&#96;, but not the model. · Вызовы и конструкции <code>rev, resolve_virtual, is_none, open_virtual, map_err, parse_catalog</code>
- [L38](../../../native/hots-map-catalog/src/waters.rs#L38) <code>pub fn read(storage: &amp;mut CascAssetStorage) -&gt; Result&lt;Vec&lt;Water&gt;, String&gt;</code> Those that can be drawn. · Вызовы и конструкции <code>set_virtual_mounts, resolve_virtual, is_none, open_virtual, map_err, parse_catalog</code>

## [native/hots-map-catalog/src/words.txt](../../../native/hots-map-catalog/src/words.txt)

Текстовые данные и списки проекта
