# Окна клиента, управление, сцена и разбор матчей

[Все разделы](README.md)

## [native/hots-native-app/src/map_editor/lining.rs](../../../native/hots-native-app/src/map_editor/lining.rs)

Roads and rivers: lines drawn point by point, that can be moved as long as the map lives. They lie over the ground and the hand&#x27;s own work

Типы и модули <code>Kind, Source, Told, Pull, Hand, Lining, Places</code>

- [L34](../../../native/hots-native-app/src/map_editor/lining.rs#L34) <code>fn Kind::course(self) -&gt; Option&lt;Course&gt;</code>
- [L42](../../../native/hots-native-app/src/map_editor/lining.rs#L42) <code>fn name_of(course: Course) -&gt; &amp;&#x27;static str</code>
- [L60](../../../native/hots-native-app/src/map_editor/lining.rs#L60) <code>fn bare(area: &amp;Area) -&gt; Area</code> Only what makes the ground.
- [L65](../../../native/hots-native-app/src/map_editor/lining.rs#L65) <code>pub fn Source::of(project: &amp;Project) -&gt; Self</code> Вызовы и конструкции <code>relief, paint, lines, areas, bare, filter</code>
- [L68](../../../native/hots-native-app/src/map_editor/lining.rs#L68) <code>pub fn Source::is_plain(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_empty, is_none, trim</code>
- [L99](../../../native/hots-native-app/src/map_editor/lining.rs#L99) <code>fn Hand::default() -&gt; Self</code>
- [L105](../../../native/hots-native-app/src/map_editor/lining.rs#L105) <code>pub fn Hand::is_down(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_some</code>
- [L132](../../../native/hots-native-app/src/map_editor/lining.rs#L132) <code>pub fn Places::of(editor: &amp;Editor) -&gt; Self</code> Вызовы и конструкции <code>things, filter_map, Camp, real, flat_map, into_iter</code>
- [L138](../../../native/hots-native-app/src/map_editor/lining.rs#L138) <code>pub fn Places::is_open(&amp;self, at: At, radius: f64) -&gt; bool</code> Вызовы и конструкции <code>real, min, floor, minus, hypot, contains</code>
- [L152](../../../native/hots-native-app/src/map_editor/lining.rs#L152) <code>pub(super) fn layer_in(names: &amp;[String], set: usize, name: &amp;str) -&gt; Option&lt;u8&gt;</code> The layer a texture is in a set of the map&#x27;s list. · Вызовы и конструкции <code>skip, take, position, eq_ignore_ascii_case</code>
- [L156](../../../native/hots-native-app/src/map_editor/lining.rs#L156) <code>pub(super) fn level_in([wide, high]: [i32; 2], levels: &amp;[u8], x: i32, y: i32) -&gt; Option&lt;u8&gt;</code> Which of the heights of the cliffs a corner of the map stands on. · Вызовы и конструкции <code>contains, then</code>
- [L159](../../../native/hots-native-app/src/map_editor/lining.rs#L159) <code>fn cast_of(project: &amp;Project, members: &amp;[Member]) -&gt; Result&lt;Cast, String&gt;</code> Вызовы и конструкции <code>read, let, heights, levels, names_in, paint</code>
- [L168](../../../native/hots-native-app/src/map_editor/lining.rs#L168) <code>pub(super) fn lay(project: &amp;Project, cast: &amp;Cast, members: &amp;mut Vec&lt;Member&gt;) -&gt; Result&lt;(), String&gt;</code> The heights of the ground, where one can walk and what hides one from another, in a map&#x27;s members. · Вызовы и конструкции <code>pass, reshape, height, is_some, blind, all</code>
- [L192](../../../native/hots-native-app/src/map_editor/lining.rs#L192) <code>pub(super) fn shape_of(project: &amp;Project, told: Told) -&gt; Option&lt;crate::engine_training::Shape&gt;</code> What makes the project&#x27;s ground of a map&#x27;s members, None: it is the map&#x27;s own. · Вызовы и конструкции <code>is_plain, is_none, cast_of, lay, new_entries, repaint</code>
- [L229](../../../native/hots-native-app/src/map_editor/lining.rs#L229) <code>pub(super) fn Editor::look_at_the_draft(&amp;mut self)</code> After every change of the ground&#x27;s work: what the map will be, and whether it is that already. · Вызовы и конструкции <code>is_empty, levels_of, level_in, plain, is_known, ground_paint</code>
- [L261](../../../native/hots-native-app/src/map_editor/lining.rs#L261) <code>pub(super) fn Editor::grow(&amp;mut self)</code> What grows in the areas is made again: after every change of the areas, of the lines and of what stands there. · Вызовы и конструкции <code>let, areas, next, is_some, all_things, count</code>
- [L276](../../../native/hots-native-app/src/map_editor/lining.rs#L276) <code>pub(super) fn Editor::look_soon(&amp;mut self)</code> The same while a line is dragged: not more often than the pictures can take it. · Вызовы и конструкции <code>go_on_with_the_lines</code>
- [L280](../../../native/hots-native-app/src/map_editor/lining.rs#L280) <code>pub(super) fn Editor::go_on_with_the_lines(&amp;mut self)</code> Вызовы и конструкции <code>is_none_or, elapsed, is_known, look_at_the_draft</code>
- [L287](../../../native/hots-native-app/src/map_editor/lining.rs#L287) <code>pub(super) fn Editor::wait_for_the_land(&amp;mut self)</code> The map is another one: everything about the last one is forgotten.
- [L291](../../../native/hots-native-app/src/map_editor/lining.rs#L291) <code>pub(super) fn Editor::is_under_a_line(&amp;self, at: At, radius: f64) -&gt; bool</code> A place of the map that a line covers. · Вызовы и конструкции <code>is_covered</code>
- [L296](../../../native/hots-native-app/src/map_editor/lining.rs#L296) <code>pub(super) fn Editor::tell_of_the_line(&amp;mut self, at: At)</code> A brush begins where a line lies: what it does is seen only when the line is gone from there. · Вызовы и конструкции <code>is_under_a_line, say</code>
- [L303](../../../native/hots-native-app/src/map_editor/lining.rs#L303) <code>fn Editor::usual(&amp;mut self, stuffs: &amp;[&amp;str]) -&gt; String</code> The texture a new one gets: the first of the map&#x27;s list that is made of what such a line is. · Вызовы и конструкции <code>slots, find, find_map, or_else, texture_in_hand, unwrap_or_default</code>
- [L309](../../../native/hots-native-app/src/map_editor/lining.rs#L309) <code>pub(super) fn Editor::sample(&amp;mut self) -&gt; Option&lt;Line&gt;</code> How the next line of the kind in hand will be; its textures are of this map&#x27;s list. · Вызовы и конструкции <code>course, slots, into_iter, is_empty, any, eq_ignore_ascii_case</code>
- [L326](../../../native/hots-native-app/src/map_editor/lining.rs#L326) <code>pub(super) fn Editor::line_in_hand(&amp;mut self) -&gt; Option&lt;Line&gt;</code> What the panel shows and changes: the chosen line, or how the next one will be. · Вызовы и конструкции <code>line, sample</code>
- [L333](../../../native/hots-native-app/src/map_editor/lining.rs#L333) <code>pub(super) fn Editor::tune(&amp;mut self, new: Line, is_held: bool)</code> The panel has changed it. &#96;is_held&#96;: a slider is still being drawn; all of that is one step. · Вызовы и конструкции <code>line, cloned, get_or_insert, bend, look_soon, tuned</code>
- [L354](../../../native/hots-native-app/src/map_editor/lining.rs#L354) <code>fn Editor::tuned(&amp;mut self)</code> Вызовы и конструкции <code>take, name_of, bent, look_at_the_draft, touched</code>
- [L364](../../../native/hots-native-app/src/map_editor/lining.rs#L364) <code>pub(super) fn Editor::drop_the_line(&amp;mut self)</code> What is being drawn or dragged has not been. · Вызовы и конструкции <code>tuned, take, bend, look_at_the_draft</code>
- [L372](../../../native/hots-native-app/src/map_editor/lining.rs#L372) <code>fn Editor::bent(&amp;mut self, id: Id, was: Option&lt;Line&gt;, name: &amp;str)</code> Вызовы и конструкции <code>bent, touched, look_at_the_draft, is_some_and, line, is_none</code>
- [L381](../../../native/hots-native-app/src/map_editor/lining.rs#L381) <code>fn Editor::end_the_line(&amp;mut self)</code> Вызовы и конструкции <code>take, dedup, say, add_line</code>
- [L390](../../../native/hots-native-app/src/map_editor/lining.rs#L390) <code>fn Editor::add_line(&amp;mut self, line: Line)</code> Вызовы и конструкции <code>let, new_line, bent, name_of, ground_paint, is_empty</code>
- [L404](../../../native/hots-native-app/src/map_editor/lining.rs#L404) <code>pub(super) fn Editor::remove_line(&amp;mut self)</code> Вызовы и конструкции <code>take, drop_the_line, line, cloned, map_or, name_of</code>
- [L413](../../../native/hots-native-app/src/map_editor/lining.rs#L413) <code>pub(super) fn Editor::bake_line(&amp;mut self)</code> The road becomes paint and ground one can work on by hand; it cannot be moved any more. · Вызовы и конструкции <code>drop_the_line, let, ground_paint, is_known, names_in, paint</code>
- [L427](../../../native/hots-native-app/src/map_editor/lining.rs#L427) <code>fn Editor::shift_line(&amp;mut self, by: At)</code> Вызовы и конструкции <code>line, bend, moved, name_of, to_lowercase, bent</code>
- [L436](../../../native/hots-native-app/src/map_editor/lining.rs#L436) <code>fn Editor::line_at(&amp;self, at: At) -&gt; Option&lt;(Id, bool)&gt;</code> The line at a place, and whether that is its other side. · Вызовы и конструкции <code>is_away, filter, real, lines, flat_map, then</code>
- [L450](../../../native/hots-native-app/src/map_editor/lining.rs#L450) <code>fn Editor::point_at(&amp;self, eye: &amp;Eye, at: Pos2) -&gt; Option&lt;(usize, bool)&gt;</code> The point of the chosen line under the pointer. · Вызовы и конструкции <code>line, real, draft, distance, enumerate, filter_map</code>
- [L462](../../../native/hots-native-app/src/map_editor/lining.rs#L462) <code>pub(super) fn Editor::line_on(&amp;mut self, ui: &amp;egui::Ui, response: &amp;egui::Response, engine: &amp;Engine, whole: Rect, elsewhere: bool)</code> The pointer while lines are drawn. · Вызовы и конструкции <code>cameras, let, input, primary_pressed, secondary_pressed, primary_down</code>
- [L518](../../../native/hots-native-app/src/map_editor/lining.rs#L518) <code>fn Editor::press_line(&amp;mut self, eye: &amp;Eye, screen: Pos2, free: At, at: At)</code> Вызовы и конструкции <code>last, is_some_and, minus, real, hypot, end_the_line</code>
- [L539](../../../native/hots-native-app/src/map_editor/lining.rs#L539) <code>fn Editor::new_point(&amp;mut self, eye: &amp;Eye, screen: Option&lt;Pos2&gt;, at: At)</code> Вызовы и конструкции <code>is_none_or, point_at, is_some, line_at, line, cloned</code>
- [L554](../../../native/hots-native-app/src/map_editor/lining.rs#L554) <code>pub(super) fn Editor::line_key(&amp;mut self, key: egui::Key, shift: bool) -&gt; bool</code> The keys of the lines. False: it is not one of them. · Вызовы и конструкции <code>real, is_some, end_the_line, as_mut, is_some_and, pop</code>
- [L587](../../../native/hots-native-app/src/map_editor/lining.rs#L587) <code>pub(super) fn Editor::line_marks(&amp;self) -&gt; (Vec&lt;(Vec&lt;[f32; 2]&gt;, f32)&gt;, Vec&lt;([f32; 2], bool)&gt;)</code> ---- on the picture The sides of the lines and the points of the one in hand. · Вызовы и конструкции <code>let, real, way, saturating_sub, min, hypot</code>
- [L624](../../../native/hots-native-app/src/map_editor/lining.rs#L624) <code>pub(super) fn Editor::paint_the_water(&amp;self, painter: &amp;Painter, eye: &amp;Eye, is_free: &amp;dyn Fn(Pos2) -&gt; bool)</code> The water that is not built yet, as a sheet over the draft of its bed. · Вызовы и конструкции <code>clip_rect, expand, any, contains, real, find</code>
- [L654](../../../native/hots-native-app/src/map_editor/lining.rs#L654) <code>pub(super) fn Editor::line_hint(&amp;self) -&gt; String</code> Вызовы и конструкции <code>find, map_or</code>
- [L662](../../../native/hots-native-app/src/map_editor/lining.rs#L662) <code>pub(super) fn Editor::lines_report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>differs, cells, filter, is_even, count, coats</code>
- [L675](../../../native/hots-native-app/src/map_editor/lining.rs#L675) <code>pub(super) fn Editor::line_told(&amp;mut self, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> ---- the automation &#96;engine editor line hand KIND &#124; road, river X Y X Y … &#124; set WHAT VALUE &#124; choose X Y &#124; point K X Y &#124; move DX DY &#124; remove &#124; bake &#124; same&#96; · Вызовы и конструкции <code>split_whitespace, skip, filter_map, parse, zip, ok_or</code>

## [native/hots-native-app/src/map_editor/mark_panel.rs](../../../native/hots-native-app/src/map_editor/mark_panel.rs)

Team starting points, lanes and mercenary camps.

- [L13](../../../native/hots-native-app/src/map_editor/mark_panel.rs#L13) <code>pub(super) fn Editor::mark_panel(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>spacing_mut, splat, is_none, heading, label, color</code>

## [native/hots-native-app/src/map_editor/marks.rs](../../../native/hots-native-app/src/map_editor/marks.rs)

Where the two sides of a map of one&#x27;s own begin: the cores and the heroes&#x27; starts, pulled over the ground. With them the sounds of places and the

Типы и модули <code>Which, Mark, Hand, Was</code>

- [L37](../../../native/hots-native-app/src/map_editor/marks.rs#L37) <code>pub fn Hand::is_down(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_some</code>
- [L43](../../../native/hots-native-app/src/map_editor/marks.rs#L43) <code>pub(super) fn Editor::all_marks(&amp;self) -&gt; Vec&lt;Mark&gt;</code> None: the ground is one of the game&#x27;s or of the client&#x27;s, and has its sides itself. · Вызовы и конструкции <code>find, map_or, enumerate, nobodys, Sound, name</code>
- [L54](../../../native/hots-native-app/src/map_editor/marks.rs#L54) <code>fn Editor::marked(&amp;self) -&gt; Was</code>
- [L57](../../../native/hots-native-app/src/map_editor/marks.rs#L57) <code>fn Editor::put_mark(&amp;mut self, which: Which, at: At)</code> Вызовы и конструкции <code>let, Sound, get_mut, View, square, real</code>
- [L91](../../../native/hots-native-app/src/map_editor/marks.rs#L91) <code>pub(super) fn Editor::drop_the_mark(&amp;mut self)</code> Вызовы и конструкции <code>take, look_at_the_draft</code>
- [L97](../../../native/hots-native-app/src/map_editor/marks.rs#L97) <code>fn Editor::end_the_mark(&amp;mut self)</code> Вызовы и конструкции <code>take, Sound, View, touched, sided, Core</code>
- [L109](../../../native/hots-native-app/src/map_editor/marks.rs#L109) <code>pub(super) fn Editor::mark_on(&amp;mut self, ui: &amp;egui::Ui, response: &amp;egui::Response, engine: &amp;Engine, whole: Rect, elsewhere: bool)</code> Вызовы и конструкции <code>cameras, let, input, primary_pressed, secondary_pressed, primary_down</code>
- [L151](../../../native/hots-native-app/src/map_editor/marks.rs#L151) <code>pub(super) fn Editor::mark_told(&amp;mut self, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> &#96;engine editor mark core&#124;start 0&#124;1 X Y&#96; · Вызовы и конструкции <code>split_whitespace, Core, Start, ok_or, marked, parse</code>

## [native/hots-native-app/src/map_editor/mod.rs](../../../native/hots-native-app/src/map_editor/mod.rs)

The map editor: a mode of the sandbox in the same window. The match stands still, the camera is free, a press puts, chooses and moves; the

Типы и модули <code>area_panel, areas, book, check, library, pictures, fresh, fresh_panel, gizmo, inspector, land, line_panel, lining, mark_panel, marks, overlay, palette, paint_panel, passing, pieces, scene_panel, own_ground, alive, layers, backdrop, painting, relief, relief_panel, shelf, strew_panel, strewing, sync, toolbar, through, tools, vary, duty, crew, solid, ready, film, guest, happens, rules_panel, whole, Side, Going, Camera, Editor</code>

- [L80](../../../native/hots-native-app/src/map_editor/mod.rs#L80) <code>pub fn Side::of(player: u8) -&gt; Self</code>
- [L88](../../../native/hots-native-app/src/map_editor/mod.rs#L88) <code>pub fn Side::troops(self) -&gt; u8</code> The player of its buildings and troops.
- [L95](../../../native/hots-native-app/src/map_editor/mod.rs#L95) <code>pub fn Side::heroes(self) -&gt; std::ops::RangeInclusive&lt;u8&gt;</code>
- [L113](../../../native/hots-native-app/src/map_editor/mod.rs#L113) <code>fn Camera::of(app: &amp;NativeApp) -&gt; Self</code> Вызовы и конструкции <code>Self</code>
- [L116](../../../native/hots-native-app/src/map_editor/mod.rs#L116) <code>fn Camera::back(self, app: &amp;mut NativeApp)</code>
- [L252](../../../native/hots-native-app/src/map_editor/mod.rs#L252) <code>fn Editor::default() -&gt; Self</code> Вызовы и конструкции <code>now</code>
- [L265](../../../native/hots-native-app/src/map_editor/mod.rs#L265) <code>pub fn is_on(engine: &amp;Engine) -&gt; bool</code> The screen is the editor&#x27;s, also while the map is tried.
- [L269](../../../native/hots-native-app/src/map_editor/mod.rs#L269) <code>pub fn is_editing(engine: &amp;Engine) -&gt; bool</code> ... and the match stands still: presses and keys are the editor&#x27;s.
- [L272](../../../native/hots-native-app/src/map_editor/mod.rs#L272) <code>pub fn screen_is_its(app: &amp;NativeApp) -&gt; bool</code> Вызовы и конструкции <code>is_some_and, is_editing</code>
- [L276](../../../native/hots-native-app/src/map_editor/mod.rs#L276) <code>pub fn hidden(engine: &amp;Engine) -&gt; impl Iterator&lt;Item = String&gt;</code> What of the game&#x27;s own interface is not to be seen while the map is edited: everything but the minimap and the bars of life; in its film the minimap neither. · Вызовы и конструкции <code>is_some, is_filmed, is_editing, chain, then_some</code>
- [L293](../../../native/hots-native-app/src/map_editor/mod.rs#L293) <code>fn obstacle(engine: &amp;Engine) -&gt; Option&lt;&amp;&#x27;static str&gt;</code> Why it cannot be edited here. · Вызовы и конструкции <code>is_in, field_of, is_none</code>
- [L303](../../../native/hots-native-app/src/map_editor/mod.rs#L303) <code>pub fn button(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> In the row under the picture. · Вызовы и конструкции <code>obstacle, unwrap_or, icon_button, is_none, clicked</code>
- [L312](../../../native/hots-native-app/src/map_editor/mod.rs#L312) <code>pub fn wants_a_map(app: &amp;mut NativeApp)</code> The editor on whatever map the user opens next. · Вызовы и конструкции <code>open_start</code>
- [L320](../../../native/hots-native-app/src/map_editor/mod.rs#L320) <code>pub fn begin_on(engine: &amp;mut Engine, slug: &amp;str, name: &amp;str) -&gt; Result&lt;(), String&gt;</code> A new map of this name on one of the game&#x27;s grounds; the editor comes with it. · Вызовы и конструкции <code>with, take, start_field</code>
- [L329](../../../native/hots-native-app/src/map_editor/mod.rs#L329) <code>pub fn open_map(engine: &amp;mut Engine, folder: PathBuf)</code> One of the user&#x27;s maps, whatever is open now. · Вызовы и конструкции <code>with, open</code>
- [L333](../../../native/hots-native-app/src/map_editor/mod.rs#L333) <code>pub fn shape_of(project: &amp;Project) -&gt; Option&lt;crate::engine_training::Shape&gt;</code> What makes the project&#x27;s ground of the members of the map it lies on, None: it is the map&#x27;s own. · Вызовы и конструкции <code>shape_of</code>
- [L337](../../../native/hots-native-app/src/map_editor/mod.rs#L337) <code>pub fn on_the_field(engine: &amp;Engine) -&gt; Option&lt;&amp;Project&gt;</code> The map the open match is one of, while it is edited or tried. · Вызовы и конструкции <code>is_empty, then_some</code>
- [L343](../../../native/hots-native-app/src/map_editor/mod.rs#L343) <code>pub fn folder_of(engine: &amp;mut Engine) -&gt; Option&lt;PathBuf&gt;</code> Where the map in the editor is kept; it is written down before. None: nothing has been put on it yet. · Вызовы и конструкции <code>with, write_now, filter</code>
- [L351](../../../native/hots-native-app/src/map_editor/mod.rs#L351) <code>fn with&lt;R&gt;(engine: &amp;mut Engine, what: impl FnOnce(&amp;mut Editor, &amp;mut Engine) -&gt; R) -&gt; R</code> The editor taken out of the engine: both are needed at once. · Вызовы и конструкции <code>take, is_some, what, is_editing, send_panels</code>
- [L362](../../../native/hots-native-app/src/map_editor/mod.rs#L362) <code>pub fn event(engine: &amp;mut Engine, event: &amp;Event)</code> Вызовы и конструкции <code>field_of, as_deref, as_str, forget_the_match, take, filter</code>
- [L383](../../../native/hots-native-app/src/map_editor/mod.rs#L383) <code>pub fn raw_keys(engine: &amp;mut Engine, raw: &amp;mut egui::RawInput)</code> Before egui sees them: Tab would go to the next field of a panel. · Вызовы и конструкции <code>retain</code>
- [L391](../../../native/hots-native-app/src/map_editor/mod.rs#L391) <code>pub fn begin(ui: &amp;egui::Ui, app: &amp;mut NativeApp)</code> Every picture, before the camera and the pointer: the keys, the ways in and out, the work with the engine. · Вызовы и конструкции <code>take, with, ways, is_none, catalog_keys, keys</code>
- [L417](../../../native/hots-native-app/src/map_editor/mod.rs#L417) <code>pub fn in_the_picture(ui: &amp;egui::Ui, response: &amp;egui::Response, engine: &amp;mut Engine, whole: Rect, size: Vec2, elsewhere: bool) -&gt; bool</code> In the engine&#x27;s picture. True: the press is not the match&#x27;s. · Вызовы и конструкции <code>with, is_some, film_over, intersect, words_over, seen</code>
- [L443](../../../native/hots-native-app/src/map_editor/mod.rs#L443) <code>pub fn bounds(engine: &amp;Engine) -&gt; Option&lt;[f32; 4]&gt;</code> Where the camera is while the film of a map is shown. The square the camera stays in while the map is played: left, bottom, right, top. · Вызовы и конструкции <code>view_bounds, filter</code>
- [L448](../../../native/hots-native-app/src/map_editor/mod.rs#L448) <code>pub fn filmed(engine: &amp;mut Engine) -&gt; Option&lt;hots_play::play::surface::camera::View&gt;</code> Вызовы и конструкции <code>with, filmed</code>
- [L453](../../../native/hots-native-app/src/map_editor/mod.rs#L453) <code>pub fn panels(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> In the place of the two teams. · Вызовы и конструкции <code>palette_of, with, palette, inspector, maps_window, fresh_window</code>
- [L468](../../../native/hots-native-app/src/map_editor/mod.rs#L468) <code>pub fn status(ui: &amp;mut egui::Ui, engine: &amp;mut Engine)</code> Вызовы и конструкции <code>with, status_line</code>
- [L471](../../../native/hots-native-app/src/map_editor/mod.rs#L471) <code>pub fn report(engine: &amp;Engine) -&gt; serde_json::Value</code> Вызовы и конструкции <code>things, name, real, degrees, unit, seen</code>
- [L495](../../../native/hots-native-app/src/map_editor/mod.rs#L495) <code>fn look_down(app: &amp;mut NativeApp)</code> The free camera as an editor needs it at first: the map&#x27;s sides along the picture&#x27;s. · Вызовы и конструкции <code>set_camera_mode</code>
- [L499](../../../native/hots-native-app/src/map_editor/mod.rs#L499) <code>fn folder_of_maps() -&gt; PathBuf</code> Вызовы и конструкции <code>portable_state_root, join</code>
- [L503](../../../native/hots-native-app/src/map_editor/mod.rs#L503) <code>fn Editor::forget_the_match(&amp;mut self)</code> Вызовы и конструкции <code>clear, forget</code>
- [L511](../../../native/hots-native-app/src/map_editor/mod.rs#L511) <code>fn Editor::say(&amp;mut self, what: impl Into&lt;String&gt;)</code> Вызовы и конструкции <code>now</code>
- [L515](../../../native/hots-native-app/src/map_editor/mod.rs#L515) <code>fn Editor::ways(&amp;mut self, app: &amp;mut NativeApp, engine: &amp;mut Engine)</code> Goes in, out, into a trial and back. · Вызовы и конструкции <code>is_ready, take, is_some, say, unwrap_or_else, build_the_ground</code>
- [L588](../../../native/hots-native-app/src/map_editor/mod.rs#L588) <code>fn Editor::build_the_ground(&amp;mut self, engine: &amp;mut Engine) -&gt; bool</code> The map is written with the user&#x27;s ground and opened in the place of this one. The camera, what is chosen and the project stay. · Вызовы и конструкции <code>drop_all, write_now, Opening, let, shape_of, as_played</code>
- [L609](../../../native/hots-native-app/src/map_editor/mod.rs#L609) <code>fn Editor::enter(&amp;mut self, app: &amp;mut NativeApp, engine: &amp;mut Engine, ground: &amp;str)</code> Вызовы и конструкции <code>cameras, is_empty, take, send, close, let_go</code>
- [L634](../../../native/hots-native-app/src/map_editor/mod.rs#L634) <code>fn Editor::leave(&amp;mut self, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>let_go, clear, set_camera_mode</code>
- [L643](../../../native/hots-native-app/src/map_editor/mod.rs#L643) <code>fn Editor::take(&amp;mut self, project: Project, folder: Option&lt;PathBuf&gt;)</code> Another map in the place of this one: this one is written down before. · Вызовы и конструкции <code>write_now, unit, is_some, waits_for, all_things, filter</code>
- [L656](../../../native/hots-native-app/src/map_editor/mod.rs#L656) <code>fn Editor::open(&amp;mut self, engine: &amp;mut Engine, folder: PathBuf)</code> Вызовы и конструкции <code>open, say, take, field_of, as_deref, as_str</code>
- [L676](../../../native/hots-native-app/src/map_editor/mod.rs#L676) <code>fn Editor::keep(&amp;mut self)</code> Writes the map down when it has rested, and hears how the last writing went. · Вызовы и конструкции <code>now, from_secs, say, to_string, is_none, is_down</code>
- [L693](../../../native/hots-native-app/src/map_editor/mod.rs#L693) <code>fn Editor::write(&amp;mut self)</code> Вызовы и конструкции <code>get_or_insert_with, chars, filter, contains, is_control, trim</code>
- [L707](../../../native/hots-native-app/src/map_editor/mod.rs#L707) <code>fn Editor::write_now(&amp;mut self)</code> Вызовы и конструкции <code>settle_the_whole, take, recv_timeout, from_secs, write, say</code>
- [L719](../../../native/hots-native-app/src/map_editor/mod.rs#L719) <code>fn Editor::touched(&amp;mut self)</code> Вызовы и конструкции <code>now</code>
- [L724](../../../native/hots-native-app/src/map_editor/mod.rs#L724) <code>fn Editor::read_the_book(&amp;mut self, engine: &amp;Engine)</code> The names of the game&#x27;s data and the grounds of its buildings, once for a match. · Вызовы и конструкции <code>is_some, heroes, filter, is_empty, in_the_background, read</code>
- [L744](../../../native/hots-native-app/src/map_editor/mod.rs#L744) <code>pub fn automation(engine: &amp;mut Engine, line: &amp;str) -&gt; Result&lt;(), String&gt;</code> &#96;engine editor …&#96; of the automation: the ways the mouse and the keys go, with places of the world in the pointer&#x27;s stead. on &#124; off &#124; new &#124; side blue&#124;red&#124;nobody &#124; pick NAME &#124; put X Y &#124; choose X Y &#124; frame X Y X Y &#124; all &#124; move DX DY &#124; turn DEGREES &#124; remove &#124; undo &#124; redo &#124; symmetry none&#124;turn&#124;left_right&#124;up_down&#124;rising&#124;falling &#124; copy · Вызовы и конструкции <code>with, told</code>
- [L749](../../../native/hots-native-app/src/map_editor/mod.rs#L749) <code>fn Editor::drop(&amp;mut self)</code> Вызовы и конструкции <code>write_now</code>
- [L754](../../../native/hots-native-app/src/map_editor/mod.rs#L754) <code>fn Editor::told(&amp;mut self, engine: &amp;mut Engine, line: &amp;str) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>let, split_once, unwrap_or, split_whitespace, filter_map, parse</code>
- [L864](../../../native/hots-native-app/src/map_editor/mod.rs#L864) <code>fn Editor::begin_a_new_one(&amp;mut self)</code> Вызовы и конструкции <code>of_slug, take</code>

## [native/hots-native-app/src/map_editor/overlay.rs](../../../native/hots-native-app/src/map_editor/overlay.rs)

What the editor draws over the engine&#x27;s picture: the grid on the ground, what the things cover, what is in the hand, the row of tools.

Типы и модули <code>Sheet</code>

- [L23](../../../native/hots-native-app/src/map_editor/overlay.rs#L23) <code>pub(super) fn color(p: &amp;Palette, player: u8) -&gt; Color32</code>
- [L39](../../../native/hots-native-app/src/map_editor/overlay.rs#L39) <code>fn Sheet&lt;&#x27;_&gt;::at(&amp;self, [x, y]: [f32; 2]) -&gt; Option&lt;Pos2&gt;</code> Вызовы и конструкции <code>draft</code>
- [L42](../../../native/hots-native-app/src/map_editor/overlay.rs#L42) <code>fn Sheet&lt;&#x27;_&gt;::is_free(&amp;self, at: Pos2) -&gt; bool</code> Вызовы и конструкции <code>is_none_or, contains</code>
- [L45](../../../native/hots-native-app/src/map_editor/overlay.rs#L45) <code>fn Sheet&lt;&#x27;_&gt;::line(&amp;self, a: [f32; 2], b: [f32; 2], stroke: Stroke)</code> Вызовы и конструкции <code>let, is_free, line_segment</code>
- [L52](../../../native/hots-native-app/src/map_editor/overlay.rs#L52) <code>fn Sheet&lt;&#x27;_&gt;::grid(&amp;self, grid: &amp;Grid)</code> Вызовы и конструкции <code>sides, land_at_the_middle, clip_rect, center, distance, unwrap_or</code>
- [L90](../../../native/hots-native-app/src/map_editor/overlay.rs#L90) <code>fn Sheet&lt;&#x27;_&gt;::ring(&amp;self, at: At, reach: f64, stroke: Stroke)</code> Вызовы и конструкции <code>real, let, sin_cos, for_each, line, corner</code>
- [L99](../../../native/hots-native-app/src/map_editor/overlay.rs#L99) <code>fn Sheet&lt;&#x27;_&gt;::camp(&amp;self, thing: &amp;Thing, leash: Option&lt;f64&gt;, color: Color32, width: f32, fill: u8)</code> The circle to stand in, the guards at their posts, the banner, and how far the guards go after a hero. · Вызовы и конструкции <code>Camp, ring, real, with_alpha, posts, thing</code>
- [L115](../../../native/hots-native-app/src/map_editor/overlay.rs#L115) <code>fn Sheet&lt;&#x27;_&gt;::thing(&amp;self, thing: &amp;Thing, color: Color32, width: f32, fill: u8)</code> What the thing covers and where it looks. · Вызовы и конструкции <code>name, seat, real, Camp, camp, Decor</code>
- [L212](../../../native/hots-native-app/src/map_editor/overlay.rs#L212) <code>fn Editor::land_at_the_middle(&amp;self, eye: &amp;Eye, at: Pos2) -&gt; Option&lt;[f32; 2]&gt;</code> The place of the ground at a point of the screen, as good as a flat ground gives it. · Вызовы и конструкции <code>sides, height, distance, is_none_or</code>
- [L228](../../../native/hots-native-app/src/map_editor/overlay.rs#L228) <code>fn Editor::hindered(&amp;self, thing: &amp;Thing, taken: &amp;HashSet&lt;[i32; 2]&gt;) -&gt; bool</code> Why it cannot stand there; the things in the hand or dragged are not in each other&#x27;s way. · Вызовы и конструкции <code>seat, name, real, has, cells, any</code>
- [L235](../../../native/hots-native-app/src/map_editor/overlay.rs#L235) <code>pub(super) fn Editor::cells(&amp;self, thing: &amp;Thing) -&gt; Vec&lt;[i32; 2]&gt;</code> The cells of the map a thing covers. · Вызовы и конструкции <code>seat, name, real, map_or, floor</code>
- [L241](../../../native/hots-native-app/src/map_editor/overlay.rs#L241) <code>fn Editor::taken(&amp;self, without: &amp;[Id]) -&gt; HashSet&lt;[i32; 2]&gt;</code> Вызовы и конструкции <code>things, filter, contains, flat_map, cells</code>
- [L245](../../../native/hots-native-app/src/map_editor/overlay.rs#L245) <code>pub(super) fn Editor::choose_in_frame(&amp;mut self, drag: &amp;Drag, engine: &amp;Engine, whole: Rect)</code> Those whose place is in the frame drawn on the screen. · Вызовы и конструкции <code>cameras, from_two_pos, real, height, is_some_and, contains</code>
- [L264](../../../native/hots-native-app/src/map_editor/overlay.rs#L264) <code>pub(super) fn Editor::paint(&amp;mut self, ui: &amp;egui::Ui, response: &amp;egui::Response, engine: &amp;Engine, whole: Rect, size: Vec2)</code> Вызовы и конструкции <code>catalog, intersect, drop_card, pal, layout, filter</code>
- [L507](../../../native/hots-native-app/src/map_editor/overlay.rs#L507) <code>pub(super) fn left(ui: &amp;mut egui::Ui, width: f32, text: egui::RichText)</code> A text at the left side of a place this wide, cut when it is longer. · Вызовы и конструкции <code>allocate_ui_with_layout, left_to_right, set_width, add, truncate</code>
- [L514](../../../native/hots-native-app/src/map_editor/overlay.rs#L514) <code>pub(super) fn number(x: f64) -&gt; String</code> Without zeros nobody needs, with the comma. · Вызовы и конструкции <code>trim_end_matches, replace</code>
- [L518](../../../native/hots-native-app/src/map_editor/overlay.rs#L518) <code>fn signed(x: f64) -&gt; String</code> Вызовы и конструкции <code>number</code>

## [native/hots-native-app/src/map_editor/own_ground.rs](../../../native/hots-native-app/src/map_editor/own_ground.rs)

A picture of the user&#x27;s own as a texture of the ground. It goes with the map: a friend and the pupils of a room get it too.

Типы и модули <code>OwnGround</code>

- [L21](../../../native/hots-native-app/src/map_editor/own_ground.rs#L21) <code>pub(super) fn is_own(name: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>starts_with</code>
- [L24](../../../native/hots-native-app/src/map_editor/own_ground.rs#L24) <code>fn read(bytes: &amp;[u8]) -&gt; Result&lt;RgbImage, String&gt;</code> Вызовы и конструкции <code>with_guessed_format, map_err, to_string, limits, decode, to_rgb8</code>
- [L32](../../../native/hots-native-app/src/map_editor/own_ground.rs#L32) <code>fn made(picture: &amp;RgbImage) -&gt; Result&lt;Vec&lt;u8&gt;, String&gt;</code> The middle square of it, as large as the game&#x27;s textures are, as well as fits into the map&#x27;s files. · Вызовы и конструкции <code>width, min, height, crop_imm, to_image, resize</code>
- [L46](../../../native/hots-native-app/src/map_editor/own_ground.rs#L46) <code>pub(super) fn members_of(project: &amp;Project) -&gt; Result&lt;Vec&lt;Member&gt;, String&gt;</code> The files that go into the map with the pictures it uses. · Вызовы и конструкции <code>paint, textures, values, filter, is_own, ok_or</code>
- [L61](../../../native/hots-native-app/src/map_editor/own_ground.rs#L61) <code>pub(super) fn Editor::ask_for_a_ground(&amp;mut self, place: u8)</code> Вызовы и конструкции <code>choose</code>
- [L64](../../../native/hots-native-app/src/map_editor/own_ground.rs#L64) <code>pub(super) fn Editor::go_on_with_own_grounds(&amp;mut self, context: &amp;egui::Context)</code> Вызовы и конструкции <code>show_own_grounds, take, come, put_a_ground, say</code>
- [L73](../../../native/hots-native-app/src/map_editor/own_ground.rs#L73) <code>pub(super) fn Editor::put_a_ground(&amp;mut self, place: u8, path: &amp;Path) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>metadata, map_err, to_string, made, read, fold</code>
- [L91](../../../native/hots-native-app/src/map_editor/own_ground.rs#L91) <code>fn Editor::show_own_grounds(&amp;mut self, context: &amp;egui::Context)</code> The small pictures the panel and the draft show. · Вызовы и конструкции <code>paint, textures, values, filter, is_own, contains_key</code>
- [L106](../../../native/hots-native-app/src/map_editor/own_ground.rs#L106) <code>pub(super) fn Editor::own_picture(&amp;self, name: &amp;str) -&gt; Option&lt;Option&lt;(Pixels, TextureHandle)&gt;&gt;</code> None: not yet; Some(None): it cannot be read. · Вызовы и конструкции <code>cloned</code>

## [native/hots-native-app/src/map_editor/paint_panel.rs](../../../native/hots-native-app/src/map_editor/paint_panel.rs)

Map textures and the game&#x27;s texture picker share the pencil&#x27;s left column.

Типы и модули <code>Picker</code>

- [L23](../../../native/hots-native-app/src/map_editor/paint_panel.rs#L23) <code>pub(super) fn Editor::paint_panel(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>spacing_mut, vec2, make_persistent_id, slots, data_mut, find</code>
- [L80](../../../native/hots-native-app/src/map_editor/paint_panel.rs#L80) <code>fn Editor::mixes(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, slots: &amp;[Slot])</code> Paints of several textures, group by group, each with a stroke of it in this map&#x27;s own pictures. · Вызовы и конструкции <code>available_width, floor, chunk_by, label, semibold, color</code>
- [L114](../../../native/hots-native-app/src/map_editor/paint_panel.rs#L114) <code>fn Editor::grains(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> How the one texture lies. · Вызовы и конструкции <code>lays, label, semibold, color, horizontal_wrapped, selectable_label</code>
- [L135](../../../native/hots-native-app/src/map_editor/paint_panel.rs#L135) <code>fn Editor::map_textures(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, slots: &amp;[Slot], id: egui::Id)</code> Вызовы и конструкции <code>texture_in_hand, data, with, filter, find, or_else</code>
- [L184](../../../native/hots-native-app/src/map_editor/paint_panel.rs#L184) <code>pub(super) fn Editor::texture_grid&lt;&#x27;a&gt;( &amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, slots: &amp;&#x27;a [Slot], selected: Option&lt;u8&gt;, numbered: bool, muted: bool, ) -&gt; Option&lt;&amp;&#x27;a Slot&gt;</code> Вызовы и конструкции <code>first, last, label, size, color, tile_size</code>
- [L247](../../../native/hots-native-app/src/map_editor/paint_panel.rs#L247) <code>fn Editor::pick_texture( &amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, picker: &amp;mut Picker, slot: &amp;Slot, slots: &amp;[Slot], ) -&gt; bool</code> Вызовы и конструкции <code>make_persistent_id, with, input_mut, consume_key, horizontal, button</code>
- [L413](../../../native/hots-native-app/src/map_editor/paint_panel.rs#L413) <code>pub(super) fn Editor::texture_tile( &amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, side: f32, name: &amp;str, badge: Option&lt;(u8, bool)&gt;, selected: bool, muted: bool, ) -&gt; egui::Response</code> Вызовы и конструкции <code>let, allocate_exact_size, splat, click, is_rect_visible, painter</code>
- [L505](../../../native/hots-native-app/src/map_editor/paint_panel.rs#L505) <code>fn keep_focus(ui: &amp;egui::Ui, search_id: egui::Id)</code> Вызовы и конструкции <code>memory_mut, focused, is_none, request_focus, set_focus_lock_filter</code>
- [L524](../../../native/hots-native-app/src/map_editor/paint_panel.rs#L524) <code>fn tile_size(ui: &amp;egui::Ui) -&gt; f32</code> Вызовы и конструкции <code>available_width, spacing, floor</code>
- [L528](../../../native/hots-native-app/src/map_editor/paint_panel.rs#L528) <code>fn filter&lt;&#x27;a&gt;( ui: &amp;mut egui::Ui, id: &amp;str, all: &amp;str, value: &amp;mut String, width: f32, options: impl Iterator&lt;Item = &amp;&#x27;a str&gt;, ) -&gt; bool</code> Вызовы и конструкции <code>filter, is_empty, from_id_salt, width, truncate, selected_text</code>

## [native/hots-native-app/src/map_editor/painting.rs](../../../native/hots-native-app/src/map_editor/painting.rs)

The pencil over the ground: the textures of the map&#x27;s list, laid on by the mouse. What is drawn is seen at once as a draft with the game&#x27;s own

Типы и модули <code>Kind, Hand, Work, Slot, Pixels, Colors, Told, Shown, Painting</code>

- [L43](../../../native/hots-native-app/src/map_editor/painting.rs#L43) <code>fn Kind::name(self) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>find, map_or</code>
- [L47](../../../native/hots-native-app/src/map_editor/painting.rs#L47) <code>pub fn Kind::lays(self) -&gt; bool</code> It lays on the texture that was chosen.
- [L67](../../../native/hots-native-app/src/map_editor/painting.rs#L67) <code>fn Hand::default() -&gt; Self</code>
- [L72](../../../native/hots-native-app/src/map_editor/painting.rs#L72) <code>pub fn Hand::is_down(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_some</code>
- [L115](../../../native/hots-native-app/src/map_editor/painting.rs#L115) <code>fn Colors::start(&amp;mut self, context: egui::Context)</code> Вызовы и конструкции <code>let, channel, spawn, discover_installation, map_err, to_string</code>
- [L135](../../../native/hots-native-app/src/map_editor/painting.rs#L135) <code>fn Colors::go_on(&amp;mut self, context: &amp;egui::Context)</code> Вызовы и конструкции <code>is_none, start, try_recv, Grounds, Waters, Trouble</code>
- [L155](../../../native/hots-native-app/src/map_editor/painting.rs#L155) <code>fn Colors::picture(&amp;mut self, path: &amp;str) -&gt; Option&lt;&amp;Option&lt;(Pixels, TextureHandle)&gt;&gt;</code> None: not yet; it is asked for. Some(None): there is none. · Вызовы и конструкции <code>contains_key, insert, send</code>
- [L183](../../../native/hots-native-app/src/map_editor/painting.rs#L183) <code>fn is_same(a: Option&lt;&amp;Coat&gt;, b: Option&lt;&amp;Coat&gt;) -&gt; bool</code> Вызовы и конструкции <code>is_same, is_none</code>
- [L190](../../../native/hots-native-app/src/map_editor/painting.rs#L190) <code>pub(super) fn family_of(slots: &amp;[Slot]) -&gt; &amp;&#x27;static Family</code> The family of the game&#x27;s things whose textures this map has the most of. · Вызовы и конструкции <code>into_iter, filter, any, eq_ignore_ascii_case, texture, count</code>
- [L196](../../../native/hots-native-app/src/map_editor/painting.rs#L196) <code>fn stains_of(mix: &amp;Mix, slots: &amp;[Slot]) -&gt; Vec&lt;(String, Grain, f64)&gt;</code> A mix out of this map&#x27;s textures: their names, how each lies, how strong it is. · Вызовы и конструкции <code>family_of, take, fitted, texture</code>
- [L200](../../../native/hots-native-app/src/map_editor/painting.rs#L200) <code>pub(super) fn names_in(ground: &amp;repaint::Paint, paint: &amp;Paint) -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>enumerate, textures, unwrap_or</code>
- [L206](../../../native/hots-native-app/src/map_editor/painting.rs#L206) <code>pub(super) fn new_entries(paint: &amp;Paint, members: &amp;[hots_formats::mpq_write::Member]) -&gt; Result&lt;Vec&lt;(String, String)&gt;, String&gt;</code> Those of the user&#x27;s textures that neither the game&#x27;s data nor the map has an entry for, with their pictures. In the thread that writes the map: it reads the game&#x27;s list anew, a map may be opened before the editor has it. · Вызовы и конструкции <code>textures, is_empty, discover_installation, map_err, to_string, read</code>
- [L232](../../../native/hots-native-app/src/map_editor/painting.rs#L232) <code>pub(super) fn Editor::ground_paint(&amp;mut self) -&gt; Option&lt;Arc&lt;repaint::Paint&gt;&gt;</code> The paint of the ground below, once the map was opened. · Вызовы и конструкции <code>is_none_or, paint_of, clear</code>
- [L242](../../../native/hots-native-app/src/map_editor/painting.rs#L242) <code>fn Editor::file_of(&amp;self, name: &amp;str) -&gt; Option&lt;String&gt;</code> The file of a texture&#x27;s picture: the map&#x27;s own ones first. · Вызовы и конструкции <code>find, eq_ignore_ascii_case, or_else</code>
- [L247](../../../native/hots-native-app/src/map_editor/painting.rs#L247) <code>fn Editor::ground_picture(&amp;mut self, name: &amp;str) -&gt; Option&lt;Option&lt;(Pixels, TextureHandle)&gt;&gt;</code> None: not yet; Some(None): there is none. · Вызовы и конструкции <code>is_own, own_picture, file_of, picture, cloned</code>
- [L255](../../../native/hots-native-app/src/map_editor/painting.rs#L255) <code>pub(super) fn Editor::picture_of(&amp;mut self, name: &amp;str) -&gt; Option&lt;TextureId&gt;</code> For the panel; none: it is still being read, or there is none. · Вызовы и конструкции <code>ground_picture</code>
- [L259](../../../native/hots-native-app/src/map_editor/painting.rs#L259) <code>pub(super) fn Editor::slots(&amp;mut self) -&gt; Vec&lt;Slot&gt;</code> The textures one can paint with here, set by set. Empty: the ground is not known yet. · Вызовы и конструкции <code>ground_paint, history, done, steps, is_down, coats</code>
- [L285](../../../native/hots-native-app/src/map_editor/painting.rs#L285) <code>pub(super) fn Editor::texture_in_hand(&amp;mut self) -&gt; Option&lt;String&gt;</code> The texture in the hand. · Вызовы и конструкции <code>ground_paint, names_in, paint, any, skip, take</code>
- [L295](../../../native/hots-native-app/src/map_editor/painting.rs#L295) <code>pub(super) fn Editor::swap_texture(&amp;mut self, place: u8, name: Option&lt;&amp;str&gt;)</code> Another texture in a place of the list; None: the ground&#x27;s own again. · Вызовы и конструкции <code>ground_paint, names_in, paint, filter, is_empty, cloned</code>
- [L314](../../../native/hots-native-app/src/map_editor/painting.rs#L314) <code>fn Editor::texture_at(&amp;mut self, at: At) -&gt; Option&lt;String&gt;</code> The texture that is strongest at a place. · Вызовы и конструкции <code>ground_paint, real, floor, set, div_euclid, mixed</code>
- [L323](../../../native/hots-native-app/src/map_editor/painting.rs#L323) <code>fn Editor::pencil(&amp;mut self, reversed: bool) -&gt; Option&lt;Pencil&gt;</code> Вызовы и конструкции <code>ground_paint, texture_in_hand, Soften, names_in, paint, from_fn</code>
- [L355](../../../native/hots-native-app/src/map_editor/painting.rs#L355) <code>pub(super) fn Editor::take_mix(&amp;mut self, mix: &amp;&#x27;static Mix)</code> A mix is in the hand, with the brush it is best drawn with. · Вызовы и конструкции <code>lays</code>
- [L363](../../../native/hots-native-app/src/map_editor/painting.rs#L363) <code>pub(super) fn Editor::picture_of_mix(&amp;mut self, context: &amp;egui::Context, mix: &amp;&#x27;static Mix, slots: &amp;[Slot]) -&gt; Option&lt;TextureId&gt;</code> What a stroke of a mix looks like on this map; none: its pictures are still being read. · Вызовы и конструкции <code>stains_of, find, or_else, fold, once, chain</code>
- [L400](../../../native/hots-native-app/src/map_editor/painting.rs#L400) <code>fn Editor::draw(&amp;mut self, trace: &amp;mut Trace, pencil: Pencil, shape: Shape)</code> Вызовы и конструкции <code>ground_paint, draw, set, look_at_the_draft</code>
- [L406](../../../native/hots-native-app/src/map_editor/painting.rs#L406) <code>fn Editor::drawn(&amp;mut self, trace: Trace, kind: Kind) -&gt; bool</code> Вызовы и конструкции <code>drawn, name, to_lowercase, touched</code>
- [L414](../../../native/hots-native-app/src/map_editor/painting.rs#L414) <code>pub(super) fn Editor::drop_the_drawing(&amp;mut self)</code> The stroke in hand has not been. · Вызовы и конструкции <code>take, undrawn, look_at_the_draft</code>
- [L422](../../../native/hots-native-app/src/map_editor/painting.rs#L422) <code>pub(super) fn Editor::pencil_on(&amp;mut self, ui: &amp;egui::Ui, response: &amp;egui::Response, engine: &amp;Engine, whole: Rect, elsewhere: bool)</code> The pointer while the pencil is in the hand. · Вызовы и конструкции <code>cameras, let, input, primary_pressed, secondary_pressed, primary_down</code>
- [L469](../../../native/hots-native-app/src/map_editor/painting.rs#L469) <code>fn Editor::why_nothing(&amp;mut self, pencil: Pencil, places: [At; 2])</code> Вызовы и конструкции <code>ground_paint, Put, real, floor, filter_map, set</code>
- [L478](../../../native/hots-native-app/src/map_editor/painting.rs#L478) <code>pub(super) fn Editor::pencil_key(&amp;mut self, key: egui::Key, shift: bool) -&gt; bool</code> The keys of the pencil. False: it is not one of them. · Вызовы и конструкции <code>texture_at, position, let, texture_in_hand, slots, find</code>
- [L509](../../../native/hots-native-app/src/map_editor/painting.rs#L509) <code>pub(super) fn Editor::go_on_with_the_paint(&amp;mut self, context: &amp;egui::Context)</code> ---- on the picture The pictures of the blocks whose paint is another one than the engine&#x27;s. What takes too long comes with the next picture. · Вызовы и конструкции <code>go_on, go_on_with_own_grounds, go_on_with_the_lines, ground_paint, let, seen_cast</code>
- [L557](../../../native/hots-native-app/src/map_editor/painting.rs#L557) <code>fn Editor::picture_of_block(&amp;mut self, ground: &amp;repaint::Paint, block: [i32; 2], coats: [Option&lt;&amp;Coat&gt;; 2], names: [&amp;[String]; 2]) -&gt; Option&lt;Option&lt;ColorImage&gt;&gt;</code> What has come to be more than it was, over the picture of what is there. None: a texture is still being read; Some(None): nothing has. · Вызовы и конструкции <code>iter_mut, enumerate, point, mixed, map_or, points</code>
- [L609](../../../native/hots-native-app/src/map_editor/painting.rs#L609) <code>pub(super) fn Editor::paint_the_drawing(&amp;self, painter: &amp;Painter, eye: &amp;Eye, is_free: &amp;dyn Fn(Pos2) -&gt; bool)</code> The draft on the ground. &#96;is_free&#96;: the minimap is not there. · Вызовы и конструкции <code>filter_map, sort_by, far, middle, total_cmp, clip_rect</code>
- [L643](../../../native/hots-native-app/src/map_editor/painting.rs#L643) <code>pub(super) fn Editor::pencil_marks(&amp;self) -&gt; (Vec&lt;(At, f64, bool)&gt;, Vec&lt;([f32; 2], [f32; 2])&gt;)</code> The rings of the pencil and the lines of what is being drawn. · Вызовы и конструкции <code>filter, place, once, chain, real, sides</code>
- [L676](../../../native/hots-native-app/src/map_editor/painting.rs#L676) <code>pub(super) fn Editor::pencil_hint(&amp;self) -&gt; String</code> Вызовы и конструкции <code>find, map_or</code>
- [L685](../../../native/hots-native-app/src/map_editor/painting.rs#L685) <code>pub(super) fn Editor::set_the_pattern(&amp;mut self, by: f64)</code> ---- the automation &#96;engine editor paint list &#124; hand KIND &#124; take NUMBER &#124; swap PLACE NAME&#124;- &#124; brush X Y RADIUS [FORCE] &#124; road X Y X Y RADIUS &#124; area X Y X Y &#124; soften, wipe X Y RADIUS&#96; The pictures of the map&#x27;s textures, so many times as large as the game has them. · Вызовы и конструкции <code>clamp, filter, real, abs, look_at_the_draft, touched</code>
- [L691](../../../native/hots-native-app/src/map_editor/painting.rs#L691) <code>pub(super) fn Editor::paint_told(&amp;mut self, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>split_whitespace, slots, is_empty, is_known, find, put_a_ground</code>

## [native/hots-native-app/src/map_editor/palette.rs](../../../native/hots-native-app/src/map_editor/palette.rs)

The compact palette and the larger catalog share the same selection.

- [L18](../../../native/hots-native-app/src/map_editor/palette.rs#L18) <code>pub(super) fn row( ui: &amp;mut egui::Ui, p: &amp;Palette, label: &amp;str, beside: &amp;str, selected: bool, lit: Color32, ) -&gt; egui::Response</code> Вызовы и конструкции <code>available_width, painter, layout, proportional, let, allocate_exact_size</code>
- [L71](../../../native/hots-native-app/src/map_editor/palette.rs#L71) <code>pub(super) fn caption(name: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, next, to_uppercase, chain</code>
- [L79](../../../native/hots-native-app/src/map_editor/palette.rs#L79) <code>fn category_title(sort: Sort) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>find, map_or</code>
- [L87](../../../native/hots-native-app/src/map_editor/palette.rs#L87) <code>fn common_start(a: &amp;str, b: &amp;str) -&gt; String</code> The parts between &quot;·&quot; and &quot;,&quot; both names begin with. A name is not cut inside such a part: &quot;Башня крепости&quot; stays what it is. · Вызовы и конструкции <code>trim_start, starts_with, char_indices, zip, chars, take_while</code>
- [L102](../../../native/hots-native-app/src/map_editor/palette.rs#L102) <code>fn after&lt;&#x27;a&gt;(label: &amp;&#x27;a str, prefix: &amp;str) -&gt; Option&lt;&amp;&#x27;a str&gt;</code> What is left of a name after the words its whole group begins with; none: it does not begin with them as words. · Вызовы и конструкции <code>strip_prefix, starts_with, then, trim_start_matches</code>
- [L108](../../../native/hots-native-app/src/map_editor/palette.rs#L108) <code>fn card_label( card: &amp;super::library::Card, entry: Option&lt;&amp;hots_map_catalog::Entry&gt;, prefix: &amp;str, number: usize, ) -&gt; String</code> &#96;number&#96;: which of its group it is. · Вызовы и конструкции <code>map_or_else, caption, label, is_empty, after, unwrap_or</code>
- [L129](../../../native/hots-native-app/src/map_editor/palette.rs#L129) <code>fn role( card: &amp;super::library::Card, entry: Option&lt;&amp;hots_map_catalog::Entry&gt;, ) -&gt; (&amp;&#x27;static str, &amp;&#x27;static str, bool)</code> Вызовы и конструкции <code>is_some, find, map_or, starts_with, contains, to_lowercase</code>
- [L194](../../../native/hots-native-app/src/map_editor/palette.rs#L194) <code>fn card_hint( card: &amp;super::library::Card, preview: Option&lt;(&amp;hots_map_catalog::Entry, &amp;hots_map_catalog::Variant)&gt;, ) -&gt; String</code> Вызовы и конструкции <code>caption, let, role, push_str, size, into_iter</code>
- [L226](../../../native/hots-native-app/src/map_editor/palette.rs#L226) <code>pub(super) fn service_card(library: &amp;Library, card: &amp;super::library::Card) -&gt; bool</code> Вызовы и конструкции <code>is_empty, all, split, next, eq_ignore_ascii_case, unwrap_or_default</code>
- [L261](../../../native/hots-native-app/src/map_editor/palette.rs#L261) <code>fn filter_combo(ui: &amp;mut egui::Ui, id: &amp;str, value: &amp;mut String, empty: &amp;str, options: &amp;[String])</code> Вызовы и конструкции <code>from_id_salt, width, available_width, truncate, selected_text, is_empty</code>
- [L281](../../../native/hots-native-app/src/map_editor/palette.rs#L281) <code>pub(super) fn effect(ui: &amp;egui::Ui, p: &amp;Palette, rect: Rect, sign: super::library::Effect)</code> All the sizes of a sign use the same coordinates, including the brush strip. · Вызовы и конструкции <code>painter, with_clip_rect, width, min, height, center</code>
- [L464](../../../native/hots-native-app/src/map_editor/palette.rs#L464) <code>pub(super) fn picture(ui: &amp;egui::Ui, p: &amp;Palette, rect: Rect, image: Option&lt;egui::TextureId&gt;)</code> Вызовы и конструкции <code>painter, image, from_min_max, text, center, proportional</code>
- [L484](../../../native/hots-native-app/src/map_editor/palette.rs#L484) <code>pub(super) fn effect_picture( ui: &amp;egui::Ui, p: &amp;Palette, rect: Rect, image: Option&lt;egui::TextureId&gt;, sign: super::library::Effect, )</code> An effect&#x27;s picture fills its place to the edges; the sign stands there until it is drawn. · Вызовы и конструкции <code>effect, size, width, max, height, clamp</code>
- [L504](../../../native/hots-native-app/src/map_editor/palette.rs#L504) <code>pub(super) fn Editor::palette(&amp;mut self, context: &amp;egui::Context, p: &amp;Palette, _engine: &amp;mut Engine)</code> Вызовы и конструкции <code>prepare, update, remember_placements, left, exact_width, resizable</code>
- [L646](../../../native/hots-native-app/src/map_editor/palette.rs#L646) <code>fn Editor::remember_placements(&amp;mut self, context: &amp;egui::Context, library: &amp;Library)</code> Вызовы и конструкции <code>history, done, steps, wrapping_sub, last, data_mut</code>
- [L678](../../../native/hots-native-app/src/map_editor/palette.rs#L678) <code>fn Editor::in_hand_strip(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, library: &amp;Library)</code> Вызовы и конструкции <code>first, card_for, caption, name, filter, preview</code>
- [L750](../../../native/hots-native-app/src/map_editor/palette.rs#L750) <code>fn Editor::fallback(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>add, singleline, hint_text, desired_width, spinner, label</code>
- [L835](../../../native/hots-native-app/src/map_editor/palette.rs#L835) <code>fn Editor::layouts(&amp;mut self, ui: &amp;mut egui::Ui)</code> Вызовы и конструкции <code>icon_button_sized, clicked</code>
- [L858](../../../native/hots-native-app/src/map_editor/palette.rs#L858) <code>fn Editor::filters(&amp;mut self, ui: &amp;mut egui::Ui, library: &amp;Library, large: bool)</code> Вызовы и конструкции <code>pal, add, singleline, hint_text, desired_width, available_width</code>
- [L1102](../../../native/hots-native-app/src/map_editor/palette.rs#L1102) <code>fn Editor::random_settings(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>is_any, menu_button, semibold, set_width, label, size</code>
- [L1140](../../../native/hots-native-app/src/map_editor/palette.rs#L1140) <code>fn Editor::choose_sort(&amp;mut self, sort: Sort)</code> Вызовы и конструкции <code>clear</code>
- [L1147](../../../native/hots-native-app/src/map_editor/palette.rs#L1147) <code>fn Editor::cards(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, library: &amp;Library, large: bool)</code> Вызовы и конструкции <code>filter, as_str, available_height, available_width, floor, max</code>
- [L1572](../../../native/hots-native-app/src/map_editor/palette.rs#L1572) <code>fn Editor::star(&amp;mut self, id: &amp;str)</code> Вызовы и конструкции <code>remove, insert, save</code>
- [L1580](../../../native/hots-native-app/src/map_editor/palette.rs#L1580) <code>fn Editor::take_card(&amp;mut self, library: &amp;Library, dragging: bool)</code> Вызовы и конструкции <code>take_camp, pick, preview, filter_map, add_seeds, pick_decor</code>
- [L1617](../../../native/hots-native-app/src/map_editor/palette.rs#L1617) <code>pub(super) fn Editor::model_view( &amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, model: &amp;hots_map_catalog::Variant, side: f32, )</code> Вызовы и конструкции <code>let, allocate_exact_size, available_width, drag, input, delta</code>
- [L1672](../../../native/hots-native-app/src/map_editor/palette.rs#L1672) <code>pub(super) fn Editor::effect_view( &amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, model: &amp;hots_map_catalog::Variant, sign: Effect, side: f32, )</code> An effect playing. · Вызовы и конструкции <code>let, allocate_exact_size, available_width, hover, input, clamp</code>
- [L1702](../../../native/hots-native-app/src/map_editor/palette.rs#L1702) <code>fn Editor::camp_details(&amp;self, ui: &amp;mut egui::Ui, p: &amp;Palette, library: &amp;Library, kind: CampKind)</code> Вызовы и конструкции <code>guards, label, semibold, color, enumerate, contains</code>
- [L1731](../../../native/hots-native-app/src/map_editor/palette.rs#L1731) <code>fn Editor::details(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, library: &amp;Library)</code> Вызовы и конструкции <code>preview, available_height, clamp, available_width, max, zip</code>
- [L1911](../../../native/hots-native-app/src/map_editor/palette.rs#L1911) <code>pub(super) fn Editor::catalog(&amp;mut self, ui: &amp;egui::Ui, place: Rect)</code> Вызовы и конструкции <code>pal, ctx, fixed_pos, order, movable, constrain</code>
- [L1970](../../../native/hots-native-app/src/map_editor/palette.rs#L1970) <code>pub(super) fn Editor::catalog_keys(&amp;mut self, ui: &amp;egui::Ui) -&gt; bool</code> Вызовы и конструкции <code>is_none, is_some, input_mut, consume_key, memory_mut, request_focus</code>
- [L2009](../../../native/hots-native-app/src/map_editor/palette.rs#L2009) <code>pub(super) fn Editor::drop_card( &amp;mut self, ui: &amp;egui::Ui, response: &amp;egui::Response, engine: &amp;Engine, whole: Rect, size: Vec2, )</code> The card owns the press, so ask the engine for the actual release point. · Вызовы и конструкции <code>told, put_there, let, input, primary_down, latest_pos</code>

## [native/hots-native-app/src/map_editor/passing.rs](../../../native/hots-native-app/src/map_editor/passing.rs)

A map in one file: for a friend, for another computer. It holds what the map&#x27;s own files hold, nothing of the game.

Типы и модули <code>Passing</code>

- [L19](../../../native/hots-native-app/src/map_editor/passing.rs#L19) <code>fn plain(name: &amp;str) -&gt; String</code> Вызовы и конструкции <code>chars, filter, contains, is_control, trim, is_empty</code>
- [L23](../../../native/hots-native-app/src/map_editor/passing.rs#L23) <code>pub(super) fn come(from: &amp;mut Option&lt;Receiver&lt;Vec&lt;PathBuf&gt;&gt;&gt;) -&gt; Option&lt;PathBuf&gt;</code> Вызовы и конструкции <code>try_recv, into_iter, next</code>
- [L37](../../../native/hots-native-app/src/map_editor/passing.rs#L37) <code>pub(super) fn Editor::ask_where_to_pass(&amp;mut self)</code> Вызовы и конструкции <code>place_for, plain</code>
- [L40](../../../native/hots-native-app/src/map_editor/passing.rs#L40) <code>pub(super) fn Editor::ask_what_to_take(&amp;mut self)</code> Вызовы и конструкции <code>choose</code>
- [L43](../../../native/hots-native-app/src/map_editor/passing.rs#L43) <code>pub(super) fn Editor::go_on_with_the_passing(&amp;mut self, ui: &amp;crate::egui::Ui, engine: &amp;mut Engine)</code> Вызовы и конструкции <code>come, pass, input, filter_map, find, extension</code>
- [L52](../../../native/hots-native-app/src/map_editor/passing.rs#L52) <code>pub(super) fn Editor::pass(&amp;mut self, path: &amp;Path)</code> Вызовы и конструкции <code>packed, map_err, to_string, write, is_some, say</code>
- [L65](../../../native/hots-native-app/src/map_editor/passing.rs#L65) <code>pub(super) fn Editor::take_from(&amp;mut self, engine: &amp;mut Engine, path: &amp;Path)</code> It becomes one of the user&#x27;s own maps. · Вызовы и конструкции <code>metadata, map_or, read, map_err, to_string, unpacked</code>
- [L84](../../../native/hots-native-app/src/map_editor/passing.rs#L84) <code>pub(super) fn Editor::passed_told(&amp;mut self, engine: &amp;mut Engine, is_out: bool, path: &amp;str)</code> &#96;engine editor pass PATH&#96;, &#96;engine editor receive PATH&#96; · Вызовы и конструкции <code>pass, take_from</code>

## [native/hots-native-app/src/map_editor/pictures.rs](../../../native/hots-native-app/src/map_editor/pictures.rs)

The studio owns its device and all disk I/O. Only a small finished image

Типы и модули <code>Key, Job, Cache, Pictures</code>

- [L37](../../../native/hots-native-app/src/map_editor/pictures.rs#L37) <code>fn Cache::open(folder: PathBuf) -&gt; Self</code> Вызовы и конструкции <code>create_dir_all, read_dir, into_iter, flatten, filter_map, path</code>
- [L67](../../../native/hots-native-app/src/map_editor/pictures.rs#L67) <code>fn Cache::room(&amp;mut self, needed: u64) -&gt; bool</code> Вызовы и конструкции <code>pop_front, remove_file, is_ok</code>
- [L79](../../../native/hots-native-app/src/map_editor/pictures.rs#L79) <code>fn Cache::save(&amp;mut self, path: &amp;Path, image: &amp;image::RgbaImage)</code> Вызовы и конструкции <code>write_to, is_err, get_ref, room, write, is_ok</code>
- [L102](../../../native/hots-native-app/src/map_editor/pictures.rs#L102) <code>pub fn Pictures::start(catalog: &amp;Catalog, context: egui::Context) -&gt; Self</code> Вызовы и конструкции <code>let, sync_channel, join, spawn, open, try_recv</code>
- [L189](../../../native/hots-native-app/src/map_editor/pictures.rs#L189) <code>pub fn Pictures::update(&amp;mut self, context: &amp;egui::Context)</code> Вызовы и конструкции <code>now, elapsed, from_micros, try_recv, remove, get_mut</code>
- [L222](../../../native/hots-native-app/src/map_editor/pictures.rs#L222) <code>pub fn Pictures::get(&amp;mut self, model: &amp;Variant, angle: Option&lt;f32&gt;) -&gt; Option&lt;egui::TextureId&gt;</code> A model from the side, or turned by so much. · Вызовы и конструкции <code>ask, unwrap_or</code>
- [L227](../../../native/hots-native-app/src/map_editor/pictures.rs#L227) <code>pub fn Pictures::effect(&amp;mut self, model: &amp;Variant, seconds: Option&lt;f32&gt;) -&gt; Option&lt;egui::TextureId&gt;</code> An effect at its best moment, or so many seconds after it. · Вызовы и конструкции <code>ask, unwrap_or</code>
- [L231](../../../native/hots-native-app/src/map_editor/pictures.rs#L231) <code>fn Pictures::ask( &amp;mut self, model: &amp;Variant, live: Option&lt;f32&gt;, at: f32, is_effect: bool, ) -&gt; Option&lt;egui::TextureId&gt;</code> Вызовы и конструкции <code>is_empty, hash, finish, is_some, get_mut, now</code>

## [native/hots-native-app/src/map_editor/pieces.rs](../../../native/hots-native-app/src/map_editor/pieces.rs)

A piece of the map as it is, ground and all: framed, taken into the hand, turned, put elsewhere. It stays in the hand from one map to the next.

Типы и модули <code>Pieces</code>

- [L23](../../../native/hots-native-app/src/map_editor/pieces.rs#L23) <code>fn Editor::take_the_piece(&amp;mut self, frame: [i32; 4])</code> Вызовы и конструкции <code>ground_paint, filter, is_known, say, names_in, paint</code>
- [L31](../../../native/hots-native-app/src/map_editor/pieces.rs#L31) <code>fn Editor::lay_the_piece(&amp;mut self, corner: [i32; 2])</code> Вызовы и конструкции <code>let, ground_paint, filter, is_known, take, things</code>
- [L50](../../../native/hots-native-app/src/map_editor/pieces.rs#L50) <code>fn Editor::spin_the_piece(&amp;mut self, how: Spin)</code> Вызовы и конструкции <code>let, spin</code>
- [L55](../../../native/hots-native-app/src/map_editor/pieces.rs#L55) <code>pub(super) fn Editor::piece_on(&amp;mut self, ui: &amp;egui::Ui, response: &amp;egui::Response, engine: &amp;Engine, whole: Rect, elsewhere: bool)</code> Вызовы и конструкции <code>cameras, let, input, primary_pressed, primary_released, secondary_pressed</code>
- [L84](../../../native/hots-native-app/src/map_editor/pieces.rs#L84) <code>pub(super) fn Editor::piece_key(&amp;mut self, key: egui::Key, shift: bool) -&gt; bool</code> Вызовы и конструкции <code>take, is_some, spin_the_piece</code>
- [L93](../../../native/hots-native-app/src/map_editor/pieces.rs#L93) <code>pub(super) fn Editor::piece_hint(&amp;self) -&gt; String</code> Вызовы и конструкции <code>is_some</code>
- [L97](../../../native/hots-native-app/src/map_editor/pieces.rs#L97) <code>pub(super) fn Editor::paint_the_piece(&amp;self, p: &amp;Palette, line: &amp;dyn Fn([f32; 2], [f32; 2], Stroke), ring: &amp;dyn Fn(At, f64, Stroke))</code> The frame on the ground, and the things of the piece where they would stand. · Вызовы и конструкции <code>filter, let, corner, size, frame, place</code>
- [L133](../../../native/hots-native-app/src/map_editor/pieces.rs#L133) <code>pub(super) fn Editor::piece_panel(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>spacing_mut, splat, heading, size, holds, label</code>
- [L163](../../../native/hots-native-app/src/map_editor/pieces.rs#L163) <code>pub(super) fn Editor::piece_told(&amp;mut self, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> &#96;engine editor piece take X Y X Y&#96;, &#96;put X Y&#96; its middle, &#96;left&#96;, &#96;right&#96;, &#96;mirror&#96; · Вызовы и конструкции <code>split_whitespace, next, unwrap_or_default, map_err, take_the_piece, frame</code>

## [native/hots-native-app/src/map_editor/ready.rs](../../../native/hots-native-app/src/map_editor/ready.rs)

Groups of things that are there from the beginning: yards, camps, squares, and mechanics with their rules. They are told in words (ready.txt)

Типы и модули <code>Ready, Laying</code>

- [L22](../../../native/hots-native-app/src/map_editor/ready.rs#L22) <code>fn full(name: &amp;str) -&gt; String</code> Вызовы и конструкции <code>strip_prefix</code>
- [L31](../../../native/hots-native-app/src/map_editor/ready.rs#L31) <code>fn Laying&lt;&#x27;_&gt;::model(&amp;self, word: &amp;str) -&gt; Result&lt;Decor, String&gt;</code> Вызовы и конструкции <code>let, split_once, unwrap_or, full, parse, map_err</code>
- [L39](../../../native/hots-native-app/src/map_editor/ready.rs#L39) <code>fn Laying&lt;&#x27;_&gt;::row(&amp;self, decor: &amp;Decor, middle: At, facing: f64, many: usize) -&gt; Result&lt;Vec&lt;Thing&gt;, String&gt;</code> Pieces end to end in one direction about a place. How long one is, and the pieces about the middle of the row. · Вызовы и конструкции <code>entry, ok_or, piece, ok_or_else, long, around</code>
- [L46](../../../native/hots-native-app/src/map_editor/ready.rs#L46) <code>fn Laying&lt;&#x27;_&gt;::tell(&amp;mut self, text: &amp;str) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>split_whitespace, ok_or_else, let, model, number, unwrap_or</code>
- [L100](../../../native/hots-native-app/src/map_editor/ready.rs#L100) <code>fn long(ends: Ends) -&gt; f64</code> Вызовы и конструкции <code>minus, real, hypot</code>
- [L105](../../../native/hots-native-app/src/map_editor/ready.rs#L105) <code>pub(super) fn all(library: &amp;Library) -&gt; (Vec&lt;Ready&gt;, Vec&lt;String&gt;)</code> All of them, and what is wrong with the text: a data build may lack a model. · Вызовы и конструкции <code>let, split, skip, lines, filter, is_empty</code>
- [L126](../../../native/hots-native-app/src/map_editor/ready.rs#L126) <code>pub(super) fn plan(library: &amp;Library, things: &amp;[Thing], wide: usize) -&gt; egui::ColorImage</code> A group from above: every model by its own shape, lighter where it is higher. · Вызовы и конструкции <code>real, Decor, reach, abs, max, fold</code>

## [native/hots-native-app/src/map_editor/ready.txt](../../../native/hots-native-app/src/map_editor/ready.txt)

Заготовки, которые есть с самого начала. Пишется так:


## [native/hots-native-app/src/map_editor/relief.rs](../../../native/hots-native-app/src/map_editor/relief.rs)

The brush over the ground. What it does is seen at once as a draft over the engine&#x27;s picture; the engine itself reads the ground only when a

Типы и модули <code>Kind, Hand, Work</code>

- [L55](../../../native/hots-native-app/src/map_editor/relief.rs#L55) <code>fn Kind::name(self) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>find, map_or</code>
- [L86](../../../native/hots-native-app/src/map_editor/relief.rs#L86) <code>fn Hand::default() -&gt; Self</code>
- [L91](../../../native/hots-native-app/src/map_editor/relief.rs#L91) <code>pub fn Hand::is_down(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_some</code>
- [L106](../../../native/hots-native-app/src/map_editor/relief.rs#L106) <code>pub(super) fn light_on([a, b, c, d]: [f32; 4]) -&gt; f32</code> Of a cell with its corners so high, round from the lower left: as if the light came from the upper left, so the shape is seen by its sides. · Вызовы и конструкции <code>let, sqrt, clamp</code>
- [L113](../../../native/hots-native-app/src/map_editor/relief.rs#L113) <code>pub(super) fn below(land: &amp;super::land::Land, lining: &amp;super::lining::Lining, x: i32, y: i32) -&gt; Option&lt;i32&gt;</code> The ground below at a corner of the cells, as the map has it without the user&#x27;s work: the engine&#x27;s own less what was built into it. A cliff that is drawn counts as ground: the brush works on what stands there. · Вызовы и конструкции <code>corner, round, height, lift</code>
- [L118](../../../native/hots-native-app/src/map_editor/relief.rs#L118) <code>pub(super) fn Editor::draft(&amp;self, at: [f32; 2]) -&gt; Option&lt;f32&gt;</code> How high the ground will be: the engine&#x27;s, and what has not been built yet. · Вызовы и конструкции <code>height, let, floor, more, row</code>
- [L129](../../../native/hots-native-app/src/map_editor/relief.rs#L129) <code>pub(super) fn Editor::draft_corner(&amp;self, x: i32, y: i32) -&gt; Option&lt;f32&gt;</code> ... at a corner of the cells. · Вызовы и конструкции <code>corner, height</code>
- [L133](../../../native/hots-native-app/src/map_editor/relief.rs#L133) <code>pub(super) fn Editor::meets(&amp;self, eye: &amp;Eye, at: Pos2) -&gt; Option&lt;[f32; 3]&gt;</code> Where the pointer meets the draft. · Вызовы и конструкции <code>let, ray, max, point, has, then</code>
- [L160](../../../native/hots-native-app/src/map_editor/relief.rs#L160) <code>fn Editor::brush(&amp;self, reversed: bool, height: i32) -&gt; Brush</code> Вызовы и конструкции <code>let, clamp, Raise, round, max, Smooth</code>
- [L179](../../../native/hots-native-app/src/map_editor/relief.rs#L179) <code>fn Editor::dab(&amp;mut self, stroke: &amp;mut Stroke, brush: Brush, at: At)</code> Вызовы и конструкции <code>let, below, dab, look_at_the_draft</code>
- [L186](../../../native/hots-native-app/src/map_editor/relief.rs#L186) <code>fn Editor::slope(&amp;mut self, brush: Brush, from: At, to: At) -&gt; bool</code> Вызовы и конструкции <code>let, below, slope, look_at_the_draft</code>
- [L193](../../../native/hots-native-app/src/map_editor/relief.rs#L193) <code>fn Editor::ridge(&amp;mut self, brush: Brush, reversed: bool, from: At, to: At) -&gt; bool</code> Вызовы и конструкции <code>round, let, below, ridge, look_at_the_draft</code>
- [L202](../../../native/hots-native-app/src/map_editor/relief.rs#L202) <code>fn Editor::ramps_at(&amp;self, place: [f64; 2]) -&gt; Vec&lt;Ramp&gt;</code> The slopes that would be made at a place. What the areas made of the ground counts as well. · Вызовы и конструкции <code>levels_of, level_in, fit, round</code>
- [L208](../../../native/hots-native-app/src/map_editor/relief.rs#L208) <code>fn Editor::ramp(&amp;mut self, place: [f64; 2], away: bool) -&gt; bool</code> A click with it, or with Shift. False: nothing came of it. · Вызовы и конструкции <code>drop_ramps, ramps_at, add_ramps, look_at_the_draft, touched, is_on_a_ramp</code>
- [L228](../../../native/hots-native-app/src/map_editor/relief.rs#L228) <code>fn Editor::stroked(&amp;mut self, stroke: Stroke, kind: Kind)</code> Вызовы и конструкции <code>stroked, name, to_lowercase, touched</code>
- [L234](../../../native/hots-native-app/src/map_editor/relief.rs#L234) <code>pub(super) fn Editor::drop_the_stroke(&amp;mut self)</code> The stroke in hand has not been. · Вызовы и конструкции <code>take, unstroked, look_at_the_draft</code>
- [L242](../../../native/hots-native-app/src/map_editor/relief.rs#L242) <code>pub(super) fn Editor::brush_on(&amp;mut self, ui: &amp;egui::Ui, response: &amp;egui::Response, engine: &amp;Engine, whole: Rect, elsewhere: bool)</code> The pointer while the brush is in the hand. · Вызовы и конструкции <code>cameras, let, input, primary_pressed, secondary_pressed, primary_down</code>
- [L313](../../../native/hots-native-app/src/map_editor/relief.rs#L313) <code>pub(super) fn Editor::brush_key(&amp;mut self, key: egui::Key, shift: bool) -&gt; bool</code> The keys of the brush. False: it is not one of them. · Вызовы и конструкции <code>clamp</code>
- [L331](../../../native/hots-native-app/src/map_editor/relief.rs#L331) <code>pub(super) fn Editor::paint_the_draft(&amp;self, painter: &amp;Painter, eye: &amp;Eye, p: &amp;Palette, is_free: &amp;dyn Fn(Pos2) -&gt; bool)</code> ---- on the picture The draft of what the engine does not have yet, and where the way was shut or opened. &#96;is_free&#96;: the minimap is not there. · Вызовы и конструкции <code>let, seen_cast, relief, differs, extend, height</code>
- [L385](../../../native/hots-native-app/src/map_editor/relief.rs#L385) <code>pub(super) fn Editor::brush_marks(&amp;self) -&gt; Vec&lt;(At, f64, bool)&gt;</code> The circles of the brush, on both sides when they are the same, and the way of a slope. · Вызовы и конструкции <code>filter, let, place, filter_map, once, chain</code>
- [L399](../../../native/hots-native-app/src/map_editor/relief.rs#L399) <code>pub(super) fn Editor::ramp_marks(&amp;self) -&gt; Vec&lt;([[f32; 3]; 2], f32)&gt;</code> The slopes as they stand, with a click&#x27;s own: the sides of the way and of the walls beside it, each with its place in the world; how strong. · Вызовы и конструкции <code>draft_corner, lift, min, let, long, height</code>
- [L420](../../../native/hots-native-app/src/map_editor/relief.rs#L420) <code>pub(super) fn Editor::slope_from(&amp;self) -&gt; Option&lt;At&gt;</code> Вызовы и конструкции <code>filter</code>
- [L423](../../../native/hots-native-app/src/map_editor/relief.rs#L423) <code>pub(super) fn Editor::brush_hint(&amp;self) -&gt; String</code> Вызовы и конструкции <code>find, map_or</code>
- [L431](../../../native/hots-native-app/src/map_editor/relief.rs#L431) <code>pub(super) fn Editor::land_told(&amp;mut self, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> ---- the automation &#96;engine editor land KIND X Y RADIUS [HEIGHT &#124; cells]&#96;, &#96;land slope X Y X Y RADIUS&#96;, &#96;land hand KIND&#96; with the pointer&#x27;s own ways. · Вызовы и конструкции <code>split_whitespace, next, unwrap_or, find, let_go, ok_or</code>

## [native/hots-native-app/src/map_editor/relief_panel.rs](../../../native/hots-native-app/src/map_editor/relief_panel.rs)

Terrain brush controls and a schematic preview of a stroke on the left.

- [L13](../../../native/hots-native-app/src/map_editor/relief_panel.rs#L13) <code>pub(super) fn Editor::relief_panel(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>spacing_mut, vec2, segmented, drop_all, whole_panel, available_width</code>
- [L119](../../../native/hots-native-app/src/map_editor/relief_panel.rs#L119) <code>pub(super) fn Editor::draft_strip(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>is_seen_alive, add_space, fill, with_alpha, stroke, corner_radius</code>
- [L155](../../../native/hots-native-app/src/map_editor/relief_panel.rs#L155) <code>pub(super) fn modes&lt;T: Copy + PartialEq&gt;( ui: &amp;mut egui::Ui, p: &amp;Palette, current: &amp;mut T, kinds: &amp;[(T, &amp;str, &amp;str, &amp;str, &amp;str)], )</code> Вызовы и конструкции <code>available_width, chunks, horizontal, tile, on_hover_text, clicked</code>
- [L182](../../../native/hots-native-app/src/map_editor/relief_panel.rs#L182) <code>fn tile( ui: &amp;mut egui::Ui, p: &amp;Palette, width: f32, icon: Option&lt;&amp;str&gt;, name: &amp;str, selected: bool, ) -&gt; egui::Response</code> Вызовы и конструкции <code>is_some, let, allocate_exact_size, vec2, click, is_pointer_button_down_on</code>
- [L239](../../../native/hots-native-app/src/map_editor/relief_panel.rs#L239) <code>pub(super) fn check(ui: &amp;mut egui::Ui, value: &amp;mut bool, label: &amp;str) -&gt; egui::Response</code> Вызовы и конструкции <code>pal, scope, visuals_mut, checkbox</code>
- [L251](../../../native/hots-native-app/src/map_editor/relief_panel.rs#L251) <code>pub(super) fn slider( ui: &amp;mut egui::Ui, p: &amp;Palette, label: &amp;str, value: &amp;mut f64, range: RangeInclusive&lt;f64&gt;, digits: usize, )</code> Вызовы и конструкции <code>available_width, horizontal, add_sized, size, color, spacing_mut</code>
- [L286](../../../native/hots-native-app/src/map_editor/relief_panel.rs#L286) <code>fn weight(distance: f32, soft: f32) -&gt; f32</code> The same smooth falloff as the terrain brush, with distance measured in radii. · Вызовы и конструкции <code>clamp</code>
- [L294](../../../native/hots-native-app/src/map_editor/relief_panel.rs#L294) <code>fn preview(ui: &amp;mut egui::Ui, p: &amp;Palette, hand: &amp;Hand, soft: f32)</code> Вызовы и конструкции <code>let, allocate_exact_size, vec2, available_width, hover, on_hover_text</code>
- [L344](../../../native/hots-native-app/src/map_editor/relief_panel.rs#L344) <code>fn ramp_from_above(painter: &amp;Painter, p: &amp;Palette, center: Pos2, wide: f32, color: Color32)</code> The wall, the way down from it and the walls beside that. · Вызовы и конструкции <code>let, from_min_size, pos2, vec2, rect_filled, mix</code>
- [L362](../../../native/hots-native-app/src/map_editor/relief_panel.rs#L362) <code>fn footprint(painter: &amp;Painter, p: &amp;Palette, center: Pos2, radius: f32, soft: f32, color: Color32)</code> Вызовы и конструкции <code>mix, weight, circle_filled, tint, ceil, circle_stroke</code>
- [L383](../../../native/hots-native-app/src/map_editor/relief_panel.rs#L383) <code>fn profile( painter: &amp;Painter, p: &amp;Palette, rect: Rect, hand: &amp;Hand, soft: f32, color: Color32, shift: bool, )</code> A sample cross-section. The dashed line marks the original surface, at 8 for a flat patch. Level and Smooth start with an uneven patch instead. · Вызовы и конструкции <code>top, center, width, sin, cos, weight</code>

## [native/hots-native-app/src/map_editor/rules_panel.rs](../../../native/hots-native-app/src/map_editor/rules_panel.rs)

The map&#x27;s rules in the settings: when something comes to pass, what is done. What a rule means is shown on the ground by a click.

Типы и модули <code>Asks</code>

- [L21](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L21) <code>fn whens() -&gt; [(&amp;&#x27;static str, When); 9]</code> By the order of the list, each with what a new one is like.
- [L34](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L34) <code>fn deeds() -&gt; [(&amp;&#x27;static str, &amp;&#x27;static str, Deed); 18]</code>
- [L56](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L56) <code>fn same_kind&lt;T&gt;(a: &amp;T, b: &amp;T) -&gt; bool</code> Вызовы и конструкции <code>discriminant</code>
- [L59](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L59) <code>pub(super) fn who_is(ui: &amp;mut egui::Ui, id: impl std::hash::Hash, who: &amp;mut Who, names: [&amp;str; 3])</code> Вызовы и конструкции <code>position, unwrap_or, from_id_salt, width, available_width, selected_text</code>
- [L71](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L71) <code>pub(super) fn left(ui: &amp;mut egui::Ui, wide: f32, label: egui::Label) -&gt; egui::Response</code> So wide, from its left edge: &#96;add_sized&#96; sets a text in the middle. · Вызовы и конструкции <code>allocate_ui_with_layout, vec2, left_to_right, set_min_width, add</code>
- [L77](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L77) <code>fn number(ui: &amp;mut egui::Ui, p: &amp;Palette, label: &amp;str, value: f64, range: std::ops::RangeInclusive&lt;f64&gt;, hint: &amp;str) -&gt; Option&lt;f64&gt;</code> Вызовы и конструкции <code>horizontal, set_min_height, left, size, color, on_hover_text</code>
- [L87](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L87) <code>fn Editor::in_words(&amp;self, rule: &amp;Rule) -&gt; String</code> The rule in a few words: what the closed one shows. · Вызовы и конструкции <code>find, map_or, real, hero, called_so, position</code>
- [L102](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L102) <code>fn Editor::called_so(&amp;self, id: Id) -&gt; String</code> Вызовы и конструкции <code>entry, name, caption, label</code>
- [L112](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L112) <code>fn Editor::ask_for(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, asks: Asks, now: Result&lt;String, String&gt;, hint: &amp;str)</code> A button that waits for a click on the ground, and what is there now. · Вызовы и конструкции <code>horizontal, button, on_hover_text, clicked, then_some, let</code>
- [L126](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L126) <code>fn Editor::thing_of(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, asks: Asks, id: Id)</code> Вызовы и конструкции <code>called_so, is_some, ask_for</code>
- [L131](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L131) <code>fn Editor::place_of(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, asks: Asks, at: At)</code> Вызовы и конструкции <code>real, ask_for</code>
- [L136](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L136) <code>pub(super) fn Editor::is_asking(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_some</code>
- [L140](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L140) <code>pub(super) fn Editor::answer(&amp;mut self, at: At, units: &amp;[u32]) -&gt; bool</code> The click it waited for. False: there is nothing there, it waits on. · Вызовы и конструкции <code>thing_at, things, iter_mut, find, let, get_mut</code>
- [L182](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L182) <code>fn Editor::waits_to_be_called(&amp;mut self, id: Id)</code> Вызовы и конструкции <code>is_some_and, Unit, unwrap_or_default, change, get_or_insert_default, changed</code>
- [L190](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L190) <code>pub(super) fn Editor::circles(&amp;self) -&gt; Vec&lt;(At, f64, bool, usize)&gt;</code> The circles of the rules on the ground: the place, how far, whether it is waited for, the rule&#x27;s number in the list. · Вызовы и конструкции <code>enumerate, filter, filter_map, real, is_some_and</code>
- [L198](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L198) <code>pub(super) fn Editor::rules_fields(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, engine: &amp;Engine)</code> Вызовы и конструкции <code>label, semibold, color, size, let, is_empty</code>
- [L276](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L276) <code>fn Editor::one_rule(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, engine: &amp;Engine, rule: &amp;mut Rule)</code> Вызовы и конструкции <code>add, singleline, hint_text, desired_width, label, size</code>
- [L485](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L485) <code>pub(super) fn Editor::ring_colour(p: &amp;Palette, own: bool) -&gt; Color32</code> Вызовы и конструкции <code>with_alpha, color</code>
- [L489](../../../native/hots-native-app/src/map_editor/rules_panel.rs#L489) <code>pub(super) fn Editor::rule_told(&amp;mut self, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> &#96;engine editor rule add JSON &#124; clear &#124; show &#124; ask N [DEED] &#124; click X Y&#96;: a rule as the map&#x27;s file has it. · Вызовы и конструкции <code>let, split_once, unwrap_or, split_whitespace, filter_map, parse</code>

## [native/hots-native-app/src/map_editor/scene_panel.rs](../../../native/hots-native-app/src/map_editor/scene_panel.rs)

What a map has beside its ground and its things (scene.rs of the model): music, sounds of places, how far the camera goes, who walks in the

Типы и модули <code>Words</code>

- [L28](../../../native/hots-native-app/src/map_editor/scene_panel.rs#L28) <code>pub(super) fn told(project: &amp;Project) -&gt; Vec&lt;Command&gt;</code> All of it but the words, as the engine is told of it when the map is played. · Вызовы и конструкции <code>Part, all, is_empty, asks, cloned, take</code>
- [L56](../../../native/hots-native-app/src/map_editor/scene_panel.rs#L56) <code>pub(super) fn Editor::as_played(&amp;self) -&gt; Project</code> The map as it is built and played: without words the engine does not take. · Вызовы и конструкции <code>clear</code>
- [L64](../../../native/hots-native-app/src/map_editor/scene_panel.rs#L64) <code>pub(super) fn Editor::ask_for_the_script(&amp;mut self, engine: &amp;mut Engine)</code> Once after the map has opened: is its script whole. · Вызовы и конструкции <code>replace, as_played, trim, is_empty, send</code>
- [L71](../../../native/hots-native-app/src/map_editor/scene_panel.rs#L71) <code>pub(super) fn Editor::refused(&amp;mut self, text: &amp;str)</code> Вызовы и конструкции <code>contains, say</code>
- [L79](../../../native/hots-native-app/src/map_editor/scene_panel.rs#L79) <code>pub(super) fn Editor::scene_fields(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>is_some, wave_fields, heading, position, zip, all</code>
- [L161](../../../native/hots-native-app/src/map_editor/scene_panel.rs#L161) <code>fn Editor::wave_fields(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>heading, is_some, switch_row, then, touched, horizontal</code>
- [L193](../../../native/hots-native-app/src/map_editor/scene_panel.rs#L193) <code>pub(super) fn Editor::script_window(&amp;mut self, context: &amp;egui::Context, p: &amp;Palette)</code> Вызовы и конструкции <code>window, open, default_size, show, take, unwrap_or_else</code>
- [L235](../../../native/hots-native-app/src/map_editor/scene_panel.rs#L235) <code>pub(super) fn Editor::scene_told(&amp;mut self, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> &#96;engine editor scene JSON&#96;: what of it is there, as the map&#x27;s file has it; &#96;scene words&#96; opens the window. · Вызовы и конструкции <code>from_str, map_err, to_string, from_value, take, look_at_the_draft</code>
- [L257](../../../native/hots-native-app/src/map_editor/scene_panel.rs#L257) <code>fn groups(ui: &amp;mut egui::Ui, p: &amp;Palette, salt: &amp;str, groups: &amp;mut Vec&lt;Group&gt;)</code> Вызовы и конструкции <code>let, iter_mut, enumerate, push_id, horizontal, find</code>

## [native/hots-native-app/src/map_editor/shelf.rs](../../../native/hots-native-app/src/map_editor/shelf.rs)

The user&#x27;s maps on a shelf: the last one worked on is the first, each with its picture from above; a copy, putting away and back.

Типы и модули <code>Card, Drawn, Shelf</code>

- [L41](../../../native/hots-native-app/src/map_editor/shelf.rs#L41) <code>fn away() -&gt; PathBuf</code> Where the maps go that were put away: they are not deleted. · Вызовы и конструкции <code>portable_state_root, join</code>
- [L44](../../../native/hots-native-app/src/map_editor/shelf.rs#L44) <code>fn changed(folder: &amp;Path) -&gt; SystemTime</code> Вызовы и конструкции <code>read_dir, into_iter, flatten, filter_map, metadata, modified</code>
- [L49](../../../native/hots-native-app/src/map_editor/shelf.rs#L49) <code>fn drawn(folder: PathBuf) -&gt; Option&lt;Drawn&gt;</code> The picture and the numbers of a map; those of one that has not changed since are taken from the last time. · Вызовы и конструкции <code>changed, hash, casc_cache_root, with_file_name, join, finish</code>
- [L70](../../../native/hots-native-app/src/map_editor/shelf.rs#L70) <code>fn read(folder: &amp;Path, bytes: &amp;[u8]) -&gt; Option&lt;Drawn&gt;</code> Вызовы и конструкции <code>let, split_at_checked, from_fn, from_le_bytes, try_into, unwrap_or_default</code>
- [L77](../../../native/hots-native-app/src/map_editor/shelf.rs#L77) <code>pub(super) fn free(folder: &amp;Path, name: &amp;str) -&gt; PathBuf</code> A name in the folder that nothing has yet. · Вызовы и конструкции <code>once, chain, join, find, exists, expect</code>
- [L81](../../../native/hots-native-app/src/map_editor/shelf.rs#L81) <code>fn Shelf::new(context: &amp;egui::Context) -&gt; Self</code> Вызовы и конструкции <code>all_in, folder_of_maps, into_iter, changed, sort_by_key, Reverse</code>
- [L101](../../../native/hots-native-app/src/map_editor/shelf.rs#L101) <code>pub fn Shelf::update(&amp;mut self, context: &amp;egui::Context)</code> Takes the pictures that are ready. · Вызовы и конструкции <code>try_recv, iter_mut, find, load_texture, from_rgb</code>
- [L111](../../../native/hots-native-app/src/map_editor/shelf.rs#L111) <code>pub(super) fn ago(then: SystemTime) -&gt; String</code> How long ago, in words. · Вызовы и конструкции <code>now, duration_since, map_or, as_secs, contains</code>
- [L129](../../../native/hots-native-app/src/map_editor/shelf.rs#L129) <code>pub(super) fn Editor::look_for_maps(&amp;mut self, context: &amp;egui::Context)</code> Вызовы и конструкции <code>write_now</code>
- [L134](../../../native/hots-native-app/src/map_editor/shelf.rs#L134) <code>pub(super) fn Editor::copy_map(&amp;mut self, context: &amp;egui::Context, folder: &amp;Path)</code> Another map of the same, beside it. · Вызовы и конструкции <code>open, map_err, to_string, file_name, map_or, to_string_lossy</code>
- [L146](../../../native/hots-native-app/src/map_editor/shelf.rs#L146) <code>pub(super) fn Editor::put_away(&amp;mut self, context: &amp;egui::Context, folder: &amp;Path)</code> Off the shelf; &#96;bring_back&#96; puts the last one back. The one that is open stays. · Вызовы и конструкции <code>as_deref, say, file_name, map_or_else, to_string_lossy, into_owned</code>
- [L160](../../../native/hots-native-app/src/map_editor/shelf.rs#L160) <code>pub(super) fn Editor::bring_back(&amp;mut self, context: &amp;egui::Context)</code> Вызовы и конструкции <code>take, file_name, map_or_else, to_string_lossy, into_owned, rename</code>

## [native/hots-native-app/src/map_editor/solid.rs](../../../native/hots-native-app/src/map_editor/solid.rs)

A decoration is a body: another stands on it, and no one walks through it. What each is like is measured from its model (hots-map-catalog, shape.rs).

- [L16](../../../native/hots-native-app/src/map_editor/solid.rs#L16) <code>fn body&lt;&#x27;a&gt;(library: &amp;&#x27;a Library, decor: &amp;Decor) -&gt; Option&lt;(&amp;&#x27;a Entry, &amp;&#x27;a Shape)&gt;</code> Вызовы и конструкции <code>entry, find</code>
- [L20](../../../native/hots-native-app/src/map_editor/solid.rs#L20) <code>fn is_soft(entry: &amp;Entry) -&gt; bool</code> Вызовы и конструкции <code>contains, as_str</code>
- [L25](../../../native/hots-native-app/src/map_editor/solid.rs#L25) <code>pub(super) fn bars_the_way(library: &amp;Library, decor: &amp;Decor) -&gt; bool</code> One walks around it when nothing else is said. · Вызовы и конструкции <code>body, is_some_and, is_soft, in_the_way, real, next</code>
- [L29](../../../native/hots-native-app/src/map_editor/solid.rs#L29) <code>fn within(thing: &amp;Thing, scale: f64, at: At) -&gt; [f32; 2]</code> A place of the map in the axes of a decoration&#x27;s model: its facing points along -Y of it. · Вызовы и конструкции <code>minus, around, turned, back, real</code>
- [L33](../../../native/hots-native-app/src/map_editor/solid.rs#L33) <code>fn radius(shape: &amp;Shape, scale: f32) -&gt; f32</code> Вызовы и конструкции <code>sides, min</code>
- [L39](../../../native/hots-native-app/src/map_editor/solid.rs#L39) <code>pub(super) fn top(library: &amp;Library, below: &amp;Thing, at: At, wide: f32) -&gt; Option&lt;f32&gt;</code> The top of a decoration over a place of the map, for a thing so wide: how high over the ground the decoration itself stands on. · Вызовы и конструкции <code>Decor, let, body, real, is_soft, radius</code>
- [L49](../../../native/hots-native-app/src/map_editor/solid.rs#L49) <code>pub(super) fn columns(library: &amp;Library, thing: &amp;Thing, decor: &amp;Decor, least: f32, put: &amp;mut dyn FnMut([f32; 2], f32, f32, f32))</code> The body of a decoration as columns, no thinner than &#96;least&#96;: the place on the map, from how high to how high over the ground, half a side. · Вызовы и конструкции <code>body, let, real, degrees, to_radians, sin_cos</code>
- [L71](../../../native/hots-native-app/src/map_editor/solid.rs#L71) <code>pub(super) fn reach(library: &amp;Library, decor: &amp;Decor) -&gt; f64</code> So far from its middle a decoration goes. · Вызовы и конструкции <code>body, map_or, sides, real, into_iter, fold</code>
- [L75](../../../native/hots-native-app/src/map_editor/solid.rs#L75) <code>pub(super) fn squares(library: &amp;Library, thing: &amp;Thing, decor: &amp;Decor, step: f64, put: &amp;mut dyn FnMut(f64, f64, f32))</code> Every place of a decoration on the map with its height, no farther from each other than &#96;step&#96;. · Вызовы и конструкции <code>body, let, real, degrees, to_radians, sin_cos</code>
- [L91](../../../native/hots-native-app/src/map_editor/solid.rs#L91) <code>pub(super) fn taken(project: &amp;Project, library: &amp;Library, is_one: &amp;dyn Fn(Id) -&gt; bool) -&gt; HashSet&lt;[i32; 2]&gt;</code> The cells no one can walk on, by their lower left corners. · Вызовы и конструкции <code>all_things, filter, is_one, Decor, body, unwrap_or</code>
- [L110](../../../native/hots-native-app/src/map_editor/solid.rs#L110) <code>pub(super) fn walls(project: &amp;Project, library: &amp;Library, one_by_one: bool, is_one: &amp;dyn Fn(Id) -&gt; bool) -&gt; (Vec&lt;Command&gt;, usize)</code> The walls of a map: units no one sees, each on some cells. &#96;one_by_one&#96;: the map has those of the client&#x27;s own (arena.rs), the game has them two by two. · Вызовы и конструкции <code>taken, copied, sort_unstable, Name, Part, flat_map</code>
- [L146](../../../native/hots-native-app/src/map_editor/solid.rs#L146) <code>pub(super) fn shrubs(project: &amp;Project, library: &amp;Library) -&gt; Vec&lt;Command&gt;</code> What hides in the tall grass of the map: units no one sees, with the ground the game gives such a decoration (one, four or sixteen cells). The loader of the game&#x27;s maps marks those cells itself, for a decoration made in the middle of a match no one does. How large it is drawn is not asked: the data have one ground for a decorati · Вызовы и конструкции <code>all_things, filter_map, Decor, entry, filter, into_iter</code>
- [L160](../../../native/hots-native-app/src/map_editor/solid.rs#L160) <code>pub(super) fn Editor::shrubs(&amp;mut self, engine: &amp;mut crate::engine_view::Engine)</code> The tall grass of the map that is played. · Вызовы и конструкции <code>let, is_some, shrubs, into_iter, for_each, send</code>
- [L166](../../../native/hots-native-app/src/map_editor/solid.rs#L166) <code>pub(super) fn Editor::height_there(&amp;self, thing: &amp;Thing, at: At, without: &amp;[Id]) -&gt; Option&lt;Fixed&gt;</code> How high over its ground a decoration stands there: on the highest of what is under it. · Вызовы и конструкции <code>let, Decor, body, contains, radius, real</code>
- [L187](../../../native/hots-native-app/src/map_editor/solid.rs#L187) <code>pub(super) fn Editor::set_down(&amp;self, thing: &amp;Thing, at: At, without: &amp;[Id]) -&gt; Thing</code> The same thing put there: on what is under it, or on the ground. · Вызовы и конструкции <code>height_there, let, Decor, unwrap_or_default</code>
- [L196](../../../native/hots-native-app/src/map_editor/solid.rs#L196) <code>pub(super) fn Editor::riders(&amp;self, ids: &amp;[Id]) -&gt; Vec&lt;Id&gt;</code> What stands on those: it goes where they go. · Вызовы и конструкции <code>to_vec, is_none, things, filter_map, Decor, Fixed</code>
- [L220](../../../native/hots-native-app/src/map_editor/solid.rs#L220) <code>pub(super) fn Editor::walls(&amp;mut self, engine: &amp;mut crate::engine_view::Engine)</code> The walls of the map that is played. · Вызовы и конструкции <code>filter, what_moves, let, walls, is_some, contains</code>
- [L232](../../../native/hots-native-app/src/map_editor/solid.rs#L232) <code>pub(super) fn Editor::walls_of(&amp;self, id: Id) -&gt; Vec&lt;Command&gt;</code> Those of one decoration. · Вызовы и конструкции <code>filter, walls, is_some</code>

## [native/hots-native-app/src/map_editor/strew_panel.rs](../../../native/hots-native-app/src/map_editor/strew_panel.rs)

Decoration brush and reusable groups in the left column.

- [L13](../../../native/hots-native-app/src/map_editor/strew_panel.rs#L13) <code>pub(super) fn Editor::strew_panel(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>spacing_mut, vec2, make_persistent_id, data, unwrap_or, horizontal</code>
- [L135](../../../native/hots-native-app/src/map_editor/strew_panel.rs#L135) <code>fn Editor::ready_groups(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> The groups that are there from the beginning, two in a row: a picture from above, the name, and what it is for when one points at it. · Вызовы и конструкции <code>ready, for_each, contains, as_str, add_space, label</code>
- [L169](../../../native/hots-native-app/src/map_editor/strew_panel.rs#L169) <code>pub(super) fn Editor::prefab_panel(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>ready_groups, all_prefabs, add_space, label, semibold, color</code>
- [L257](../../../native/hots-native-app/src/map_editor/strew_panel.rs#L257) <code>fn preview(ui: &amp;egui::Ui, p: &amp;Palette, rect: egui::Rect, things: &amp;[Thing])</code> Вызовы и конструкции <code>painter, rect_filled, real, pos2, is_empty, from_points</code>

## [native/hots-native-app/src/map_editor/strewing.rs](../../../native/hots-native-app/src/map_editor/strewing.rs)

Decorations strewn by a brush, and prefabs: groups of things kept to be put again.

Типы и модули <code>Hand, Work</code>

- [L28](../../../native/hots-native-app/src/map_editor/strewing.rs#L28) <code>fn Hand::default() -&gt; Self</code> Вызовы и конструкции <code>now, duration_since, map_or, as_nanos, Chance</code>
- [L35](../../../native/hots-native-app/src/map_editor/strewing.rs#L35) <code>pub fn Hand::of_the_air(&amp;mut self, is_air: bool)</code> Two brushes: of things and of what is in the air. Each keeps its kinds and its settings. · Вызовы и конструкции <code>swap</code>
- [L42](../../../native/hots-native-app/src/map_editor/strewing.rs#L42) <code>pub fn Hand::is_down(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_some</code>
- [L46](../../../native/hots-native-app/src/map_editor/strewing.rs#L46) <code>pub(super) fn folder_of_prefabs() -&gt; PathBuf</code> Вызовы и конструкции <code>portable_state_root, join</code>
- [L52](../../../native/hots-native-app/src/map_editor/strewing.rs#L52) <code>pub(super) fn Editor::add_seed(&amp;mut self, name: &amp;str, variation: u16) -&gt; Result&lt;(), &amp;&#x27;static str&gt;</code> One of the catalogue&#x27;s more among those that are strewn; one that is there already goes away. · Вызовы и конструкции <code>ok_or, entry, filter, find, abs, max</code>
- [L76](../../../native/hots-native-app/src/map_editor/strewing.rs#L76) <code>pub(super) fn Editor::add_seeds(&amp;mut self, pieces: &amp;[(String, u16)])</code> All the pieces of a card, or none of them if they are there already. · Вызовы и конструкции <code>any, all, has, add_seed, say</code>
- [L87](../../../native/hots-native-app/src/map_editor/strewing.rs#L87) <code>fn Editor::strewn(&amp;mut self, at: At, erases: bool)</code> Вызовы и конструкции <code>minus, real, hypot, as_str, is_decor, is_empty</code>
- [L125](../../../native/hots-native-app/src/map_editor/strewing.rs#L125) <code>fn Editor::end_the_strewing(&amp;mut self)</code> Вызовы и конструкции <code>take, join_steps, touched</code>
- [L132](../../../native/hots-native-app/src/map_editor/strewing.rs#L132) <code>pub(super) fn Editor::drop_the_strewing(&amp;mut self)</code> The stroke has not been. · Вызовы и конструкции <code>end_the_strewing, history, done, undo, changed</code>
- [L142](../../../native/hots-native-app/src/map_editor/strewing.rs#L142) <code>pub(super) fn Editor::strew_on(&amp;mut self, ui: &amp;egui::Ui, response: &amp;egui::Response, engine: &amp;Engine, whole: Rect, elsewhere: bool)</code> The pointer while decorations are strewn. · Вызовы и конструкции <code>cameras, let, input, primary_pressed, secondary_pressed, primary_down</code>
- [L188](../../../native/hots-native-app/src/map_editor/strewing.rs#L188) <code>pub(super) fn Editor::strew_key(&amp;mut self, key: egui::Key, shift: bool) -&gt; bool</code> The keys of the strewing. False: it is not one of them. · Вызовы и конструкции <code>clamp</code>
- [L198](../../../native/hots-native-app/src/map_editor/strewing.rs#L198) <code>pub(super) fn Editor::strew_marks(&amp;self) -&gt; Vec&lt;(At, f64, bool)&gt;</code> Вызовы и конструкции <code>place, filter, once, chain</code>
- [L207](../../../native/hots-native-app/src/map_editor/strewing.rs#L207) <code>pub(super) fn Editor::keep_prefab(&amp;mut self, name: &amp;str) -&gt; bool</code> ---- prefabs What is chosen is kept under a name. · Вызовы и конструкции <code>is_empty, say, trim, save, folder_of_prefabs, to_string</code>
- [L223](../../../native/hots-native-app/src/map_editor/strewing.rs#L223) <code>pub(super) fn Editor::all_prefabs(&amp;mut self) -&gt; std::sync::Arc&lt;Vec&lt;(PathBuf, Prefab)&gt;&gt;</code> Read once, and after every change of them. · Вызовы и конструкции <code>get_or_insert_with, all_in, folder_of_prefabs</code>
- [L227](../../../native/hots-native-app/src/map_editor/strewing.rs#L227) <code>pub(super) fn Editor::bring_the_rules(&amp;mut self, middle: At, ids: &amp;[Id])</code> What happens with the things of the hand comes to the map with them. · Вызовы и конструкции <code>rules_for, is_empty, say, max, map_or, touched</code>
- [L244](../../../native/hots-native-app/src/map_editor/strewing.rs#L244) <code>pub(super) fn Editor::ready(&amp;mut self) -&gt; std::sync::Arc&lt;Vec&lt;super::ready::Ready&gt;&gt;</code> Those that are there from the beginning, laid out once. · Вызовы и конструкции <code>let, all, for_each, insert</code>
- [L254](../../../native/hots-native-app/src/map_editor/strewing.rs#L254) <code>pub(super) fn Editor::take_ready(&amp;mut self, name: &amp;str) -&gt; bool</code> The hand takes a group that is there from the beginning. · Вызовы и конструкции <code>ready, find, cloned, let_go</code>
- [L261](../../../native/hots-native-app/src/map_editor/strewing.rs#L261) <code>pub(super) fn Editor::take_prefab(&amp;mut self, prefab: &amp;Prefab)</code> The prefab comes into the hand. · Вызовы и конструкции <code>let_go</code>
- [L265](../../../native/hots-native-app/src/map_editor/strewing.rs#L265) <code>pub(super) fn Editor::forget_prefab(&amp;mut self, path: &amp;Path)</code> Вызовы и конструкции <code>parent, folder_of_prefabs, as_path, remove_file, say</code>
- [L277](../../../native/hots-native-app/src/map_editor/strewing.rs#L277) <code>pub(super) fn Editor::strew_told(&amp;mut self, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> ---- the automation &#96;engine editor strew hand &#124; seed NAME VARIATION &#124; set radius, every, small, large VALUE &#124; at X Y [erase] &#124; stroke X Y X Y&#96; · Вызовы и конструкции <code>split_whitespace, skip, filter_map, parse, zip, ok_or</code>
- [L313](../../../native/hots-native-app/src/map_editor/strewing.rs#L313) <code>pub(super) fn Editor::prefab_told(&amp;mut self, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> &#96;engine editor prefab keep NAME &#124; take NAME &#124; forget NAME &#124; list&#96; · Вызовы и конструкции <code>let, split_once, unwrap_or, all_prefabs, find, ok_or</code>

## [native/hots-native-app/src/map_editor/sync.rs](../../../native/hots-native-app/src/map_editor/sync.rs)

The engine shows what the model says: wishes become its commands, its units become things of the map again after every opening and every way back.

- [L18](../../../native/hots-native-app/src/map_editor/sync.rs#L18) <code>fn real(at: At) -&gt; [f32; 2]</code> Вызовы и конструкции <code>real</code>
- [L22](../../../native/hots-native-app/src/map_editor/sync.rs#L22) <code>fn name_of(engine: &amp;Engine, kind: Option&lt;&amp;String&gt;) -&gt; String</code> The name a thing goes by: a hero by its own, not by its unit&#x27;s. · Вызовы и конструкции <code>hero_of, cloned, unwrap_or_default</code>
- [L25](../../../native/hots-native-app/src/map_editor/sync.rs#L25) <code>fn vitals(unit: &amp;hots_play::play::surface::look::Unit, thing: &amp;Thing) -&gt; Command</code> Вызовы и конструкции <code>map_or, real, part</code>
- [L29](../../../native/hots-native-app/src/map_editor/sync.rs#L29) <code>fn hero(player: u8, thing: &amp;Thing, hero: &amp;Hero) -&gt; [Command; 3]</code> Вызовы и конструкции <code>real, clamp</code>
- [L39](../../../native/hots-native-app/src/map_editor/sync.rs#L39) <code>pub(super) fn figures(id: Id) -&gt; impl Iterator&lt;Item = u32&gt;</code> The guards of a camp as figures, while the map is edited: the camp itself comes with the trial. No thing of a map has a number like theirs.
- [L42](../../../native/hots-native-app/src/map_editor/sync.rs#L42) <code>fn show_guards(engine: &amp;mut Engine, id: Id, camp: &amp;Camp, at: At, facing: Angle, anew: bool)</code> Вызовы и конструкции <code>posts, figures, zip, send, real, degrees</code>
- [L55](../../../native/hots-native-app/src/map_editor/sync.rs#L55) <code>pub fn field(project: &amp;Project) -&gt; Vec&lt;Command&gt;</code> What makes a battlefield of the map, told to the engine when it is played: fog, towns, camps. · Вызовы и конструкции <code>asks, let, is_some, Name, Part, real</code>
- [L80](../../../native/hots-native-app/src/map_editor/sync.rs#L80) <code>fn camps(project: &amp;Project) -&gt; Vec&lt;Command&gt;</code> The camps of a map, as the engine is told of them when the map is played. · Вызовы и конструкции <code>real, things, filter_map, Camp, take, enumerate</code>
- [L128](../../../native/hots-native-app/src/map_editor/sync.rs#L128) <code>fn Editor::decorated(&amp;self, engine: &amp;mut Engine, wish: &amp;Wish) -&gt; bool</code> True: the wish was about a decoration or a camp, and is done. · Вызовы и конструкции <code>filter, is_unit, Make, is_hidden, layer_of, now</code>
- [L162](../../../native/hots-native-app/src/map_editor/sync.rs#L162) <code>pub(super) fn Editor::changed(&amp;mut self, changes: Vec&lt;Change&gt;)</code> Вызовы и конструкции <code>is_empty, gather_the_packs, touched, extend, wishes, retain</code>
- [L173](../../../native/hots-native-app/src/map_editor/sync.rs#L173) <code>pub(super) fn Editor::build(&amp;mut self)</code> Everything of the map is asked for: nothing of it stands. · Вызовы и конструкции <code>all_things, Make</code>
- [L177](../../../native/hots-native-app/src/map_editor/sync.rs#L177) <code>fn Editor::loops(&amp;mut self, engine: &amp;mut Engine, many: u32)</code> Вызовы и конструкции <code>max, seen, send, Seek</code>
- [L183](../../../native/hots-native-app/src/map_editor/sync.rs#L183) <code>fn Editor::tell(&amp;mut self, engine: &amp;mut Engine)</code> All that can be told to the engine now. A wish about a thing that is not there yet waits, and those after it with it. · Вызовы и конструкции <code>clone_from, send, Light, seen, front, Make</code>
- [L252](../../../native/hots-native-app/src/map_editor/sync.rs#L252) <code>fn Editor::meet(&amp;mut self, engine: &amp;mut Engine)</code> The units the engine has told of are looked up: which things they are, and what they need besides. · Вызовы и конструкции <code>seen, coming, is_some_and, elapsed, extend, filter</code>
- [L290](../../../native/hots-native-app/src/map_editor/sync.rs#L290) <code>fn Editor::put_right(&amp;mut self, engine: &amp;mut Engine)</code> After loops have gone by: what walked away, was hurt or fell stands as the map has it. · Вызовы и конструкции <code>seen, find, missing, stands, is_some_and, unit</code>
- [L316](../../../native/hots-native-app/src/map_editor/sync.rs#L316) <code>fn Editor::find_again(&amp;mut self, engine: &amp;Engine)</code> The engine&#x27;s units are other ones now, or have other numbers: found again by what they are. · Вызовы и конструкции <code>clear, all_things, for_each, asked, seen, made</code>
- [L327](../../../native/hots-native-app/src/map_editor/sync.rs#L327) <code>pub(super) fn Editor::go_on(&amp;mut self, engine: &amp;mut Engine)</code> Вызовы и конструкции <code>read_the_book, load, Opening, elapsed, from_millis, now</code>
- [L401](../../../native/hots-native-app/src/map_editor/sync.rs#L401) <code>pub(super) fn Editor::stands(&amp;self, engine: &amp;Engine) -&gt; bool</code> All that was put on the map is there. · Вызовы и конструкции <code>is_empty, coming, is_none</code>
- [L406](../../../native/hots-native-app/src/map_editor/sync.rs#L406) <code>pub(super) fn Editor::begin_trial(&amp;mut self, engine: &amp;mut Engine) -&gt; bool</code> The map is played as it is. The way back goes to the loop after this one: with it come all the orders given while the match stood. False: something is still on its way. · Вызовы и конструкции <code>show_all_layers, stands, max, seen, send, Undecor</code>
- [L420](../../../native/hots-native-app/src/map_editor/sync.rs#L420) <code>fn Editor::camps(&amp;self, engine: &amp;mut Engine)</code> They come after the loop the way back goes to: with it they are gone again. · Вызовы и конструкции <code>things, filter, is_camp, take, figures, for_each</code>
- [L426](../../../native/hots-native-app/src/map_editor/sync.rs#L426) <code>pub(super) fn Editor::end_trial(&amp;mut self, engine: &amp;mut Engine)</code> Вызовы и конструкции <code>is_empty, send, Seek, Back, now</code>
- [L438](../../../native/hots-native-app/src/map_editor/sync.rs#L438) <code>pub(super) fn Editor::event(&amp;mut self, event: &amp;Event)</code> Вызовы и конструкции <code>event, Back, refused, went_back, now</code>

## [native/hots-native-app/src/map_editor/through.rs](../../../native/hots-native-app/src/map_editor/through.rs)

The draft of the ground lies over the engine&#x27;s picture and would hide what stands on it. So the things are shown once more over the draft:

Типы и модули <code>Mask, tests</code>

- [L20](../../../native/hots-native-app/src/map_editor/through.rs#L20) <code>fn Mask::new(place: Rect) -&gt; Self</code> Вызовы и конструкции <code>width, height, ceil, max</code>
- [L24](../../../native/hots-native-app/src/map_editor/through.rs#L24) <code>fn Mask::mark(&amp;mut self, piece: Rect)</code> Вызовы и конструкции <code>max, min, let, clamp, ceil, fill</code>
- [L36](../../../native/hots-native-app/src/map_editor/through.rs#L36) <code>fn Mask::pieces(&amp;self) -&gt; Vec&lt;Rect&gt;</code> Runs of the marked squares; one that goes on just so in the next row is one piece with it. · Вызовы и конструкции <code>from_min_max, iter_mut, find, rect</code>
- [L74](../../../native/hots-native-app/src/map_editor/through.rs#L74) <code>pub(super) fn Editor::things_on_the_screen(&amp;self, eye: &amp;Eye, place: Rect) -&gt; Vec&lt;Rect&gt;</code> Where the things are seen on the screen. &#96;place&#96;: the part of it the map is on. · Вызовы и конструкции <code>expand, real, height, filter, contains, map_or</code>
- [L128](../../../native/hots-native-app/src/map_editor/through.rs#L128) <code>fn the_pieces_are_what_was_marked_and_lie_nowhere_twice()</code> Вызовы и конструкции <code>from_min_size, mark, let, pieces, filter, count</code>

## [native/hots-native-app/src/map_editor/toolbar.rs](../../../native/hots-native-app/src/map_editor/toolbar.rs)

The rows around the picture: the tools and the map&#x27;s own buttons above it, the line with the pointer&#x27;s place and what can be pressed below it.

- [L14](../../../native/hots-native-app/src/map_editor/toolbar.rs#L14) <code>pub(super) fn Editor::tools(&amp;mut self, ui: &amp;egui::Ui, place: Rect)</code> The row of tools at the top of the picture. · Вызовы и конструкции <code>pal, width, clamp, center_top, order, pivot</code>
- [L131](../../../native/hots-native-app/src/map_editor/toolbar.rs#L131) <code>fn Editor::saved_text(&amp;self) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>is_some</code>
- [L141](../../../native/hots-native-app/src/map_editor/toolbar.rs#L141) <code>fn Editor::map_menu(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>menu_button, semibold, set_width, menu_item, clicked, open</code>
- [L192](../../../native/hots-native-app/src/map_editor/toolbar.rs#L192) <code>fn Editor::grid_menu(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>number, real, menu_button, size, color, set_width</code>
- [L264](../../../native/hots-native-app/src/map_editor/toolbar.rs#L264) <code>fn Editor::symmetry_menu(&amp;mut self, ui: &amp;mut egui::Ui, narrow: bool)</code> Вызовы и конструкции <code>find, map_or, menu_button, size, pal, set_width</code>
- [L327](../../../native/hots-native-app/src/map_editor/toolbar.rs#L327) <code>pub(super) fn Editor::trial(&amp;mut self, ui: &amp;egui::Ui, place: Rect, in_a_room: bool)</code> While the map is tried: what it is, and the way back. · Вызовы и конструкции <code>pal, order, pivot, fixed_pos, left_top, splat</code>
- [L354](../../../native/hots-native-app/src/map_editor/toolbar.rs#L354) <code>pub(super) fn Editor::status_line(&amp;mut self, ui: &amp;mut egui::Ui, engine: &amp;Engine)</code> Under the picture, in the place of the match&#x27;s run. · Вызовы и конструкции <code>pal, layer_frame, inner_margin, symmetric, show, set_min_size</code>
- [L548](../../../native/hots-native-app/src/map_editor/toolbar.rs#L548) <code>fn short_hint(tool: Tool, hint: &amp;str) -&gt; &amp;str</code> Вызовы и конструкции <code>split, next, unwrap_or_default, starts_with, contains</code>

## [native/hots-native-app/src/map_editor/tools.rs](../../../native/hots-native-app/src/map_editor/tools.rs)

What the pointer and the keys do to the map.

Типы и модули <code>Tool, Under, Press, Way, Drag</code>

- [L50](../../../native/hots-native-app/src/map_editor/tools.rs#L50) <code>pub fn Under::at(&amp;self) -&gt; Option&lt;At&gt;</code>
- [L55](../../../native/hots-native-app/src/map_editor/tools.rs#L55) <code>pub(super) fn look(guard: &amp;mut hots_map_project::Guard, to: At)</code> He turns to a place, by whole fives of degrees. · Вызовы и конструкции <code>minus, real, hypot, atan2, to_degrees, round</code>
- [L61](../../../native/hots-native-app/src/map_editor/tools.rs#L61) <code>fn at([x, y, _]: [f32; 3]) -&gt; At</code>
- [L95](../../../native/hots-native-app/src/map_editor/tools.rs#L95) <code>pub(super) fn Editor::let_go(&amp;mut self)</code> Вызовы и конструкции <code>drop_all</code>
- [L102](../../../native/hots-native-app/src/map_editor/tools.rs#L102) <code>pub(super) fn Editor::drop_all(&amp;mut self)</code> What the hand has begun on the ground has not been. · Вызовы и конструкции <code>settle_the_whole, drop_the_stroke, drop_the_drawing, drop_the_line, drop_the_strewing, drop_the_area</code>
- [L113](../../../native/hots-native-app/src/map_editor/tools.rs#L113) <code>pub(super) fn Editor::caught(&amp;self, at: At, free: bool, without: &amp;[Id]) -&gt; (At, [Option&lt;At&gt;; 2])</code> Where a thing put there is caught, and what led it. · Вызовы и конструкции <code>things, filter, contains, let, in_line, place</code>
- [L122](../../../native/hots-native-app/src/map_editor/tools.rs#L122) <code>pub(super) fn Editor::thing_at(&amp;self, at: At, units: &amp;[u32]) -&gt; Option&lt;Id&gt;</code> Вызовы и конструкции <code>is_none_or, is_out_of_reach, filter_map, thing, find, real</code>
- [L145](../../../native/hots-native-app/src/map_editor/tools.rs#L145) <code>pub(super) fn Editor::middle(&amp;self) -&gt; Option&lt;At&gt;</code> What the chosen ones turn about. · Вызовы и конструкции <code>middle</code>
- [L152](../../../native/hots-native-app/src/map_editor/tools.rs#L152) <code>fn Editor::turn_step(&amp;self, things: &amp;[Thing], free: bool) -&gt; f64</code> How far those can be turned at once, in degrees. · Вызовы и конструкции <code>real, map_or, step, name, degrees</code>
- [L156](../../../native/hots-native-app/src/map_editor/tools.rs#L156) <code>pub(super) fn Editor::chosen_things(&amp;self) -&gt; Vec&lt;Thing&gt;</code> Вызовы и конструкции <code>filter_map, cloned</code>
- [L162](../../../native/hots-native-app/src/map_editor/tools.rs#L162) <code>pub(super) fn Editor::shift(&amp;mut self, by: At)</code> ---- edits · Вызовы и конструкции <code>let, shift, changed</code>
- [L168](../../../native/hots-native-app/src/map_editor/tools.rs#L168) <code>fn Editor::move_there(&amp;mut self, by: At, facing: Option&lt;Angle&gt;)</code> The chosen ones where they were dragged: one alone is joined to its like, or stands on what is under it. · Вызовы и конструкции <code>chosen_things, is_unit, is_camp, set_down, plus, is_some_and</code>
- [L183](../../../native/hots-native-app/src/map_editor/tools.rs#L183) <code>pub(super) fn Editor::turn(&amp;mut self, by: Angle)</code> Вызовы и конструкции <code>let, middle, turn, changed</code>
- [L188](../../../native/hots-native-app/src/map_editor/tools.rs#L188) <code>pub(super) fn Editor::change(&amp;mut self, name: &amp;str, how: impl Fn(&amp;mut Thing))</code> Вызовы и конструкции <code>let, change, changed</code>
- [L193](../../../native/hots-native-app/src/map_editor/tools.rs#L193) <code>pub(super) fn Editor::remove(&amp;mut self)</code> Вызовы и конструкции <code>let, take, remove, changed</code>
- [L198](../../../native/hots-native-app/src/map_editor/tools.rs#L198) <code>pub(super) fn Editor::pairs(&amp;mut self, joined: bool)</code> Вызовы и конструкции <code>let, join, part, changed</code>
- [L203](../../../native/hots-native-app/src/map_editor/tools.rs#L203) <code>pub(super) fn Editor::undo(&amp;mut self)</code> Вызовы и конструкции <code>drop_all, undo, went</code>
- [L208](../../../native/hots-native-app/src/map_editor/tools.rs#L208) <code>pub(super) fn Editor::redo(&amp;mut self)</code> Вызовы и конструкции <code>drop_all, redo, went</code>
- [L213](../../../native/hots-native-app/src/map_editor/tools.rs#L213) <code>pub(super) fn Editor::go_to(&amp;mut self, done: usize)</code> Вызовы и конструкции <code>drop_all, go_to, went</code>
- [L220](../../../native/hots-native-app/src/map_editor/tools.rs#L220) <code>fn Editor::went(&amp;mut self, changes: Vec&lt;hots_map_project::Change&gt;)</code> Through the history: a step may have been one of the ground alone. · Вызовы и конструкции <code>changed, look_at_the_draft, touched</code>
- [L229](../../../native/hots-native-app/src/map_editor/tools.rs#L229) <code>pub(super) fn Editor::pick(&amp;mut self, name: &amp;str)</code> ---- the hand One of the palette&#x27;s comes into the hand. · Вызовы и конструкции <code>map_or, any, owner_of, hero, heroes, start</code>
- [L245](../../../native/hots-native-app/src/map_editor/tools.rs#L245) <code>fn Editor::owner_of(&amp;self, name: &amp;str) -&gt; u8</code> What only bars the way is nobody&#x27;s, as on the game&#x27;s own maps. · Вызовы и конструкции <code>sort, any, is_unseen, troops</code>
- [L250](../../../native/hots-native-app/src/map_editor/tools.rs#L250) <code>pub(super) fn Editor::is_unseen(&amp;self, name: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>entry, is_some_and</code>
- [L254](../../../native/hots-native-app/src/map_editor/tools.rs#L254) <code>pub(super) fn Editor::pick_decor(&amp;mut self, name: &amp;str, variation: u16, scale: f64)</code> A decoration comes into the hand: its name in the data and which of its models. · Вызовы и конструкции <code>hold, decor, Fixed, vary_the_hand</code>
- [L259](../../../native/hots-native-app/src/map_editor/tools.rs#L259) <code>pub(super) fn Editor::pick_camp(&amp;mut self, kind: CampKind)</code> Вызовы и конструкции <code>hold, name, camp</code>
- [L262](../../../native/hots-native-app/src/map_editor/tools.rs#L262) <code>fn Editor::hold(&amp;mut self, name: &amp;str, thing: Thing)</code> Вызовы и конструкции <code>one</code>
- [L266](../../../native/hots-native-app/src/map_editor/tools.rs#L266) <code>pub(super) fn Editor::take_side(&amp;mut self, side: Side)</code> The palette&#x27;s side was changed: what comes from there changes with it. · Вызовы и конструкции <code>first, is_some_and, filter, pick, Unit, one</code>
- [L278](../../../native/hots-native-app/src/map_editor/tools.rs#L278) <code>pub(super) fn Editor::take_like(&amp;mut self, id: Id)</code> The same as this one, to put more of it. · Вызовы и конструкции <code>cloned, name, one</code>
- [L285](../../../native/hots-native-app/src/map_editor/tools.rs#L285) <code>fn Editor::with_players(&amp;self, things: Vec&lt;Thing&gt;) -&gt; (Vec&lt;Thing&gt;, usize)</code> Every hero belongs to a player of his own: the first of the side that has none. · Вызовы и конструкции <code>things, filter, Hero, into_iter, filter_map, contains</code>
- [L304](../../../native/hots-native-app/src/map_editor/tools.rs#L304) <code>pub(super) fn Editor::in_hand(&amp;self, at: At, free: bool) -&gt; (Vec&lt;Thing&gt;, [Option&lt;At&gt;; 2])</code> What the hand would put there: a decoration alone joins the end of another of its set, the rest is caught by the grid. · Вызовы и конструкции <code>let, joint_for, set_down, height_there, is_some, caught</code>
- [L317](../../../native/hots-native-app/src/map_editor/tools.rs#L317) <code>pub(super) fn Editor::put_there(&amp;mut self, at: At, free: bool, more: bool)</code> Вызовы и конструкции <code>put_all, in_hand</code>
- [L321](../../../native/hots-native-app/src/map_editor/tools.rs#L321) <code>pub(super) fn Editor::put(&amp;mut self, at: At, more: bool)</code> What is in the hand is put just there. &#96;more&#96;: the hand keeps it. · Вызовы и конструкции <code>put_all</code>
- [L324](../../../native/hots-native-app/src/map_editor/tools.rs#L324) <code>fn Editor::put_all(&amp;mut self, things: Vec&lt;Thing&gt;, more: bool)</code> Вызовы и конструкции <code>let, with_players, say, filter, is_camp, count</code>
- [L350](../../../native/hots-native-app/src/map_editor/tools.rs#L350) <code>pub(super) fn Editor::copy(&amp;mut self) -&gt; Option&lt;String&gt;</code> The chosen ones as a text: another client can take them too. · Вызовы и конструкции <code>is_empty, to_string, say</code>
- [L360](../../../native/hots-native-app/src/map_editor/tools.rs#L360) <code>pub(super) fn Editor::paste(&amp;mut self, text: &amp;str)</code> Вызовы и конструкции <code>is_empty, say</code>
- [L366](../../../native/hots-native-app/src/map_editor/tools.rs#L366) <code>pub(super) fn Editor::again_beside(&amp;mut self)</code> Вызовы и конструкции <code>middle, filter, is_empty, real, max, replace</code>
- [L375](../../../native/hots-native-app/src/map_editor/tools.rs#L375) <code>pub(super) fn Editor::turn_what_is_held(&amp;mut self, steps: i32, free: bool)</code> Вызовы и конструкции <code>filter, turn_step, turn, is_empty, chosen_things</code>
- [L385](../../../native/hots-native-app/src/map_editor/tools.rs#L385) <code>fn Editor::mirror(&amp;mut self, by: Symmetry)</code> Вызовы и конструкции <code>filter, mirror</code>
- [L390](../../../native/hots-native-app/src/map_editor/tools.rs#L390) <code>pub(super) fn Editor::choose_at(&amp;mut self, at: At)</code> Вызовы и конструкции <code>thing_at, into_iter</code>
- [L396](../../../native/hots-native-app/src/map_editor/tools.rs#L396) <code>pub(super) fn Editor::keys(&amp;mut self, ui: &amp;egui::Ui, app: &amp;mut NativeApp, engine: &amp;Engine)</code> ---- keys · Вызовы и конструкции <code>ctx, wants_keyboard_input, is_some, let, input_mut, retain</code>
- [L544](../../../native/hots-native-app/src/map_editor/tools.rs#L544) <code>pub(super) fn Editor::pointer(&amp;mut self, ui: &amp;egui::Ui, response: &amp;egui::Response, engine: &amp;Engine, whole: Rect, size: Vec2, elsewhere: bool)</code> ---- the pointer · Вызовы и конструкции <code>cameras, hover_pos, filter, contains, meets, brush_on</code>
- [L635](../../../native/hots-native-app/src/map_editor/tools.rs#L635) <code>fn Editor::pressed(&amp;mut self, press: Press, ground: Option&lt;At&gt;, units: &amp;[u32], free: bool)</code> Вызовы и конструкции <code>is_asking, answer, is_pathing, go_there, caught, end_near</code>
- [L696](../../../native/hots-native-app/src/map_editor/tools.rs#L696) <code>fn Editor::drag_on(&amp;mut self, engine: &amp;Engine, whole: Rect, latest: Option&lt;Pos2&gt;, down: bool, free: bool, ask: impl Fn(Pos2) -&gt; u64)</code> Вызовы и конструкции <code>take, unwrap_or, distance, choose_in_frame, put_there, is_none</code>
- [L782](../../../native/hots-native-app/src/map_editor/tools.rs#L782) <code>fn Editor::chain(&amp;self, from: At, to: At) -&gt; Vec&lt;Thing&gt;</code> The hand&#x27;s decoration again and again, end to end, or a wall of what bars the way; empty: it is none of those that are joined, or a bend. · Вызовы и конструкции <code>let, Unit, is_unseen, row, into_iter, Decor</code>
- [L793](../../../native/hots-native-app/src/map_editor/tools.rs#L793) <code>fn Editor::end_near(&amp;self, at: At) -&gt; Option&lt;At&gt;</code> The end of one that stands and is of the hand&#x27;s set: a new row goes on from there. · Вызовы и конструкции <code>Decor, entry, piece, real, first, minus</code>
- [L810](../../../native/hots-native-app/src/map_editor/tools.rs#L810) <code>pub(super) fn Editor::dragged(&amp;self) -&gt; Vec&lt;Thing&gt;</code> Where a thing is to be while it is dragged. · Вызовы и конструкции <code>let, filter, chosen_things, unwrap_or, set_down, plus</code>

## [native/hots-native-app/src/map_editor/vary.rs](../../../native/hots-native-app/src/map_editor/vary.rs)

Chance: which of a decoration&#x27;s models comes next, how it is turned, how large it is; and the critters that go about while the map is tried.

Типы и модули <code>Varied, Luck, Roaming</code>

- [L21](../../../native/hots-native-app/src/map_editor/vary.rs#L21) <code>fn Varied::default() -&gt; Self</code>
- [L26](../../../native/hots-native-app/src/map_editor/vary.rs#L26) <code>pub fn Varied::is_any(&amp;self) -&gt; bool</code>
- [L32](../../../native/hots-native-app/src/map_editor/vary.rs#L32) <code>fn Luck::default() -&gt; Self</code> Вызовы и конструкции <code>Self, Chance, now, duration_since, map_or, as_nanos</code>
- [L46](../../../native/hots-native-app/src/map_editor/vary.rs#L46) <code>fn Editor::looks(&amp;self, name: &amp;str) -&gt; Vec&lt;u16&gt;</code> The numbers of a decoration&#x27;s models that may stand for each other. Pieces of a set (a fence, rails) may not: their ends would not meet. · Вызовы и конструкции <code>entry, filter, is_none, map_or</code>
- [L50](../../../native/hots-native-app/src/map_editor/vary.rs#L50) <code>fn Editor::vary(&amp;mut self, thing: &amp;mut Thing, how: Varied)</code> Вызовы и конструкции <code>looks, name, next, Decor, into_iter, filter</code>
- [L67](../../../native/hots-native-app/src/map_editor/vary.rs#L67) <code>pub(super) fn Editor::vary_the_hand(&amp;mut self, how: Varied)</code> The next one the hand puts is another one, as far as the user has left it to chance. · Вызовы и конструкции <code>let, is_any, is_decor, vary, one</code>
- [L77](../../../native/hots-native-app/src/map_editor/vary.rs#L77) <code>pub(super) fn Editor::vary_the_chosen(&amp;mut self, how: Varied) -&gt; bool</code> The chosen decorations get others of their models, turns, sizes: one step. False: none of them is a decoration. · Вызовы и конструкции <code>copied, filter, is_some_and, filter_map, cloned, into_iter</code>
- [L95](../../../native/hots-native-app/src/map_editor/vary.rs#L95) <code>pub(super) fn Editor::roam(&amp;mut self, engine: &amp;mut Engine)</code> While the map is tried its critters go about: the data lets only some of them walk a step or two by themselves. · Вызовы и конструкции <code>clear, now, all_things, filter, sort, name</code>

## [native/hots-native-app/src/map_editor/whole.rs](../../../native/hots-native-app/src/map_editor/whole.rs)

The ground of the whole map at once (hots-map-project, sculpt.rs): hills out of a map of noise, rain and slides, textures by how steep and how high

Типы и модули <code>Work, Told, Numbers, Begun, Whole</code>

- [L37](../../../native/hots-native-app/src/map_editor/whole.rs#L37) <code>fn Numbers::default() -&gt; Self</code>
- [L42](../../../native/hots-native-app/src/map_editor/whole.rs#L42) <code>fn Numbers::is_nothing(&amp;self) -&gt; bool</code>
- [L45](../../../native/hots-native-app/src/map_editor/whole.rs#L45) <code>fn Numbers::sculpt(&amp;self) -&gt; Sculpt</code> Вызовы и конструкции <code>then, to_radians, tan</code>
- [L74](../../../native/hots-native-app/src/map_editor/whole.rs#L74) <code>pub fn Whole::is_down(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_some</code>
- [L77](../../../native/hots-native-app/src/map_editor/whole.rs#L77) <code>pub fn Whole::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>is_some, is_none_or</code>
- [L92](../../../native/hots-native-app/src/map_editor/whole.rs#L92) <code>fn Editor::layers_of_the_map(&amp;mut self) -&gt; Vec&lt;Layer&gt;</code> The textures an open ground of this map would have: of the family that has the most of them in the map&#x27;s list. · Вызовы и конструкции <code>slots, any, eq_ignore_ascii_case, max_by_key, dress, filter</code>
- [L106](../../../native/hots-native-app/src/map_editor/whole.rs#L106) <code>fn Editor::begin_the_whole(&amp;mut self) -&gt; bool</code> From here on the draft follows the numbers. · Вызовы и конструкции <code>is_some, ground_paint, filter, is_known, sides, below</code>
- [L122](../../../native/hots-native-app/src/map_editor/whole.rs#L122) <code>pub(super) fn Editor::go_on_with_the_whole(&amp;mut self, context: &amp;egui::Context)</code> Every picture: what was reckoned comes onto the draft, and what was changed since then is asked for. · Вызовы и конструкции <code>try_recv, load_texture, from_gray, sculpted, look_at_the_draft, filter</code>
- [L153](../../../native/hots-native-app/src/map_editor/whole.rs#L153) <code>pub(super) fn Editor::settle_the_whole(&amp;mut self)</code> What the draft shows is the map&#x27;s own now, one step of it. · Вызовы и конструкции <code>take, settled, touched</code>
- [L164](../../../native/hots-native-app/src/map_editor/whole.rs#L164) <code>fn Editor::drop_the_whole(&amp;mut self)</code> ... or it has not been. · Вызовы и конструкции <code>take, sculpted, look_at_the_draft</code>
- [L173](../../../native/hots-native-app/src/map_editor/whole.rs#L173) <code>pub(super) fn Editor::whole_panel(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette)</code> Вызовы и конструкции <code>spacing_mut, vec2, is_known, label, color, layers_of_the_map</code>
- [L247](../../../native/hots-native-app/src/map_editor/whole.rs#L247) <code>fn Editor::layers(&amp;mut self, ui: &amp;mut egui::Ui, p: &amp;Palette, layers: &amp;mut Vec&lt;Layer&gt;)</code> Вызовы и конструкции <code>label, size, color, slots, let, iter_mut</code>
- [L297](../../../native/hots-native-app/src/map_editor/whole.rs#L297) <code>pub(super) fn Editor::whole_told(&amp;mut self, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> &#96;engine editor whole open &#124; hills&#124;ridges&#124;dunes&#124;terraces&#124;canyons&#124;even &#124; height N &#124; size N &#124; sunk N &#124; detail N &#124; bend N &#124; seed N &#124; rain N &#124; slides N &#124; steep N &#124; dress &#124; apply &#124; drop&#96; · Вызовы и конструкции <code>let, split_once, unwrap_or, trim, map_err, let_go</code>
- [L336](../../../native/hots-native-app/src/map_editor/whole.rs#L336) <code>fn told(layer: &amp;Layer) -&gt; String</code> Where it lies, in a few words. · Вызовы и конструкции <code>is_empty, join</code>
- [L351](../../../native/hots-native-app/src/map_editor/whole.rs#L351) <code>fn percent(ui: &amp;mut egui::Ui, p: &amp;Palette, label: &amp;str, value: &amp;mut f64)</code> Вызовы и конструкции <code>slider, abs</code>
- [L360](../../../native/hots-native-app/src/map_editor/whole.rs#L360) <code>fn limits(ui: &amp;mut egui::Ui, p: &amp;Palette, layer: &amp;mut Layer)</code> The limits of a layer. A limit at the end of its slider is none. · Вызовы и конструкции <code>fill, with_alpha, corner_radius, inner_margin, same, show</code>

## [native/hots-native-app/src/map_facts.rs](../../../native/hots-native-app/src/map_facts.rs)

What the client knows of this moment, on the minimap that stands in a panel or a window of its own (engine_map.rs, engine_map_window.rs): the

Типы и модули <code>Part, Hero, Lane, Camp, Facts, Ways, Mark, tests</code>

- [L23](../../../native/hots-native-app/src/map_facts.rs#L23) <code>pub fn side(player: u8) -&gt; Color32</code>
- [L38](../../../native/hots-native-app/src/map_facts.rs#L38) <code>pub fn Part::meta(self) -&gt; (&amp;&#x27;static str, &amp;&#x27;static str)</code>
- [L97](../../../native/hots-native-app/src/map_facts.rs#L97) <code>pub fn facts(engine: &amp;mut Engine, names: &amp;[String], shows: [bool; PARTS.len()]) -&gt; Facts</code> Вызовы и конструкции <code>seen, position, unwrap_or, take, map_or, time</code>
- [L172](../../../native/hots-native-app/src/map_facts.rs#L172) <code>fn arc(at: [f32; 2], radius: f32, part: f32, color: Color32, width: f32) -&gt; Mark</code> Part of a circle, from the top on and with the clock. · Вызовы и конструкции <code>ceil, max, let, sin_cos</code>
- [L181](../../../native/hots-native-app/src/map_facts.rs#L181) <code>fn of_life(life: f32) -&gt; Color32</code> Green when whole, red when nearly gone. · Вызовы и конструкции <code>mix, from_rgb, clamp</code>
- [L184](../../../native/hots-native-app/src/map_facts.rs#L184) <code>fn thousands(value: f32) -&gt; String</code> Вызовы и конструкции <code>replace</code>
- [L191](../../../native/hots-native-app/src/map_facts.rs#L191) <code>pub fn places([left, top, right, bottom]: [f32; 4], sides: [f32; 2], scale: f32, table: bool) -&gt; ([f32; 4], Option&lt;[f32; 4]&gt;)</code> The map&#x27;s place in what there is, as large as its sides allow, and the table&#x27;s, when it is wanted and there is room. · Вызовы и конструкции <code>let, min, round, floor, max</code>
- [L210](../../../native/hots-native-app/src/map_facts.rs#L210) <code>pub fn marks(facts: &amp;Facts, map: [f32; 4], pixel: impl Fn([f32; 2]) -&gt; [f32; 2], scale: f32, table: Option&lt;[f32; 4]&gt;) -&gt; Vec&lt;Mark&gt;</code> All of it. &#96;map&#96;: the map&#x27;s place, &#96;pixel&#96;: where a place of the world lies, &#96;scale&#96;: of the screen, &#96;table&#96;: the place beside the map. · Вызовы и конструкции <code>clamp, let, lines, count, max, chars</code>
- [L307](../../../native/hots-native-app/src/map_facts.rs#L307) <code>fn table(facts: &amp;Facts, [left, top, right, bottom]: [f32; 4], scale: f32, out: &amp;mut Vec&lt;Mark&gt;)</code> Вызовы и конструкции <code>sort_by, map_or, total_cmp, shows, clear, is_empty</code>
- [L407](../../../native/hots-native-app/src/map_facts.rs#L407) <code>pub fn paint(painter: &amp;crate::egui::Painter, marks: Vec&lt;Mark&gt;, faces: &amp;[Option&lt;crate::egui::TextureId&gt;])</code> With egui, in points. · Вызовы и конструкции <code>add, line, into_iter, circle_filled, rect_filled, from_min_max</code>
- [L451](../../../native/hots-native-app/src/map_facts.rs#L451) <code>fn the_table_stands_beside_a_map_that_stays_large()</code> Вызовы и конструкции <code>let, places, expect, is_none</code>
- [L460](../../../native/hots-native-app/src/map_facts.rs#L460) <code>fn all_of_it_stays_in_its_place()</code> Вызовы и конструкции <code>then_some, let, places, marks, fold</code>

## [native/hots-native-app/src/numpad.rs](../../../native/hots-native-app/src/numpad.rs)

The numeric pad has keys of its own in the game: it goes by Windows&#x27; number of a key, and there &#96;NumPad1&#96; is another one than &#96;1&#96;. egui takes both

Типы и модули <code>tests</code>

- [L19](../../../native/hots-native-app/src/numpad.rs#L19) <code>pub fn hear(message: *const c_void) -&gt; bool</code> Every message of the client&#x27;s windows before winit has it. It goes on to winit whatever it is. · Вызовы и конструкции <code>any, lock, unwrap_or_else, into_inner</code>
- [L38](../../../native/hots-native-app/src/numpad.rs#L38) <code>fn egui_says(key: u16, event: &amp;Event) -&gt; bool</code> What egui is told of this key: by its place, else by what stands on it. · Вызовы и конструкции <code>unwrap_or, is_none</code>
- [L51](../../../native/hots-native-app/src/numpad.rs#L51) <code>pub fn put_right(raw: &amp;mut RawInput)</code> Вызовы и конструкции <code>give_their_names, is_some_and, contains, is_a_way</code>
- [L65](../../../native/hots-native-app/src/numpad.rs#L65) <code>fn give_their_names(raw: &amp;mut RawInput)</code> Вызовы и конструкции <code>take, lock, unwrap_or_else, into_inner, skip, position</code>
- [L88](../../../native/hots-native-app/src/numpad.rs#L88) <code>fn is_a_way(key: Key) -&gt; bool</code>
- [L97](../../../native/hots-native-app/src/numpad.rs#L97) <code>fn key(key: Key, place: Option&lt;Key&gt;, pressed: bool) -&gt; Event</code>
- [L100](../../../native/hots-native-app/src/numpad.rs#L100) <code>fn names(raw: &amp;RawInput) -&gt; Vec&lt;(Key, Option&lt;Key&gt;, bool)&gt;</code> Вызовы и конструкции <code>filter_map</code>
- [L104](../../../native/hots-native-app/src/numpad.rs#L104) <code>fn the_pad_is_no_row_of_digits()</code> Вызовы и конструкции <code>WPARAM, hear, cast, send, key, put_right</code>

## [native/hots-native-app/src/particle.wgsl](../../../native/hots-native-app/src/particle.wgsl)

Шейдер графического конвейера

- [L114](../../../native/hots-native-app/src/particle.wgsl#L114) <code>fn phased_float(start: f32, middle: f32, finish: f32, t: f32, midpoint: f32) -&gt; f32 {</code>
- [L121](../../../native/hots-native-app/src/particle.wgsl#L121) <code>fn hash(value: f32) -&gt; f32 {</code>
- [L125](../../../native/hots-native-app/src/particle.wgsl#L125) <code>fn random_sphere(seed_a: f32, seed_b: f32) -&gt; vec3&lt;f32&gt; {</code>
- [L132](../../../native/hots-native-app/src/particle.wgsl#L132) <code>fn bind_pose_vector(local: vec3&lt;f32&gt;) -&gt; vec3&lt;f32&gt; {</code>
- [L138](../../../native/hots-native-app/src/particle.wgsl#L138) <code>fn choose_channel(texel: vec4&lt;f32&gt;, source: f32) -&gt; vec4&lt;f32&gt; {</code>
- [L151](../../../native/hots-native-app/src/particle.wgsl#L151) <code>fn choose_opacity_channel(texel: vec4&lt;f32&gt;, source: f32) -&gt; f32 {</code>
- [L159](../../../native/hots-native-app/src/particle.wgsl#L159) <code>fn particle_layer_math(</code>
- [L197](../../../native/hots-native-app/src/particle.wgsl#L197) <code>fn move_layer_uv(uv: vec2&lt;f32&gt;, offset_tiling: vec4&lt;f32&gt;, angle: f32, flags: u32) -&gt; vec2&lt;f32&gt; {</code>
- [L208](../../../native/hots-native-app/src/particle.wgsl#L208) <code>fn transformed_layer_uv(base_uv: vec2&lt;f32&gt;) -&gt; vec2&lt;f32&gt; {</code>
- [L224](../../../native/hots-native-app/src/particle.wgsl#L224) <code>fn flipbook_uv(local_uv: vec2&lt;f32&gt;, columns: f32, rows: f32, frame_value: f32) -&gt; vec2&lt;f32&gt; {</code>
- [L240](../../../native/hots-native-app/src/particle.wgsl#L240) <code>fn secondary_layer_uv(base_uv: vec2&lt;f32&gt;, slot: u32, particle_frame: f32) -&gt; vec2&lt;f32&gt; {</code>
- [L277](../../../native/hots-native-app/src/particle.wgsl#L277) <code>fn secondary_layer_math(texel_in: vec4&lt;f32&gt;, slot: u32) -&gt; vec4&lt;f32&gt; {</code>
- [L291](../../../native/hots-native-app/src/particle.wgsl#L291) <code>fn secondary_alpha_value(texel_in: vec4&lt;f32&gt;, slot: u32) -&gt; f32 {</code>
- [L295](../../../native/hots-native-app/src/particle.wgsl#L295) <code>fn combine_particle_layer(</code>
- [L317](../../../native/hots-native-app/src/particle.wgsl#L317) <code>fn retail_particle_fog_density(world: vec3&lt;f32&gt;) -&gt; f32 {</code>
- [L627](../../../native/hots-native-app/src/particle.wgsl#L627) <code>fn primary_layer_uv(base_uv: vec2&lt;f32&gt;, particle_frame: f32) -&gt; vec2&lt;f32&gt; {</code>
- [L684](../../../native/hots-native-app/src/particle.wgsl#L684) <code>fn particle_soft_depth_fade(input: ParticleOut) -&gt; f32 {</code>
- [L737](../../../native/hots-native-app/src/particle.wgsl#L737) <code>fn rail_fetch(code: u32) -&gt; vec4&lt;f32&gt; {</code>
- [L754](../../../native/hots-native-app/src/particle.wgsl#L754) <code>fn rail_particle_uv(input: ParticleOut) -&gt; vec2&lt;f32&gt; {</code>
- [L764](../../../native/hots-native-app/src/particle.wgsl#L764) <code>fn rail_sample(slot: u32, uv: vec2&lt;f32&gt;) -&gt; vec4&lt;f32&gt; {</code>
- [L773](../../../native/hots-native-app/src/particle.wgsl#L773) <code>fn rail_gradient(</code>
- [L789](../../../native/hots-native-app/src/particle.wgsl#L789) <code>fn shade_particle_rail(input: ParticleOut) -&gt; vec4&lt;f32&gt; {</code>

## [native/hots-native-app/src/places.rs](../../../native/hots-native-app/src/places.rs)

Where the client finds what is not inside it, and where it keeps what it makes.

- [L13](../../../native/hots-native-app/src/places.rs#L13) <code>pub fn project() -&gt; PathBuf</code> The project&#x27;s folder. A program for other computers has none: what looks for something there does not find it. · Вызовы и конструкции <code>cfg, kept, not, join</code>
- [L20](../../../native/hots-native-app/src/places.rs#L20) <code>pub fn local() -&gt; PathBuf</code> What the client makes for itself and can make again. · Вызовы и конструкции <code>kept, project, join</code>
- [L24](../../../native/hots-native-app/src/places.rs#L24) <code>pub fn kept() -&gt; PathBuf</code> The user&#x27;s folder of a program for other computers. · Вызовы и конструкции <code>var_os, or_else, join, unwrap_or_else</code>
- [L29](../../../native/hots-native-app/src/places.rs#L29) <code>pub fn game() -&gt; Option&lt;&amp;&#x27;static GameInstall&gt;</code> The installed game, looked for once. · Вызовы и конструкции <code>get_or_init, discover_installation</code>
- [L33](../../../native/hots-native-app/src/places.rs#L33) <code>pub fn game_build() -&gt; Option&lt;u32&gt;</code> Вызовы и конструкции <code>game, build, build_number</code>
- [L38](../../../native/hots-native-app/src/places.rs#L38) <code>pub fn data(build: u32) -&gt; Option&lt;PathBuf&gt;</code> The game&#x27;s data of a version: the installed game itself, for a version that is not the installed one with a folder laid over it (&#96;older&#96;). In the project&#x27;s folder every version has a copy of its own. · Вызовы и конструкции <code>game, filter, build, build_number, version, is_some</code>
- [L48](../../../native/hots-native-app/src/places.rs#L48) <code>pub fn older(build: u32) -&gt; Option&lt;PathBuf&gt;</code> What a version has in the place of files of the installed game, which is of another one (hots-game-data, older.rs). None: it is the installed one, or every version has its own data here. · Вызовы и конструкции <code>game_build, then, kept, join</code>
- [L56](../../../native/hots-native-app/src/places.rs#L56) <code>pub fn image() -&gt; Option&lt;Vec&lt;u8&gt;&gt;</code> Вызовы и конструкции <code>with_capacity, read_to_end</code>
- [L63](../../../native/hots-native-app/src/places.rs#L63) <code>pub fn image() -&gt; Option&lt;Vec&lt;u8&gt;&gt;</code>
- [L69](../../../native/hots-native-app/src/places.rs#L69) <code>pub fn unfit(builds: &amp;[u32]) -&gt; Option&lt;String&gt;</code> Why the engine cannot run beside the game that is installed here, in the user&#x27;s words. · Вызовы и конструкции <code>data, own_build, is_some, game, build, build_number</code>

## [native/hots-native-app/src/replay_passport.rs](../../../native/hots-native-app/src/replay_passport.rs)

What a replay&#x27;s file alone tells the client: the list of the user&#x27;s replays and the passport of a match beside its stream

Типы и модули <code>Row, tests</code>

- [L18](../../../native/hots-native-app/src/replay_passport.rs#L18) <code>pub fn schema() -&gt; Result&lt;ReplaySchema, String&gt;</code> How the values of a replay follow one another (scripts/build-replay-protocol.py). · Вызовы и конструкции <code>from_str, map_err</code>
- [L23](../../../native/hots-native-app/src/replay_passport.rs#L23) <code>pub fn files() -&gt; Vec&lt;PathBuf&gt;</code> The user&#x27;s replays, newest first: from the game&#x27;s folders, wherever Windows has moved Documents. · Вызовы и конструкции <code>files</code>
- [L27](../../../native/hots-native-app/src/replay_passport.rs#L27) <code>pub fn header(path: &amp;Path, schema: &amp;ReplaySchema) -&gt; Result&lt;ReplayHeader, String&gt;</code> Вызовы и конструкции <code>read, map_err, to_string</code>
- [L32](../../../native/hots-native-app/src/replay_passport.rs#L32) <code>pub fn image(build: u32) -&gt; PathBuf</code> The engine&#x27;s program image of a version; the version&#x27;s data lie in &#96;.codex-local/casc-NUMBER-view&#96;. · Вызовы и конструкции <code>local, join</code>
- [L40](../../../native/hots-native-app/src/replay_passport.rs#L40) <code>pub fn plays(build: u32) -&gt; bool</code> Is there all the engine needs for replays of this version? · Вызовы и конструкции <code>contains, data, is_some, image, with_extension, is_file</code>
- [L45](../../../native/hots-native-app/src/replay_passport.rs#L45) <code>pub fn builds() -&gt; Vec&lt;u32&gt;</code> All versions the engine can be started with here, the newest first. · Вызовы и конструкции <code>into_iter, filter, plays, read_dir, image, with_file_name</code>
- [L54](../../../native/hots-native-app/src/replay_passport.rs#L54) <code>pub fn own_build() -&gt; u32</code> The version of this run&#x27;s engine. The engine&#x27;s memory has one place in a process, so another version takes a new run. · Вызовы и конструкции <code>game_build, filter, plays, var, parse, or_else</code>
- [L61](../../../native/hots-native-app/src/replay_passport.rs#L61) <code>pub fn other_build(path: &amp;Path) -&gt; Option&lt;u32&gt;</code> The version a replay was recorded in, when the engine of this run is of another one. · Вызовы и конструкции <code>schema, header, filter, own_build</code>
- [L66](../../../native/hots-native-app/src/replay_passport.rs#L66) <code>fn walk(folder: &amp;Path, extension: &amp;str, found: &amp;mut Vec&lt;PathBuf&gt;)</code> Вызовы и конструкции <code>read_dir, let, flatten, path, is_dir, extension</code>
- [L85](../../../native/hots-native-app/src/replay_passport.rs#L85) <code>fn bytes(value: &amp;Value) -&gt; Vec&lt;u8&gt;</code> A blob of the replay: an array of bytes. · Вызовы и конструкции <code>as_array, into_iter, flatten, filter_map, try_from, as_u64</code>
- [L89](../../../native/hots-native-app/src/replay_passport.rs#L89) <code>fn text(value: &amp;Value) -&gt; String</code> Вызовы и конструкции <code>from_utf8_lossy, bytes, into_owned</code>
- [L103](../../../native/hots-native-app/src/replay_passport.rs#L103) <code>fn tracker(replay: &amp;StormReplay, schema: &amp;ReplaySchema) -&gt; Result&lt;Vec&lt;Row&gt;, String&gt;</code> Вызовы и конструкции <code>events, map_err, to_string, rsplit, next, unwrap_or_default</code>
- [L128](../../../native/hots-native-app/src/replay_passport.rs#L128) <code>pub fn map_title(path: &amp;Path) -&gt; Option&lt;String&gt;</code> The map&#x27;s name as the replay has it, in the language of the game that wrote it. · Вызовы и конструкции <code>open, schema, text, filter, is_empty</code>
- [L134](../../../native/hots-native-app/src/replay_passport.rs#L134) <code>pub fn passport(path: &amp;Path, schema: &amp;ReplaySchema) -&gt; Result&lt;Value, String&gt;</code> The match&#x27;s passport. · Вызовы и конструкции <code>open, map_err, to_string, tracker, as_array, cloned</code>
- [L202](../../../native/hots-native-app/src/replay_passport.rs#L202) <code>fn pools(rows: &amp;[Row], mut teams: BTreeMap&lt;u64, u64&gt;) -&gt; Vec&lt;Value&gt;</code> How many units of every type a side has at once at most; side 2 is nobody&#x27;s. · Вызовы и конструкции <code>insert, copied, unwrap_or, remove, as_str, side</code>
- [L231](../../../native/hots-native-app/src/replay_passport.rs#L231) <code>fn map(details: &amp;Value) -&gt; (Option&lt;PathBuf&gt;, Option&lt;String&gt;)</code> The map&#x27;s file in Battle.net&#x27;s cache (the last file the replay names) and the name of the installed map of the same battleground: the last &#96;mapmods&#96; mod among the map&#x27;s dependencies that an installed map is named after. · Вызовы и конструкции <code>as_array, into_iter, flatten, last, bytes, skip</code>
- [L286](../../../native/hots-native-app/src/replay_passport.rs#L286) <code>fn passports_agree()</code> The passports &#96;replay_simulate.py&#96; gives (a folder of &#96;*.units.json&#96;) against ours: &#96;PASSPORTS=&lt;folder&gt; cargo test -p tank-field-native passports -- --ignored --nocapture&#96; · Вызовы и конструкции <code>join, schema, files, let, read_dir, var</code>

## [native/hots-native-app/src/replay_session.rs](../../../native/hots-native-app/src/replay_session.rs)

Local replay list and metadata. The embedded engine opens the selected match.

Типы и модули <code>ReplayEntry, Listed, ReplayList</code>

- [L37](../../../native/hots-native-app/src/replay_session.rs#L37) <code>pub fn ReplayList::read() -&gt; Self</code> Вызовы и конструкции <code>let, channel, spawn, schema, send, Failed</code>
- [L80](../../../native/hots-native-app/src/replay_session.rs#L80) <code>pub fn ReplayList::is_reading(&amp;self) -&gt; bool</code>
- [L85](../../../native/hots-native-app/src/replay_session.rs#L85) <code>pub fn ReplayList::card(&amp;self, path: &amp;Path) -&gt; Option&lt;&amp;Arc&lt;Card&gt;&gt;</code> The card of a replay in the list. · Вызовы и конструкции <code>find</code>
- [L89](../../../native/hots-native-app/src/replay_session.rs#L89) <code>pub fn ReplayList::poll(&amp;mut self)</code> Вызовы и конструкции <code>try_recv, Entry, Card, get_mut, letters_of_nicks, Failed</code>

## [native/hots-native-app/src/runtime_ui_assets.rs](../../../native/hots-native-app/src/runtime_ui_assets.rs)

Read-only, on-demand UI textures from the installed game&#x27;s virtual filesystem.

Типы и модули <code>ImageResult, RuntimeUiAssets, UiTextureAudit, tests</code>

- [L24](../../../native/hots-native-app/src/runtime_ui_assets.rs#L24) <code>fn asset_key(path: &amp;str) -&gt; String</code> Вызовы и конструкции <code>replace, to_ascii_lowercase</code>
- [L28](../../../native/hots-native-app/src/runtime_ui_assets.rs#L28) <code>fn read_image( storage: &amp;hots_game_data::CascAssetStorage, path: &amp;str, ) -&gt; Result&lt;egui::ColorImage, String&gt;</code> Вызовы и конструкции <code>open_virtual, map_err, to_string, decode_rgba8, from_rgba_unmultiplied</code>
- [L95](../../../native/hots-native-app/src/runtime_ui_assets.rs#L95) <code>pub(crate) fn party_frame_candidates(hero_id: &amp;str, unit_type: &amp;str) -&gt; [String; 3]</code> Retail party-frame banner (top-bar hero art) for a catalog hero. Candidates follow the retail naming: CHero id first, then the unit name. · Вызовы и конструкции <code>strip_prefix, unwrap_or, to_ascii_lowercase, as_str</code>
- [L123](../../../native/hots-native-app/src/runtime_ui_assets.rs#L123) <code>pub(crate) fn audit( storage: &amp;hots_game_data::CascAssetStorage, mut paths: std::collections::BTreeMap&lt;String, Vec&lt;String&gt;&gt;, ) -&gt; Vec&lt;UiTextureAudit&gt;</code> Вызовы и конструкции <code>entry, or_default, into_iter, read_image, err</code>
- [L148](../../../native/hots-native-app/src/runtime_ui_assets.rs#L148) <code>fn RuntimeUiAssets::start(&amp;mut self, context: &amp;egui::Context)</code> Вызовы и конструкции <code>is_some, let, channel, spawn, open_ui_storage, recv</code>
- [L177](../../../native/hots-native-app/src/runtime_ui_assets.rs#L177) <code>fn RuntimeUiAssets::receive(&amp;mut self, context: &amp;egui::Context)</code> Вызовы и конструкции <code>try_recv, remove, starts_with, insert, load_texture</code>
- [L201](../../../native/hots-native-app/src/runtime_ui_assets.rs#L201) <code>pub(crate) fn RuntimeUiAssets::texture( &amp;mut self, context: &amp;egui::Context, path: &amp;str, ) -&gt; Option&lt;egui::TextureId&gt;</code> Вызовы и конструкции <code>receive, asset_key, ask</code>
- [L215](../../../native/hots-native-app/src/runtime_ui_assets.rs#L215) <code>pub(crate) fn RuntimeUiAssets::pixels(&amp;mut self, context: &amp;egui::Context, path: &amp;str) -&gt; Option&lt;egui::ColorImage&gt;</code> The picture itself, given away once. · Вызовы и конструкции <code>receive, asset_key, remove, is_none, ask</code>
- [L224](../../../native/hots-native-app/src/runtime_ui_assets.rs#L224) <code>fn RuntimeUiAssets::ask(&amp;mut self, context: &amp;egui::Context, path: String)</code> Вызовы и конструкции <code>contains, contains_key, start, try_send, insert, Full</code>
- [L243](../../../native/hots-native-app/src/runtime_ui_assets.rs#L243) <code>pub(crate) fn RuntimeUiAssets::handle(&amp;mut self, context: &amp;egui::Context, path: &amp;str) -&gt; Option&lt;egui::TextureHandle&gt;</code> The same picture, to be kept by who asks. · Вызовы и конструкции <code>texture, asset_key, cloned</code>
- [L248](../../../native/hots-native-app/src/runtime_ui_assets.rs#L248) <code>pub(crate) fn RuntimeUiAssets::failure(&amp;self, path: &amp;str) -&gt; Option&lt;&amp;str&gt;</code> Вызовы и конструкции <code>asset_key</code>
- [L258](../../../native/hots-native-app/src/runtime_ui_assets.rs#L258) <code>fn virtual_keys_preserve_directory_identity()</code> Вызовы и конструкции <code>asset_key</code>
- [L267](../../../native/hots-native-app/src/runtime_ui_assets.rs#L267) <code>fn full_queue_is_retried_without_losing_or_duplicating_a_request()</code> Вызовы и конструкции <code>let, sync_channel, texture, contains, try_recv, is_err</code>
- [L288](../../../native/hots-native-app/src/runtime_ui_assets.rs#L288) <code>fn completed_and_failed_requests_do_not_get_requeued()</code> Вызовы и конструкции <code>let, sync_channel, channel, texture, is_none, try_recv</code>
- [L330](../../../native/hots-native-app/src/runtime_ui_assets.rs#L330) <code>pub(crate) fn open_ui_storage() -&gt; Result&lt;(std::path::PathBuf, String, CascAssetStorage), String&gt;</code> Вызовы и конструкции <code>discover_installation, map_err, to_string, casc_cache_root, open, root</code>
- [L343](../../../native/hots-native-app/src/runtime_ui_assets.rs#L343) <code>pub(crate) fn open_ui_storage() -&gt; Result&lt;(std::path::PathBuf, String, CascAssetStorage), String&gt;</code> Вызовы и конструкции <code>cfg, android_app, ok_or, from_android_assets, asset_manager, map_err</code>

## [native/hots-native-app/src/scene_light.wgsl](../../../native/hots-native-app/src/scene_light.wgsl)

Шейдер графического конвейера

- [L61](../../../native/hots-native-app/src/scene_light.wgsl#L61) <code>fn map_light() -&gt; SurfaceLight {</code>
- [L74](../../../native/hots-native-app/src/scene_light.wgsl#L74) <code>fn light_region_uv(world: vec3&lt;f32&gt;) -&gt; vec2&lt;f32&gt; {</code>
- [L80](../../../native/hots-native-app/src/scene_light.wgsl#L80) <code>fn pixel_light(world: vec3&lt;f32&gt;) -&gt; SurfaceLight {</code>
- [L102](../../../native/hots-native-app/src/scene_light.wgsl#L102) <code>fn object_region_weights(origin: vec3&lt;f32&gt;) -&gt; vec4&lt;f32&gt; {</code>
- [L129](../../../native/hots-native-app/src/scene_light.wgsl#L129) <code>fn object_light(weights: vec4&lt;f32&gt;) -&gt; SurfaceLight {</code>

## [native/hots-native-app/src/teams/base.rs](../../../native/hots-native-app/src/teams/base.rs)

The matches of one team as this computer knows them, and how a match, its card and its report go into a file and out of it.

Типы и модули <code>Row, Base, Outcome, Tm</code>

- [L18](../../../native/hots-native-app/src/teams/base.rs#L18) <code>pub fn key_of(card: &amp;Card) -&gt; Option&lt;Key&gt;</code> Вызовы и конструкции <code>unhex, key</code>
- [L21](../../../native/hots-native-app/src/teams/base.rs#L21) <code>pub fn write(path: &amp;Path, bytes: &amp;[u8]) -&gt; std::io::Result&lt;()&gt;</code> Вызовы и конструкции <code>parent, create_dir_all, as_os_str, write, rename</code>
- [L29](../../../native/hots-native-app/src/teams/base.rs#L29) <code>fn pack(bytes: &amp;[u8]) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>best, write_all, expect, finish</code>
- [L34](../../../native/hots-native-app/src/teams/base.rs#L34) <code>fn unpack(bytes: &amp;[u8], longest: u64) -&gt; Option&lt;Vec&lt;u8&gt;&gt;</code> Вызовы и конструкции <code>take, read_to_end, then_some</code>
- [L39](../../../native/hots-native-app/src/teams/base.rs#L39) <code>pub fn pack_card(card: &amp;Card) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>pack, to_vec, expect</code>
- [L42](../../../native/hots-native-app/src/teams/base.rs#L42) <code>fn unpack_card(bytes: &amp;[u8]) -&gt; Option&lt;Card&gt;</code> Вызовы и конструкции <code>from_slice, unpack</code>
- [L59](../../../native/hots-native-app/src/teams/base.rs#L59) <code>pub fn Base::read(file: &amp;Path) -&gt; Self</code> Вызовы и конструкции <code>read, take</code>
- [L68](../../../native/hots-native-app/src/teams/base.rs#L68) <code>pub fn Base::save(&amp;self, file: &amp;Path)</code> Вызовы и конструкции <code>values, write, write_runtime_log, display</code>
- [L74](../../../native/hots-native-app/src/teams/base.rs#L74) <code>pub fn Base::take(&amp;mut self, matches: Vec&lt;Match&gt;)</code> Вызовы и конструкции <code>remove, filter, or_else, unpack_card, letters_of_nicks, insert</code>
- [L90](../../../native/hots-native-app/src/teams/base.rs#L90) <code>pub fn is_nick(player: &amp;Player, nick: &amp;str) -&gt; bool</code> ---- who is who · Вызовы и конструкции <code>as_deref, map_or_else, same_nick</code>
- [L94](../../../native/hots-native-app/src/teams/base.rs#L94) <code>pub fn person_of&lt;&#x27;a&gt;(team: &amp;&#x27;a Team, player: &amp;Player) -&gt; Option&lt;&amp;&#x27;a Person&gt;</code> Вызовы и конструкции <code>find, any, is_nick</code>
- [L98](../../../native/hots-native-app/src/teams/base.rs#L98) <code>pub fn ours&lt;&#x27;a&gt;(team: &amp;&#x27;a Team, card: &amp;&#x27;a Card) -&gt; Vec&lt;(&amp;&#x27;a Player, &amp;&#x27;a Person)&gt;</code> Those of the team who are in this match. · Вызовы и конструкции <code>filter_map, person_of</code>
- [L109](../../../native/hots-native-app/src/teams/base.rs#L109) <code>pub fn outcome(card: &amp;Card, ours: &amp;[(&amp;Player, &amp;Person)]) -&gt; Outcome</code> Вызовы и конструкции <code>any</code>
- [L119](../../../native/hots-native-app/src/teams/base.rs#L119) <code>pub fn mode_name(mode: Mode) -&gt; &amp;&#x27;static str</code>
- [L148](../../../native/hots-native-app/src/teams/base.rs#L148) <code>pub fn here(time: i64) -&gt; Option&lt;[i32; 6]&gt;</code> Year, month, day, hour, minute, second where the user is. · Вызовы и конструкции <code>_localtime64_s, then_some</code>
- [L153](../../../native/hots-native-app/src/teams/base.rs#L153) <code>pub fn date(time: Option&lt;i64&gt;) -&gt; String</code> Вызовы и конструкции <code>clamp</code>
- [L158](../../../native/hots-native-app/src/teams/base.rs#L158) <code>pub fn short_date(time: Option&lt;i64&gt;) -&gt; String</code> Вызовы и конструкции <code>map_or</code>
- [L161](../../../native/hots-native-app/src/teams/base.rs#L161) <code>pub fn length(seconds: u32) -&gt; String</code>
- [L167](../../../native/hots-native-app/src/teams/base.rs#L167) <code>pub fn file_name(card: &amp;Card, key: &amp;Key) -&gt; String</code> ---- files How the game itself would call the file. The map&#x27;s name comes from others: only letters, digits and few signs of it are taken. · Вызовы и конструкции <code>chars, filter, is_alphanumeric, contains, take, trim</code>
- [L176](../../../native/hots-native-app/src/teams/base.rs#L176) <code>pub fn fetched(card: &amp;Card, key: &amp;Key) -&gt; PathBuf</code> Where the replays of others lie that were fetched from a team. · Вызовы и конструкции <code>local, join, file_name</code>
- [L180](../../../native/hots-native-app/src/teams/base.rs#L180) <code>pub fn keep_replay(card: &amp;Card, key: &amp;Key, bytes: Vec&lt;u8&gt;) -&gt; Result&lt;PathBuf, String&gt;</code> A replay that has come: it has to be the match it was asked as. · Вызовы и конструкции <code>card_from_bytes, key_of, fetched, write, map_err</code>
- [L190](../../../native/hots-native-app/src/teams/base.rs#L190) <code>pub fn pack_report(name: &amp;str) -&gt; Option&lt;Vec&lt;u8&gt;&gt;</code> The three files of the page «Анализ» as one. · Вызовы и конструкции <code>read, holo_of, unwrap_or_default, pack, write, report_of</code>
- [L195](../../../native/hots-native-app/src/teams/base.rs#L195) <code>pub fn keep_report(name: &amp;str, bytes: &amp;[u8]) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>unpack, ok_or, let, read, from_slice, map_err</code>

## [native/hots-native-app/src/teams/calls.rs](../../../native/hots-native-app/src/teams/calls.rs)

Calls to play together: whoever calls opens a room on the team&#x27;s server and the others get its invitation; they come in with one press.

Типы и модули <code>Step, Out, Choice, Joins, Calls</code>

- [L23](../../../native/hots-native-app/src/teams/calls.rs#L23) <code>pub fn kind_name(kind: Kind) -&gt; (&amp;&#x27;static str, &amp;&#x27;static str, &amp;&#x27;static str)</code>
- [L36](../../../native/hots-native-app/src/teams/calls.rs#L36) <code>fn heroes(engine: &amp;Engine, kind: Kind) -&gt; Option&lt;Vec&lt;Command&gt;&gt;</code> The heroes a call begins with, each at the hall of his side: every map marks it with a unit of its own. None: the map has not told it yet. · Вызовы и конструкции <code>seen, find, is_some_and, hall, into_iter, stands</code>
- [L57](../../../native/hots-native-app/src/teams/calls.rs#L57) <code>fn places(kind: Kind) -&gt; &amp;&#x27;static [u8]</code> The places those who come in get, one after the other.
- [L98](../../../native/hots-native-app/src/teams/calls.rs#L98) <code>fn usual_map(kind: Kind) -&gt; &amp;&#x27;static str</code>
- [L116](../../../native/hots-native-app/src/teams/calls.rs#L116) <code>fn Calls::default() -&gt; Self</code> Вызовы и конструкции <code>var, remove_var, now</code>
- [L123](../../../native/hots-native-app/src/teams/calls.rs#L123) <code>pub fn Calls::choose(&amp;mut self, team: TeamId, to: Vec&lt;PersonId&gt;, kind: Kind)</code> Вызовы и конструкции <code>usual_map</code>
- [L126](../../../native/hots-native-app/src/teams/calls.rs#L126) <code>pub fn Calls::begin(&amp;mut self, team: TeamId, to: Vec&lt;PersonId&gt;, kind: Kind, map: String)</code> Вызовы и конструкции <code>now</code>
- [L129](../../../native/hots-native-app/src/teams/calls.rs#L129) <code>pub fn Calls::team(&amp;self) -&gt; Option&lt;TeamId&gt;</code>
- [L132](../../../native/hots-native-app/src/teams/calls.rs#L132) <code>pub fn Calls::ticket(&amp;mut self, pass: String)</code>
- [L137](../../../native/hots-native-app/src/teams/calls.rs#L137) <code>pub fn Calls::called(&amp;mut self, call: Call)</code> Вызовы и конструкции <code>retain, now</code>
- [L141](../../../native/hots-native-app/src/teams/calls.rs#L141) <code>pub fn Calls::answered(&amp;mut self, _call: u32, by: PersonId, yes: bool) -&gt; bool</code> Вызовы и конструкции <code>retain</code>
- [L147](../../../native/hots-native-app/src/teams/calls.rs#L147) <code>pub fn Calls::went(&amp;mut self)</code>
- [L152](../../../native/hots-native-app/src/teams/calls.rs#L152) <code>pub fn Calls::failed(&amp;mut self, _why: &amp;str)</code>
- [L155](../../../native/hots-native-app/src/teams/calls.rs#L155) <code>pub fn Calls::answer(&amp;mut self, yes: bool)</code>
- [L158](../../../native/hots-native-app/src/teams/calls.rs#L158) <code>pub fn Calls::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>Sets</code>
- [L163](../../../native/hots-native-app/src/teams/calls.rs#L163) <code>pub fn go_on(context: &amp;egui::Context, app: &amp;mut NativeApp, teams: &amp;mut Teams)</code> Вызовы и конструкции <code>choose_the_map, goes_out, comes_in, joins</code>
- [L169](../../../native/hots-native-app/src/teams/calls.rs#L169) <code>fn choose_the_map(context: &amp;egui::Context, app: &amp;mut NativeApp, teams: &amp;mut Teams)</code> Вызовы и конструкции <code>take, palette_of, find, into_iter, flat_map, filter</code>
- [L235](../../../native/hots-native-app/src/teams/calls.rs#L235) <code>fn goes_out(context: &amp;egui::Context, app: &amp;mut NativeApp, teams: &amp;mut Teams)</code> Step by step: the map, the heroes, the room, the call. · Вызовы и конструкции <code>take, says, elapsed, fails, request_repaint_after, from_millis</code>
- [L322](../../../native/hots-native-app/src/teams/calls.rs#L322) <code>fn comes_in(context: &amp;egui::Context, app: &amp;mut NativeApp, teams: &amp;mut Teams)</code> Somebody calls: a small window on whatever page there is. · Вызовы и конструкции <code>retain, elapsed, last, cloned, palette_of, find</code>
- [L372](../../../native/hots-native-app/src/teams/calls.rs#L372) <code>fn joins(context: &amp;egui::Context, app: &amp;mut NativeApp, teams: &amp;mut Teams)</code> Into the room: with this program as soon as its engine is there, or with a new run of it that has the engine of the room&#x27;s version. · Вызовы и конструкции <code>take, elapsed, set_var, change_build, remove_var, call_me</code>

## [native/hots-native-app/src/teams/local.rs](../../../native/hots-native-app/src/teams/local.rs)

The replays the game has written on this computer. A thread of its own reads the new ones once and remembers what they told; the files themselves

Типы и модули <code>Found, Read, Remembered, News, Local</code>

- [L55](../../../native/hots-native-app/src/teams/local.rs#L55) <code>pub fn Local::begin(&amp;mut self, memory: PathBuf, wake: impl Fn() + Send + &#x27;static)</code> Вызовы и конструкции <code>is_some, let, channel, spawn</code>
- [L64](../../../native/hots-native-app/src/teams/local.rs#L64) <code>pub fn Local::look(&amp;self)</code> Look at once, not at the next turn. · Вызовы и конструкции <code>send</code>
- [L70](../../../native/hots-native-app/src/teams/local.rs#L70) <code>pub fn Local::poll(&amp;mut self) -&gt; bool</code> Is there anything new? · Вызовы и конструкции <code>try_iter, Found, drop, insert, Left</code>
- [L83](../../../native/hots-native-app/src/teams/local.rs#L83) <code>pub fn Local::own_nick(&amp;self) -&gt; Option&lt;String&gt;</code> Who plays on this computer: the one who is in nearly all of its matches. · Вызовы и конструкции <code>values, filter, entry, as_deref, unwrap_or, or_default</code>
- [L94](../../../native/hots-native-app/src/teams/local.rs#L94) <code>fn files() -&gt; Vec&lt;PathBuf&gt;</code> Вызовы и конструкции <code>var_os, files, read_dir, into_iter, flatten, path</code>
- [L100](../../../native/hots-native-app/src/teams/local.rs#L100) <code>fn go(memory: &amp;Path, asked: &amp;Receiver&lt;()&gt;, tell: &amp;Sender&lt;News&gt;, wake: &amp;dyn Fn())</code> Вызовы и конструкции <code>read, from_slice, filter, unwrap_or_default, into_iter, now</code>
- [L160](../../../native/hots-native-app/src/teams/local.rs#L160) <code>fn give(tell: &amp;Sender&lt;News&gt;, path: &amp;Path, card: &amp;Card) -&gt; bool</code> Вызовы и конструкции <code>key_of, send, Found, is_ok</code>

## [native/hots-native-app/src/teams/mod.rs](../../../native/hots-native-app/src/teams/mod.rs)

The page &quot;Команда&quot;: teams on the server of the rooms (native/hots-room, team), their base of replays that fills itself from the game&#x27;s folder, the

Типы и модули <code>base, calls, local, numbers, page, people, profile, Sync, Kept, Link, State, Then, Do, Teams</code>

- [L51](../../../native/hots-native-app/src/teams/mod.rs#L51) <code>fn folder() -&gt; PathBuf</code> Вызовы и конструкции <code>portable_state_root, join</code>
- [L54](../../../native/hots-native-app/src/teams/mod.rs#L54) <code>fn now() -&gt; i64</code> Вызовы и конструкции <code>now, duration_since, map_or, as_secs</code>
- [L129](../../../native/hots-native-app/src/teams/mod.rs#L129) <code>pub fn Teams::new() -&gt; Self</code> Вызовы и конструкции <code>read, folder, join, from_slice, unwrap_or_default, is_empty</code>
- [L165](../../../native/hots-native-app/src/teams/mod.rs#L165) <code>fn Teams::save(&amp;mut self)</code> Вызовы и конструкции <code>to_vec_pretty, write, folder, join, write_runtime_log</code>
- [L175](../../../native/hots-native-app/src/teams/mod.rs#L175) <code>fn Teams::says(&amp;mut self, text: impl Into&lt;String&gt;, good: bool)</code> Вызовы и конструкции <code>now</code>
- [L178](../../../native/hots-native-app/src/teams/mod.rs#L178) <code>fn Teams::server(&amp;self) -&gt; Result&lt;Invite, String&gt;</code> Вызовы и конструкции <code>trim, parse, map_err</code>
- [L183](../../../native/hots-native-app/src/teams/mod.rs#L183) <code>fn Teams::connect(&amp;mut self, context: &amp;egui::Context) -&gt; Result&lt;(), String&gt;</code> From here on the program is connected whenever it runs. · Вызовы и конструкции <code>server, name, ok_or, hex_token, random, hex</code>
- [L207](../../../native/hots-native-app/src/teams/mod.rs#L207) <code>fn Teams::say(&amp;self, say: Say)</code> Вызовы и конструкции <code>say</code>
- [L212](../../../native/hots-native-app/src/teams/mod.rs#L212) <code>fn Teams::ask(&amp;self, ask: Ask)</code> Вызовы и конструкции <code>say, Ask</code>
- [L216](../../../native/hots-native-app/src/teams/mod.rs#L216) <code>fn Teams::team(&amp;self) -&gt; Option&lt;&amp;Team&gt;</code> The team the pages show. · Вызовы и конструкции <code>find, or_else, first</code>
- [L219](../../../native/hots-native-app/src/teams/mod.rs#L219) <code>fn Teams::me&lt;&#x27;a&gt;(&amp;self, team: &amp;&#x27;a Team) -&gt; Option&lt;&amp;&#x27;a wire::Person&gt;</code> Вызовы и конструкции <code>find</code>
- [L222](../../../native/hots-native-app/src/teams/mod.rs#L222) <code>fn Teams::rank(&amp;self) -&gt; Rank</code> Вызовы и конструкции <code>team, map_or</code>
- [L225](../../../native/hots-native-app/src/teams/mod.rs#L225) <code>fn Teams::base_file(&amp;self, team: TeamId) -&gt; PathBuf</code> Вызовы и конструкции <code>rsplit, next, unwrap_or_default, chars, filter, take</code>
- [L231](../../../native/hots-native-app/src/teams/mod.rs#L231) <code>fn Teams::hear(&amp;mut self)</code> Вызовы и конструкции <code>try_iter, clear, values_mut, for_each, retain, any</code>
- [L312](../../../native/hots-native-app/src/teams/mod.rs#L312) <code>fn Teams::now_is(&amp;mut self, team: Team)</code> Вызовы и конструкции <code>base_file, entry, or_insert_with, read, is_none_or, ask</code>
- [L339](../../../native/hots-native-app/src/teams/mod.rs#L339) <code>fn Teams::done(&amp;mut self, ask: Ask)</code> Вызовы и конструкции <code>max, unwrap_or, insert, now, trim, team</code>
- [L375](../../../native/hots-native-app/src/teams/mod.rs#L375) <code>fn Teams::replay(&amp;self, key: &amp;Key, card: &amp;Card) -&gt; Option&lt;PathBuf&gt;</code> ---- files The replay on this computer: the game&#x27;s own one, or fetched before. · Вызовы и конструкции <code>filter, is_file, or_else, fetched</code>
- [L380](../../../native/hots-native-app/src/teams/mod.rs#L380) <code>fn Teams::report_name(&amp;self, key: &amp;Key, card: &amp;Card) -&gt; String</code> The name its report goes by. · Вызовы и конструкции <code>file_stem, to_string_lossy, into_owned, unwrap_or_else, file_name</code>
- [L384](../../../native/hots-native-app/src/teams/mod.rs#L384) <code>fn Teams::has_report(&amp;self, key: &amp;Key, card: &amp;Card) -&gt; bool</code> Вызовы и конструкции <code>report_of, report_name, is_file</code>
- [L387](../../../native/hots-native-app/src/teams/mod.rs#L387) <code>fn Teams::card(&amp;self, team: TeamId, key: &amp;Key) -&gt; Option&lt;Arc&lt;Card&gt;&gt;</code>
- [L390](../../../native/hots-native-app/src/teams/mod.rs#L390) <code>fn Teams::fetch(&amp;mut self, team: TeamId, key: Key, what: What)</code> Вызовы и конструкции <code>insert, say</code>
- [L395](../../../native/hots-native-app/src/teams/mod.rs#L395) <code>fn Teams::got(&amp;mut self, team: TeamId, key: Key, what: What, file: Result&lt;Vec&lt;u8&gt;, No&gt;)</code> Вызовы и конструкции <code>remove, card, map_err, words, keep_replay, keep_report</code>
- [L411](../../../native/hots-native-app/src/teams/mod.rs#L411) <code>fn Teams::send_the_next(&amp;mut self)</code> The next match of this computer that a team has not got yet. · Вызовы и конструкции <code>is_some, is_some_and, elapsed, from_secs, filter, contains</code>
- [L444](../../../native/hots-native-app/src/teams/mod.rs#L444) <code>fn Teams::waiting(&amp;self, team: &amp;Team) -&gt; usize</code> So many matches of this computer are still to go to this team. · Вызовы и конструкции <code>let, filter, is_some_and, contains_key, ours, is_empty</code>
- [L450](../../../native/hots-native-app/src/teams/mod.rs#L450) <code>fn Teams::send_reports(&amp;mut self)</code> A report that was made here goes to the team, so nobody has to make it again. · Вызовы и конструкции <code>elapsed, from_secs, now, filter, report_of, is_file</code>
- [L464](../../../native/hots-native-app/src/teams/mod.rs#L464) <code>pub fn Teams::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>team, values, filter, count, waiting, report</code>
- [L475](../../../native/hots-native-app/src/teams/mod.rs#L475) <code>fn hex_token(text: &amp;str) -&gt; Option&lt;wire::Token&gt;</code> Вызовы и конструкции <code>let, unhex, concat, try_into</code>
- [L482](../../../native/hots-native-app/src/teams/mod.rs#L482) <code>pub fn go_on(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Every picture, whatever page is shown. · Вызовы и конструкции <code>take, is_none, connect, Lost, is_some, begin</code>
- [L539](../../../native/hots-native-app/src/teams/mod.rs#L539) <code>pub fn automation(app: &amp;mut NativeApp, words: &amp;str) -&gt; Result&lt;(), String&gt;</code> Lines of the automation: &#96;team name&#124;server&#124;connect&#124;make&#124;join&#124;guess&#124;nick&#124;own&#124;sync&#124;ask&#124;call&#124;accept&#124;refuse ... and those of the page (page.rs)&#96;. · Вызовы и конструкции <code>take, ok_or, let, trim, split_once, unwrap_or</code>
- [L547](../../../native/hots-native-app/src/teams/mod.rs#L547) <code>fn Teams::automation(&amp;mut self, app: &amp;mut NativeApp, what: &amp;str, rest: &amp;str) -&gt; Result&lt;(), String&gt;</code> Вызовы и конструкции <code>context, or_else, team, ok_or, read_to_string, map_or_else</code>
- [L599](../../../native/hots-native-app/src/teams/mod.rs#L599) <code>fn Teams::act(&amp;mut self, _app: &amp;mut NativeApp, acts: Vec&lt;Do&gt;)</code> Вызовы и конструкции <code>team, unwrap_or, Ask, ask, Open, open</code>
- [L646](../../../native/hots-native-app/src/teams/mod.rs#L646) <code>fn Teams::enter(&amp;mut self, ask: Ask)</code> Вызовы и конструкции <code>trim, ask, connect, says</code>
- [L660](../../../native/hots-native-app/src/teams/mod.rs#L660) <code>fn Teams::page_broken(&amp;self, key: &amp;Key) -&gt; bool</code> Вызовы и конструкции <code>contains</code>

## [native/hots-native-app/src/teams/numbers.rs](../../../native/hots-native-app/src/teams/numbers.rs)

What the matches of a player say about him: means, how the last ones differ from those before, his heroes and maps, and what the deep reports of

Типы и модули <code>Metric, Game, Sum, Measured, Mistake, Digest, Over, tests</code>

- [L22](../../../native/hots-native-app/src/teams/numbers.rs#L22) <code>pub fn Metric::title(self) -&gt; &amp;&#x27;static str</code>
- [L35](../../../native/hots-native-app/src/teams/numbers.rs#L35) <code>pub fn Metric::less_is_better(self) -&gt; bool</code>
- [L38](../../../native/hots-native-app/src/teams/numbers.rs#L38) <code>pub fn Metric::of(self, card: &amp;Card, player: &amp;Player) -&gt; Option&lt;f64&gt;</code> Вызовы и конструкции <code>filter, or_else, max, each_minute</code>
- [L56](../../../native/hots-native-app/src/teams/numbers.rs#L56) <code>pub fn Metric::text(self, value: f64) -&gt; String</code> Вызовы и конструкции <code>replace, thousands</code>
- [L64](../../../native/hots-native-app/src/teams/numbers.rs#L64) <code>pub fn thousands(value: f64) -&gt; String</code> Вызовы и конструкции <code>abs, chars, enumerate</code>
- [L84](../../../native/hots-native-app/src/teams/numbers.rs#L84) <code>pub fn Game::player(&amp;self) -&gt; &amp;Player</code>
- [L87](../../../native/hots-native-app/src/teams/numbers.rs#L87) <code>pub fn Game::won(&amp;self) -&gt; Option&lt;bool&gt;</code> Вызовы и конструкции <code>player, or_else</code>
- [L90](../../../native/hots-native-app/src/teams/numbers.rs#L90) <code>pub fn Game::value(&amp;self, metric: Metric) -&gt; Option&lt;f64&gt;</code> Вызовы и конструкции <code>player</code>
- [L94](../../../native/hots-native-app/src/teams/numbers.rs#L94) <code>pub fn mean(values: impl Iterator&lt;Item = f64&gt;) -&gt; Option&lt;f64&gt;</code> Вызовы и конструкции <code>let, fold, then</code>
- [L108](../../../native/hots-native-app/src/teams/numbers.rs#L108) <code>pub fn Sum::of&lt;&#x27;a&gt;(games: impl Iterator&lt;Item = &amp;&#x27;a Game&gt; + Clone) -&gt; Self</code> Вызовы и конструкции <code>count, filter, won, is_some, filter_map, max</code>
- [L117](../../../native/hots-native-app/src/teams/numbers.rs#L117) <code>pub fn Sum::share(&amp;self) -&gt; Option&lt;f64&gt;</code> Вызовы и конструкции <code>then</code>
- [L122](../../../native/hots-native-app/src/teams/numbers.rs#L122) <code>pub fn sort(games: &amp;mut [Game])</code> The newest first. · Вызовы и конструкции <code>sort_by, cmp, then_with</code>
- [L126](../../../native/hots-native-app/src/teams/numbers.rs#L126) <code>pub fn split(games: &amp;[Game], by: impl Fn(&amp;Game) -&gt; String) -&gt; Vec&lt;(String, Vec&lt;Game&gt;)&gt;</code> By hero, by map: the most played first. · Вызовы и конструкции <code>entry, or_default, into_iter, sort_by, cmp, then_with</code>
- [L161](../../../native/hots-native-app/src/teams/numbers.rs#L161) <code>pub fn Digest::of(report: &amp;Report, player: &amp;Player) -&gt; Option&lt;Self&gt;</code> Вызовы и конструкции <code>as_deref, map_or, eq_ignore_ascii_case, find, filter, wrapping_sub</code>
- [L187](../../../native/hots-native-app/src/teams/numbers.rs#L187) <code>pub fn over(digests: &amp;[&amp;Digest]) -&gt; Vec&lt;Over&gt;</code> Вызовы и конструкции <code>flat_map, entry, or_default, into_values, mean, unwrap_or</code>
- [L202](../../../native/hots-native-app/src/teams/numbers.rs#L202) <code>pub fn unit_text(unit: Unit, value: f64) -&gt; String</code> Вызовы и конструкции <code>abs, thousands, trim_end_matches, replace, short</code>
- [L220](../../../native/hots-native-app/src/teams/numbers.rs#L220) <code>fn game(seconds: u32, side: u8, winner: Option&lt;u8&gt;, takedowns: i64, deaths: i64, damage: i64) -&gt; Game</code>
- [L226](../../../native/hots-native-app/src/teams/numbers.rs#L226) <code>fn means_of_matches()</code> Вызовы и конструкции <code>game, share, contains_key</code>
- [L237](../../../native/hots-native-app/src/teams/numbers.rs#L237) <code>fn numbers_as_they_are_read()</code> Вызовы и конструкции <code>thousands, text</code>
- [L244](../../../native/hots-native-app/src/teams/numbers.rs#L244) <code>fn a_report_about_one_player()</code> Вызовы и конструкции <code>metric, abs, over</code>

## [native/hots-native-app/src/teams/page.rs](../../../native/hots-native-app/src/teams/page.rs)

The page itself: into a team, its matches, one match with all ten players, the table of the players. The people of the team are in people.rs, one

Типы и модули <code>Tab, By, Memo, Who, Counted, Line, Way, Page</code>

- [L44](../../../native/hots-native-app/src/teams/page.rs#L44) <code>fn Memo&lt;K, V&gt;::default() -&gt; Self</code> Вызовы и конструкции <code>Self</code>
- [L49](../../../native/hots-native-app/src/teams/page.rs#L49) <code>pub fn Memo&lt;K, V&gt;::of(&amp;mut self, key: K, make: impl FnOnce() -&gt; V) -&gt; Rc&lt;V&gt;</code> Вызовы и конструкции <code>make</code>
- [L68](../../../native/hots-native-app/src/teams/page.rs#L68) <code>pub fn Who::of(team: &amp;Team, nick: &amp;str) -&gt; Self</code> Вызовы и конструкции <code>find, is_empty, any, same_nick</code>
- [L75](../../../native/hots-native-app/src/teams/page.rs#L75) <code>pub fn Who::place(&amp;self, card: &amp;Card) -&gt; Option&lt;usize&gt;</code> Вызовы и конструкции <code>position, any, is_nick</code>
- [L129](../../../native/hots-native-app/src/teams/page.rs#L129) <code>fn Page::default() -&gt; Self</code>
- [L161](../../../native/hots-native-app/src/teams/page.rs#L161) <code>pub fn Page::open(&amp;mut self, key: Key)</code>
- [L164](../../../native/hots-native-app/src/teams/page.rs#L164) <code>pub fn Page::close(&amp;mut self)</code>
- [L168](../../../native/hots-native-app/src/teams/page.rs#L168) <code>pub fn Page::profile(&amp;mut self, nick: String)</code>
- [L172](../../../native/hots-native-app/src/teams/page.rs#L172) <code>pub fn Page::joined(&amp;mut self)</code> Вызовы и конструкции <code>close</code>
- [L177](../../../native/hots-native-app/src/teams/page.rs#L177) <code>pub fn Page::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>is_some</code>
- [L182](../../../native/hots-native-app/src/teams/page.rs#L182) <code>pub fn full_nick(player: &amp;Player) -&gt; &amp;str</code> Who he is on the net: with the number behind his name, when the replay knows it. · Вызовы и конструкции <code>as_deref, unwrap_or</code>
- [L185](../../../native/hots-native-app/src/teams/page.rs#L185) <code>pub fn short_nick(nick: &amp;str) -&gt; &amp;str</code> Вызовы и конструкции <code>split, next, unwrap_or</code>
- [L188](../../../native/hots-native-app/src/teams/page.rs#L188) <code>pub fn hero_name(player: &amp;Player) -&gt; String</code> Вызовы и конструкции <code>as_deref, map_or, hero, map_or_else</code>
- [L192](../../../native/hots-native-app/src/teams/page.rs#L192) <code>pub fn matches_word(many: usize) -&gt; &amp;&#x27;static str</code>
- [L200](../../../native/hots-native-app/src/teams/page.rs#L200) <code>pub fn part_name(part: wire::Part) -&gt; &amp;&#x27;static str</code>
- [L212](../../../native/hots-native-app/src/teams/page.rs#L212) <code>pub fn outcome_look(outcome: Outcome, p: &amp;Palette) -&gt; (&amp;&#x27;static str, Color32)</code>
- [L221](../../../native/hots-native-app/src/teams/page.rs#L221) <code>fn sorted(teams: &amp;Teams, team: &amp;Team) -&gt; Vec&lt;Key&gt;</code> The matches of the base, the newest first. · Вызовы и конструкции <code>into_iter, flat_map, sort_by, cmp, then_with</code>
- [L226](../../../native/hots-native-app/src/teams/page.rs#L226) <code>fn is_sought(card: &amp;Card, needle: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>to_lowercase, contains, is_empty, has, any, full_nick</code>
- [L231](../../../native/hots-native-app/src/teams/page.rs#L231) <code>pub fn page(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>palette_of, take, frame, fill, inner_margin, show</code>
- [L265](../../../native/hots-native-app/src/teams/page.rs#L265) <code>fn card(ui: &amp;mut egui::Ui, p: &amp;Palette, width: f32, inside: impl FnOnce(&amp;mut egui::Ui))</code> Вызовы и конструкции <code>layer_frame, inner_margin, same, show, set_width, spacing_mut</code>
- [L272](../../../native/hots-native-app/src/teams/page.rs#L272) <code>pub fn field(ui: &amp;mut egui::Ui, label: &amp;str, text: &amp;mut String, hint: &amp;str, secret: bool) -&gt; egui::Response</code> Вызовы и конструкции <code>pal, label, size, color, add, singleline</code>
- [L280](../../../native/hots-native-app/src/teams/page.rs#L280) <code>fn Page::into_a_team(&amp;mut self, ui: &amp;mut egui::Ui, teams: &amp;Teams, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> ---- into a team · Вызовы и конструкции <code>is_empty, own_nick, unwrap_or_default, add_space, horizontal, icon_button</code>
- [L353](../../../native/hots-native-app/src/teams/page.rs#L353) <code>fn Page::of_a_team(&amp;mut self, ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, teams: &amp;Teams, team: &amp;Team, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> ---- a team · Вызовы и конструкции <code>header, add_space, of_a_match, close, take, show</code>
- [L374](../../../native/hots-native-app/src/teams/page.rs#L374) <code>fn Page::header(&amp;mut self, ui: &amp;mut egui::Ui, teams: &amp;Teams, team: &amp;Team, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> Вызовы и конструкции <code>add_space, horizontal, add, semibold, color, sense</code>
- [L440](../../../native/hots-native-app/src/teams/page.rs#L440) <code>fn Page::modes(&amp;mut self, ui: &amp;mut egui::Ui)</code> Вызовы и конструкции <code>from_id_salt, width, selected_text, map_or, show_ui, selectable_value</code>
- [L450](../../../native/hots-native-app/src/teams/page.rs#L450) <code>fn Page::matches(&amp;mut self, ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, teams: &amp;Teams, team: &amp;Team, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> ---- the matches · Вызовы и конструкции <code>horizontal, add, singleline, hint_text, desired_width, margin</code>
- [L498](../../../native/hots-native-app/src/teams/page.rs#L498) <code>pub fn Page::row(&amp;mut self, ui: &amp;egui::Ui, app: &amp;mut NativeApp, teams: &amp;Teams, team: &amp;Team, key: &amp;Key, row: &amp;Row, rect: Rect, response: &amp;egui::Response, p: &amp;Palette)</code> Вызовы и конструкции <code>painter, rect, hovered, ours, let, outcome_look</code>
- [L540](../../../native/hots-native-app/src/teams/page.rs#L540) <code>fn Page::of_a_match(&amp;mut self, ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, teams: &amp;Teams, team: &amp;Team, key: &amp;Key, row: &amp;Row, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> ---- one match · Вызовы и конструкции <code>ours, let, outcome_look, outcome, rank, horizontal</code>
- [L600](../../../native/hots-native-app/src/teams/page.rs#L600) <code>pub fn Page::analysis(&amp;mut self, ui: &amp;mut egui::Ui, app: &amp;NativeApp, teams: &amp;Teams, key: &amp;Key, row: &amp;Row, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> The button of the deep report: opens it, or has it made. · Вызовы и конструкции <code>report_name, contains, report_of, is_file, button, clicked</code>
- [L632](../../../native/hots-native-app/src/teams/page.rs#L632) <code>fn Page::side(&amp;mut self, ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, team: &amp;Team, card: &amp;Card, side: u8, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> Вызовы и конструкции <code>filter, let, allocate_exact_size, available_width, hover, painter</code>
- [L694](../../../native/hots-native-app/src/teams/page.rs#L694) <code>fn Page::players(&amp;mut self, ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, teams: &amp;Teams, team: &amp;Team, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> ---- the players · Вызовы и конструкции <code>horizontal, add, singleline, hint_text, desired_width, margin</code>
- [L777](../../../native/hots-native-app/src/teams/page.rs#L777) <code>pub fn fight(player: &amp;Player) -&gt; String</code> Вызовы и конструкции <code>map_or, to_string, one</code>
- [L782](../../../native/hots-native-app/src/teams/page.rs#L782) <code>fn period(days: Option&lt;i64&gt;) -&gt; &amp;&#x27;static str</code>
- [L789](../../../native/hots-native-app/src/teams/page.rs#L789) <code>pub fn empty(ui: &amp;mut egui::Ui, icon: &amp;str, text: &amp;str, p: &amp;Palette)</code> Вызовы и конструкции <code>add_space, available_height, vertical_centered, label, size, color</code>
- [L797](../../../native/hots-native-app/src/teams/page.rs#L797) <code>fn lines(teams: &amp;Teams, team: &amp;Team, needle: &amp;str, mode: Option&lt;Mode&gt;, by_nick: bool) -&gt; Vec&lt;Line&gt;</code> Вызовы и конструкции <code>sorted, into_iter, filter, is_none_or, is_sought, is_empty</code>
- [L834](../../../native/hots-native-app/src/teams/page.rs#L834) <code>fn table(teams: &amp;Teams, team: &amp;Team, needle: &amp;str, mode: Option&lt;Mode&gt;, since: Option&lt;i64&gt;, everybody: bool, (by, down): (By, bool)) -&gt; Vec&lt;Counted&gt;</code> Вызовы и конструкции <code>now, is_some_and, is_none_or, enumerate, filter, person_of</code>
- [L887](../../../native/hots-native-app/src/teams/page.rs#L887) <code>pub(super) fn Teams::page_automation(&amp;mut self, what: &amp;str, rest: &amp;str) -&gt; Result&lt;Vec&lt;Do&gt;, String&gt;</code> team tab matches&#124;players&#124;people &#124; open N &#124; back &#124; profile NICK&#124;N &#124; by nick&#124;date &#124; everybody on&#124;off &#124; search WORDS &#124; sort games&#124;share&#124;kda&#124;... &#124; enter join&#124;make &#124; watch N &#124; analyze N &#124; show N (its report) · Вызовы и конструкции <code>team, ok_or, parse, map_err, sorted, wrapping_sub</code>
- [L938](../../../native/hots-native-app/src/teams/page.rs#L938) <code>pub fn sync_of(teams: &amp;Teams, team: TeamId) -&gt; Sync</code> The switch of the sending, and from which day on. · Вызовы и конструкции <code>cloned, unwrap_or, now</code>

## [native/hots-native-app/src/teams/people.rs](../../../native/hots-native-app/src/teams/people.rs)

The people of a team: who they are, what they play and under which names, what they may do; how others come in; what of one&#x27;s own goes there.

Типы и модули <code>Sure, Edit</code>

- [L32](../../../native/hots-native-app/src/teams/people.rs#L32) <code>fn rank_name(rank: Rank) -&gt; (&amp;&#x27;static str, &amp;&#x27;static str, &amp;&#x27;static str)</code>
- [L42](../../../native/hots-native-app/src/teams/people.rs#L42) <code>fn split(text: &amp;str) -&gt; Vec&lt;String&gt;</code> Names as they are written into one line: a comma between them, for a nick may have spaces. · Вызовы и конструкции <code>split, filter, is_empty</code>
- [L46](../../../native/hots-native-app/src/teams/people.rs#L46) <code>pub fn show(ui: &amp;mut egui::Ui, page: &amp;mut Page, teams: &amp;Teams, team: &amp;Team, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> Вызовы и конструкции <code>vertical, id_salt, auto_shrink, show, set_width, available_width</code>
- [L63](../../../native/hots-native-app/src/teams/people.rs#L63) <code>fn invites(ui: &amp;mut egui::Ui, page: &amp;mut Page, team: &amp;Team, my_rank: Rank, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> Вызовы и конструкции <code>settings_card, button, on_hover_text, clicked, icon_button, Ask</code>
- [L106](../../../native/hots-native-app/src/teams/people.rs#L106) <code>fn parts(ui: &amp;mut egui::Ui, of: impl std::hash::Hash, part: &amp;mut Part) -&gt; bool</code> Вызовы и конструкции <code>from_id_salt, width, selected_text, part_name, show_ui, selectable_value</code>
- [L116](../../../native/hots-native-app/src/teams/people.rs#L116) <code>fn row(ui: &amp;mut egui::Ui, page: &amp;mut Page, teams: &amp;Teams, team: &amp;Team, person: &amp;Person, my_rank: Rank, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> Вызовы и конструкции <code>layer_frame, corner_radius, inner_margin, symmetric, show, set_width</code>
- [L197](../../../native/hots-native-app/src/teams/people.rs#L197) <code>fn own_matches(ui: &amp;mut egui::Ui, teams: &amp;Teams, team: &amp;Team, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> Вызовы и конструкции <code>label, semibold, color, sync_of, settings_card, toggle_switch</code>
- [L238](../../../native/hots-native-app/src/teams/people.rs#L238) <code>fn the_end(ui: &amp;mut egui::Ui, page: &amp;mut Page, team: &amp;Team, my_rank: Rank, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> Вызовы и конструкции <code>add_space, take, horizontal, add, singleline, desired_width</code>

## [native/hots-native-app/src/teams/profile.rs](../../../native/hots-native-app/src/teams/profile.rs)

One player over all his matches in the team&#x27;s base: how he plays now against before, his heroes and maps, and what the deep reports have found.

Типы и модули <code>Profile, tests</code>

- [L34](../../../native/hots-native-app/src/teams/profile.rs#L34) <code>fn hero_key(game: &amp;Game) -&gt; String</code> Вызовы и конструкции <code>player, unwrap_or_else</code>
- [L37](../../../native/hots-native-app/src/teams/profile.rs#L37) <code>fn hero_title(key: &amp;str) -&gt; String</code> Вызовы и конструкции <code>hero, index_by_unit_type, map_or_else</code>
- [L41](../../../native/hots-native-app/src/teams/profile.rs#L41) <code>pub fn Profile::of(nick: String) -&gt; Self</code>
- [L44](../../../native/hots-native-app/src/teams/profile.rs#L44) <code>pub fn Profile::report(&amp;self) -&gt; serde_json::Value</code> Вызовы и конструкции <code>values, filter, is_some, count</code>
- [L49](../../../native/hots-native-app/src/teams/profile.rs#L49) <code>pub fn Profile::show(&amp;mut self, ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, teams: &amp;Teams, team: &amp;Team, page: &amp;mut Page, p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;) -&gt; bool</code> False: it is left. · Вызовы и конструкции <code>filter, is_none_or, filter_map, place, retain, hero_key</code>
- [L109](../../../native/hots-native-app/src/teams/profile.rs#L109) <code>fn Profile::tiles(&amp;mut self, ui: &amp;mut egui::Ui, games: &amp;[Game], p: &amp;Palette)</code> Вызовы и конструкции <code>take, skip, available_width, horizontal, spacing_mut, share</code>
- [L139](../../../native/hots-native-app/src/teams/profile.rs#L139) <code>fn Profile::chart(&amp;mut self, ui: &amp;mut egui::Ui, games: &amp;[Game], p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> Every match a point, the mean of the last ten a line. A press opens the match. · Вызовы и конструкции <code>horizontal, title, from_id_salt, width, selected_text, show_ui</code>
- [L211](../../../native/hots-native-app/src/teams/profile.rs#L211) <code>fn Profile::look_deeper(&amp;mut self, ui: &amp;egui::Ui, teams: &amp;Teams, games: &amp;[Game], base: &amp;base::Base, acts: &amp;mut Vec&lt;Do&gt;)</code> ---- what the engine has found in his matches One report a picture: each is a file of a third of a megabyte. · Вызовы и конструкции <code>filter, count, take, contains_key, report_of, report_name</code>
- [L231](../../../native/hots-native-app/src/teams/profile.rs#L231) <code>fn Profile::deep(&amp;mut self, ui: &amp;mut egui::Ui, app: &amp;NativeApp, teams: &amp;Teams, games: &amp;[Game], p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> Вызовы и конструкции <code>take, filter_map, filter, values, any, is_some_and</code>
- [L291](../../../native/hots-native-app/src/teams/profile.rs#L291) <code>fn Profile::heroes(&amp;mut self, ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, page: &amp;mut Page, games: &amp;[Game], p: &amp;Palette)</code> Вызовы и конструкции <code>title, split, into_iter, take, let, allocate_exact_size</code>
- [L309](../../../native/hots-native-app/src/teams/profile.rs#L309) <code>fn title(ui: &amp;mut egui::Ui, text: &amp;str, p: &amp;Palette)</code> Вызовы и конструкции <code>label, semibold, color</code>
- [L312](../../../native/hots-native-app/src/teams/profile.rs#L312) <code>fn maps(ui: &amp;mut egui::Ui, games: &amp;[Game], p: &amp;Palette)</code> Вызовы и конструкции <code>title, split, unwrap_or_else, into_iter, take, let</code>
- [L322](../../../native/hots-native-app/src/teams/profile.rs#L322) <code>fn counted(ui: &amp;egui::Ui, rect: Rect, left: f32, name: &amp;str, sum: &amp;Sum, more: &amp;str, p: &amp;Palette)</code> A hero or a map: its name, how many matches, the share of those won with a bar, the rest at the right. · Вызовы и конструкции <code>painter, from_min_max, left, top, bottom, width</code>
- [L341](../../../native/hots-native-app/src/teams/profile.rs#L341) <code>fn tile(ui: &amp;mut egui::Ui, wide: f32, name: &amp;str, value: &amp;str, about: &amp;str, changed: Option&lt;(String, bool, bool)&gt;, chosen: bool, p: &amp;Palette) -&gt; bool</code> &#96;changed&#96;: the words, whether it is better so, and whether it is worth a colour. True: it was pressed. · Вызовы и конструкции <code>let, allocate_exact_size, click, painter, rect, from_min_max</code>
- [L358](../../../native/hots-native-app/src/teams/profile.rs#L358) <code>fn measures(ui: &amp;mut egui::Ui, name: &amp;str, icon: &amp;str, color: Color32, all: &amp;[&amp;Over], p: &amp;Palette)</code> Вызовы и конструкции <code>horizontal, label, size, color, semibold, is_empty</code>
- [L382](../../../native/hots-native-app/src/teams/profile.rs#L382) <code>fn recent(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, page: &amp;mut Page, teams: &amp;Teams, team: &amp;Team, games: &amp;[Game], p: &amp;Palette, acts: &amp;mut Vec&lt;Do&gt;)</code> Вызовы и конструкции <code>with, flag, ctx, take, let, allocate_exact_size</code>
- [L424](../../../native/hots-native-app/src/teams/profile.rs#L424) <code>fn nice(most: f64) -&gt; f64</code> The top of an axis from zero: a round number of which a quarter is round too. · Вызовы и конструкции <code>powf, log10, floor, into_iter, find, unwrap_or</code>
- [L434](../../../native/hots-native-app/src/teams/profile.rs#L434) <code>fn the_top_of_an_axis()</code>

## [native/hots-native-app/src/theme.rs](../../../native/hots-native-app/src/theme.rs)

Tank Field visual language: Fluent-style layered surfaces (Mica base,

Типы и модули <code>Palette, Theme</code>

- [L16](../../../native/hots-native-app/src/theme.rs#L16) <code>pub fn semibold() -&gt; FontFamily</code> Вызовы и конструкции <code>Name</code>
- [L139](../../../native/hots-native-app/src/theme.rs#L139) <code>pub fn Theme::load() -&gt; Self</code> Вызовы и конструкции <code>read_to_string, kept, join, unwrap_or_default, trim</code>
- [L147](../../../native/hots-native-app/src/theme.rs#L147) <code>pub fn Theme::save(self) -&gt; std::io::Result&lt;()&gt;</code> Вызовы и конструкции <code>kept, create_dir_all, write, join</code>
- [L154](../../../native/hots-native-app/src/theme.rs#L154) <code>pub fn Theme::next(self) -&gt; Self</code>
- [L158](../../../native/hots-native-app/src/theme.rs#L158) <code>pub fn Theme::action(self) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>next</code>
- [L166](../../../native/hots-native-app/src/theme.rs#L166) <code>pub fn Theme::palette(self) -&gt; Palette</code>
- [L171](../../../native/hots-native-app/src/theme.rs#L171) <code>pub fn current(ctx: &amp;egui::Context) -&gt; Palette</code> Вызовы и конструкции <code>data, unwrap_or, palette</code>
- [L175](../../../native/hots-native-app/src/theme.rs#L175) <code>fn read_system_font(name: &amp;str) -&gt; Option&lt;Vec&lt;u8&gt;&gt;</code> Вызовы и конструкции <code>cfg, var_os, unwrap_or_else, read, join, not</code>
- [L200](../../../native/hots-native-app/src/theme.rs#L200) <code>pub fn letters_of(text: &amp;str)</code> This text is going to be shown: the fonts it needs are read, away from the window. · Вызовы и конструкции <code>enumerate, chars, any, fetch_or, spawn, read_system_font</code>
- [L212](../../../native/hots-native-app/src/theme.rs#L212) <code>pub fn letters_of_nicks(card: &amp;hots_replay_card::Card)</code> Вызовы и конструкции <code>for_each, letters_of</code>
- [L216](../../../native/hots-native-app/src/theme.rs#L216) <code>pub fn more_letters(context: &amp;egui::Context)</code> Once a picture: what has been read since goes into use. · Вызовы и конструкции <code>swap, install_fonts</code>
- [L225](../../../native/hots-native-app/src/theme.rs#L225) <code>fn install_fonts(context: &amp;egui::Context)</code> Segoe UI Variable / Segoe UI Semibold / Cascadia Mono when the system provides them; egui&#x27;s bundled fonts stay as fallbacks (Cyrillic, emoji) and Phosphor stays available for icons in every family. · Вызовы и конструкции <code>add_to_fonts, cloned, unwrap_or_default, read_system_font, or_else, insert</code>
- [L275](../../../native/hots-native-app/src/theme.rs#L275) <code>pub fn apply(context: &amp;egui::Context, theme: Theme)</code> Вызовы и конструкции <code>data, unwrap_or, install_fonts, data_mut, insert_temp, palette</code>

## [native/hots-native-app/src/ui.rs](../../../native/hots-native-app/src/ui.rs)

Окна клиента, управление, сцена и разбор матчей

Типы и модули <code>kit, PaletteState, PaletteAction, PaletteEntry</code>

- [L30](../../../native/hots-native-app/src/ui.rs#L30) <code>pub fn map_slug(index: usize) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>min</code>
- [L35](../../../native/hots-native-app/src/ui.rs#L35) <code>pub fn map_index_of(slug: &amp;str) -&gt; Option&lt;usize&gt;</code> The map with this name, however it is written (&quot;blackheart-s-bay&quot;). · Вызовы и конструкции <code>chars, filter, position, letters</code>
- [L41](../../../native/hots-native-app/src/ui.rs#L41) <code>fn command_card_shape(rect: Rect) -&gt; [Pos2; 8]</code> The map shown; a replay&#x27;s map may be one that the list of battlegrounds lacks. · Вызовы и конструкции <code>width, height</code>
- [L55](../../../native/hots-native-app/src/ui.rs#L55) <code>pub(crate) fn paint_command_card_image( painter: &amp;egui::Painter, texture: egui::TextureId, rect: Rect, tint: Color32, )</code> Вызовы и конструкции <code>command_card_shape, with_texture, center, width, height, extend_from_slice</code>
- [L85](../../../native/hots-native-app/src/ui.rs#L85) <code>pub(crate) fn paint_command_card_mask(painter: &amp;egui::Painter, rect: Rect, color: Color32)</code> Вызовы и конструкции <code>add, convex_polygon, command_card_shape, to_vec</code>
- [L93](../../../native/hots-native-app/src/ui.rs#L93) <code>pub(crate) fn paint_command_card_frame(painter: &amp;egui::Painter, texture: Option&lt;egui::TextureId&gt;, rect: Rect)</code> Вызовы и конструкции <code>image, from_min_max</code>
- [L113](../../../native/hots-native-app/src/ui.rs#L113) <code>pub(crate) fn paint_hex_image(painter: &amp;egui::Painter, texture: egui::TextureId, frame: Rect, tint: Color32)</code> Вызовы и конструкции <code>width, height, let, min, with_texture, center</code>
- [L143](../../../native/hots-native-app/src/ui.rs#L143) <code>pub(crate) fn hex_points(frame: Rect) -&gt; Vec&lt;Pos2&gt;</code> Вызовы и конструкции <code>width, height</code>
- [L152](../../../native/hots-native-app/src/ui.rs#L152) <code>pub(crate) fn paint_vital_bar( ui: &amp;egui::Ui, app: &amp;mut NativeApp, rect: Rect, fraction: f32, texture_key: &amp;&#x27;static str, tint: Color32, fallback: Color32, text: Option&lt;String&gt;, )</code> Retail-style vital bar: dark track, game texture fill, centred value. · Вызовы и конструкции <code>painter_at, expand, rect, from_rgba_premultiplied, clamp, from_min_max</code>
- [L200](../../../native/hots-native-app/src/ui.rs#L200) <code>fn map_name(app: &amp;NativeApp) -&gt; String</code> Вызовы и конструкции <code>filter, engine_draws, map_title, min</code>
- [L207](../../../native/hots-native-app/src/ui.rs#L207) <code>pub fn map_count() -&gt; usize</code>
- [L211](../../../native/hots-native-app/src/ui.rs#L211) <code>pub fn load_hero_portraits(context: &amp;egui::Context) -&gt; Vec&lt;Option&lt;egui::TextureHandle&gt;&gt;</code> Вызовы и конструкции <code>project, join, once, chain, heroes, as_str</code>
- [L234](../../../native/hots-native-app/src/ui.rs#L234) <code>pub(crate) fn ability_icon_id( context: &amp;egui::Context, app: &amp;mut NativeApp, relative_path: &amp;str, ) -&gt; Option&lt;egui::TextureId&gt;</code> Вызовы и конструкции <code>texture</code>
- [L242](../../../native/hots-native-app/src/ui.rs#L242) <code>pub(crate) fn hud_texture_id( context: &amp;egui::Context, app: &amp;mut NativeApp, key: &amp;&#x27;static str, ) -&gt; Option&lt;egui::TextureId&gt;</code> Вызовы и конструкции <code>find_map, then_some, texture</code>
- [L260](../../../native/hots-native-app/src/ui.rs#L260) <code>pub(crate) fn palette_of(app: &amp;NativeApp) -&gt; theme::Palette</code> Вызовы и конструкции <code>palette</code>
- [L264](../../../native/hots-native-app/src/ui.rs#L264) <code>fn workspace_label(workspace: Workspace) -&gt; &amp;&#x27;static str</code>
- [L285](../../../native/hots-native-app/src/ui.rs#L285) <code>fn camera_mode_meta(mode: CameraMode) -&gt; (&amp;&#x27;static str, &amp;&#x27;static str, &amp;&#x27;static str)</code>
- [L307](../../../native/hots-native-app/src/ui.rs#L307) <code>fn fog_state(app: &amp;NativeApp) -&gt; Option&lt;u8&gt;</code> Вызовы и конструкции <code>then_some</code>
- [L312](../../../native/hots-native-app/src/ui.rs#L312) <code>fn set_fog(app: &amp;mut NativeApp, state: Option&lt;u8&gt;)</code> One source of truth for the fog of war: off, or seen through one team.
- [L328](../../../native/hots-native-app/src/ui.rs#L328) <code>fn toggle_theme(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>set_theme, next</code>
- [L332](../../../native/hots-native-app/src/ui.rs#L332) <code>fn set_theme(context: &amp;egui::Context, app: &amp;mut NativeApp, theme: theme::Theme)</code> Вызовы и конструкции <code>apply, save</code>
- [L340](../../../native/hots-native-app/src/ui.rs#L340) <code>fn toggle_settings(app: &amp;mut NativeApp)</code>
- [L348](../../../native/hots-native-app/src/ui.rs#L348) <code>fn clear_plan(app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>clear</code>
- [L356](../../../native/hots-native-app/src/ui.rs#L356) <code>fn save_graphics(app: &amp;NativeApp)</code> Вызовы и конструкции <code>save_graphics_preferences</code>
- [L366](../../../native/hots-native-app/src/ui.rs#L366) <code>fn roster_hero(app: &amp;NativeApp, blue: bool, slot: usize) -&gt; usize</code> Вызовы и конструкции <code>roster</code>
- [L370](../../../native/hots-native-app/src/ui.rs#L370) <code>pub(crate) fn hero_name_role(index: usize) -&gt; (&amp;&#x27;static str, &amp;&#x27;static str)</code> Вызовы и конструкции <code>hero, as_str, unwrap_or</code>
- [L377](../../../native/hots-native-app/src/ui.rs#L377) <code>fn slot_name_role(app: &amp;NativeApp, blue: bool, slot: usize) -&gt; (String, &amp;&#x27;static str)</code> Name and role of a slot&#x27;s hero; a replay&#x27;s hero that the catalog lacks has the name the replay gives it. · Вызовы и конструкции <code>roster_hero, let, hero_name_role, engine_draws, then, hero</code>
- [L389](../../../native/hots-native-app/src/ui.rs#L389) <code>fn select_slot(app: &amp;mut NativeApp, blue: bool, slot: usize, focus: bool)</code> Select a roster slot; &#96;focus&#96; also moves the camera to the hero. · Вызовы и конструкции <code>engine_draws, choose, focus_camera_on_unit</code>
- [L409](../../../native/hots-native-app/src/ui.rs#L409) <code>fn focus_camera_on_unit(app: &amp;mut NativeApp, unit_id: u32)</code> Вызовы и конструкции <code>engine_draws, focus</code>
- [L417](../../../native/hots-native-app/src/ui.rs#L417) <code>fn party_frame_texture( context: &amp;egui::Context, app: &amp;mut NativeApp, hero_index: usize, ) -&gt; Option&lt;egui::TextureId&gt;</code> Retail party-frame banner for a hero, if the game provides one. · Вызовы и конструкции <code>hero, party_frame_candidates, failure, is_some, texture</code>
- [L434](../../../native/hots-native-app/src/ui.rs#L434) <code>fn global_shortcuts(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> ─────────────────────────── keyboard shortcuts ─────────────────────────── · Вызовы и конструкции <code>input_mut, consume_key, palette_state, opened, set_palette_state, wants_keyboard_input</code>
- [L474](../../../native/hots-native-app/src/ui.rs#L474) <code>fn edits_a_map(app: &amp;NativeApp) -&gt; bool</code> The map&#x27;s editor has the screen: it has a way back and a &quot;play&quot; of its own. · Вызовы и конструкции <code>cfg, all, screen_is_its, not</code>
- [L486](../../../native/hots-native-app/src/ui.rs#L486) <code>pub fn command_bar(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Workspace shortcuts (Tactics / Replay). Runs before the viewport so Ctrl+digit never reaches the ability hotkeys. · Вызовы и конструкции <code>wants_keyboard_input, has_the_keys, let, input_mut, find, consume_key</code>
- [L545](../../../native/hots-native-app/src/ui.rs#L545) <code>fn nav_item(ui: &amp;mut egui::Ui, icon: &amp;str, label: &amp;str, selected: bool, tip: &amp;str, shortcut: Option&lt;&amp;str&gt;) -&gt; egui::Response</code> ───────────────────────────── navigation rail ───────────────────────────── · Вызовы и конструкции <code>pal, let, allocate_exact_size, click, is_rect_visible, ctx</code>
- [L602](../../../native/hots-native-app/src/ui.rs#L602) <code>fn navigation_rail(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>palette_of, left, exact_width, resizable, show_separator_line, frame</code>
- [L715](../../../native/hots-native-app/src/ui.rs#L715) <code>pub fn top_menu(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> ─────────────────────────────── top bar ─────────────────────────────── · Вызовы и конструкции <code>global_shortcuts, navigation_rail, palette_of, top, exact_height, show_separator_line</code>
- [L758](../../../native/hots-native-app/src/ui.rs#L758) <code>fn search_box(ui: &amp;mut egui::Ui, rect: Rect)</code> Вызовы и конструкции <code>pal, interact, click, ctx, animate_bool_with_time, with</code>
- [L807](../../../native/hots-native-app/src/ui.rs#L807) <code>fn breadcrumb(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>palette_of, add_space, icon_button, clicked, label, size</code>
- [L847](../../../native/hots-native-app/src/ui.rs#L847) <code>fn bar_separator(ui: &amp;mut egui::Ui)</code> Вызовы и конструкции <code>pal, let, allocate_exact_size, hover, painter, line_segment</code>
- [L857](../../../native/hots-native-app/src/ui.rs#L857) <code>fn top_bar_actions(context: &amp;egui::Context, ui: &amp;mut egui::Ui, app: &amp;mut NativeApp)</code> Right side of the top bar, laid out right-to-left. · Вызовы и конструкции <code>palette_of, painter, layout_no_wrap, semibold, let, allocate_exact_size</code>
- [L1001](../../../native/hots-native-app/src/ui.rs#L1001) <code>fn choose_build(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp)</code> Beside &quot;Играть&quot;: the version of the game the engine runs, and the others there are. · Вызовы и конструкции <code>let, own_build, pal, size, color, add</code>
- [L1029](../../../native/hots-native-app/src/ui.rs#L1029) <code>fn PaletteState::opened() -&gt; Self</code>
- [L1038](../../../native/hots-native-app/src/ui.rs#L1038) <code>fn palette_state(context: &amp;egui::Context) -&gt; PaletteState</code> Вызовы и конструкции <code>data, unwrap_or_default</code>
- [L1045](../../../native/hots-native-app/src/ui.rs#L1045) <code>fn set_palette_state(context: &amp;egui::Context, state: PaletteState)</code> Вызовы и конструкции <code>data_mut, insert_temp</code>
- [L1077](../../../native/hots-native-app/src/ui.rs#L1077) <code>fn palette_entries(app: &amp;NativeApp) -&gt; Vec&lt;PaletteEntry&gt;</code> Вызовы и конструкции <code>workspace_label, then_some, Workspace, enumerate, Map, let</code>
- [L1263](../../../native/hots-native-app/src/ui.rs#L1263) <code>fn run_palette_action(context: &amp;egui::Context, app: &amp;mut NativeApp, action: PaletteAction)</code> Вызовы и конструкции <code>Workspace, Map, cfg, all, begin, map_slug</code>
- [L1323](../../../native/hots-native-app/src/ui.rs#L1323) <code>fn command_palette(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>palette_state, palette_of, palette_entries, to_lowercase, split_whitespace, filter</code>
- [L1512](../../../native/hots-native-app/src/ui.rs#L1512) <code>fn shortcuts_window(context: &amp;egui::Context, app: &amp;NativeApp)</code> Вызовы и конструкции <code>flag, palette_of, window, open, resizable, anchor</code>
- [L1618](../../../native/hots-native-app/src/ui.rs#L1618) <code>pub(crate) fn launch_credit(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> ───────────────────────────── settings ───────────────────────────── A non-interactive launch credit. It stays above the map and never takes input. · Вызовы и конструкции <code>input, viewport, unwrap_or, get_or_insert_with, elapsed, as_secs_f32</code>
- [L1645](../../../native/hots-native-app/src/ui.rs#L1645) <code>fn project_license(ui: &amp;mut egui::Ui)</code> Keep both licenses accessible in the portable executable without external files. · Вызовы и конструкции <code>ctx, data, unwrap_or_default, add_space, button, clicked</code>
- [L1668](../../../native/hots-native-app/src/ui.rs#L1668) <code>pub fn settings_workspace(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>palette_of, frame, fill, inner_margin, show, data</code>
- [L1974](../../../native/hots-native-app/src/ui.rs#L1974) <code>pub fn fps_overlay(context: &amp;egui::Context, app: &amp;NativeApp)</code> Desktop shows FPS in the top bar; Android keeps a floating counter. · Вызовы и конструкции <code>not, palette_of, order, anchor, interactable, show</code>
- [L2005](../../../native/hots-native-app/src/ui.rs#L2005) <code>pub fn team_panels(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> ───────────────────────────── team panels ───────────────────────────── · Вызовы и конструкции <code>cfg, all, screen_is_its, panels, team_panel</code>
- [L2015](../../../native/hots-native-app/src/ui.rs#L2015) <code>fn team_panel(context: &amp;egui::Context, app: &amp;mut NativeApp, blue: bool)</code> Вызовы и конструкции <code>palette_of, animate_bool_with_time, with, lerp, left, right</code>
- [L2054](../../../native/hots-native-app/src/ui.rs#L2054) <code>fn team_vision_toggle(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, blue: bool)</code> Вызовы и конструкции <code>fog_state, icon_button_sized, clicked, set_fog</code>
- [L2077](../../../native/hots-native-app/src/ui.rs#L2077) <code>fn team_panel_expanded(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, blue: bool)</code> Вызовы и конструкции <code>palette_of, team_color, horizontal, spacing_mut, let, allocate_exact_size</code>
- [L2130](../../../native/hots-native-app/src/ui.rs#L2130) <code>fn team_panel_collapsed(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, blue: bool)</code> Вызовы и конструкции <code>palette_of, team_color, vertical_centered, spacing_mut, icon_button_sized, clicked</code>
- [L2220](../../../native/hots-native-app/src/ui.rs#L2220) <code>fn hero_row(ui: &amp;mut egui::Ui, app: &amp;mut NativeApp, blue: bool, slot: usize)</code> Вызовы и конструкции <code>palette_of, team_color, roster_hero, let, slot_name_role, available_width</code>
- [L2533](../../../native/hots-native-app/src/ui.rs#L2533) <code>pub fn timeline(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> ───────────────────────── bottom HUD / timeline ───────────────────────── · Вызовы и конструкции <code>palette_of, bottom, exact_height, console_height, show_separator_line, frame</code>
- [L2550](../../../native/hots-native-app/src/ui.rs#L2550) <code>pub(crate) fn replay_list(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> The list of replays, as long as it is wanted. · Вызовы и конструкции <code>replay_list_window</code>
- [L2557](../../../native/hots-native-app/src/ui.rs#L2557) <code>fn replay_list_window(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> The user&#x27;s replays; the engine opens those of its own build. · Вызовы и конструкции <code>palette_of, engine_draws, get_or_insert_with, window, open, resizable</code>
- [L2647](../../../native/hots-native-app/src/ui.rs#L2647) <code>pub fn workspace(context: &amp;egui::Context, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>palette_of, frame, fill, inner_margin, show, available_size</code>
- [L2668](../../../native/hots-native-app/src/ui.rs#L2668) <code>pub(crate) fn camera_controls(ui: &amp;mut egui::Ui, rect: Rect, app: &amp;mut NativeApp)</code> Вызовы и конструкции <code>palette_of, order, fixed_pos, right, top, show</code>
- [L2719](../../../native/hots-native-app/src/ui.rs#L2719) <code>pub(crate) fn team_color(p: &amp;theme::Palette, blue: bool) -&gt; Color32</code>
- [L2727](../../../native/hots-native-app/src/ui.rs#L2727) <code>fn format_time(seconds: f32) -&gt; String</code> Вызовы и конструкции <code>max, round</code>

## [native/hots-native-app/src/ui_kit.rs](../../../native/hots-native-app/src/ui_kit.rs)

Fluent-style building blocks for Tank Field&#x27;s immediate-mode chrome:

Типы и модули <code>Window</code>

- [L10](../../../native/hots-native-app/src/ui_kit.rs#L10) <code>pub fn pal(ui: &amp;Ui) -&gt; Palette</code> Вызовы и конструкции <code>current, ctx</code>
- [L14](../../../native/hots-native-app/src/ui_kit.rs#L14) <code>pub fn semibold(text: impl Into&lt;String&gt;, size: f32) -&gt; RichText</code> Вызовы и конструкции <code>family, semibold, size</code>
- [L18](../../../native/hots-native-app/src/ui_kit.rs#L18) <code>pub fn mix(a: Color32, b: Color32, t: f32) -&gt; Color32</code> Вызовы и конструкции <code>clamp, to_array, round, from_rgba_premultiplied, channel</code>
- [L26](../../../native/hots-native-app/src/ui_kit.rs#L26) <code>pub fn with_alpha(color: Color32, alpha: f32) -&gt; Color32</code> Вызовы и конструкции <code>gamma_multiply, clamp</code>
- [L31](../../../native/hots-native-app/src/ui_kit.rs#L31) <code>pub fn layer_frame(p: &amp;Palette) -&gt; Frame</code> Docked &quot;layer&quot; card on the Mica base. · Вызовы и конструкции <code>fill, stroke, corner_radius, inner_margin, same</code>
- [L40](../../../native/hots-native-app/src/ui_kit.rs#L40) <code>pub fn acrylic_frame(p: &amp;Palette) -&gt; Frame</code> Floating acrylic surface above the 3D viewport. · Вызовы и конструкции <code>fill, stroke, corner_radius, inner_margin, same, shadow</code>
- [L54](../../../native/hots-native-app/src/ui_kit.rs#L54) <code>fn hover_t(ui: &amp;Ui, response: &amp;Response) -&gt; f32</code> Вызовы и конструкции <code>ctx, animate_bool_with_time, with, hovered</code>
- [L60](../../../native/hots-native-app/src/ui_kit.rs#L60) <code>pub fn tip(response: Response, title: &amp;str, shortcut: Option&lt;&amp;str&gt;, body: Option&lt;&amp;str&gt;) -&gt; Response</code> Rich tooltip: bold title, optional keycap shortcut, optional description. · Вызовы и конструкции <code>pal, set_max_width, horizontal, label, semibold, color</code>
- [L83](../../../native/hots-native-app/src/ui_kit.rs#L83) <code>pub fn icon_button( ui: &amp;mut Ui, icon: &amp;str, selected: bool, enabled: bool, title: &amp;str, shortcut: Option&lt;&amp;str&gt;, ) -&gt; Response</code> Square icon button (32 px) with animated hover and a selected state. · Вызовы и конструкции <code>icon_button_sized</code>
- [L95](../../../native/hots-native-app/src/ui_kit.rs#L95) <code>pub fn icon_button_sized( ui: &amp;mut Ui, icon: &amp;str, side: f32, selected: bool, enabled: bool, title: &amp;str, shortcut: Option&lt;&amp;str&gt;, body: Option&lt;&amp;str&gt;, ) -&gt; Response</code> Вызовы и конструкции <code>pal, click, hover, let, allocate_exact_size, splat</code>
- [L149](../../../native/hots-native-app/src/ui_kit.rs#L149) <code>pub fn button(ui: &amp;mut Ui, icon: Option&lt;&amp;str&gt;, label: &amp;str, accent: bool) -&gt; Response</code> Text button in Fluent &quot;subtle&quot; or &quot;accent&quot; style. · Вызовы и конструкции <code>pal, semibold, painter, layout_no_wrap, size, let</code>
- [L186](../../../native/hots-native-app/src/ui_kit.rs#L186) <code>pub fn keycap(ui: &amp;mut Ui, key: &amp;str) -&gt; Response</code> Вызовы и конструкции <code>pal, painter, layout_no_wrap, trim, proportional, size</code>
- [L219](../../../native/hots-native-app/src/ui_kit.rs#L219) <code>pub fn shortcut_keys(ui: &amp;mut Ui, combo: &amp;str)</code> &quot;Ctrl+K&quot; → two keycaps. · Вызовы и конструкции <code>scope, spacing_mut, split, layout, prefer_right_to_left, rev</code>
- [L237](../../../native/hots-native-app/src/ui_kit.rs#L237) <code>pub fn key_hint(ui: &amp;mut Ui, combo: &amp;str, action: &amp;str)</code> Keycaps followed by a muted action label. · Вызовы и конструкции <code>pal, horizontal, spacing_mut, shortcut_keys, label, size</code>
- [L247](../../../native/hots-native-app/src/ui_kit.rs#L247) <code>pub fn toggle_switch(ui: &amp;mut Ui, on: &amp;mut bool) -&gt; Response</code> Win11 toggle switch. · Вызовы и конструкции <code>pal, let, allocate_exact_size, click, clicked, mark_changed</code>
- [L293](../../../native/hots-native-app/src/ui_kit.rs#L293) <code>pub fn segmented&lt;T: PartialEq + Copy&gt;( ui: &amp;mut Ui, id_salt: &amp;str, current: &amp;mut T, options: &amp;[(T, &amp;str, Option&lt;Color32&gt;)], ) -&gt; bool</code> Pill segmented control with an animated selection indicator. Returns true when the value changed. · Вызовы и конструкции <code>pal, proportional, painter, layout_no_wrap, size, let</code>
- [L393](../../../native/hots-native-app/src/ui_kit.rs#L393) <code>pub fn menu_item( ui: &amp;mut Ui, icon: &amp;str, label: &amp;str, shortcut: Option&lt;&amp;str&gt;, enabled: bool, ) -&gt; Response</code> Menu row: icon, label, right-aligned shortcut. Works inside popups. · Вызовы и конструкции <code>pal, available_width, max, click, hover, let</code>
- [L437](../../../native/hots-native-app/src/ui_kit.rs#L437) <code>pub fn menu_heading(ui: &amp;mut Ui, text: &amp;str)</code> Вызовы и конструкции <code>pal, add_space, horizontal, label, semibold, color</code>
- [L448](../../../native/hots-native-app/src/ui_kit.rs#L448) <code>pub fn line(painter: &amp;egui::Painter, at: Pos2, text: &amp;str, font: FontId, color: Color32, width: f32)</code> A line of text from its left centre, cut with &quot;…&quot; where it would be wider. · Вызовы и конструкции <code>simple_singleline, truncate_at_width, max, layout_job, galley, size</code>
- [L456](../../../native/hots-native-app/src/ui_kit.rs#L456) <code>pub fn switch_row(ui: &amp;mut Ui, icon: &amp;str, label: &amp;str, value: &amp;mut bool) -&gt; bool</code> Compact &quot;label + switch&quot; row for flyouts. · Вызовы и конструкции <code>pal, horizontal, set_min_height, add_space, label, size</code>
- [L473](../../../native/hots-native-app/src/ui_kit.rs#L473) <code>pub fn settings_card( ui: &amp;mut Ui, icon: &amp;str, title: &amp;str, description: &amp;str, trailing: impl FnOnce(&amp;mut Ui), )</code> Win11 Settings card row: icon, title, description, trailing control. · Вызовы и конструкции <code>pal, fill, stroke, corner_radius, inner_margin, symmetric</code>
- [L506](../../../native/hots-native-app/src/ui_kit.rs#L506) <code>pub fn info_bar(ui: &amp;mut Ui, color: Color32, icon: &amp;str, title: &amp;str, message: &amp;str)</code> InfoBar (Fluent): tinted strip with icon, title and message. · Вызовы и конструкции <code>pal, fill, mix, stroke, with_alpha, corner_radius</code>
- [L524](../../../native/hots-native-app/src/ui_kit.rs#L524) <code>pub fn round_corners(painter: &amp;egui::Painter, rect: Rect, radius: f32, color: Color32)</code> Mask the four corners of &#96;rect&#96; with &#96;color&#96; so a wgpu-painted scene reads as a rounded card on the Mica base. · Вызовы и конструкции <code>left_top, right_top, right_bottom, left_bottom, colored_vertex, angled</code>
- [L557](../../../native/hots-native-app/src/ui_kit.rs#L557) <code>pub fn flag(ctx: &amp;egui::Context, id: Id) -&gt; bool</code> Persistent per-id boolean in egui memory (UI-only state). · Вызовы и конструкции <code>data, unwrap_or</code>
- [L561](../../../native/hots-native-app/src/ui_kit.rs#L561) <code>pub fn set_flag(ctx: &amp;egui::Context, id: Id, value: bool)</code> Вызовы и конструкции <code>data_mut, insert_temp</code>
- [L578](../../../native/hots-native-app/src/ui_kit.rs#L578) <code>pub fn free_place(context: &amp;egui::Context, place: Rect)</code> Where floating windows begin: the picture without the bars over it. They can be moved anywhere after that. · Вызовы и конструкции <code>data_mut, insert_temp</code>
- [L581](../../../native/hots-native-app/src/ui_kit.rs#L581) <code>pub fn window&lt;&#x27;a&gt;(icon: &amp;&#x27;static str, title: impl Into&lt;String&gt;, id: &amp;str) -&gt; Window&lt;&#x27;a&gt;</code>
- [L586](../../../native/hots-native-app/src/ui_kit.rs#L586) <code>pub fn Window&lt;&#x27;a&gt;::open(mut self, open: &amp;&#x27;a mut bool) -&gt; Self</code>
- [L590](../../../native/hots-native-app/src/ui_kit.rs#L590) <code>pub fn Window&lt;&#x27;a&gt;::resizable(mut self, sizes: bool) -&gt; Self</code>
- [L594](../../../native/hots-native-app/src/ui_kit.rs#L594) <code>pub fn Window&lt;&#x27;a&gt;::vscroll(mut self, scrolls: bool) -&gt; Self</code>
- [L598](../../../native/hots-native-app/src/ui_kit.rs#L598) <code>pub fn Window&lt;&#x27;a&gt;::default_pos(mut self, at: impl Into&lt;Pos2&gt;) -&gt; Self</code>
- [L602](../../../native/hots-native-app/src/ui_kit.rs#L602) <code>pub fn Window&lt;&#x27;a&gt;::default_width(mut self, width: f32) -&gt; Self</code> Вызовы и конструкции <code>default_width</code>
- [L606](../../../native/hots-native-app/src/ui_kit.rs#L606) <code>pub fn Window&lt;&#x27;a&gt;::default_height(mut self, height: f32) -&gt; Self</code> Вызовы и конструкции <code>default_height</code>
- [L610](../../../native/hots-native-app/src/ui_kit.rs#L610) <code>pub fn Window&lt;&#x27;a&gt;::default_size(mut self, size: impl Into&lt;Vec2&gt;) -&gt; Self</code> Вызовы и конструкции <code>default_size</code>
- [L614](../../../native/hots-native-app/src/ui_kit.rs#L614) <code>pub fn Window&lt;&#x27;a&gt;::min_size(mut self, size: impl Into&lt;Vec2&gt;) -&gt; Self</code> Вызовы и конструкции <code>min_size</code>
- [L618](../../../native/hots-native-app/src/ui_kit.rs#L618) <code>pub fn Window&lt;&#x27;a&gt;::fixed_size(mut self, size: impl Into&lt;Vec2&gt;) -&gt; Self</code> Вызовы и конструкции <code>fixed_size</code>
- [L622](../../../native/hots-native-app/src/ui_kit.rs#L622) <code>pub fn Window&lt;&#x27;a&gt;::anchor(mut self, align: Align2, offset: impl Into&lt;Vec2&gt;) -&gt; Self</code> Вызовы и конструкции <code>anchor</code>
- [L626](../../../native/hots-native-app/src/ui_kit.rs#L626) <code>pub fn Window&lt;&#x27;a&gt;::show(self, context: &amp;egui::Context, add: impl FnOnce(&amp;mut Ui))</code> Вызовы и конструкции <code>is_some_and, current, let, with, cumulative_pass_nr, data_mut</code>

## [native/hots-native-app/src/upon.tsv](../../../native/hots-native-app/src/upon.tsv)

Таблица данных движка
