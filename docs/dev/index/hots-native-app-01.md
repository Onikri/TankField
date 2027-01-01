# Окна клиента, управление, сцена и разбор матчей

[Все разделы](README.md)

## [native/hots-native-app/Cargo.toml](../../../native/hots-native-app/Cargo.toml)

Local sandbox executable. A normal launch goes straight to the engine&#x27;s Arena.


## [native/hots-native-app/build.rs](../../../native/hots-native-app/build.rs)

Окна клиента, управление, сцена и разбор матчей

- [L25](../../../native/hots-native-app/build.rs#L25) <code>fn normalize(value: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, filter, is_ascii_alphanumeric, to_ascii_lowercase</code>
- [L33](../../../native/hots-native-app/build.rs#L33) <code>fn collect_stormmaps(root: &amp;Path, out: &amp;mut Vec&lt;PathBuf&gt;, depth: usize)</code> Вызовы и конструкции <code>is_dir, read_dir, flatten, path, collect_stormmaps, extension</code>
- [L56](../../../native/hots-native-app/build.rs#L56) <code>fn map_source_candidates(manifest_dir: &amp;Path) -&gt; Vec&lt;PathBuf&gt;</code> Вызовы и конструкции <code>var_os, filter, is_empty, extend, join, canonicalize</code>
- [L81](../../../native/hots-native-app/build.rs#L81) <code>fn portrait_source_candidates(manifest_dir: &amp;Path) -&gt; Vec&lt;PathBuf&gt;</code> Вызовы и конструкции <code>var_os, filter, is_empty, extend, join</code>
- [L95](../../../native/hots-native-app/build.rs#L95) <code>fn ability_icon_source_candidates(manifest_dir: &amp;Path) -&gt; Vec&lt;PathBuf&gt;</code> Вызовы и конструкции <code>var_os, filter, is_empty, extend, join</code>
- [L117](../../../native/hots-native-app/build.rs#L117) <code>fn flat_files_with_extension(root: &amp;Path, extension: &amp;str) -&gt; Vec&lt;PathBuf&gt;</code> Вызовы и конструкции <code>read_dir, into_iter, flatten, path, filter, is_file</code>
- [L135](../../../native/hots-native-app/build.rs#L135) <code>fn env_enabled(name: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>var_os, is_some_and, is_empty, to_string_lossy, to_ascii_lowercase, as_str</code>
- [L145](../../../native/hots-native-app/build.rs#L145) <code>fn main() -&gt; io::Result&lt;()&gt;</code> Вызовы и конструкции <code>var_os, is_some, var, as_deref, join, display</code>

## [native/hots-native-app/dances/Танец Вайтмейн.tfanim](../../../native/hots-native-app/dances/%D0%A2%D0%B0%D0%BD%D0%B5%D1%86%20%D0%92%D0%B0%D0%B9%D1%82%D0%BC%D0%B5%D0%B9%D0%BD.tfanim)

Запись анимации


## [native/hots-native-app/dances/Танец Гэндзи.tfanim](../../../native/hots-native-app/dances/%D0%A2%D0%B0%D0%BD%D0%B5%D1%86%20%D0%93%D1%8D%D0%BD%D0%B4%D0%B7%D0%B8.tfanim)

Запись анимации


## [native/hots-native-app/dances/Танец Ирель.tfanim](../../../native/hots-native-app/dances/%D0%A2%D0%B0%D0%BD%D0%B5%D1%86%20%D0%98%D1%80%D0%B5%D0%BB%D1%8C.tfanim)

Запись анимации


## [native/hots-native-app/dances/Танец Сильваны.tfanim](../../../native/hots-native-app/dances/%D0%A2%D0%B0%D0%BD%D0%B5%D1%86%20%D0%A1%D0%B8%D0%BB%D1%8C%D0%B2%D0%B0%D0%BD%D1%8B.tfanim)

Запись анимации


## [native/hots-native-app/dances/Танец Трейсер.tfanim](../../../native/hots-native-app/dances/%D0%A2%D0%B0%D0%BD%D0%B5%D1%86%20%D0%A2%D1%80%D0%B5%D0%B9%D1%81%D0%B5%D1%80.tfanim)

Запись анимации


## [native/hots-native-app/engine/protocol94083.json](../../../native/hots-native-app/engine/protocol94083.json)

Схема протокола реплея


## [native/hots-native-app/hots-casc-export.rs](../../../native/hots-native-app/hots-casc-export.rs)

Окна клиента, управление, сцена и разбор матчей

Типы и модули <code>Profile, Options, ExportSummary</code>

- [L21](../../../native/hots-native-app/hots-casc-export.rs#L21) <code>fn Profile::parse(value: &amp;str) -&gt; Result&lt;Self, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>to_ascii_lowercase, as_str</code>
- [L30](../../../native/hots-native-app/hots-casc-export.rs#L30) <code>fn Profile::as_str(self) -&gt; &amp;&#x27;static str</code>
- [L68](../../../native/hots-native-app/hots-casc-export.rs#L68) <code>fn main()</code> Вызовы и конструкции <code>run, exit</code>
- [L75](../../../native/hots-native-app/hots-casc-export.rs#L75) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>parse_options, discover_installation, join, open, root, build</code>
- [L264](../../../native/hots-native-app/hots-casc-export.rs#L264) <code>fn parse_options() -&gt; Result&lt;Options, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, next, as_str, parse, ok_or</code>
- [L295](../../../native/hots-native-app/hots-casc-export.rs#L295) <code>fn profile_includes(profile: Profile, path: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>extension, as_str</code>
- [L332](../../../native/hots-native-app/hots-casc-export.rs#L332) <code>fn extension(path: &amp;str) -&gt; String</code> Вызовы и конструкции <code>rsplit, next, unwrap_or, rfind, to_ascii_lowercase, unwrap_or_else</code>
- [L339](../../../native/hots-native-app/hots-casc-export.rs#L339) <code>fn safe_relative_path(logical: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>replace, split, is_empty, with_capacity, chars, is_control</code>
- [L364](../../../native/hots-native-app/hots-casc-export.rs#L364) <code>fn csv_escape(value: &amp;str) -&gt; String</code> Вызовы и конструкции <code>replace</code>

## [native/hots-native-app/src/analysis/charts.rs](../../../native/hots-native-app/src/analysis/charts.rs)

The drawings of the analysis: the chance to win over the match, a curve, where one of ten stands among them, the map with a moment.

Типы и модули <code>Drawn, OnMap</code>

- [L12](../../../native/hots-native-app/src/analysis/charts.rs#L12) <code>fn at_left(painter: &amp;egui::Painter, at: Pos2, text: impl ToString, p: &amp;Palette)</code> Вызовы и конструкции <code>text, proportional</code>
- [L16](../../../native/hots-native-app/src/analysis/charts.rs#L16) <code>fn frame(painter: &amp;egui::Painter, rect: Rect, first: u32, end: u32, gates: u32, p: &amp;Palette) -&gt; (Rect, impl Fn(u32) -&gt; f32)</code> The plot&#x27;s own rectangle inside &#96;rect&#96;, with the minutes under it. · Вызовы и конструкции <code>from_min_max, let, max, left, clamp, width</code>
- [L27](../../../native/hots-native-app/src/analysis/charts.rs#L27) <code>fn value_at(series: &amp;Series, tick: u32) -&gt; Option&lt;f32&gt;</code> Вызовы и конструкции <code>saturating_sub, max, copied</code>
- [L31](../../../native/hots-native-app/src/analysis/charts.rs#L31) <code>fn told(ui: &amp;egui::Ui, plot: Rect, at: Pos2, lines: &amp;[(String, Color32)], p: &amp;Palette)</code> What is under the pointer, beside it. · Вызовы и конструкции <code>painter, layout_no_wrap, proportional, size, fold, right</code>
- [L47](../../../native/hots-native-app/src/analysis/charts.rs#L47) <code>pub fn chance(ui: &amp;mut egui::Ui, report: &amp;Report, series: &amp;Series, mistakes: &amp;[(usize, usize, &amp;Moment)], chosen: &amp;mut Option&lt;usize&gt;, p: &amp;Palette)</code> The first side&#x27;s share of the chance over the match, with the numbered mistakes. A press chooses the nearest one. · Вызовы и конструкции <code>let, allocate_exact_size, available_width, click, painter_at, frame</code>
- [L121](../../../native/hots-native-app/src/analysis/charts.rs#L121) <code>pub fn curve(ui: &amp;mut egui::Ui, report: &amp;Report, series: &amp;Series, middle: Option&lt;f32&gt;, high: f32, unit: &amp;str, p: &amp;Palette)</code> One curve; &#96;middle&#96;: the value between the two sides, whose colours it then has. · Вызовы и конструкции <code>let, allocate_exact_size, available_width, hover, painter_at, frame</code>
- [L166](../../../native/hots-native-app/src/analysis/charts.rs#L166) <code>pub fn among(ui: &amp;mut egui::Ui, all: &amp;[Option&lt;f64&gt;], own: usize, color: Color32, width: f32, p: &amp;Palette) -&gt; Response</code> One value among those of the others: from the least to the most. · Вызовы и конструкции <code>let, allocate_exact_size, hover, flatten, copied, fold</code>
- [L191](../../../native/hots-native-app/src/analysis/charts.rs#L191) <code>fn Drawn::ground(&amp;mut self, ui: &amp;egui::Ui, picture: &amp;Picture) -&gt; Option&lt;(egui::TextureId, Rect)&gt;</code> The ground one can walk on, and the part of the map it takes. · Вызовы и конструкции <code>is_none, first, filled, enumerate, bytes, filter</code>
- [L212](../../../native/hots-native-app/src/analysis/charts.rs#L212) <code>fn Drawn::heat(&amp;mut self, ui: &amp;egui::Ui, heat: &amp;Heat, color: Color32) -&gt; egui::TextureId</code> Вызовы и конструкции <code>to_array, hash, finish, is_none_or, filled, take</code>
- [L239](../../../native/hots-native-app/src/analysis/charts.rs#L239) <code>pub fn map(ui: &amp;mut egui::Ui, drawn: &amp;mut Drawn, picture: &amp;Picture, report: &amp;Report, faces: &amp;Faces, on: &amp;OnMap, most: Vec2, p: &amp;Palette)</code> Вызовы и конструкции <code>ground, label, size, color, width, min</code>

## [native/hots-native-app/src/analysis/mod.rs](../../../native/hots-native-app/src/analysis/mod.rs)

The page &quot;Анализ&quot;: what a match tells about its play (native/replay-analytics). A list of the replays, each gone through once on demand

Типы и модули <code>charts, outside, presses, report, run, Analysis, Wish, Progress, Faces</code>

- [L65](../../../native/hots-native-app/src/analysis/mod.rs#L65) <code>pub fn side_color(p: &amp;Palette, side: u8) -&gt; Color32</code>
- [L72](../../../native/hots-native-app/src/analysis/mod.rs#L72) <code>pub fn side_name(side: u8) -&gt; &amp;&#x27;static str</code>
- [L83](../../../native/hots-native-app/src/analysis/mod.rs#L83) <code>fn Faces::of(context: &amp;egui::Context, app: &amp;mut NativeApp, players: &amp;[replay_analytics::report::Player]) -&gt; Self</code> Вызовы и конструкции <code>index_by_unit_type, cloned, flatten, is_none, strip_prefix, unwrap_or</code>
- [L97](../../../native/hots-native-app/src/analysis/mod.rs#L97) <code>pub fn Faces::round(&amp;self, painter: &amp;egui::Painter, place: u8, at: Pos2, radius: f32, ring: Color32)</code> Вызовы и конструкции <code>circle_filled, mix, min, with_texture, vertex, angled</code>
- [L119](../../../native/hots-native-app/src/analysis/mod.rs#L119) <code>pub fn line(painter: &amp;egui::Painter, rect: Rect, text: &amp;str, font: FontId, color: Color32, align: Align2) -&gt; Rect</code> A line of text that does not leave its place. · Вызовы и конструкции <code>simple_singleline, truncate_at_width, width, layout_job, align_size_within_rect, size</code>
- [L128](../../../native/hots-native-app/src/analysis/mod.rs#L128) <code>fn nicks_into(players: &amp;mut [replay_analytics::report::Player], card: &amp;hots_replay_card::Card)</code> The report knows the players by their heroes. The pages show the nick before the hero: the nicks are on the match&#x27;s card. · Вызовы и конструкции <code>letters_of_nicks, player, filter, is_empty</code>
- [L137](../../../native/hots-native-app/src/analysis/mod.rs#L137) <code>fn called(name: &amp;str) -&gt; (String, String)</code> The name of a replay&#x27;s file as the game makes it: the day and the time, then the map. · Вызовы и конструкции <code>let, split_once, split, next, checked_sub, known</code>
- [L150](../../../native/hots-native-app/src/analysis/mod.rs#L150) <code>fn length(loops: u32) -&gt; String</code>
- [L155](../../../native/hots-native-app/src/analysis/mod.rs#L155) <code>fn Analysis::is_done(&amp;mut self, name: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>is_none_or, elapsed, from_secs, clear, now, entry</code>
- [L162](../../../native/hots-native-app/src/analysis/mod.rs#L162) <code>fn Analysis::ask(&amp;mut self, entry: &amp;ReplayEntry)</code> Вызовы и конструкции <code>remove, is_some_and, any, push_back</code>
- [L170](../../../native/hots-native-app/src/analysis/mod.rs#L170) <code>pub fn Analysis::ask_for(&amp;mut self, path: &amp;Path, loops: u32)</code> The same for the match the engine shows. · Вызовы и конструкции <code>file_stem, unwrap_or_default, to_string_lossy, into_owned, ask, own_build</code>
- [L175](../../../native/hots-native-app/src/analysis/mod.rs#L175) <code>fn Analysis::price(&amp;mut self, name: &amp;str, path: &amp;Path)</code> The match is played once more: of the first time only the report is left, and the prices need all of it. · Вызовы и конструкции <code>schema, header, insert, ask, to_string_lossy, into_owned</code>
- [L187](../../../native/hots-native-app/src/analysis/mod.rs#L187) <code>pub fn Analysis::progress(&amp;self, name: &amp;str) -&gt; Progress</code> Вызовы и конструкции <code>Goes, is_judging, max, any, map_or, Failed</code>
- [L195](../../../native/hots-native-app/src/analysis/mod.rs#L195) <code>fn Analysis::look_into(&amp;mut self, name: &amp;str, path: &amp;Path)</code> Вызовы и конструкции <code>read, card, nicks_into, insert</code>
- [L210](../../../native/hots-native-app/src/analysis/mod.rs#L210) <code>fn Analysis::work(&amp;mut self, context: &amp;egui::Context)</code> One match after another: each takes gigabytes and a processor&#x27;s core. · Вызовы и конструкции <code>take, insert, is_some_and, look_into, let, is_empty</code>
- [L242](../../../native/hots-native-app/src/analysis/mod.rs#L242) <code>pub fn Analysis::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>values</code>
- [L251](../../../native/hots-native-app/src/analysis/mod.rs#L251) <code>pub fn go_on(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Every picture, whatever page is shown. · Вызовы и конструкции <code>work, is_none, handed_over, show_the_moment, is_some, request_repaint_after</code>
- [L265](../../../native/hots-native-app/src/analysis/mod.rs#L265) <code>fn handed_over() -&gt; Option&lt;Wish&gt;</code> Вызовы и конструкции <code>swap, var, remove_var, var_os, split, filter_map</code>
- [L278](../../../native/hots-native-app/src/analysis/mod.rs#L278) <code>fn show_the_moment(app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>take, is_some, has_failed, Opening, is_preparing, unwrap_or</code>
- [L323](../../../native/hots-native-app/src/analysis/mod.rs#L323) <code>pub fn page(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>palette_of, take, frame, fill, inner_margin, show</code>
- [L366](../../../native/hots-native-app/src/analysis/mod.rs#L366) <code>fn list(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, analysis: &amp;mut Analysis, p: &amp;Palette)</code> Вызовы и конструкции <code>add_space, horizontal, label, semibold, color, segmented</code>
- [L432](../../../native/hots-native-app/src/analysis/mod.rs#L432) <code>fn row(ui: &amp;mut egui::Ui, analysis: &amp;mut Analysis, entry: &amp;ReplayEntry, map: &amp;str, date: &amp;str, done: bool, size: Vec2, p: &amp;Palette)</code> Вызовы и конструкции <code>let, allocate_exact_size, spacing, min, click, hover</code>
- [L502](../../../native/hots-native-app/src/analysis/mod.rs#L502) <code>fn has_player(card: &amp;Card, needle: &amp;str) -&gt; bool</code> Is one of the players of the match called so (a part of the nick or of the BattleTag)? &#96;needle&#96; is in small letters. · Вызовы и конструкции <code>filter, any, as_deref, unwrap_or, to_lowercase, contains</code>
- [L507](../../../native/hots-native-app/src/analysis/mod.rs#L507) <code>fn nicks(ui: &amp;mut egui::Ui, card: &amp;Card, place: Rect, p: &amp;Palette)</code> The two sides of a match by their nicks, one line each; the winners have the cup. Who played whom is told under the pointer. · Вызовы и конструкции <code>height, top, from_min_max, left, right, line</code>
- [L531](../../../native/hots-native-app/src/analysis/mod.rs#L531) <code>pub fn automation(app: &amp;mut NativeApp, words: &amp;str) -&gt; Result&lt;(), String&gt;</code> Lines of the automation: &#96;analysis run&#124;open PART OF A NAME&#96;, &#96;analysis tab&#124;hero&#124;part&#124;choose&#124;side ...&#96;, &#96;analysis show&#124;play&#96;. · Вызовы и конструкции <code>let, trim, split_once, unwrap_or, find, contains</code>

## [native/hots-native-app/src/analysis/outside.rs](../../../native/hots-native-app/src/analysis/outside.rs)

What other pages take from this one: a match to be gone through, a report to be opened, a hero&#x27;s round picture.

Типы и модули <code>Face, Heads</code>

- [L10](../../../native/hots-native-app/src/analysis/outside.rs#L10) <code>pub fn ask(app: &amp;mut NativeApp, path: &amp;Path) -&gt; Result&lt;String, String&gt;</code> The match goes behind the others that wait; the name its report will have. · Вызовы и конструкции <code>schema, header, plays, file_stem, unwrap_or_default, to_string_lossy</code>
- [L21](../../../native/hots-native-app/src/analysis/outside.rs#L21) <code>pub fn open(app: &amp;mut NativeApp, name: &amp;str, path: &amp;Path, card: &amp;hots_replay_card::Card) -&gt; Result&lt;(), String&gt;</code> &#96;card&#96;: who played, for the replay itself may not be here. · Вызовы и конструкции <code>read, nicks_into</code>
- [L32](../../../native/hots-native-app/src/analysis/outside.rs#L32) <code>pub fn Heads::look(&amp;mut self, context: &amp;egui::Context, app: &amp;mut NativeApp, unit: Option&lt;&amp;str&gt;, hero: &amp;str)</code> Вызовы и конструкции <code>unwrap_or, is_some_and, is_some, map_or, cloned, flatten</code>
- [L45](../../../native/hots-native-app/src/analysis/outside.rs#L45) <code>pub fn Heads::round(&amp;self, painter: &amp;egui::Painter, unit: Option&lt;&amp;str&gt;, hero: &amp;str, at: Pos2, radius: f32, ring: Color32)</code> Вызовы и конструкции <code>unwrap_or, cloned, unwrap_or_else, chars, take, round</code>

## [native/hots-native-app/src/analysis/presses.rs](../../../native/hots-native-app/src/analysis/presses.rs)

The ultimates of a match, one after another: how many each could have reached and did, what the judge says of it (replay-analytics, j_buttons.rs),

Типы и модули <code>Row</code>

- [L13](../../../native/hots-native-app/src/analysis/presses.rs#L13) <code>pub fn read(name: &amp;str) -&gt; Option&lt;Vec&lt;Priced&gt;&gt;</code> Вызовы и конструкции <code>from_slice, read, prices_of</code>
- [L16](../../../native/hots-native-app/src/analysis/presses.rs#L16) <code>fn called(ability: &amp;str, hero: &amp;str, unit: &amp;str) -&gt; String</code> Вызовы и конструкции <code>heroes, find, as_deref, or_else, ability_name, unwrap_or_else</code>
- [L34](../../../native/hots-native-app/src/analysis/presses.rs#L34) <code>pub fn page(ui: &amp;mut egui::Ui, open: &amp;mut Open, faces: &amp;Faces, p: &amp;Palette, progress: Option&lt;(f32, String)&gt;, said: &amp;mut Said)</code> Which of the two is shown first: the biggest mistakes or the time. · Вызовы и конструкции <code>filter, extend, sort_by_key, horizontal, label, size</code>

## [native/hots-native-app/src/analysis/report.rs](../../../native/hots-native-app/src/analysis/report.rs)

One match: what decided it, then its heroes, its numbers, its moments and its map.

Типы и модули <code>Tab, Open, Said</code>

- [L57](../../../native/hots-native-app/src/analysis/report.rs#L57) <code>pub fn Open::read(name: &amp;str, path: &amp;Path) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>read, map_err, from_slice, json, report_of, picture_of</code>
- [L95](../../../native/hots-native-app/src/analysis/report.rs#L95) <code>fn Open::mistakes(&amp;self, side: u8) -&gt; Vec&lt;(usize, &amp;Moment)&gt;</code> The mistakes of a side in the order of time, with their numbers in the report. · Вызовы и конструкции <code>enumerate, filter</code>
- [L98](../../../native/hots-native-app/src/analysis/report.rs#L98) <code>fn Open::choose_the_worst(&amp;mut self)</code> Вызовы и конструкции <code>mistakes, into_iter, max_by, total_cmp</code>
- [L101](../../../native/hots-native-app/src/analysis/report.rs#L101) <code>pub fn Open::chosen_moment(&amp;self) -&gt; Option&lt;(u32, Option&lt;[f32; 2]&gt;)&gt;</code>
- [L104](../../../native/hots-native-app/src/analysis/report.rs#L104) <code>pub fn Open::told(&amp;self) -&gt; serde_json::Value</code>
- [L107](../../../native/hots-native-app/src/analysis/report.rs#L107) <code>pub fn Open::automation(&amp;mut self, what: &amp;str, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>map_err, number, ok_or, choose_the_worst</code>
- [L137](../../../native/hots-native-app/src/analysis/report.rs#L137) <code>fn number(v: f64, digits: usize) -&gt; String</code> Вызовы и конструкции <code>abs, let, split_once, map_or, as_str, chars</code>
- [L152](../../../native/hots-native-app/src/analysis/report.rs#L152) <code>fn told(v: f64, unit: Unit) -&gt; String</code> Вызовы и конструкции <code>fract, abs, number, short</code>
- [L165](../../../native/hots-native-app/src/analysis/report.rs#L165) <code>fn standing(metric: &amp;Metric, place: u8) -&gt; Option&lt;(usize, usize)&gt;</code> Places in the order from the best; the same value has the same place. · Вызовы и конструкции <code>copied, flatten, filter, count, any, then_some</code>
- [L176](../../../native/hots-native-app/src/analysis/report.rs#L176) <code>fn explained(response: Response, metric: &amp;Metric, more: &amp;str)</code> How a number is counted, and which way is good. · Вызовы и конструкции <code>as_str, into_iter, filter, is_empty, join, tip</code>
- [L186](../../../native/hots-native-app/src/analysis/report.rs#L186) <code>fn card&lt;R&gt;(ui: &amp;mut egui::Ui, p: &amp;Palette, inside: impl FnOnce(&amp;mut egui::Ui) -&gt; R) -&gt; R</code> Вызовы и конструкции <code>fill, stroke, corner_radius, inner_margin, symmetric, show</code>
- [L196](../../../native/hots-native-app/src/analysis/report.rs#L196) <code>fn title(ui: &amp;mut egui::Ui, text: &amp;str, p: &amp;Palette)</code> Вызовы и конструкции <code>label, semibold, color</code>
- [L199](../../../native/hots-native-app/src/analysis/report.rs#L199) <code>fn note(ui: &amp;mut egui::Ui, text: impl Into&lt;String&gt;, p: &amp;Palette)</code> Вызовы и конструкции <code>label, size, color</code>
- [L203](../../../native/hots-native-app/src/analysis/report.rs#L203) <code>fn columns(ui: &amp;mut egui::Ui, left: f32, first: impl FnOnce(&amp;mut egui::Ui), second: impl FnOnce(&amp;mut egui::Ui))</code> Two columns, each from the top; &#96;left&#96;: the share of the first. · Вызовы и конструкции <code>available_width, floor, horizontal_top, spacing_mut, allocate_ui_with_layout, top_down</code>
- [L221](../../../native/hots-native-app/src/analysis/report.rs#L221) <code>pub fn show(ui: &amp;mut egui::Ui, open: &amp;mut Open, faces: &amp;Faces, p: &amp;Palette, progress: Option&lt;(f32, String)&gt;) -&gt; Said</code> &#96;progress&#96;: how far the prices of its ultimates are, and in words. · Вызовы и конструкции <code>available_width, scope, set_max_width, head, add_space, vertical</code>
- [L248](../../../native/hots-native-app/src/analysis/report.rs#L248) <code>fn head(ui: &amp;mut egui::Ui, open: &amp;mut Open, faces: &amp;Faces, p: &amp;Palette, said: &amp;mut Said)</code> Вызовы и конструкции <code>add_space, let, called, horizontal, icon_button, clicked</code>
- [L296](../../../native/hots-native-app/src/analysis/report.rs#L296) <code>fn main(ui: &amp;mut egui::Ui, open: &amp;mut Open, faces: &amp;Faces, p: &amp;Palette, said: &amp;mut Said)</code> ---------------------------------------------------------------- the short answer · Вызовы и конструкции <code>enumerate, filter, extend, find, card, horizontal</code>
- [L366](../../../native/hots-native-app/src/analysis/report.rs#L366) <code>fn mistakes_of(open: &amp;Open) -&gt; Vec&lt;(usize, usize, Moment)&gt;</code> Вызовы и конструкции <code>mistakes, into_iter, enumerate</code>
- [L370](../../../native/hots-native-app/src/analysis/report.rs#L370) <code>fn mistake(ui: &amp;mut egui::Ui, report: &amp;Report, number: usize, moment: &amp;Moment, is_chosen: bool, p: &amp;Palette) -&gt; bool</code> A row that can be chosen: a mark, two lines, something at the right. True: it was pressed. · Вызовы и конструкции <code>row, let, allocate_exact_size, spacing, hover, painter</code>
- [L377](../../../native/hots-native-app/src/analysis/report.rs#L377) <code>fn row(ui: &amp;mut egui::Ui, is_chosen: bool, p: &amp;Palette, mark: impl FnOnce(&amp;mut egui::Ui, &amp;Moment), moment: &amp;Moment, report: &amp;Report, right: Option&lt;String&gt;) -&gt; bool</code> Вызовы и конструкции <code>next_auto_id, corner_radius, inner_margin, symmetric, painter, add</code>
- [L414](../../../native/hots-native-app/src/analysis/report.rs#L414) <code>fn sides(ui: &amp;mut egui::Ui, report: &amp;Report, wanted: impl Fn(&amp;Metric) -&gt; bool, p: &amp;Palette)</code> Values of the two sides beside each other. · Вызовы и конструкции <code>horizontal, let, allocate_exact_size, available_width, hover, left_center</code>
- [L465](../../../native/hots-native-app/src/analysis/report.rs#L465) <code>fn scene(ui: &amp;mut egui::Ui, open: &amp;mut Open, faces: &amp;Faces, p: &amp;Palette, said: &amp;mut Said)</code> The chosen moment on the map, and the ways into the replay. · Вызовы и конструкции <code>card, title, note, add, semibold, clock</code>
- [L520](../../../native/hots-native-app/src/analysis/report.rs#L520) <code>fn heroes(ui: &amp;mut egui::Ui, open: &amp;mut Open, faces: &amp;Faces, p: &amp;Palette)</code> ---------------------------------------------------------------- one hero · Вызовы и конструкции <code>card, horizontal, spacing_mut, available_width, floor, enumerate</code>
- [L610](../../../native/hots-native-app/src/analysis/report.rs#L610) <code>fn talent_name(id: &amp;str, hero: &amp;str) -&gt; String</code> The talent as the game calls it. One the program&#x27;s list does not know yet (a new hero&#x27;s) keeps the name it has in the game&#x27;s data. · Вызовы и конструкции <code>talent, map_or_else, in_words</code>
- [L613](../../../native/hots-native-app/src/analysis/report.rs#L613) <code>pub(super) fn in_words(id: &amp;str, hero: &amp;str) -&gt; String</code> Вызовы и конструкции <code>strip_prefix, unwrap_or, chars, is_uppercase, last, is_some_and</code>
- [L626](../../../native/hots-native-app/src/analysis/report.rs#L626) <code>fn table(ui: &amp;mut egui::Ui, open: &amp;mut Open, faces: &amp;Faces, p: &amp;Palette)</code> ---------------------------------------------------------------- all ten side by side · Вызовы и конструкции <code>into_iter, filter, any, title, first, map_or</code>
- [L720](../../../native/hots-native-app/src/analysis/report.rs#L720) <code>fn moments(ui: &amp;mut egui::Ui, open: &amp;mut Open, faces: &amp;Faces, p: &amp;Palette, said: &amp;mut Said)</code> ---------------------------------------------------------------- all moments · Вызовы и конструкции <code>title, extend, into_iter, filter, any, title_of</code>
- [L768](../../../native/hots-native-app/src/analysis/report.rs#L768) <code>fn over_the_map(ui: &amp;mut egui::Ui, open: &amp;mut Open, faces: &amp;Faces, p: &amp;Palette)</code> ---------------------------------------------------------------- the map over the match · Вызовы и конструкции <code>borrow, is_empty, find, card, title, note</code>

## [native/hots-native-app/src/analysis/run.rs](../../../native/hots-native-app/src/analysis/run.rs)

A replay is gone through for the analysis. The engine&#x27;s memory has one place in a process, and the client&#x27;s own engine has it: so the

Типы и модули <code>Said, Run, Patches, Rounds</code>

- [L32](../../../native/hots-native-app/src/analysis/run.rs#L32) <code>pub fn folder() -&gt; PathBuf</code> Вызовы и конструкции <code>local, join</code>
- [L36](../../../native/hots-native-app/src/analysis/run.rs#L36) <code>pub fn kept(name: &amp;str) -&gt; PathBuf</code> The report&#x27;s place without its end. · Вызовы и конструкции <code>folder, join</code>
- [L39](../../../native/hots-native-app/src/analysis/run.rs#L39) <code>fn with(path: &amp;Path, end: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>as_os_str</code>
- [L44](../../../native/hots-native-app/src/analysis/run.rs#L44) <code>pub fn report_of(name: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>with, kept</code>
- [L48](../../../native/hots-native-app/src/analysis/run.rs#L48) <code>pub fn holo_of(name: &amp;str) -&gt; PathBuf</code> What the holograms over the match are made of (ar/fight.rs). · Вызовы и конструкции <code>with, kept</code>
- [L52](../../../native/hots-native-app/src/analysis/run.rs#L52) <code>pub fn prices_of(name: &amp;str) -&gt; PathBuf</code> What the ultimates were worth (replay-analytics, prices.rs). · Вызовы и конструкции <code>with, kept</code>
- [L55](../../../native/hots-native-app/src/analysis/run.rs#L55) <code>pub fn patches_of(old: u32, new: u32) -&gt; PathBuf</code> Вызовы и конструкции <code>folder, join</code>
- [L58](../../../native/hots-native-app/src/analysis/run.rs#L58) <code>pub fn picture_of(name: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>with, kept</code>
- [L65](../../../native/hots-native-app/src/analysis/run.rs#L65) <code>pub fn is_step()</code> ---------------------------------------------------------------- the other process The first thing of &#96;main&#96;: this run may be a step of an analysis and nothing else. · Вызовы и конструкции <code>var, as_str, play, live, price, patch</code>
- [L81](../../../native/hots-native-app/src/analysis/run.rs#L81) <code>fn play() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>own_build, without_a_picture, spawn, sleep, from_millis, read_volatile</code>
- [L97](../../../native/hots-native-app/src/analysis/run.rs#L97) <code>fn live() -&gt; Result&lt;(), String&gt;</code> The engine as a laboratory of another step (replay-analytics, lab.rs): it is spoken to by lines and answers by lines. · Вызовы и конструкции <code>without_a_picture, own_build, spawn, sleep, from_secs, stdout</code>
- [L110](../../../native/hots-native-app/src/analysis/run.rs#L110) <code>fn an_engine(image: &amp;str, stream: &amp;Path) -&gt; Result&lt;Command, String&gt;</code> Вызовы и конструкции <code>strip_prefix, map_or, map_err, plays, current_exe, to_string</code>
- [L119](../../../native/hots-native-app/src/analysis/run.rs#L119) <code>fn a_scene(build: u32) -&gt; Result&lt;PathBuf, String&gt;</code> Вызовы и конструкции <code>scene_without_a_replay</code>
- [L122](../../../native/hots-native-app/src/analysis/run.rs#L122) <code>fn is_a_laboratory(work: PathBuf)</code> Вызовы и конструкции <code>lies_at</code>
- [L125](../../../native/hots-native-app/src/analysis/run.rs#L125) <code>fn done(k: usize, many: usize, what: &amp;str)</code> Вызовы и конструкции <code>stdout, is_err, exit</code>
- [L130](../../../native/hots-native-app/src/analysis/run.rs#L130) <code>fn word(name: &amp;str) -&gt; Result&lt;PathBuf, String&gt;</code> Вызовы и конструкции <code>var_os, ok_or_else</code>
- [L134](../../../native/hots-native-app/src/analysis/run.rs#L134) <code>fn keep(file: &amp;Path, what: &amp;impl serde::Serialize) -&gt; Result&lt;(), String&gt;</code> Whole or not at all: a report that is half there would be taken for one. · Вызовы и конструкции <code>with, to_vec, map_err, to_string, write, rename</code>
- [L139](../../../native/hots-native-app/src/analysis/run.rs#L139) <code>fn price() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>args_os, nth, ok_or, is_a_laboratory, with_file_name, image_of</code>
- [L146](../../../native/hots-native-app/src/analysis/run.rs#L146) <code>fn patch() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>var, map_err, split, word, is_a_laboratory, args_os</code>
- [L155](../../../native/hots-native-app/src/analysis/run.rs#L155) <code>fn rounds() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>from_str, var, map_err, to_string, word, is_a_laboratory</code>
- [L168](../../../native/hots-native-app/src/analysis/run.rs#L168) <code>fn judge() -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>args_os, nth, ok_or, open, word, keep</code>
- [L198](../../../native/hots-native-app/src/analysis/run.rs#L198) <code>fn Run::drop(&amp;mut self)</code> Вызовы и конструкции <code>stop</code>
- [L202](../../../native/hots-native-app/src/analysis/run.rs#L202) <code>fn stop(said: &amp;Mutex&lt;Said&gt;)</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner, kill</code>
- [L217](../../../native/hots-native-app/src/analysis/run.rs#L217) <code>fn Patches::drop(&amp;mut self)</code> Вызовы и конструкции <code>stop</code>
- [L223](../../../native/hots-native-app/src/analysis/run.rs#L223) <code>pub fn Patches::start([old, new]: [u32; 2], heroes: &amp;str, against: &amp;str, level: u8, duels: u32, wake: impl Fn() + Send + &#x27;static) -&gt; Self</code> &#96;heroes&#96;: ids with commas, &quot;changed&quot;, &quot;all&quot;, or &quot;-&quot; for the numbers of the balance alone. · Вызовы и конструкции <code>let, spawn, folder, join, in_a_folder, current_exe</code>
- [L240](../../../native/hots-native-app/src/analysis/run.rs#L240) <code>pub fn Patches::done(&amp;self) -&gt; Option&lt;(usize, usize, String)&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L243](../../../native/hots-native-app/src/analysis/run.rs#L243) <code>pub fn Patches::waits(&amp;self) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L246](../../../native/hots-native-app/src/analysis/run.rs#L246) <code>pub fn Patches::ended(&amp;self) -&gt; Option&lt;Result&lt;(), String&gt;&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L257](../../../native/hots-native-app/src/analysis/run.rs#L257) <code>fn Rounds::drop(&amp;mut self)</code> Вызовы и конструкции <code>stop, remove_file</code>
- [L263](../../../native/hots-native-app/src/analysis/run.rs#L263) <code>pub fn Rounds::start(replay: &amp;Path, build: u32, asked: &amp;replay_analytics::rounds::Asked, wake: impl Fn() + Send + &#x27;static) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>plays, fetch_add, let, folder, join, to_string</code>
- [L286](../../../native/hots-native-app/src/analysis/run.rs#L286) <code>pub fn Rounds::told(&amp;self) -&gt; Option&lt;replay_analytics::rounds::Told&gt;</code> Вызовы и конструкции <code>from_slice, read</code>
- [L289](../../../native/hots-native-app/src/analysis/run.rs#L289) <code>pub fn Rounds::done(&amp;self) -&gt; Option&lt;(usize, usize, String)&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L292](../../../native/hots-native-app/src/analysis/run.rs#L292) <code>pub fn Rounds::waits(&amp;self) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L295](../../../native/hots-native-app/src/analysis/run.rs#L295) <code>pub fn Rounds::ended(&amp;self) -&gt; Option&lt;Result&lt;(), String&gt;&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L300](../../../native/hots-native-app/src/analysis/run.rs#L300) <code>pub fn Run::start(path: &amp;Path, build: u32, loops: u32, prices: bool, wake: impl Fn() + Send + &#x27;static) -&gt; Self</code> Вызовы и конструкции <code>file_stem, unwrap_or_default, to_string_lossy, into_owned, let, kept</code>
- [L313](../../../native/hots-native-app/src/analysis/run.rs#L313) <code>pub fn Run::done(&amp;self) -&gt; Option&lt;(usize, usize, String)&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L316](../../../native/hots-native-app/src/analysis/run.rs#L316) <code>pub fn Run::waits(&amp;self) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L319](../../../native/hots-native-app/src/analysis/run.rs#L319) <code>pub fn Run::at(&amp;self) -&gt; u32</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L322](../../../native/hots-native-app/src/analysis/run.rs#L322) <code>pub fn Run::is_judging(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L325](../../../native/hots-native-app/src/analysis/run.rs#L325) <code>pub fn Run::ended(&amp;self) -&gt; Option&lt;Result&lt;(), String&gt;&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L330](../../../native/hots-native-app/src/analysis/run.rs#L330) <code>fn go(stream: &amp;Path, replay: &amp;Path, to: &amp;Path, build: u32, prices: bool, shared: &amp;Mutex&lt;Said&gt;, wake: &amp;dyn Fn()) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>plays, memory_left, in_a_folder, play_and_judge</code>
- [L341](../../../native/hots-native-app/src/analysis/run.rs#L341) <code>fn in_a_folder(stream: &amp;Path, work: impl FnOnce() -&gt; Result&lt;(), String&gt;) -&gt; Result&lt;(), String&gt;</code> &#96;work&#96; has the folder of this stream for itself; afterwards the folder is gone. · Вызовы и конструкции <code>leftovers, create_dir_all, with_file_name, map_err, write, create</code>
- [L352](../../../native/hots-native-app/src/analysis/run.rs#L352) <code>fn play_and_judge(stream: &amp;Path, replay: &amp;Path, to: &amp;Path, build: u32, prices: bool, shared: &amp;Mutex&lt;Said&gt;, wake: &amp;dyn Fn()) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>current_exe, map_err, to_string, arg, image, env</code>
- [L388](../../../native/hots-native-app/src/analysis/run.rs#L388) <code>fn through(mut command: Command, shared: &amp;Mutex&lt;Said&gt;, wake: &amp;dyn Fn()) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>spawn, map_err, let, take, lock, unwrap_or_else</code>
- [L438](../../../native/hots-native-app/src/analysis/run.rs#L438) <code>fn clean(stream: &amp;Path)</code> Only what &#96;Run&#96; has made there itself. · Вызовы и конструкции <code>sleep, from_millis, remove_dir_all, with_file_name, is_ok</code>
- [L447](../../../native/hots-native-app/src/analysis/run.rs#L447) <code>fn leftovers()</code> What a client that ended in the middle has left. · Вызовы и конструкции <code>read_dir, folder, into_iter, flatten, file_name, to_string_lossy</code>

## [native/hots-native-app/src/animations/dialog.rs](../../../native/hots-native-app/src/animations/dialog.rs)

The system&#x27;s own window to choose files, on a thread of its own: the client goes on drawing meanwhile.

Типы и модули <code>OpenFileName</code>

- [L45](../../../native/hots-native-app/src/animations/dialog.rs#L45) <code>pub fn choose(title: &amp;str, kinds: &amp;str, endings: &amp;str) -&gt; Receiver&lt;Vec&lt;PathBuf&gt;&gt;</code> &#96;kinds&#96;: what they are called and &#96;*.a;*.b&#96;. Nothing comes when nothing was chosen. · Вызовы и конструкции <code>ask</code>
- [L49](../../../native/hots-native-app/src/animations/dialog.rs#L49) <code>pub fn place_for(title: &amp;str, kinds: &amp;str, ending: &amp;str, name: &amp;str) -&gt; Receiver&lt;Vec&lt;PathBuf&gt;&gt;</code> Where a new file is to be written: &#96;name&#96; is what it would be called, &#96;ending&#96; what it gets when the user wrote none. · Вызовы и конструкции <code>ask</code>
- [L52](../../../native/hots-native-app/src/animations/dialog.rs#L52) <code>fn ask(title: &amp;str, kinds: &amp;str, endings: &amp;str, ending: &amp;str, name: &amp;str, flags: u32, window: unsafe extern &quot;system&quot; fn(*mut OpenFileName) -&gt; i32) -&gt; Receiver&lt;Vec&lt;PathBuf&gt;&gt;</code> Вызовы и конструкции <code>encode_utf16, chain, let, wide, resize, channel</code>

## [native/hots-native-app/src/animations/gltf.rs](../../../native/hots-native-app/src/animations/gltf.rs)

Animations between the client and the programs people make them in (Blender and others): glTF 2.0, &#96;.glb&#96; or &#96;.gltf&#96;.

Типы и модули <code>Out, In, Channel, tests</code>

- [L20](../../../native/hots-native-app/src/animations/gltf.rs#L20) <code>pub fn at_rest(bones: &amp;[Bone]) -&gt; Vec&lt;Matrix&gt;</code> Where the bones stand in the model at rest. · Вызовы и конструкции <code>with_capacity, unwrap_or, matrix, copied, map_or, then</code>
- [L38](../../../native/hots-native-app/src/animations/gltf.rs#L38) <code>fn Out::put(&amp;mut self, bytes: &amp;[u8], count: usize, kind: &amp;str, component: u32, bounds: Option&lt;(Vec&lt;f32&gt;, Vec&lt;f32&gt;)&gt;) -&gt; usize</code> Вызовы и конструкции <code>extend_from_slice</code>
- [L51](../../../native/hots-native-app/src/animations/gltf.rs#L51) <code>fn Out::reals&lt;const N: usize&gt;(&amp;mut self, all: &amp;[[f32; N]], bounded: bool) -&gt; usize</code> Вызовы и конструкции <code>flatten, flat_map, to_le_bytes, reduce, unwrap_or, copied</code>
- [L59](../../../native/hots-native-app/src/animations/gltf.rs#L59) <code>fn sticks(bones: &amp;[Bone], places: &amp;[Matrix]) -&gt; (Vec&lt;[f32; 3]&gt;, Vec&lt;u16&gt;, Vec&lt;u32&gt;)</code> A stick from each bone to its children: thick near the bone, a point at the child. · Вызовы и конструкции <code>let, enumerate, filter, from_fn, sqrt, abs</code>
- [L90](../../../native/hots-native-app/src/animations/gltf.rs#L90) <code>pub fn write(skeleton: &amp;Skeleton, clip: Option&lt;&amp;Clip&gt;) -&gt; Vec&lt;u8&gt;</code> The skeleton as a &#96;.glb&#96;, with the clip when there is one. · Вызовы и конструкции <code>at_rest, then, matrix, enumerate, unwrap_or, filter</code>
- [L164](../../../native/hots-native-app/src/animations/gltf.rs#L164) <code>fn number(bytes: &amp;[u8], at: usize) -&gt; Option&lt;u32&gt;</code> Вызовы и конструкции <code>from_le_bytes, try_into</code>
- [L167](../../../native/hots-native-app/src/animations/gltf.rs#L167) <code>fn from_base64(text: &amp;str) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>let, bytes</code>
- [L180](../../../native/hots-native-app/src/animations/gltf.rs#L180) <code>fn In::open(path: &amp;Path) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>read, map_err, to_string, take, parent</code>
- [L184](../../../native/hots-native-app/src/animations/gltf.rs#L184) <code>fn In::take(bytes: &amp;[u8], beside: Option&lt;&amp;Path&gt;) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>let, starts_with, number, ok_or, checked_add, from_slice</code>
- [L211](../../../native/hots-native-app/src/animations/gltf.rs#L211) <code>fn In::reals(&amp;self, accessor: &amp;Value) -&gt; Option&lt;(Vec&lt;f32&gt;, usize)&gt;</code> The numbers of an accessor, so many of them together. · Вызовы и конструкции <code>as_u64, as_str, unwrap_or, checked_add, map_or, with_capacity</code>
- [L252](../../../native/hots-native-app/src/animations/gltf.rs#L252) <code>fn Channel::at(&amp;self, time: f32) -&gt; [f32; 4]</code> Вызовы и конструкции <code>partition_point, saturating_sub, from_fn, one, max, let</code>
- [L276](../../../native/hots-native-app/src/animations/gltf.rs#L276) <code>fn stands(node: &amp;Value) -&gt; Local</code> Вызовы и конструкции <code>as_array, as_f64, unwrap_or, some, filter, from_fn</code>
- [L285](../../../native/hots-native-app/src/animations/gltf.rs#L285) <code>fn bone_of(skeleton: &amp;Skeleton, name: &amp;str) -&gt; Option&lt;usize&gt;</code> The bone a joint is called after: programs put &#96;.001&#96; behind a name they had already. · Вызовы и конструкции <code>position, is_empty, eq_ignore_ascii_case, or_else, let, rsplit_once</code>
- [L293](../../../native/hots-native-app/src/animations/gltf.rs#L293) <code>pub fn read(path: &amp;Path, skeleton: &amp;Skeleton) -&gt; Result&lt;Vec&lt;Clip&gt;, String&gt;</code> All the animations of a file, for this skeleton. · Вызовы и конструкции <code>file_stem, to_string_lossy, into_owned, unwrap_or_default, clips, open</code>
- [L297](../../../native/hots-native-app/src/animations/gltf.rs#L297) <code>fn clips(file: &amp;In, skeleton: &amp;Skeleton, name: &amp;str) -&gt; Result&lt;Vec&lt;Clip&gt;, String&gt;</code> Вызовы и конструкции <code>as_array, cloned, unwrap_or_default, enumerate, into_iter, flatten</code>
- [L402](../../../native/hots-native-app/src/animations/gltf.rs#L402) <code>pub fn read_pose(path: &amp;Path, skeleton: &amp;Skeleton) -&gt; Result&lt;Clip, String&gt;</code> A dance of tools/dance: how many bones there are, then for each of sixty pictures a second and each bone its axes and origin in the model. · Вызовы и конструкции <code>read, map_err, to_string, number, unwrap_or, from_fn</code>
- [L427](../../../native/hots-native-app/src/animations/gltf.rs#L427) <code>fn arm() -&gt; Skeleton</code> Вызовы и конструкции <code>bone</code>
- [L435](../../../native/hots-native-app/src/animations/gltf.rs#L435) <code>fn wave(skeleton: &amp;Skeleton) -&gt; Clip</code> Вызовы и конструкции <code>sin, then, cos, matrix, turned, to_vec</code>
- [L444](../../../native/hots-native-app/src/animations/gltf.rs#L444) <code>fn same(a: &amp;Clip, b: &amp;Clip)</code> Вызовы и конструкции <code>zip, let, matrix, flatten, all, abs</code>
- [L455](../../../native/hots-native-app/src/animations/gltf.rs#L455) <code>fn out_and_back()</code> Вызовы и конструкции <code>arm, wave, write, clips, take, same</code>
- [L468](../../../native/hots-native-app/src/animations/gltf.rs#L468) <code>fn other_axes_are_the_same_movement()</code> A program that gives every joint axes of its own, as Blender&#x27;s importer does. · Вызовы и конструкции <code>arm, wave, matrix, back, then, iter_mut</code>

## [native/hots-native-app/src/animations/mod.rs](../../../native/hots-native-app/src/animations/mod.rs)

Animations of one&#x27;s own: the files (&#96;*.tfanim&#96;, play/clip.rs) in the user&#x27;s folder, their keys, and the window where they are taken in from

Типы и модули <code>dialog, gltf, Entry, Wish, Taken, Animations</code>

- [L36](../../../native/hots-native-app/src/animations/mod.rs#L36) <code>fn Entry::kin(&amp;self, skeleton: &amp;Skeleton) -&gt; f32</code> How much of it this skeleton has: the bones of the name, and as long as they were. The heroes share many names, but hardly any lengths: of the dances&#x27; bones another hero has a third at the most, though of the names up to three quarters. · Вызовы и конструкции <code>sqrt, find, eq_ignore_ascii_case, is_some_and, length, from_fn</code>
- [L46](../../../native/hots-native-app/src/animations/mod.rs#L46) <code>pub fn Entry::fits(&amp;self, skeleton: &amp;Skeleton) -&gt; bool</code> Вызовы и конструкции <code>kin</code>
- [L61](../../../native/hots-native-app/src/animations/mod.rs#L61) <code>fn Wish::new(engine: &amp;Engine, unit: u32, names: Vec&lt;String&gt;) -&gt; Self</code> Вызовы и конструкции <code>ask, Skeleton</code>
- [L88](../../../native/hots-native-app/src/animations/mod.rs#L88) <code>pub fn Animations::report(&amp;self) -&gt; serde_json::Value</code>
- [L94](../../../native/hots-native-app/src/animations/mod.rs#L94) <code>fn Animations::say(&amp;mut self, what: impl Into&lt;String&gt;, good: bool)</code>
- [L99](../../../native/hots-native-app/src/animations/mod.rs#L99) <code>pub fn folder() -&gt; PathBuf</code> Вызовы и конструкции <code>portable_state_root, join</code>
- [L102](../../../native/hots-native-app/src/animations/mod.rs#L102) <code>fn path_of(name: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>folder, join</code>
- [L114](../../../native/hots-native-app/src/animations/mod.rs#L114) <code>pub fn give()</code> Each is put into the user&#x27;s folder once and is his from then on: what he deletes or renames does not come back. · Вызовы и конструкции <code>folder, join, read_to_string, unwrap_or_default, lines, any</code>
- [L132](../../../native/hots-native-app/src/animations/mod.rs#L132) <code>fn look(known: Vec&lt;Entry&gt;) -&gt; Vec&lt;Entry&gt;</code> All that lie in the folder; what has not changed since &#96;known&#96; is not read again. · Вызовы и конструкции <code>read_dir, folder, into_iter, flatten, path, filter</code>
- [L145](../../../native/hots-native-app/src/animations/mod.rs#L145) <code>pub fn names() -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>look, into_iter</code>
- [L148](../../../native/hots-native-app/src/animations/mod.rs#L148) <code>fn clean(wish: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, trim_matches, trim, take, may_be_a_name</code>
- [L154](../../../native/hots-native-app/src/animations/mod.rs#L154) <code>fn good_name(wish: &amp;str) -&gt; String</code> A name that no other has yet. · Вызовы и конструкции <code>clean, find, path_of, exists, unwrap_or</code>
- [L158](../../../native/hots-native-app/src/animations/mod.rs#L158) <code>fn keep(clip: &amp;Clip, name: &amp;str) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>path_of, with_extension, create_dir_all, folder, write, rename</code>
- [L164](../../../native/hots-native-app/src/animations/mod.rs#L164) <code>fn renewed(clip: &amp;mut Clip) -&gt; Option&lt;Result&lt;String, String&gt;&gt;</code> The same movement anew, from Blender once more: it takes the place of the one before, with its key and how it is played. That one stays beside it as &#96;NAME.tfanim.old&#96;. None: there is no such one, or it is for another model. · Вызовы и конструкции <code>clean, read, path_of, filter, write, folder</code>
- [L172](../../../native/hots-native-app/src/animations/mod.rs#L172) <code>fn change(name: &amp;str, how: impl FnOnce(&amp;mut Clip)) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>read, path_of, map_err, to_string, how, keep</code>
- [L178](../../../native/hots-native-app/src/animations/mod.rs#L178) <code>fn short(model: &amp;str) -&gt; String</code> &quot;storm_hero_tracer_base&quot; is of no use to the user: the hero&#x27;s part of it. · Вызовы и конструкции <code>trim_start_matches, trim_end_matches, replace, chars, next, to_uppercase</code>
- [L186](../../../native/hots-native-app/src/animations/mod.rs#L186) <code>pub fn play(engine: &amp;mut Engine, unit: u32, name: &amp;str)</code> ---- playing This unit plays it from now on; an empty name: it stops. · Вызовы и конструкции <code>any, is_empty, send</code>
- [L194](../../../native/hots-native-app/src/animations/mod.rs#L194) <code>pub fn keys(engine: &amp;mut Engine)</code> The keys of this picture, after &#96;engine_keys::pressed&#96;. · Вызовы и конструкции <code>called, filter, is_empty</code>
- [L200](../../../native/hots-native-app/src/animations/mod.rs#L200) <code>fn fulfil(engine: &amp;mut Engine, wish: &amp;Wish, skeleton: Option&lt;&amp;Skeleton&gt;, playing: &amp;[(u32, String)])</code> Вызовы и конструкции <code>find, contains, play, zip, map_or, kin</code>
- [L221](../../../native/hots-native-app/src/animations/mod.rs#L221) <code>pub fn go_on(engine: &amp;mut Engine)</code> Every picture while a match runs. · Вызовы и конструкции <code>is_none_or, elapsed, from_secs, look, take, now</code>
- [L285](../../../native/hots-native-app/src/animations/mod.rs#L285) <code>fn taken(animations: &amp;mut Animations, told: Taken)</code> Вызовы и конструкции <code>let, say, renewed, good_name, keep, is_empty</code>
- [L313](../../../native/hots-native-app/src/animations/mod.rs#L313) <code>fn read_next(animations: &amp;mut Animations)</code> The next file of those that are to be taken in, on a thread of its own. · Вызовы и конструкции <code>first, cloned, extension, to_string_lossy, to_ascii_lowercase, unwrap_or_default</code>
- [L344](../../../native/hots-native-app/src/animations/mod.rs#L344) <code>fn export(animations: &amp;mut Animations)</code> The skeleton of the led hero for Blender, with an animation or without. · Вызовы и конструкции <code>is_none, say, as_deref, read, path_of, folder</code>
- [L366](../../../native/hots-native-app/src/animations/mod.rs#L366) <code>pub fn show_in_folder(file: &amp;Path)</code> Not in a trial: it would open windows on the user&#x27;s desktop. · Вызовы и конструкции <code>var_os, is_none, arg, spawn</code>
- [L373](../../../native/hots-native-app/src/animations/mod.rs#L373) <code>pub fn button(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> ---- the window · Вызовы и конструкции <code>icon_button, clicked</code>
- [L378](../../../native/hots-native-app/src/animations/mod.rs#L378) <code>pub fn window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>as_mut, filter, input, filter_map, extend, request_repaint_after</code>
- [L398](../../../native/hots-native-app/src/animations/mod.rs#L398) <code>fn body(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> Вызовы и конструкции <code>pal, filter, is_empty, cloned, unwrap_or_else, short</code>
- [L469](../../../native/hots-native-app/src/animations/mod.rs#L469) <code>fn row(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, one: &amp;Entry, all: &amp;[Entry], unit: Option&lt;u32&gt;)</code> Вызовы и конструкции <code>pal, is_none_or, fits, any, fill, stroke</code>
- [L540](../../../native/hots-native-app/src/animations/mod.rs#L540) <code>fn rename(engine: &amp;mut Engine, old: &amp;str, new: &amp;str)</code> Вызовы и конструкции <code>trim, is_empty, good_name, rename, path_of, animation_is</code>
- [L552](../../../native/hots-native-app/src/animations/mod.rs#L552) <code>fn delete(engine: &amp;mut Engine, name: &amp;str)</code> Вызовы и конструкции <code>remove_file, path_of, animation_is, say, to_string</code>
- [L561](../../../native/hots-native-app/src/animations/mod.rs#L561) <code>pub fn automation(engine: &amp;mut Engine, line: &amp;str) -&gt; Result&lt;(), String&gt;</code> anim window &#124; import FILE &#124; export [NAME] &#124; key COMBO NAME &#124; play NAME &#124; stop &#124; press COMBO · Вызовы и конструкции <code>let, split_once, unwrap_or, ok_or, enable, is_empty</code>

## [native/hots-native-app/src/ar/choices.rs](../../../native/hots-native-app/src/ar/choices.rs)

The decision of a moment (engine_lessons/choice.rs) as it is seen: what one can do lies on the ground in front of the hero, what is chosen

Типы и модули <code>Said, tests</code>

- [L21](../../../native/hots-native-app/src/ar/choices.rs#L21) <code>fn color(k: usize) -&gt; Color32</code>
- [L25](../../../native/hots-native-app/src/ar/choices.rs#L25) <code>pub fn in_the_picture(ui: &amp;egui::Ui, engine: &amp;mut Engine, view: &amp;View, units: &amp;Units, layer: &amp;mut Layer)</code> Вызовы и конструкции <code>is_on, hero_of_player, filter, contains_key, copied, is_some</code>
- [L97](../../../native/hots-native-app/src/ar/choices.rs#L97) <code>fn way(points: &amp;[[f32; 2]], color: Color32, width: f32, shown: f32, layer: &amp;mut Layer)</code> Вызовы и конструкции <code>last, is_none_or, far, into_iter, rgba, width</code>
- [L110](../../../native/hots-native-app/src/ar/choices.rs#L110) <code>fn shadow(engine: &amp;Engine, moment: Moment, view: &amp;View, layer: &amp;mut Layer)</code> How the hero went in the match, up to the same loop. · Вызовы и конструкции <code>let, position, max, saturating_sub, min, into_iter</code>
- [L138](../../../native/hots-native-app/src/ar/choices.rs#L138) <code>fn sign(sign: &amp;Sign, k: usize, word: &amp;str, hero: Option&lt;u32&gt;, from: [f32; 2], units: &amp;Units, shown: f32, view: &amp;View, layer: &amp;mut Layer)</code> Вызовы и конструкции <code>color, map_or, ground, unit, along, far</code>
- [L185](../../../native/hots-native-app/src/ar/choices.rs#L185) <code>fn became(one: &amp;choice::Outcome) -&gt; String</code>
- [L195](../../../native/hots-native-app/src/ar/choices.rs#L195) <code>fn worth(value: f32) -&gt; String</code> The worth as it is written: how many heroes&#x27; lives the trade was good for. · Вызовы и конструкции <code>round, abs, replace</code>
- [L201](../../../native/hots-native-app/src/ar/choices.rs#L201) <code>pub fn entry(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, p: &amp;Palette)</code> In the panel of the analysis: the way in. &#96;faces&#96; of the heroes one has chosen there say whose decisions. · Вызовы и конструкции <code>moments, unwrap_or_default, add_space, label, semibold, color</code>
- [L247](../../../native/hots-native-app/src/ar/choices.rs#L247) <code>fn begin(engine: &amp;mut Engine, moment: Result&lt;Moment, String&gt;)</code> Вызовы и конструкции <code>begin, now</code>
- [L253](../../../native/hots-native-app/src/ar/choices.rs#L253) <code>pub fn on_the_way(ui: &amp;egui::Ui, engine: &amp;mut Engine, rect: Rect)</code> The moments on the way through the match in the strip below. · Вызовы и конструкции <code>filter, is_on, let, pal, max, moments</code>
- [L272](../../../native/hots-native-app/src/ar/choices.rs#L272) <code>pub fn window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>filter, is_on, is_positive, palette_of, picture, moments</code>
- [L319](../../../native/hots-native-app/src/ar/choices.rs#L319) <code>fn head(ui: &amp;mut egui::Ui, engine: &amp;Engine, moment: Moment, face: Option&lt;egui::TextureId&gt;, moments: &amp;[Moment], p: &amp;Palette, said: &amp;mut Said)</code> Вызовы и конструкции <code>horizontal, spacing_mut, let, allocate_exact_size, splat, hover</code>
- [L360](../../../native/hots-native-app/src/ar/choices.rs#L360) <code>fn body(ui: &amp;mut egui::Ui, choices: &amp;Choices, moment: Moment, progress: Option&lt;(usize, usize)&gt;, name: &amp;impl Fn(u8) -&gt; String, p: &amp;Palette, said: &amp;mut Said, hovered: &amp;mut Option&lt;usize&gt;)</code> Вызовы и конструкции <code>is_on_its_way, horizontal, add, size, label, color</code>
- [L411](../../../native/hots-native-app/src/ar/choices.rs#L411) <code>fn fate(moment: Moment) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>told, saturating_sub</code>
- [L421](../../../native/hots-native-app/src/ar/choices.rs#L421) <code>fn verdict(ui: &amp;mut egui::Ui, choices: &amp;Choices, p: &amp;Palette)</code> Вызовы и конструкции <code>ranked, first, copied, let, is_all_the_same, is_good</code>
- [L441](../../../native/hots-native-app/src/ar/choices.rs#L441) <code>fn stand(ui: &amp;mut egui::Ui, stand: &amp;Stand, name: &amp;impl Fn(u8) -&gt; String, p: &amp;Palette)</code> How it stands, in pairs: the own side&#x27;s number and the other one&#x27;s. · Вызовы и конструкции <code>is_empty, name, join, tone, names, max</code>
- [L479](../../../native/hots-native-app/src/ar/choices.rs#L479) <code>fn row(ui: &amp;mut egui::Ui, choices: &amp;Choices, k: usize, tall: f32, is_free: bool, p: &amp;Palette) -&gt; (Rect, egui::Response)</code> Вызовы и конструкции <code>let, allocate_exact_size, click, hover, hovered, painter</code>
- [L489](../../../native/hots-native-app/src/ar/choices.rs#L489) <code>fn option(ui: &amp;mut egui::Ui, choices: &amp;Choices, k: usize, p: &amp;Palette) -&gt; egui::Response</code> Вызовы и конструкции <code>is_none, is_refused, let, row, painter, text</code>
- [L502](../../../native/hots-native-app/src/ar/choices.rs#L502) <code>fn result(ui: &amp;mut egui::Ui, choices: &amp;Choices, k: usize, most: f32, p: &amp;Palette) -&gt; egui::Response</code> A choice with what became of it: the bar goes from the middle, to the right it was good for the own side. · Вызовы и конструкции <code>let, row, painter, with_clip_rect, worth, is_all_the_same</code>
- [L532](../../../native/hots-native-app/src/ar/choices.rs#L532) <code>fn a_worth_is_told_with_its_sign()</code> Вызовы и конструкции <code>worth</code>

## [native/hots-native-app/src/ar/draw.rs](../../../native/hots-native-app/src/ar/draw.rs)

Drawing over the match: figures that lie on the ground and go with the heroes (figure.rs), the bar with the tools and their looks. A press

Типы и модули <code>Tool, Catch, Reach, Wishes, Begun, Held, Marks</code>

- [L53](../../../native/hots-native-app/src/ar/draw.rs#L53) <code>fn Wishes::default() -&gt; Self</code>
- [L106](../../../native/hots-native-app/src/ar/draw.rs#L106) <code>fn point(at: [f32; 2]) -&gt; Point</code>
- [L110](../../../native/hots-native-app/src/ar/draw.rs#L110) <code>fn fewer(points: &amp;[[f32; 2]], off: f32) -&gt; Vec&lt;[f32; 2]&gt;</code> The way of the hand with fewer points: none that is taken away lay farther than &#96;off&#96; from what stays. · Вызовы и конструкции <code>let, first, last, powi, max, clamp</code>
- [L130](../../../native/hots-native-app/src/ar/draw.rs#L130) <code>pub fn Marks::anew(&amp;self) -&gt; Self</code> Another match: the figures go, the way one draws stays.
- [L133](../../../native/hots-native-app/src/ar/draw.rs#L133) <code>pub fn Marks::is_on(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_some</code>
- [L136](../../../native/hots-native-app/src/ar/draw.rs#L136) <code>pub fn Marks::report(&amp;self) -&gt; serde_json::Value</code>
- [L142](../../../native/hots-native-app/src/ar/draw.rs#L142) <code>pub fn Marks::show_goal(&amp;mut self, zone: Option&lt;[f32; 3]&gt;)</code> Вызовы и конструкции <code>show_goals, as_slice</code>
- [L145](../../../native/hots-native-app/src/ar/draw.rs#L145) <code>pub fn Marks::show_goals(&amp;mut self, zones: &amp;[[f32; 3]])</code> Вызовы и конструкции <code>to_vec</code>
- [L148](../../../native/hots-native-app/src/ar/draw.rs#L148) <code>pub fn Marks::show_ways(&amp;mut self, ways: &amp;[(Vec&lt;[f32; 2]&gt;, bool)])</code> Вызовы и конструкции <code>to_vec</code>
- [L151](../../../native/hots-native-app/src/ar/draw.rs#L151) <code>pub fn Marks::catch(&amp;mut self, what: Option&lt;Catch&gt;)</code>
- [L155](../../../native/hots-native-app/src/ar/draw.rs#L155) <code>pub fn Marks::catches(&amp;self) -&gt; Option&lt;Catch&gt;</code>
- [L158](../../../native/hots-native-app/src/ar/draw.rs#L158) <code>pub fn Marks::caught(&amp;mut self) -&gt; Option&lt;[f32; 3]&gt;</code> Вызовы и конструкции <code>take</code>
- [L162](../../../native/hots-native-app/src/ar/draw.rs#L162) <code>pub fn Marks::middles(&amp;self) -&gt; Vec&lt;[f32; 2]&gt;</code> Where the goals&#x27; zones have their middle.
- [L166](../../../native/hots-native-app/src/ar/draw.rs#L166) <code>pub fn Marks::drawn(&amp;self) -&gt; Vec&lt;Drawn&gt;</code> One&#x27;s own figures as a scenario keeps them, and back again. The file&#x27;s older fields stay right for the older programs. · Вызовы и конструкции <code>let</code>
- [L172](../../../native/hots-native-app/src/ar/draw.rs#L172) <code>pub fn Marks::draw(&amp;mut self, all: &amp;[Drawn])</code> Вызовы и конструкции <code>change, point, filter, unwrap_or_else</code>
- [L180](../../../native/hots-native-app/src/ar/draw.rs#L180) <code>pub fn Marks::last_zone(&amp;self) -&gt; Option&lt;[f32; 3]&gt;</code> Middle and radius of the zone drawn last. · Вызовы и конструкции <code>rfind, let, first, far</code>
- [L185](../../../native/hots-native-app/src/ar/draw.rs#L185) <code>pub fn Marks::board(&amp;self) -&gt; Board</code> Вызовы и конструкции <code>to_board</code>
- [L188](../../../native/hots-native-app/src/ar/draw.rs#L188) <code>pub fn Marks::show_board(&amp;mut self, board: Option&lt;&amp;Board&gt;)</code> Вызовы и конструкции <code>of_board, unwrap_or_default</code>
- [L193](../../../native/hots-native-app/src/ar/draw.rs#L193) <code>fn Marks::change(&amp;mut self)</code> What is there now can be had back. · Вызовы и конструкции <code>remove, clear</code>
- [L201](../../../native/hots-native-app/src/ar/draw.rs#L201) <code>fn Marks::back(&amp;mut self, again: bool)</code> Вызовы и конструкции <code>let, pop, replace</code>
- [L208](../../../native/hots-native-app/src/ar/draw.rs#L208) <code>fn Marks::add(&amp;mut self, figure: Figure)</code> Вызовы и конструкции <code>is_whole, change, event</code>
- [L215](../../../native/hots-native-app/src/ar/draw.rs#L215) <code>fn Marks::next_number(&amp;self) -&gt; String</code> Вызовы и конструкции <code>filter, filter_map, max, unwrap_or, to_string</code>
- [L219](../../../native/hots-native-app/src/ar/draw.rs#L219) <code>fn Marks::take(&amp;mut self, tool: Tool)</code>
- [L227](../../../native/hots-native-app/src/ar/draw.rs#L227) <code>fn Marks::preview(&amp;self, kind: Kind, under: Option&lt;Point&gt;, yaw: f32) -&gt; Option&lt;Figure&gt;</code> The figure being drawn, with its last point under the pointer. · Вызовы и конструкции <code>extend, corners, to_vec</code>
- [L237](../../../native/hots-native-app/src/ar/draw.rs#L237) <code>fn Marks::finish(&amp;mut self, kind: Kind, last: Option&lt;Point&gt;, yaw: f32)</code> Вызовы и конструкции <code>preview, fewer, into_iter, add</code>
- [L254](../../../native/hots-native-app/src/ar/draw.rs#L254) <code>fn Marks::reach_figure(&amp;self, kind: &amp;str, at: Point) -&gt; Option&lt;Figure&gt;</code> Вызовы и конструкции <code>filter, is_empty, then</code>
- [L262](../../../native/hots-native-app/src/ar/draw.rs#L262) <code>fn reaches(shared: &amp;Shared, unit: &amp;str) -&gt; Option&lt;Vec&lt;Reach&gt;&gt;</code> How far a unit hits, sees and casts: ring radii from its middle. An attack goes from the edge of the body (CWeapon Range), an ability from the middle. · Вызовы и конструкции <code>all, into_iter, Text, Number, to_string, Field</code>
- [L301](../../../native/hots-native-app/src/ar/draw.rs#L301) <code>fn unit_at(engine: &amp;Engine, at: [f32; 2], reach: f32) -&gt; Option&lt;(Point, String)&gt;</code> The unit of a kind that has a reach and lies nearest: heroes, buildings, camps. · Вызовы и конструкции <code>seen, filter, far, min_by, total_cmp, hero_of</code>
- [L310](../../../native/hots-native-app/src/ar/draw.rs#L310) <code>pub fn in_the_picture(ui: &amp;mut egui::Ui, response: &amp;egui::Response, engine: &amp;mut Engine, view: &amp;View, units: &amp;Units, layer: &amp;mut Layer) -&gt; bool</code> Adds what is drawn to the picture. Whether the pointer is taken: the world does not hear of it. · Вызовы и конструкции <code>input, rgba, ring_at, ground, fill, width</code>
- [L517](../../../native/hots-native-app/src/ar/draw.rs#L517) <code>fn catching(marks: &amp;mut Marks, what: Catch, under: Option&lt;Point&gt;, pressed: bool, down: bool, layer: &amp;mut Layer)</code> Вызовы и конструкции <code>rgba, far, unwrap_or, ring_at, ground, max</code>
- [L541](../../../native/hots-native-app/src/ar/draw.rs#L541) <code>fn select(marks: &amp;mut Marks, units: &amp;Units, free: Option&lt;[f32; 2]&gt;, under: Option&lt;Point&gt;, near: f32, pressed: bool, down: bool, layer: &amp;mut Layer)</code> Вызовы и конструкции <code>rgba, filter, places, enumerate, far, min_by</code>
- [L593](../../../native/hots-native-app/src/ar/draw.rs#L593) <code>fn ask_the_reach(engine: &amp;mut Engine, at: [f32; 2], near: f32)</code> Вызовы и конструкции <code>unit_at, max, now, reach_figure, add, contains_key</code>
- [L609](../../../native/hots-native-app/src/ar/draw.rs#L609) <code>fn reaches_come(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>try_recv, let, insert, reach_figure, add, now</code>
- [L627](../../../native/hots-native-app/src/ar/draw.rs#L627) <code>fn typing(ui: &amp;egui::Ui, engine: &amp;mut Engine, view: &amp;View)</code> The words are written where they will stand. · Вызовы и конструкции <code>take, unwrap_or, center, pal, order, fixed_pos</code>
- [L685](../../../native/hots-native-app/src/ar/draw.rs#L685) <code>fn hint(tool: Tool) -&gt; Option&lt;(&amp;&#x27;static str, &amp;&#x27;static str)&gt;</code> Вызовы и конструкции <code>flat_map, find</code>
- [L688](../../../native/hots-native-app/src/ar/draw.rs#L688) <code>fn bar(ui: &amp;egui::Ui, engine: &amp;mut Engine, view: &amp;View)</code> Вызовы и конструкции <code>pal, bottom, order, fixed_pos, show, ctx</code>
- [L746](../../../native/hots-native-app/src/ar/draw.rs#L746) <code>fn looks(ui: &amp;egui::Ui, engine: &amp;mut Engine, at: Pos2, p: &amp;crate::theme::Palette)</code> How the next figure looks, or the chosen one: beside the bar as long as a tool is in the hand. · Вызовы и конструкции <code>Draw, order, fixed_pos, show, ctx, acrylic_frame</code>
- [L822](../../../native/hots-native-app/src/ar/draw.rs#L822) <code>fn swatch(ui: &amp;mut egui::Ui, is_chosen: bool, name: &amp;str, p: &amp;crate::theme::Palette, paint: impl FnOnce(&amp;egui::Painter, Rect)) -&gt; bool</code> Вызовы и конструкции <code>let, allocate_exact_size, click, hovered, painter, rect</code>
- [L829](../../../native/hots-native-app/src/ar/draw.rs#L829) <code>fn dashes(painter: &amp;egui::Painter, rect: Rect, line: usize, width: f32, color: Color32)</code> Вызовы и конструкции <code>center, hline, x_range, left, right_center, line_segment</code>
- [L846](../../../native/hots-native-app/src/ar/draw.rs#L846) <code>fn pattern(painter: &amp;egui::Painter, rect: Rect, k: usize, color: Color32, p: &amp;crate::theme::Palette)</code> Вызовы и конструкции <code>left, line_segment, bottom, height, top, left_bottom</code>
- [L882](../../../native/hots-native-app/src/ar/draw.rs#L882) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> marks [open&#124;close &#124; tool &lt;kind&gt;&#124;select&#124;pointer&#124;erase&#124;none &#124; color&#124;fill&#124;line&#124;width&#124;walls &lt;n&gt; &#124; &lt;kind&gt; &lt;x&gt; &lt;y&gt; [&lt;x&gt; &lt;y&gt; ...] [text] &#124; on &lt;player&gt; &lt;kind&gt; &#124; between &lt;player&gt; &lt;player&gt; &lt;kind&gt; &#124; reach &lt;player&gt;&#124;&lt;x&gt; &lt;y&gt; &#124; undo&#124;redo&#124;clear &#124; look] · Вызовы и конструкции <code>into_iter, find, eq_ignore_ascii_case, ok_or, parse, hero_of_player</code>

## [native/hots-native-app/src/ar/fight.rs](../../../native/hots-native-app/src/ar/fight.rs)

What the analysis knows of this moment of the match, over the match: who holds the line and how far they stand from each other, whom a side

Типы и модули <code>Part, Wishes, Known, Overlay, Wish, Words, Hero, tests</code>

- [L47](../../../native/hots-native-app/src/ar/fight.rs#L47) <code>pub fn Part::is_live(self) -&gt; bool</code> It can be told without an analysis.
- [L61](../../../native/hots-native-app/src/ar/fight.rs#L61) <code>fn Wishes::default() -&gt; Self</code>
- [L104](../../../native/hots-native-app/src/ar/fight.rs#L104) <code>fn Overlay::default() -&gt; Self</code>
- [L114](../../../native/hots-native-app/src/ar/fight.rs#L114) <code>pub fn Overlay::has(&amp;self, part: Part) -&gt; bool</code>
- [L117](../../../native/hots-native-app/src/ar/fight.rs#L117) <code>fn Overlay::shows(&amp;self, player: u8) -&gt; bool</code> Вызовы и конструкции <code>hides</code>
- [L120](../../../native/hots-native-app/src/ar/fight.rs#L120) <code>fn Overlay::hides(&amp;self, player: u8) -&gt; bool</code>
- [L124](../../../native/hots-native-app/src/ar/fight.rs#L124) <code>pub fn Overlay::anew(&amp;self) -&gt; Self</code> Another match: what one has switched on stays on.
- [L127](../../../native/hots-native-app/src/ar/fight.rs#L127) <code>pub fn Overlay::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>is_some, filter, has</code>
- [L134](../../../native/hots-native-app/src/ar/fight.rs#L134) <code>pub fn Overlay::bout_now(&amp;self, now: f32) -&gt; Option&lt;Vec&lt;f64&gt;&gt;</code> Of the fight that goes on now, or that one has gone to: what each of the ten has dealt. · Вызовы и конструкции <code>going, to_vec</code>
- [L140](../../../native/hots-native-app/src/ar/fight.rs#L140) <code>pub fn Overlay::read_again(&amp;mut self)</code> Read again what the analysis has kept.
- [L144](../../../native/hots-native-app/src/ar/fight.rs#L144) <code>pub fn Overlay::name_of(&amp;self, unit: &amp;str, ability: &amp;str) -&gt; Option&lt;String&gt;</code> An ability&#x27;s name in the game&#x27;s language. · Вызовы и конструкции <code>cloned</code>
- [L148](../../../native/hots-native-app/src/ar/fight.rs#L148) <code>pub fn Overlay::is_on_its_way(&amp;self) -&gt; bool</code> The match goes to a fight now. · Вызовы и конструкции <code>is_some</code>
- [L152](../../../native/hots-native-app/src/ar/fight.rs#L152) <code>pub fn Overlay::listed(&amp;self) -&gt; Vec&lt;usize&gt;</code> The numbers of the fights that are to be gone through. · Вызовы и конструкции <code>filter</code>
- [L161](../../../native/hots-native-app/src/ar/fight.rs#L161) <code>pub(super) fn since(at: u32, now: f32) -&gt; f32</code>
- [L165](../../../native/hots-native-app/src/ar/fight.rs#L165) <code>pub(super) fn fading(age: f32, soon: f32, long: f32) -&gt; f32</code> It comes within &#96;soon&#96; seconds, stays, and goes during the last one of &#96;long&#96;. · Вызовы и конструкции <code>min, clamp</code>
- [L170](../../../native/hots-native-app/src/ar/fight.rs#L170) <code>fn follow(engine: &amp;mut Engine)</code> Reads what the analysis has kept of the open recording, and the names from the game&#x27;s data. · Вызовы и конструкции <code>anew, all_back, as_os_str, is_empty, tells, is_none</code>
- [L236](../../../native/hots-native-app/src/ar/fight.rs#L236) <code>fn words_of(shared: &amp;Shared, heroes: Vec&lt;(String, String)&gt;) -&gt; Option&lt;Words&gt;</code> Вызовы и конструкции <code>Text, Number, to_string, all, into_iter, flat_map</code>
- [L255](../../../native/hots-native-app/src/ar/fight.rs#L255) <code>pub fn go_to(engine: &amp;mut Engine, number: usize, plays: bool)</code> To a fight of the recording, three seconds before it; there the match stands, or goes on. · Вызовы и конструкции <code>let, saturating_sub, max, now</code>
- [L263](../../../native/hots-native-app/src/ar/fight.rs#L263) <code>pub fn going(known: &amp;Known, now: f32, middle: Option&lt;[f32; 2]&gt;) -&gt; Option&lt;usize&gt;</code> The fight that goes on now: of several the one that is looked at. · Вызовы и конструкции <code>map_or, far, enumerate, filter, min_by, near</code>
- [L268](../../../native/hots-native-app/src/ar/fight.rs#L268) <code>pub(super) fn letter_side(team: u8) -&gt; &amp;&#x27;static str</code>
- [L271](../../../native/hots-native-app/src/ar/fight.rs#L271) <code>pub(super) fn side(team: u8) -&gt; Color32</code>
- [L277](../../../native/hots-native-app/src/ar/fight.rs#L277) <code>fn duty(role: &amp;str) -&gt; Option&lt;(Color32, &amp;&#x27;static str)&gt;</code>
- [L285](../../../native/hots-native-app/src/ar/fight.rs#L285) <code>pub fn letter(slot: &amp;str) -&gt; &amp;&#x27;static str</code>
- [L296](../../../native/hots-native-app/src/ar/fight.rs#L296) <code>fn hull(mut all: Vec&lt;(u32, [f32; 2])&gt;) -&gt; Vec&lt;(u32, [f32; 2])&gt;</code> The corners of what encloses them all, one after another. · Вызовы и конструкции <code>sort_by, total_cmp, then, left, pop, half</code>
- [L326](../../../native/hots-native-app/src/ar/fight.rs#L326) <code>pub fn in_the_picture(ui: &amp;egui::Ui, engine: &amp;mut Engine, view: &amp;View, units: &amp;Units, layer: &amp;mut Layer)</code> Adds the layers of this moment to the picture. · Вызовы и конструкции <code>follow, has_left_the_recording, is_on, from_min_max, vec2, position</code>
- [L582](../../../native/hots-native-app/src/ar/fight.rs#L582) <code>fn lead(ui: &amp;egui::Ui, engine: &amp;mut Engine, view: &amp;View, heroes: &amp;[Hero])</code> The camera stays with those who fight, in the part of the picture the panel leaves free. · Вызовы и конструкции <code>cloned, position, unwrap_or, is_some, input, middle_down</code>
- [L601](../../../native/hots-native-app/src/ar/fight.rs#L601) <code>fn show_cast&lt;&#x27;a&gt;(cast: &amp;Cast, age: f32, middle: Option&lt;[f32; 2]&gt;, hero: &amp;impl Fn(u8) -&gt; Option&lt;&amp;&#x27;a Hero&gt;, overlay: &amp;Overlay, layer: &amp;mut Layer)</code> Вызовы и конструкции <code>is_some_and, far, fading, max, side, filter</code>
- [L638](../../../native/hots-native-app/src/ar/fight.rs#L638) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> engine ar open&#124;close &#124; &lt;layer&gt; on&#124;off &#124; only &lt;player&gt; ... &#124; all &#124; fight &lt;n&gt; [play] &#124; next &#124; small on&#124;off &#124; every on&#124;off &#124; look &lt;layers&gt; · Вызовы и конструкции <code>switch, filter_map, filter, contains, fold, view</code>
- [L672](../../../native/hots-native-app/src/ar/fight.rs#L672) <code>fn a_hull_goes_around()</code> Вызовы и конструкции <code>hull, contains</code>
- [L680](../../../native/hots-native-app/src/ar/fight.rs#L680) <code>fn it_comes_and_goes()</code> Вызовы и конструкции <code>fading</code>

## [native/hots-native-app/src/ar/figure.rs](../../../native/hots-native-app/src/ar/figure.rs)

What one draws over the match: a figure is its kind, its look and its points; a point can go with a unit. From them come the holograms of

Типы и модули <code>Kind, Point, Style, Figure, Units, OrAt, tests</code>

- [L36](../../../native/hots-native-app/src/ar/figure.rs#L36) <code>pub fn Kind::by_clicks(self) -&gt; bool</code> It is set by single clicks until the last one is said to be the last.
- [L40](../../../native/hots-native-app/src/ar/figure.rs#L40) <code>pub fn Kind::is_one_point(self) -&gt; bool</code> One click is all of it.
- [L43](../../../native/hots-native-app/src/ar/figure.rs#L43) <code>pub fn Kind::has_inside(self) -&gt; bool</code>
- [L46](../../../native/hots-native-app/src/ar/figure.rs#L46) <code>pub fn Kind::can_stand(self) -&gt; bool</code>
- [L59](../../../native/hots-native-app/src/ar/figure.rs#L59) <code>pub fn Point::place(self, height: f32) -&gt; Place</code> Вызовы и конструкции <code>over, unit</code>
- [L75](../../../native/hots-native-app/src/ar/figure.rs#L75) <code>fn Style::default() -&gt; Self</code>
- [L93](../../../native/hots-native-app/src/ar/figure.rs#L93) <code>pub fn rgba(color: Color32) -&gt; [f32; 4]</code>
- [L97](../../../native/hots-native-app/src/ar/figure.rs#L97) <code>pub fn Style::color(self) -&gt; Color32</code>
- [L100](../../../native/hots-native-app/src/ar/figure.rs#L100) <code>pub fn Style::dress(self, shape: Shape) -&gt; Shape</code> Вызовы и конструкции <code>width, dashes</code>
- [L108](../../../native/hots-native-app/src/ar/figure.rs#L108) <code>fn Style::filled(self, shape: Shape) -&gt; Shape</code> Вызовы и конструкции <code>let, dress, fill</code>
- [L135](../../../native/hots-native-app/src/ar/figure.rs#L135) <code>pub fn far(a: [f32; 2], b: [f32; 2]) -&gt; f32</code> Вызовы и конструкции <code>hypot</code>
- [L139](../../../native/hots-native-app/src/ar/figure.rs#L139) <code>pub fn told(length: f32) -&gt; String</code> A length as it is written beside a line. · Вызовы и конструкции <code>replace</code>
- [L144](../../../native/hots-native-app/src/ar/figure.rs#L144) <code>pub fn half_of(from: [f32; 2], to: [f32; 2]) -&gt; [f32; 2]</code>
- [L148](../../../native/hots-native-app/src/ar/figure.rs#L148) <code>pub fn corners(from: [f32; 2], to: [f32; 2], yaw: f32) -&gt; [[f32; 2]; 4]</code> The corners of a rectangle with this diagonal that stands straight in the picture of a camera turned by &#96;yaw&#96;. · Вызовы и конструкции <code>let, sin_cos</code>
- [L156](../../../native/hots-native-app/src/ar/figure.rs#L156) <code>fn bow(from: [f32; 2], to: [f32; 2]) -&gt; Vec&lt;[f32; 2]&gt;</code> A bent way from one place to the other: a quarter of its length aside. · Вызовы и конструкции <code>let, half_of, from_fn, powi</code>
- [L164](../../../native/hots-native-app/src/ar/figure.rs#L164) <code>pub fn Figure::new(kind: Kind, style: Style, points: Vec&lt;Point&gt;) -&gt; Self</code>
- [L168](../../../native/hots-native-app/src/ar/figure.rs#L168) <code>pub fn Figure::places(&amp;self, units: &amp;Units) -&gt; Option&lt;Vec&lt;[f32; 2]&gt;&gt;</code> Its points as they lie now; none: one of its units is not there. · Вызовы и конструкции <code>copied</code>
- [L171](../../../native/hots-native-app/src/ar/figure.rs#L171) <code>pub fn Figure::is_whole(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_one_point, windows, far, long, trim, is_empty</code>
- [L182](../../../native/hots-native-app/src/ar/figure.rs#L182) <code>pub fn Figure::put(&amp;self, layer: &amp;mut Layer, units: &amp;Units, shown: f32)</code> The holograms, and the words with their places. &#96;shown&#96;: how much of it is there. · Вызовы и конструкции <code>places, let, first, copied, last, rgba</code>
- [L268](../../../native/hots-native-app/src/ar/figure.rs#L268) <code>pub fn Figure::distance(&amp;self, units: &amp;Units, at: [f32; 2]) -&gt; f32</code> How far a place of the ground lies from its lines; inside a small thing: 0. · Вызовы и конструкции <code>places, let, first, copied, last, windows</code>
- [L286](../../../native/hots-native-app/src/ar/figure.rs#L286) <code>pub fn Figure::shift(&amp;mut self, by: [f32; 2], units: &amp;Units)</code>
- [L298](../../../native/hots-native-app/src/ar/figure.rs#L298) <code>fn to_line(a: [f32; 2], b: [f32; 2], at: [f32; 2]) -&gt; f32</code> Вызовы и конструкции <code>powi, max, clamp, far</code>
- [L305](../../../native/hots-native-app/src/ar/figure.rs#L305) <code>fn or_at(self, middle: [f32; 2], unit: u32) -&gt; Self;</code> Counted from a unit it stays as it is; else &#96;at&#96; is the middle it is counted from.
- [L308](../../../native/hots-native-app/src/ar/figure.rs#L308) <code>fn Place::or_at(mut self, middle: [f32; 2], unit: u32) -&gt; Self</code>
- [L325](../../../native/hots-native-app/src/ar/figure.rs#L325) <code>fn packed(style: Style) -&gt; Fixed</code>
- [L328](../../../native/hots-native-app/src/ar/figure.rs#L328) <code>fn unpacked(v: Fixed) -&gt; Style</code>
- [L331](../../../native/hots-native-app/src/ar/figure.rs#L331) <code>fn is_older(figure: &amp;Figure) -&gt; Option&lt;bool&gt;</code> Вызовы и конструкции <code>all</code>
- [L339](../../../native/hots-native-app/src/ar/figure.rs#L339) <code>fn sent(figure: &amp;Figure) -&gt; Vec&lt;wire::Mark&gt;</code> Вызовы и конструкции <code>fixed, is_older, flat, div_ceil, max, copied</code>
- [L366](../../../native/hots-native-app/src/ar/figure.rs#L366) <code>pub fn to_board(figures: &amp;[Figure]) -&gt; Board</code> As many of the figures as a board holds. · Вызовы и конструкции <code>sent, extend</code>
- [L377](../../../native/hots-native-app/src/ar/figure.rs#L377) <code>pub fn of_board(board: &amp;[wire::Mark]) -&gt; Vec&lt;Figure&gt;</code> Вызовы и конструкции <code>flat, take_while, count, flat_map, extend, read</code>
- [L397](../../../native/hots-native-app/src/ar/figure.rs#L397) <code>fn read(head: &amp;wire::Mark, numbers: &amp;[i32]) -&gt; Option&lt;Figure&gt;</code> Вызовы и конструкции <code>try_from, filter, contains, copied, real, next</code>
- [L427](../../../native/hots-native-app/src/ar/figure.rs#L427) <code>pub fn nearest(all: impl Iterator&lt;Item = Point&gt;, at: [f32; 2], reach: f32) -&gt; Option&lt;Point&gt;</code> The nearest of these places within &#96;reach&#96;. · Вызовы и конструкции <code>far, filter, min_by, total_cmp</code>
- [L431](../../../native/hots-native-app/src/ar/figure.rs#L431) <code>pub fn height(ground: &amp;Ground, at: [f32; 2]) -&gt; [f32; 3]</code> The middle of a word&#x27;s place in the world, for the picture&#x27;s own scale.
- [L439](../../../native/hots-native-app/src/ar/figure.rs#L439) <code>fn a_room_gives_back_what_was_drawn()</code> Вызовы и конструкции <code>point, to_board, of_board, last, is_some_and</code>
- [L460](../../../native/hots-native-app/src/ar/figure.rs#L460) <code>fn a_rectangle_stands_straight_in_the_picture()</code> Вызовы и конструкции <code>corners</code>
- [L466](../../../native/hots-native-app/src/ar/figure.rs#L466) <code>fn any_figure_with_any_points()</code> Whatever is begun, half drawn, or read from a file or a room. · Вызовы и конструкции <code>put, distance, is_whole, to_board, from_ref</code>

## [native/hots-native-app/src/ar/flat.rs](../../../native/hots-native-app/src/ar/flat.rs)

Compatibility overlay for frames without the engine&#x27;s depth pass.

- [L4](../../../native/hots-native-app/src/ar/flat.rs#L4) <code>pub(super) fn ray(p: Pose, part: Vec2) -&gt; [f32; 3]</code> Вызовы и конструкции <code>view, let, sin_cos, tan</code>
- [L14](../../../native/hots-native-app/src/ar/flat.rs#L14) <code>pub(super) fn paint( ui: &amp;egui::Ui, v: &amp;View, units: &amp;figure::Units, layer: &amp;Layer, map: Option&lt;Rect&gt;, )</code> Вызовы и конструкции <code>painter, with_clip_rect, map_or, pixel, from_rgba_unmultiplied, height</code>

## [native/hots-native-app/src/ar/hide.rs](../../../native/hots-native-app/src/ar/hide.rs)

Who is out of the picture. A hero one does not want to see goes with his units, his bars, his effects and what the holograms say of him, and

Типы и модули <code>Hidden, tests</code>

- [L27](../../../native/hots-native-app/src/ar/hide.rs#L27) <code>pub fn Hidden::hero(&amp;self, player: u8) -&gt; bool</code>
- [L30](../../../native/hots-native-app/src/ar/hide.rs#L30) <code>pub fn Hidden::effects(&amp;self, player: u8) -&gt; bool</code>
- [L33](../../../native/hots-native-app/src/ar/hide.rs#L33) <code>pub fn Hidden::nobody(&amp;self) -&gt; bool</code>
- [L37](../../../native/hots-native-app/src/ar/hide.rs#L37) <code>pub fn Hidden::only(&amp;mut self, player: u8)</code> Everybody else goes; once more, and all are back.
- [L41](../../../native/hots-native-app/src/ar/hide.rs#L41) <code>pub fn Hidden::all_back(&amp;mut self)</code>
- [L44](../../../native/hots-native-app/src/ar/hide.rs#L44) <code>pub fn Hidden::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>filter, list</code>
- [L51](../../../native/hots-native-app/src/ar/hide.rs#L51) <code>pub fn in_the_picture(engine: &amp;Engine, view: &amp;View, layer: &amp;mut Layer)</code> The engine hears who is hidden; their pictures come onto the ground. · Вызовы и конструкции <code>nobody, hide, seen, filter, contains, is_some_and</code>
- [L78](../../../native/hots-native-app/src/ar/hide.rs#L78) <code>pub fn faces(context: &amp;egui::Context, app: &amp;mut crate::NativeApp)</code> The round pictures of the hidden ones go to the engine, each once. · Вызовы и конструкции <code>filter, hero, is_empty, is_none_or, pixels, face</code>
- [L94](../../../native/hots-native-app/src/ar/hide.rs#L94) <code>pub fn of_one_size(image: &amp;egui::ColorImage) -&gt; Vec&lt;u8&gt;</code> The picture with &#96;FACE&#96; pixels across and down: the mean of what every one of them covers. · Вызовы и конструкции <code>div_ceil, clamp, with_capacity, let, span, iter_mut</code>
- [L120](../../../native/hots-native-app/src/ar/hide.rs#L120) <code>fn switch(ui: &amp;mut egui::Ui, rect: Rect, id: egui::Id, icon: &amp;str, off: bool, title: &amp;str, body: &amp;str) -&gt; egui::Response</code> One switch of a hero: &#96;off&#96; is what it stands for out of the picture. · Вызовы и конструкции <code>pal, interact, click, height, hovered, painter</code>
- [L136](../../../native/hots-native-app/src/ar/hide.rs#L136) <code>pub fn switches(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, player: u8, eye: Rect, effects: Rect)</code> The two switches of a hero, the eye at &#96;eye&#96; and that of his effects at &#96;effects&#96;. · Вызовы и конструкции <code>hero, switch, with, clicked, secondary_clicked, only</code>
- [L153](../../../native/hots-native-app/src/ar/hide.rs#L153) <code>pub fn back(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, narrow: bool)</code> Under the heroes, as long as somebody is hidden. · Вызовы и конструкции <code>nobody, icon_button_sized, button, clicked, all_back</code>
- [L163](../../../native/hots-native-app/src/ar/hide.rs#L163) <code>pub fn places(row: Rect) -&gt; [Rect; 2]</code> Where the switches are in a row of a team, one over the other at its right end. · Вызовы и конструкции <code>right, from_center_size, center, splat</code>
- [L168](../../../native/hots-native-app/src/ar/hide.rs#L168) <code>pub fn veil(ui: &amp;egui::Ui, rect: Rect, corner: f32)</code> Over the picture of a hidden hero. · Вызовы и конструкции <code>painter, rect_filled, from_black_alpha</code>
- [L173](../../../native/hots-native-app/src/ar/hide.rs#L173) <code>pub fn automation(hidden: &amp;mut Hidden, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> hide &lt;player&gt; ... &#124; effects &lt;player&gt; ... &#124; only &lt;player&gt; &#124; all · Вызовы и конструкции <code>try_fold, all_back, only, parse, filter, contains</code>
- [L191](../../../native/hots-native-app/src/ar/hide.rs#L191) <code>fn a_hidden_hero_takes_his_effects_along()</code> Вызовы и конструкции <code>automation, hero, effects, all_back, nobody</code>
- [L201](../../../native/hots-native-app/src/ar/hide.rs#L201) <code>fn only_one_stays_and_all_come_back()</code> Вызовы и конструкции <code>only, filter, hero, nobody</code>
- [L209](../../../native/hots-native-app/src/ar/hide.rs#L209) <code>fn a_picture_keeps_its_color_at_another_size()</code> Вызовы и конструкции <code>filled, from_rgb, of_one_size, chunks_exact, all</code>

## [native/hots-native-app/src/ar/land.rs](../../../native/hots-native-app/src/ar/land.rs)

The layers beside the fights: where the waves of every lane meet, which way that place moves and who holds it at his towers; what experience

Типы и модули <code>Wave</code>

- [L21](../../../native/hots-native-app/src/ar/land.rs#L21) <code>pub fn clock(seconds: f32) -&gt; String</code> Вызовы и конструкции <code>max, ceil</code>
- [L26](../../../native/hots-native-app/src/ar/land.rs#L26) <code>pub fn kind(camp: &amp;Camp) -&gt; &amp;&#x27;static str</code> The camp&#x27;s kind in words, as the script names it. · Вызовы и конструкции <code>as_str</code>
- [L46](../../../native/hots-native-app/src/ar/land.rs#L46) <code>pub fn wave(known: &amp;Known, land: &amp;Land, lane: usize, now: f32) -&gt; Option&lt;Wave&gt;</code> Вызовы и конструкции <code>meets, pace, unwrap_or, abs, frozen, experience</code>
- [L59](../../../native/hots-native-app/src/ar/land.rs#L59) <code>pub fn Wave::words(&amp;self) -&gt; String</code> Вызовы и конструкции <code>let, clock, floor, told, filter, map_or</code>
- [L72](../../../native/hots-native-app/src/ar/land.rs#L72) <code>pub fn Wave::brief(&amp;self) -&gt; String</code> The same in as few words as a map has room for. · Вызовы и конструкции <code>clock, floor, told</code>
- [L79](../../../native/hots-native-app/src/ar/land.rs#L79) <code>pub fn Wave::color(&amp;self) -&gt; Color32</code> Вызовы и конструкции <code>from_rgb, side</code>
- [L89](../../../native/hots-native-app/src/ar/land.rs#L89) <code>pub fn waves(known: &amp;Known, land: &amp;Land, view: &amp;View, now: f32, middle: Option&lt;[f32; 2]&gt;, layer: &amp;mut Layer)</code> Вызовы и конструкции <code>wave, is_some_and, far, color, ring_at, ground</code>
- [L115](../../../native/hots-native-app/src/ar/land.rs#L115) <code>pub fn experience(land: &amp;Land, view: &amp;View, now: f32, middle: Option&lt;[f32; 2]&gt;, hero: &amp;impl Fn(u8) -&gt; Option&lt;[f32; 2]&gt;, layer: &amp;mut Layer)</code> Вызовы и конструкции <code>is_none_or, far, filter, near, side, max</code>
- [L151](../../../native/hots-native-app/src/ar/land.rs#L151) <code>pub fn camps(land: &amp;Land, view: &amp;View, now: f32, middle: Option&lt;[f32; 2]&gt;, layer: &amp;mut Layer)</code> Вызовы и конструкции <code>filter, is_none_or, far, last, ground, nearer</code>
- [L174](../../../native/hots-native-app/src/ar/land.rs#L174) <code>pub(super) fn buttons(engine: &amp;Engine, view: &amp;View, heroes: &amp;[&amp;Hero], layer: &amp;mut Layer)</code> Below the heroes in the picture what they can press now. · Вызовы и конструкции <code>is_empty, nearer, buttons</code>

## [native/hots-native-app/src/ar/meter.rs](../../../native/hots-native-app/src/ar/meter.rs)

Окно F9, строки способностей, сравнение замеров и манекены

Типы и модули <code>Line, Score, Measure, Series, Meter, Face, Row, tests</code>

- [L22](../../../native/hots-native-app/src/ar/meter.rs#L22) <code>fn of_effect(id: &amp;str, hero: &amp;str) -&gt; (&amp;&#x27;static str, Option&lt;&amp;&#x27;static str&gt;)</code> The name of an effect in Russian and its icon in the game&#x27;s files. · Вызовы и конструкции <code>contains, of_effect, button, as_str, as_deref, or_else</code>
- [L58](../../../native/hots-native-app/src/ar/meter.rs#L58) <code>fn Line::join(&amp;mut self, other: &amp;Line)</code> Вызовы и конструкции <code>max, extend, cloned</code>
- [L78](../../../native/hots-native-app/src/ar/meter.rs#L78) <code>fn Score::count(&amp;mut self, what: usize, second: usize, whose: u8, other: u8, name: &amp;&#x27;static str, icon: Option&lt;&amp;&#x27;static str&gt;, hit: &amp;combat::Hit)</code> Вызовы и конструкции <code>entry, or_default, max, contains, insert, resize</code>
- [L105](../../../native/hots-native-app/src/ar/meter.rs#L105) <code>fn Measure::seconds(&amp;self) -&gt; f32</code> Вызовы и конструкции <code>saturating_sub</code>
- [L108](../../../native/hots-native-app/src/ar/meter.rs#L108) <code>fn Measure::count(&amp;mut self, hit: &amp;combat::Hit, bodies: &amp;HashMap&lt;u32, u8&gt;, names: &amp;mut HashMap&lt;(String, u8), (&amp;&#x27;static str, Option&lt;&amp;&#x27;static str&gt;)&gt;, heroes: &amp;[String; 11])</code> Вызовы и конструкции <code>contains, copied, unwrap_or, let, entry, or_insert_with</code>
- [L135](../../../native/hots-native-app/src/ar/meter.rs#L135) <code>fn Measure::sum(&amp;self, scope: usize, group: u16, what: usize) -&gt; f32</code> Вызовы и конструкции <code>players, sum</code>
- [L139](../../../native/hots-native-app/src/ar/meter.rs#L139) <code>fn players(bits: u16) -&gt; impl Iterator&lt;Item = usize&gt;</code> Вызовы и конструкции <code>filter</code>
- [L152](../../../native/hots-native-app/src/ar/meter.rs#L152) <code>fn Series::seconds(&amp;self) -&gt; f32</code> Вызовы и конструкции <code>saturating_sub</code>
- [L188](../../../native/hots-native-app/src/ar/meter.rs#L188) <code>fn Meter::default() -&gt; Self</code>
- [L196](../../../native/hots-native-app/src/ar/meter.rs#L196) <code>pub fn Meter::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>seconds, players, filter</code>
- [L207](../../../native/hots-native-app/src/ar/meter.rs#L207) <code>fn choose(engine: &amp;mut Engine, m: &amp;mut Meter, group: u16)</code> The group is this one now; the picture of a replay shows the same heroes chosen. · Вызовы и конструкции <code>filter, is_on</code>
- [L217](../../../native/hots-native-app/src/ar/meter.rs#L217) <code>fn first(engine: &amp;Engine) -&gt; Option&lt;u16&gt;</code> Whom the measure is about before anybody has been chosen; none: about everybody. · Вызовы и конструкции <code>seen, find, contains, is_on, filter, led</code>
- [L230](../../../native/hots-native-app/src/ar/meter.rs#L230) <code>pub(super) fn in_the_picture(ui: &amp;mut egui::Ui, response: &amp;egui::Response, engine: &amp;mut Engine, v: &amp;View) -&gt; bool</code> Counts what came since the last picture, and writes over the dummies. True: the press was for the group. · Вызовы и конструкции <code>ctx, take, wants_keyboard_input, input, any, is_none</code>
- [L349](../../../native/hots-native-app/src/ar/meter.rs#L349) <code>pub(super) fn rings(engine: &amp;Engine, layer: &amp;mut Layer)</code> Rings under the heroes of the group, where the selection of the replay does not draw them already. · Вызовы и конструкции <code>is_on, players, hero_of_player, filter, seen, any</code>
- [L361](../../../native/hots-native-app/src/ar/meter.rs#L361) <code>fn over_a_dummy(ui: &amp;egui::Ui, m: &amp;Meter, v: &amp;View, tag: u32, at: [f32; 2])</code> Вызовы и конструкции <code>view, height, clamp, contains, filter, seconds</code>
- [L386](../../../native/hots-native-app/src/ar/meter.rs#L386) <code>fn number(value: f32) -&gt; String</code> 12 345. · Вызовы и конструкции <code>max, chars, enumerate</code>
- [L397](../../../native/hots-native-app/src/ar/meter.rs#L397) <code>fn tenth(value: f32) -&gt; String</code> Вызовы и конструкции <code>replace</code>
- [L400](../../../native/hots-native-app/src/ar/meter.rs#L400) <code>fn clock(seconds: f32) -&gt; String</code>
- [L403](../../../native/hots-native-app/src/ar/meter.rs#L403) <code>fn color_of(what: usize) -&gt; Color32</code> Вызовы и конструкции <code>from_rgb</code>
- [L406](../../../native/hots-native-app/src/ar/meter.rs#L406) <code>fn side(p: &amp;Palette, player: u8) -&gt; Color32</code>
- [L421](../../../native/hots-native-app/src/ar/meter.rs#L421) <code>fn face(painter: &amp;egui::Painter, at: Pos2, radius: f32, one: &amp;Face, ring: Color32, shown: f32)</code> A round face with a ring of its side; without a picture the first letter. · Вызовы и конструкции <code>circle_filled, mix, gamma_multiply, add, filled, from_center_size</code>
- [L431](../../../native/hots-native-app/src/ar/meter.rs#L431) <code>fn birth(ctx: &amp;egui::Context, id: egui::Id) -&gt; f32</code> How far something that came just now has come, 0 to 1. · Вызовы и конструкции <code>input, data_mut, get_temp_mut_or_insert_with, with, clamp, request_repaint</code>
- [L453](../../../native/hots-native-app/src/ar/meter.rs#L453) <code>fn row(ui: &amp;mut egui::Ui, place: Rect, row: &amp;Row, clickable: bool, picture: impl FnOnce(&amp;egui::Painter, Rect, f32)) -&gt; egui::Response</code> Вызовы и конструкции <code>pal, birth, ctx, interact, with, click</code>
- [L482](../../../native/hots-native-app/src/ar/meter.rs#L482) <code>pub fn window(ctx: &amp;egui::Context, app: &amp;mut NativeApp)</code> The window. Its icons and faces come from the installed game. · Вызовы и конструкции <code>is_some_and, filter_map, hero, index_by_id, filter, map_or</code>
- [L524](../../../native/hots-native-app/src/ar/meter.rs#L524) <code>fn head(ui: &amp;mut egui::Ui, m: &amp;mut Meter)</code> Start and stop, how long it goes, and what is counted. · Вызовы и конструкции <code>pal, horizontal, spacing_mut, let, seconds, button</code>
- [L552](../../../native/hots-native-app/src/ar/meter.rs#L552) <code>fn group(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, m: &amp;mut Meter, faces: &amp;[Face])</code> The heroes that are shown, and the plus that adds more. · Вызовы и конструкции <code>pal, horizontal_wrapped, spacing_mut, filter, let, allocate_exact_size</code>
- [L642](../../../native/hots-native-app/src/ar/meter.rs#L642) <code>fn short(name: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, count, take, chain</code>
- [L646](../../../native/hots-native-app/src/ar/meter.rs#L646) <code>fn numbers(ui: &amp;mut egui::Ui, m: &amp;mut Meter)</code> Three numbers of the whole group, which choose what the rows below are about, and its course over the last minute. · Вызовы и конструкции <code>pal, map_or, seconds, max, horizontal, spacing_mut</code>
- [L711](../../../native/hots-native-app/src/ar/meter.rs#L711) <code>fn rows(ui: &amp;mut egui::Ui, ctx: &amp;egui::Context, m: &amp;mut Meter, faces: &amp;[Face], assets: &amp;mut crate::runtime_ui_assets::RuntimeUiAssets)</code> Вызовы и конструкции <code>pal, color_of, seconds, max, find, available_width</code>
- [L822](../../../native/hots-native-app/src/ar/meter.rs#L822) <code>fn times(count: u32) -&gt; &amp;&#x27;static str</code>
- [L830](../../../native/hots-native-app/src/ar/meter.rs#L830) <code>fn dummies(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, m: &amp;mut Meter)</code> The dummies of the sandbox. · Вызовы и конструкции <code>add_space, collapsing, label, small, horizontal, button</code>
- [L861](../../../native/hots-native-app/src/ar/meter.rs#L861) <code>pub(super) fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> &#96;engine ar meter ...&#96; of TANK_FIELD_AUTOMATION: toggle &#124; close &#124; group PLAYER... &#124; add PLAYER... &#124; remove PLAYER... &#124; alone PLAYER&#124;- &#124; show damage&#124;healing&#124;taken &#124; scope all&#124;heroes · Вызовы и конструкции <code>try_fold, filter, contains, ok_or, take, choose</code>
- [L887](../../../native/hots-native-app/src/ar/meter.rs#L887) <code>fn hit(player: u8, source: u32, victim: u32, heal: bool, amount: f32, effect: &amp;str) -&gt; combat::Hit</code>
- [L892](../../../native/hots-native-app/src/ar/meter.rs#L892) <code>fn effects_have_russian_names_and_icons()</code> Вызовы и конструкции <code>of_effect, replace, is_some</code>
- [L908](../../../native/hots-native-app/src/ar/meter.rs#L908) <code>fn every_hero_is_counted_whoever_is_shown()</code> Вызовы и конструкции <code>let, from_fn, count, hit, sum, values</code>
- [L926](../../../native/hots-native-app/src/ar/meter.rs#L926) <code>fn numbers_are_read_easily()</code> Вызовы и конструкции <code>number, times</code>

## [native/hots-native-app/src/ar/mod.rs](../../../native/hots-native-app/src/ar/mod.rs)

Holograms over the match: what one draws oneself (draw.rs, figure.rs) and what the analysis knows of this very moment (fight.rs, with its

Типы и модули <code>flat, meter, choices, draw, fight, figure, hide, land, moment, panel, strip, Word, Layer, View, Ar</code>

- [L47](../../../native/hots-native-app/src/ar/mod.rs#L47) <code>pub fn Layer::word(&amp;mut self, place: Place, text: &amp;str, color: Color32, size: f32, plate: bool, shown: f32)</code> Вызовы и конструкции <code>is_empty</code>
- [L52](../../../native/hots-native-app/src/ar/mod.rs#L52) <code>pub fn Layer::buttons(&amp;mut self, place: Place, buttons: Vec&lt;crate::cooldowns::Shown&gt;, size: f32)</code>
- [L71](../../../native/hots-native-app/src/ar/mod.rs#L71) <code>pub fn View::ground_at(&amp;self, at: Pos2) -&gt; Option&lt;[f32; 2]&gt;</code> Вызовы и конструкции <code>size, let, way, ray, meets</code>
- [L85](../../../native/hots-native-app/src/ar/mod.rs#L85) <code>pub fn View::at(&amp;self, place: [f32; 2]) -&gt; Option&lt;Pos2&gt;</code> Вызовы и конструкции <code>pixel, map_or</code>
- [L88](../../../native/hots-native-app/src/ar/mod.rs#L88) <code>fn View::pixel(&amp;self, point:[f32;3]) -&gt; Option&lt;Pos2&gt;</code> Вызовы и конструкции <code>project, size, pixel, on_screen</code>
- [L96](../../../native/hots-native-app/src/ar/mod.rs#L96) <code>fn View::on_screen(&amp;self, pixel: [f32; 2]) -&gt; Pos2</code> Вызовы и конструкции <code>size</code>
- [L100](../../../native/hots-native-app/src/ar/mod.rs#L100) <code>pub fn View::middle(&amp;self) -&gt; Option&lt;[f32; 2]&gt;</code> The place of the ground in the middle of the picture. · Вызовы и конструкции <code>ground_at, center</code>
- [L104](../../../native/hots-native-app/src/ar/mod.rs#L104) <code>pub fn View::nearer(&amp;self, step: f32) -&gt; [f32; 2]</code> A step over the ground towards the eye: words stand there, under the feet and not behind the head. · Вызовы и конструкции <code>let, sin_cos</code>
- [L124](../../../native/hots-native-app/src/ar/mod.rs#L124) <code>pub fn Ar::toggle_meter(&amp;mut self)</code>
- [L125](../../../native/hots-native-app/src/ar/mod.rs#L125) <code>pub fn Ar::reset_meter(&amp;mut self)</code> Вызовы и конструкции <code>drop, meter</code>
- [L126](../../../native/hots-native-app/src/ar/mod.rs#L126) <code>pub fn Ar::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>back, each_ref, load, report, ground, is_some</code>
- [L136](../../../native/hots-native-app/src/ar/mod.rs#L136) <code>pub fn ring_at(at: Place, radius: f32) -&gt; Form</code>
- [L140](../../../native/hots-native-app/src/ar/mod.rs#L140) <code>pub fn project(pose: &amp;Pose, point: [f32; 3]) -&gt; Option&lt;[f32; 2]&gt;</code> The place in the picture, 0 to 1 across and down, by the camera alone. · Вызовы и конструкции <code>let, view, sin_cos, dot, sqrt, max</code>
- [L153](../../../native/hots-native-app/src/ar/mod.rs#L153) <code>pub fn in_the_picture(ui: &amp;mut egui::Ui, response: &amp;egui::Response, engine: &amp;mut Engine, whole: Rect, size: Vec2) -&gt; bool</code> Over the engine&#x27;s picture, which lies at &#96;whole&#96; with &#96;size&#96; pixels. True: the pointer is taken, the world does not hear of it. · Вызовы и конструкции <code>holograms, cameras, ground, view, layout, height</code>
- [L219](../../../native/hots-native-app/src/ar/mod.rs#L219) <code>fn words(ui: &amp;egui::Ui, view: &amp;View, words: &amp;[Word], places: &amp;[Option&lt;[f32; 2]&gt;], map: Option&lt;Rect&gt;)</code> &#96;map&#96;: where no word goes. · Вызовы и конструкции <code>painter, with_clip_rect, zip, sort_by_key, into_iter, on_screen</code>
- [L261](../../../native/hots-native-app/src/ar/mod.rs#L261) <code>pub fn automation(engine: &amp;mut Engine, line: &amp;str) -&gt; Result&lt;(), String&gt;</code> &#96;engine ar ...&#96; of TANK_FIELD_AUTOMATION: see fight::automation. · Вызовы и конструкции <code>split_whitespace, automation</code>
- [L272](../../../native/hots-native-app/src/ar/mod.rs#L272) <code>fn overhead(ui: &amp;egui::Ui, engine: &amp;mut Engine, v: &amp;View)</code> The original status panel has fixed pixel sizes even at strategic zoom. · Вызовы и конструкции <code>view, tan, send_panels, status_visible, seen, painter</code>

## [native/hots-native-app/src/ar/moment.rs](../../../native/hots-native-app/src/ar/moment.rs)

Heroes chosen in the picture of a replay, as units are in a strategy game: a press on one, a frame pulled over several, Shift for one more, two

Типы и модули <code>Copied, Goes, Done, Moment, Wants, tests</code>

- [L67](../../../native/hots-native-app/src/ar/moment.rs#L67) <code>fn Moment::default() -&gt; Self</code>
- [L75](../../../native/hots-native-app/src/ar/moment.rs#L75) <code>pub fn Moment::begins_anew(&amp;mut self)</code> Another match: the heroes are others.
- [L78](../../../native/hots-native-app/src/ar/moment.rs#L78) <code>pub fn Moment::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>players, done, waits</code>
- [L85](../../../native/hots-native-app/src/ar/moment.rs#L85) <code>fn players(bits: u16) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>filter</code>
- [L89](../../../native/hots-native-app/src/ar/moment.rs#L89) <code>fn heroes(engine: &amp;Engine) -&gt; Vec&lt;(u8, u32, [f32; 2])&gt;</code> The heroes that stand somewhere, and where their feet are. · Вызовы и конструкции <code>seen, filter_map, hero_of_player, find</code>
- [L99](../../../native/hots-native-app/src/ar/moment.rs#L99) <code>pub(super) fn hero_at(engine: &amp;Engine, view: &amp;View, at: Pos2) -&gt; Option&lt;u8&gt;</code> The hero a press at this place of the picture is meant for. · Вызовы и конструкции <code>from_min_max, heroes, into_iter, filter_map, body, filter</code>
- [L104](../../../native/hots-native-app/src/ar/moment.rs#L104) <code>pub fn is_on(engine: &amp;Engine) -&gt; bool</code> Вызовы и конструкции <code>is_on</code>
- [L109](../../../native/hots-native-app/src/ar/moment.rs#L109) <code>pub fn in_the_picture(ui: &amp;mut egui::Ui, response: &amp;egui::Response, engine: &amp;mut Engine, view: &amp;View, map: Option&lt;Rect&gt;, layer: &amp;mut Layer) -&gt; bool</code> The rings of the chosen ones, and what the mouse and the keys do. Whether the pointer is taken. · Вызовы и конструкции <code>paste, is_on, heroes, filter, ring_at, unit</code>
- [L204](../../../native/hots-native-app/src/ar/moment.rs#L204) <code>fn menu(ui: &amp;mut egui::Ui, engine: &amp;Engine) -&gt; Option&lt;Wants&gt;</code> Вызовы и конструкции <code>count_ones, now, time, unwrap_or_default, is_some, menu_heading</code>
- [L239](../../../native/hots-native-app/src/ar/moment.rs#L239) <code>fn does(context: &amp;egui::Context, engine: &amp;mut Engine, wants: Wants)</code> Вызовы и конструкции <code>copy, here, simulate, goes_over, players, around</code>
- [L257](../../../native/hots-native-app/src/ar/moment.rs#L257) <code>fn around(engine: &amp;Engine) -&gt; u16</code> Who stands about the middle of the picture: as far as the game&#x27;s own camera sees to a side. · Вызовы и конструкции <code>cameras, heroes, filter, hypot, fold</code>
- [L262](../../../native/hots-native-app/src/ar/moment.rs#L262) <code>fn here(engine: &amp;mut Engine) -&gt; Option&lt;Copied&gt;</code> This moment with the chosen ones; nobody chosen: with those around. · Вызовы и конструкции <code>now, around, heroes, into_iter, filter, is_empty</code>
- [L287](../../../native/hots-native-app/src/ar/moment.rs#L287) <code>fn copy(context: &amp;egui::Context, engine: &amp;mut Engine)</code> Вызовы и конструкции <code>here, copy_text, count_ones, now, players, copy</code>
- [L297](../../../native/hots-native-app/src/ar/moment.rs#L297) <code>fn paste(ui: &amp;egui::Ui, engine: &amp;mut Engine)</code> Ctrl+V with what was copied here: in a replay it is simulated, on the arena it is set up. · Вызовы и конструкции <code>ctx, wants_keyboard_input, is_on, is_some_and, trim, input</code>
- [L311](../../../native/hots-native-app/src/ar/moment.rs#L311) <code>fn simulate(context: &amp;egui::Context, engine: &amp;mut Engine)</code> Вызовы и конструкции <code>filter, is_none, image_of, start, request_repaint</code>
- [L328](../../../native/hots-native-app/src/ar/moment.rs#L328) <code>pub fn bar(context: &amp;egui::Context, app: &amp;mut NativeApp, picture: Rect)</code> Over the picture at its lower edge: the chosen ones and what can be done with them, or that something was copied. · Вызовы и конструкции <code>filter, elapsed, from_secs, is_on, is_none, is_some</code>
- [L397](../../../native/hots-native-app/src/ar/moment.rs#L397) <code>pub fn window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> The simulation: what is asked for, how far it is, and what came of it. · Вызовы и конструкции <code>follow, is_some_and, picture, let, window, open</code>
- [L512](../../../native/hots-native-app/src/ar/moment.rs#L512) <code>fn runs(many: usize) -&gt; String</code>
- [L521](../../../native/hots-native-app/src/ar/moment.rs#L521) <code>fn clock(long: Duration) -&gt; String</code> Вызовы и конструкции <code>as_secs</code>
- [L524](../../../native/hots-native-app/src/ar/moment.rs#L524) <code>fn keep(moment: &amp;mut Moment, goes: Goes)</code> Вызовы и конструкции <code>told, filter, is_empty, elapsed, remove</code>
- [L533](../../../native/hots-native-app/src/ar/moment.rs#L533) <code>fn follow(app: &amp;mut NativeApp)</code> A run that has ended is put to the others, also while the window is closed. · Вызовы и конструкции <code>ended, take, now, keep</code>
- [L547](../../../native/hots-native-app/src/ar/moment.rs#L547) <code>fn result(ui: &amp;mut egui::Ui, of: &amp;Copied, told: &amp;Told, faces: &amp;[Option&lt;egui::TextureId&gt;], p: &amp;Palette)</code> Вызовы и конструкции <code>filter, winner, count, let, won, allocate_exact_size</code>
- [L604](../../../native/hots-native-app/src/ar/moment.rs#L604) <code>pub fn automation(context: &amp;egui::Context, engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> moment choose &lt;player&gt; ... &#124; none &#124; copy &#124; simulate [rounds seconds] &#124; arena &#124; others record&#124;ai&#124;away &#124; open on&#124;off · Вызовы и конструкции <code>try_fold, filter, contains, ok_or, copy, simulate</code>
- [L639](../../../native/hots-native-app/src/ar/moment.rs#L639) <code>fn the_chosen_are_told_by_their_players()</code> Вызовы и конструкции <code>players</code>
- [L644](../../../native/hots-native-app/src/ar/moment.rs#L644) <code>fn a_number_has_its_word()</code>

## [native/hots-native-app/src/ar/panel.rs](../../../native/hots-native-app/src/ar/panel.rs)

The panel of the analysis over the match: the fights one after another with what decided each, the ten of them, and the layers&#x27; switches.

Типы и модули <code>Said</code>

- [L14](../../../native/hots-native-app/src/ar/panel.rs#L14) <code>pub fn buttons(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> The buttons of the strip, from right to left. · Вызовы и конструкции <code>icon_button_sized, clicked</code>
- [L25](../../../native/hots-native-app/src/ar/panel.rs#L25) <code>fn meta(part: Part) -&gt; (&amp;&#x27;static str, &amp;&#x27;static str, &amp;&#x27;static str)</code>
- [L53](../../../native/hots-native-app/src/ar/panel.rs#L53) <code>pub fn window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>is_some_and, is_positive, is_on, palette_of, picture, file_stem</code>
- [L107](../../../native/hots-native-app/src/ar/panel.rs#L107) <code>fn head(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, p: &amp;Palette)</code> Вызовы и конструкции <code>horizontal, label, size, color, semibold, with_layout</code>
- [L125](../../../native/hots-native-app/src/ar/panel.rs#L125) <code>fn older(ui: &amp;mut egui::Ui, renews: bool, progress: &amp;crate::analysis::Progress, p: &amp;Palette, said: &amp;mut Said)</code> This match was gone through before the lanes, the experience and the camps were counted. · Вызовы и конструкции <code>add_space, layer_frame, show, set_width, not_yet, label</code>
- [L138](../../../native/hots-native-app/src/ar/panel.rs#L138) <code>fn not_yet(ui: &amp;mut egui::Ui, progress: &amp;crate::analysis::Progress, p: &amp;Palette, said: &amp;mut Said)</code> Вызовы и конструкции <code>label, size, color, Goes, line, add</code>
- [L162](../../../native/hots-native-app/src/ar/panel.rs#L162) <code>fn fights(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, faces: &amp;[Option&lt;egui::TextureId&gt;], small: bool, p: &amp;Palette, said: &amp;mut Said)</code> Вызовы и конструкции <code>listed, position, unwrap_or, filter, contains, is_on_its_way</code>
- [L213](../../../native/hots-native-app/src/ar/panel.rs#L213) <code>fn score(ui: &amp;mut egui::Ui, bout: &amp;Bout, p: &amp;Palette)</code> Who fell on both sides, and whose fight it was. · Вызовы и конструкции <code>let, allocate_exact_size, hover, painter, center, rect_filled</code>
- [L233](../../../native/hots-native-app/src/ar/panel.rs#L233) <code>fn people(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, faces: &amp;[Option&lt;egui::TextureId&gt;], bout: Option&lt;&amp;Bout&gt;, p: &amp;Palette)</code> The ten: a press shows only this one&#x27;s things. Under each what he has dealt, against the most of the ten. · Вызовы и конструкции <code>floor, map_or, copied, fold, horizontal, spacing_mut</code>
- [L280](../../../native/hots-native-app/src/ar/panel.rs#L280) <code>pub fn view(name: &amp;str) -&gt; Option&lt;[bool; PARTS.len()]&gt;</code> Вызовы и конструкции <code>find, contains</code>
- [L284](../../../native/hots-native-app/src/ar/panel.rs#L284) <code>fn views(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, p: &amp;Palette)</code> Вызовы и конструкции <code>is_some, add_space, label, semibold, color, horizontal</code>
- [L309](../../../native/hots-native-app/src/ar/panel.rs#L309) <code>fn from_here(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, faces: &amp;[Option&lt;egui::TextureId&gt;], p: &amp;Palette)</code> What can be done with the moment that is shown: play it oneself, or make a training of it. · Вызовы и конструкции <code>label, semibold, color, horizontal, spacing_mut, button</code>
- [L352](../../../native/hots-native-app/src/ar/panel.rs#L352) <code>fn layers(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, p: &amp;Palette)</code> The layers one by one, for who wants other ones than a view has. · Вызовы и конструкции <code>filter, count, size, color, id_salt, default_open</code>
- [L356](../../../native/hots-native-app/src/ar/panel.rs#L356) <code>fn one_by_one(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, p: &amp;Palette)</code> Вызовы и конструкции <code>is_some, add_space, label, size, color, spacing</code>
- [L380](../../../native/hots-native-app/src/ar/panel.rs#L380) <code>fn chip(ui: &amp;mut egui::Ui, icon: &amp;str, name: &amp;str, about: &amp;str, on: bool, is_there: bool, p: &amp;Palette) -&gt; bool</code> Вызовы и конструкции <code>let, allocate_exact_size, click, hover, hovered, painter</code>

## [native/hots-native-app/src/ar/strip.rs](../../../native/hots-native-app/src/ar/strip.rs)

What the analysis knows of the whole match, as marks on the way through it: the fights below the track in the winner&#x27;s color, above it who fell,

Типы и модули <code>Kind, Strip, Mark</code>

- [L29](../../../native/hots-native-app/src/ar/strip.rs#L29) <code>fn Strip::default() -&gt; Self</code>
- [L41](../../../native/hots-native-app/src/ar/strip.rs#L41) <code>fn marks(known: &amp;Known, names: &amp;[String; 11], every: bool) -&gt; Vec&lt;Mark&gt;</code> Вызовы и конструкции <code>map_or, extend, kind, whose, to_lowercase, as_str</code>
- [L71](../../../native/hots-native-app/src/ar/strip.rs#L71) <code>fn all(engine: &amp;Engine) -&gt; Vec&lt;Mark&gt;</code> Вызовы и конструкции <code>filter, marks, retain, position, unwrap_or</code>
- [L78](../../../native/hots-native-app/src/ar/strip.rs#L78) <code>fn x(engine: &amp;Engine, track: Rect, at: u32) -&gt; f32</code> Вызовы и конструкции <code>left, width, max, min</code>
- [L81](../../../native/hots-native-app/src/ar/strip.rs#L81) <code>pub fn on_the_way(ui: &amp;egui::Ui, engine: &amp;Engine, track: Rect)</code> Вызовы и конструкции <code>pal, painter, all, sort_by_key, let, from_min_max</code>
- [L116](../../../native/hots-native-app/src/ar/strip.rs#L116) <code>pub fn near(engine: &amp;Engine, track: Rect, at: f32) -&gt; Vec&lt;String&gt;</code> What is marked near this place of the track, each on a line. · Вызовы и конструкции <code>all, into_iter, filter, contains, sort_by_key, take</code>
- [L123](../../../native/hots-native-app/src/ar/strip.rs#L123) <code>pub fn menu(response: &amp;egui::Response, engine: &amp;mut Engine)</code> Which marks there are: the menu of the right button on the track. · Вызовы и конструкции <code>is_none, context_menu, width, close_behavior, show, menu_heading</code>

## [native/hots-native-app/src/automation.rs](../../../native/hots-native-app/src/automation.rs)

File-driven self-test harness: drives the running app without mouse or

Типы и модули <code>Automation, Input, Batch, Wait, Step, PendingWait</code>

- [L67](../../../native/hots-native-app/src/automation.rs#L67) <code>pub fn Input::hand_over(&amp;mut self, raw: &amp;mut egui::RawInput)</code> Вызовы и конструкции <code>retain, PointerMoved, MouseMoved, Zoom, Text, Paste</code>
- [L83](../../../native/hots-native-app/src/automation.rs#L83) <code>fn Input::point(&amp;mut self, at: egui::Pos2)</code> Вызовы и конструкции <code>PointerMoved</code>
- [L88](../../../native/hots-native-app/src/automation.rs#L88) <code>fn Input::take(&amp;mut self, words: &amp;mut std::str::SplitWhitespace&lt;&#x27;_&gt;) -&gt; Result&lt;String, String&gt;</code> Вызовы и конструкции <code>next, ok_or, pos2, number, PointerMoved, vec2</code>
- [L161](../../../native/hots-native-app/src/automation.rs#L161) <code>pub fn Automation::from_env() -&gt; Option&lt;Self&gt;</code> Вызовы и конструкции <code>var_os, join, create_dir_all, write_runtime_log, display</code>
- [L180](../../../native/hots-native-app/src/automation.rs#L180) <code>pub fn Automation::tick(&amp;mut self, app: &amp;mut NativeApp, context: &amp;egui::Context)</code> Вызовы и конструкции <code>input, filter_map, is_none, is_none_or, elapsed, from_millis</code>
- [L322](../../../native/hots-native-app/src/automation.rs#L322) <code>fn Automation::next_batch(&amp;self) -&gt; Option&lt;Batch&gt;</code> Вызовы и конструкции <code>read_dir, filter_map, path, filter, extension, is_some_and</code>
- [L367](../../../native/hots-native-app/src/automation.rs#L367) <code>fn Automation::finish(&amp;mut self)</code> Вызовы и конструкции <code>take, write, join, as_deref, map_or_else, write_runtime_log</code>
- [L382](../../../native/hots-native-app/src/automation.rs#L382) <code>fn Batch::ok(&amp;mut self, line: &amp;str, detail: &amp;str)</code> Вызовы и конструкции <code>is_empty</code>
- [L386](../../../native/hots-native-app/src/automation.rs#L386) <code>fn Batch::fail(&amp;mut self, line: &amp;str, error: String)</code> Вызовы и конструкции <code>write_runtime_log, get_or_insert</code>
- [L405](../../../native/hots-native-app/src/automation.rs#L405) <code>fn engine_ready(app: &amp;NativeApp) -&gt; bool</code> Вызовы и конструкции <code>is_ready, is_some</code>
- [L412](../../../native/hots-native-app/src/automation.rs#L412) <code>fn number&lt;T: std::str::FromStr&gt;(value: Option&lt;&amp;str&gt;, what: &amp;str) -&gt; Result&lt;T, String&gt;</code> Вызовы и конструкции <code>ok_or_else, map_err</code>
- [L417](../../../native/hots-native-app/src/automation.rs#L417) <code>fn switch(value: Option&lt;&amp;str&gt;) -&gt; Result&lt;bool, String&gt;</code> Вызовы и конструкции <code>as_deref</code>
- [L425](../../../native/hots-native-app/src/automation.rs#L425) <code>fn hero_unit(value: Option&lt;&amp;str&gt;) -&gt; Result&lt;u32, String&gt;</code> Вызовы и конструкции <code>contains</code>
- [L434](../../../native/hots-native-app/src/automation.rs#L434) <code>fn run_command( app: &amp;mut NativeApp, context: &amp;egui::Context, out: &amp;Path, line: &amp;str, ) -&gt; Result&lt;Step, String&gt;</code> Вызовы и конструкции <code>split_whitespace, next, unwrap_or_default, to_ascii_lowercase, Done, as_str</code>
- [L633](../../../native/hots-native-app/src/automation.rs#L633) <code>fn save_png(path: &amp;Path, image: &amp;egui::ColorImage) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>with_capacity, extend_from_slice, to_srgba_unmultiplied, from_raw, ok_or, save</code>

## [native/hots-native-app/src/bin/android-asset-pack.rs](../../../native/hots-native-app/src/bin/android-asset-pack.rs)

Окна клиента, управление, сцена и разбор матчей

- [L21](../../../native/hots-native-app/src/bin/android-asset-pack.rs#L21) <code>fn main()</code> Вызовы и конструкции <code>exit</code>
- [L27](../../../native/hots-native-app/src/bin/android-asset-pack.rs#L27) <code>fn main()</code> Вызовы и конструкции <code>run, exit</code>
- [L35](../../../native/hots-native-app/src/bin/android-asset-pack.rs#L35) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>let, parse_options, discover_installation, join, open, root</code>
- [L174](../../../native/hots-native-app/src/bin/android-asset-pack.rs#L174) <code>fn mobile_texture_payload(path: &amp;str, bytes: &amp;[u8]) -&gt; Option&lt;Vec&lt;u8&gt;&gt;</code> Вызовы и конструкции <code>ends_with, read, from_dds, to_ascii_lowercase, contains, max</code>
- [L238](../../../native/hots-native-app/src/bin/android-asset-pack.rs#L238) <code>fn parse_options() -&gt; Result&lt;(PathBuf, PathBuf), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, next, as_str, ok_or, exit</code>
- [L260](../../../native/hots-native-app/src/bin/android-asset-pack.rs#L260) <code>fn read_manifest(path: &amp;Path) -&gt; Result&lt;BTreeSet&lt;String&gt;, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>open, lines, trim, replace, trim_start_matches, to_ascii_lowercase</code>
- [L278](../../../native/hots-native-app/src/bin/android-asset-pack.rs#L278) <code>fn write_bytes(writer: &amp;mut impl Write, bytes: &amp;[u8]) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>try_from, write_all, to_le_bytes</code>

## [native/hots-native-app/src/bin/casc-content-query.rs](../../../native/hots-native-app/src/bin/casc-content-query.rs)

Окна клиента, управление, сцена и разбор матчей

- [L4](../../../native/hots-native-app/src/bin/casc-content-query.rs#L4) <code>fn main() -&gt; ExitCode</code> Вызовы и конструкции <code>run</code>
- [L14](../../../native/hots-native-app/src/bin/casc-content-query.rs#L14) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, next, ok_or, replace, to_ascii_lowercase</code>

## [native/hots-native-app/src/bin/dump-retail-shaders.rs](../../../native/hots-native-app/src/bin/dump-retail-shaders.rs)

Окна клиента, управление, сцена и разбор матчей

Типы и модули <code>windows</code>

- [L2](../../../native/hots-native-app/src/bin/dump-retail-shaders.rs#L2) <code>fn main()</code> Вызовы и конструкции <code>exit</code>
- [L10](../../../native/hots-native-app/src/bin/dump-retail-shaders.rs#L10) <code>fn main() -&gt; std::process::ExitCode</code> Вызовы и конструкции <code>run</code>
- [L93](../../../native/hots-native-app/src/bin/dump-retail-shaders.rs#L93) <code>pub fn run() -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>parse_output, create_dir_all, discover_installation, var_os, unwrap_or_else, join</code>
- [L253](../../../native/hots-native-app/src/bin/dump-retail-shaders.rs#L253) <code>fn parse_output() -&gt; Result&lt;PathBuf, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, next, as_str, ok_or, exit</code>
- [L275](../../../native/hots-native-app/src/bin/dump-retail-shaders.rs#L275) <code>fn join_logical_path(root: &amp;Path, logical_path: &amp;AssetPath) -&gt; PathBuf</code> Вызовы и конструкции <code>to_path_buf, as_str, split</code>
- [L283](../../../native/hots-native-app/src/bin/dump-retail-shaders.rs#L283) <code>fn write_tsv(path: &amp;Path, manifest: &amp;Manifest) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>write</code>
- [L306](../../../native/hots-native-app/src/bin/dump-retail-shaders.rs#L306) <code>fn write_summary(path: &amp;Path, manifest: &amp;Manifest) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>is_empty, join, write</code>

## [native/hots-native-app/src/bin/hots-casc-export.rs](../../../native/hots-native-app/src/bin/hots-casc-export.rs)

Окна клиента, управление, сцена и разбор матчей

Типы и модули <code>Profile, Options, ExportSummary</code>

- [L21](../../../native/hots-native-app/src/bin/hots-casc-export.rs#L21) <code>fn Profile::parse(value: &amp;str) -&gt; Result&lt;Self, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>to_ascii_lowercase, as_str</code>
- [L30](../../../native/hots-native-app/src/bin/hots-casc-export.rs#L30) <code>fn Profile::as_str(self) -&gt; &amp;&#x27;static str</code>
- [L68](../../../native/hots-native-app/src/bin/hots-casc-export.rs#L68) <code>fn main()</code> Вызовы и конструкции <code>run, exit</code>
- [L75](../../../native/hots-native-app/src/bin/hots-casc-export.rs#L75) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>parse_options, discover_installation, join, open, root, build</code>
- [L266](../../../native/hots-native-app/src/bin/hots-casc-export.rs#L266) <code>fn parse_options() -&gt; Result&lt;Options, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, next, as_str, parse, ok_or</code>
- [L303](../../../native/hots-native-app/src/bin/hots-casc-export.rs#L303) <code>fn profile_includes(profile: Profile, path: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>extension, as_str</code>
- [L340](../../../native/hots-native-app/src/bin/hots-casc-export.rs#L340) <code>fn extension(path: &amp;str) -&gt; String</code> Вызовы и конструкции <code>rsplit, next, unwrap_or, rfind, to_ascii_lowercase, unwrap_or_else</code>
- [L347](../../../native/hots-native-app/src/bin/hots-casc-export.rs#L347) <code>fn safe_relative_path(logical: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>replace, split, is_empty, with_capacity, chars, is_control</code>
- [L372](../../../native/hots-native-app/src/bin/hots-casc-export.rs#L372) <code>fn csv_escape(value: &amp;str) -&gt; String</code> Вызовы и конструкции <code>replace</code>

## [native/hots-native-app/src/bin/hots-forensics.rs](../../../native/hots-native-app/src/bin/hots-forensics.rs)

Окна клиента, управление, сцена и разбор матчей

Типы и модули <code>Options, Summary, SectionReport, LayerReport, MaterialReport, SubmeshReport, ParticleReport, RibbonReport, ParticleTrackReport, AnimationTrackReport, AnimationClipReport, RawRenderSection, M3Report, FailureReport, WaterReport, ObjectReport, StormMapReport, TextureMetadataReport, ScopedCatalogStats</code>

- [L348](../../../native/hots-native-app/src/bin/hots-forensics.rs#L348) <code>fn main()</code> Вызовы и конструкции <code>run, exit</code>
- [L355](../../../native/hots-native-app/src/bin/hots-forensics.rs#L355) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>parse_options, discover_installation, join, open, root, build</code>
- [L695](../../../native/hots-native-app/src/bin/hots-forensics.rs#L695) <code>fn parse_options() -&gt; Result&lt;Options, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, next, as_str, ok_or, replace</code>
- [L756](../../../native/hots-native-app/src/bin/hots-forensics.rs#L756) <code>fn build_catalog_resolver( storage: &amp;CascAssetStorage, out_dir: &amp;Path, ) -&gt; Result&lt;(CatalogResolver, usize, usize, usize), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>catalog, entries, filter, as_str, ends_with, contains</code>
- [L808](../../../native/hots-native-app/src/bin/hots-forensics.rs#L808) <code>fn battleground_id(slug: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, filter, is_ascii_alphanumeric, to_ascii_lowercase, as_str</code>
- [L825](../../../native/hots-native-app/src/bin/hots-forensics.rs#L825) <code>fn casc_path_exists(storage: &amp;CascAssetStorage, path: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>catalog, resolve_virtual, is_some</code>
- [L829](../../../native/hots-native-app/src/bin/hots-forensics.rs#L829) <code>fn load_scoped_catalog_document( storage: &amp;CascAssetStorage, resolver: &amp;mut CatalogResolver, path: &amp;str, scope_root: &amp;str, visited: &amp;mut HashSet&lt;String&gt;, stats: &amp;mut ScopedCatalogStats, )</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, insert, open, parse_catalog_includes, is_empty</code>
- [L885](../../../native/hots-native-app/src/bin/hots-forensics.rs#L885) <code>fn load_scoped_catalog_scope( storage: &amp;CascAssetStorage, resolver: &amp;mut CatalogResolver, scope_root: &amp;str, visited: &amp;mut HashSet&lt;String&gt;, stats: &amp;mut ScopedCatalogStats, )</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, catalog, entries, filter_map, as_str</code>
- [L943](../../../native/hots-native-app/src/bin/hots-forensics.rs#L943) <code>fn map_mod_scopes(storage: &amp;CascAssetStorage, map: &amp;StormMapStorage) -&gt; Result&lt;Vec&lt;String&gt;, Box&lt;dyn Error&gt;&gt;</code> GameData roots of the mods the map runs on, in the engine&#x27;s load order. · Вызовы и конструкции <code>map_mod_order, into_iter</code>
- [L947](../../../native/hots-native-app/src/bin/hots-forensics.rs#L947) <code>fn load_stormmap_catalog_overrides(map: &amp;StormMapStorage, resolver: &amp;mut CatalogResolver) -&gt; usize</code> Вызовы и конструкции <code>read_member, parse_catalog, is_empty, parse_catalog_includes, strip_suffix, unwrap_or</code>
- [L999](../../../native/hots-native-app/src/bin/hots-forensics.rs#L999) <code>fn build_scoped_map_resolver( storage: &amp;CascAssetStorage, map: &amp;StormMapStorage, ) -&gt; Result&lt;(CatalogResolver, Vec&lt;String&gt;, ScopedCatalogStats), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, insert, push_scope, map_mod_scopes, load_scoped_catalog_scope</code>
- [L1030](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1030) <code>fn inspect_stormmap( install: &amp;hots_game_data::GameInstall, storage: &amp;CascAssetStorage, slug: &amp;str, ) -&gt; Result&lt;StormMapReport, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>battleground_id, locate_stormmap_slug, root, open, let, build_scoped_map_resolver</code>
- [L1144](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1144) <code>fn inspect_m3( storage: &amp;CascAssetStorage, path: &amp;AssetPath, size: u64, section_versions: &amp;mut BTreeMap&lt;String, u64&gt;, texture_references: &amp;mut BTreeMap&lt;String, u64&gt;, raw_prefix_bytes: usize, ) -&gt; Result&lt;(M3Report, bool, bool), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>open, parse, to_string, sections, entry, tag_string</code>
- [L1354](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1354) <code>fn submesh_reports(mesh: &amp;hots_import::engine_assets::MeshAsset) -&gt; Vec&lt;SubmeshReport&gt;</code> Вызовы и конструкции <code>saturating_add, min, max</code>
- [L1402](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1402) <code>fn material_report(slot: usize, material: &amp;MaterialAsset) -&gt; MaterialReport</code> Вызовы и конструкции <code>hex_prefix, then</code>
- [L1431](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1431) <code>fn layer_report(layer: &amp;TextureSlot) -&gt; LayerReport</code> Вызовы и конструкции <code>to_string, to_array</code>
- [L1451](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1451) <code>fn particle_report(p: &amp;ParticleEmitterAsset) -&gt; ParticleReport</code> Вызовы и конструкции <code>to_array</code>
- [L1497](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1497) <code>fn ribbon_report(r: &amp;RibbonEmitterAsset) -&gt; RibbonReport</code> Вызовы и конструкции <code>to_array</code>
- [L1518](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1518) <code>fn particle_target(target: u32) -&gt; Option&lt;(&amp;&#x27;static str, u32)&gt;</code> Вызовы и конструкции <code>contains</code>
- [L1532](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1532) <code>fn animated_property(value: AnimatedProperty) -&gt; &amp;&#x27;static str</code>
- [L1542](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1542) <code>fn is_render_critical_tag(tag: [u8; 4]) -&gt; bool</code>
- [L1580](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1580) <code>fn write_json(path: &amp;Path, value: &amp;impl Serialize) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>create, to_writer_pretty</code>
- [L1586](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1586) <code>fn hex16(bytes: &amp;[u8; 16]) -&gt; String</code>
- [L1590](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1590) <code>fn render_kind(path: &amp;str) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, ends_with, contains</code>
- [L1615](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1615) <code>fn extension(path: &amp;str) -&gt; String</code> Вызовы и конструкции <code>extension, to_str, to_ascii_lowercase, unwrap_or_else</code>
- [L1623](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1623) <code>fn tag_string(tag: [u8; 4]) -&gt; String</code> Вызовы и конструкции <code>from_utf8_lossy, into_owned</code>
- [L1627](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1627) <code>fn hex_prefix(bytes: &amp;[u8], max: usize) -&gt; String</code> Вызовы и конструкции <code>take</code>
- [L1631](../../../native/hots-native-app/src/bin/hots-forensics.rs#L1631) <code>fn sanitize(value: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, is_ascii_alphanumeric</code>

## [native/hots-native-app/src/bin/hots-render-forensics.rs](../../../native/hots-native-app/src/bin/hots-render-forensics.rs)

Окна клиента, управление, сцена и разбор матчей

Типы и модули <code>Mode, Options, Summary, CatalogDocumentReport, CatalogRecordReport, CatalogActionReport, MapObjectReport, PortalSocketReport, TextHit, TextureReport, SectionReport, RegionReport, BatchReport, UvBounds, SubmeshReport, MeshReport, LayerReport, MaterialReport, EffectSummary, M3RenderReport, CatalogTrace</code>

- [L287](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L287) <code>fn main()</code> Вызовы и конструкции <code>run, exit</code>
- [L294](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L294) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>parse_options, discover_installation, join, open, root, build</code>
- [L615](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L615) <code>fn parse_options() -&gt; Result&lt;Options, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, next, as_str, ok_or, parse</code>
- [L654](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L654) <code>fn mode_name(mode: Mode) -&gt; &amp;&#x27;static str</code>
- [L662](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L662) <code>fn default_queries(mode: Mode) -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>extend, into_iter</code>
- [L692](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L692) <code>fn explicit_focus_m3() -&gt; BTreeSet&lt;String&gt;</code> Вызовы и конструкции <code>into_iter</code>
- [L705](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L705) <code>fn read_first_member(stormmap: &amp;StormMapStorage, names: &amp;[&amp;str]) -&gt; Option&lt;(String, Vec&lt;u8&gt;)&gt;</code> Вызовы и конструкции <code>find_map, read_member, bytes, to_vec</code>
- [L714](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L714) <code>fn dependency_scopes_from_text(bytes: &amp;[u8]) -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>from_utf8_lossy, replace, to_ascii_lowercase, find, trim_matches, is_whitespace</code>
- [L744](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L744) <code>fn push_scope(scopes: &amp;mut Vec&lt;String&gt;, seen: &amp;mut HashSet&lt;String&gt;, scope: &amp;str)</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, insert</code>
- [L751](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L751) <code>fn load_catalog_scope(casc: &amp;CascAssetStorage, trace: &amp;mut CatalogTrace, scope: &amp;str)</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, catalog, entries, filter_map, as_str</code>
- [L791](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L791) <code>fn load_catalog_document( casc: &amp;CascAssetStorage, trace: &amp;mut CatalogTrace, path: &amp;str, scope: &amp;str, )</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, insert, to_string, open, parse_catalog_includes</code>
- [L857](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L857) <code>fn load_stormmap_catalog_overrides(stormmap: &amp;StormMapStorage, trace: &amp;mut CatalogTrace)</code> Вызовы и конструкции <code>read_member, load_stormmap_catalog_blob, parse_catalog_includes, strip_suffix, unwrap_or, replace</code>
- [L893](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L893) <code>fn load_stormmap_catalog_blob(trace: &amp;mut CatalogTrace, member: &amp;str, blob: &amp;hots_game_data::Blob)</code> Вызовы и конструкции <code>parse_catalog, catalog_record_report, is_empty, to_string</code>
- [L923](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L923) <code>fn catalog_record_report( order: usize, source: &amp;str, record: &amp;CatalogRecord, ) -&gt; CatalogRecordReport</code> Вызовы и конструкции <code>to_string</code>
- [L952](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L952) <code>fn apply_cursed_hollow_coordinate_system(map: &amp;mut hots_import::engine_assets::MapAsset)</code> Вызовы и конструкции <code>from_translation, from_scale, make_mut, iter_mut</code>
- [L961](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L961) <code>fn build_portal_socket_report( objects: &amp;[hots_formats::stormmap::PlacedObject], imported_map: &amp;hots_import::engine_assets::MapAsset, ) -&gt; Vec&lt;PortalSocketReport&gt;</code> Вызовы и конструкции <code>eq_ignore_ascii_case, copied, translation, enumerate, map_or, let</code>
- [L1034](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1034) <code>fn inspect_m3( casc: &amp;CascAssetStorage, virtual_path: &amp;str, uses: Option&lt;&amp;BTreeSet&lt;String&gt;&gt;, texture_users: &amp;mut HashMap&lt;String, BTreeSet&lt;String&gt;&gt;, ) -&gt; Result&lt;M3RenderReport, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>catalog, resolve_virtual, ok_or_else, open, bytes, parse</code>
- [L1196](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1196) <code>fn mesh_report(mesh: &amp;hots_import::engine_assets::MeshAsset) -&gt; MeshReport</code> Вызовы и конструкции <code>enumerate, saturating_add, min, splat, copied, max</code>
- [L1256](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1256) <code>fn raw_regions_and_batches( document: &amp;M3Document, divisions_ref: SectionReference, ) -&gt; Result&lt;(Vec&lt;RegionReport&gt;, Vec&lt;BatchReport&gt;), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>view, entry, reference, let, u16_at, u32_at</code>
- [L1340](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1340) <code>fn texture_report( casc: &amp;CascAssetStorage, logical_path: String, users: BTreeSet&lt;String&gt;, ) -&gt; Result&lt;TextureReport, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>catalog, resolve_virtual, is_some, to_string, into_iter, as_str</code>
- [L1375](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1375) <code>fn collect_m3_strings_record(record: &amp;CatalogRecordReport, out: &amp;mut BTreeSet&lt;String&gt;)</code> Вызовы и конструкции <code>collect_m3_strings</code>
- [L1384](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1384) <code>fn collect_m3_strings(value: &amp;str, out: &amp;mut BTreeSet&lt;String&gt;)</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, split, is_whitespace, trim_matches, ends_with</code>
- [L1396](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1396) <code>fn record_matches(record: &amp;CatalogRecordReport, terms: &amp;[String]) -&gt; bool</code> Вызовы и конструкции <code>to_ascii_lowercase, push_str, terms_match</code>
- [L1422](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1422) <code>fn terms_match(text: &amp;str, terms: &amp;[String]) -&gt; bool</code> Вызовы и конструкции <code>to_ascii_lowercase, any, contains</code>
- [L1427](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1427) <code>fn scan_text_references( casc: &amp;CascAssetStorage, scopes: &amp;[String], global: bool, terms: &amp;[String], max_hits: usize, hits: &amp;mut Vec&lt;TextHit&gt;, )</code> Вызовы и конструкции <code>catalog, entries, as_str, replace, to_ascii_lowercase, ends_with</code>
- [L1470](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1470) <code>fn write_risk_report( path: &amp;Path, models: &amp;[M3RenderReport], sockets: &amp;[PortalSocketReport], ) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>create, is_some, filter, abs, count, flat_map</code>
- [L1560](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1560) <code>fn select_variation(casc: &amp;CascAssetStorage, base: &amp;str, variation: u32) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>catalog, resolve_virtual, replace, to_ascii_lowercase, strip_suffix, is_some</code>
- [L1578](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1578) <code>fn kind_name(kind: PlacedObjectKind) -&gt; &amp;&#x27;static str</code>
- [L1586](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1586) <code>fn translation(matrix: Mat4) -&gt; [f32; 3]</code> Вызовы и конструкции <code>truncate, to_array</code>
- [L1590](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1590) <code>fn reference(bytes: &amp;[u8], offset: usize) -&gt; Result&lt;SectionReference, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>u32_at, SectionIndex</code>
- [L1598](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1598) <code>fn u16_at(bytes: &amp;[u8], offset: usize) -&gt; Result&lt;u16, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>from_le_bytes, ok_or, try_into</code>
- [L1607](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1607) <code>fn u32_at(bytes: &amp;[u8], offset: usize) -&gt; Result&lt;u32, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>from_le_bytes, ok_or, try_into</code>
- [L1616](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1616) <code>fn f32_at(bytes: &amp;[u8], offset: usize) -&gt; Result&lt;f32, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>from_le_bytes, ok_or, try_into</code>
- [L1625](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1625) <code>fn write_json(path: &amp;Path, value: &amp;impl Serialize) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>to_writer_pretty, create</code>
- [L1630](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1630) <code>fn write_jsonl&lt;T: Serialize&gt;(path: &amp;Path, values: &amp;[T]) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>create, to_writer</code>
- [L1639](../../../native/hots-native-app/src/bin/hots-render-forensics.rs#L1639) <code>fn sanitize(value: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, is_ascii_alphanumeric</code>

## [native/hots-native-app/src/bin/m3-terrain-semantics.rs](../../../native/hots-native-app/src/bin/m3-terrain-semantics.rs)

Окна клиента, управление, сцена и разбор матчей

Типы и модули <code>LayerReport, MaterialReport, SubmeshReport, TrackReport, ModelReport</code>

- [L76](../../../native/hots-native-app/src/bin/m3-terrain-semantics.rs#L76) <code>fn main()</code> Вызовы и конструкции <code>run, exit</code>
- [L83](../../../native/hots-native-app/src/bin/m3-terrain-semantics.rs#L83) <code>fn graph_node_metadata(graph: &amp;[u8]) -&gt; Option&lt;Vec&lt;(usize, u32, String)&gt;&gt;</code> Вызовы и конструкции <code>from_le_bytes, checked_add, try_into, try_from, is_empty, word</code>
- [L102](../../../native/hots-native-app/src/bin/m3-terrain-semantics.rs#L102) <code>fn graph_parameter_layout(graph: &amp;[u8]) -&gt; Option&lt;Vec&lt;(usize, u32, u16, String)&gt;&gt;</code> Вызовы и конструкции <code>from_le_bytes, checked_add, try_into, try_from, is_empty, word</code>
- [L130](../../../native/hots-native-app/src/bin/m3-terrain-semantics.rs#L130) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, first, is_some_and, remove, into_iter</code>

## [native/hots-native-app/src/bin/retail-lighting-analyzer.rs](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs)

Окна клиента, управление, сцена и разбор матчей

Типы и модули <code>VsColorInfo, PsResourceUsage, ResourceKey, Candidate</code>

- [L57](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L57) <code>fn find_named(root: &amp;Path, name: &amp;str) -&gt; Option&lt;PathBuf&gt;</code> Вызовы и конструкции <code>join, exists, to_path_buf, pop, read_dir, flatten</code>
- [L79](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L79) <code>fn is_draw_object(value: &amp;Value) -&gt; bool</code> Вызовы и конструкции <code>or_else, is_some_and, eq_ignore_ascii_case, starts_with, pointer, is_some</code>
- [L92](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L92) <code>fn extract_draw_value(value: Value) -&gt; Option&lt;Value&gt;</code> Вызовы и конструкции <code>is_draw_object, as_object</code>
- [L108](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L108) <code>fn plausible_event_file(path: &amp;Path) -&gt; bool</code> Вызовы и конструкции <code>file_name, to_str, unwrap_or, to_ascii_lowercase, extension, as_str</code>
- [L124](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L124) <code>fn collect_event_files(root: &amp;Path) -&gt; Vec&lt;PathBuf&gt;</code> Вызовы и конструкции <code>to_path_buf, pop, read_dir, flatten, path, is_dir</code>
- [L146](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L146) <code>fn score_event_file(path: &amp;Path) -&gt; (usize, usize)</code> Вызовы и конструкции <code>open, lines, take, flatten, trim, is_empty</code>
- [L177](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L177) <code>fn has_draw_records(path: &amp;Path) -&gt; bool</code> Вызовы и конструкции <code>score_event_file</code>
- [L181](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L181) <code>fn discover_draw_stream(root: &amp;Path) -&gt; Result&lt;(PathBuf, String), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>find_named, to_string, has_draw_records, collect_event_files, let, score_event_file</code>
- [L238](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L238) <code>fn read_draws(path: &amp;Path) -&gt; Result&lt;Vec&lt;Value&gt;, Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>open, lines, trim, is_empty, starts_with, extract_draw_value</code>
- [L268](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L268) <code>fn find_shader_dir(root: &amp;Path) -&gt; Option&lt;PathBuf&gt;</code> Вызовы и конструкции <code>join, is_dir, to_path_buf, pop, read_dir, flatten</code>
- [L291](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L291) <code>fn shader_id_from_name(path: &amp;Path, prefix: &amp;str) -&gt; Option&lt;u64&gt;</code> Вызовы и конструкции <code>file_name, to_str, strip_prefix, split, next, parse</code>
- [L297](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L297) <code>fn parse_vs_color_usage(shader_dir: &amp;Path) -&gt; HashMap&lt;u64, VsColorInfo&gt;</code> Вызовы и конструкции <code>read_dir, flatten, path, shader_id_from_name, extension, to_str</code>
- [L348](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L348) <code>fn parse_ps_resource_usage(shader_dir: &amp;Path) -&gt; HashMap&lt;u64, PsResourceUsage&gt;</code> Вызовы и конструкции <code>read_dir, flatten, path, shader_id_from_name, extension, to_str</code>
- [L399](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L399) <code>fn extract_t_slot(line: &amp;str) -&gt; Option&lt;u64&gt;</code> Вызовы и конструкции <code>as_bytes, is_ascii_alphanumeric, is_ascii_digit, parse</code>
- [L429](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L429) <code>fn u(v: &amp;Value, key: &amp;str) -&gt; u64</code> Вызовы и конструкции <code>unwrap_or</code>
- [L433](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L433) <code>fn main_rt_size(draws: &amp;[Value]) -&gt; (u64, u64)</code> Вызовы и конструкции <code>pointer, entry, or_insert, into_iter, max_by_key, saturating_mul</code>
- [L453](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L453) <code>fn candidate_line(c: &amp;Candidate) -&gt; String</code> Вызовы и конструкции <code>join</code>
- [L485](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L485) <code>fn shader_asm(shader_dir: &amp;Path, stage: &amp;str, id: u64) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>read_dir, flatten, path, file_name, to_str, starts_with</code>
- [L499](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L499) <code>fn sample_context(text: &amp;str, slot: u64) -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>lines, enumerate, contains, saturating_sub, min, join</code>
- [L513](../../../native/hots-native-app/src/bin/retail-lighting-analyzer.rs#L513) <code>fn main() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>args, exit, create_dir_all, let, discover_draw_stream, find_shader_dir</code>

## [native/hots-native-app/src/bin/schema-probe.rs](../../../native/hots-native-app/src/bin/schema-probe.rs)

Окна клиента, управление, сцена и разбор матчей

- [L9](../../../native/hots-native-app/src/bin/schema-probe.rs#L9) <code>fn material_schema(material: &amp;MaterialAsset) -&gt; (u8, u8, u8, u32, u32, f32, f32)</code>
- [L22](../../../native/hots-native-app/src/bin/schema-probe.rs#L22) <code>fn texture_slot_schema(layer: &amp;TextureSlot) -&gt; (u8, f32, f32, f32)</code>
- [L32](../../../native/hots-native-app/src/bin/schema-probe.rs#L32) <code>fn catalog_schema(resolver: &amp;CatalogResolver)</code> Вызовы и конструкции <code>model_animation_paths, water_render_parameters, model_fixed_scale</code>
- [L38](../../../native/hots-native-app/src/bin/schema-probe.rs#L38) <code>fn main()</code>

## [native/hots-native-app/src/bin/terrain-hole-scan.rs](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs)

Окна клиента, управление, сцена и разбор матчей

Типы и модули <code>Options, ScopedCatalogStats, Q3, Q2, Loop2, CorpusSummary, MapSummary, CellComponentReport, CliffCellReport, BoundaryLoopReport, TerrainObjectReport, ActorCandidateReport, OutsideComponentReport, UnresolvedReport, ScanTotals, MapTotals, ModelTopology</code>

- [L212](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L212) <code>fn main()</code> Вызовы и конструкции <code>run, exit</code>
- [L219](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L219) <code>fn run() -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>parse_options, discover_installation, join, open, root, build</code>
- [L372](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L372) <code>fn scan_map( casc: &amp;mut CascAssetStorage, global_terrain_resolver: &amp;CatalogResolver, map_path: &amp;Path, map_id: &amp;str, catalog_key: &amp;str, out_dir: &amp;Path, options: &amp;Options, ) -&gt; Result&lt;(MapSummary, MapTotals), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>open, read_first, ok_or, parse, parse_placed_objects, to_vec</code>
- [L791](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L791) <code>fn select_actor_variation( storage: &amp;CascAssetStorage, base: &amp;str, variation: u32, ) -&gt; Option&lt;String&gt;</code> Select the placed StormMap variation exactly like the renderer does. HotS CModel records frequently point at a family stem/default while the placed doodad stores the concrete variation separately. Scanning only the catalog path made Braxis &#96;SCBraxis_Shafts_01..07&#96; disappear from the corpus because the unsuffixed family file is n · Вызовы и конструкции <code>replace, let, rsplit_once, unwrap_or, filter, chars</code>
- [L847](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L847) <code>fn inspect_model_topology( casc: &amp;CascAssetStorage, model_path: &amp;str, terrain_only: bool, ) -&gt; Result&lt;ModelTopology, String&gt;</code> Вызовы и конструкции <code>open_virtual, catalog, resolve_virtual, open, map_err, as_str</code>
- [L926](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L926) <code>fn q2(value: Vec2) -&gt; Q2</code> Вызовы и конструкции <code>round</code>
- [L936](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L936) <code>fn terrain_plane_intersection_loops(triangles: &amp;[[Vec3; 3]]) -&gt; Vec&lt;Loop2&gt;</code> Intersect imported M3 triangles with the model-local authored terrain plane (M3 Z=0). The resulting closed contours are exported as diagnostic evidence for ordinary doodads. This avoids the 1.1.x failure mode where a watertight solid frame had no literal open mesh boundary and therefore vanished from actor-candidates even though · Вызовы и конструкции <code>all, abs, retain, is_finite, sort_by, total_cmp</code>
- [L1055](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1055) <code>fn q3(value: Vec3) -&gt; Q3</code> Вызовы и конструкции <code>round</code>
- [L1064](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1064) <code>fn boundary_loops_from_triangles(triangles: &amp;[[Vec3; 3]]) -&gt; (Vec&lt;Loop2&gt;, usize)</code> Вызовы и конструкции <code>copied, enumerate, entry, or_insert_with, or_default, into_iter</code>
- [L1153](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1153) <code>fn transform_terrain_object_loops( loops: &amp;[Loop2], placement: &amp;hots_formats::stormmap::TerrainObjectPlacement, terrain: &amp;TerrainDocument, ) -&gt; Vec&lt;Loop2&gt;</code> Вызовы и конструкции <code>cos, sin, polygon_signed_area</code>
- [L1184](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1184) <code>fn transform_actor_loops(loops: &amp;[Loop2], transform: Mat4) -&gt; Vec&lt;Loop2&gt;</code> Вызовы и конструкции <code>transform_point3, polygon_signed_area</code>
- [L1204](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1204) <code>fn loop_reports(loops: &amp;[Loop2]) -&gt; Vec&lt;BoundaryLoopReport&gt;</code> Вызовы и конструкции <code>is_empty, to_vec, sort_by, abs, total_cmp, first</code>
- [L1239](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1239) <code>fn mask_components( mask: &amp;[bool], width: usize, height: usize, terrain: &amp;TerrainDocument, classification: &amp;str, ) -&gt; Vec&lt;CellComponentReport&gt;</code> Вызовы и конструкции <code>pop_front, neighbors4, push_back, cell_union_loops, min, unwrap_or</code>
- [L1314](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1314) <code>fn outside_components( terrain: &amp;TerrainDocument, cell_flags: Option&lt;&amp;TerrainCellFlags&gt;, actors: &amp;[hots_import::engine_assets::MapActorInstance], ) -&gt; Vec&lt;OutsideComponentReport&gt;</code> Вызовы и конструкции <code>saturating_sub, min, is_hidden, truncate, abs, floor</code>
- [L1439](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1439) <code>fn cell_union_loops(cells: &amp;[(usize, usize)]) -&gt; Vec&lt;Vec&lt;[f32; 2]&gt;&gt;</code> Вызовы и конструкции <code>copied, contains, max, entry, or_default, insert</code>
- [L1499](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1499) <code>fn neighbors4(x: usize, y: usize, width: usize, height: usize) -&gt; Vec&lt;(usize, usize)&gt;</code> Вызовы и конструкции <code>with_capacity</code>
- [L1516](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1516) <code>fn polygon_signed_area(points: &amp;[Vec2]) -&gt; f32</code>
- [L1529](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1529) <code>fn polygon_centroid(points: &amp;[Vec2]) -&gt; Vec2</code> Вызовы и конструкции <code>is_empty, copied, fold</code>
- [L1536](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1536) <code>fn polygon_bounds(points: &amp;[Vec2]) -&gt; [f32; 4]</code> Вызовы и конструкции <code>splat, min, max, is_finite</code>
- [L1550](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1550) <code>fn point_in_polygon(point: Vec2, polygon: &amp;[Vec2]) -&gt; bool</code> Вызовы и конструкции <code>abs</code>
- [L1571](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1571) <code>fn parse_options() -&gt; Result&lt;Options, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, next, as_str, ok_or, parse</code>
- [L1600](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1600) <code>fn discover_stormmaps( game_root: &amp;Path, manifest_dir: &amp;Path, ) -&gt; Result&lt;Vec&lt;PathBuf&gt;, Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>var_os, join, collect_stormmaps, sort</code>
- [L1621](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1621) <code>fn collect_stormmaps( root: &amp;Path, depth: usize, out: &amp;mut Vec&lt;PathBuf&gt;, seen: &amp;mut HashSet&lt;PathBuf&gt;, )</code> Вызовы и конструкции <code>is_dir, read_dir, flatten, path, collect_stormmaps, extension</code>
- [L1653](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1653) <code>fn read_first(map: &amp;StormMapStorage, names: &amp;[&amp;str]) -&gt; Option&lt;hots_game_data::Blob&gt;</code> Вызовы и конструкции <code>find_map, read_member</code>
- [L1657](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1657) <code>fn normalize_name(value: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, filter, is_ascii_alphanumeric, to_ascii_lowercase</code>
- [L1665](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1665) <code>fn sanitize(value: &amp;str) -&gt; String</code> Вызовы и конструкции <code>replace, chars, is_ascii_alphanumeric, trim_matches, to_ascii_lowercase</code>
- [L1678](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1678) <code>fn csv_escape(value: &amp;str) -&gt; String</code> Вызовы и конструкции <code>replace</code>
- [L1682](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1682) <code>fn write_json&lt;T: Serialize + ?Sized&gt;(path: &amp;Path, value: &amp;T) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>create, to_writer_pretty</code>
- [L1688](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1688) <code>fn write_jsonl&lt;T: Serialize&gt;(path: &amp;Path, values: &amp;[T]) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>create, to_writer, flush</code>
- [L1698](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1698) <code>fn write_readme(out_dir: &amp;Path) -&gt; Result&lt;(), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>write, join</code>
- [L1734](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1734) <code>fn build_global_terrain_object_resolver(storage: &amp;CascAssetStorage) -&gt; (CatalogResolver, usize)</code> --- Dependency-scoped GameData resolver. Mirrors hots-forensics so map-local overrides win over shared data in the same order as the renderer. --- Build a forensic fallback for exact TerrainObject ids from installed GameData. This is intentionally *not* used to resolve ordinary actors or rendering overrides: it only fills missin · Вызовы и конструкции <code>catalog, entries, filter_map, as_str, replace, to_ascii_lowercase</code>
- [L1777](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1777) <code>fn casc_path_exists(storage: &amp;CascAssetStorage, path: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>catalog, resolve_virtual, is_some</code>
- [L1781](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1781) <code>fn load_scoped_catalog_document( storage: &amp;CascAssetStorage, resolver: &amp;mut CatalogResolver, path: &amp;str, scope_root: &amp;str, visited: &amp;mut HashSet&lt;String&gt;, stats: &amp;mut ScopedCatalogStats, )</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, insert, open, parse_catalog_includes, is_empty</code>
- [L1834](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1834) <code>fn load_scoped_catalog_scope( storage: &amp;CascAssetStorage, resolver: &amp;mut CatalogResolver, scope_root: &amp;str, visited: &amp;mut HashSet&lt;String&gt;, stats: &amp;mut ScopedCatalogStats, )</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, catalog, entries, filter_map, as_str</code>
- [L1885](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1885) <code>fn map_mod_scopes(storage: &amp;CascAssetStorage, map: &amp;StormMapStorage) -&gt; Result&lt;Vec&lt;String&gt;, Box&lt;dyn Error&gt;&gt;</code> GameData roots of the mods the map runs on, in the engine&#x27;s load order. · Вызовы и конструкции <code>map_mod_order, into_iter</code>
- [L1889](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1889) <code>fn load_stormmap_catalog_overrides(map: &amp;StormMapStorage, resolver: &amp;mut CatalogResolver) -&gt; usize</code> Вызовы и конструкции <code>read_member, parse_catalog, is_empty</code>
- [L1917](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1917) <code>fn asset_mounts_from_catalog_scopes(scopes: &amp;[String]) -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>replace, to_ascii_lowercase, insert, push_scope, strip_suffix</code>
- [L1956](../../../native/hots-native-app/src/bin/terrain-hole-scan.rs#L1956) <code>fn build_scoped_map_resolver( storage: &amp;CascAssetStorage, map: &amp;StormMapStorage, ) -&gt; Result&lt;(CatalogResolver, Vec&lt;String&gt;, ScopedCatalogStats), Box&lt;dyn Error&gt;&gt;</code> Вызовы и конструкции <code>load_scoped_catalog_scope, map_mod_scopes, load_stormmap_catalog_overrides</code>

## [native/hots-native-app/src/cooldowns.rs](../../../native/hots-native-app/src/cooldowns.rs)

The buttons of all ten heroes and what is left till each can be pressed again: beside the heroes in the two teams&#x27; lists, over their heads

Типы и модули <code>Hero, Cooldowns, Shown, tests</code>

- [L49](../../../native/hots-native-app/src/cooldowns.rs#L49) <code>pub fn Shown::is_ready(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_some_and</code>
- [L53](../../../native/hots-native-app/src/cooldowns.rs#L53) <code>fn Shown::part(&amp;self) -&gt; f32</code> The part of the time that is still to go. · Вызовы и конструкции <code>is_ready, clamp</code>
- [L59](../../../native/hots-native-app/src/cooldowns.rs#L59) <code>pub fn follow(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Before the picture is painted: the questions, the answers, and the buttons&#x27; pictures. · Вызовы и конструкции <code>as_mut, filter, knows_the_heroes, seen, position, unwrap_or</code>
- [L123](../../../native/hots-native-app/src/cooldowns.rs#L123) <code>pub fn of(engine: &amp;Engine, player: u8) -&gt; Vec&lt;Shown&gt;</code> The buttons of this player&#x27;s hero, in the order of the game&#x27;s panel; empty until they are known. · Вызовы и конструкции <code>position, unwrap_or, max, shown_buttons, into_iter, filter_map</code>
- [L142](../../../native/hots-native-app/src/cooldowns.rs#L142) <code>pub fn heroic(engine: &amp;Engine, player: u8) -&gt; Option&lt;Shown&gt;</code> The heroic ability alone: the first thing one asks before a fight. · Вызовы и конструкции <code>into_iter, find</code>
- [L145](../../../native/hots-native-app/src/cooldowns.rs#L145) <code>pub fn report(engine: &amp;Engine) -&gt; serde_json::Value</code> Вызовы и конструкции <code>map_or, join</code>
- [L150](../../../native/hots-native-app/src/cooldowns.rs#L150) <code>pub fn width(count: usize, side: f32) -&gt; f32</code> How far the row goes with sides of this length. · Вызовы и конструкции <code>gap</code>
- [L153](../../../native/hots-native-app/src/cooldowns.rs#L153) <code>fn gap(side: f32) -&gt; f32</code> Вызовы и конструкции <code>round, max</code>
- [L157](../../../native/hots-native-app/src/cooldowns.rs#L157) <code>pub fn paint(painter: &amp;egui::Painter, all: &amp;[Shown], from: Pos2, side: f32, shown: f32)</code> A row of them, from its upper left corner on. &#96;shown&#96;: how much of it is there, 0 to 1. · Вызовы и конструкции <code>enumerate, single, from_min_size, gap, splat</code>
- [L162](../../../native/hots-native-app/src/cooldowns.rs#L162) <code>fn single(painter: &amp;egui::Painter, one: &amp;Shown, rect: Rect, shown: f32)</code> Вызовы и конструкции <code>gamma_multiply, let, width, is_ready, round, rect_filled</code>
- [L196](../../../native/hots-native-app/src/cooldowns.rs#L196) <code>fn sweep(painter: &amp;egui::Painter, rect: Rect, part: f32, color: Color32)</code> The part that is still to go, as a hand of a clock leaves it: from the top on, the way a clock goes. · Вызовы и конструкции <code>width, let, sin_cos, center, ceil, max</code>
- [L219](../../../native/hots-native-app/src/cooldowns.rs#L219) <code>pub fn in_the_list(painter: &amp;egui::Painter, engine: &amp;Engine, player: u8, from: Pos2, wide: f32) -&gt; bool</code> In a row of a team&#x27;s list, in the place of the hero&#x27;s role. False: they are not known yet. · Вызовы и конструкции <code>is_empty, min, floor, paint</code>
- [L233](../../../native/hots-native-app/src/cooldowns.rs#L233) <code>pub fn on_the_face(painter: &amp;egui::Painter, engine: &amp;Engine, player: u8, face: Rect)</code> On the round picture of a list that is folded: whether the heroic ability is there. · Вызовы и конструкции <code>heroic, right_bottom, splat, let, is_ready, from_rgb</code>
- [L244](../../../native/hots-native-app/src/cooldowns.rs#L244) <code>fn one(left: f32, whole: f32, charges: Option&lt;(i32, i32)&gt;) -&gt; Shown</code>
- [L248](../../../native/hots-native-app/src/cooldowns.rs#L248) <code>fn what_runs_is_not_ready_unless_a_charge_is_left()</code> Вызовы и конструкции <code>one, is_ready</code>
- [L255](../../../native/hots-native-app/src/cooldowns.rs#L255) <code>fn the_hand_goes_from_the_whole_to_nothing()</code> Вызовы и конструкции <code>one, part</code>

## [native/hots-native-app/src/diagnostics.rs](../../../native/hots-native-app/src/diagnostics.rs)

Сбор диагностических данных клиента

- [L11](../../../native/hots-native-app/src/diagnostics.rs#L11) <code>fn file(name: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>runtime_log_path, with_file_name</code>
- [L14](../../../native/hots-native-app/src/diagnostics.rs#L14) <code>fn now() -&gt; u64</code> Вызовы и конструкции <code>now, duration_since, unwrap_or_default, as_secs</code>
- [L22](../../../native/hots-native-app/src/diagnostics.rs#L22) <code>pub fn start()</code> Вызовы и конструкции <code>create_dir_all, file, parent, rename, event, now</code>
- [L32](../../../native/hots-native-app/src/diagnostics.rs#L32) <code>pub fn event(text: &amp;str)</code> Вызовы и конструкции <code>try_lock, file, metadata, is_ok_and, rename, create</code>
- [L43](../../../native/hots-native-app/src/diagnostics.rs#L43) <code>pub fn failure(location: &amp;std::panic::Location&lt;&#x27;_&gt;, kind: &amp;str, text: &amp;str)</code> Вызовы и конструкции <code>file, rsplit, next, unwrap_or, split, is_ascii_hexdigit</code>
- [L77](../../../native/hots-native-app/src/diagnostics.rs#L77) <code>pub fn export() -&gt; io::Result&lt;PathBuf&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner, file, open, kind</code>
- [L94](../../../native/hots-native-app/src/diagnostics.rs#L94) <code>pub fn panel(ui: &amp;mut eframe::egui::Ui)</code> Вызовы и конструкции <code>with, add_space, separator, strong, small, button</code>

## [native/hots-native-app/src/direct_model.wgsl](../../../native/hots-native-app/src/direct_model.wgsl)

Шейдер графического конвейера

- [L173](../../../native/hots-native-app/src/direct_model.wgsl#L173) <code>fn retail_shadow_rotation(shadow_uv: vec2&lt;f32&gt;) -&gt; vec2&lt;f32&gt; {</code>
- [L185](../../../native/hots-native-app/src/direct_model.wgsl#L185) <code>fn rotate_shadow_offset(value: vec2&lt;f32&gt;, rotation: vec2&lt;f32&gt;) -&gt; vec2&lt;f32&gt; {</code>
- [L192](../../../native/hots-native-app/src/direct_model.wgsl#L192) <code>fn shadow_amount(light_clip: vec4&lt;f32&gt;) -&gt; f32 {</code>
- [L228](../../../native/hots-native-app/src/direct_model.wgsl#L228) <code>fn linear_to_authored(color: vec3&lt;f32&gt;) -&gt; vec3&lt;f32&gt; {</code>
- [L232](../../../native/hots-native-app/src/direct_model.wgsl#L232) <code>fn authored_to_linear(color: vec3&lt;f32&gt;) -&gt; vec3&lt;f32&gt; {</code>
- [L236](../../../native/hots-native-app/src/direct_model.wgsl#L236) <code>fn reflected_uv(input: VertexOut, normal: vec3&lt;f32&gt;) -&gt; vec2&lt;f32&gt; {</code>
- [L244](../../../native/hots-native-app/src/direct_model.wgsl#L244) <code>fn renderer_to_hots_direction(v: vec3&lt;f32&gt;) -&gt; vec3&lt;f32&gt; {</code>
- [L249](../../../native/hots-native-app/src/direct_model.wgsl#L249) <code>fn retail_environment_transform(v_renderer: vec3&lt;f32&gt;) -&gt; vec3&lt;f32&gt; {</code>
- [L262](../../../native/hots-native-app/src/direct_model.wgsl#L262) <code>fn environment_cube_direction(input: VertexOut, normal: vec3&lt;f32&gt;) -&gt; vec3&lt;f32&gt; {</code>
- [L296](../../../native/hots-native-app/src/direct_model.wgsl#L296) <code>fn triplanar_uv(position: vec3&lt;f32&gt;, normal: vec3&lt;f32&gt;) -&gt; vec2&lt;f32&gt; {</code>
- [L312](../../../native/hots-native-app/src/direct_model.wgsl#L312) <code>fn raw_layer_uv(input: VertexOut, source: u32, normal: vec3&lt;f32&gt;) -&gt; vec2&lt;f32&gt; {</code>
- [L359](../../../native/hots-native-app/src/direct_model.wgsl#L359) <code>fn flipbook_uv(local_uv: vec2&lt;f32&gt;, rows: u32, columns: u32, frame_value: u32) -&gt; vec2&lt;f32&gt; {</code>
- [L375](../../../native/hots-native-app/src/direct_model.wgsl#L375) <code>fn move_layer_uv(uv: vec2&lt;f32&gt;, offset_tiling: vec4&lt;f32&gt;, angle: f32, flags: u32) -&gt; vec2&lt;f32&gt; {</code>
- [L386](../../../native/hots-native-app/src/direct_model.wgsl#L386) <code>fn layer_uv_for(input: VertexOut, slot: u32, normal: vec3&lt;f32&gt;) -&gt; vec2&lt;f32&gt; {</code>
- [L406](../../../native/hots-native-app/src/direct_model.wgsl#L406) <code>fn sample_layer_texture(</code>
- [L426](../../../native/hots-native-app/src/direct_model.wgsl#L426) <code>fn choose_channel(texel: vec4&lt;f32&gt;, source: u32) -&gt; vec4&lt;f32&gt; {</code>
- [L435](../../../native/hots-native-app/src/direct_model.wgsl#L435) <code>fn mask_channel(texel: vec4&lt;f32&gt;, source: u32) -&gt; f32 {</code>
- [L443](../../../native/hots-native-app/src/direct_model.wgsl#L443) <code>fn compute_layer_color(</code>
- [L502](../../../native/hots-native-app/src/direct_model.wgsl#L502) <code>fn layer_math(texel_in: vec4&lt;f32&gt;, slot: u32) -&gt; vec4&lt;f32&gt; {</code>
- [L506](../../../native/hots-native-app/src/direct_model.wgsl#L506) <code>fn layer_fresnel_strength(input: VertexOut, normal: vec3&lt;f32&gt;, slot: u32) -&gt; f32 {</code>
- [L523](../../../native/hots-native-app/src/direct_model.wgsl#L523) <code>fn apply_layer_fresnel(</code>
- [L536](../../../native/hots-native-app/src/direct_model.wgsl#L536) <code>fn layer_replaces(operation: f32) -&gt; bool {</code>
- [L540](../../../native/hots-native-app/src/direct_model.wgsl#L540) <code>fn combine_layer(</code>
- [L576](../../../native/hots-native-app/src/direct_model.wgsl#L576) <code>fn authored_point_lighting(world: vec3&lt;f32&gt;, normal: vec3&lt;f32&gt;) -&gt; vec3&lt;f32&gt; {</code>
- [L608](../../../native/hots-native-app/src/direct_model.wgsl#L608) <code>fn surface_light(input: VertexOut) -&gt; SurfaceLight {</code>
- [L618](../../../native/hots-native-app/src/direct_model.wgsl#L618) <code>fn diffuse_lighting(surface: SurfaceLight, normal: vec3&lt;f32&gt;, ambient_occlusion: f32, shadow_visibility: f32) -&gt; vec3&lt;f32&gt; {</code>
- [L630](../../../native/hots-native-app/src/direct_model.wgsl#L630) <code>fn retail_fog_density(world: vec3&lt;f32&gt;) -&gt; f32 {</code>
- [L659](../../../native/hots-native-app/src/direct_model.wgsl#L659) <code>fn sample_terrain_normal_layer(detail_uv: vec2&lt;f32&gt;, layer: u32) -&gt; vec4&lt;f32&gt; {</code>
- [L670](../../../native/hots-native-app/src/direct_model.wgsl#L670) <code>fn terrain_height_weights(</code>
- [L803](../../../native/hots-native-app/src/direct_model.wgsl#L803) <code>fn rail_fetch(code: u32) -&gt; vec4&lt;f32&gt; {</code>
- [L818](../../../native/hots-native-app/src/direct_model.wgsl#L818) <code>fn rail_uv(input: VertexOut, channel: u32) -&gt; vec2&lt;f32&gt; {</code>
- [L826](../../../native/hots-native-app/src/direct_model.wgsl#L826) <code>fn rail_sample(slot: u32, uv: vec2&lt;f32&gt;) -&gt; vec4&lt;f32&gt; {</code>
- [L836](../../../native/hots-native-app/src/direct_model.wgsl#L836) <code>fn rail_gradient(</code>
- [L852](../../../native/hots-native-app/src/direct_model.wgsl#L852) <code>fn shade_rail(input: VertexOut) -&gt; vec4&lt;f32&gt; {</code>
- [L945](../../../native/hots-native-app/src/direct_model.wgsl#L945) <code>fn shade_actor(input: VertexOut) -&gt; vec4&lt;f32&gt; {</code>
- [L1277](../../../native/hots-native-app/src/direct_model.wgsl#L1277) <code>fn actor_soft_depth_fade(input: VertexOut) -&gt; f32 {</code>
- [L1347](../../../native/hots-native-app/src/direct_model.wgsl#L1347) <code>fn projection_surface_input(input: VertexOut) -&gt; VertexOut {</code>

## [native/hots-native-app/src/effects.tsv](../../../native/hots-native-app/src/effects.tsv)

Таблица данных движка


## [native/hots-native-app/src/embedded_assets.rs](../../../native/hots-native-app/src/embedded_assets.rs)

Окна клиента, управление, сцена и разбор матчей

Типы и модули <code>EmbeddedStormMapEntry, EmbeddedPortraitEntry, EmbeddedAbilityIconEntry</code>

- [L43](../../../native/hots-native-app/src/embedded_assets.rs#L43) <code>fn normalize(value: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, filter, is_ascii_alphanumeric, to_ascii_lowercase</code>
- [L51](../../../native/hots-native-app/src/embedded_assets.rs#L51) <code>pub(crate) fn stormmap_count() -&gt; usize</code>
- [L55](../../../native/hots-native-app/src/embedded_assets.rs#L55) <code>pub(crate) fn stormmap_slugs() -&gt; Vec&lt;&amp;&#x27;static str&gt;</code>
- [L59](../../../native/hots-native-app/src/embedded_assets.rs#L59) <code>fn fnv1a64(bytes: &amp;[u8]) -&gt; u64</code> Вызовы и конструкции <code>wrapping_mul</code>
- [L68](../../../native/hots-native-app/src/embedded_assets.rs#L68) <code>fn materialize_stormmap(entry: &amp;EmbeddedStormMapEntry, bytes: &amp;[u8]) -&gt; Result&lt;PathBuf, String&gt;</code> Вызовы и конструкции <code>portable_state_root, join, create_dir_all, map_err, display, fnv1a64</code>
- [L98](../../../native/hots-native-app/src/embedded_assets.rs#L98) <code>pub(crate) fn open_stormmap(slug: &amp;str) -&gt; Result&lt;Option&lt;(StormMapStorage, PathBuf)&gt;, String&gt;</code> Вызовы и конструкции <code>normalize, find, as_str, checked_add, ok_or_else, materialize_stormmap</code>
- [L120](../../../native/hots-native-app/src/embedded_assets.rs#L120) <code>pub(crate) fn hero_portrait_bytes(name: &amp;str) -&gt; Option&lt;&amp;&#x27;static [u8]&gt;</code> Вызовы и конструкции <code>normalize, find, checked_add</code>
- [L129](../../../native/hots-native-app/src/embedded_assets.rs#L129) <code>pub(crate) fn ability_icon_bytes(name: &amp;str) -&gt; Option&lt;&amp;&#x27;static [u8]&gt;</code> Вызовы и конструкции <code>rsplit, next, unwrap_or, find, eq_ignore_ascii_case, checked_add</code>
- [L138](../../../native/hots-native-app/src/embedded_assets.rs#L138) <code>pub(crate) fn android_asset_pack_bytes() -&gt; &amp;&#x27;static [u8]</code>

## [native/hots-native-app/src/engine_absent.rs](../../../native/hots-native-app/src/engine_absent.rs)

The client built without the engine (Android, or without the feature &#96;engine&#96;): the same names as in engine_view.rs, and no engine.

Типы и модули <code>Engine, Facts, Alone, Hero</code>

- [L6](../../../native/hots-native-app/src/engine_absent.rs#L6) <code>pub fn reserve()</code>
- [L8](../../../native/hots-native-app/src/engine_absent.rs#L8) <code>pub fn obstacle(_: Option&lt;&amp;RenderState&gt;) -&gt; Option&lt;String&gt;</code>
- [L21](../../../native/hots-native-app/src/engine_absent.rs#L21) <code>fn Engine::deref(&amp;self) -&gt; &amp;Facts</code>
- [L27](../../../native/hots-native-app/src/engine_absent.rs#L27) <code>pub fn Engine::is_choosing(&amp;self) -&gt; bool</code>
- [L30](../../../native/hots-native-app/src/engine_absent.rs#L30) <code>pub fn Engine::is_ready(&amp;self) -&gt; bool</code>
- [L33](../../../native/hots-native-app/src/engine_absent.rs#L33) <code>pub fn Engine::has_failed(&amp;self) -&gt; Option&lt;String&gt;</code>
- [L36](../../../native/hots-native-app/src/engine_absent.rs#L36) <code>pub fn Engine::start(_: &amp;RenderState, _: &amp;egui::Context) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>obstacle, unwrap_or_default</code>
- [L39](../../../native/hots-native-app/src/engine_absent.rs#L39) <code>pub fn Engine::poll(&amp;mut self)</code>
- [L42](../../../native/hots-native-app/src/engine_absent.rs#L42) <code>pub fn Engine::position(&amp;self) -&gt; Option&lt;f64&gt;</code>
- [L45](../../../native/hots-native-app/src/engine_absent.rs#L45) <code>pub fn Engine::paint(&amp;mut self, _: &amp;egui::Ui, _: Rect) -&gt; Option&lt;(Rect, Vec2)&gt;</code>
- [L48](../../../native/hots-native-app/src/engine_absent.rs#L48) <code>pub fn Engine::map_title(&amp;self) -&gt; Option&lt;String&gt;</code>
- [L51](../../../native/hots-native-app/src/engine_absent.rs#L51) <code>pub fn Engine::minimap_size(&amp;self) -&gt; Option&lt;Vec2&gt;</code>
- [L54](../../../native/hots-native-app/src/engine_absent.rs#L54) <code>pub fn Engine::paint_minimap(&amp;self, _: &amp;egui::Ui, _: Rect)</code>
- [L57](../../../native/hots-native-app/src/engine_absent.rs#L57) <code>pub fn Engine::report(&amp;self) -&gt; serde_json::Value</code>
- [L60](../../../native/hots-native-app/src/engine_absent.rs#L60) <code>pub fn Engine::rate(&amp;self) -&gt; (f32, f32)</code>
- [L68](../../../native/hots-native-app/src/engine_absent.rs#L68) <code>pub fn start(_: &amp;mut crate::NativeApp)</code>
- [L69](../../../native/hots-native-app/src/engine_absent.rs#L69) <code>pub fn show(_: &amp;egui::Context, _: &amp;mut crate::NativeApp) -&gt; bool</code>
- [L72](../../../native/hots-native-app/src/engine_absent.rs#L72) <code>pub fn open(_: &amp;mut crate::NativeApp, _: &amp;std::path::Path)</code>
- [L73](../../../native/hots-native-app/src/engine_absent.rs#L73) <code>pub fn open_start(_: &amp;mut crate::NativeApp)</code>
- [L74](../../../native/hots-native-app/src/engine_absent.rs#L74) <code>pub fn handed_over(_: &amp;mut crate::NativeApp)</code>
- [L75](../../../native/hots-native-app/src/engine_absent.rs#L75) <code>pub fn waits_for_the_one_before() -&gt; bool</code>
- [L78](../../../native/hots-native-app/src/engine_absent.rs#L78) <code>pub fn change_build(_: &amp;mut crate::NativeApp, _: u32)</code>
- [L79](../../../native/hots-native-app/src/engine_absent.rs#L79) <code>pub fn has_sandbox(_: u32) -&gt; bool</code>
- [L86](../../../native/hots-native-app/src/engine_absent.rs#L86) <code>pub fn hero(_: &amp;crate::NativeApp, _: u32) -&gt; Option&lt;Hero&gt;</code>
- [L89](../../../native/hots-native-app/src/engine_absent.rs#L89) <code>pub fn nick(_: &amp;crate::NativeApp, _: u32) -&gt; Option&lt;String&gt;</code>
- [L92](../../../native/hots-native-app/src/engine_absent.rs#L92) <code>pub fn picture(_: &amp;egui::Context, _: &amp;mut crate::NativeApp, _: u32, _: bool) -&gt; Option&lt;egui::TextureId&gt;</code>
- [L95](../../../native/hots-native-app/src/engine_absent.rs#L95) <code>pub fn roster(_: &amp;crate::NativeApp, _: u32) -&gt; usize</code>
- [L98](../../../native/hots-native-app/src/engine_absent.rs#L98) <code>pub fn life(_: &amp;crate::NativeApp, _: u32) -&gt; Option&lt;[f32; 2]&gt;</code>
- [L101](../../../native/hots-native-app/src/engine_absent.rs#L101) <code>pub fn choose(_: &amp;mut crate::NativeApp, _: u32)</code>
- [L102](../../../native/hots-native-app/src/engine_absent.rs#L102) <code>pub fn pick_hero(_: &amp;mut crate::NativeApp, _: u32, _: usize)</code>
- [L103](../../../native/hots-native-app/src/engine_absent.rs#L103) <code>pub fn skins(_: &amp;mut egui::Ui, _: &amp;mut crate::NativeApp, _: u32, _: usize) -&gt; bool</code>
- [L106](../../../native/hots-native-app/src/engine_absent.rs#L106) <code>pub fn may_pick(_: &amp;crate::NativeApp) -&gt; bool</code>
- [L109](../../../native/hots-native-app/src/engine_absent.rs#L109) <code>pub fn panel_switches(_: &amp;mut egui::Ui, _: &amp;mut crate::NativeApp)</code>
- [L110](../../../native/hots-native-app/src/engine_absent.rs#L110) <code>pub fn console(_: &amp;mut egui::Ui, _: &amp;mut crate::NativeApp)</code>
- [L111](../../../native/hots-native-app/src/engine_absent.rs#L111) <code>pub fn console_height(_: &amp;crate::NativeApp) -&gt; f32</code>
- [L114](../../../native/hots-native-app/src/engine_absent.rs#L114) <code>pub fn abilities(_: &amp;crate::NativeApp) -&gt; Vec&lt;(String, String)&gt;</code>
- [L117](../../../native/hots-native-app/src/engine_absent.rs#L117) <code>pub fn has_the_keys(_: &amp;crate::NativeApp) -&gt; bool</code>
- [L120](../../../native/hots-native-app/src/engine_absent.rs#L120) <code>pub fn keys(_: &amp;egui::Context, _: &amp;mut crate::NativeApp, _: &amp;mut egui::RawInput)</code>
- [L121](../../../native/hots-native-app/src/engine_absent.rs#L121) <code>pub fn spot(engine: &amp;Engine, _: &amp;[&amp;str]) -&gt; Option&lt;egui::Pos2&gt;</code>
- [L124](../../../native/hots-native-app/src/engine_absent.rs#L124) <code>pub fn map_menu(_: &amp;mut egui::Ui, _: &amp;mut crate::NativeApp)</code>
- [L125](../../../native/hots-native-app/src/engine_absent.rs#L125) <code>pub fn map_show(_: &amp;egui::Context, _: &amp;mut crate::NativeApp)</code>
- [L126](../../../native/hots-native-app/src/engine_absent.rs#L126) <code>pub fn focus(_: &amp;mut crate::NativeApp, _: u32)</code>
- [L127](../../../native/hots-native-app/src/engine_absent.rs#L127) <code>pub fn workspace(_: &amp;mut egui::Ui, _: Rect, _: &amp;egui::Response, _: &amp;mut crate::NativeApp)</code>
- [L128](../../../native/hots-native-app/src/engine_absent.rs#L128) <code>pub fn automation(engine: &amp;mut Engine, _: &amp;str) -&gt; Result&lt;(), String&gt;</code>

## [native/hots-native-app/src/engine_arena.rs](../../../native/hots-native-app/src/engine_arena.rs)

Placements of the sandbox (&#96;Arena&#96; of play/live.rs): how many units were kept and how many stand again, and which do not. The file has a

Типы и модули <code>Count, Opening, Saving, Arena</code>

- [L34](../../../native/hots-native-app/src/engine_arena.rs#L34) <code>pub fn Arena::placed(&amp;mut self, unit: u32)</code>
- [L39](../../../native/hots-native-app/src/engine_arena.rs#L39) <code>pub fn Arena::refused(&amp;mut self)</code>
- [L44](../../../native/hots-native-app/src/engine_arena.rs#L44) <code>pub fn Arena::report(&amp;self) -&gt; serde_json::Value</code>
- [L50](../../../native/hots-native-app/src/engine_arena.rs#L50) <code>fn wanted(text: &amp;str) -&gt; Count</code> The lines &#96;hero PLAYER NAME ...&#96; and &#96;unit KIND PLAYER ...&#96;. · Вызовы и конструкции <code>lines, split_whitespace, let, entry, parse, unwrap_or</code>
- [L64](../../../native/hots-native-app/src/engine_arena.rs#L64) <code>fn name(engine: &amp;Engine, kind: Option&lt;&amp;String&gt;) -&gt; String</code> The name a unit has in such a file: a hero goes by its own, not by its unit&#x27;s. · Вызовы и конструкции <code>hero_of, cloned, unwrap_or_default</code>
- [L68](../../../native/hots-native-app/src/engine_arena.rs#L68) <code>fn without(all: &amp;Count, some: &amp;Count) -&gt; Vec&lt;String&gt;</code> Those of &#96;all&#96; that are not among &#96;some&#96;. · Вызовы и конструкции <code>filter_map, copied, unwrap_or, then</code>
- [L74](../../../native/hots-native-app/src/engine_arena.rs#L74) <code>fn sum(count: &amp;Count) -&gt; i32</code> Вызовы и конструкции <code>values, sum</code>
- [L78](../../../native/hots-native-app/src/engine_arena.rs#L78) <code>pub fn save(engine: &amp;mut Engine, file: &amp;Path)</code> Вызовы и конструкции <code>seen, entry, name, or_default, changed, send</code>
- [L87](../../../native/hots-native-app/src/engine_arena.rs#L87) <code>pub fn open(engine: &amp;mut Engine, file: &amp;Path)</code> Вызовы и конструкции <code>read_to_string, now, wanted, send</code>
- [L95](../../../native/hots-native-app/src/engine_arena.rs#L95) <code>fn changed(file: &amp;Path) -&gt; Option&lt;SystemTime&gt;</code> Вызовы и конструкции <code>metadata, modified</code>
- [L99](../../../native/hots-native-app/src/engine_arena.rs#L99) <code>pub fn poll(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>take, changed, is_some_and, elapsed, is_ok_and, as_millis</code>

## [native/hots-native-app/src/engine_camera.rs](../../../native/hots-native-app/src/engine_camera.rs)

The camera over the engine&#x27;s picture, led as the one of the client&#x27;s own scene (ui.rs::workspace, scene.rs::paint): the same six

Типы и модули <code>Rig, WithHim, Map</code>

- [L59](../../../native/hots-native-app/src/engine_camera.rs#L59) <code>fn WithHim::default() -&gt; Self</code>
- [L70](../../../native/hots-native-app/src/engine_camera.rs#L70) <code>fn person(mode: CameraMode) -&gt; Option&lt;Person&gt;</code>
- [L78](../../../native/hots-native-app/src/engine_camera.rs#L78) <code>fn begins(person: Person) -&gt; (f32, f32)</code> The angle down at which a view begins, and its lens.
- [L87](../../../native/hots-native-app/src/engine_camera.rs#L87) <code>pub fn Rig::looks(&amp;self) -&gt; Option&lt;f32&gt;</code> Where the head looks that the player turns himself. · Вызовы и конструкции <code>then_some</code>
- [L90](../../../native/hots-native-app/src/engine_camera.rs#L90) <code>pub fn Rig::border(&amp;self) -&gt; u8</code>
- [L93](../../../native/hots-native-app/src/engine_camera.rs#L93) <code>pub fn Rig::is_free(&amp;self) -&gt; bool</code>
- [L99](../../../native/hots-native-app/src/engine_camera.rs#L99) <code>fn lens(mode: CameraMode) -&gt; f32</code> scene.rs::paint
- [L110](../../../native/hots-native-app/src/engine_camera.rs#L110) <code>fn Map::of(cameras: &amp;Cameras) -&gt; Option&lt;Self&gt;</code> Вызовы и конструкции <code>then</code>
- [L115](../../../native/hots-native-app/src/engine_camera.rs#L115) <code>fn Map::kept(&amp;self, pan: Vec2, bounds: Option&lt;[f32; 4]&gt;) -&gt; Vec2</code> Within the map, and within the square a map of one&#x27;s own keeps the camera in. · Вызовы и конструкции <code>clamp, map_or</code>
- [L119](../../../native/hots-native-app/src/engine_camera.rs#L119) <code>fn Map::span(&amp;self) -&gt; f32</code> Вызовы и конструкции <code>max_elem</code>
- [L123](../../../native/hots-native-app/src/engine_camera.rs#L123) <code>fn Map::distance(&amp;self, mode: CameraMode, aspect: f32, fov: f32) -&gt; f32</code> The distance of a mode at zoom 1. · Вызовы и конструкции <code>span, max, tan</code>
- [L137](../../../native/hots-native-app/src/engine_camera.rs#L137) <code>pub fn footprint(cameras: &amp;Cameras) -&gt; Vec&lt;[f32; 2]&gt;</code> What of the map the camera sees, as the corners of a piece of it, in the world: the plane at the height it looks at, cut by the sides of the picture. The engine&#x27;s own sign for it is an upright rectangle (0x7f08d0), which a turned camera has none of. · Вызовы и конструкции <code>let, view, sin_cos, from_fn, dot, sqrt</code>
- [L173](../../../native/hots-native-app/src/engine_camera.rs#L173) <code>fn hero(app: &amp;NativeApp, engine: &amp;Engine) -&gt; Option&lt;u32&gt;</code> The unit a view of &quot;the hero&quot; is about: the one that is led, or the player&#x27;s chosen in the client&#x27;s lists. · Вызовы и конструкции <code>selected_gameplay_unit_id, hero_of_player</code>
- [L179](../../../native/hots-native-app/src/engine_camera.rs#L179) <code>fn leave_the_game(app: &amp;mut NativeApp, rig: &amp;mut Rig, from: &amp;View, map: &amp;Map, aspect: f32)</code> From the game&#x27;s camera to the free one, without a jump. · Вызовы и конструкции <code>distance</code>
- [L187](../../../native/hots-native-app/src/engine_camera.rs#L187) <code>pub fn go_on(ui: &amp;egui::Ui, rect: Rect, response: &amp;egui::Response, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>take, cameras, let, input, cfg, all</code>
- [L208](../../../native/hots-native-app/src/engine_camera.rs#L208) <code>fn view(ui: &amp;egui::Ui, rect: Rect, response: &amp;egui::Response, app: &amp;mut NativeApp, engine: &amp;mut Engine, rig: &amp;mut Rig, cameras: &amp;Cameras, map: &amp;Map) -&gt; Option&lt;View&gt;</code> Вызовы и конструкции <code>width, height, max, is_none, set_camera_mode, take</code>
- [L363](../../../native/hots-native-app/src/engine_camera.rs#L363) <code>fn with_him(ui: &amp;egui::Ui, response: &amp;egui::Response, app: &amp;mut NativeApp, engine: &amp;mut Engine, rig: &amp;mut Rig, who: Person, cameras: &amp;Cameras) -&gt; Option&lt;View&gt;</code> From behind the hero or out of his eyes (play/person.rs goes after him and turns with him): the mouse with its middle button down turns the head, the wheel comes nearer, up to his eyes, and back. When he goes on, the look goes ahead again by itself. A hero that is led is another matter (engine_walk.rs): there the head goes with · Вызовы и конструкции <code>find_map, hero_of_player, seen, find, take, or_else</code>
- [L418](../../../native/hots-native-app/src/engine_camera.rs#L418) <code>fn at_the_border(ui: &amp;egui::Ui, rect: Rect, cameras: &amp;Cameras, rig: &amp;mut Rig) -&gt; Vec2</code> How far the camera goes in this picture while the pointer stands at the border of the screen: right, up; in the world. As the game does it (0x6eaa00 takes the border, 0x6ebbd0 goes): as fast as the camera&#x27;s data say, by the user&#x27;s option from 1 to 100, at first 50 (0x179860). The data&#x27;s time to get faster and slower is 0 for a c · Вызовы и конструкции <code>ctx, pixels_per_point, let, input, latest_pos, min</code>
- [L429](../../../native/hots-native-app/src/engine_camera.rs#L429) <code>fn by_the_keys(ui: &amp;egui::Ui, cameras: &amp;Cameras, rig: &amp;mut Rig) -&gt; Vec2</code> The same by the keys (0x6ea300 takes them), which have a speed of their own: &quot;keyboardscrollspeed&quot;, at first 20 (0x179320). · Вызовы и конструкции <code>let, input, held, min, get_or_insert_with, setting</code>
- [L442](../../../native/hots-native-app/src/engine_camera.rs#L442) <code>fn places(ui: &amp;egui::Ui, engine: &amp;mut Engine, rig: &amp;mut Rig, cameras: &amp;Cameras, map: &amp;Map) -&gt; bool</code> The keys of the kept places. True: the camera has gone to one. A place that is not on this map is none. · Вызовы и конструкции <code>rposition, went_down, view, filter, kept, is_some</code>
- [L457](../../../native/hots-native-app/src/engine_camera.rs#L457) <code>fn goes(cameras: &amp;Cameras, step: Vec2, speed: f32, seconds: f32) -&gt; Vec2</code> Вызовы и конструкции <code>clamp</code>
- [L465](../../../native/hots-native-app/src/engine_camera.rs#L465) <code>fn to_unit(app: &amp;mut NativeApp, rig: &amp;mut Rig, engine: &amp;Engine, map: &amp;Map, tag: u32)</code> Over this unit now; a view that follows goes on following. · Вызовы и конструкции <code>seen, find</code>

## [native/hots-native-app/src/engine_console.rs](../../../native/hots-native-app/src/engine_console.rs)

The panel below the engine&#x27;s picture: the run of the match (pause, speed, the way through it), the hero that is led with its

Типы и модули <code>Sandbox</code>

- [L39](../../../native/hots-native-app/src/engine_console.rs#L39) <code>pub fn Sandbox::close(&amp;mut self) -&gt; bool</code> The windows go; false: there were none. · Вызовы и конструкции <code>take</code>
- [L43](../../../native/hots-native-app/src/engine_console.rs#L43) <code>pub fn Sandbox::is_open(&amp;self) -&gt; bool</code> Something of it is to be clicked.
- [L46](../../../native/hots-native-app/src/engine_console.rs#L46) <code>pub fn Sandbox::set_talents(&amp;mut self, open: bool)</code>
- [L47](../../../native/hots-native-app/src/engine_console.rs#L47) <code>pub fn Sandbox::turn_talents(&amp;mut self)</code>
- [L52](../../../native/hots-native-app/src/engine_console.rs#L52) <code>fn Sandbox::default() -&gt; Self</code>
- [L86](../../../native/hots-native-app/src/engine_console.rs#L86) <code>fn time(engine: &amp;Engine, at: f32) -&gt; Option&lt;String&gt;</code> A loop in the game&#x27;s own time, written as the game writes it at the top: whole seconds, below 0 before the gates open. None as long as the match&#x27;s script has not set its timers: the game shows 00:00 then. · Вызовы и конструкции <code>abs</code>
- [L93](../../../native/hots-native-app/src/engine_console.rs#L93) <code>pub fn height(app: &amp;NativeApp) -&gt; f32</code> How high the panel is: with the hero in it, or the run of the match alone when the hero&#x27;s panel is the game&#x27;s own (engine_hero.rs). · Вызовы и конструкции <code>screen_is_its, is_some_and, hero_at_its_place</code>
- [L100](../../../native/hots-native-app/src/engine_console.rs#L100) <code>pub fn show(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>screen_is_its, status, pal, layer_frame, inner_margin, symmetric</code>
- [L153](../../../native/hots-native-app/src/engine_console.rs#L153) <code>pub fn over_the_picture(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> The same over the picture, when it has the whole screen: the hero, and the run of the match as long as a recording runs. · Вызовы и конструкции <code>palette_of, let, led, is_some, hero_at_its_place, above_the_buttons</code>
- [L177](../../../native/hots-native-app/src/engine_console.rs#L177) <code>fn transport(ui: &amp;mut egui::Ui, engine: &amp;mut Engine) -&gt; bool</code> True when another replay is wanted. · Вызовы и конструкции <code>pal, hero_at_its_place, data, is_some_and, available_width, with</code>
- [L276](../../../native/hots-native-app/src/engine_console.rs#L276) <code>pub fn hero_buttons(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> What the client has beside the game&#x27;s own panel of the hero. · Вызовы и конструкции <code>led, icon_button, is_some, clicked, send</code>
- [L290](../../../native/hots-native-app/src/engine_console.rs#L290) <code>fn way(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> The way through the match: a press goes there. · Вызовы и конструкции <code>pal, position, unwrap_or, max, let, allocate_exact_size</code>
- [L335](../../../native/hots-native-app/src/engine_console.rs#L335) <code>fn hero(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp)</code> The hero that is led: its picture, life, energy, the buttons of its abilities. · Вызовы и конструкции <code>pal, seen, find, copied, centered_and_justified, label</code>
- [L417](../../../native/hots-native-app/src/engine_console.rs#L417) <code>fn ability(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, button: &amp;engine_ui::Button, player: u8, ready: hots_play::play::surface::look::Ready, aiming: bool, own: bool) -&gt; bool</code> One button of the command card, in the game&#x27;s own frame. True when it is pressed. · Вызовы и конструкции <code>let, allocate_exact_size, splat, click, painter_at, expand</code>
- [L457](../../../native/hots-native-app/src/engine_console.rs#L457) <code>fn windows(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>talents, sandbox, windows, window</code>
- [L475](../../../native/hots-native-app/src/engine_console.rs#L475) <code>fn led(engine: &amp;Engine) -&gt; Option&lt;Unit&gt;</code> Вызовы и конструкции <code>let, seen, find, copied</code>
- [L480](../../../native/hots-native-app/src/engine_console.rs#L480) <code>fn talents(context: &amp;egui::Context, app: &amp;mut NativeApp, sand: &amp;mut Sandbox)</code> Вызовы и конструкции <code>led, let, hero, unwrap_or_default, window, open</code>
- [L529](../../../native/hots-native-app/src/engine_console.rs#L529) <code>fn slider(ui: &amp;mut egui::Ui, label: &amp;str, moved: &amp;mut Option&lt;f32&gt;, now: f32, most: f32, suffix: &amp;str) -&gt; Option&lt;f32&gt;</code> &#96;value&#96; as the engine has it, moved by the user and sent when let go. · Вызовы и конструкции <code>unwrap_or, horizontal, add_sized, halign, add, max</code>
- [L545](../../../native/hots-native-app/src/engine_console.rs#L545) <code>fn sandbox(context: &amp;egui::Context, app: &amp;mut NativeApp, sand: &amp;mut Sandbox)</code> Вызовы и конструкции <code>let, led, window, open, default_width, vscroll</code>

## [native/hots-native-app/src/engine_cursor.rs](../../../native/hots-native-app/src/engine_cursor.rs)

The game&#x27;s own cursors over the engine&#x27;s picture. Which one, the interface&#x27;s own code says (play/aim.rs, &#96;cursor&#96;), its pictures are the installed

Типы и модули <code>Kept, Texel, tests</code>

- [L31](../../../native/hots-native-app/src/engine_cursor.rs#L31) <code>fn sample(texels: &amp;[Texel], sides: [usize; 2], u: f32, v: f32) -&gt; Texel</code> 0xcab480: the four points on each side in the order of a cubic (1.5, 2.5, 0.5); beside the picture there is nothing. · Вызовы и конструкции <code>let, floor, contains, from_fn, between, clamp</code>
- [L48](../../../native/hots-native-app/src/engine_cursor.rs#L48) <code>fn drawn(pictures: [Option&lt;&amp;ColorImage&gt;; 3], side: usize) -&gt; Vec&lt;Texel&gt;</code> &#96;side&#96; pixels each way out of the pictures of 16, 32 and 64. · Вызовы и конструкции <code>to_srgba_unmultiplied, let, clamp, sample, from_fn, unwrap_or_default</code>
- [L63](../../../native/hots-native-app/src/engine_cursor.rs#L63) <code>fn made(texels: &amp;[Texel], side: usize, hot: [u32; 2]) -&gt; Option&lt;isize&gt;</code> Вызовы и конструкции <code>null_mut, CreateDIBSection, enumerate, add, write, CreateIconIndirect</code>
- [L82](../../../native/hots-native-app/src/engine_cursor.rs#L82) <code>unsafe extern &quot;system&quot; fn first_shown(window: HWND, found: LPARAM) -&gt; BOOL</code> The client&#x27;s window: of this thread&#x27;s the one that is on the screen and belongs to no other. · Вызовы и конструкции <code>IsWindowVisible, as_bool, GetWindow, map_or, is_invalid</code>
- [L90](../../../native/hots-native-app/src/engine_cursor.rs#L90) <code>unsafe extern &quot;system&quot; fn asked(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -&gt; LRESULT</code> The system asks the window for the cursor whenever the mouse moves over it. · Вызовы и конструкции <code>load, SetCursor, HCURSOR, LRESULT, CallWindowProcW</code>
- [L99](../../../native/hots-native-app/src/engine_cursor.rs#L99) <code>pub fn none()</code> The client&#x27;s own cursor again. · Вызовы и конструкции <code>store</code>
- [L105](../../../native/hots-native-app/src/engine_cursor.rs#L105) <code>pub fn go_on(context: &amp;egui::Context)</code> Before every picture of the client: with the engine&#x27;s picture gone the cursor goes too. · Вызовы и конструкции <code>load, cumulative_pass_nr, none</code>
- [L111](../../../native/hots-native-app/src/engine_cursor.rs#L111) <code>pub fn show(context: &amp;egui::Context, app: &amp;mut NativeApp, cursor: &amp;Cursor) -&gt; bool</code> In the place of the system&#x27;s one, from now on. False: its pictures are not here yet. · Вызовы и конструкции <code>lock, unwrap_or_else, into_inner, get_or_insert_with, setting_of_the_account, parse</code>
- [L169](../../../native/hots-native-app/src/engine_cursor.rs#L169) <code>fn a_cursor_of_its_own_size_stays_as_it_is()</code> Вызовы и конструкции <code>from_rgba_unmultiplied, let, picture, drawn, to_srgba_unmultiplied</code>

## [native/hots-native-app/src/engine_hero.rs](../../../native/hots-native-app/src/engine_hero.rs)

The hero&#x27;s panel at the place the game has it (play/watched.rs): the engine draws the portrait, the bars and the buttons, the client

Типы и модули <code>Tip, Panel</code>

- [L52](../../../native/hots-native-app/src/engine_hero.rs#L52) <code>pub fn Panel::report(&amp;self) -&gt; serde_json::Value</code>
- [L58](../../../native/hots-native-app/src/engine_hero.rs#L58) <code>pub fn tip(engine: &amp;mut Engine, face: &amp;str, player: u8) -&gt; Option&lt;(String, String)&gt;</code> Name and text as the game would show them for this player now; asked for anew as long as they are looked at, a level changes them. · Вызовы и конструкции <code>remove, unwrap_or, now, told, is_none, elapsed</code>
- [L73](../../../native/hots-native-app/src/engine_hero.rs#L73) <code>pub fn show_tip(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, face: &amp;str, player: u8, hotkey: &amp;str)</code> The text in a hint: the name, the key, what it does. · Вызовы и конструкции <code>pal, set_max_width, tip, ctx, request_repaint_after, from_millis</code>
- [L94](../../../native/hots-native-app/src/engine_hero.rs#L94) <code>pub fn keys(context: &amp;egui::Context, app: &amp;mut NativeApp, raw: &amp;mut egui::RawInput)</code> Tab belongs to the game&#x27;s table, not to egui&#x27;s way from field to field; told before egui sees the keys. · Вызовы и конструкции <code>engine_draws, wants_keyboard_input, is_editing, raw_keys, retain, is_of</code>
- [L113](../../../native/hots-native-app/src/engine_hero.rs#L113) <code>pub fn waiting(engine: &amp;Engine) -&gt; Option&lt;(u8, Vec&lt;Talent&gt;)&gt;</code> The lowest tier whose level is reached and that has no talent yet: what the quick choice is about. · Вызовы и конструкции <code>let, any, contains, find, is_open, filter</code>
- [L122](../../../native/hots-native-app/src/engine_hero.rs#L122) <code>pub fn choose_talent(engine: &amp;mut Engine, place: u8)</code> The talent that stands at this place (1 to 5) of that tier. · Вызовы и конструкции <code>waiting, filter, wrapping_sub, order, send</code>
- [L131](../../../native/hots-native-app/src/engine_hero.rs#L131) <code>pub fn quick_talents(ui: &amp;egui::Ui, app: &amp;mut NativeApp, over: Rect)</code> As long as the key for it is held (at first Control): the talents that can be taken now, above the hero&#x27;s buttons. · Вызовы и конструкции <code>ctx, wants_keyboard_input, input, held, waiting, let</code>
- [L179](../../../native/hots-native-app/src/engine_hero.rs#L179) <code>pub fn go_on(engine: &amp;mut Engine)</code> The engine hears whose panel is wanted, and of Tab: a press opens the table, the next one closes it. · Вызовы и конструкции <code>hero_at_its_place, is_some, send, Watch, take, Key</code>
- [L192](../../../native/hots-native-app/src/engine_hero.rs#L192) <code>pub fn in_the_picture(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, whole: Rect, size: Vec2)</code> The panel in the whole picture, which lies at &#96;whole&#96; with &#96;size&#96; pixels: its presses and hints. · Вызовы и конструкции <code>layout, size, from_min_max, intersect, clip_rect, ctx</code>
- [L258](../../../native/hots-native-app/src/engine_hero.rs#L258) <code>fn hint(ui: &amp;egui::Ui, rect: Rect, show: impl FnOnce(&amp;mut egui::Ui))</code> A word of the client&#x27;s own beside a place of the picture. · Вызовы и конструкции <code>always_open, ctx, layer_id, with, ParentRect, gap</code>
- [L262](../../../native/hots-native-app/src/engine_hero.rs#L262) <code>pub fn above_the_buttons(engine: &amp;Engine) -&gt; f32</code> How high above the picture&#x27;s lower edge the game&#x27;s buttons begin: what the client puts there stands above them. · Вызовы и конструкции <code>let, picture_size, layout, filter, is_some_and, reduce</code>
- [L270](../../../native/hots-native-app/src/engine_hero.rs#L270) <code>pub fn spot(engine: &amp;Engine, words: &amp;[&amp;str]) -&gt; Option&lt;Pos2&gt;</code> The places of the window the automation can put the pointer to: &#96;slot NAME&#96;, &#96;portrait&#96;, &#96;group NUMBER&#96;, &#96;talent PLAYER CELL&#96; (0 to 6), &#96;table X Y&#96; (parts of the open table&#x27;s width and height). · Вызовы и конструкции <code>let, layout, picture_size, find, parse, filter</code>

## [native/hots-native-app/src/engine_keys.rs](../../../native/hots-native-app/src/engine_keys.rs)

The hero&#x27;s keys as the game has them: its names of the commands and their keys at first (gamehotkeys.txt), its groups

Типы и модули <code>Act, Entry, Base, Combo, Cast, File, Keys, Whose, Page, Found, tests</code>

- [L60](../../../native/hots-native-app/src/engine_keys.rs#L60) <code>const fn e(name: &amp;&#x27;static str, title: &amp;&#x27;static str, keys: &amp;&#x27;static str, group: usize, act: Act) -&gt; Entry</code>
- [L267](../../../native/hots-native-app/src/engine_keys.rs#L267) <code>fn cap(key: Key) -&gt; Option&lt;String&gt;</code> What the key at this place says in the language of the keyboard. · Вызовы и конструкции <code>link, GetKeyboardLayout, MapVirtualKeyExW, find_map, position, from_u32</code>
- [L282](../../../native/hots-native-app/src/engine_keys.rs#L282) <code>fn place_of(event: &amp;Event) -&gt; Option&lt;Key&gt;</code> The key a press is of, by its place. · Вызовы и конструкции <code>unwrap_or</code>
- [L296](../../../native/hots-native-app/src/engine_keys.rs#L296) <code>fn Combo::parse(text: &amp;str) -&gt; Option&lt;Self&gt;</code> Вызовы и конструкции <code>split, position, eq_ignore_ascii_case, find, Mouse, Key</code>
- [L309](../../../native/hots-native-app/src/engine_keys.rs#L309) <code>fn Combo::words(&amp;self) -&gt; String</code> Вызовы и конструкции <code>Key, find, Mouse, zip, filter, chain</code>
- [L318](../../../native/hots-native-app/src/engine_keys.rs#L318) <code>fn Combo::label(&amp;self) -&gt; String</code> For the eye. · Вызовы и конструкции <code>Key, find, cap, unwrap_or_else, symbol_or_name, Mouse</code>
- [L334](../../../native/hots-native-app/src/engine_keys.rs#L334) <code>fn Combo::is_escape(&amp;self) -&gt; bool</code> It ends the waiting for a key. · Вызовы и конструкции <code>Key</code>
- [L337](../../../native/hots-native-app/src/engine_keys.rs#L337) <code>fn Combo::weight(&amp;self) -&gt; usize</code> Вызовы и конструкции <code>filter, count</code>
- [L341](../../../native/hots-native-app/src/engine_keys.rs#L341) <code>fn Combo::fits(&amp;self, now: [bool; 3]) -&gt; bool</code> The modifiers it asks for are down, and no other but the one that queues orders. · Вызовы и конструкции <code>load, all</code>
- [L350](../../../native/hots-native-app/src/engine_keys.rs#L350) <code>pub fn queued(input: &amp;egui::InputState) -&gt; bool</code> An order that is given now waits for those before it. · Вызовы и конструкции <code>modifiers, load, is_some_and</code>
- [L353](../../../native/hots-native-app/src/engine_keys.rs#L353) <code>fn modifiers(input: &amp;egui::InputState) -&gt; [bool; 3]</code>
- [L369](../../../native/hots-native-app/src/engine_keys.rs#L369) <code>fn Cast::parse(text: &amp;str) -&gt; Self</code> Вызовы и конструкции <code>find, eq_ignore_ascii_case, trim, map_or</code>
- [L372](../../../native/hots-native-app/src/engine_keys.rs#L372) <code>fn Cast::word(self) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>find, map_or</code>
- [L382](../../../native/hots-native-app/src/engine_keys.rs#L382) <code>fn File::default() -&gt; Self</code> Вызовы и конструкции <code>parse</code>
- [L387](../../../native/hots-native-app/src/engine_keys.rs#L387) <code>fn File::parse(text: &amp;str) -&gt; Self</code> Вызовы и конструкции <code>trim_start_matches, lines, strip_prefix, strip_suffix, let, split_once</code>
- [L398](../../../native/hots-native-app/src/engine_keys.rs#L398) <code>fn File::text(&amp;self) -&gt; String</code>
- [L401](../../../native/hots-native-app/src/engine_keys.rs#L401) <code>fn File::get(&amp;self, section: &amp;str, name: &amp;str) -&gt; Option&lt;&amp;str&gt;</code> Вызовы и конструкции <code>find, as_str</code>
- [L404](../../../native/hots-native-app/src/engine_keys.rs#L404) <code>fn File::set(&amp;mut self, section: &amp;str, name: &amp;str, value: Option&lt;String&gt;)</code> Вызовы и конструкции <code>any, iter_mut, find, position, drop, remove</code>
- [L471](../../../native/hots-native-app/src/engine_keys.rs#L471) <code>fn folder() -&gt; PathBuf</code> Вызовы и конструкции <code>portable_state_root, join</code>
- [L474](../../../native/hots-native-app/src/engine_keys.rs#L474) <code>fn path_of(preset: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>folder, join</code>
- [L477](../../../native/hots-native-app/src/engine_keys.rs#L477) <code>fn choice() -&gt; PathBuf</code> Вызовы и конструкции <code>folder, join</code>
- [L480](../../../native/hots-native-app/src/engine_keys.rs#L480) <code>fn read(path: &amp;Path) -&gt; Option&lt;File&gt;</code> Вызовы и конструкции <code>read, parse, from_utf8_lossy</code>
- [L483](../../../native/hots-native-app/src/engine_keys.rs#L483) <code>fn own_file() -&gt; PathBuf</code> Вызовы и конструкции <code>folder, join</code>
- [L487](../../../native/hots-native-app/src/engine_keys.rs#L487) <code>fn Keys::nothing() -&gt; Self</code>
- [L493](../../../native/hots-native-app/src/engine_keys.rs#L493) <code>fn Keys::load() -&gt; Self</code> Вызовы и конструкции <code>read_to_string, choice, unwrap_or_default, trim, nothing, own_file</code>
- [L505](../../../native/hots-native-app/src/engine_keys.rs#L505) <code>fn Keys::follow(&amp;mut self)</code> What is set up in the game, of the account that played last. · Вызовы и конструкции <code>used_in_the_game, read, let, map_or, understand, remember</code>
- [L513](../../../native/hots-native-app/src/engine_keys.rs#L513) <code>fn Keys::remember(&amp;self, choice_is: &amp;str)</code> Вызовы и конструкции <code>create_dir_all, folder, write, choice</code>
- [L517](../../../native/hots-native-app/src/engine_keys.rs#L517) <code>fn Keys::title(&amp;self) -&gt; String</code> Вызовы и конструкции <code>title_of_the_game, as_deref</code>
- [L524](../../../native/hots-native-app/src/engine_keys.rs#L524) <code>fn Keys::choose(&amp;mut self, preset: Option&lt;String&gt;)</code> Вызовы и конструкции <code>read, path_of, unwrap_or_default, understand, remember, as_deref</code>
- [L531](../../../native/hots-native-app/src/engine_keys.rs#L531) <code>fn Keys::understand(&amp;mut self)</code> Вызовы и конструкции <code>unwrap_or, split, filter_map, insert, position, eq_ignore_ascii_case</code>
- [L542](../../../native/hots-native-app/src/engine_keys.rs#L542) <code>fn Keys::is_for_the_left_hand(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>all</code>
- [L546](../../../native/hots-native-app/src/engine_keys.rs#L546) <code>fn Keys::keep(&amp;mut self)</code> The preset has changed: a standard one becomes the user&#x27;s first. · Вызовы и конструкции <code>is_none, free_name, understand, let, create_dir_all, folder</code>
- [L559](../../../native/hots-native-app/src/engine_keys.rs#L559) <code>fn Keys::counts(&amp;self, entry: &amp;Entry, combo: &amp;Combo) -&gt; bool</code> What this key does now: in the views of a person the keys of their group are theirs alone. · Вызовы и конструкции <code>load, of_a_person</code>
- [L563](../../../native/hots-native-app/src/engine_keys.rs#L563) <code>fn Keys::of_a_person(&amp;self, combo: &amp;Combo) -&gt; bool</code> Вызовы и конструкции <code>filter, any, contains</code>
- [L567](../../../native/hots-native-app/src/engine_keys.rs#L567) <code>fn Keys::working(&amp;self, entry: &amp;Entry) -&gt; Vec&lt;Combo&gt;</code> The keys of a command that work now. · Вызовы и конструкции <code>filter, counts, copied</code>
- [L571](../../../native/hots-native-app/src/engine_keys.rs#L571) <code>fn Keys::of_the_slot(&amp;self, slot: &amp;str) -&gt; Option&lt;Combo&gt;</code> The first key that does what this slot&#x27;s button does. · Вызовы и конструкции <code>filter, Slot, find_map, working, first, copied</code>
- [L575](../../../native/hots-native-app/src/engine_keys.rs#L575) <code>fn Keys::bind(&amp;mut self, name: &amp;&#x27;static str, k: usize, combo: Option&lt;Combo&gt;)</code> The game&#x27;s own rule: a key belongs to one command of the kind; the other one loses it. · Вызовы и конструкции <code>cloned, unwrap_or_default, truncate, any, retain, label</code>
- [L603](../../../native/hots-native-app/src/engine_keys.rs#L603) <code>fn Keys::keep_own(&amp;mut self)</code> Вызовы и конструкции <code>words, create_dir_all, folder, write, own_file</code>
- [L609](../../../native/hots-native-app/src/engine_keys.rs#L609) <code>fn Keys::write(&amp;mut self, name: &amp;&#x27;static str, combos: Vec&lt;Combo&gt;)</code> Вызовы и конструкции <code>join, find, map_or, set, then_some, insert</code>
- [L616](../../../native/hots-native-app/src/engine_keys.rs#L616) <code>fn Keys::cast(&amp;self, ability: &amp;str) -&gt; Cast</code> The game keeps it by the ability, not by its button (0x6a1290: by the entry&#x27;s place in the catalog): &#96;attack&#96;, &#96;RaynorRaynorsRaidersRedirect&#96;. · Вызовы и конструкции <code>split, next, unwrap_or_default, find, eq_ignore_ascii_case, parse</code>
- [L622](../../../native/hots-native-app/src/engine_keys.rs#L622) <code>fn free_name(name: &amp;str) -&gt; String</code> Вызовы и конструкции <code>find, path_of, exists, unwrap_or_default</code>
- [L625](../../../native/hots-native-app/src/engine_keys.rs#L625) <code>fn keys() -&gt; MutexGuard&lt;&#x27;static, Keys&gt;</code> Вызовы и конструкции <code>get_or_init, load, lock, unwrap_or_else, into_inner</code>
- [L634](../../../native/hots-native-app/src/engine_keys.rs#L634) <code>pub fn in_person(is: bool)</code> Вызовы и конструкции <code>store</code>
- [L640](../../../native/hots-native-app/src/engine_keys.rs#L640) <code>fn mouse_file() -&gt; PathBuf</code> Вызовы и конструкции <code>folder, join</code>
- [L643](../../../native/hots-native-app/src/engine_keys.rs#L643) <code>pub fn mouse_speed() -&gt; u32</code> Вызовы и конструкции <code>load, read_to_string, mouse_file, trim, unwrap_or, store</code>
- [L652](../../../native/hots-native-app/src/engine_keys.rs#L652) <code>pub fn pressed(context: &amp;egui::Context) -&gt; Vec&lt;(&amp;&#x27;static str, Act)&gt;</code> The commands whose keys went down in this picture. Asked once a picture. · Вызовы и конструкции <code>keys, cumulative_pass_nr, is_some, retain, input, extend</code>
- [L695](../../../native/hots-native-app/src/engine_keys.rs#L695) <code>pub fn went_down(ui: &amp;egui::Ui, name: &amp;str) -&gt; bool</code> The key of this command went down in this picture, and it is the engine&#x27;s: for the commands that are nothing of the hero&#x27;s card. · Вызовы и конструкции <code>keys, ctx, wants_keyboard_input, is_some, find, working</code>
- [L713](../../../native/hots-native-app/src/engine_keys.rs#L713) <code>pub fn button_went_down(input: &amp;egui::InputState, name: &amp;str) -&gt; bool</code> Whether a button of the mouse that does this (BUTTONS, or a command that has one) was pressed in this picture, or is down. The modifiers do not matter: they say what else it does. · Вызовы и конструкции <code>buttons, into_iter, any, button_pressed</code>
- [L716](../../../native/hots-native-app/src/engine_keys.rs#L716) <code>pub fn button_is_down(input: &amp;egui::InputState, name: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>buttons, into_iter, any, button_down</code>
- [L719](../../../native/hots-native-app/src/engine_keys.rs#L719) <code>pub fn buttons(name: &amp;str) -&gt; Vec&lt;PointerButton&gt;</code> Вызовы и конструкции <code>keys, into_iter, flatten, filter_map, Mouse</code>
- [L723](../../../native/hots-native-app/src/engine_keys.rs#L723) <code>pub fn called(whose: Whose) -&gt; Vec&lt;String&gt;</code> Who was called by a key since &#96;pressed&#96;; each is told once. · Вызовы и конструкции <code>keys, let, take, into_iter, partition</code>
- [L730](../../../native/hots-native-app/src/engine_keys.rs#L730) <code>pub fn of_a_scenario(all: &amp;[(String, String)])</code> The keys of what goes on now; none: it is over. · Вызовы и конструкции <code>keys, retain, filter_map, parse</code>
- [L737](../../../native/hots-native-app/src/engine_keys.rs#L737) <code>pub fn press_of_a_scenario(combo: &amp;str)</code> As if the key had been pressed: for the trials. · Вызовы и конструкции <code>parse, keys, filter, extend, into_iter</code>
- [L744](../../../native/hots-native-app/src/engine_keys.rs#L744) <code>pub fn of_an_animation(name: &amp;str) -&gt; Option&lt;(String, String)&gt;</code> The key of an animation, as a file writes it and for the eye. · Вызовы и конструкции <code>keys, find, words, label</code>
- [L749](../../../native/hots-native-app/src/engine_keys.rs#L749) <code>pub fn on_the_key(combo: &amp;str) -&gt; Vec&lt;String&gt;</code> All that a key plays: for the trials. · Вызовы и конструкции <code>parse, keys, filter</code>
- [L755](../../../native/hots-native-app/src/engine_keys.rs#L755) <code>pub fn bind_animation(name: &amp;str, combo: Option&lt;&amp;str&gt;, beside: impl Fn(&amp;str) -&gt; bool) -&gt; Option&lt;String&gt;</code> An animation gets this key. A command that had it loses it, as among the commands themselves; &#96;beside&#96; tells of another animation whether it may keep the same one (it is for another hero). What was taken is said. · Вызовы и конструкции <code>keys, retain, filter, cloned, unwrap_or_default, contains</code>
- [L775](../../../native/hots-native-app/src/engine_keys.rs#L775) <code>pub fn animation_is(old: &amp;str, new: Option&lt;&amp;str&gt;)</code> An animation has another name, or is no more. · Вызовы и конструкции <code>keys, iter_mut, filter, for_each, retain, keep_own</code>
- [L783](../../../native/hots-native-app/src/engine_keys.rs#L783) <code>pub fn label_of_combo(combo: &amp;str) -&gt; String</code> Вызовы и конструкции <code>parse, map_or_else, label</code>
- [L787](../../../native/hots-native-app/src/engine_keys.rs#L787) <code>pub fn key_button(ui: &amp;mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, combo: Option&lt;&amp;str&gt;) -&gt; Option&lt;Option&lt;String&gt;&gt;</code> A button that shows a key and takes another one: a press on it waits for the key, the right button takes it away. Some: what is now to stand there. · Вызовы и конструкции <code>with, keys, map_or, label, add, size</code>
- [L808](../../../native/hots-native-app/src/engine_keys.rs#L808) <code>pub fn held(input: &amp;egui::InputState, name: &amp;str) -&gt; bool</code> The key of this command is down. · Вызовы и конструкции <code>let, keys, modifiers, is_none, is_some_and, any</code>
- [L817](../../../native/hots-native-app/src/engine_keys.rs#L817) <code>pub fn is_of(name: &amp;str, event: &amp;Event, held: egui::Modifiers) -&gt; bool</code> A press as egui is told of it, before it sees it. · Вызовы и конструкции <code>place_of, keys, is_some_and, any, Key, fits</code>
- [L839](../../../native/hots-native-app/src/engine_keys.rs#L839) <code>pub fn table_let_go(focused: bool) -&gt; bool</code> The table that was shown for as long as its key is held is to go; told once. · Вызовы и конструкции <code>compare_exchange, is_ok, over</code>
- [L844](../../../native/hots-native-app/src/engine_keys.rs#L844) <code>pub fn label(slot: &amp;str) -&gt; String</code> What stands on the button of a slot of the hero&#x27;s card. · Вызовы и конструкции <code>keys, of_the_slot, label, unwrap_or_default</code>
- [L855](../../../native/hots-native-app/src/engine_keys.rs#L855) <code>pub fn for_the_engine() -&gt; String</code> The set as the engine is to show it. The table of heroes stays on Tab for it: that is the key the client presses there for the user&#x27;s. · Вызовы и конструкции <code>keys, load, filter, Slot, working, is_empty</code>
- [L871](../../../native/hots-native-app/src/engine_keys.rs#L871) <code>pub fn label_of(name: &amp;str) -&gt; String</code> Вызовы и конструкции <code>keys, first, unwrap_or_default</code>
- [L875](../../../native/hots-native-app/src/engine_keys.rs#L875) <code>pub fn cast(ability: &amp;str) -&gt; Cast</code> How this ability is cast. · Вызовы и конструкции <code>keys, cast</code>
- [L879](../../../native/hots-native-app/src/engine_keys.rs#L879) <code>pub fn cast_of_all() -&gt; Cast</code> The switch of the menu over the picture. · Вызовы и конструкции <code>keys, cast</code>
- [L882](../../../native/hots-native-app/src/engine_keys.rs#L882) <code>pub fn cast_all(cast: Cast)</code> Вызовы и конструкции <code>keys, set, word, keep</code>
- [L890](../../../native/hots-native-app/src/engine_keys.rs#L890) <code>fn title_of_the_game(name: Option&lt;&amp;str&gt;) -&gt; String</code> ---- the page
- [L897](../../../native/hots-native-app/src/engine_keys.rs#L897) <code>pub fn last_account() -&gt; Option&lt;PathBuf&gt;</code> The folder of the game&#x27;s account whose settings were written last: who played last. · Вызовы и конструкции <code>var_os, join, read_dir, flatten, path, filter_map</code>
- [L903](../../../native/hots-native-app/src/engine_keys.rs#L903) <code>fn used_in_the_game() -&gt; Option&lt;(String, PathBuf)&gt;</code> The set the game uses: its name and file. · Вызовы и конструкции <code>last_account, from_utf8_lossy, read, join, into_owned, lines</code>
- [L914](../../../native/hots-native-app/src/engine_keys.rs#L914) <code>fn found() -&gt; Vec&lt;Found&gt;</code> The game&#x27;s own presets, of all its accounts. The folders&#x27; names are account numbers: they are not shown. · Вызовы и конструкции <code>var_os, join, read_dir, into_iter, flatten, path</code>
- [L936](../../../native/hots-native-app/src/engine_keys.rs#L936) <code>fn presets() -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>read_dir, folder, into_iter, flatten, path, filter</code>
- [L943](../../../native/hots-native-app/src/engine_keys.rs#L943) <code>fn import(keys: &amp;mut Keys, path: &amp;Path, name: &amp;str)</code> Вызовы и конструкции <code>read, filter, any, free_name, create_dir_all, folder</code>
- [L958](../../../native/hots-native-app/src/engine_keys.rs#L958) <code>fn listen(context: &amp;egui::Context, keys: &amp;mut Keys)</code> A press while a command waits for its key. · Вызовы и конструкции <code>hear, is_escape, bind</code>
- [L967](../../../native/hots-native-app/src/engine_keys.rs#L967) <code>fn hear(context: &amp;egui::Context, keys: &amp;mut Keys) -&gt; Option&lt;Combo&gt;</code> The key that is pressed now, for who waits for one. · Вызовы и конструкции <code>input_mut, modifiers, find_map, place_of, filter, any</code>
- [L995](../../../native/hots-native-app/src/engine_keys.rs#L995) <code>pub fn page(ui: &amp;mut egui::Ui, app: &amp;NativeApp)</code> The page of the settings, and the window over the picture. · Вызовы и конструкции <code>keys, ctx, cumulative_pass_nr, listen, pal, input</code>
- [L1198](../../../native/hots-native-app/src/engine_keys.rs#L1198) <code>fn a_preset_of_the_game_stays_as_it_is()</code> Вызовы и конструкции <code>parse, text</code>
- [L1205](../../../native/hots-native-app/src/engine_keys.rs#L1205) <code>fn combos_are_read_and_written()</code> Вызовы и конструкции <code>parse, words, as_deref, label, enumerate, all</code>
- [L1220](../../../native/hots-native-app/src/engine_keys.rs#L1220) <code>fn the_mouse_and_the_queue_are_as_the_set_says()</code> Вызовы и конструкции <code>nothing, understand, is_for_the_left_hand, all, parse</code>
- [L1229](../../../native/hots-native-app/src/engine_keys.rs#L1229) <code>fn an_ability_is_cast_as_its_own_line_says()</code> Вызовы и конструкции <code>nothing, parse, cast</code>
- [L1235](../../../native/hots-native-app/src/engine_keys.rs#L1235) <code>fn the_keys_of_a_person_come_before_the_others()</code> Вызовы и конструкции <code>nothing, understand, of_the_slot, words, unwrap_or_default, in_person</code>

## [native/hots-native-app/src/engine_lab/carry.rs](../../../native/hots-native-app/src/engine_lab/carry.rs)

A fight of a replay on the laboratory&#x27;s field. What stood there at that loop is asked of the engine as a placement (&#96;Command::Arena&#96;: heroes with level, talents,

Типы и модули <code>Kept, Carry, Thing</code>

- [L38](../../../native/hots-native-app/src/engine_lab/carry.rs#L38) <code>fn Carry::default() -&gt; Self</code>
- [L43](../../../native/hots-native-app/src/engine_lab/carry.rs#L43) <code>pub fn Carry::report(&amp;self) -&gt; serde_json::Value</code>
- [L47](../../../native/hots-native-app/src/engine_lab/carry.rs#L47) <code>fn folder() -&gt; PathBuf</code> Вызовы и конструкции <code>portable_state_root, join</code>
- [L52](../../../native/hots-native-app/src/engine_lab/carry.rs#L52) <code>pub fn opens(engine: &amp;mut Engine)</code> The recording stands at a fight that was chosen on the page &quot;Анализ&quot;: its beginning is taken from here.
- [L56](../../../native/hots-native-app/src/engine_lab/carry.rs#L56) <code>pub fn poll(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>is_ready, now, is_some, take</code>
- [L70](../../../native/hots-native-app/src/engine_lab/carry.rs#L70) <code>fn things(lines: &amp;[String]) -&gt; Vec&lt;Thing&gt;</code> Вызовы и конструкции <code>filter_map, read, take, into_iter, chain, last_mut</code>
- [L83](../../../native/hots-native-app/src/engine_lab/carry.rs#L83) <code>fn far(a: [f32; 2], b: [f32; 2]) -&gt; f32</code> Вызовы и конструкции <code>hypot</code>
- [L87](../../../native/hots-native-app/src/engine_lab/carry.rs#L87) <code>fn middle(things: &amp;[Thing], about: [f32; 2], around: f32) -&gt; [f32; 2]</code> The middle of the heroes about this place. · Вызовы и конструкции <code>filter, far, is_empty</code>
- [L101](../../../native/hots-native-app/src/engine_lab/carry.rs#L101) <code>pub fn goes_over(engine: &amp;mut Engine, only: Vec&lt;u8&gt;)</code> The match is halted, and this fight goes over to the arena, with these heroes only if there are any. · Вызовы и конструкции <code>send</code>
- [L107](../../../native/hots-native-app/src/engine_lab/carry.rs#L107) <code>pub fn paste(engine: &amp;mut Engine) -&gt; bool</code> What was kept last stands on the arena. · Вызовы и конструкции <code>set, is_some</code>
- [L111](../../../native/hots-native-app/src/engine_lab/carry.rs#L111) <code>fn take(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>take, copy, set</code>
- [L120](../../../native/hots-native-app/src/engine_lab/carry.rs#L120) <code>pub fn copy(engine: &amp;mut Engine, only: Vec&lt;u8&gt;, then: impl FnOnce(&amp;mut Engine) + &#x27;static)</code> The state of this moment is kept, a file of its own among the fights; then &#96;then&#96;. · Вызовы и конструкции <code>now, map_title, unwrap_or_else, time, cameras, with_file</code>
- [L149](../../../native/hots-native-app/src/engine_lab/carry.rs#L149) <code>fn keep(engine: &amp;mut Engine, kept: &amp;Kept)</code> Вызовы и конструкции <code>chars, contains, create_dir_all, folder, write, join</code>
- [L158](../../../native/hots-native-app/src/engine_lab/carry.rs#L158) <code>fn set(engine: &amp;mut Engine, kept: Kept)</code> To the field: at once, or as soon as it is open. · Вызовы и конструкции <code>placed, on_the_field, is_ours, put, start_field</code>
- [L173](../../../native/hots-native-app/src/engine_lab/carry.rs#L173) <code>fn placed(engine: &amp;Engine, kept: &amp;Kept) -&gt; Set</code> Вызовы и конструкции <code>min, things, into_iter, filter, far, is_empty</code>
- [L210](../../../native/hots-native-app/src/engine_lab/carry.rs#L210) <code>pub fn page(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> Вызовы и конструкции <code>pal, horizontal, label, from_id_salt, width, selected_text</code>
- [L271](../../../native/hots-native-app/src/engine_lab/carry.rs#L271) <code>fn open(engine: &amp;mut Engine, path: &amp;std::path::Path)</code> Вызовы и конструкции <code>read, map_err, to_string, set</code>
- [L280](../../../native/hots-native-app/src/engine_lab/carry.rs#L280) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> take &#124; at X Y &#124; open NAME &#124; around N &#124; troops on&#124;off &#124; turns on&#124;off · Вызовы и конструкции <code>send, parse, map_err, open, folder, join</code>

## [native/hots-native-app/src/engine_lab/effects.rs](../../../native/hots-native-app/src/engine_lab/effects.rs)

Any behavior and any effect of the game&#x27;s data on anybody on the field (&#96;Command::Buff&#96; and &#96;Strike&#96; of play/live.rs, conditions.rs). The lists are the

Типы и модули <code>One, Lists, Upon, Effects</code>

- [L58](../../../native/hots-native-app/src/engine_lab/effects.rs#L58) <code>pub fn Effects::forget(&amp;mut self)</code>
- [L61](../../../native/hots-native-app/src/engine_lab/effects.rs#L61) <code>pub fn Effects::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>filter, is_empty, count</code>
- [L71](../../../native/hots-native-app/src/engine_lab/effects.rs#L71) <code>fn button_of&lt;&#x27;a&gt;(all: &amp;&#x27;a [(String, String, String)], name: &amp;str) -&gt; Option&lt;&amp;&#x27;a (String, String, String)&gt;</code> The longest button this name begins with; &#96;all&#96; in the order of the letters. · Вызовы и конструкции <code>partition_point, as_str, starts_with, bytes, zip, take_while</code>
- [L88](../../../native/hots-native-app/src/engine_lab/effects.rs#L88) <code>fn read(shared: &amp;hots_play::play::surface::Shared) -&gt; Option&lt;Lists&gt;</code> Вызовы и конструкции <code>List, answers, pop, into_iter, Text, list</code>
- [L125](../../../native/hots-native-app/src/engine_lab/effects.rs#L125) <code>pub fn poll(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>is_none, is_ready, in_the_background, try_recv, there, contains</code>
- [L170](../../../native/hots-native-app/src/engine_lab/effects.rs#L170) <code>fn give(engine: &amp;mut Engine, name: &amp;str, strikes: bool)</code> Вызовы и конструкции <code>hero_of_player, let, max, send</code>
- [L176](../../../native/hots-native-app/src/engine_lab/effects.rs#L176) <code>pub fn page(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>pal, there, is_empty, label, color, hero_index</code>
- [L294](../../../native/hots-native-app/src/engine_lab/effects.rs#L294) <code>fn faces(ui: &amp;mut egui::Ui, app: &amp;NativeApp, label: &amp;str, all: &amp;[(u8, usize)], chosen: &amp;mut u8, nobody: Option&lt;&amp;str&gt;)</code> A row of heroes to choose from; &#96;nobody&#96;: what stands for number 0. · Вызовы и конструкции <code>pal, horizontal, spacing_mut, add_sized, size, color</code>
- [L326](../../../native/hots-native-app/src/engine_lab/effects.rs#L326) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> on PLAYER &#124; by PLAYER &#124; count N &#124; lasts SECONDS &#124; search WORDS &#124; give NAME &#124; strike NAME &#124; kind N&#124;- · Вызовы и конструкции <code>parse, map_err, number, filter, join, give</code>

## [native/hots-native-app/src/engine_lab/mod.rs](../../../native/hots-native-app/src/engine_lab/mod.rs)

The laboratory of fights: two sides are set against each other on a ground made for it (hots-formats/arena_fight.rs), any effect of the game is put

Типы и модули <code>carry, effects, patches, series, Page, Place, Talents, Fight, Lab, Set</code>

- [L105](../../../native/hots-native-app/src/engine_lab/mod.rs#L105) <code>fn Lab::default() -&gt; Self</code>
- [L113](../../../native/hots-native-app/src/engine_lab/mod.rs#L113) <code>pub fn Lab::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>is_some, report</code>
- [L120](../../../native/hots-native-app/src/engine_lab/mod.rs#L120) <code>pub fn Lab::begins_anew(&amp;mut self)</code> Another match is open: what stood on the field is gone, what is to come stays. · Вызовы и конструкции <code>forget, stop</code>
- [L128](../../../native/hots-native-app/src/engine_lab/mod.rs#L128) <code>fn on_the_field(engine: &amp;Engine) -&gt; bool</code>
- [L131](../../../native/hots-native-app/src/engine_lab/mod.rs#L131) <code>fn is_ours(engine: &amp;Engine) -&gt; bool</code> Вызовы и конструкции <code>field_of, as_deref</code>
- [L136](../../../native/hots-native-app/src/engine_lab/mod.rs#L136) <code>fn stands(ground: &amp;Ground, gap: f32, side: usize, k: usize, many: usize, is_front: bool) -&gt; [f32; 2]</code> Where the &#96;k&#96;th of the hero&#x27;s side stands: the fighters in front, the others behind them, side by side across the way.
- [L143](../../../native/hots-native-app/src/engine_lab/mod.rs#L143) <code>fn on_open_ground(engine: &amp;Engine, at: [f32; 2]) -&gt; [f32; 2]</code> The nearest place a hero can stand at, on the laboratory&#x27;s own field. · Вызовы и конструкции <code>is_ours, nearest_open</code>
- [L147](../../../native/hots-native-app/src/engine_lab/mod.rs#L147) <code>fn ground(engine: &amp;Engine) -&gt; Ground</code> The middle of the fight: one of the field&#x27;s grounds, or on any other map what is looked at. · Вызовы и конструкции <code>min, is_ours, cameras</code>
- [L157](../../../native/hots-native-app/src/engine_lab/mod.rs#L157) <code>fn learn(engine: &amp;mut Engine)</code> The talents of all chosen heroes are read one after another. · Вызовы и конструкции <code>try_recv, insert, filter_map, in_the_data, find, contains_key</code>
- [L187](../../../native/hots-native-app/src/engine_lab/mod.rs#L187) <code>fn chosen(talents: &amp;Talents, build: usize, level: u8) -&gt; Vec&lt;String&gt;</code> &quot;TIER:BUTTON&quot; of the talents the hero has with this build on this level. · Вызовы и конструкции <code>checked_sub, filter_map, find, sort_by_key, dedup_by_key, into_iter</code>
- [L196](../../../native/hots-native-app/src/engine_lab/mod.rs#L196) <code>fn chosen_sides(engine: &amp;Engine) -&gt; Option&lt;Set&gt;</code> The two sides as they are chosen. None: a hero&#x27;s talents are not read yet. · Вызовы и конструкции <code>ground, let, filter_map, in_the_data, enumerate, chosen</code>
- [L220](../../../native/hots-native-app/src/engine_lab/mod.rs#L220) <code>fn put(engine: &amp;mut Engine, set: Set)</code> All that is on the field makes way for this. The game goes on until all of them stand, then it waits. · Вызовы и конструкции <code>stop, send, ground, filter_map, hero_of_player, seen</code>
- [L236](../../../native/hots-native-app/src/engine_lab/mod.rs#L236) <code>fn there(engine: &amp;Engine) -&gt; Vec&lt;u8&gt;</code> Whoever is there, by player. · Вызовы и конструкции <code>filter, hero_of_player, is_some</code>
- [L240](../../../native/hots-native-app/src/engine_lab/mod.rs#L240) <code>fn leaders(engine: &amp;mut Engine, me: u8) -&gt; Vec&lt;Command&gt;</code> Who leads whom from now on: &#96;me&#96; the user, all others the game&#x27;s AI. · Вызовы и конструкции <code>there, into_iter</code>
- [L250](../../../native/hots-native-app/src/engine_lab/mod.rs#L250) <code>fn to_the_first(engine: &amp;mut Engine) -&gt; Option&lt;u32&gt;</code> To the first loop of the fight that stands there. What was given to anybody while it stood at that loop belongs to the fight: then the fight begins one loop later, for what was done before a loop is still there when the match goes back to it, and what was done at it is not. · Вызовы и конструкции <code>now, go_to, back_to</code>
- [L261](../../../native/hots-native-app/src/engine_lab/mod.rs#L261) <code>fn let_them(engine: &amp;mut Engine, seed: u32, me: u8)</code> The fight begins with these random numbers; the match is at its first loop, or on its way there. · Вызовы и конструкции <code>in_turn, Seed, leaders</code>
- [L268](../../../native/hots-native-app/src/engine_lab/mod.rs#L268) <code>fn begin(engine: &amp;mut Engine)</code> One round to be looked at or played. · Вызовы и конструкции <code>to_the_first, is_none, there, contains, let_them, lead</code>
- [L285](../../../native/hots-native-app/src/engine_lab/mod.rs#L285) <code>pub fn poll(engine: &amp;mut Engine)</code> Every picture (engine_ui.rs). · Вызовы и конструкции <code>poll, on_the_field, is_some, is_ours, is_ready, is_preparing</code>
- [L325](../../../native/hots-native-app/src/engine_lab/mod.rs#L325) <code>pub fn button(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> Вызовы и конструкции <code>is_in, icon_button, clicked</code>
- [L337](../../../native/hots-native-app/src/engine_lab/mod.rs#L337) <code>pub fn window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>filter, is_in, let, on_the_field, window, open</code>
- [L374](../../../native/hots-native-app/src/engine_lab/mod.rs#L374) <code>fn sides(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp)</code> The two sides, place by place. · Вызовы и конструкции <code>pal, columns, iter_mut, enumerate, horizontal, label</code>
- [L425](../../../native/hots-native-app/src/engine_lab/mod.rs#L425) <code>fn place(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, k: usize, color: Color32)</code> Вызовы и конструкции <code>pal, horizontal, spacing_mut, let, allocate_exact_size, splat</code>
- [L461](../../../native/hots-native-app/src/engine_lab/mod.rs#L461) <code>fn portrait(ui: &amp;egui::Ui, app: &amp;NativeApp, hero: usize, rect: egui::Rect, color: Color32)</code> Вызовы и конструкции <code>painter, rect_filled, from_black_alpha, filter, size_vec2, from_min_size</code>
- [L471](../../../native/hots-native-app/src/engine_lab/mod.rs#L471) <code>fn heroes(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp) -&gt; Option&lt;usize&gt;</code> All heroes, with a search; Some(0): nobody. · Вызовы и конструкции <code>set_min_width, as_mut, add, singleline, hint_text, desired_width</code>
- [L497](../../../native/hots-native-app/src/engine_lab/mod.rs#L497) <code>fn strip(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> The run of the fight, on every page. · Вызовы и конструкции <code>pal, separator, is_ours, horizontal, label, size</code>
- [L567](../../../native/hots-native-app/src/engine_lab/mod.rs#L567) <code>pub fn automation(engine: &amp;mut Engine, line: &amp;str) -&gt; Result&lt;(), String&gt;</code> &#96;engine lab ...&#96; of TANK_FIELD_AUTOMATION. open &#124; page sides&#124;effects&#124;carry&#124;series&#124;patches &#124; hero PLAYER UNIT&#124;- [BUILD] &#124; level SIDE N &#124; ground K &#124; gap N &#124; me PLAYER &#124; put &#124; begin &#124; back &#124; field upon ... (effects.rs) &#124; carry ... (carry.rs) &#124; series ... (series.rs) &#124; patches ... (patches.rs) · Вызовы и конструкции <code>parse, map_err, split_whitespace, index_by_unit_type, first, map_or</code>

## [native/hots-native-app/src/engine_lab/patches.rs](../../../native/hots-native-app/src/engine_lab/patches.rs)

Two versions of the game side by side: what numbers of the balance differ, and what comes of it in the same trials (replay-analytics, patches.rs).

Типы и модули <code>Whom, Patches</code>

- [L28](../../../native/hots-native-app/src/engine_lab/patches.rs#L28) <code>fn Patches::default() -&gt; Self</code>
- [L33](../../../native/hots-native-app/src/engine_lab/patches.rs#L33) <code>pub fn Patches::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>done, waits, elapsed, as_secs</code>
- [L39](../../../native/hots-native-app/src/engine_lab/patches.rs#L39) <code>pub fn poll(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>err, unwrap_or_default, is_none_or, from_slice, read, patches_of</code>
- [L52](../../../native/hots-native-app/src/engine_lab/patches.rs#L52) <code>fn versions() -&gt; Vec&lt;u32&gt;</code> Вызовы и конструкции <code>builds, into_iter, filter, has_sandbox</code>
- [L55](../../../native/hots-native-app/src/engine_lab/patches.rs#L55) <code>fn start(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>in_the_data, max, context, clear, start, request_repaint</code>
- [L76](../../../native/hots-native-app/src/engine_lab/patches.rs#L76) <code>pub fn page(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>pal, versions, label, color, horizontal, from_id_salt</code>
- [L234](../../../native/hots-native-app/src/engine_lab/patches.rs#L234) <code>fn or_none(text: &amp;str) -&gt; &amp;str</code> Вызовы и конструкции <code>is_empty</code>
- [L237](../../../native/hots-native-app/src/engine_lab/patches.rs#L237) <code>fn trial(name: &amp;str) -&gt; String</code> Вызовы и конструкции <code>let, split_once, unwrap_or, is_empty</code>
- [L244](../../../native/hots-native-app/src/engine_lab/patches.rs#L244) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> of OLD NEW &#124; hero UNIT &#124; numbers &#124; changed &#124; duels N &#124; start &#124; stop &#124; show HERO · Вызовы и конструкции <code>number, parse, map_err, index_by_unit_type, start</code>

## [native/hots-native-app/src/engine_lab/series.rs](../../../native/hots-native-app/src/engine_lab/series.rs)

The fight on the field gone through again and again: always from the same loop, all heroes led by the game&#x27;s AI, each time with other random numbers.

Типы и модули <code>Round, Series, Run, Phase, All</code>

- [L17](../../../native/hots-native-app/src/engine_lab/series.rs#L17) <code>fn Round::winner(&amp;self) -&gt; Option&lt;usize&gt;</code> Who has lost fewer; with the same losses nobody. · Вызовы и конструкции <code>round</code>
- [L56](../../../native/hots-native-app/src/engine_lab/series.rs#L56) <code>pub fn All::runs(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_some</code>
- [L59](../../../native/hots-native-app/src/engine_lab/series.rs#L59) <code>pub fn All::stop(&amp;mut self)</code>
- [L62](../../../native/hots-native-app/src/engine_lab/series.rs#L62) <code>pub fn All::report(&amp;self) -&gt; serde_json::Value</code>
- [L70](../../../native/hots-native-app/src/engine_lab/series.rs#L70) <code>fn start(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>there, copied, filter, any, now, to_the_first</code>
- [L86](../../../native/hots-native-app/src/engine_lab/series.rs#L86) <code>fn scores(engine: &amp;Engine, sides: &amp;[Vec&lt;u8&gt;; 2]) -&gt; u64</code> Вызовы и конструкции <code>ask, Scores, flatten, flat_map</code>
- [L89](../../../native/hots-native-app/src/engine_lab/series.rs#L89) <code>fn told(engine: &amp;Engine, ask: u64) -&gt; Option&lt;Vec&lt;f32&gt;&gt;</code> Вызовы и конструкции <code>told, List, parse, unwrap_or</code>
- [L96](../../../native/hots-native-app/src/engine_lab/series.rs#L96) <code>pub fn poll(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>take, context, request_repaint, now, is_busy, is_some</code>
- [L161](../../../native/hots-native-app/src/engine_lab/series.rs#L161) <code>fn bounds(won: f32, many: usize) -&gt; [f32; 2]</code> Between which shares the true one lies, for 95 of 100 such series. · Вызовы и конструкции <code>let, sqrt, max, min</code>
- [L172](../../../native/hots-native-app/src/engine_lab/series.rs#L172) <code>fn verdict(series: &amp;Series) -&gt; String</code> What the rounds say of the blue side, in a word. · Вызовы и конструкции <code>filter, winner, count, let, won, bounds</code>
- [L181](../../../native/hots-native-app/src/engine_lab/series.rs#L181) <code>pub fn page(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> Вызовы и конструкции <code>pal, label, size, color, horizontal, add</code>
- [L273](../../../native/hots-native-app/src/engine_lab/series.rs#L273) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> start MANY SECONDS &#124; stop · Вызовы и конструкции <code>parse, map_err, start, stop</code>

## [native/hots-native-app/src/engine_lessons/arena.json.gz](../../../native/hots-native-app/src/engine_lessons/arena.json.gz)

Сжатый сценарий арены


## [native/hots-native-app/src/engine_lessons/builder.rs](../../../native/hots-native-app/src/engine_lessons/builder.rs)

Where a scenario is made: the match stands still, heroes and units are placed in it with the sandbox&#x27;s own means, and this panel says what is

Типы и модули <code>Then, Builder, Do, Role</code>

- [L55](../../../native/hots-native-app/src/engine_lessons/builder.rs#L55) <code>pub fn Builder::is_filming(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_some</code>
- [L58](../../../native/hots-native-app/src/engine_lessons/builder.rs#L58) <code>pub fn Builder::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>report, lacks_to_play, is_some</code>
- [L62](../../../native/hots-native-app/src/engine_lessons/builder.rs#L62) <code>fn Builder::in_the_part&lt;R&gt;(&amp;mut self, inside: impl FnOnce(&amp;mut Self) -&gt; R) -&gt; R</code> The goals and events of the open mission stand in the draft&#x27;s own place while &#96;inside&#96; works at them. · Вызовы и конструкции <code>filter, swap, inside</code>
- [L75](../../../native/hots-native-app/src/engine_lessons/builder.rs#L75) <code>fn Builder::say(&amp;mut self, what: impl Into&lt;String&gt;, good: bool)</code> Вызовы и конструкции <code>now</code>
- [L83](../../../native/hots-native-app/src/engine_lessons/builder.rs#L83) <code>pub fn filmed(engine: &amp;mut Engine) -&gt; Option&lt;hots_play::play::surface::camera::View&gt;</code> The scene the builder shows (engine_camera.rs). · Вызовы и конструкции <code>let, seen_at, elapsed, as_secs_f64, view_of, end_the_film</code>
- [L93](../../../native/hots-native-app/src/engine_lessons/builder.rs#L93) <code>fn end_the_film(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>end_the_scene</code>
- [L99](../../../native/hots-native-app/src/engine_lessons/builder.rs#L99) <code>fn shot_of_now(engine: &amp;Engine) -&gt; Shot</code> The camera as it stands now, as a shot. · Вызовы и конструкции <code>cameras, view, to_degrees, angle</code>
- [L105](../../../native/hots-native-app/src/engine_lessons/builder.rs#L105) <code>pub fn take(engine: &amp;mut Engine, draft: Scenario, file: Option&lt;PathBuf&gt;)</code> The builder goes on with this one, whose units stand there. · Вызовы и конструкции <code>let, filter, draw, take, is_some, or_else</code>
- [L113](../../../native/hots-native-app/src/engine_lessons/builder.rs#L113) <code>pub fn open(engine: &amp;mut Engine)</code> A new scenario of what stands on the open map, or of a moment of the open recording. · Вызовы и конструкции <code>is_on, is_in, refuse, of_the_moment, folder_of, of_a_map</code>
- [L140](../../../native/hots-native-app/src/engine_lessons/builder.rs#L140) <code>pub fn of_a_map(folder: &amp;std::path::Path) -&gt; Result&lt;Scenario, String&gt;</code> A scenario on one of the user&#x27;s own maps: its files go with it. · Вызовы и конструкции <code>open, map_err, to_string, land_of, placement_of, heroes</code>
- [L147](../../../native/hots-native-app/src/engine_lessons/builder.rs#L147) <code>fn of_the_moment(engine: &amp;mut Engine)</code> All of the recording&#x27;s moment stands on the same map again, and can be changed there. · Вызовы и конструкции <code>map_title, unwrap_or_default, ground_called, refuse, heroes, into_iter</code>
- [L168](../../../native/hots-native-app/src/engine_lessons/builder.rs#L168) <code>fn placed(text: &amp;str) -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>lines, filter, is_empty, starts_with</code>
- [L171](../../../native/hots-native-app/src/engine_lessons/builder.rs#L171) <code>fn refuse(engine: &amp;mut Engine, why: impl Into&lt;String&gt;)</code> Вызовы и конструкции <code>say, now</code>
- [L177](../../../native/hots-native-app/src/engine_lessons/builder.rs#L177) <code>pub fn keep(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>finish</code>
- [L180](../../../native/hots-native-app/src/engine_lessons/builder.rs#L180) <code>pub fn try_it(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>finish</code>
- [L183](../../../native/hots-native-app/src/engine_lessons/builder.rs#L183) <code>fn finish(engine: &amp;mut Engine, then: Then)</code> Вызовы и конструкции <code>lacks, lacks_to_play, say, field_of, as_deref, as_str</code>
- [L223](../../../native/hots-native-app/src/engine_lessons/builder.rs#L223) <code>pub fn on_its_way(engine: &amp;mut Engine, command: &amp;Command)</code> What was asked for while the match stands still comes only as it goes on: so many loops (&#96;arrive&#96; of play/live.rs: 7 and one for every talent). · Вызовы и конструкции <code>is_on, Remove, max</code>
- [L235](../../../native/hots-native-app/src/engine_lessons/builder.rs#L235) <code>pub fn go_on(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>is_busy, now, take, go_to, caught, in_the_part</code>
- [L267](../../../native/hots-native-app/src/engine_lessons/builder.rs#L267) <code>fn places_of(draft: &amp;Scenario, part: Option&lt;usize&gt;) -&gt; Ground</code> Of the scenario itself, where its missions begin, and all of the mission that is open. · Вызовы и конструкции <code>goals, steps, enumerate, when, mission_title, plan</code>
- [L282](../../../native/hots-native-app/src/engine_lessons/builder.rs#L282) <code>pub fn in_the_picture(ui: &amp;egui::Ui, engine: &amp;mut Engine, whole: Rect)</code> The words at the zones, and what is waited for. · Вызовы и конструкции <code>is_on, shown, end_the_film, pal, let, cameras</code>
- [L313](../../../native/hots-native-app/src/engine_lessons/builder.rs#L313) <code>fn heroes(context: &amp;egui::Context, app: &amp;mut NativeApp) -&gt; Vec&lt;Hero&gt;</code> ---- the panel · Вызовы и конструкции <code>heroes, sort_by_key, dedup_by_key, hero, unwrap_or_else, into_iter</code>
- [L324](../../../native/hots-native-app/src/engine_lessons/builder.rs#L324) <code>pub fn window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>replace, is_on, is_none, is_filming, is_some_and, heroes</code>
- [L463](../../../native/hots-native-app/src/engine_lessons/builder.rs#L463) <code>fn card&lt;R&gt;(ui: &amp;mut egui::Ui, inside: impl FnOnce(&amp;mut egui::Ui) -&gt; R) -&gt; R</code> Вызовы и конструкции <code>pal, layer_frame, inner_margin, symmetric, show, set_width</code>
- [L476](../../../native/hots-native-app/src/engine_lessons/builder.rs#L476) <code>fn field(ui: &amp;mut egui::Ui, engine: &amp;Engine, builder: &amp;mut Builder, all: &amp;[Hero], alone: bool, does: &amp;mut Vec&lt;Do&gt;)</code> Вызовы и конструкции <code>pal, horizontal_wrapped, spacing_mut, splat, button, is_empty</code>
- [L564](../../../native/hots-native-app/src/engine_lessons/builder.rs#L564) <code>fn look_for_clips(builder: &amp;mut Builder)</code> Вызовы и конструкции <code>is_none_or, elapsed, from_secs, now, names</code>
- [L570](../../../native/hots-native-app/src/engine_lessons/builder.rs#L570) <code>fn about_the_plan(ui: &amp;mut egui::Ui, draft: &amp;mut Scenario, all: &amp;[Hero])</code> What belongs to a plan and is in none of its nodes. · Вызовы и конструкции <code>card, switch_row, horizontal, add_space, add, range</code>
- [L626](../../../native/hots-native-app/src/engine_lessons/builder.rs#L626) <code>fn goals(ui: &amp;mut egui::Ui, engine: &amp;Engine, builder: &amp;mut Builder, all: &amp;[Hero])</code> Вызовы и конструкции <code>card, horizontal, spacing_mut, goal_title, label, semibold</code>
- [L706](../../../native/hots-native-app/src/engine_lessons/builder.rs#L706) <code>fn steps(ui: &amp;mut egui::Ui, engine: &amp;Engine, builder: &amp;mut Builder, all: &amp;[Hero])</code> Вызовы и конструкции <code>look_for_clips, find, or_else, map_or, let, is_empty</code>
- [L757](../../../native/hots-native-app/src/engine_lessons/builder.rs#L757) <code>fn all_missions(ui: &amp;mut egui::Ui, engine: &amp;Engine, builder: &amp;mut Builder, all: &amp;[Hero])</code> The missions one after another; the open one with all that is in it. · Вызовы и конструкции <code>pal, is_empty, small, let, push_id, card</code>
- [L850](../../../native/hots-native-app/src/engine_lessons/builder.rs#L850) <code>pub fn told(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> &#96;engine lesson tasks mission add SORT &#124; open K &#124; scene &#124; show &#124; zone X Y R&#96;: the last one answers what is asked for on the ground. · Вызовы и конструкции <code>heroes, seen, filter_map, find, map_err, ok_or</code>
- [L907](../../../native/hots-native-app/src/engine_lessons/builder.rs#L907) <code>fn positions(engine: &amp;Engine, all: &amp;[Hero]) -&gt; Vec&lt;(u8, [f32; 2])&gt;</code> Where the heroes stand now. · Вызовы и конструкции <code>seen, filter_map, find</code>
- [L911](../../../native/hots-native-app/src/engine_lessons/builder.rs#L911) <code>fn start_title(when: &amp;When) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>when_title</code>
- [L917](../../../native/hots-native-app/src/engine_lessons/builder.rs#L917) <code>fn mission(ui: &amp;mut egui::Ui, engine: &amp;Engine, builder: &amp;mut Builder, all: &amp;[Hero], k: usize)</code> Вызовы и конструкции <code>pal, add_space, label, semibold, color, add</code>
- [L960](../../../native/hots-native-app/src/engine_lessons/builder.rs#L960) <code>fn scene(ui: &amp;mut egui::Ui, engine: &amp;Engine, builder: &amp;mut Builder, all: &amp;[Hero], k: usize)</code> What the camera shows before the mission. · Вызовы и конструкции <code>pal, positions, scene_of, find, switch_row, small</code>
- [L1038](../../../native/hots-native-app/src/engine_lessons/builder.rs#L1038) <code>pub fn is_changed(engine: &amp;Engine) -&gt; bool</code> What a file in the draft would lose if it were left now. · Вызовы и конструкции <code>differs</code>
- [L1042](../../../native/hots-native-app/src/engine_lessons/builder.rs#L1042) <code>fn differs(builder: &amp;Builder) -&gt; bool</code> Вызовы и конструкции <code>map_or, is_empty, strip</code>

## [native/hots-native-app/src/engine_lessons/choice.rs](../../../native/hots-native-app/src/engine_lessons/choice.rs)

A decision of the match to be made again. The match stops at a moment that decided something for a hero, the choices there are come from how

Типы и модули <code>Why, Moment, Sign, Choice, Outcome, Stand, Own, Told, Phase, Choices, One, Kept, tests</code>

- [L83](../../../native/hots-native-app/src/engine_lessons/choice.rs#L83) <code>fn Choice::key(&amp;self) -&gt; String</code>
- [L178](../../../native/hots-native-app/src/engine_lessons/choice.rs#L178) <code>pub fn Engine::is_choosing(&amp;self) -&gt; bool</code> A decision is open: the digits are its answers. · Вызовы и конструкции <code>is_on</code>
- [L183](../../../native/hots-native-app/src/engine_lessons/choice.rs#L183) <code>pub fn Choices::is_on(&amp;self) -&gt; bool</code>
- [L187](../../../native/hots-native-app/src/engine_lessons/choice.rs#L187) <code>pub fn Choices::holds_the_picture(&amp;self) -&gt; bool</code> What the engine draws now would tell the answer.
- [L191](../../../native/hots-native-app/src/engine_lessons/choice.rs#L191) <code>pub fn Choices::is_on_its_way(&amp;self) -&gt; bool</code> The match is not there yet, or it is not known yet how it stands. · Вызовы и конструкции <code>Goes, Asks</code>
- [L195](../../../native/hots-native-app/src/engine_lessons/choice.rs#L195) <code>pub fn Choices::best(&amp;self) -&gt; f32</code> The best worth there is. · Вызовы и конструкции <code>enumerate, filter, contains, fold</code>
- [L198](../../../native/hots-native-app/src/engine_lessons/choice.rs#L198) <code>pub fn Choices::is_good(&amp;self, k: usize) -&gt; bool</code> Вызовы и конструкции <code>is_some_and, best</code>
- [L202](../../../native/hots-native-app/src/engine_lessons/choice.rs#L202) <code>pub fn Choices::is_all_the_same(&amp;self) -&gt; bool</code> Whatever one does here comes to the same. · Вызовы и конструкции <code>ranked, all, is_good</code>
- [L205](../../../native/hots-native-app/src/engine_lessons/choice.rs#L205) <code>pub fn Choices::is_refused(&amp;self, k: usize) -&gt; bool</code> Вызовы и конструкции <code>contains</code>
- [L209](../../../native/hots-native-app/src/engine_lessons/choice.rs#L209) <code>pub fn Choices::ranked(&amp;self) -&gt; Vec&lt;usize&gt;</code> The best first. · Вызовы и конструкции <code>filter, is_refused, sort_by, total_cmp</code>
- [L215](../../../native/hots-native-app/src/engine_lessons/choice.rs#L215) <code>pub fn Choices::moments(&amp;mut self, holo: &amp;Arc&lt;crate::ar::fight::Known&gt;, players: u16) -&gt; Vec&lt;Moment&gt;</code> Those of the match, of these players alone (a bit each; 0: of all). · Вызовы и конструкции <code>as_ptr, is_none_or, moments, flat_map, filter, copied</code>
- [L222](../../../native/hots-native-app/src/engine_lessons/choice.rs#L222) <code>pub fn Choices::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>Goes, Asks</code>
- [L232](../../../native/hots-native-app/src/engine_lessons/choice.rs#L232) <code>fn far(a: [f32; 2], b: [f32; 2]) -&gt; f32</code> Вызовы и конструкции <code>hypot</code>
- [L235](../../../native/hots-native-app/src/engine_lessons/choice.rs#L235) <code>fn middle(all: &amp;[[f32; 2]]) -&gt; Option&lt;[f32; 2]&gt;</code> Вызовы и конструкции <code>then</code>
- [L239](../../../native/hots-native-app/src/engine_lessons/choice.rs#L239) <code>fn is_blue(player: u8) -&gt; bool</code>
- [L244](../../../native/hots-native-app/src/engine_lessons/choice.rs#L244) <code>pub fn moments(holo: &amp;Holo) -&gt; Vec&lt;Moment&gt;</code> The moments of a match that were a decision for one of the ten. · Вызовы и конструкции <code>max, saturating_sub, copied, unwrap_or, sample, filter</code>
- [L290](../../../native/hots-native-app/src/engine_lessons/choice.rs#L290) <code>pub fn begin(engine: &amp;mut Engine, moment: Moment) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>is_in, is_some, holds_the_picture, leave, only, Goes</code>
- [L311](../../../native/hots-native-app/src/engine_lessons/choice.rs#L311) <code>pub fn leave(engine: &amp;mut Engine)</code> The match goes back to the recording and stands at the moment. · Вызовы и конструкции <code>take, stop, back</code>
- [L320](../../../native/hots-native-app/src/engine_lessons/choice.rs#L320) <code>pub fn others(engine: &amp;mut Engine, by_ai: bool) -&gt; Result&lt;(), String&gt;</code> Who leads the other nine. An open decision begins anew with them. · Вызовы и конструкции <code>replace, filter, is_on, begin</code>
- [L328](../../../native/hots-native-app/src/engine_lessons/choice.rs#L328) <code>pub fn play_it(engine: &amp;mut Engine)</code> One plays it oneself from the same moment on. · Вызовы и конструкции <code>leave, enter, now</code>
- [L338](../../../native/hots-native-app/src/engine_lessons/choice.rs#L338) <code>pub fn choose(engine: &amp;mut Engine, k: usize)</code> Вызовы и конструкции <code>is_refused, is_none, count_answer, show</code>
- [L356](../../../native/hots-native-app/src/engine_lessons/choice.rs#L356) <code>fn count_answer(choice: &amp;mut Choices)</code> The first answer to a moment counts, if there was something to decide. · Вызовы и конструкции <code>let, contains, is_all_the_same, is_good</code>
- [L365](../../../native/hots-native-app/src/engine_lessons/choice.rs#L365) <code>fn show(engine: &amp;mut Engine, k: usize)</code> The same as the engine has counted the first time, to be seen. · Вызовы и конструкции <code>let, cloned, back_to, begins, then_some, in_turn</code>
- [L380](../../../native/hots-native-app/src/engine_lessons/choice.rs#L380) <code>pub fn event(engine: &amp;mut Engine, event: &amp;Event)</code> Вызовы и конструкции <code>holds_the_picture, let, max, contains, is_none, is_some_and</code>
- [L396](../../../native/hots-native-app/src/engine_lessons/choice.rs#L396) <code>pub fn go_on(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>take, Goes, show_moment, ask, Asks, now</code>
- [L463](../../../native/hots-native-app/src/engine_lessons/choice.rs#L463) <code>fn ask(engine: &amp;Engine, moment: Moment) -&gt; Option&lt;Receiver&lt;Told&gt;&gt;</code> The buttons of those near, by the game&#x27;s own word. · Вызовы и конструкции <code>seen, hero_of_player, find, filter_map, in_the_background, starts_with</code>
- [L508](../../../native/hots-native-app/src/engine_lessons/choice.rs#L508) <code>fn look(engine: &amp;mut Engine, moment: Moment, told: &amp;Told)</code> How it stands, and what one can do. · Вызовы и конструкции <code>seen, filter_map, hero_of_player, find, max, person</code>
- [L637](../../../native/hots-native-app/src/engine_lessons/choice.rs#L637) <code>fn begins(choice: &amp;Choice, me: u8, seed: Option&lt;u32&gt;) -&gt; Vec&lt;Command&gt;</code> What is told at the beginning of a choice. &#96;seed&#96;: the others are led by the game&#x27;s AI, with these random numbers; whoever leads the hero is said after that, because what was done begins with the whole recording. · Вызовы и конструкции <code>filter, is_some, flat_map, cloned, chain</code>
- [L642](../../../native/hots-native-app/src/engine_lessons/choice.rs#L642) <code>fn count(engine: &amp;mut Engine, moment: Moment) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>into_iter, flat_map, enumerate, to_string, begins, start</code>
- [L653](../../../native/hots-native-app/src/engine_lessons/choice.rs#L653) <code>pub fn done(engine: &amp;mut Engine, done: &amp;[Done])</code> All of them are through. · Вызовы и конструкции <code>skip, step_by, max, filter_map, filter, count</code>
- [L689](../../../native/hots-native-app/src/engine_lessons/choice.rs#L689) <code>fn file(engine: &amp;Engine) -&gt; PathBuf</code> Вызовы и конструкции <code>file_stem, unwrap_or_default, to_string_lossy, into_owned, holo_of, with_file_name</code>
- [L693](../../../native/hots-native-app/src/engine_lessons/choice.rs#L693) <code>fn read(engine: &amp;Engine) -&gt; Kept</code> Вызовы и конструкции <code>read, file, from_slice, unwrap_or_default</code>
- [L696](../../../native/hots-native-app/src/engine_lessons/choice.rs#L696) <code>fn key(moment: Moment, by_ai: bool) -&gt; String</code>
- [L701](../../../native/hots-native-app/src/engine_lessons/choice.rs#L701) <code>fn sums(all: &amp;[Choice]) -&gt; Vec&lt;u32&gt;</code> A number for the orders of each choice (FNV-1a). · Вызовы и конструкции <code>key, bytes, fold, wrapping_mul</code>
- [L704](../../../native/hots-native-app/src/engine_lessons/choice.rs#L704) <code>fn keep(engine: &amp;Engine, moment: Moment)</code> Вызовы и конструкции <code>read, insert, key, sums, file, create_dir_all</code>
- [L714](../../../native/hots-native-app/src/engine_lessons/choice.rs#L714) <code>fn kept(engine: &amp;mut Engine, moment: Moment) -&gt; Option&lt;Vec&lt;Outcome&gt;&gt;</code> Вызовы и конструкции <code>let, read, remove, key, sums</code>
- [L724](../../../native/hots-native-app/src/engine_lessons/choice.rs#L724) <code>pub fn progress(engine: &amp;Engine) -&gt; Option&lt;(usize, usize)&gt;</code> How far the engine is: times through, and all of them. · Вызовы и конструкции <code>filter</code>
- [L728](../../../native/hots-native-app/src/engine_lessons/choice.rs#L728) <code>pub fn gone(engine: &amp;Engine) -&gt; f32</code> How much of what is played has gone by, 0 to 1. · Вызовы и конструкции <code>let, position, clamp</code>
- [L733](../../../native/hots-native-app/src/engine_lessons/choice.rs#L733) <code>pub fn camera(engine: &amp;mut Engine, hero: Option&lt;[f32; 2]&gt;, part: f32, is_moved: bool) -&gt; Option&lt;[f32; 2]&gt;</code> Where the camera is to look while a choice is played: with the hero, until one moves it oneself. · Вызовы и конструкции <code>let, zip</code>
- [L744](../../../native/hots-native-app/src/engine_lessons/choice.rs#L744) <code>pub fn here(engine: &amp;Engine, player: u8) -&gt; Result&lt;Moment, String&gt;</code> The moment where the match stands, for this player. · Вызовы и конструкции <code>now, ok_or, hero_of_player, seen, find</code>
- [L752](../../../native/hots-native-app/src/engine_lessons/choice.rs#L752) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> choice go &lt;number&gt; [&lt;player&gt;] &#124; here &lt;player&gt; &#124; take &lt;number&gt; &#124; leave &#124; others ai&#124;recording · Вызовы и конструкции <code>map_err, filter_map, fold, ok_or, moments, number</code>
- [L782](../../../native/hots-native-app/src/engine_lessons/choice.rs#L782) <code>fn match_of(lives: Vec&lt;u8&gt;) -&gt; Holo</code>
- [L787](../../../native/hots-native-app/src/engine_lessons/choice.rs#L787) <code>fn it_begins_where_life_began_to_go()</code> Вызовы и конструкции <code>match_of, moments</code>
- [L797](../../../native/hots-native-app/src/engine_lessons/choice.rs#L797) <code>fn of_several_at_once_the_gravest_stays()</code> Вызовы и конструкции <code>match_of, moments, filter</code>
- [L805](../../../native/hots-native-app/src/engine_lessons/choice.rs#L805) <code>fn a_dead_hero_decides_nothing()</code> Вызовы и конструкции <code>match_of, moments, is_empty</code>

## [native/hots-native-app/src/engine_lessons/course.rs](../../../native/hots-native-app/src/engine_lessons/course.rs)

The way of the match as the lessons lead it: orders one after another, with the loops that have to be reached between them, and orders

Типы и модули <code>Step, Course, Line, Then, Hear</code>

- [L39](../../../native/hots-native-app/src/engine_lessons/course.rs#L39) <code>pub fn Course::report(&amp;self) -&gt; serde_json::Value</code>
- [L42](../../../native/hots-native-app/src/engine_lessons/course.rs#L42) <code>pub fn Course::is_busy(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_empty</code>
- [L50](../../../native/hots-native-app/src/engine_lessons/course.rs#L50) <code>pub fn in_turn(engine: &amp;mut Engine, command: Command)</code> Sends a command as soon as all before it are through. · Вызовы и конструкции <code>Seek, give, is_empty, send_now, push_back, Send</code>
- [L72](../../../native/hots-native-app/src/engine_lessons/course.rs#L72) <code>pub fn look(engine: &amp;mut Engine, ask: Ask, then: impl FnOnce(&amp;mut Engine, Answer) + &#x27;static)</code> Calls &#96;then&#96; with what the engine tells of the loop the match has come to by then; all that comes next waits for it. · Вызовы и конструкции <code>push_back, Look, go_through</code>
- [L77](../../../native/hots-native-app/src/engine_lessons/course.rs#L77) <code>fn go_through(engine: &amp;mut Engine)</code> The steps that need not wait. · Вызовы и конструкции <code>pop_front, Send, send_now, Look, ask, push_front</code>
- [L102](../../../native/hots-native-app/src/engine_lessons/course.rs#L102) <code>pub fn stop(engine: &amp;mut Engine)</code> What has not been sent yet is not sent any more. · Вызовы и конструкции <code>clear</code>
- [L107](../../../native/hots-native-app/src/engine_lessons/course.rs#L107) <code>pub fn go_to(engine: &amp;mut Engine, at: u32)</code> To this loop; all that comes next waits until the match is there. (The engine keeps orders till then, but not another way.) · Вызовы и конструкции <code>in_turn, Seek, arrive</code>
- [L111](../../../native/hots-native-app/src/engine_lessons/course.rs#L111) <code>fn arrive(engine: &amp;mut Engine, at: u32)</code> Вызовы и конструкции <code>push_back, Arrive</code>
- [L116](../../../native/hots-native-app/src/engine_lessons/course.rs#L116) <code>pub fn back_to(engine: &amp;mut Engine, at: u32)</code> To the beginning of a loop with all that was done before it, and with nothing that was done from there on. Even when the match stands just there: an order at a loop goes only when the match is taken back before it. · Вызовы и конструкции <code>take, now, is_none_or, clear, send_now, go_to</code>
- [L129](../../../native/hots-native-app/src/engine_lessons/course.rs#L129) <code>pub fn at(engine: &amp;mut Engine, at: u32, command: String)</code> At the beginning of this loop, or as soon as it can be if that is over. · Вызовы и конструкции <code>partition_point, insert</code>
- [L135](../../../native/hots-native-app/src/engine_lessons/course.rs#L135) <code>fn give(engine: &amp;mut Engine, until: u32)</code> Gives the engine the lines of the loops before this one. · Вызовы и конструкции <code>partition_point, drain, max, new_file, write, to_string</code>
- [L157](../../../native/hots-native-app/src/engine_lessons/course.rs#L157) <code>fn new_file(engine: &amp;mut Engine) -&gt; PathBuf</code> Вызовы и конструкции <code>to_string, passing</code>
- [L164](../../../native/hots-native-app/src/engine_lessons/course.rs#L164) <code>pub fn with_journal(engine: &amp;mut Engine, then: impl FnOnce(&amp;mut Engine, Vec&lt;Line&gt;) + &#x27;static)</code> Calls &#96;then&#96; with all that has been done in the match since it was opened. · Вызовы и конструкции <code>with_file, then, lines</code>
- [L168](../../../native/hots-native-app/src/engine_lessons/course.rs#L168) <code>pub fn with_file(engine: &amp;mut Engine, command: impl Fn(PathBuf) -&gt; Command, then: impl FnOnce(&amp;mut Engine, String) + &#x27;static)</code> Calls &#96;then&#96; with what the engine writes for this command. · Вызовы и конструкции <code>let, new_file, remove_file, in_turn, command</code>
- [L177](../../../native/hots-native-app/src/engine_lessons/course.rs#L177) <code>fn lines(text: &amp;str) -&gt; Vec&lt;Line&gt;</code> The lines of a journal. · Вызовы и конструкции <code>lines, filter_map, strip_prefix, split_once, parse</code>
- [L181](../../../native/hots-native-app/src/engine_lessons/course.rs#L181) <code>pub fn go_on(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>front, Told, go_through, is_some_and, exists, take</code>
- [L196](../../../native/hots-native-app/src/engine_lessons/course.rs#L196) <code>pub fn event(engine: &amp;mut Engine, event: &amp;Event)</code> Вызовы и конструкции <code>front, Arrive, pop_front, go_through, clear</code>

## [native/hots-native-app/src/engine_lessons/data.rs](../../../native/hots-native-app/src/engine_lessons/data.rs)

Questions to the game&#x27;s data, for threads that can wait for an answer. An answer takes a picture&#x27;s time however many are asked at once,

Типы и модули <code>Data, Known</code>

- [L19](../../../native/hots-native-app/src/engine_lessons/data.rs#L19) <code>pub fn all(shared: &amp;Shared, asks: Vec&lt;Ask&gt;) -&gt; Option&lt;Vec&lt;Answer&gt;&gt;</code> The answers in the order of the questions. · Вызовы и конструкции <code>now, into_iter, ask, told, elapsed, from_secs</code>
- [L32](../../../native/hots-native-app/src/engine_lessons/data.rs#L32) <code>fn texts(answers: Vec&lt;Answer&gt;) -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>into_iter, Text, Number, to_string</code>
- [L48](../../../native/hots-native-app/src/engine_lessons/data.rs#L48) <code>fn known() -&gt; &amp;&#x27;static Mutex&lt;Known&gt;</code> Вызовы и конструкции <code>get_or_init</code>
- [L54](../../../native/hots-native-app/src/engine_lessons/data.rs#L54) <code>pub fn Data&lt;&#x27;_&gt;::ask(&amp;self, catalog: u32, entry: &amp;str, fields: &amp;[String]) -&gt; Option&lt;Vec&lt;String&gt;&gt;</code> &quot;class&quot;: the entry&#x27;s class; &quot;NAME#&quot;: how many values the field has; else the field&#x27;s value. · Вызовы и конструкции <code>known, lock, unwrap_or_else, into_inner, filter, contains_key</code>
- [L76](../../../native/hots-native-app/src/engine_lessons/data.rs#L76) <code>pub fn Data&lt;&#x27;_&gt;::lists(&amp;self, catalog: u32, entry: &amp;str, fields: &amp;[(&amp;str, &amp;str)]) -&gt; Option&lt;Vec&lt;Vec&lt;String&gt;&gt;&gt;</code> All values of the array fields, one list for each. &#96;part&#96;: what of an element, like &quot;.Effect&quot;. · Вызовы и конструкции <code>ask, unwrap_or, min, zip, flat_map, into_iter</code>
- [L86](../../../native/hots-native-app/src/engine_lessons/data.rs#L86) <code>pub fn card(data: &amp;Data, unit: &amp;str) -&gt; Option&lt;Vec&lt;Button&gt;&gt;</code> The command card of a unit: its buttons with an ability behind them. · Вызовы и конструкции <code>lists, zip, let, split_once, unwrap_or, is_empty</code>

## [native/hots-native-app/src/engine_lessons/delay.rs](../../../native/hots-native-app/src/engine_lessons/delay.rs)

The delay of a network: what the player orders reaches the engine so many loops later. The loops are the match&#x27;s, so it is the same delay at

Типы и модули <code>Delay</code>

- [L19](../../../native/hots-native-app/src/engine_lessons/delay.rs#L19) <code>pub fn Delay::report(&amp;self) -&gt; serde_json::Value</code>
- [L25](../../../native/hots-native-app/src/engine_lessons/delay.rs#L25) <code>pub fn on_its_way(engine: &amp;mut Engine, command: Command) -&gt; Option&lt;Command&gt;</code> None: it comes later. · Вызовы и конструкции <code>seen, line, remove</code>
- [L40](../../../native/hots-native-app/src/engine_lessons/delay.rs#L40) <code>fn milliseconds(loops: u32) -&gt; f32</code>
- [L44](../../../native/hots-native-app/src/engine_lessons/delay.rs#L44) <code>pub fn window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>as_mut, filter, window, open, resizable, default_pos</code>
- [L58](../../../native/hots-native-app/src/engine_lessons/delay.rs#L58) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> delay [&lt;loops&gt;] · Вызовы и конструкции <code>parse, map_err</code>

## [native/hots-native-app/src/engine_lessons/drills.rs](../../../native/hots-native-app/src/engine_lessons/drills.rs)

Drills with a score. The same few seconds from the same loop, again and again: to step out of the way of an enemy&#x27;s ability, to put one&#x27;s own

Типы и модули <code>Kind, Told, Phase, Drills</code>

- [L68](../../../native/hots-native-app/src/engine_lessons/drills.rs#L68) <code>fn Drills::default() -&gt; Self</code>
- [L84](../../../native/hots-native-app/src/engine_lessons/drills.rs#L84) <code>pub fn Drills::report(&amp;self) -&gt; serde_json::Value</code>
- [L90](../../../native/hots-native-app/src/engine_lessons/drills.rs#L90) <code>pub fn Drills::is_on(&amp;self) -&gt; bool</code>
- [L93](../../../native/hots-native-app/src/engine_lessons/drills.rs#L93) <code>pub fn Drills::stop(&amp;mut self)</code>
- [L96](../../../native/hots-native-app/src/engine_lessons/drills.rs#L96) <code>fn Drills::forget(&amp;mut self)</code> Вызовы и конструкции <code>clear</code>
- [L102](../../../native/hots-native-app/src/engine_lessons/drills.rs#L102) <code>fn begin(engine: &amp;mut Engine) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>now, ok_or, only, let, hero_of_player, is_none</code>
- [L138](../../../native/hots-native-app/src/engine_lessons/drills.rs#L138) <code>fn stand_and_attack(engine: &amp;mut Engine, from: u32, mine: u32, foe: u32)</code> What there is to compare with: the hero stands and attacks for the same time. · Вызовы и конструкции <code>let, Unit, leaders, into_iter, chain, start_at</code>
- [L148](../../../native/hots-native-app/src/engine_lessons/drills.rs#L148) <code>pub fn stood(engine: &amp;mut Engine, done: &amp;[runs::Done])</code> It is known; now the attempt itself. · Вызовы и конструкции <code>first, is_none_or, now, begin</code>
- [L159](../../../native/hots-native-app/src/engine_lessons/drills.rs#L159) <code>fn leave(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>in_turn</code>
- [L164](../../../native/hots-native-app/src/engine_lessons/drills.rs#L164) <code>pub fn go_on(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>any, first, unwrap_or_default, seen, hero_of_player, find</code>
- [L205](../../../native/hots-native-app/src/engine_lessons/drills.rs#L205) <code>fn write_on(engine: &amp;mut Engine, at: u32)</code> Вызовы и конструкции <code>in_turn, Seek, Written</code>
- [L209](../../../native/hots-native-app/src/engine_lessons/drills.rs#L209) <code>fn read(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>now, is_some_and, write_on, unwrap_or, let, map_or</code>
- [L235](../../../native/hots-native-app/src/engine_lessons/drills.rs#L235) <code>fn score(data: &amp;Data, stream: &amp;std::path::PathBuf, kind: Kind, [me, enemy]: [u8; 2], heroes: &amp;[(u32, u8)], kinds: &amp;HashMap&lt;u32, String&gt;, [from, to]: [u32; 2], damage: f32, ability: &amp;str) -&gt; Option&lt;Told&gt;</code> Вызовы и конструкции <code>casts, retain, sort_by_key, Dodge, is_none_or, let</code>
- [L260](../../../native/hots-native-app/src/engine_lessons/drills.rs#L260) <code>pub fn in_the_picture(ui: &amp;egui::Ui, engine: &amp;mut Engine, whole: Rect, size: Vec2)</code> How it goes; under the portraits. · Вызовы и конструкции <code>now, map_or, saturating_sub, max, unwrap_or, is_some</code>
- [L298](../../../native/hots-native-app/src/engine_lessons/drills.rs#L298) <code>pub fn window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>as_mut, filter, max, let, now, is_some</code>
- [L372](../../../native/hots-native-app/src/engine_lessons/drills.rs#L372) <code>fn seconds_of(loops: u32) -&gt; String</code>
- [L376](../../../native/hots-native-app/src/engine_lessons/drills.rs#L376) <code>fn result(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, attempts: &amp;[Told], standing: Option&lt;f32&gt;)</code> The last attempts, the newest first, and the best one&#x27;s mark. · Вызовы и конструкции <code>pal, Dodge, filter, count, max, fold</code>
- [L418](../../../native/hots-native-app/src/engine_lessons/drills.rs#L418) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> drills [dodge&#124;combo&#124;attacks &lt;me&gt; &lt;enemy&gt; &lt;seconds&gt; [&lt;slot&gt;] &#124; go &#124; leave] · Вызовы и конструкции <code>begin, leave, filter, contains, ok_or, let</code>

## [native/hots-native-app/src/engine_lessons/duel.rs](../../../native/hots-native-app/src/engine_lessons/duel.rs)

The enemy recorded: one plays for the enemy first and then against what one did. What is kept are the orders the enemy&#x27;s hero was given, each

Типы и модули <code>Take, Phase, Duel</code>

- [L40](../../../native/hots-native-app/src/engine_lessons/duel.rs#L40) <code>pub fn Duel::report(&amp;self) -&gt; serde_json::Value</code>
- [L46](../../../native/hots-native-app/src/engine_lessons/duel.rs#L46) <code>pub fn Duel::is_on(&amp;self) -&gt; bool</code>
- [L50](../../../native/hots-native-app/src/engine_lessons/duel.rs#L50) <code>pub fn Duel::forget(&amp;mut self)</code> The match does not come to its loop as it was any more. · Вызовы и конструкции <code>clear</code>
- [L54](../../../native/hots-native-app/src/engine_lessons/duel.rs#L54) <code>pub fn Duel::rest(&amp;mut self)</code>
- [L57](../../../native/hots-native-app/src/engine_lessons/duel.rs#L57) <code>pub fn Duel::begins_at(&amp;self) -&gt; Option&lt;u32&gt;</code>
- [L63](../../../native/hots-native-app/src/engine_lessons/duel.rs#L63) <code>fn record(engine: &amp;mut Engine) -&gt; Result&lt;(), String&gt;</code> One plays for the enemy from here on, or from where the others were recorded. · Вызовы и конструкции <code>let, now, ok_or, only, stand, in_turn</code>
- [L75](../../../native/hots-native-app/src/engine_lessons/duel.rs#L75) <code>fn finish(engine: &amp;mut Engine)</code> What was done for the enemy up to here is kept. · Вызовы и конструкции <code>let, now, in_turn, with_journal, into_iter, filter</code>
- [L90](../../../native/hots-native-app/src/engine_lessons/duel.rs#L90) <code>fn play(engine: &amp;mut Engine, take: usize)</code> Вызовы и конструкции <code>only, let, Plays, stand, in_turn</code>
- [L103](../../../native/hots-native-app/src/engine_lessons/duel.rs#L103) <code>fn play_next(engine: &amp;mut Engine)</code> The next one: in their order, or any. · Вызовы и конструкции <code>build_hasher, finish, play</code>
- [L118](../../../native/hots-native-app/src/engine_lessons/duel.rs#L118) <code>fn leave(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>in_turn</code>
- [L124](../../../native/hots-native-app/src/engine_lessons/duel.rs#L124) <code>pub fn in_the_picture(ui: &amp;egui::Ui, engine: &amp;mut Engine, whole: Rect, size: Vec2)</code> Who one is now, and what comes next; under the portraits. · Вызовы и конструкции <code>now, zip, map_or, saturating_sub, let, Plays</code>
- [L164](../../../native/hots-native-app/src/engine_lessons/duel.rs#L164) <code>pub fn window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>as_mut, filter, max, let, now, is_some</code>
- [L236](../../../native/hots-native-app/src/engine_lessons/duel.rs#L236) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> duel [&lt;me&gt; &lt;enemy&gt; &#124; record &#124; finish &#124; play [&lt;number&gt;] &#124; chance on&#124;off &#124; leave] · Вызовы и конструкции <code>record, finish, play_next, play, parse, map_err</code>

## [native/hots-native-app/src/engine_lessons/enter.rs](../../../native/hots-native-app/src/engine_lessons/enter.rs)

A recording is entered: from the loop shown one plays a hero oneself, the others go on by the game&#x27;s own AI or by the recording; then

Типы и модули <code>Enter, Inside</code>

- [L28](../../../native/hots-native-app/src/engine_lessons/enter.rs#L28) <code>fn Enter::default() -&gt; Self</code>
- [L40](../../../native/hots-native-app/src/engine_lessons/enter.rs#L40) <code>pub fn Enter::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>to_vec</code>
- [L46](../../../native/hots-native-app/src/engine_lessons/enter.rs#L46) <code>pub fn on_its_way(engine: &amp;mut Engine, command: Command) -&gt; Option&lt;Command&gt;</code> User input cannot change the recording. Explicit entry and scripted lessons use in_turn. · Вызовы и конструкции <code>is_none, changes, Recorded, is_some, back</code>
- [L62](../../../native/hots-native-app/src/engine_lessons/enter.rs#L62) <code>pub fn enter(engine: &amp;mut Engine, player: u8, at: Option&lt;u32&gt;) -&gt; Result&lt;(), String&gt;</code> &#96;player&#96; is one&#x27;s own from here on, or from the loop &#96;at&#96; on. The others go on as chosen in the window. · Вызовы и конструкции <code>now, ok_or, back, only, lead, in_turn</code>
- [L92](../../../native/hots-native-app/src/engine_lessons/enter.rs#L92) <code>pub fn stand(engine: &amp;mut Engine, from: u32, player: u8, still: &amp;[u8])</code> The match at the loop &#96;from&#96; as it came there, with &#96;player&#96; one&#x27;s own; those of &#96;still&#96; hear nobody, the others go on as chosen in the window (in a sandbox as they did). · Вызовы и конструкции <code>map_or, min, back_to, leaders, in_turn, lead</code>
- [L107](../../../native/hots-native-app/src/engine_lessons/enter.rs#L107) <code>pub fn leaders(engine: &amp;mut Engine, player: u8, still: &amp;[u8]) -&gt; Vec&lt;Command&gt;</code> Who leads whom from then on. · Вызовы и конструкции <code>hero_of_player, is_some, contains, take</code>
- [L132](../../../native/hots-native-app/src/engine_lessons/enter.rs#L132) <code>fn led_by(engine: &amp;mut Engine, player: u8, ai: bool)</code> One of the others goes on by the game&#x27;s AI or by the recording. · Вызовы и конструкции <code>in_turn</code>
- [L138](../../../native/hots-native-app/src/engine_lessons/enter.rs#L138) <code>pub fn back(engine: &amp;mut Engine)</code> The recording again, at the loop where it was left. · Вызовы и конструкции <code>take, begins_at, is_some_and, forget, back_to, in_turn</code>
- [L150](../../../native/hots-native-app/src/engine_lessons/enter.rs#L150) <code>pub fn button(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, narrow: bool)</code> Вызовы и конструкции <code>is_some, let, icon_button, clicked, button, back</code>
- [L175](../../../native/hots-native-app/src/engine_lessons/enter.rs#L175) <code>pub fn on_the_way(ui: &amp;egui::Ui, engine: &amp;Engine, rect: Rect)</code> Where the recording was left. · Вызовы и конструкции <code>pal, left, width, max, min, painter</code>
- [L183](../../../native/hots-native-app/src/engine_lessons/enter.rs#L183) <code>pub fn in_the_picture(ui: &amp;egui::Ui, engine: &amp;mut Engine, whole: Rect, size: Vec2)</code> Who one is, and the way back; under the portraits. · Вызовы и конструкции <code>filter, is_on, layout, height, time, pal</code>
- [L209](../../../native/hots-native-app/src/engine_lessons/enter.rs#L209) <code>pub fn difficulty(ui: &amp;mut egui::Ui, id: &amp;str, difficulty: &amp;mut u8)</code> How well the AI plays: the game&#x27;s levels and ours above them (&#96;MASTER&#96; of play/tactics.rs), which thinks by our own copies of the trees, on every ground. · Вызовы и конструкции <code>into_iter, chain, from_id_salt, width, selected_text, find</code>
- [L219](../../../native/hots-native-app/src/engine_lessons/enter.rs#L219) <code>pub fn window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>filter, let, now, window, open, resizable</code>
- [L267](../../../native/hots-native-app/src/engine_lessons/enter.rs#L267) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>parse, filter, contains, ok_or, led_by, map_err</code>

## [native/hots-native-app/src/engine_lessons/errors.rs](../../../native/hots-native-app/src/engine_lessons/errors.rs)

The mistakes of a match: a list of moments, a press on one enters the match 10 seconds before it. The rules are in story.rs and guards.rs;

Типы и модули <code>Card, Sample, Left, Errors</code>

- [L63](../../../native/hots-native-app/src/engine_lessons/errors.rs#L63) <code>fn kept_at(replay: &amp;Path) -&gt; PathBuf</code> What was found in a match stays for the next time. The file is called by a number made of the replay&#x27;s name. · Вызовы и конструкции <code>file_name, unwrap_or_default, to_string_lossy, into_owned, bytes, fold</code>
- [L70](../../../native/hots-native-app/src/engine_lessons/errors.rs#L70) <code>pub fn Errors::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>to_string</code>
- [L79](../../../native/hots-native-app/src/engine_lessons/errors.rs#L79) <code>fn Errors::is_known(&amp;self, moment: &amp;Moment) -&gt; bool</code> Вызовы и конструкции <code>contains_key</code>
- [L82](../../../native/hots-native-app/src/engine_lessons/errors.rs#L82) <code>fn Errors::shown(&amp;self) -&gt; Vec&lt;Moment&gt;</code> Вызовы и конструкции <code>is_some_and, filter, cloned</code>
- [L96](../../../native/hots-native-app/src/engine_lessons/errors.rs#L96) <code>fn Errors::judge(&amp;mut self) -&gt; bool</code> The deaths whose last seconds have been seen. True: there is a new one. · Вызовы и конструкции <code>filter, is_known, let, range, next, is_none</code>
- [L126](../../../native/hots-native-app/src/engine_lessons/errors.rs#L126) <code>fn Errors::keep(&amp;self, replay: &amp;Path)</code> Вызовы и конструкции <code>kept_at, parent, create_dir_all, write, to_string</code>
- [L134](../../../native/hots-native-app/src/engine_lessons/errors.rs#L134) <code>fn Errors::take_kept(&amp;mut self, replay: &amp;Path)</code> Вызовы и конструкции <code>read, kept_at, as_array, into_iter, flatten, as_u64</code>
- [L148](../../../native/hots-native-app/src/engine_lessons/errors.rs#L148) <code>pub fn event(engine: &amp;mut Engine, event: &amp;Event)</code> Вызовы и конструкции <code>take_kept, let, channel, spawn, send, read</code>
- [L168](../../../native/hots-native-app/src/engine_lessons/errors.rs#L168) <code>pub fn go_on(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>try_recv, retain, insert, is_ready, read_cards, look</code>
- [L205](../../../native/hots-native-app/src/engine_lessons/errors.rs#L205) <code>fn read_cards(engine: &amp;mut Engine)</code> What of each hero&#x27;s card protects him, once; the heroes come one after another at the beginning. · Вызовы и конструкции <code>filter, contains_key, all, is_empty, seen, find</code>
- [L219](../../../native/hots-native-app/src/engine_lessons/errors.rs#L219) <code>fn read_card(data: &amp;Data, unit: &amp;str) -&gt; Option&lt;Card&gt;</code> Вызовы и конструкции <code>card, starts_with, as_str, any, is_empty, text</code>
- [L241](../../../native/hots-native-app/src/engine_lessons/errors.rs#L241) <code>fn look(engine: &amp;mut Engine)</code> All heroes&#x27; buttons as they are now, asked anew as soon as the last answers are there. · Вызовы и конструкции <code>is_some, is_empty, clear, take, told, State</code>
- [L283](../../../native/hots-native-app/src/engine_lessons/errors.rs#L283) <code>fn sample(card: &amp;Card, state: &amp;State) -&gt; Sample</code> Вызовы и конструкции <code>enumerate, is_none_or, any, all, contains</code>
- [L299](../../../native/hots-native-app/src/engine_lessons/errors.rs#L299) <code>fn go(engine: &amp;mut Engine, moment: &amp;Moment, watch: bool)</code> 10 seconds before it: enter the match by the hero it is about, or only look. · Вызовы и конструкции <code>saturating_sub, max, back, send, Seek, enter</code>
- [L314](../../../native/hots-native-app/src/engine_lessons/errors.rs#L314) <code>fn go_through(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>now, back, send, Seek</code>
- [L320](../../../native/hots-native-app/src/engine_lessons/errors.rs#L320) <code>fn stop(engine: &amp;mut Engine)</code> Вызовы и конструкции <code>take, send, Seek</code>
- [L326](../../../native/hots-native-app/src/engine_lessons/errors.rs#L326) <code>fn color(p: &amp;crate::theme::Palette, what: &amp;What) -&gt; Color32</code>
- [L334](../../../native/hots-native-app/src/engine_lessons/errors.rs#L334) <code>pub fn on_the_way(ui: &amp;egui::Ui, engine: &amp;Engine, rect: Rect)</code> The moments of the list over the way through the match. · Вызовы и конструкции <code>pal, shown, left, width, max, min</code>
- [L345](../../../native/hots-native-app/src/engine_lessons/errors.rs#L345) <code>fn words(errors: &amp;Errors, moment: &amp;Moment) -&gt; (String, String)</code> Вызовы и конструкции <code>join, as_str</code>
- [L375](../../../native/hots-native-app/src/engine_lessons/errors.rs#L375) <code>pub fn window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>filter, shown, map_or, is_known, count, let</code>
- [L429](../../../native/hots-native-app/src/engine_lessons/errors.rs#L429) <code>fn row(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, moment: &amp;Moment) -&gt; Option&lt;bool&gt;</code> Some(true): only to look at it. · Вызовы и конструкции <code>pal, let, allocate_exact_size, available_width, click, from_center_size</code>
- [L467](../../../native/hots-native-app/src/engine_lessons/errors.rs#L467) <code>pub fn automation(engine: &amp;mut Engine, words: &amp;[&amp;str]) -&gt; Result&lt;(), String&gt;</code> errors [pass&#124;stop&#124;go &lt;number&gt;&#124;look &lt;number&gt;] · Вызовы и конструкции <code>go_through, stop, parse, map_err, shown, cloned</code>

## [native/hots-native-app/src/engine_lessons/facts.rs](../../../native/hots-native-app/src/engine_lessons/facts.rs)

What the engine has written beside the loops (match.hsim.facts, play/facts.rs): cooldowns, buffs and orders of the heroes and their units,

Типы и модули <code>Order, Fact, Told</code>

- [L30](../../../native/hots-native-app/src/engine_lessons/facts.rs#L30) <code>pub fn read(stream: &amp;Path, from: u32, to: u32) -&gt; Option&lt;Vec&lt;Told&gt;&gt;</code> All of the loops &#96;from&#96; to &#96;to&#96;. · Вызовы и конструкции <code>as_os_str, read, strip_prefix, let, split_at_checked, from_le_bytes</code>
- [L117](../../../native/hots-native-app/src/engine_lessons/facts.rs#L117) <code>pub fn hits(all: &amp;[Told], unit: u32, caster: u8) -&gt; Vec&lt;u32&gt;</code> The mark every ability that hits a hero leaves on it (effects ApplyAbilityImpactReveal of the game&#x27;s data, in the sets the abilities&#x27; damage is derived from): the loops in which &#96;caster&#96;&#x27;s abilities hit this unit. · Вызовы и конструкции <code>filter</code>

## [native/hots-native-app/src/engine_lessons/fields.rs](../../../native/hots-native-app/src/engine_lessons/fields.rs)

What a goal, an event and a deed are edited with: the same fields in the lists of the builder and in the nodes of a plan. A place on the ground is

Типы и модули <code>Owner, Piece, Spot, Ground, Hero, With, Nobody</code>

- [L42](../../../native/hots-native-app/src/engine_lessons/fields.rs#L42) <code>pub fn Spot::catch(self) -&gt; Catch</code>
- [L46](../../../native/hots-native-app/src/engine_lessons/fields.rs#L46) <code>pub fn Spot::goes_on(self) -&gt; bool</code> It wants another place after this one.
- [L49](../../../native/hots-native-app/src/engine_lessons/fields.rs#L49) <code>pub fn Spot::words(self) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>catch</code>
- [L57](../../../native/hots-native-app/src/engine_lessons/fields.rs#L57) <code>pub fn Spot::put(self, draft: &amp;mut Scenario, [x, y, r]: [f32; 3])</code> The place the user has shown comes into the draft. · Вызовы и конструкции <code>position, Goal, get_mut, into_iter, for_each, Start</code>
- [L81](../../../native/hots-native-app/src/engine_lessons/fields.rs#L81) <code>fn Spot::of_a_deed(self, does: &amp;mut Does, [x, y, r]: [f32; 3])</code>
- [L110](../../../native/hots-native-app/src/engine_lessons/fields.rs#L110) <code>pub fn Ground::goals(&amp;mut self, goals: &amp;[Goal], word: &amp;str)</code> Вызовы и конструкции <code>enumerate</code>
- [L117](../../../native/hots-native-app/src/engine_lessons/fields.rs#L117) <code>pub fn Ground::steps(&amp;mut self, steps: &amp;[Step])</code> Вызовы и конструкции <code>enumerate, when, does</code>
- [L123](../../../native/hots-native-app/src/engine_lessons/fields.rs#L123) <code>pub fn Ground::when(&amp;mut self, when: &amp;When, word: &amp;str)</code>
- [L128](../../../native/hots-native-app/src/engine_lessons/fields.rs#L128) <code>pub fn Ground::does(&amp;mut self, does: &amp;Does, word: &amp;str)</code> Вызовы и конструкции <code>point, filter, extend, then, let</code>
- [L160](../../../native/hots-native-app/src/engine_lessons/fields.rs#L160) <code>pub fn Ground::plan(&amp;mut self, plan: &amp;Plan)</code> Вызовы и конструкции <code>when, does, does_word, goals, is_empty</code>
- [L171](../../../native/hots-native-app/src/engine_lessons/fields.rs#L171) <code>pub fn Ground::there(mut self) -&gt; Self</code> Without those that have not been shown yet. · Вызовы и конструкции <code>retain</code>
- [L195](../../../native/hots-native-app/src/engine_lessons/fields.rs#L195) <code>pub fn small(ui: &amp;mut egui::Ui, text: impl Into&lt;String&gt;)</code> Вызовы и конструкции <code>pal, add, size, color, wrap</code>
- [L199](../../../native/hots-native-app/src/engine_lessons/fields.rs#L199) <code>fn row&lt;R&gt;(ui: &amp;mut egui::Ui, inside: impl FnOnce(&amp;mut egui::Ui) -&gt; R) -&gt; R</code> Вызовы и конструкции <code>horizontal_wrapped, spacing_mut, splat, inside</code>
- [L205](../../../native/hots-native-app/src/engine_lessons/fields.rs#L205) <code>fn is_set(at: &amp;[f32]) -&gt; bool</code>
- [L216](../../../native/hots-native-app/src/engine_lessons/fields.rs#L216) <code>pub fn who(ui: &amp;mut egui::Ui, id: impl std::hash::Hash, player: &amp;mut u8, all: &amp;[Hero], nobody: Nobody)</code> One of the heroes there; 0 can mean all of the other side at once, or the nearest of them. · Вызовы и конструкции <code>find, map_or_else, from_id_salt, width, selected_text, name</code>
- [L232](../../../native/hots-native-app/src/engine_lessons/fields.rs#L232) <code>pub fn kind_of(ui: &amp;mut egui::Ui, id: impl std::hash::Hash, kind: &amp;mut String, search: &amp;mut String, known: &amp;[String])</code> A kind of unit: the usual ones by their words, all the others by their names in the data. · Вызовы и конструкции <code>from_id_salt, width, height, selected_text, called, close_behavior</code>
- [L255](../../../native/hots-native-app/src/engine_lessons/fields.rs#L255) <code>pub fn seconds(ui: &amp;mut egui::Ui, value: &amp;mut f32, most: f32)</code> Вызовы и конструкции <code>add, range, speed, max_decimals, suffix</code>
- [L259](../../../native/hots-native-app/src/engine_lessons/fields.rs#L259) <code>pub fn spot(ui: &amp;mut egui::Ui, chosen: &amp;mut Option&lt;Spot&gt;, owner: Owner, piece: Piece, is_set: bool)</code> A button that takes a place on the ground. · Вызовы и конструкции <code>catch, button, clicked, then_some</code>
- [L277](../../../native/hots-native-app/src/engine_lessons/fields.rs#L277) <code>fn side(ui: &amp;mut egui::Ui, id: &amp;str, players: &amp;mut Vec&lt;u8&gt;)</code> Вызовы и конструкции <code>first, map_or, contains, pal, segmented</code>
- [L288](../../../native/hots-native-app/src/engine_lessons/fields.rs#L288) <code>fn count(ui: &amp;mut egui::Ui, value: &amp;mut u32)</code> Вызовы и конструкции <code>add, range, suffix</code>
- [L292](../../../native/hots-native-app/src/engine_lessons/fields.rs#L292) <code>pub fn goal_title(goal: &amp;Goal) -&gt; &amp;&#x27;static str</code>
- [L306](../../../native/hots-native-app/src/engine_lessons/fields.rs#L306) <code>pub fn new_goals(you: u8, enemy: u8, friend: u8) -&gt; [(&amp;&#x27;static str, Goal); 9]</code> Every sort of goal as it begins, with its sign.
- [L321](../../../native/hots-native-app/src/engine_lessons/fields.rs#L321) <code>pub fn goal(ui: &amp;mut egui::Ui, goal: &amp;mut Goal, long: &amp;mut u32, owner: Owner, with: &amp;mut With)</code> &#96;long&#96;: how much time there is, for &#96;Survive&#96;. · Вызовы и конструкции <code>push_id, row, all, small, who, kind_of</code>
- [L359](../../../native/hots-native-app/src/engine_lessons/fields.rs#L359) <code>pub fn whens(you: u8) -&gt; [When; 9]</code>
- [L365](../../../native/hots-native-app/src/engine_lessons/fields.rs#L365) <code>pub fn when_title(when: &amp;When) -&gt; &amp;&#x27;static str</code>
- [L379](../../../native/hots-native-app/src/engine_lessons/fields.rs#L379) <code>pub fn choose_when(ui: &amp;mut egui::Ui, when: &amp;mut When, owner: Owner, with: &amp;mut With)</code> Which sort it is; another one begins with its own values. · Вызовы и конструкции <code>from_id_salt, width, height, selected_text, when_title, show_ui</code>
- [L390](../../../native/hots-native-app/src/engine_lessons/fields.rs#L390) <code>pub fn when(ui: &amp;mut egui::Ui, when: &amp;mut When, owner: Owner, with: &amp;mut With)</code> Вызовы и конструкции <code>push_id, row, seconds, is_empty, then_some, as_str</code>
- [L417](../../../native/hots-native-app/src/engine_lessons/fields.rs#L417) <code>pub fn all_does(you: u8, other: u8) -&gt; [Does; 16]</code>
- [L438](../../../native/hots-native-app/src/engine_lessons/fields.rs#L438) <code>pub fn does_word(does: &amp;Does) -&gt; &amp;&#x27;static str</code>
- [L458](../../../native/hots-native-app/src/engine_lessons/fields.rs#L458) <code>pub fn does_icon(does: &amp;Does) -&gt; &amp;&#x27;static str</code>
- [L477](../../../native/hots-native-app/src/engine_lessons/fields.rs#L477) <code>pub fn choose_does(ui: &amp;mut egui::Ui, does: &amp;mut Does, owner: Owner, with: &amp;mut With)</code> Вызовы и конструкции <code>find, or_else, map_or, from_id_salt, width, height</code>
- [L489](../../../native/hots-native-app/src/engine_lessons/fields.rs#L489) <code>pub fn does(ui: &amp;mut egui::Ui, does: &amp;mut Does, owner: Owner, with: &amp;mut With)</code> Вызовы и конструкции <code>push_id, who, habit, row, add, multiline</code>
- [L576](../../../native/hots-native-app/src/engine_lessons/fields.rs#L576) <code>fn moves_title(moves: &amp;Moves) -&gt; &amp;&#x27;static str</code>
- [L594](../../../native/hots-native-app/src/engine_lessons/fields.rs#L594) <code>pub fn step_word(step: &amp;str) -&gt; String</code> Вызовы и конструкции <code>strip_prefix, let, strip_suffix, map_or, split_once, unwrap_or</code>
- [L605](../../../native/hots-native-app/src/engine_lessons/fields.rs#L605) <code>pub fn habit(ui: &amp;mut egui::Ui, habit: &amp;mut Habit, player: u8, owner: Owner, with: &amp;mut With)</code> Вызовы и конструкции <code>pal, add_space, label, semibold, color, title</code>
- [L741](../../../native/hots-native-app/src/engine_lessons/fields.rs#L741) <code>fn steps(ui: &amp;mut egui::Ui, combo: &amp;mut Combo)</code> The parts of a combo one after another: a press takes one away, the right button says at whom. · Вызовы и конструкции <code>pal, row, spacing_mut, splat, iter_mut, enumerate</code>

## [native/hots-native-app/src/engine_lessons/guards.rs](../../../native/hots-native-app/src/engine_lessons/guards.rs)

Which abilities protect the hero that uses them, by the game&#x27;s data alone: the effects an ability sets off are followed to what they do

Типы и модули <code>Guard, class, Walk</code>

- [L53](../../../native/hots-native-app/src/engine_lessons/guards.rs#L53) <code>fn words(list: &amp;[&amp;str]) -&gt; Vec&lt;String&gt;</code>
- [L56](../../../native/hots-native-app/src/engine_lessons/guards.rs#L56) <code>fn is_self(unit: &amp;str) -&gt; bool</code>
- [L59](../../../native/hots-native-app/src/engine_lessons/guards.rs#L59) <code>fn more_than_nothing(number: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>is_ok_and</code>
- [L63](../../../native/hots-native-app/src/engine_lessons/guards.rs#L63) <code>fn is_for_friends(filters: &amp;str) -&gt; bool</code> &quot;what must be;what must not&quot;: does it leave the enemies out? · Вызовы и конструкции <code>split_once, is_some_and, split, any</code>
- [L69](../../../native/hots-native-app/src/engine_lessons/guards.rs#L69) <code>pub fn does_something(data: &amp;Data, ability: &amp;str) -&gt; Option&lt;bool&gt;</code> Whether using it does anything. The buttons of passives have an instant ability of their own only to show a cooldown or a count: it has no effect, or an effect that is an empty set. None: the engine did not answer. · Вызовы и конструкции <code>ask, words, parse, is_empty, lists, concat</code>
- [L81](../../../native/hots-native-app/src/engine_lessons/guards.rs#L81) <code>pub fn of(data: &amp;Data, ability: &amp;str) -&gt; Option&lt;Vec&lt;Guard&gt;&gt;</code> What protects the hero when it uses this ability. None: the engine did not answer. · Вызовы и конструкции <code>ask, words, add, parse, unwrap_or, split_once</code>
- [L104](../../../native/hots-native-app/src/engine_lessons/guards.rs#L104) <code>fn Walk&lt;&#x27;_&gt;::add(&amp;mut self, what: &amp;&#x27;static str, needs: &amp;[String])</code> Вызовы и конструкции <code>to_vec, contains</code>
- [L111](../../../native/hots-native-app/src/engine_lessons/guards.rs#L111) <code>fn Walk&lt;&#x27;_&gt;::talents(&amp;self, validator: &amp;str, depth: usize) -&gt; Option&lt;Vec&lt;String&gt;&gt;</code> The talents a validator asks for. · Вызовы и конструкции <code>is_empty, ask, words, parse, unwrap_or, lists</code>
- [L130](../../../native/hots-native-app/src/engine_lessons/guards.rs#L130) <code>fn Walk&lt;&#x27;_&gt;::effect(&amp;mut self, effect: &amp;str, on_itself: bool, needs: &amp;[String]) -&gt; Option&lt;()&gt;</code> &#96;on_itself&#96;: the unit the effect is for is the hero, or a friend the hero may choose itself for. · Вызовы и конструкции <code>is_empty, any, ask, words, parse, unwrap_or</code>
- [L149](../../../native/hots-native-app/src/engine_lessons/guards.rs#L149) <code>fn Walk&lt;&#x27;_&gt;::follow(&amp;mut self, effect: &amp;str, kind: i32, on_itself: bool, needs: &amp;[String]) -&gt; Option&lt;()&gt;</code> Вызовы и конструкции <code>ask, words, lists, concat, effect, zip</code>
- [L218](../../../native/hots-native-app/src/engine_lessons/guards.rs#L218) <code>fn Walk&lt;&#x27;_&gt;::behavior(&amp;mut self, behavior: &amp;str, needs: &amp;[String]) -&gt; Option&lt;()&gt;</code> What a behavior is good for, for the unit that has it. · Вызовы и конструкции <code>is_empty, any, ask, words, parse, chain</code>

## [native/hots-native-app/src/engine_lessons/habit.rs](../../../native/hots-native-app/src/engine_lessons/habit.rs)

A habit as a scenario keeps it: what a hero does over and over (play/drill.rs of the engine does it, and reads the line made here).

Типы и модули <code>Moves, Turn, Combo, Habit, Known</code>

- [L54](../../../native/hots-native-app/src/engine_lessons/habit.rs#L54) <code>fn Habit::default() -&gt; Self</code>
- [L66](../../../native/hots-native-app/src/engine_lessons/habit.rs#L66) <code>pub fn Known::combo(&amp;self, at: u8) -&gt; Combo</code>
- [L101](../../../native/hots-native-app/src/engine_lessons/habit.rs#L101) <code>pub fn Habit::plays_at(&amp;mut self, level: usize)</code> He aims, dodges and hurries as one of this level (0 to 3) does. Who does not dodge at all goes on not dodging. · Вызовы и конструкции <code>let, min, round</code>
- [L112](../../../native/hots-native-app/src/engine_lessons/habit.rs#L112) <code>pub fn Habit::eased(&amp;mut self, level: usize)</code> The same habit made easier or harder: 1 is as it was written. For a scenario that is played at a level of the pupil&#x27;s choice. · Вызовы и конструкции <code>let, min</code>
- [L122](../../../native/hots-native-app/src/engine_lessons/habit.rs#L122) <code>pub fn Habit::is_real(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>all, is_finite, real, is_empty, chars, is_ascii_alphanumeric</code>
- [L136](../../../native/hots-native-app/src/engine_lessons/habit.rs#L136) <code>pub fn Habit::lacks_a_place(&amp;self) -&gt; bool</code> A place on the ground it needs has not been shown yet. · Вызовы и конструкции <code>is_empty</code>
- [L145](../../../native/hots-native-app/src/engine_lessons/habit.rs#L145) <code>pub fn Habit::line(&amp;self) -&gt; String</code> The line of &#96;Command::Behave&#96;. · Вызовы и конструкции <code>join, extend, filter, is_empty</code>

## [native/hots-native-app/src/engine_lessons/library.rs](../../../native/hots-native-app/src/engine_lessons/library.rs)

The tab &quot;Сценарии&quot;: the user&#x27;s scenarios and training maps, how a new one is begun, and where files of others are taken in.

Типы и модули <code>Part, Wish, New, Library</code>

- [L66](../../../native/hots-native-app/src/engine_lessons/library.rs#L66) <code>fn Library::look(&amp;mut self)</code> Вызовы и конструкции <code>is_none_or, elapsed, from_secs, all, all_in, maps_folder</code>
- [L72](../../../native/hots-native-app/src/engine_lessons/library.rs#L72) <code>fn Library::say(&amp;mut self, what: impl Into&lt;String&gt;, good: bool)</code> Вызовы и конструкции <code>now</code>
- [L76](../../../native/hots-native-app/src/engine_lessons/library.rs#L76) <code>fn Library::take_in(&amp;mut self, files: &amp;[PathBuf])</code> Вызовы и конструкции <code>read_to_string, map_err, to_string, read, keep, say</code>
- [L85](../../../native/hots-native-app/src/engine_lessons/library.rs#L85) <code>pub fn Library::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>is_some</code>
- [L89](../../../native/hots-native-app/src/engine_lessons/library.rs#L89) <code>fn maps_folder() -&gt; PathBuf</code> Вызовы и конструкции <code>portable_state_root, join</code>
- [L94](../../../native/hots-native-app/src/engine_lessons/library.rs#L94) <code>pub fn go_on(app: &amp;mut NativeApp)</code> Every picture, whatever page is shown. · Вызовы и конструкции <code>is_none, has_failed, say, Opening, take, Scenario</code>
- [L135](../../../native/hots-native-app/src/engine_lessons/library.rs#L135) <code>pub fn page(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>palette_of, take, look, try_recv, take_in, input</code>
- [L174](../../../native/hots-native-app/src/engine_lessons/library.rs#L174) <code>fn head(ui: &amp;mut egui::Ui, app: &amp;NativeApp, library: &amp;mut Library, p: &amp;Palette)</code> Вызовы и конструкции <code>add_space, horizontal, label, semibold, color, let</code>
- [L210](../../../native/hots-native-app/src/engine_lessons/library.rs#L210) <code>fn grid(ui: &amp;mut egui::Ui, count: usize, mut one: impl FnMut(&amp;mut egui::Ui, usize))</code> Cards side by side, as many as there is room for. · Вызовы и конструкции <code>available_width, max, clamp, min, chunks, horizontal</code>
- [L225](../../../native/hots-native-app/src/engine_lessons/library.rs#L225) <code>fn empty(ui: &amp;mut egui::Ui, p: &amp;Palette, icon: &amp;str, title: &amp;str, text: &amp;str)</code> Вызовы и конструкции <code>add_space, available_height, max, vertical_centered, label, size</code>
- [L234](../../../native/hots-native-app/src/engine_lessons/library.rs#L234) <code>pub fn ground_name(ground: &amp;str) -&gt; String</code> Вызовы и конструкции <code>is_the_arena, field, map_or_else</code>
- [L241](../../../native/hots-native-app/src/engine_lessons/library.rs#L241) <code>fn frame(ui: &amp;mut egui::Ui, p: &amp;Palette, ground: &amp;str) -&gt; (Rect, Rect)</code> The frame of a card with its band of colour; what is inside comes below. · Вызовы и конструкции <code>tinted, bytes, fold, wrapping_mul, wrapping_add</code>
- [L245](../../../native/hots-native-app/src/engine_lessons/library.rs#L245) <code>fn tinted(ui: &amp;mut egui::Ui, p: &amp;Palette, hue: u32) -&gt; (Rect, Rect)</code> Вызовы и конструкции <code>let, allocate_exact_size, available_width, hover, painter, rect</code>
- [L256](../../../native/hots-native-app/src/engine_lessons/library.rs#L256) <code>fn result(ui: &amp;mut egui::Ui, p: &amp;Palette, library: &amp;Library, name: &amp;str)</code> How often it was tried. · Вызовы и конструкции <code>copied, unwrap_or_default, map_or, label, size, color</code>
- [L266](../../../native/hots-native-app/src/engine_lessons/library.rs#L266) <code>fn chosen(app: &amp;NativeApp, library: &amp;Library, id: &amp;str, first: &amp;str) -&gt; String</code> The hero chosen for this one, as the game&#x27;s data calls him. · Вызовы и конструкции <code>hero_of, cloned, unwrap_or_else, trim_start_matches</code>
- [L271](../../../native/hots-native-app/src/engine_lessons/library.rs#L271) <code>fn levels(ui: &amp;mut egui::Ui, p: &amp;Palette, library: &amp;mut Library, one: &amp;&#x27;static Training)</code> The four levels as buttons in a row, each with the medal it has; the chosen one is filled. · Вызовы и конструкции <code>result_of, copied, unwrap_or_default, find, done, unwrap_or</code>
- [L311](../../../native/hots-native-app/src/engine_lessons/library.rs#L311) <code>fn hero_choice(ui: &amp;mut egui::Ui, app: &amp;NativeApp, library: &amp;mut Library, id: &amp;&#x27;static str, hero: &amp;str, first: &amp;[&amp;str])</code> Вызовы и конструкции <code>from_id_salt, width, height, selected_text, hero_name, show_ui</code>
- [L329](../../../native/hots-native-app/src/engine_lessons/library.rs#L329) <code>fn all_trainings(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, library: &amp;mut Library, p: &amp;Palette)</code> The trainings by role: what one plays is chosen above, every role has its part of the page. · Вызовы и конструкции <code>filter, fold, result_of, is_some_and, count, done</code>
- [L383](../../../native/hots-native-app/src/engine_lessons/library.rs#L383) <code>fn training(ui: &amp;mut egui::Ui, app: &amp;NativeApp, library: &amp;mut Library, p: &amp;Palette, one: &amp;&#x27;static Training)</code> Вызовы и конструкции <code>chosen, without_its_land, let, find, map_or, hue</code>
- [L413](../../../native/hots-native-app/src/engine_lessons/library.rs#L413) <code>fn ready(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, library: &amp;mut Library, p: &amp;Palette)</code> The older ones on the client&#x27;s maps, with any hero. · Вызовы и конструкции <code>trim, to_lowercase, filter, is_empty, contains, is_some_and</code>
- [L453](../../../native/hots-native-app/src/engine_lessons/library.rs#L453) <code>fn situations(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, library: &amp;mut Library, p: &amp;Palette)</code> Вызовы и конструкции <code>trim, to_lowercase, filter, is_empty, is_ok_and, ground_name</code>
- [L520](../../../native/hots-native-app/src/engine_lessons/library.rs#L520) <code>fn broken(ui: &amp;mut egui::Ui, p: &amp;Palette, library: &amp;mut Library, file: &amp;Path, why: &amp;str)</code> Вызовы и конструкции <code>let, frame, painter, text, center, proportional</code>
- [L530](../../../native/hots-native-app/src/engine_lessons/library.rs#L530) <code>fn index_of(app: &amp;NativeApp, id: &amp;str) -&gt; usize</code> Вызовы и конструкции <code>unit_of, index_by_unit_type, unwrap_or_else, index_by_id</code>
- [L538](../../../native/hots-native-app/src/engine_lessons/library.rs#L538) <code>fn hero_name(app: &amp;NativeApp, id: &amp;str) -&gt; String</code> Вызовы и конструкции <code>hero, index_of, map_or_else</code>
- [L542](../../../native/hots-native-app/src/engine_lessons/library.rs#L542) <code>fn faces(ui: &amp;egui::Ui, app: &amp;NativeApp, what: &amp;Scenario, band: Rect, p: &amp;Palette)</code> Who is there, the pupil&#x27;s side on the left. · Вызовы и конструкции <code>let, who, into_iter, partition, enumerate, take</code>
- [L560](../../../native/hots-native-app/src/engine_lessons/library.rs#L560) <code>fn maps(ui: &amp;mut egui::Ui, library: &amp;mut Library, p: &amp;Palette)</code> Вызовы и конструкции <code>trim, to_lowercase, filter, is_empty, ground_name, contains</code>
- [L604](../../../native/hots-native-app/src/engine_lessons/library.rs#L604) <code>fn dialog(context: &amp;egui::Context, id: &amp;str, title: &amp;str, inside: impl FnOnce(&amp;mut egui::Ui) -&gt; bool) -&gt; bool</code> Вызовы и конструкции <code>popup, style, inner_margin, same, frame, show</code>
- [L618](../../../native/hots-native-app/src/engine_lessons/library.rs#L618) <code>fn grounds(ui: &amp;mut egui::Ui, id: &amp;str, ground: &amp;mut String)</code> Вызовы и конструкции <code>from_id_salt, width, height, selected_text, ground_name, show_ui</code>
- [L629](../../../native/hots-native-app/src/engine_lessons/library.rs#L629) <code>fn new_scenario(context: &amp;egui::Context, app: &amp;mut NativeApp, library: &amp;mut Library)</code> Where a scenario may come from. · Вызовы и конструкции <code>take, filter, is_some_and, dialog, pal, label</code>
- [L698](../../../native/hots-native-app/src/engine_lessons/library.rs#L698) <code>fn new_map(context: &amp;egui::Context, library: &amp;mut Library)</code> Вызовы и конструкции <code>take, dialog, add, singleline, hint_text, desired_width</code>
- [L717](../../../native/hots-native-app/src/engine_lessons/library.rs#L717) <code>fn in_doubt(context: &amp;egui::Context, library: &amp;mut Library)</code> Вызовы и конструкции <code>take, let, dialog, label, horizontal, button</code>
- [L734](../../../native/hots-native-app/src/engine_lessons/library.rs#L734) <code>fn ask_to_delete(context: &amp;egui::Context, library: &amp;mut Library)</code> Вызовы и конструкции <code>take, find, map_or_else, file_name, unwrap_or_default, to_string_lossy</code>
- [L756](../../../native/hots-native-app/src/engine_lessons/library.rs#L756) <code>pub fn automation(app: &amp;mut NativeApp, line: &amp;str) -&gt; Result&lt;(), String&gt;</code> scenarios [part situations&#124;maps &#124; new &#124; newmap NAME &#124; close &#124; begin GROUND &#124; map NAME &#124; create MAP &#124; open MAP &#124; here &#124; take FILE] · Вызовы и конструкции <code>split_whitespace, join, Scenario, all_in, maps_folder, into_iter</code>

## [native/hots-native-app/src/engine_lessons/missions.rs](../../../native/hots-native-app/src/engine_lessons/missions.rs)

Missions that are there from the beginning: whole trainings of the page, and the ready-made ones the builder puts into a scenario. The enemies are

Типы и модули <code>Sort, Ready, tests</code>

- [L11](../../../native/hots-native-app/src/engine_lessons/missions.rs#L11) <code>fn shot(at: [f32; 2], distance: f64, text: impl Into&lt;String&gt;, stays: f64) -&gt; Shot</code>
- [L16](../../../native/hots-native-app/src/engine_lessons/missions.rs#L16) <code>pub fn scene_of(mission: &amp;Mission, you: u8, hero: impl Fn(u8) -&gt; Option&lt;([f32; 2], String)&gt;) -&gt; Vec&lt;Shot&gt;</code> The scene that shows a mission by itself: where the danger comes from, where one has to go, and the pupil at the end. &#96;hero&#96; tells where one stands and what he is called. · Вызовы и конструкции <code>hero, map_or_else, find_map, let, contains, brought</code>
- [L69](../../../native/hots-native-app/src/engine_lessons/missions.rs#L69) <code>fn at_once(does: Does) -&gt; Step</code>
- [L72](../../../native/hots-native-app/src/engine_lessons/missions.rs#L72) <code>fn after(seconds: f32, does: Does) -&gt; Step</code>
- [L76](../../../native/hots-native-app/src/engine_lessons/missions.rs#L76) <code>pub fn of_a_sort(sort: Sort, you: u8, you_at: [f32; 2], enemies: &amp;[u8]) -&gt; Mission</code> One of a sort for these heroes. What only the ground can tell (a zone, a place) is left open: the builder asks for it. · Вызовы и конструкции <code>take, at_once, hunt, clamp, cos, sin</code>
- [L117](../../../native/hots-native-app/src/engine_lessons/missions.rs#L117) <code>pub fn Ready::scenario(&amp;self, hero: &amp;str) -&gt; Scenario</code> Вызовы и конструкции <code>iter_mut, for_each</code>
- [L125](../../../native/hots-native-app/src/engine_lessons/missions.rs#L125) <code>fn stand(player: u8, hero: &amp;str, at: [f32; 2], facing: f32, level: u8) -&gt; [String; 3]</code> Вызовы и конструкции <code>line</code>
- [L133](../../../native/hots-native-app/src/engine_lessons/missions.rs#L133) <code>fn hunt(player: u8) -&gt; Does</code>
- [L137](../../../native/hots-native-app/src/engine_lessons/missions.rs#L137) <code>fn solo(hero: &amp;str) -&gt; Scenario</code> The lower lane of the river map: its gate of the blue fort stands at 122, 57, the paths of the wood come out at 145, 65 and at 148, 50. · Вызовы и конструкции <code>stand, concat, at_once, hunt</code>
- [L150](../../../native/hots-native-app/src/engine_lessons/missions.rs#L150) <code>fn chase(hero: &amp;str) -&gt; Scenario</code> Вызовы и конструкции <code>stand, concat, after, hunt, late</code>
- [L162](../../../native/hots-native-app/src/engine_lessons/missions.rs#L162) <code>fn ambush(hero: &amp;str) -&gt; Scenario</code> Вызовы и конструкции <code>stand, concat, at_once, after, hunt</code>
- [L178](../../../native/hots-native-app/src/engine_lessons/missions.rs#L178) <code>fn duel(hero: &amp;str) -&gt; Scenario</code> Вызовы и конструкции <code>stand, concat, at_once, hunt</code>
- [L189](../../../native/hots-native-app/src/engine_lessons/missions.rs#L189) <code>fn two(hero: &amp;str) -&gt; Scenario</code> Вызовы и конструкции <code>stand, concat, at_once, hunt</code>
- [L202](../../../native/hots-native-app/src/engine_lessons/missions.rs#L202) <code>fn the_ready_ones_are_whole()</code> Вызовы и конструкции <code>scenario, lacks, read, write, heroes, contains</code>

## [native/hots-native-app/src/engine_lessons/mod.rs](../../../native/hots-native-app/src/engine_lessons/mod.rs)

What helps to learn from a match, over the engine&#x27;s picture: to enter a recording (enter.rs), its mistakes (errors.rs), and more, each

Типы и модули <code>builder, choice, course, data, delay, drills, duel, enter, errors, facts, guards, habit, fields, library, missions, plan, plan_view, trainings, repeats, runs, scenario, story, talent, tape, tasks, timing, Lessons, Match, Sought, Going</code>

- [L79](../../../native/hots-native-app/src/engine_lessons/mod.rs#L79) <code>pub fn now(engine: &amp;Engine) -&gt; Option&lt;u32&gt;</code> A loop the match has reached: that of the picture shown. None while it goes to another one. · Вызовы и конструкции <code>is_none, is_some_and, picture_made, position, filter</code>
- [L84](../../../native/hots-native-app/src/engine_lessons/mod.rs#L84) <code>fn folder() -&gt; PathBuf</code> Where the lessons keep their files. · Вызовы и конструкции <code>local, join</code>
- [L88](../../../native/hots-native-app/src/engine_lessons/mod.rs#L88) <code>fn passing(engine: &amp;Engine, name: &amp;str) -&gt; PathBuf</code> A file for the engine to read or to write once, this client&#x27;s own as the file of its loops is. · Вызовы и конструкции <code>create_dir_all, folder, file_stem, unwrap_or_default, to_string_lossy, into_owned</code>
- [L94](../../../native/hots-native-app/src/engine_lessons/mod.rs#L94) <code>fn free(engine: &amp;Engine, stream: PathBuf) -&gt; PathBuf</code> The file of the loops, or one beside it when another client writes that one now. · Вызовы и конструкции <code>parent, file_name, is_some, write, create, truncate</code>
- [L116](../../../native/hots-native-app/src/engine_lessons/mod.rs#L116) <code>pub fn Lessons::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>file_name, to_string_lossy, report</code>
- [L123](../../../native/hots-native-app/src/engine_lessons/mod.rs#L123) <code>pub fn event(engine: &amp;mut Engine, event: &amp;Event)</code> What the engine has told, before the client itself takes it. · Вызовы и конструкции <code>let, take, opened, now, anew, is_some</code>
- [L144](../../../native/hots-native-app/src/engine_lessons/mod.rs#L144) <code>pub fn has_left_the_recording(engine: &amp;Engine) -&gt; bool</code> The match goes another way than it was recorded: what the recording knows of these loops is not so any more. · Вызовы и конструкции <code>is_some</code>
- [L148](../../../native/hots-native-app/src/engine_lessons/mod.rs#L148) <code>pub fn is_busy(engine: &amp;Engine) -&gt; bool</code> Something goes on that takes the match to other loops or gives orders by itself. · Вызовы и конструкции <code>is_some, is_busy</code>
- [L152](../../../native/hots-native-app/src/engine_lessons/mod.rs#L152) <code>pub fn rest(engine: &amp;mut Engine)</code> All of it is over: a match played with others has one time for all. · Вызовы и конструкции <code>only, clear</code>
- [L167](../../../native/hots-native-app/src/engine_lessons/mod.rs#L167) <code>pub fn show_moment(engine: &amp;mut Engine, at: u32, place: Option&lt;[f32; 2]&gt;, player: Option&lt;u8&gt;, sought: &amp;mut Sought) -&gt; bool</code> A moment of the open recording (analysis): the match stands there, or one plays &#96;player&#96; from there on. It is asked again until it is done (true). A recording that has just opened begins to play by itself and may go on past the moment: then it is sent there once more. · Вызовы и конструкции <code>from_millis, now, get_or_insert_with, elapsed, back, send</code>
- [L196](../../../native/hots-native-app/src/engine_lessons/mod.rs#L196) <code>pub fn on_its_way(engine: &amp;mut Engine, command: Command) -&gt; Option&lt;Command&gt;</code> A command on its way to the engine; None: it is kept here and goes later. · Вызовы и конструкции <code>free, is_some, Speed, Size, Camera, Panels</code>
- [L216](../../../native/hots-native-app/src/engine_lessons/mod.rs#L216) <code>pub fn go_on(engine: &amp;mut Engine)</code> Once a picture of the client&#x27;s, as long as a match runs. · Вызовы и конструкции <code>picture_made, is_none, go_on, is_busy, now, is_some</code>
- [L243](../../../native/hots-native-app/src/engine_lessons/mod.rs#L243) <code>pub fn in_the_picture(ui: &amp;mut egui::Ui, response: &amp;egui::Response, engine: &amp;mut Engine, whole: Rect, size: Vec2) -&gt; bool</code> Over the engine&#x27;s picture, which lies at &#96;whole&#96; with &#96;size&#96; pixels. True: the pointer is taken, the world does not hear of it. · Вызовы и конструкции <code>in_the_picture</code>
- [L253](../../../native/hots-native-app/src/engine_lessons/mod.rs#L253) <code>pub fn on_the_way(ui: &amp;mut egui::Ui, engine: &amp;mut Engine, rect: Rect)</code> Over the way through the match in the strip below: &#96;rect&#96; is the whole of &#96;loops&#96;. · Вызовы и конструкции <code>on_the_way</code>
- [L260](../../../native/hots-native-app/src/engine_lessons/mod.rs#L260) <code>pub fn buttons(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> Beside the other buttons of the strip, from right to left. · Вызовы и конструкции <code>icon_button, menu, width, show, menu_item, clicked</code>
- [L291](../../../native/hots-native-app/src/engine_lessons/mod.rs#L291) <code>pub fn windows(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>is_some_and, any, hero, let, window</code>
- [L315](../../../native/hots-native-app/src/engine_lessons/mod.rs#L315) <code>fn done(engine: &amp;mut Engine, runs: runs::Runs)</code> The ways through the match are over; the match goes back to where it stood. · Вызовы и конструкции <code>done, stood</code>
- [L326](../../../native/hots-native-app/src/engine_lessons/mod.rs#L326) <code>fn faces(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, chosen: &amp;mut u8, by_ai: Option&lt;&amp;mut [bool; 11]&gt;)</code> The faces of the match&#x27;s heroes, one side under the other; a press chooses. &#96;by_ai&#96;: under each of the others who leads it. · Вызовы и конструкции <code>faces_of</code>
- [L329](../../../native/hots-native-app/src/engine_lessons/mod.rs#L329) <code>fn faces_of(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, chosen: &amp;mut u8, mut by_ai: Option&lt;&amp;mut [bool; 11]&gt;, sides: &amp;[std::ops::RangeInclusive&lt;u8&gt;])</code> Вызовы и конструкции <code>pal, cloned, horizontal, spacing_mut, picture, ctx</code>
- [L363](../../../native/hots-native-app/src/engine_lessons/mod.rs#L363) <code>fn pair(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, me: &amp;mut u8, enemy: &amp;mut u8)</code> Two of the heroes: one&#x27;s own, and one of the other side. · Вызовы и конструкции <code>pal, label, semibold, color, push_id, faces</code>
- [L383](../../../native/hots-native-app/src/engine_lessons/mod.rs#L383) <code>fn only(engine: &amp;mut Engine, one: Option&lt;Going&gt;)</code> One of them at a time: what else was going on is over. · Вызовы и конструкции <code>rest, show_goal, stop</code>
- [L397](../../../native/hots-native-app/src/engine_lessons/mod.rs#L397) <code>pub fn time(engine: &amp;Engine, at: u32) -&gt; String</code> A loop in the game&#x27;s own time; before the gates open it is below 0. · Вызовы и конструкции <code>unwrap_or, abs</code>
- [L407](../../../native/hots-native-app/src/engine_lessons/mod.rs#L407) <code>pub fn automation(engine: &amp;mut Engine, line: &amp;str) -&gt; Result&lt;(), String&gt;</code> &#96;engine lesson ...&#96; of TANK_FIELD_AUTOMATION. later &lt;line&gt; &#124; seek &lt;loop&gt; &#124; enter &lt;player&gt; ai [difficulty]&#124;recording &#124; enter window &#124; back · Вызовы и конструкции <code>split_whitespace, send, Seek, parse, map_err, push_back</code>
