# Проект карты и редактор

[Все разделы](README.md)

## [native/hots-map-project/Cargo.toml](../../../native/hots-map-project/Cargo.toml)

Состав пакета, зависимости и параметры Cargo


## [native/hots-map-project/examples/areas.rs](../../../native/hots-map-project/examples/areas.rs)

Pictures of areas from above, without the engine: &#96;cargo run -p hots-map-project --example areas -- FOLDER&#96;. Heights are shaded, shut cells are red,

- [L5](../../../native/hots-map-project/examples/areas.rs#L5) <code>fn seed(name: &amp;str, radius: f64) -&gt; Seed</code>
- [L8](../../../native/hots-map-project/examples/areas.rs#L8) <code>fn main()</code> Вызовы и конструкции <code>args, nth, expect, seed, growth, houses</code>

## [native/hots-map-project/examples/drill_arena.rs](../../../native/hots-map-project/examples/drill_arena.rs)

The arena of the trainings: one rectangle of stone under the sun, with the stands of the game&#x27;s own arena around it. Every training puts its own

Типы и модули <code>P, Work</code>

- [L19](../../../native/hots-map-project/examples/drill_arena.rs#L19) <code>fn far(a: P, b: P) -&gt; f64</code> Вызовы и конструкции <code>hypot</code>
- [L20](../../../native/hots-map-project/examples/drill_arena.rs#L20) <code>fn smooth(a: f64, b: f64, v: f64) -&gt; f64</code> Вызовы и конструкции <code>clamp</code>
- [L21](../../../native/hots-map-project/examples/drill_arena.rs#L21) <code>fn hash(x: i32, y: i32, salt: u32) -&gt; f64</code> Вызовы и конструкции <code>wrapping_mul</code>
- [L27](../../../native/hots-map-project/examples/drill_arena.rs#L27) <code>fn noise(p: P, size: f64, salt: u32) -&gt; f64</code> Вызовы и конструкции <code>let, floor, smooth, hash</code>
- [L36](../../../native/hots-map-project/examples/drill_arena.rs#L36) <code>fn open(p: P) -&gt; f64</code> Cells from the edge of the playing ground, inside more than 0. · Вызовы и конструкции <code>let, abs, min</code>
- [L43](../../../native/hots-map-project/examples/drill_arena.rs#L43) <code>fn Work::put(&amp;mut self, name: &amp;str, variation: u16, at: P, model: f64, scale: f64, height: f64)</code> Вызовы и конструкции <code>decor</code>
- [L49](../../../native/hots-map-project/examples/drill_arena.rs#L49) <code>fn Work::both(&amp;mut self, name: &amp;str, variation: u16, at: P, model: f64, scale: f64, height: f64)</code> Left and right of the middle. · Вызовы и конструкции <code>put</code>
- [L55](../../../native/hots-map-project/examples/drill_arena.rs#L55) <code>fn main() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>args, nth, ok_or, var, is_ok, let</code>

## [native/hots-map-project/examples/sculpt.rs](../../../native/hots-map-project/examples/sculpt.rs)

Pictures of a whole ground made of noise, rain and textures, without the engine: &#96;cargo run -p hots-map-project --example sculpt -- FOLDER&#96;.

- [L5](../../../native/hots-map-project/examples/sculpt.rs#L5) <code>fn main()</code> Вызовы и конструкции <code>args, nth, expect, contains, then_some, to_vec</code>

## [native/hots-map-project/examples/winter.rs](../../../native/hots-map-project/examples/winter.rs)

«Новогодняя долина — Ледяная корона»: a winter arena of three lanes with its forts and camps, a square with a Christmas tree, a frozen lake, a nest one rides from and caves for training under it all.

Типы и модули <code>P, Town, Plan, Work, tests</code>

- [L14](../../../native/hots-map-project/examples/winter.rs#L14) <code>fn at(p: P) -&gt; At</code>
- [L16](../../../native/hots-map-project/examples/winter.rs#L16) <code>fn far(a: P, b: P) -&gt; f64</code> Вызовы и конструкции <code>hypot</code>
- [L17](../../../native/hots-map-project/examples/winter.rs#L17) <code>fn piece(p: P, a: P, b: P) -&gt; f64</code> Вызовы и конструкции <code>let, max, clamp, far</code>
- [L22](../../../native/hots-map-project/examples/winter.rs#L22) <code>fn from_way(p: P, way: &amp;[P]) -&gt; f64</code> Вызовы и конструкции <code>windows, piece, fold</code>
- [L24](../../../native/hots-map-project/examples/winter.rs#L24) <code>fn facing(from: P, to: P) -&gt; f64</code> How a house is turned that looks from there to there: at 0 its door is on the lower side. · Вызовы и конструкции <code>atan2, to_degrees</code>
- [L25](../../../native/hots-map-project/examples/winter.rs#L25) <code>fn over(p: P) -&gt; P</code>
- [L26](../../../native/hots-map-project/examples/winter.rs#L26) <code>fn down(p: P) -&gt; P</code>
- [L28](../../../native/hots-map-project/examples/winter.rs#L28) <code>fn hash(x: i32, y: i32, salt: u32) -&gt; f64</code> Chance by a place: always the same. · Вызовы и конструкции <code>wrapping_mul</code>
- [L34](../../../native/hots-map-project/examples/winter.rs#L34) <code>fn noise(p: P, size: f64, salt: u32) -&gt; f64</code> Вызовы и конструкции <code>let, floor, hash</code>
- [L99](../../../native/hots-map-project/examples/winter.rs#L99) <code>fn Town::at(&amp;self, u: f64, n: f64) -&gt; P</code> Вызовы и конструкции <code>let, to_radians, sin_cos</code>
- [L100](../../../native/hots-map-project/examples/winter.rs#L100) <code>fn Town::of(&amp;self, p: P) -&gt; P</code> Вызовы и конструкции <code>let, to_radians, sin_cos</code>
- [L102](../../../native/hots-map-project/examples/winter.rs#L102) <code>fn Town::put(&amp;self, u: f64, n: f64) -&gt; P</code> What stands in a yard keeps to the grid of the map. · Вызовы и конструкции <code>round</code>
- [L105](../../../native/hots-map-project/examples/winter.rs#L105) <code>fn folded(p: P) -&gt; P</code> The blue side&#x27;s upper half of what is there. · Вызовы и конструкции <code>over, down</code>
- [L107](../../../native/hots-map-project/examples/winter.rs#L107) <code>fn yard(p: P) -&gt; (f64, P)</code> Cells inside of the nearest town&#x27;s yard, and the place in it. · Вызовы и конструкции <code>folded, abs, min, max_by, total_cmp, unwrap_or</code>
- [L127](../../../native/hots-map-project/examples/winter.rs#L127) <code>fn rampart(p: P) -&gt; bool</code> The short abutment under the natural rock, beyond the breakable wall. The stone ledge curves back, leaving both shoulders open. · Вызовы и конструкции <code>any, folded, contains, abs</code>
- [L134](../../../native/hots-map-project/examples/winter.rs#L134) <code>fn ledge(u: f64, n: f64, side: bool) -&gt; f64</code> Вызовы и конструкции <code>abs, piece, max</code>
- [L142](../../../native/hots-map-project/examples/winter.rs#L142) <code>fn cave(p: P) -&gt; f64</code> How far inside of the blue side&#x27;s caves it is. · Вызовы и конструкции <code>far, from_way, disc, way, into_iter, fold</code>
- [L155](../../../native/hots-map-project/examples/winter.rs#L155) <code>fn hides(p: P) -&gt; f64</code> 1: right behind it, as the camera looks, one walks; 0: nobody does. · Вызовы и конструкции <code>cave, far, floor, fold, clamp</code>
- [L163](../../../native/hots-map-project/examples/winter.rs#L163) <code>fn Plan::new() -&gt; Self</code> Вызовы и конструкции <code>to_vec, extend, rev, over, down</code>
- [L175](../../../native/hots-map-project/examples/winter.rs#L175) <code>fn Plan::open(&amp;self, p: P) -&gt; f64</code> Cells from the nearest edge of what one can walk on, inside of it above nothing. Both halves are asked as the blue one. · Вызовы и конструкции <code>cave, over, valley</code>
- [L176](../../../native/hots-map-project/examples/winter.rs#L176) <code>fn Plan::valley(&amp;self, p: P) -&gt; f64</code> Вызовы и конструкции <code>over, far, hypot, min, from_way, way</code>
- [L225](../../../native/hots-map-project/examples/winter.rs#L225) <code>fn Plan::nook(&amp;self, middle: P, r: f64) -&gt; P</code> Where a house has its back in the woods and its door at the clearing: so far from its middle, deepest in what is shut. · Вызовы и конструкции <code>let, to_radians, sin_cos, min_by, open, fold</code>
- [L229](../../../native/hots-map-project/examples/winter.rs#L229) <code>fn Plan::lanes(&amp;self, p: P) -&gt; f64</code> Вызовы и конструкции <code>into_iter, from_way, fold</code>
- [L233](../../../native/hots-map-project/examples/winter.rs#L233) <code>fn mirrored(name: &amp;str, is_down: bool) -&gt; String</code> The name of what stands on the other side: a gate and a wall lie in one direction, and it is a part of their names. · Вызовы и конструкции <code>find, bytes, take_while, count, parse, unwrap_or</code>
- [L259](../../../native/hots-map-project/examples/winter.rs#L259) <code>fn Work::decor(&amp;mut self, name: &amp;str, variation: u16, at: P, model: f64, scale: f64, height: f64, solid: Option&lt;bool&gt;)</code> Вызовы и конструкции <code>decor</code>
- [L264](../../../native/hots-map-project/examples/winter.rs#L264) <code>fn Work::both(&amp;mut self, name: &amp;str, variation: u16, at: P, model: f64, scale: f64, height: f64, solid: Option&lt;bool&gt;)</code> Вызовы и конструкции <code>decor, abs, over</code>
- [L269](../../../native/hots-map-project/examples/winter.rs#L269) <code>fn Work::building(&amp;mut self, name: &amp;str, at: P)</code> A building of the blue side and its brother of the red one. · Вызовы и конструкции <code>let, starts_with, unit, over, mirrored</code>
- [L276](../../../native/hots-map-project/examples/winter.rs#L276) <code>fn Work::four(&amp;mut self, name: &amp;str, at: P)</code> Вызовы и конструкции <code>building, mirrored, down</code>
- [L280](../../../native/hots-map-project/examples/winter.rs#L280) <code>fn Work::unit(&amp;mut self, name: &amp;str, player: u8, at: P, facing: f64)</code> Вызовы и конструкции <code>unit</code>
- [L281](../../../native/hots-map-project/examples/winter.rs#L281) <code>fn Work::camp(&amp;mut self, kind: CampKind, at: P, facing: f64)</code> Вызовы и конструкции <code>camp, abs, over</code>
- [L286](../../../native/hots-map-project/examples/winter.rs#L286) <code>fn Work::body(&amp;self, name: &amp;str, variation: u16, model: f64, scale: f64) -&gt; Option&lt;(P, P)&gt;</code> The rectangle a decoration takes when it is turned so: from its middle to a corner, and from its own place to that middle. · Вызовы и конструкции <code>let, to_radians, sin_cos, abs</code>
- [L294](../../../native/hots-map-project/examples/winter.rs#L294) <code>fn Work::block(&amp;mut self, name: &amp;str, variation: u16, middle: P, model: f64, scale: f64)</code> Its middle there, not its own place; and on the other side the same turned back. · Вызовы и конструкции <code>over, body, decor</code>
- [L307](../../../native/hots-map-project/examples/winter.rs#L307) <code>fn main() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, from_slice, read, as_array, ok_or</code>
- [L531](../../../native/hots-map-project/examples/winter.rs#L531) <code>fn Work::towns(&amp;mut self)</code> Every town by one measure: the gate across the lane, a tower and a wall on each side of it; in the yard behind, the hall to the left of the street and the well to the right, one across from the other; the live wall ends in the cliff on either side. · Вызовы и конструкции <code>enumerate, put, unit, four, building, both</code>
- [L609](../../../native/hots-map-project/examples/winter.rs#L609) <code>fn Work::ours(&amp;mut self, name: &amp;str, variation: u16, at: P, model: f64, scale: f64)</code> A thing of the set this map has for its own (tools/frostcrown/decor.py). · Вызовы и конструкции <code>both</code>
- [L610](../../../native/hots-map-project/examples/winter.rs#L610) <code>fn Work::glow(&amp;mut self, name: &amp;str, at: P, scale: f64, height: f64)</code> Вызовы и конструкции <code>both</code>
- [L611](../../../native/hots-map-project/examples/winter.rs#L611) <code>fn Work::camps(&amp;mut self)</code> Вызовы и конструкции <code>camp, Camp, iter_mut, rev, find, is_camp</code>
- [L643](../../../native/hots-map-project/examples/winter.rs#L643) <code>fn Work::nest(&amp;mut self)</code> The camp that is no game&#x27;s: young drakonids keep an old one in the ice, and who beats them rides it (map.galaxy). · Вызовы и конструкции <code>camp, guard, unit, last_mut, Machine, decor</code>
- [L658](../../../native/hots-map-project/examples/winter.rs#L658) <code>fn Work::caves(&amp;mut self)</code> The mouth under its seal, and what is below: a cave for either side, a tunnel between them. · Вызовы и конструкции <code>unit, ours, into_iter, enumerate, both, glow</code>
- [L734](../../../native/hots-map-project/examples/winter.rs#L734) <code>fn Work::square(&amp;mut self)</code> The tree with the presents, the houses, the market around it. · Вызовы и конструкции <code>let, to_radians, sin_cos, into_iter, enumerate, decor</code>
- [L789](../../../native/hots-map-project/examples/winter.rs#L789) <code>fn Work::lake(&amp;mut self)</code> Вызовы и конструкции <code>unit, over, last_mut, decor, both</code>
- [L820](../../../native/hots-map-project/examples/winter.rs#L820) <code>fn Work::bases(&amp;mut self, plan: &amp;Plan)</code> Gateways from the cores to the lanes and the quiet corners of the bases. · Вызовы и конструкции <code>both, over, decor, nook, ours, facing</code>
- [L847](../../../native/hots-map-project/examples/winter.rs#L847) <code>fn Work::woods(&amp;mut self, plan: &amp;Plan)</code> The woods: whole rocks with their trees where there is room, then firs; mountains far around. · Вызовы и конструкции <code>both, all, open, hash, powf, let</code>
- [L914](../../../native/hots-map-project/examples/winter.rs#L914) <code>fn Work::bushes(&amp;mut self, plan: &amp;Plan)</code> Where the ways cross and beside the lanes: tall grass to hide in. · Вызовы и конструкции <code>round, open, both</code>
- [L940](../../../native/hots-map-project/examples/winter.rs#L940) <code>fn Work::rules(&amp;mut self)</code> What there is to fight for: the tree of the square, and who sleeps in the lake. · Вызовы и конструкции <code>things, filter, name, real, let, named</code>
- [L996](../../../native/hots-map-project/examples/winter.rs#L996) <code>fn Work::film(&amp;mut self)</code> A flight over the valley before it is played. · Вызовы и конструкции <code>shot</code>
- [L1013](../../../native/hots-map-project/examples/winter.rs#L1013) <code>fn twelve_fronts_meet_the_rock_and_have_open_rear_flanks()</code> Вызовы и конструкции <code>over, extend, down, signum, rampart, open</code>
- [L1040](../../../native/hots-map-project/examples/winter.rs#L1040) <code>fn marked_routes_are_open_on_both_sides()</code> Вызовы и конструкции <code>windows, open, rampart, over, abs</code>

## [native/hots-map-project/src/area.rs](../../../native/hots-map-project/src/area.rs)

A piece of the map told by its outline and its numbers: a forest, mountains, a swamp, a village. What stands in it, how its ground lies and what it

Типы и модули <code>Form, Zone, Walls, Rise, Tint, Wet, Growth, Order, Maze, Plan, Rail, Houses, Herd, Area, Remade, Net, Grown, Laid</code>

- [L81](../../../native/hots-map-project/src/area.rs#L81) <code>fn Rise::default() -&gt; Self</code> Вызовы и конструкции <code>Fixed</code>
- [L98](../../../native/hots-map-project/src/area.rs#L98) <code>fn Tint::default() -&gt; Self</code>
- [L114](../../../native/hots-map-project/src/area.rs#L114) <code>fn Wet::default() -&gt; Self</code>
- [L140](../../../native/hots-map-project/src/area.rs#L140) <code>fn Growth::default() -&gt; Self</code> Вызовы и конструкции <code>Fixed</code>
- [L173](../../../native/hots-map-project/src/area.rs#L173) <code>fn Maze::default() -&gt; Self</code> Вызовы и конструкции <code>Fixed</code>
- [L217](../../../native/hots-map-project/src/area.rs#L217) <code>fn Houses::default() -&gt; Self</code>
- [L274](../../../native/hots-map-project/src/area.rs#L274) <code>pub fn Area::outline(&amp;self) -&gt; Vec&lt;[f64; 2]&gt;</code> The outline, half a cell from one place to the next, its first place again at the end. · Вызовы и конструкции <code>real, dedup, first, last, pop, far</code>
- [L295](../../../native/hots-map-project/src/area.rs#L295) <code>pub fn Area::moved(&amp;self, by: At) -&gt; Self</code> Вызовы и конструкции <code>plus</code>
- [L299](../../../native/hots-map-project/src/area.rs#L299) <code>pub fn Area::turned(&amp;self, by: Angle, size: f64, about: At) -&gt; Self</code> Turned and made larger about a place. · Вызовы и конструкции <code>around, minus, real, plus</code>
- [L307](../../../native/hots-map-project/src/area.rs#L307) <code>pub fn Area::depth(&amp;self, at: At) -&gt; f64</code> How deep inside a place is, in cells; below nothing: outside. · Вызовы и конструкции <code>depth_in, outline, real</code>
- [L311](../../../native/hots-map-project/src/area.rs#L311) <code>pub fn Area::round(&amp;self, middle: At, radius: f64) -&gt; Self</code> A round one, so many cells from its middle to its edge. · Вызовы и конструкции <code>let, sin_cos, plus</code>
- [L318](../../../native/hots-map-project/src/area.rs#L318) <code>pub fn Area::middle(&amp;self) -&gt; At</code> Вызовы и конструкции <code>max, fold, real</code>
- [L324](../../../native/hots-map-project/src/area.rs#L324) <code>pub(crate) fn Area::clears(&amp;self) -&gt; bool</code> What others have there goes: a house stands in no wood, a lake has no bushes in it. · Вызовы и конструкции <code>is_some, is_some_and, real</code>
- [L331](../../../native/hots-map-project/src/area.rs#L331) <code>pub(crate) fn hash(x: i64, y: i64, salt: u64) -&gt; u64</code> ---- chance that belongs to a place · Вызовы и конструкции <code>wrapping_mul</code>
- [L337](../../../native/hots-map-project/src/area.rs#L337) <code>pub(crate) fn part(h: u64) -&gt; f64</code>
- [L341](../../../native/hots-map-project/src/area.rs#L341) <code>pub(crate) fn noise([x, y]: [f64; 2], salt: u64) -&gt; f64</code> 0 to 1, one cell of the noise from hill to hill. · Вызовы и конструкции <code>let, floor, smooth, part, hash</code>
- [L348](../../../native/hots-map-project/src/area.rs#L348) <code>pub(crate) fn cloud([x, y]: [f64; 2], salt: u64) -&gt; f64</code> Four noises one in the other. · Вызовы и конструкции <code>let, noise, wrapping_add</code>
- [L359](../../../native/hots-map-project/src/area.rs#L359) <code>fn ridges([x, y]: [f64; 2], salt: u64) -&gt; f64</code> Sharp ridges, 0 to 1. · Вызовы и конструкции <code>let, noise, wrapping_add, abs</code>
- [L382](../../../native/hots-map-project/src/area.rs#L382) <code>pub fn Net::new(low: [i32; 2], wide: i32, high: i32) -&gt; Self</code>
- [L385](../../../native/hots-map-project/src/area.rs#L385) <code>pub fn Net::of(&amp;self, how: impl Fn([f64; 2], usize) -&gt; f64) -&gt; Self</code> Вызовы и конструкции <code>how, place</code>
- [L389](../../../native/hots-map-project/src/area.rs#L389) <code>pub fn Net::place(&amp;self, k: usize) -&gt; [f64; 2]</code>
- [L393](../../../native/hots-map-project/src/area.rs#L393) <code>pub fn Net::at(&amp;self, [x, y]: [f64; 2]) -&gt; f64</code> Between the corners; outside: as at the side. · Вызовы и конструкции <code>let, clamp, min, max</code>
- [L400](../../../native/hots-map-project/src/area.rs#L400) <code>pub fn Net::has(&amp;self, [x, y]: [f64; 2]) -&gt; bool</code>
- [L405](../../../native/hots-map-project/src/area.rs#L405) <code>pub(crate) fn depth_in(way: &amp;[[f64; 2]], [x, y]: [f64; 2]) -&gt; f64</code> So deep inside a place is; below nothing: outside. · Вызовы и конструкции <code>is_empty, let, windows, max, clamp, min</code>
- [L450](../../../native/hots-map-project/src/area.rs#L450) <code>pub(crate) fn above(share: f64, values: impl Iterator&lt;Item = f64&gt;) -&gt; f64</code> The strength of a noise above which lies that share of the area. · Вызовы и конструкции <code>is_empty, min, select_nth_unstable_by</code>
- [L464](../../../native/hots-map-project/src/area.rs#L464) <code>pub fn Laid::new(area: &amp;Area, middle: At) -&gt; Option&lt;Self&gt;</code> None: it is no area yet, or one too wide. · Вызовы и конструкции <code>outline, is_empty, fold, floor, ceil, let</code>
- [L592](../../../native/hots-map-project/src/area.rs#L592) <code>fn Laid::own(&amp;self, place: [f64; 2]) -&gt; Option&lt;([f64; 2], f64)&gt;</code> The place on the area&#x27;s own side, and how deep it lies there. · Вызовы и конструкции <code>has, then, place, real</code>
- [L604](../../../native/hots-map-project/src/area.rs#L604) <code>pub fn Laid::depth(&amp;self, place: [f64; 2]) -&gt; f64</code> Вызовы и конструкции <code>own, map_or</code>
- [L608](../../../native/hots-map-project/src/area.rs#L608) <code>pub fn Laid::ground(&amp;self, place: [f64; 2]) -&gt; Option&lt;(f64, f64, f64)&gt;</code> How deep it is inside, how far up it goes, how wet it is. · Вызовы и конструкции <code>let, own, then</code>
- [L612](../../../native/hots-map-project/src/area.rs#L612) <code>fn Laid::stands(&amp;self, [i, j]: [i32; 2]) -&gt; bool</code>
- [L617](../../../native/hots-map-project/src/area.rs#L617) <code>pub fn Laid::ledge(&amp;self, place: [f64; 2]) -&gt; Option&lt;Ledge&gt;</code> What it makes of a corner of the cliffs&#x27; cells. · Вызовы и конструкции <code>let, own, filter, is_empty, stands, round</code>
- [L622](../../../native/hots-map-project/src/area.rs#L622) <code>pub fn Laid::ways_up(&amp;self) -&gt; Vec&lt;[f64; 2]&gt;</code> Where its slopes should be, on its own side: evenly around its middle, the first where its seed has it. · Вызовы и конструкции <code>let, outline, is_empty, Fixed, noise, min</code>
- [L637](../../../native/hots-map-project/src/area.rs#L637) <code>fn Laid::on_a_wall(&amp;self, own: [f64; 2]) -&gt; bool</code> On its own side: a wall stands there. · Вызовы и конструкции <code>floor, stands, is_empty, contains</code>
- [L642](../../../native/hots-map-project/src/area.rs#L642) <code>pub fn Laid::is_shut(&amp;self, cell: [i32; 2]) -&gt; bool</code> Вызовы и конструкции <code>own, floor, contains</code>
- [L648](../../../native/hots-map-project/src/area.rs#L648) <code>pub fn Laid::sides(&amp;self) -&gt; Vec&lt;[i32; 4]&gt;</code> The corners of the cells it may reach, on both sides. · Вызовы и конструкции <code>place, real, min, floor, max, ceil</code>
- [L658](../../../native/hots-map-project/src/area.rs#L658) <code>fn Laid::zone(&amp;self, zone: Zone, own: [f64; 2], deep: f64) -&gt; f64</code> Вызовы и конструкции <code>on_a_wall, hypot, clamp, smooth, wet, abs</code>
- [L678](../../../native/hots-map-project/src/area.rs#L678) <code>pub fn Laid::textures(&amp;self) -&gt; Vec&lt;(String, Box&lt;dyn Fn([f64; 2]) -&gt; f64 + &#x27;_&gt;)&gt;</code> How strong each texture is at the places asked for, one after another over the ground. · Вызовы и конструкции <code>wrapping_mul, real, enumerate, filter, is_empty, let</code>
- [L707](../../../native/hots-map-project/src/area.rs#L707) <code>fn Laid::to_a_street(&amp;self, at: [f64; 2]) -&gt; f64</code> Вызовы и конструкции <code>map_or</code>
- [L713](../../../native/hots-map-project/src/area.rs#L713) <code>fn Laid::build(&amp;mut self, salt: u64)</code> ---- houses · Вызовы и конструкции <code>fold, real, max, max_by, total_cmp, place</code>
- [L876](../../../native/hots-map-project/src/area.rs#L876) <code>fn Laid::fence(&amp;self, rail: &amp;Rail, half: f64, grown: &amp;mut Vec&lt;Grown&gt;)</code> Along the outline, open where a street goes out. · Вызовы и конструкции <code>outline, line, max, round, copied, step_by</code>
- [L897](../../../native/hots-map-project/src/area.rs#L897) <code>fn Laid::frame(&amp;self) -&gt; Option&lt;([f64; 2], f64)&gt;</code> The place furthest from the outline, and which way the area is long. · Вызовы и конструкции <code>max_by, total_cmp, middle, real, has, place</code>
- [L913](../../../native/hots-map-project/src/area.rs#L913) <code>fn Laid::wall(&amp;mut self, salt: u64)</code> A maze, or what is left of a house: every square is reached. · Вызовы и конструкции <code>filter, is_empty, frame, real, max, let</code>
- [L998](../../../native/hots-map-project/src/area.rs#L998) <code>fn Laid::ordered(&amp;self, growth: &amp;Growth) -&gt; Vec&lt;([f64; 2], [i64; 2], f64)&gt;</code> ---- what grows Where things in an order stand: the place, its numbers in the order, and which way they look. · Вызовы и конструкции <code>frame, real, max, Fixed, let, sin_cos</code>
- [L1025](../../../native/hots-map-project/src/area.rs#L1025) <code>fn Laid::grow(&amp;mut self, salt: u64)</code> Вызовы и конструкции <code>real, enumerate, filter, is_empty, sort_by_key, Reverse</code>
- [L1109](../../../native/hots-map-project/src/area.rs#L1109) <code>fn Laid::feed(&amp;mut self, salt: u64)</code> Вызовы и конструкции <code>Chance, filter, shut_there, next, place, unit</code>
- [L1121](../../../native/hots-map-project/src/area.rs#L1121) <code>fn Laid::shut_there(&amp;self, k: usize) -&gt; bool</code>
- [L1126](../../../native/hots-map-project/src/area.rs#L1126) <code>fn decor(seed: &amp;Seed, at: [f64; 2], facing: f64, size: f64) -&gt; Thing</code> Вызовы и конструкции <code>decor, Fixed</code>
- [L1130](../../../native/hots-map-project/src/area.rs#L1130) <code>fn from_a_way(way: &amp;[[f64; 2]], [x, y]: [f64; 2]) -&gt; (f64, f64)</code> How far a place is from a way, and how far along the nearest one lies. · Вызовы и конструкции <code>let, windows, hypot, max, clamp</code>
- [L1146](../../../native/hots-map-project/src/area.rs#L1146) <code>fn wear(net: &amp;mut Net, deep: &amp;Net, much: f64, salt: u64)</code> Drops of rain, one after another: each goes down, takes ground with it where it is fast and leaves it where it is slow. · Вызовы и конструкции <code>filter, is_empty, Chance, next, min, place</code>
- [L1187](../../../native/hots-map-project/src/area.rs#L1187) <code>fn walls(deep: &amp;Net, own: impl Fn([f64; 2]) -&gt; [f64; 2], size: f64, slope: f64, salt: u64) -&gt; Vec&lt;bool&gt;</code> The cells that are walls: chance, evened out as cells live and die, then ways cut to whatever was closed in, and out of the area. · Вызовы и конструкции <code>max, let, ceil, contains, place, own</code>

## [native/hots-map-project/src/camp.rs](../../../native/hots-map-project/src/camp.rs)

A camp of mercenaries. Who guards it, the times and the places are those of the game&#x27;s own battlegrounds: docs/handover/map-editor.md.

Типы и модули <code>CampKind, Known, Guard, Camp</code>

- [L71](../../../native/hots-map-project/src/camp.rs#L71) <code>fn CampKind::known(self) -&gt; Known</code> Guards, times and rewards are those of the game&#x27;s scripts, the places those of its battlegrounds: docs/handover/map-editor.md.
- [L148](../../../native/hots-map-project/src/camp.rs#L148) <code>pub fn CampKind::name(self) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>known</code>
- [L151](../../../native/hots-map-project/src/camp.rs#L151) <code>pub fn CampKind::label(self) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>known</code>
- [L154](../../../native/hots-map-project/src/camp.rs#L154) <code>pub fn CampKind::numbers(self) -&gt; [u8; 2]</code> Вызовы и конструкции <code>known</code>
- [L158](../../../native/hots-map-project/src/camp.rs#L158) <code>pub fn CampKind::guards(self) -&gt; &amp;&#x27;static [&amp;&#x27;static str]</code> The units at the posts, one by one. · Вызовы и конструкции <code>known</code>
- [L162](../../../native/hots-map-project/src/camp.rs#L162) <code>pub fn CampKind::mercs(self) -&gt; &amp;&#x27;static [&amp;&#x27;static str]</code> Those that go along the lane with the side that has taken it. · Вызовы и конструкции <code>known</code>
- [L166](../../../native/hots-map-project/src/camp.rs#L166) <code>pub fn CampKind::needs_own_ground(self) -&gt; bool</code> Its units are on a ground of the map&#x27;s own alone. · Вызовы и конструкции <code>guards, any, needs_own_ground</code>
- [L169](../../../native/hots-map-project/src/camp.rs#L169) <code>pub fn CampKind::pack(self) -&gt; Option&lt;&amp;&#x27;static str&gt;</code> Вызовы и конструкции <code>known</code>
- [L173](../../../native/hots-map-project/src/camp.rs#L173) <code>fn CampKind::is_plain(self) -&gt; bool</code> The script knows it without being told anything more: all it had before 28.12.2026.
- [L204](../../../native/hots-map-project/src/camp.rs#L204) <code>pub fn Camp::new(kind: CampKind) -&gt; Self</code> Вызовы и конструкции <code>known</code>
- [L208](../../../native/hots-map-project/src/camp.rs#L208) <code>pub fn Camp::guards(&amp;self) -&gt; Vec&lt;Guard&gt;</code> Вызовы и конструкции <code>known, zip, unwrap_or_else</code>
- [L215](../../../native/hots-map-project/src/camp.rs#L215) <code>pub fn Camp::mercs(&amp;self) -&gt; Vec&lt;String&gt;</code> Вызовы и конструкции <code>unwrap_or_else, mercs</code>
- [L219](../../../native/hots-map-project/src/camp.rs#L219) <code>pub fn Camp::is_told(&amp;self) -&gt; bool</code> The script has to be told who stands there. · Вызовы и конструкции <code>is_some, is_plain</code>
- [L223](../../../native/hots-map-project/src/camp.rs#L223) <code>pub fn Camp::posts(&amp;self, at: At, facing: Angle) -&gt; Vec&lt;Guard&gt;</code> Who stands where on the map, and which way. · Вызовы и конструкции <code>guards, into_iter, placed, turned</code>
- [L227](../../../native/hots-map-project/src/camp.rs#L227) <code>pub fn Camp::set_posts(&amp;mut self, posts: Vec&lt;Guard&gt;, at: At, facing: Angle)</code> The guards as &#96;posts&#96; has them, told where they are to stand on the map. · Вызовы и конструкции <code>degrees, into_iter, take, around, minus, turned</code>
- [L232](../../../native/hots-map-project/src/camp.rs#L232) <code>pub fn Camp::flag(&amp;self, at: At, facing: Angle) -&gt; At</code> Without it inside the leash the game leaves the camp out. · Вызовы и конструкции <code>known, placed</code>
- [L236](../../../native/hots-map-project/src/camp.rs#L236) <code>pub fn Camp::chest(&amp;self, at: At, facing: Angle) -&gt; Option&lt;At&gt;</code> Вызовы и конструкции <code>known, placed</code>
- [L239](../../../native/hots-map-project/src/camp.rs#L239) <code>pub(crate) fn Camp::mirror(&amp;mut self)</code> Вызовы и конструкции <code>iter_mut, flatten, Fixed, degrees</code>
- [L246](../../../native/hots-map-project/src/camp.rs#L246) <code>fn placed(post: At, at: At, facing: Angle) -&gt; At</code> Вызовы и конструкции <code>plus, around, degrees</code>

## [native/hots-map-project/src/check.rs](../../../native/hots-map-project/src/check.rs)

What is wrong with a map before it is played: said in the user&#x27;s words, with the place and the things it is about. What only the ground knows

Типы и модули <code>Weight, Finding, Known</code>

- [L60](../../../native/hots-map-project/src/check.rs#L60) <code>fn said(weight: Weight, what: impl Into&lt;String&gt;, how: &amp;&#x27;static str) -&gt; Finding</code>
- [L64](../../../native/hots-map-project/src/check.rs#L64) <code>fn Finding::at(mut self, at: At) -&gt; Self</code>
- [L68](../../../native/hots-map-project/src/check.rs#L68) <code>fn Finding::of(mut self, id: Id, thing: &amp;Thing) -&gt; Self</code> Вызовы и конструкции <code>get_or_insert</code>
- [L75](../../../native/hots-map-project/src/check.rs#L75) <code>fn is_a_goal(thing: &amp;Thing) -&gt; bool</code> What a point, an altar, a camp is for the heroes: they have to come to it. · Вызовы и конструкции <code>Camp, Machine, name</code>
- [L81](../../../native/hots-map-project/src/check.rs#L81) <code>pub fn Project::check(&amp;self, known: &amp;Known) -&gt; Vec&lt;Finding&gt;</code> The gravest first. · Вызовы и конструкции <code>check_the_sides, check_the_things, check_the_numbers, check_the_goals, check_the_rules, sort_by_key</code>
- [L91](../../../native/hots-map-project/src/check.rs#L91) <code>fn Project::check_the_sides(&amp;self, known: &amp;Known, all: &amp;mut Vec&lt;Finding&gt;)</code> Вызовы и конструкции <code>into_iter, zip, said, lanes, is_empty, skip</code>
- [L127](../../../native/hots-map-project/src/check.rs#L127) <code>fn Project::check_the_things(&amp;self, known: &amp;Known, all: &amp;mut Vec&lt;Finding&gt;)</code> Вызовы и конструкции <code>let, things, filter, is_decor, real, insert</code>
- [L177](../../../native/hots-map-project/src/check.rs#L177) <code>fn Project::check_the_numbers(&amp;self, all: &amp;mut Vec&lt;Finding&gt;)</code> Вызовы и конструкции <code>things, filter, count, is_some_and, let, of_role</code>
- [L210](../../../native/hots-map-project/src/check.rs#L210) <code>fn Project::check_the_goals(&amp;self, known: &amp;Known, all: &amp;mut Vec&lt;Finding&gt;)</code> Вызовы и конструкции <code>things, filter, is_a_goal, is_none, is_some_and, abs</code>
- [L242](../../../native/hots-map-project/src/check.rs#L242) <code>fn Project::has_a_like(&amp;self, id: Id, thing: &amp;Thing) -&gt; bool</code> The same kind stands where the other side would have it: put there by hand, not as a pair. · Вызовы и конструкции <code>into_iter, filter, any, place, things, name</code>
- [L249](../../../native/hots-map-project/src/check.rs#L249) <code>fn Project::check_the_rules(&amp;self, known: &amp;Known, all: &amp;mut Vec&lt;Finding&gt;)</code> Вызовы и конструкции <code>deeds, filter_map, enumerate, is_empty, things, any</code>
- [L289](../../../native/hots-map-project/src/check.rs#L289) <code>fn Project::deeds(&amp;self) -&gt; impl Iterator&lt;Item = (&amp;Rule, &amp;Deed)&gt;</code> Вызовы и конструкции <code>flat_map</code>
- [L294](../../../native/hots-map-project/src/check.rs#L294) <code>fn shut_places(rule: &amp;Rule, known: &amp;Known) -&gt; Vec&lt;At&gt;</code> Where a rule waits for a hero or sends somebody. · Вызовы и конструкции <code>let, sin_cos, plus, real, any, then_some</code>
- [L307](../../../native/hots-map-project/src/check.rs#L307) <code>fn off(a: At, b: At) -&gt; f64</code> Вызовы и конструкции <code>minus, real, hypot</code>
- [L312](../../../native/hots-map-project/src/check.rs#L312) <code>fn two_ways(line: &amp;Line, middle: At) -&gt; bool</code> The road is there on the other side as well, and not the same one. · Вызовы и конструкции <code>place, off</code>
- [L318](../../../native/hots-map-project/src/check.rs#L318) <code>fn names&lt;&#x27;a&gt;(known: &amp;Known, those: impl Iterator&lt;Item = &amp;&#x27;a Thing&gt;) -&gt; String</code> Each once with how many there are, the first few of them. · Вызовы и конструкции <code>for_each, entry, or_default, saturating_sub, into_iter, take</code>
- [L325](../../../native/hots-map-project/src/check.rs#L325) <code>fn many(count: usize, one: &amp;str, few: &amp;str, lot: &amp;str) -&gt; String</code>

## [native/hots-map-project/src/cliffs.rs](../../../native/hots-map-project/src/cliffs.rs)

Sheer cliffs, as the game has them: a cell of two by two whose four corners do not stand on one of the four heights is filled with a wall of the

Типы и модули <code>Ledge, Cell, Cliffs, tests</code>

- [L22](../../../native/hots-map-project/src/cliffs.rs#L22) <code>pub fn Ledge::new(level: u8, is_made: bool) -&gt; Self</code> Вызовы и конструкции <code>Self, min</code>
- [L26](../../../native/hots-map-project/src/cliffs.rs#L26) <code>pub fn Ledge::level(self) -&gt; Option&lt;u8&gt;</code> None: as the ground below has it. · Вызовы и конструкции <code>checked_sub</code>
- [L30](../../../native/hots-map-project/src/cliffs.rs#L30) <code>pub fn Ledge::is_made(self) -&gt; bool</code> Built by hands, not of plain rock.
- [L33](../../../native/hots-map-project/src/cliffs.rs#L33) <code>pub(crate) fn Ledge::sign(self) -&gt; char</code>
- [L36](../../../native/hots-map-project/src/cliffs.rs#L36) <code>pub(crate) fn Ledge::of(sign: char) -&gt; Option&lt;Self&gt;</code> Вызовы и конструкции <code>find, Self</code>
- [L42](../../../native/hots-map-project/src/cliffs.rs#L42) <code>pub fn sets_of(textures: &amp;str) -&gt; [&amp;&#x27;static str; 2]</code> The sets of a set of textures: of rock and made by hands (&#96;CTerrain.CliffSets&#96;).
- [L56](../../../native/hots-map-project/src/cliffs.rs#L56) <code>pub fn is_bottomless(textures: &amp;str) -&gt; bool</code> Whether a pit has no floor there: the walls of these sets end in the air, and the game&#x27;s maps do not draw the ground below them (&#96;t3CellFlags&#96;, the lowest bit; &#96;hots-formats/examples/survey_cliff_pits.rs&#96;: Sky Temple, Braxis, Battlefield of Eternity). The docks and Dragon Shire have a floor. · Вызовы и конструкции <code>any, sets_of, starts_with</code>
- [L69](../../../native/hots-map-project/src/cliffs.rs#L69) <code>pub fn Cell::is_even(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>all</code>
- [L73](../../../native/hots-map-project/src/cliffs.rs#L73) <code>pub fn Cell::is_pit(&amp;self) -&gt; bool</code> The floor of a pit.
- [L76](../../../native/hots-map-project/src/cliffs.rs#L76) <code>fn Cell::is_crossed(&amp;self) -&gt; bool</code>
- [L81](../../../native/hots-map-project/src/cliffs.rs#L81) <code>pub fn Cell::nine(&amp;self) -&gt; [u8; 9]</code> The heights of its nine places, row by row from below: between two corners the higher one counts, in the middle the most of them. · Вызовы и конструкции <code>sort_unstable, is_crossed, max</code>
- [L89](../../../native/hots-map-project/src/cliffs.rs#L89) <code>pub fn Cell::quarters(&amp;self) -&gt; [u8; 4]</code> What the simulation has for its four cells of the ground, row by row from below. · Вызовы и конструкции <code>nine, is_crossed, max, sort_unstable</code>
- [L114](../../../native/hots-map-project/src/cliffs.rs#L114) <code>pub fn Cliffs::of(relief: &amp;Relief, below: &amp;dyn Fn(i32, i32) -&gt; Option&lt;u8&gt;) -&gt; Self</code> &#96;below&#96;: which of the heights a corner has on the ground below, None beyond the map. · Вызовы и конструкции <code>ledge, below, level, unwrap_or, ramps, under</code>
- [L165](../../../native/hots-map-project/src/cliffs.rs#L165) <code>pub fn Cliffs::is_empty(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_empty</code>
- [L168](../../../native/hots-map-project/src/cliffs.rs#L168) <code>pub fn Cliffs::ramps(&amp;self) -&gt; &amp;[Ramp]</code>
- [L172](../../../native/hots-map-project/src/cliffs.rs#L172) <code>pub fn Cliffs::under(&amp;self) -&gt; impl Iterator&lt;Item = [i32; 2]&gt; + &#x27;_</code> The cells the slopes lie on, by their lower left corners halved. · Вызовы и конструкции <code>copied</code>
- [L176](../../../native/hots-map-project/src/cliffs.rs#L176) <code>pub fn Cliffs::is_on_a_ramp(&amp;self, place: [f64; 2], radius: f64) -&gt; bool</code> Whether a place lies on a slope, or so near to one. · Вызовы и конструкции <code>any, is_at</code>
- [L179](../../../native/hots-map-project/src/cliffs.rs#L179) <code>pub fn Cliffs::cells(&amp;self) -&gt; impl Iterator&lt;Item = ([i32; 2], &amp;Cell)&gt;</code>
- [L183](../../../native/hots-map-project/src/cliffs.rs#L183) <code>pub fn Cliffs::lift(&amp;self, x: i32, y: i32) -&gt; i32</code> How much higher a corner of the ground is than without them. · Вызовы и конструкции <code>copied, unwrap_or</code>
- [L187](../../../native/hots-map-project/src/cliffs.rs#L187) <code>pub fn Cliffs::is_wall(&amp;self, x: i32, y: i32) -&gt; bool</code> Whether a cell of the ground belongs to a wall. · Вызовы и конструкции <code>div_euclid, is_some_and, is_even</code>
- [L191](../../../native/hots-map-project/src/cliffs.rs#L191) <code>pub fn Cliffs::is_pit(&amp;self, x: i32, y: i32) -&gt; bool</code> Whether a cell of the ground is the floor of a pit that was made here. · Вызовы и конструкции <code>div_euclid, is_some_and</code>
- [L195](../../../native/hots-map-project/src/cliffs.rs#L195) <code>pub fn Cliffs::differs(&amp;self, other: &amp;Self) -&gt; Vec&lt;[i32; 4]&gt;</code> The cells of the ground whose corners are not the same as in the other: left, bottom, right, top. · Вызовы и конструкции <code>keys, chain, copied, into_iter, flat_map, filter</code>
- [L204](../../../native/hots-map-project/src/cliffs.rs#L204) <code>pub(crate) fn even_out(is_up: &amp;mut Vec&lt;bool&gt;, wide: usize)</code> Of the corners an area wants up (or down): no single one, and none that only touch over a cell; the walls stay whole. · Вызовы и конструкции <code>max, let, filter, count, saturating_sub</code>
- [L237](../../../native/hots-map-project/src/cliffs.rs#L237) <code>fn a_cell_is_as_the_games_maps_have_it()</code> Вызовы и конструкции <code>cell, nine, quarters</code>
- [L253](../../../native/hots-map-project/src/cliffs.rs#L253) <code>fn a_table_mountain_has_a_wall_all_around()</code> Вызовы и конструкции <code>for_each, set_ledge, contains, then_some, cells, filter</code>
- [L270](../../../native/hots-map-project/src/cliffs.rs#L270) <code>fn walls_are_whole()</code> Вызовы и конструкции <code>concat, chars, even_out</code>

## [native/hots-map-project/src/duty.rs](../../../native/hots-map-project/src/duty.rs)

What a unit that was put on the map does when the map is played: when it comes, how many of it, and where they go.

Типы и модули <code>Habit, Duty</code>

- [L48](../../../native/hots-map-project/src/duty.rs#L48) <code>pub fn Habit::has_a_way(self) -&gt; bool</code>
- [L74](../../../native/hots-map-project/src/duty.rs#L74) <code>fn Duty::default() -&gt; Self</code> Вызовы и конструкции <code>Fixed</code>
- [L80](../../../native/hots-map-project/src/duty.rs#L80) <code>pub fn Duty::is_none(&amp;self) -&gt; bool</code> It is as if there was none.
- [L84](../../../native/hots-map-project/src/duty.rs#L84) <code>pub fn Duty::places(&amp;self, at: At) -&gt; Vec&lt;At&gt;</code> The places on the map, its own one first. · Вызовы и конструкции <code>has_a_way, min, once, chain, plus</code>
- [L89](../../../native/hots-map-project/src/duty.rs#L89) <code>pub fn Duty::next(&amp;self, now: usize, back: bool) -&gt; Option&lt;(usize, bool)&gt;</code> The place after this one, by their numbers in &#96;places&#96;; none: it has come to the end. · Вызовы и конструкции <code>places, then_some</code>
- [L102](../../../native/hots-map-project/src/duty.rs#L102) <code>pub fn Duty::stands(&amp;self, k: usize) -&gt; At</code> Where the &#96;k&#96;th of them stands: the first in the middle, the others in rings about it. · Вызовы и конструкции <code>let, cos, sin</code>

## [native/hots-map-project/src/file.rs](../../../native/hots-map-project/src/file.rs)

A project is a folder of files one can read. It holds names of the game&#x27;s things and nothing of the game itself, no names of people, no paths.

Типы и модули <code>Trouble, Map, Placed, Ground, Painted, Coated, Lined, Spread, Keep, Pack</code>

- [L55](../../../native/hots-map-project/src/file.rs#L55) <code>fn Trouble::fmt(&amp;self, f: &amp;mut std::fmt::Formatter) -&gt; std::fmt::Result</code> Вызовы и конструкции <code>Newer, Disk</code>
- [L105](../../../native/hots-map-project/src/file.rs#L105) <code>fn is_usual(music: &amp;Music) -&gt; bool</code> Вызовы и конструкции <code>all</code>
- [L151](../../../native/hots-map-project/src/file.rs#L151) <code>pub(crate) fn write&lt;T: Serialize&gt;(folder: &amp;Path, name: &amp;str, what: &amp;T) -&gt; Result&lt;(), Trouble&gt;</code> The old file is there until the new one is whole. · Вызовы и конструкции <code>Disk, to_string, join, to_string_pretty, map_err, create</code>
- [L160](../../../native/hots-map-project/src/file.rs#L160) <code>pub(crate) fn read&lt;T: DeserializeOwned&gt;(folder: &amp;Path, name: &amp;str) -&gt; Result&lt;T, Trouble&gt;</code> Вызовы и конструкции <code>read_to_string, join, map_err, Disk, to_string, from_str</code>
- [L167](../../../native/hots-map-project/src/file.rs#L167) <code>fn has(&amp;self, name: &amp;str) -&gt; bool;</code>
- [L168](../../../native/hots-map-project/src/file.rs#L168) <code>fn write&lt;T: Serialize&gt;(&amp;self, name: &amp;str, what: &amp;T) -&gt; Result&lt;(), Trouble&gt;;</code>
- [L169](../../../native/hots-map-project/src/file.rs#L169) <code>fn read&lt;T: DeserializeOwned&gt;(&amp;self, name: &amp;str) -&gt; Result&lt;T, Trouble&gt;;</code>
- [L172](../../../native/hots-map-project/src/file.rs#L172) <code>fn Path::has(&amp;self, name: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>join, is_file</code>
- [L175](../../../native/hots-map-project/src/file.rs#L175) <code>fn Path::write&lt;T: Serialize&gt;(&amp;self, name: &amp;str, what: &amp;T) -&gt; Result&lt;(), Trouble&gt;</code> Вызовы и конструкции <code>write</code>
- [L178](../../../native/hots-map-project/src/file.rs#L178) <code>fn Path::read&lt;T: DeserializeOwned&gt;(&amp;self, name: &amp;str) -&gt; Result&lt;T, Trouble&gt;</code> Вызовы и конструкции <code>read</code>
- [L186](../../../native/hots-map-project/src/file.rs#L186) <code>fn Pack::has(&amp;self, name: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>borrow, contains_key</code>
- [L189](../../../native/hots-map-project/src/file.rs#L189) <code>fn Pack::write&lt;T: Serialize&gt;(&amp;self, name: &amp;str, what: &amp;T) -&gt; Result&lt;(), Trouble&gt;</code> Вызовы и конструкции <code>to_vec, map_err, Disk, to_string, borrow_mut, insert</code>
- [L196](../../../native/hots-map-project/src/file.rs#L196) <code>fn Pack::read&lt;T: DeserializeOwned&gt;(&amp;self, name: &amp;str) -&gt; Result&lt;T, Trouble&gt;</code> Вызовы и конструкции <code>borrow, ok_or, from_slice, map_err, to_string</code>
- [L206](../../../native/hots-map-project/src/file.rs#L206) <code>fn Pack::close(self) -&gt; Result&lt;Vec&lt;u8&gt;, Trouble&gt;</code> Вызовы и конструкции <code>Disk, to_string, to_vec, into_inner, as_bytes, write_all</code>
- [L216](../../../native/hots-map-project/src/file.rs#L216) <code>fn Pack::open(bytes: &amp;[u8]) -&gt; Result&lt;Self, Trouble&gt;</code> Вызовы и конструкции <code>strip_prefix, ok_or_else, broken, take, read_to_end, map_err</code>
- [L240](../../../native/hots-map-project/src/file.rs#L240) <code>pub fn Project::save(&amp;self, folder: &amp;Path) -&gt; Result&lt;(), Trouble&gt;</code> Вызовы и конструкции <code>create_dir_all, map_err, Disk, to_string, write_into</code>
- [L244](../../../native/hots-map-project/src/file.rs#L244) <code>pub fn Project::open(folder: &amp;Path) -&gt; Result&lt;Self, Trouble&gt;</code> Вызовы и конструкции <code>read_from</code>
- [L248](../../../native/hots-map-project/src/file.rs#L248) <code>pub fn Project::packed(&amp;self) -&gt; Result&lt;Vec&lt;u8&gt;, Trouble&gt;</code> All of the map in one piece, for others: without its history. It holds what its files hold, nothing of the game itself. · Вызовы и конструкции <code>write_into, close</code>
- [L254](../../../native/hots-map-project/src/file.rs#L254) <code>pub fn Project::unpacked(bytes: &amp;[u8]) -&gt; Result&lt;Self, Trouble&gt;</code> From somebody else: nothing in it is believed. · Вызовы и конструкции <code>read_from, open</code>
- [L257](../../../native/hots-map-project/src/file.rs#L257) <code>fn Project::write_into(&amp;self, folder: &amp;(impl Keep + ?Sized)) -&gt; Result&lt;(), Trouble&gt;</code> Вызовы и конструкции <code>things, write, all, into_iter, filter_map, is_empty</code>
- [L305](../../../native/hots-map-project/src/file.rs#L305) <code>fn Project::read_from(folder: &amp;(impl Keep + ?Sized)) -&gt; Result&lt;Self, Trouble&gt;</code> Вызовы и конструкции <code>has, derive, read, Newer, insert, is_some</code>
- [L374](../../../native/hots-map-project/src/file.rs#L374) <code>pub fn Project::all_in(folder: &amp;Path) -&gt; Vec&lt;(std::path::PathBuf, String, String)&gt;</code> The maps in a folder of maps: each one&#x27;s own folder, its name and the name of its ground. · Вызовы и конструкции <code>derive, read_dir, into_iter, flatten, path, filter_map</code>
- [L385](../../../native/hots-map-project/src/file.rs#L385) <code>fn Project::fits(&amp;self, history: &amp;History) -&gt; bool</code> Вызовы и конструкции <code>insert, remove, let, split_at, put, rev</code>

## [native/hots-map-project/src/fresh.rs](../../../native/hots-map-project/src/fresh.rs)

A whole map out of a few wishes and a number: cores, ways between them, camps, forests, mountains, water, villages. It is made of what the user

Типы и модули <code>Wanted, Place</code>

- [L54](../../../native/hots-map-project/src/fresh.rs#L54) <code>fn Wanted::default() -&gt; Self</code>
- [L64](../../../native/hots-map-project/src/fresh.rs#L64) <code>pub fn Wanted::bare(self) -&gt; Self</code> Only the ground, the cores and the starts. · Вызовы и конструкции <code>Fixed</code>
- [L67](../../../native/hots-map-project/src/fresh.rs#L67) <code>pub fn Wanted::with_family(mut self, key: &amp;str) -&gt; Self</code>
- [L72](../../../native/hots-map-project/src/fresh.rs#L72) <code>pub fn Wanted::own(&amp;self) -&gt; Own</code>
- [L80](../../../native/hots-map-project/src/fresh.rs#L80) <code>fn far(a: Place, b: Place) -&gt; f64</code> Вызовы и конструкции <code>hypot</code>
- [L83](../../../native/hots-map-project/src/fresh.rs#L83) <code>fn from_way(way: &amp;[Place], at: Place) -&gt; f64</code> Вызовы и конструкции <code>windows, let, max, clamp, far, fold</code>
- [L93](../../../native/hots-map-project/src/fresh.rs#L93) <code>pub fn landscape(project: &amp;mut Project, wanted: &amp;Wanted, textures: &amp;[String; 8])</code> The open ground of a new map (&#96;fresh&#96;): its hills and its textures. &#96;textures&#96;: the eight of its set. It belongs to the map from the beginning, it is no step of its history. · Вызовы и конструкции <code>real, clamp, dress, is_empty, contains, then_some</code>
- [L113](../../../native/hots-map-project/src/fresh.rs#L113) <code>pub fn fresh(wanted: &amp;Wanted, kinds: &amp;Kinds) -&gt; Project</code> &#96;kinds&#96;: what the engine&#x27;s book says of buildings; an empty one is good enough for a picture. · Вызовы и конструкции <code>own, slug, middle, Chance, wrapping_mul, square</code>

## [native/hots-map-project/src/grain.rs](../../../native/hots-map-project/src/grain.rs)

What a texture lies like: evenly, in spots, as cracks or the joints of stones. The strength at a place comes of the place alone, so a stroke that

Типы и модули <code>GrainForm, Grain, Stain, Stuff, Mix</code>

- [L42](../../../native/hots-map-project/src/grain.rs#L42) <code>pub fn GrainForm::of(key: &amp;str) -&gt; Option&lt;Self&gt;</code> Вызовы и конструкции <code>find</code>
- [L56](../../../native/hots-map-project/src/grain.rs#L56) <code>fn Grain::default() -&gt; Self</code>
- [L60](../../../native/hots-map-project/src/grain.rs#L60) <code>fn bump(value: f64, middle: f64, wide: f64) -&gt; f64</code> Вызовы и конструкции <code>smooth, abs</code>
- [L64](../../../native/hots-map-project/src/grain.rs#L64) <code>pub fn Grain::new(form: GrainForm, size: f64, share: f64) -&gt; Self</code>
- [L68](../../../native/hots-map-project/src/grain.rs#L68) <code>pub fn Grain::strength(&amp;self, [x, y]: [f64; 2], brush: f64, salt: u64) -&gt; f64</code> 0 to 1 at a place given in cells; &#96;brush&#96;: how strong the brush itself is there. · Вызовы и конструкции <code>let, real, max, clamp, smooth, spots</code>
- [L185](../../../native/hots-map-project/src/grain.rs#L185) <code>pub fn Mix::of(key: &amp;str) -&gt; Option&lt;&amp;&#x27;static Self&gt;</code> Вызовы и конструкции <code>find</code>

## [native/hots-map-project/src/history.rs](../../../native/hots-map-project/src/history.rs)

Every edit as what was and what is. One stroke, one drag, one paste is one step, with the mirrored side in it.

Типы и модули <code>Change, Step, History, tests</code>

- [L27](../../../native/hots-map-project/src/history.rs#L27) <code>fn Change::back(&amp;self) -&gt; Self</code>
- [L55](../../../native/hots-map-project/src/history.rs#L55) <code>pub(crate) fn Step::named(name: &amp;str) -&gt; Self</code>
- [L58](../../../native/hots-map-project/src/history.rs#L58) <code>fn Step::back(&amp;self) -&gt; Self</code> Вызовы и конструкции <code>rev</code>
- [L74](../../../native/hots-map-project/src/history.rs#L74) <code>pub fn History::steps(&amp;self) -&gt; &amp;[Step]</code>
- [L77](../../../native/hots-map-project/src/history.rs#L77) <code>pub fn History::done(&amp;self) -&gt; usize</code>
- [L80](../../../native/hots-map-project/src/history.rs#L80) <code>pub(crate) fn History::push(&amp;mut self, step: Step)</code> Вызовы и конструкции <code>truncate, too_many, min, drain</code>
- [L89](../../../native/hots-map-project/src/history.rs#L89) <code>pub(crate) fn History::join(&amp;mut self, from: usize, name: &amp;str)</code> All the steps from this one on are one: a brush that puts things as it goes is taken back at once. · Вызовы и конструкции <code>split_off, any, is_empty, is_none, extend, into_iter</code>
- [L108](../../../native/hots-map-project/src/history.rs#L108) <code>pub(crate) fn History::one_of(&amp;mut self, last: usize, name: &amp;str)</code> The last so many steps are one, whatever each of them did. · Вызовы и конструкции <code>named, split_off, extend</code>
- [L125](../../../native/hots-map-project/src/history.rs#L125) <code>fn History::too_many(&amp;self, most: usize) -&gt; usize</code> So many of the first steps have to go for the rest to have no more squares of paint than that. · Вызовы и конструкции <code>sum, take_while, count</code>
- [L130](../../../native/hots-map-project/src/history.rs#L130) <code>pub(crate) fn History::back(&amp;mut self) -&gt; Option&lt;Step&gt;</code> What the last step has changed, the other way round. · Вызовы и конструкции <code>checked_sub, back</code>
- [L134](../../../native/hots-map-project/src/history.rs#L134) <code>pub(crate) fn History::again(&amp;mut self) -&gt; Option&lt;Step&gt;</code>
- [L140](../../../native/hots-map-project/src/history.rs#L140) <code>pub(crate) fn History::last(&amp;self, kept: usize) -&gt; Self</code> The last ones, for the file. · Вызовы и конструкции <code>saturating_sub, max, too_many, min, to_vec</code>
- [L154](../../../native/hots-map-project/src/history.rs#L154) <code>fn many_wide_strokes_do_not_fill_the_memory_or_the_file()</code> 25 blocks a step: what a stroke over a map of 40 by 40 cells keeps. · Вызовы и конструкции <code>try_from, named, to_string, for_each, step, last</code>

## [native/hots-map-project/src/joints.rs](../../../native/hots-map-project/src/joints.rs)

Connections in the XY plane of a decoration&#x27;s model. The editor&#x27;s facing

Типы и модули <code>End, Ends, Pose, Piece, Standing, Joint, tests</code>

- [L24](../../../native/hots-map-project/src/joints.rs#L24) <code>pub fn Pose::new(at: At, facing: Angle, scale: f64) -&gt; Self</code>
- [L32](../../../native/hots-map-project/src/joints.rs#L32) <code>fn Pose::direction(self, end: End) -&gt; Angle</code> Вызовы и конструкции <code>turned, back</code>
- [L40](../../../native/hots-map-project/src/joints.rs#L40) <code>pub fn Pose::world(self, end: End) -&gt; End</code> Вызовы и конструкции <code>real, plus, around, turned, direction</code>
- [L52](../../../native/hots-map-project/src/joints.rs#L52) <code>fn Pose::join(mut self, end: End, target: End) -&gt; Self</code> Вызовы и конструкции <code>turned, direction, back, plus, minus, world</code>
- [L85](../../../native/hots-map-project/src/joints.rs#L85) <code>fn distance(a: At, b: At) -&gt; f64</code> Вызовы и конструкции <code>minus, real, hypot</code>
- [L92](../../../native/hots-map-project/src/joints.rs#L92) <code>pub fn catch(hand: Piece&lt;&#x27;_&gt;, pose: Pose, standing: &amp;[Standing&lt;&#x27;_&gt;], reach: f64) -&gt; Option&lt;Joint&gt;</code> Nearest free pair, measured before turning the piece in hand. A shared seam is already occupied. Ties prefer the smaller rotation. · Вызовы и конструкции <code>is_empty, is_finite, is_none_or, filter, let, into_iter</code>
- [L175](../../../native/hots-map-project/src/joints.rs#L175) <code>pub fn line(piece: Piece&lt;&#x27;_&gt;, from: At, to: At, scale: f64, mirrored: bool) -&gt; Vec&lt;Pose&gt;</code> Fit whole pieces between two points, with the first seam at &#96;from&#96;. The number is rounded to the nearest whole piece, preserving the scale. · Вызовы и конструкции <code>distance, is_finite, minus, real, atan2, to_degrees</code>
- [L226](../../../native/hots-map-project/src/joints.rs#L226) <code>pub fn Ends::from_vertices(vertices: &amp;[[f32; 3]]) -&gt; Option&lt;Self&gt;</code> Find a pair of exposed cross sections. On a curve their normals need not be opposite. A cut has several vertices on the same support line, while the farthest point of a bolt or a loose stone usually stands alone. · Вызовы и конструкции <code>filter, all, is_finite, min, max, Self</code>
- [L399](../../../native/hots-map-project/src/joints.rs#L399) <code>fn piece(ends: Ends) -&gt; Piece&lt;&#x27;static&gt;</code>
- [L408](../../../native/hots-map-project/src/joints.rs#L408) <code>fn straight_chain()</code> Вызовы и конструкции <code>from_vertices, line, piece, windows, world, distance</code>
- [L429](../../../native/hots-map-project/src/joints.rs#L429) <code>fn closes_a_circle()</code> Вызовы и конструкции <code>Ends, world, join, distance</code>
- [L450](../../../native/hots-map-project/src/joints.rs#L450) <code>fn nearest_free_end_and_step()</code> Вызовы и конструкции <code>Ends, piece, catch, is_none</code>

## [native/hots-map-project/src/kinds.rs](../../../native/hots-map-project/src/kinds.rs)

Kinds that have a direction in the game&#x27;s data. A gate or a wall is not turned: there is a unit of its own for every direction, with its own

Типы и модули <code>Kind, Family, Kinds</code>

- [L27](../../../native/hots-map-project/src/kinds.rs#L27) <code>pub fn Kind::new(name: &amp;str, facing: f64, area: Option&lt;[i32; 4]&gt;, rows: &amp;[String]) -&gt; Self</code> &#96;facing&#96;: the unit&#x27;s field &#96;Facing&#96;. The engine turns a new unit by it from where the maker says, and the maker (tactics.rs) says 270: measured with gates, walls and forts. &#96;area&#96; (left, bottom, right, top; in cells) and &#96;rows&#96; (the upper one first) are the layer &#96;Place&#96; of its footprint. The area is about the cell the unit is i · Вызовы и конструкции <code>let, chars, count, max, unwrap_or, enumerate</code>
- [L60](../../../native/hots-map-project/src/kinds.rs#L60) <code>fn family(name: &amp;str) -&gt; Option&lt;String&gt;</code> The name without its direction: the same for all brothers. None: it names none. · Вызовы и конструкции <code>belt, find, bytes, take_while, count, then</code>
- [L75](../../../native/hots-map-project/src/kinds.rs#L75) <code>fn shape(ground: impl Iterator&lt;Item = [i32; 2]&gt;) -&gt; BTreeSet&lt;[i32; 2]&gt;</code> A ground wherever it lies: the grounds of brothers are not drawn about the same middle. · Вызовы и конструкции <code>min, unwrap_or</code>
- [L80](../../../native/hots-map-project/src/kinds.rs#L80) <code>fn mirrored(by: Symmetry, [x, y]: [i32; 2]) -&gt; [i32; 2]</code>
- [L94](../../../native/hots-map-project/src/kinds.rs#L94) <code>fn Family::new(mut members: Vec&lt;(Angle, String)&gt;, all: &amp;HashMap&lt;String, Kind&gt;) -&gt; Self</code> Вызовы и конструкции <code>sort_by_key, raw, turned, whole, any, across</code>
- [L117](../../../native/hots-map-project/src/kinds.rs#L117) <code>fn Family::nearest(&amp;self, facing: Angle) -&gt; (&amp;(Angle, String), i32)</code> The brother that has this &#96;Facing&#96;, or comes nearest; and by how much it is off. · Вызовы и конструкции <code>min, off, min_by_key, expect</code>
- [L126](../../../native/hots-map-project/src/kinds.rs#L126) <code>pub fn Kinds::new(all: impl IntoIterator&lt;Item = Kind&gt;) -&gt; Self</code> Вызовы и конструкции <code>into_iter, filter_map, belt, entry, or_insert_with, values</code>
- [L145](../../../native/hots-map-project/src/kinds.rs#L145) <code>pub fn Kinds::names_a_direction(name: &amp;str) -&gt; bool</code> Whether a name says a direction: what it is brother to cannot be known from it alone. · Вызовы и конструкции <code>family, is_some</code>
- [L148](../../../native/hots-map-project/src/kinds.rs#L148) <code>pub fn Kinds::get(&amp;self, name: &amp;str) -&gt; Option&lt;&amp;Kind&gt;</code>
- [L151](../../../native/hots-map-project/src/kinds.rs#L151) <code>pub fn Kinds::all(&amp;self) -&gt; impl Iterator&lt;Item = &amp;Kind&gt;</code> Вызовы и конструкции <code>values</code>
- [L155](../../../native/hots-map-project/src/kinds.rs#L155) <code>pub fn Kinds::brothers(&amp;self, name: &amp;str) -&gt; impl Iterator&lt;Item = (Angle, &amp;str)&gt;</code> The directions there are of this kind, by the angle; none: it turns freely. · Вызовы и конструкции <code>into_iter, flat_map, as_str</code>
- [L158](../../../native/hots-map-project/src/kinds.rs#L158) <code>fn Kinds::taken(&amp;self, name: &amp;str, facing: Angle) -&gt; (String, Angle)</code> Вызовы и конструкции <code>let, nearest</code>
- [L168](../../../native/hots-map-project/src/kinds.rs#L168) <code>pub fn Kinds::turned(&amp;self, name: &amp;str, facing: Angle, by: Angle) -&gt; (String, Angle)</code> The kind and the facing it has after a turn. A kind with brothers stands in one of their directions only. · Вызовы и конструкции <code>taken, turned</code>
- [L171](../../../native/hots-map-project/src/kinds.rs#L171) <code>pub fn Kinds::mirrored(&amp;self, name: &amp;str, facing: Angle, by: Symmetry) -&gt; (String, Angle)</code> Вызовы и конструкции <code>map_or, taken, angle, turned, back</code>
- [L176](../../../native/hots-map-project/src/kinds.rs#L176) <code>pub fn Kinds::seat(&amp;self, name: &amp;str, at: At) -&gt; At</code> Where it stands when it is put there. · Вызовы и конструкции <code>Fixed, div_euclid</code>
- [L182](../../../native/hots-map-project/src/kinds.rs#L182) <code>pub fn Kinds::row(&amp;self, name: &amp;str, from: At, to: At) -&gt; Vec&lt;At&gt;</code> Places side by side from one to about the other, none over the cells of another: a wall of what takes a ground. No ground, no row. · Вызовы и конструкции <code>filter, is_empty, sides, max, unwrap_or, min</code>
- [L205](../../../native/hots-map-project/src/kinds.rs#L205) <code>pub fn Kinds::step&lt;&#x27;a&gt;(&amp;self, names: impl Iterator&lt;Item = &amp;&#x27;a str&gt; + Clone, step: Angle) -&gt; Angle</code> The smallest turn by whole &#96;step&#96;s after which each of them can stand; none up to a half turn: a half turn. · Вызовы и конструкции <code>all, brothers, off, turned, raw, max</code>
- [L210](../../../native/hots-map-project/src/kinds.rs#L210) <code>pub fn Kinds::off(&amp;self, name: &amp;str, facing: Angle) -&gt; f64</code> How far the kind&#x27;s own directions are from a turn: 0 for one that turns freely. · Вызовы и конструкции <code>map_or, nearest</code>

## [native/hots-map-project/src/lib.rs](../../../native/hots-map-project/src/lib.rs)

A map as the editor keeps it. The truth is here, the engine only shows it: what a match breaks is whole again from this model.

Типы и модули <code>area, camp, check, role, duty, cliffs, file, fresh, grain, history, joints, kinds, lines, own, paint, pick, place, prefab, project, ramps, relief, rules, scatter, scene, sculpt, template, stand, swatch, story, town, view</code>


## [native/hots-map-project/src/lines.rs](../../../native/hots-map-project/src/lines.rs)

Roads and rivers as lines one can move later. They lie over the ground and over what the user made of it by hand: neither is changed by them, so where a

Типы и модули <code>Course, Line, Track, Cover, Covers, Shaped, Near, Ground, Pool, Cast, Dyed, Caster, Spread, Bend</code>

- [L60](../../../native/hots-map-project/src/lines.rs#L60) <code>fn Line::default() -&gt; Self</code>
- [L65](../../../native/hots-map-project/src/lines.rs#L65) <code>pub fn Line::new(course: Course) -&gt; Self</code>
- [L85](../../../native/hots-map-project/src/lines.rs#L85) <code>fn Line::half(&amp;self) -&gt; f64</code> Вызовы и конструкции <code>real, max</code>
- [L88](../../../native/hots-map-project/src/lines.rs#L88) <code>fn Line::soft(&amp;self) -&gt; f64</code> Вызовы и конструкции <code>real, max</code>
- [L92](../../../native/hots-map-project/src/lines.rs#L92) <code>fn Line::reach(&amp;self) -&gt; f64</code> Further from its middle nothing of it is. · Вызовы и конструкции <code>half, soft, real, max</code>
- [L96](../../../native/hots-map-project/src/lines.rs#L96) <code>pub fn Line::way(&amp;self) -&gt; Vec&lt;[f64; 2]&gt;</code> The way through its points, half a cell from one place to the next. · Вызовы и конструкции <code>real, dedup, first, copied, let, far</code>
- [L115](../../../native/hots-map-project/src/lines.rs#L115) <code>pub fn Line::from(&amp;self, at: At) -&gt; Option&lt;(f64, usize)&gt;</code> How far the middle of the line is from a place, in cells, and the number of the line&#x27;s point the nearest stretch goes to. · Вызовы и конструкции <code>real, way, let, far, enumerate, min_by</code>
- [L131](../../../native/hots-map-project/src/lines.rs#L131) <code>pub(crate) fn far(a: [f64; 2], b: [f64; 2]) -&gt; f64</code> Вызовы и конструкции <code>hypot</code>
- [L135](../../../native/hots-map-project/src/lines.rs#L135) <code>pub(crate) fn bend([a, b, c, d]: [[f64; 2]; 4], t: f64) -&gt; [f64; 2]</code> Catmull and Rom&#x27;s curve from the second place to the third, its knots by the roots of the distances: it makes no loops. · Вызовы и конструкции <code>far, sqrt, max, let, knot, mix</code>
- [L145](../../../native/hots-map-project/src/lines.rs#L145) <code>pub(crate) fn smooth(t: f64) -&gt; f64</code> Вызовы и конструкции <code>clamp</code>
- [L150](../../../native/hots-map-project/src/lines.rs#L150) <code>fn noise([x, y]: [f64; 2]) -&gt; f64</code> From -1 to 1, about two cells from hill to hill; the same place always gets the same. · Вызовы и конструкции <code>let, floor, smooth, wrapping_mul</code>
- [L170](../../../native/hots-map-project/src/lines.rs#L170) <code>fn along([x, y]: [f64; 2], [ax, ay]: [f64; 2], [bx, by]: [f64; 2]) -&gt; (f64, f64)</code> Вызовы и конструкции <code>let, max, clamp, hypot</code>
- [L176](../../../native/hots-map-project/src/lines.rs#L176) <code>fn Track::new(way: Vec&lt;[f64; 2]&gt;, reach: f64) -&gt; Self</code> Вызовы и конструкции <code>windows, enumerate, let, min, max, floor</code>
- [L204](../../../native/hots-map-project/src/lines.rs#L204) <code>fn Track::at(&amp;self, place: [f64; 2]) -&gt; Option&lt;(f64, f64)&gt;</code> How far it is, and where along the way; none: further than the line reaches. · Вызовы и конструкции <code>floor, let, along, min_by, total_cmp</code>
- [L231](../../../native/hots-map-project/src/lines.rs#L231) <code>fn Shaped::new(line: &amp;Line, middle: At) -&gt; Self</code> Вызовы и конструкции <code>way, place, real, into_iter, filter, reach</code>
- [L264](../../../native/hots-map-project/src/lines.rs#L264) <code>fn Shaped::blocks(&amp;self) -&gt; BTreeSet&lt;[i32; 2]&gt;</code> Вызовы и конструкции <code>flat_map, keys, copied</code>
- [L267](../../../native/hots-map-project/src/lines.rs#L267) <code>fn Shaped::near(&amp;self, place: [f64; 2]) -&gt; Option&lt;Near&gt;</code> Вызовы и конструкции <code>let, enumerate, filter_map, min_by, total_cmp, place</code>
- [L273](../../../native/hots-map-project/src/lines.rs#L273) <code>fn Shaped::is_wet(&amp;self, place: [f64; 2]) -&gt; bool</code> Вызовы и конструкции <code>near, is_some_and, half</code>
- [L289](../../../native/hots-map-project/src/lines.rs#L289) <code>pub fn Cast::plain(project: &amp;Project, level: &amp;dyn Fn(i32, i32) -&gt; Option&lt;u8&gt;) -&gt; Self</code> The hand&#x27;s work alone. · Вызовы и конструкции <code>relief, paint, stand_up</code>
- [L295](../../../native/hots-map-project/src/lines.rs#L295) <code>pub fn Cast::height(&amp;self, x: i32, y: i32) -&gt; i32</code> How much higher a corner is than on the ground below, with the cliff it stands on. · Вызовы и конструкции <code>height, lift</code>
- [L299](../../../native/hots-map-project/src/lines.rs#L299) <code>pub fn Cast::differs(&amp;self, other: &amp;Self) -&gt; BTreeSet&lt;[i32; 4]&gt;</code> The cells whose corners or ways are not the same in the other one. · Вызовы и конструкции <code>differs, into_iter, chain, div_euclid</code>
- [L302](../../../native/hots-map-project/src/lines.rs#L302) <code>fn Cast::stand_up(&amp;mut self, hand: &amp;Relief, level: &amp;dyn Fn(i32, i32) -&gt; Option&lt;u8&gt;)</code> Вызовы и конструкции <code>cells, is_even, pass, set_pass, ramps, flat_map</code>
- [L353](../../../native/hots-map-project/src/lines.rs#L353) <code>pub fn Caster::cast(&amp;mut self, project: &amp;Project, ground: &amp;Ground) -&gt; Cast</code> Вызовы и конструкции <code>relief, paint, retain, line, is_some, area</code>
- [L397](../../../native/hots-map-project/src/lines.rs#L397) <code>pub fn Caster::alone(project: &amp;Project, ground: &amp;Ground, id: Id) -&gt; Cast</code> The hand&#x27;s work with this line alone over it, for &#96;Project::bake&#96;. · Вызовы и конструкции <code>retain, cast</code>
- [L404](../../../native/hots-map-project/src/lines.rs#L404) <code>pub fn Caster::is_covered(&amp;self, at: At, radius: f64) -&gt; bool</code> A line or a slope covers something so wide at that place, as it was cast last. · Вызовы и конструкции <code>is_on_a_ramp, real, values, any, near, is_some_and</code>
- [L408](../../../native/hots-map-project/src/lines.rs#L408) <code>pub fn Caster::is_over_a_pit(&amp;self, at: At) -&gt; bool</code> Over the floor of a pit: where that has none (&#96;is_bottomless&#96;) nothing can stand. · Вызовы и конструкции <code>real, floor, is_pit</code>
- [L413](../../../native/hots-map-project/src/lines.rs#L413) <code>pub(crate) fn Caster::areas(&amp;self) -&gt; impl Iterator&lt;Item = (Id, &amp;Laid)&gt;</code> The areas as they were cast last.
- [L416](../../../native/hots-map-project/src/lines.rs#L416) <code>fn Caster::dye(&amp;mut self, paint: &amp;mut Paint, hand: &amp;Paint, all: &amp;[Covers], ground: &amp;Ground)</code> Вызовы и конструкции <code>flat_map, keys, copied, contains_key, then, flatten</code>
- [L464](../../../native/hots-map-project/src/lines.rs#L464) <code>fn shares(point: u32) -&gt; [f32; 9]</code> Вызовы и конструкции <code>parts, from_fn, map_or</code>
- [L470](../../../native/hots-map-project/src/lines.rs#L470) <code>fn corners(shape: &amp;Shaped) -&gt; impl Iterator&lt;Item = [i32; 2]&gt;</code> The corners of the cells a shape may reach. · Вызовы и конструкции <code>blocks, into_iter, flat_map</code>
- [L473](../../../native/hots-map-project/src/lines.rs#L473) <code>fn part(height: f64) -&gt; i32</code> Вызовы и конструкции <code>round, clamp</code>
- [L476](../../../native/hots-map-project/src/lines.rs#L476) <code>fn river(cast: &amp;mut Cast, shape: &amp;Shaped, ground: &amp;Ground)</code> Вызовы и конструкции <code>let, half, soft, max, real, min</code>
- [L494](../../../native/hots-map-project/src/lines.rs#L494) <code>fn road(cast: &amp;mut Cast, shape: &amp;Shaped, rivers: &amp;[Arc&lt;Shaped&gt;], hand: &amp;Relief, ground: &amp;Ground)</code> Вызовы и конструкции <code>let, half, soft, filter, is_wet, real</code>
- [L538](../../../native/hots-map-project/src/lines.rs#L538) <code>fn near_cell(shape: &amp;Shaped, x: i32, y: i32) -&gt; f64</code> Вызовы и конструкции <code>near, map_or</code>
- [L541](../../../native/hots-map-project/src/lines.rs#L541) <code>fn pool(cast: &amp;mut Cast, shape: &amp;Shaped, ground: &amp;Ground)</code> Вызовы и конструкции <code>near, is_some_and, half, soft, pour, blocks</code>
- [L546](../../../native/hots-map-project/src/lines.rs#L546) <code>fn pour(cast: &amp;mut Cast, all: BTreeSet&lt;[i32; 2]&gt;, water: &amp;str, height: Fixed, reaches: &amp;dyn Fn([f64; 2]) -&gt; bool, ground: &amp;Ground)</code> Вызовы и конструкции <code>part, real, flat_map, copied, reaches, is_some_and</code>
- [L568](../../../native/hots-map-project/src/lines.rs#L568) <code>fn Spread::new(area: &amp;Area, middle: At) -&gt; Option&lt;Self&gt;</code> Вызовы и конструкции <code>sides, div_euclid, for_each, insert, textures, into_iter</code>
- [L591](../../../native/hots-map-project/src/lines.rs#L591) <code>fn Spread::corners(&amp;self) -&gt; BTreeSet&lt;[i32; 2]&gt;</code> Вызовы и конструкции <code>sides, into_iter, flat_map</code>
- [L595](../../../native/hots-map-project/src/lines.rs#L595) <code>fn spread_out(cast: &amp;mut Cast, spread: &amp;Spread, ground: &amp;Ground)</code> Вызовы и конструкции <code>let, corners, height, then, filter, depth</code>
- [L629](../../../native/hots-map-project/src/lines.rs#L629) <code>fn ways_up(relief: &amp;mut Relief, spread: &amp;Spread, ground: &amp;Ground)</code> The slopes up an area&#x27;s sheer walls, evenly around it; on its other side the same. · Вызовы и конструкции <code>ways_up, fit, real, round, max, add_ramp</code>
- [L637](../../../native/hots-map-project/src/lines.rs#L637) <code>fn spread_pools(cast: &amp;mut Cast, spread: &amp;Spread, ground: &amp;Ground)</code> Вызовы и конструкции <code>sides, into_iter, flat_map, div_euclid, pour, ground</code>
- [L657](../../../native/hots-map-project/src/lines.rs#L657) <code>pub fn Line::moved(&amp;self, by: At) -&gt; Self</code> All of it elsewhere. · Вызовы и конструкции <code>plus</code>

## [native/hots-map-project/src/own.rs](../../../native/hots-map-project/src/own.rs)

A ground made for one map alone: how large it is, what it is covered with, where the two sides begin. Everything else is the editor&#x27;s work over it.

Типы и модули <code>Own, Pack</code>

- [L42](../../../native/hots-map-project/src/own.rs#L42) <code>pub fn pack_of(name: &amp;str) -&gt; Option&lt;&amp;&#x27;static str&gt;</code> The set a unit is in, when it is in none all maps have. · Вызовы и конструкции <code>any, starts_with</code>
- [L64](../../../native/hots-map-project/src/own.rs#L64) <code>pub fn crate::project::Thing::packs(&amp;self) -&gt; Vec&lt;&amp;&#x27;static str&gt;</code> The sets of data it needs. · Вызовы и конструкции <code>Unit, pack_of, into_iter, Camp, pack, chain</code>
- [L93](../../../native/hots-map-project/src/own.rs#L93) <code>pub fn Own::new(size: [i32; 2], set: &amp;str, floor: u8, around: u8) -&gt; Self</code> Вызовы и конструкции <code>clamp, square</code>
- [L104](../../../native/hots-map-project/src/own.rs#L104) <code>pub fn Own::whole(&amp;self) -&gt; [i32; 2]</code> All of the map, in cells. · Вызовы и конструкции <code>min, div_euclid</code>
- [L108](../../../native/hots-map-project/src/own.rs#L108) <code>pub fn Own::square(&amp;self) -&gt; [i32; 4]</code> Left, bottom, right, top of what one can walk on. · Вызовы и конструкции <code>whole</code>
- [L113](../../../native/hots-map-project/src/own.rs#L113) <code>pub fn Own::middle(&amp;self) -&gt; At</code> Вызовы и конструкции <code>square</code>
- [L118](../../../native/hots-map-project/src/own.rs#L118) <code>pub fn Own::add_pack(&amp;mut self, key: &amp;str)</code> Nothing comes of a name the game has no set of. · Вызовы и конструкции <code>any, sort_unstable</code>
- [L125](../../../native/hots-map-project/src/own.rs#L125) <code>pub fn Own::slug(&amp;self) -&gt; String</code> The name its ground goes by: the same words are the same ground, wherever the map is opened. · Вызовы и конструкции <code>is_empty, join</code>
- [L130](../../../native/hots-map-project/src/own.rs#L130) <code>pub fn Own::of_slug(slug: &amp;str) -&gt; Option&lt;Self&gt;</code> The ground of such a name, with the sides where they are at first. · Вызовы и конструкции <code>strip_prefix, split, let, next, split_once, parse</code>
- [L147](../../../native/hots-map-project/src/own.rs#L147) <code>pub fn Project::lanes(&amp;self) -&gt; Vec&lt;Vec&lt;At&gt;&gt;</code> The ways the troops go, from the blue core to the red one: the roads that are lanes, a point for every ten cells or so. · Вызовы и конструкции <code>lines, filter, way, max, place, reverse</code>
- [L175](../../../native/hots-map-project/src/own.rs#L175) <code>fn same(a: &amp;[At], b: &amp;[At]) -&gt; bool</code> Вызовы и конструкции <code>zip, all, minus, real, hypot</code>

## [native/hots-map-project/src/paint.rs](../../../native/hots-map-project/src/paint.rs)

What the user painted over the ground: at each point so much of each of the eight textures, and what is left of 15 is the ground below as it was.

Типы и модули <code>Coat, Dye, Swap, Paint, Alike, Dyes, Shape, Pencil, Sets, Trace</code>

- [L25](../../../native/hots-map-project/src/paint.rs#L25) <code>pub fn parts(point: u32) -&gt; [i32; 8]</code> The parts of a point, the first texture in the lowest four bits. · Вызовы и конструкции <code>from_fn</code>
- [L28](../../../native/hots-map-project/src/paint.rs#L28) <code>pub(crate) fn packed(parts: [i32; 8]) -&gt; u32</code> Вызовы и конструкции <code>enumerate, sum</code>
- [L32](../../../native/hots-map-project/src/paint.rs#L32) <code>pub(crate) fn whole(share: [f32; 9]) -&gt; u32</code> Whole parts that make 15 with what is left of the ground (the ninth): the largest rests get what is missing. · Вызовы и конструкции <code>sum, rev, max_by, rest, total_cmp, unwrap_or</code>
- [L44](../../../native/hots-map-project/src/paint.rs#L44) <code>fn shares(point: u32) -&gt; [f32; 9]</code> Вызовы и конструкции <code>parts, from_fn, map_or</code>
- [L55](../../../native/hots-map-project/src/paint.rs#L55) <code>pub(crate) fn Coat::of(points: Vec&lt;u32&gt;) -&gt; Option&lt;Self&gt;</code> None: nothing is painted there. · Вызовы и конструкции <code>into_boxed_slice, try_into, any, then, Self</code>
- [L60](../../../native/hots-map-project/src/paint.rs#L60) <code>pub fn Coat::points(&amp;self) -&gt; &amp;[u32]</code> Row by row from below.
- [L63](../../../native/hots-map-project/src/paint.rs#L63) <code>pub fn Coat::is_same(&amp;self, other: &amp;Self) -&gt; bool</code> Вызовы и конструкции <code>ptr_eq</code>
- [L69](../../../native/hots-map-project/src/paint.rs#L69) <code>fn String::from(coat: Coat) -&gt; Self</code> Вызовы и конструкции <code>chunk_by, join</code>
- [L76](../../../native/hots-map-project/src/paint.rs#L76) <code>fn Coat::try_from(text: String) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>with_capacity, split_whitespace, let, split_once, unwrap_or, zip</code>
- [L117](../../../native/hots-map-project/src/paint.rs#L117) <code>fn split(x: i32, y: i32) -&gt; ([i32; 2], usize)</code> Вызовы и конструкции <code>div_euclid, rem_euclid</code>
- [L121](../../../native/hots-map-project/src/paint.rs#L121) <code>pub fn Paint::is_empty(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_empty</code>
- [L125](../../../native/hots-map-project/src/paint.rs#L125) <code>pub fn Paint::point(&amp;self, x: i32, y: i32) -&gt; u32</code> The parts of a point (eight a cell); 0: the ground as it was. · Вызовы и конструкции <code>let, split, map_or</code>
- [L130](../../../native/hots-map-project/src/paint.rs#L130) <code>pub fn Paint::coat(&amp;self, at: [i32; 2]) -&gt; Option&lt;&amp;Coat&gt;</code> Of the block with this number from the lower left corner of the map.
- [L133](../../../native/hots-map-project/src/paint.rs#L133) <code>pub fn Paint::coats(&amp;self) -&gt; impl Iterator&lt;Item = ([i32; 2], &amp;Coat)&gt;</code>
- [L137](../../../native/hots-map-project/src/paint.rs#L137) <code>pub fn Paint::textures(&amp;self) -&gt; &amp;BTreeMap&lt;u8, String&gt;</code> What the user has put into the places of the map&#x27;s list.
- [L140](../../../native/hots-map-project/src/paint.rs#L140) <code>pub(crate) fn Paint::dyes(&amp;self, was: &amp;Self) -&gt; Vec&lt;Dye&gt;</code> Вызовы и конструкции <code>keys, chain, copied, is_same, is_none, into_iter</code>
- [L149](../../../native/hots-map-project/src/paint.rs#L149) <code>pub fn Paint::differs(&amp;self, other: &amp;Self) -&gt; Vec&lt;[i32; 2]&gt;</code> The blocks that are not painted the same in the other one. · Вызовы и конструкции <code>dyes, into_iter</code>
- [L152](../../../native/hots-map-project/src/paint.rs#L152) <code>pub(crate) fn Paint::put(&amp;mut self, at: [i32; 2], coat: Option&lt;&amp;Coat&gt;)</code> Вызовы и конструкции <code>drop, insert, remove</code>
- [L158](../../../native/hots-map-project/src/paint.rs#L158) <code>pub(crate) fn Paint::swap(&amp;mut self, place: u8, texture: Option&lt;&amp;String&gt;) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>insert, remove</code>
- [L170](../../../native/hots-map-project/src/paint.rs#L170) <code>pub fn Alike::of(names: &amp;[String]) -&gt; Self</code> Вызовы и конструкции <code>position, is_some_and, is_empty, eq_ignore_ascii_case, Self, from_fn</code>
- [L175](../../../native/hots-map-project/src/paint.rs#L175) <code>fn Alike::over(&amp;self, parts: [f32; 9], from: usize, to: usize) -&gt; Option&lt;[f32; 9]&gt;</code> The parts of a point of the set &#96;from&#96; by the numbers of the set &#96;to&#96;; None: it has a texture the other set has not. · Вызовы и конструкции <code>enumerate, filter, skip, take, position</code>
- [L225](../../../native/hots-map-project/src/paint.rs#L225) <code>pub fn Trace::new(before: &amp;Paint) -&gt; Self</code>
- [L228](../../../native/hots-map-project/src/paint.rs#L228) <code>pub(crate) fn Trace::before(self) -&gt; Paint</code>
- [L231](../../../native/hots-map-project/src/paint.rs#L231) <code>pub(crate) fn Trace::was(&amp;self) -&gt; &amp;Paint</code>
- [L237](../../../native/hots-map-project/src/paint.rs#L237) <code>fn smooth(in_it: f64) -&gt; i32</code> 256 inside, 0 at the rim; &#96;in_it&#96;: 0 at the rim, 1 where the soft part ends. · Вызовы и конструкции <code>clamp, round</code>
- [L242](../../../native/hots-map-project/src/paint.rs#L242) <code>fn strength(shape: Shape, pencil: Pencil, at: At) -&gt; i32</code> How strong a shape is at a place. Everything is 1/4096 of a cell. · Вызовы и конструкции <code>let, real, clamp, max, Way, hypot</code>
- [L277](../../../native/hots-map-project/src/paint.rs#L277) <code>fn reaches(shape: Shape, pencil: Pencil) -&gt; [i32; 4]</code> The points a shape reaches: left, bottom, right, top. · Вызовы и конструкции <code>let, Way, Area, max, clamp, min</code>
- [L286](../../../native/hots-map-project/src/paint.rs#L286) <code>pub fn Paint::draw(&amp;mut self, trace: &amp;mut Trace, pencil: Pencil, shape: Shape, symmetry: Symmetry, middle: At, sets: Sets)</code> A shape of the pencil, with the other side&#x27;s when the sides are the same. · Вызовы и конструкции <code>let, Way, Area, place, reaches, flat_map</code>
- [L370](../../../native/hots-map-project/src/paint.rs#L370) <code>fn around(paint: &amp;Paint, x: i32, y: i32, set: usize, sets: Sets, alike: &amp;Alike) -&gt; [f32; 9]</code> The mean of the points half a cell around. In a block with another set the same number is another texture: only what both sets have runs over. · Вызовы и конструкции <code>split, step_by, let, shares, coat, map_or</code>

## [native/hots-map-project/src/pick.rs](../../../native/hots-map-project/src/pick.rs)

Choosing several, and carrying them elsewhere.

Типы и модули <code>Clip</code>

- [L11](../../../native/hots-map-project/src/pick.rs#L11) <code>pub fn same(project: &amp;Project, kinds: &amp;Kinds, id: Id) -&gt; Vec&lt;Id&gt;</code> All of the same kind and owner; walls and gates in whatever direction. · Вызовы и конструкции <code>brothers, name, things, filter, contains</code>
- [L28](../../../native/hots-map-project/src/pick.rs#L28) <code>pub fn Clip::made(things: Vec&lt;Thing&gt;, rules: Vec&lt;Rule&gt;) -&gt; Self</code> About the place [0, 0], for the rules see there.
- [L32](../../../native/hots-map-project/src/pick.rs#L32) <code>pub fn Clip::rules_for(&amp;self, at: At, ids: &amp;[Id]) -&gt; Vec&lt;Rule&gt;</code> Their rules, when they have been put about a place and have become these things. · Вызовы и конструкции <code>things, checked_sub, places, into_iter, for_each, plus</code>
- [L47](../../../native/hots-map-project/src/pick.rs#L47) <code>pub fn Clip::middle(project: &amp;Project, ids: &amp;[Id]) -&gt; Option&lt;At&gt;</code> The middle of the frame around them. On the grid, so that what stood on it does so again. · Вызовы и конструкции <code>filter_map, min, max, div_euclid, place, raw</code>
- [L52](../../../native/hots-map-project/src/pick.rs#L52) <code>pub fn Clip::of(project: &amp;Project, ids: &amp;[Id]) -&gt; Self</code> Вызовы и конструкции <code>about, middle, unwrap_or_default</code>
- [L56](../../../native/hots-map-project/src/pick.rs#L56) <code>pub fn Clip::about(project: &amp;Project, ids: &amp;[Id], middle: At) -&gt; Self</code> About a place of one&#x27;s own choice. · Вызовы и конструкции <code>things, is_empty, position, places, into_iter, for_each</code>
- [L74](../../../native/hots-map-project/src/pick.rs#L74) <code>pub fn Clip::one(thing: Thing) -&gt; Self</code> One that is not on the map yet.
- [L77](../../../native/hots-map-project/src/pick.rs#L77) <code>pub fn Clip::is_empty(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_empty</code>
- [L80](../../../native/hots-map-project/src/pick.rs#L80) <code>pub fn Clip::turn(&amp;mut self, kinds: &amp;Kinds, by: Angle)</code> Вызовы и конструкции <code>iter_mut, flat_map, for_each, around, take, into_iter</code>
- [L84](../../../native/hots-map-project/src/pick.rs#L84) <code>pub fn Clip::mirror(&amp;mut self, kinds: &amp;Kinds, by: Symmetry)</code> Вызовы и конструкции <code>iter_mut, flat_map, for_each, place, take, into_iter</code>
- [L89](../../../native/hots-map-project/src/pick.rs#L89) <code>pub fn Clip::at(&amp;self, at: At) -&gt; Vec&lt;Thing&gt;</code> What would stand there. · Вызовы и конструкции <code>plus</code>

## [native/hots-map-project/src/place.rs](../../../native/hots-map-project/src/place.rs)

Places, angles, the grid and the ways a map can be the same on both sides.

Типы и модули <code>Fixed, Angle, At, Symmetry, Grid</code>

- [L12](../../../native/hots-map-project/src/place.rs#L12) <code>pub fn Fixed::of(x: f64) -&gt; Self</code> Вызовы и конструкции <code>Self, round, clamp</code>
- [L15](../../../native/hots-map-project/src/place.rs#L15) <code>pub fn Fixed::real(self) -&gt; f64</code>
- [L18](../../../native/hots-map-project/src/place.rs#L18) <code>pub(crate) fn Fixed::is_nothing(&amp;self) -&gt; bool</code>
- [L23](../../../native/hots-map-project/src/place.rs#L23) <code>fn Fixed::serialize&lt;S: serde::Serializer&gt;(&amp;self, s: S) -&gt; Result&lt;S::Ok, S::Error&gt;</code> Вызовы и конструкции <code>serialize_f64, real</code>
- [L28](../../../native/hots-map-project/src/place.rs#L28) <code>fn Fixed::deserialize&lt;D: serde::Deserializer&lt;&#x27;de&gt;&gt;(d: D) -&gt; Result&lt;Self, D::Error&gt;</code> Вызовы и конструкции <code>deserialize</code>
- [L38](../../../native/hots-map-project/src/place.rs#L38) <code>pub fn Angle::of(degrees: f64) -&gt; Self</code> Вызовы и конструкции <code>whole</code>
- [L41](../../../native/hots-map-project/src/place.rs#L41) <code>pub(crate) fn Angle::whole(x: i32) -&gt; Self</code> Вызовы и конструкции <code>Self, Fixed, rem_euclid</code>
- [L44](../../../native/hots-map-project/src/place.rs#L44) <code>pub fn Angle::raw(self) -&gt; i32</code>
- [L47](../../../native/hots-map-project/src/place.rs#L47) <code>pub fn Angle::degrees(self) -&gt; f64</code> Вызовы и конструкции <code>real</code>
- [L50](../../../native/hots-map-project/src/place.rs#L50) <code>pub fn Angle::turned(self, by: Self) -&gt; Self</code> Вызовы и конструкции <code>whole, raw</code>
- [L53](../../../native/hots-map-project/src/place.rs#L53) <code>pub fn Angle::back(self) -&gt; Self</code> Вызовы и конструкции <code>whole, raw</code>
- [L57](../../../native/hots-map-project/src/place.rs#L57) <code>pub fn Angle::to(self, other: Self) -&gt; i32</code> How far it is to the other one, the shorter way. · Вызовы и конструкции <code>raw, rem_euclid, min</code>
- [L63](../../../native/hots-map-project/src/place.rs#L63) <code>fn Angle::deserialize&lt;D: serde::Deserializer&lt;&#x27;de&gt;&gt;(d: D) -&gt; Result&lt;Self, D::Error&gt;</code> Вызовы и конструкции <code>deserialize, whole</code>
- [L75](../../../native/hots-map-project/src/place.rs#L75) <code>fn At::from([x, y]: [Fixed; 2]) -&gt; Self</code>
- [L80](../../../native/hots-map-project/src/place.rs#L80) <code>fn [Fixed; 2]::from(at: At) -&gt; Self</code>
- [L85](../../../native/hots-map-project/src/place.rs#L85) <code>pub fn At::of(x: f64, y: f64) -&gt; Self</code>
- [L88](../../../native/hots-map-project/src/place.rs#L88) <code>pub(crate) fn At::raw(x: i32, y: i32) -&gt; Self</code> Вызовы и конструкции <code>Fixed</code>
- [L91](../../../native/hots-map-project/src/place.rs#L91) <code>pub fn At::real(self) -&gt; [f64; 2]</code> Вызовы и конструкции <code>real</code>
- [L94](../../../native/hots-map-project/src/place.rs#L94) <code>pub fn At::plus(self, by: Self) -&gt; Self</code> Вызовы и конструкции <code>raw, saturating_add</code>
- [L97](../../../native/hots-map-project/src/place.rs#L97) <code>pub fn At::minus(self, by: Self) -&gt; Self</code> Вызовы и конструкции <code>raw, saturating_sub</code>
- [L101](../../../native/hots-map-project/src/place.rs#L101) <code>pub fn At::around(self, middle: Self, by: Angle) -&gt; Self</code> Quarters of a turn come out to the last digit. · Вызовы и конструкции <code>Fixed, minus, let, raw, degrees, to_radians</code>
- [L134](../../../native/hots-map-project/src/place.rs#L134) <code>pub fn Symmetry::place(self, at: At, middle: At) -&gt; At</code> Вызовы и конструкции <code>Fixed, minus, let, plus, raw</code>
- [L147](../../../native/hots-map-project/src/place.rs#L147) <code>pub(crate) fn Symmetry::mirrors_about(self) -&gt; Option&lt;Angle&gt;</code> A mirror turns the angle a to this one less a; None: it is no mirror.
- [L156](../../../native/hots-map-project/src/place.rs#L156) <code>pub fn Symmetry::angle(self, a: Angle) -&gt; Angle</code> Вызовы и конструкции <code>mirrors_about, turned, back</code>
- [L182](../../../native/hots-map-project/src/place.rs#L182) <code>fn Grid::default() -&gt; Self</code> Вызовы и конструкции <code>Fixed</code>
- [L186](../../../native/hots-map-project/src/place.rs#L186) <code>fn nearest(x: i32, step: i32, off: i32) -&gt; i32</code> Вызовы и конструкции <code>div_euclid</code>
- [L192](../../../native/hots-map-project/src/place.rs#L192) <code>pub fn Grid::place(&amp;self, at: At) -&gt; At</code> Вызовы и конструкции <code>raw, nearest</code>
- [L200](../../../native/hots-map-project/src/place.rs#L200) <code>pub fn Grid::angle(&amp;self, a: Angle) -&gt; Angle</code> Вызовы и конструкции <code>whole, nearest, raw</code>
- [L204](../../../native/hots-map-project/src/place.rs#L204) <code>pub fn Grid::in_line(&amp;self, at: At, others: impl IntoIterator&lt;Item = At&gt;, reach: Fixed) -&gt; (At, [Option&lt;At&gt;; 2])</code> In line with one of the others, across or along, when it is no further off than &#96;reach&#96;. The second value: which of them led x, which y. · Вызовы и конструкции <code>abs, into_iter, enumerate, is_none_or, map_or</code>

## [native/hots-map-project/src/prefab.rs](../../../native/hots-map-project/src/prefab.rs)

What is used again and again, each in a file of its own beside the maps: groups of things, and areas as the user has tuned them.

Типы и модули <code>Prefab, OwnArea</code>

- [L18](../../../native/hots-map-project/src/prefab.rs#L18) <code>pub fn Prefab::new(name: &amp;str, things: Clip) -&gt; Self</code> Вызовы и конструкции <code>trim</code>
- [L22](../../../native/hots-map-project/src/prefab.rs#L22) <code>pub fn Prefab::save(&amp;self, folder: &amp;Path) -&gt; Result&lt;PathBuf, Trouble&gt;</code> Into the folder of them all; another one of the same name stays. · Вызовы и конструкции <code>free, write, join</code>
- [L27](../../../native/hots-map-project/src/prefab.rs#L27) <code>pub fn Prefab::open(path: &amp;Path) -&gt; Result&lt;Self, Trouble&gt;</code> Вызовы и конструкции <code>let, parent, zip, file_name, ok_or, read</code>
- [L33](../../../native/hots-map-project/src/prefab.rs#L33) <code>pub fn Prefab::all_in(folder: &amp;Path) -&gt; Vec&lt;(PathBuf, Self)&gt;</code> By their names; what cannot be read is left out. · Вызовы и конструкции <code>files, filter_map, open, sort_by_key, to_lowercase</code>
- [L48](../../../native/hots-map-project/src/prefab.rs#L48) <code>pub fn OwnArea::new(name: &amp;str, area: &amp;Area) -&gt; Self</code> Вызовы и конструкции <code>trim</code>
- [L52](../../../native/hots-map-project/src/prefab.rs#L52) <code>pub fn OwnArea::over(&amp;self, old: &amp;Area) -&gt; Area</code> The same with the outline, the place and the chance of another one.
- [L55](../../../native/hots-map-project/src/prefab.rs#L55) <code>pub fn OwnArea::save(&amp;self, folder: &amp;Path) -&gt; Result&lt;PathBuf, Trouble&gt;</code> Вызовы и конструкции <code>free, write, join</code>
- [L60](../../../native/hots-map-project/src/prefab.rs#L60) <code>pub fn OwnArea::all_in(folder: &amp;Path) -&gt; Vec&lt;(PathBuf, Self)&gt;</code> Вызовы и конструкции <code>read, file_name, to_string_lossy, then_some, files, filter_map</code>
- [L71](../../../native/hots-map-project/src/prefab.rs#L71) <code>fn free(folder: &amp;Path, name: &amp;str, else_: &amp;str) -&gt; Result&lt;String, Trouble&gt;</code> The folder is there after it, and the name is of no file in it. · Вызовы и конструкции <code>create_dir_all, map_err, Disk, to_string, chars, filter</code>
- [L77](../../../native/hots-map-project/src/prefab.rs#L77) <code>fn files(folder: &amp;Path) -&gt; impl Iterator&lt;Item = PathBuf&gt;</code> Вызовы и конструкции <code>read_dir, into_iter, flatten, path, filter, extension</code>

## [native/hots-map-project/src/project.rs](../../../native/hots-map-project/src/project.rs)

What stands on the map, and every way to change it.

Типы и модули <code>Id, Hero, Decor, What, Pair, Thing, Day, Project, Work</code>

- [L57](../../../native/hots-map-project/src/project.rs#L57) <code>fn Decor::default() -&gt; Self</code> Вызовы и конструкции <code>Fixed</code>
- [L72](../../../native/hots-map-project/src/project.rs#L72) <code>pub fn What::name(&amp;self) -&gt; &amp;str</code> Вызовы и конструкции <code>Unit, Hero, Decor, Camp, name</code>
- [L112](../../../native/hots-map-project/src/project.rs#L112) <code>pub fn Thing::faces(&amp;self) -&gt; Angle</code> Which way it stands on the ground: a belt lies the way it carries, however it was turned. · Вызовы и конструкции <code>belt, name, map_or</code>
- [L115](../../../native/hots-map-project/src/project.rs#L115) <code>pub fn Thing::unit(name: &amp;str, player: u8, at: At, facing: Angle) -&gt; Self</code> Вызовы и конструкции <code>belt, map_or, Unit</code>
- [L119](../../../native/hots-map-project/src/project.rs#L119) <code>pub fn Thing::hero(hero: Hero, player: u8, at: At, facing: Angle) -&gt; Self</code> Вызовы и конструкции <code>Hero</code>
- [L123](../../../native/hots-map-project/src/project.rs#L123) <code>pub fn Thing::decor(decor: Decor, at: At, facing: Angle) -&gt; Self</code> Nobody&#x27;s: a decoration has no side. · Вызовы и конструкции <code>Decor</code>
- [L127](../../../native/hots-map-project/src/project.rs#L127) <code>pub fn Thing::camp(camp: Camp, at: At, facing: Angle) -&gt; Self</code> Nobody&#x27;s until a side has taken it. · Вызовы и конструкции <code>Camp</code>
- [L130](../../../native/hots-map-project/src/project.rs#L130) <code>pub fn Thing::is_decor(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>Decor</code>
- [L133](../../../native/hots-map-project/src/project.rs#L133) <code>pub fn Thing::is_camp(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>Camp</code>
- [L137](../../../native/hots-map-project/src/project.rs#L137) <code>pub fn Thing::is_unit(&amp;self) -&gt; bool</code> What the engine has a unit for: only that has an owner and life. · Вызовы и конструкции <code>Unit, Hero</code>
- [L140](../../../native/hots-map-project/src/project.rs#L140) <code>fn Thing::seated(mut self, kinds: &amp;Kinds) -&gt; Self</code> Вызовы и конструкции <code>seat, name</code>
- [L144](../../../native/hots-map-project/src/project.rs#L144) <code>pub(crate) fn Thing::turned(mut self, kinds: &amp;Kinds, by: Angle, around: At) -&gt; Self</code> Вызовы и конструкции <code>around, iter_mut, for_each, Unit, let, turned</code>
- [L159](../../../native/hots-map-project/src/project.rs#L159) <code>pub(crate) fn Thing::mirrored(mut self, kinds: &amp;Kinds, by: Symmetry, middle: At) -&gt; Self</code> As it is seen in the mirror; the owner stays. · Вызовы и конструкции <code>place, iter_mut, for_each, Unit, let, mirrored</code>
- [L179](../../../native/hots-map-project/src/project.rs#L179) <code>fn Thing::for_the_other_side(mut self) -&gt; Self</code> Вызовы и конструкции <code>other_side, other</code>
- [L188](../../../native/hots-map-project/src/project.rs#L188) <code>pub fn other_side(player: u8) -&gt; u8</code> Whose is on the other side what is this player&#x27;s here.
- [L212](../../../native/hots-map-project/src/project.rs#L212) <code>fn Day::default() -&gt; Self</code>
- [L276](../../../native/hots-map-project/src/project.rs#L276) <code>fn Work&lt;&#x27;_&gt;::set(&amp;mut self, id: Id, thing: Option&lt;Thing&gt;)</code> Вызовы и конструкции <code>insert, remove, entry, or_insert</code>
- [L283](../../../native/hots-map-project/src/project.rs#L283) <code>fn Work&lt;&#x27;_&gt;::change(&amp;mut self, id: Id, how: impl FnOnce(&amp;mut Thing))</code> Вызовы и конструкции <code>cloned, how, set</code>
- [L289](../../../native/hots-map-project/src/project.rs#L289) <code>fn Work&lt;&#x27;_&gt;::add(&amp;mut self, thing: Thing) -&gt; Id</code> Вызовы и конструкции <code>set</code>
- [L296](../../../native/hots-map-project/src/project.rs#L296) <code>fn Work&lt;&#x27;_&gt;::remove(&amp;mut self, id: Id)</code> The one that is left is a pair no more. · Вызовы и конструкции <code>set, change</code>
- [L306](../../../native/hots-map-project/src/project.rs#L306) <code>pub fn Project::new(name: &amp;str, ground: &amp;str, middle: At) -&gt; Self</code>
- [L338](../../../native/hots-map-project/src/project.rs#L338) <code>pub fn Project::things(&amp;self) -&gt; impl Iterator&lt;Item = (Id, &amp;Thing)&gt;</code>
- [L342](../../../native/hots-map-project/src/project.rs#L342) <code>pub fn Project::all_things(&amp;self) -&gt; impl Iterator&lt;Item = (Id, &amp;Thing)&gt;</code> ... and with them what grows in the areas. · Вызовы и конструкции <code>things, chain</code>
- [L345](../../../native/hots-map-project/src/project.rs#L345) <code>pub fn Project::get(&amp;self, id: Id) -&gt; Option&lt;&amp;Thing&gt;</code> Вызовы и конструкции <code>or_else</code>
- [L349](../../../native/hots-map-project/src/project.rs#L349) <code>pub fn Project::grows_in(&amp;self, id: Id) -&gt; Option&lt;Id&gt;</code> The area a thing grows in; none: it was put by hand.
- [L352](../../../native/hots-map-project/src/project.rs#L352) <code>pub fn Project::len(&amp;self) -&gt; usize</code>
- [L355](../../../native/hots-map-project/src/project.rs#L355) <code>pub fn Project::is_empty(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_empty</code>
- [L358](../../../native/hots-map-project/src/project.rs#L358) <code>pub fn Project::history(&amp;self) -&gt; &amp;History</code>
- [L363](../../../native/hots-map-project/src/project.rs#L363) <code>fn Project::step(&amp;mut self, kinds: &amp;Kinds, name: &amp;str, edit: impl FnOnce(&amp;mut Work) -&gt; Vec&lt;Id&gt;) -&gt; Vec&lt;Change&gt;</code> &#96;edit&#96; tells whom it has touched, the ones that lead first: their pairs follow them. · Вызовы и конструкции <code>edit, insert, cloned, seated, set, mirrored</code>
- [L405](../../../native/hots-map-project/src/project.rs#L405) <code>pub fn Project::other(&amp;self, kinds: &amp;Kinds, thing: &amp;Thing) -&gt; Option&lt;Thing&gt;</code> What would come to stand on the other side with it; none on the line itself, and on a map whose sides are not the same. · Вызовы и конструкции <code>seat, name, place, then, mirrored, for_the_other_side</code>
- [L410](../../../native/hots-map-project/src/project.rs#L410) <code>fn Project::paired(work: &amp;mut Work, kinds: &amp;Kinds, id: Id, by: Symmetry, middle: At)</code> Вызовы и конструкции <code>filter, is_none, cloned, place, mirrored, for_the_other_side</code>
- [L422](../../../native/hots-map-project/src/project.rs#L422) <code>pub fn Project::put(&amp;mut self, kinds: &amp;Kinds, things: Vec&lt;Thing&gt;) -&gt; (Vec&lt;Change&gt;, Vec&lt;Id&gt;)</code> Each gets its pair when the map is the same on both sides. The second value: those that were put, without the pairs. · Вызовы и конструкции <code>let, name, step, add, paired, retain</code>
- [L439](../../../native/hots-map-project/src/project.rs#L439) <code>pub fn Project::paste(&amp;mut self, kinds: &amp;Kinds, clip: &amp;Clip, at: At) -&gt; (Vec&lt;Change&gt;, Vec&lt;Id&gt;)</code> Вызовы и конструкции <code>put</code>
- [L442](../../../native/hots-map-project/src/project.rs#L442) <code>pub fn Project::remove(&amp;mut self, kinds: &amp;Kinds, ids: &amp;[Id]) -&gt; Vec&lt;Change&gt;</code> Вызовы и конструкции <code>step, named, remove</code>
- [L454](../../../native/hots-map-project/src/project.rs#L454) <code>pub fn Project::shift(&amp;mut self, kinds: &amp;Kinds, ids: &amp;[Id], by: At) -&gt; Vec&lt;Change&gt;</code> Вызовы и конструкции <code>change, plus</code>
- [L457](../../../native/hots-map-project/src/project.rs#L457) <code>pub fn Project::turn(&amp;mut self, kinds: &amp;Kinds, ids: &amp;[Id], by: Angle, around: At) -&gt; Vec&lt;Change&gt;</code> Вызовы и конструкции <code>change, turned</code>
- [L461](../../../native/hots-map-project/src/project.rs#L461) <code>pub fn Project::change(&amp;mut self, kinds: &amp;Kinds, name: &amp;str, ids: &amp;[Id], how: impl Fn(&amp;mut Thing)) -&gt; Vec&lt;Change&gt;</code> Anything else of them: the owner, life, a hero&#x27;s level. · Вызовы и конструкции <code>step, named, change, how, to_vec</code>
- [L474](../../../native/hots-map-project/src/project.rs#L474) <code>pub fn Project::part(&amp;mut self, kinds: &amp;Kinds, ids: &amp;[Id]) -&gt; Vec&lt;Change&gt;</code> From here on each of them goes its own way. · Вызовы и конструкции <code>step, named, change</code>
- [L486](../../../native/hots-map-project/src/project.rs#L486) <code>pub fn Project::join(&amp;mut self, kinds: &amp;Kinds, ids: &amp;[Id]) -&gt; Vec&lt;Change&gt;</code> Those that have no pair get one on the other side. · Вызовы и конструкции <code>let, step, named, paired, to_vec</code>
- [L496](../../../native/hots-map-project/src/project.rs#L496) <code>pub fn Project::relief(&amp;self) -&gt; &amp;Relief</code>
- [L500](../../../native/hots-map-project/src/project.rs#L500) <code>pub fn Project::dab(&amp;mut self, stroke: &amp;mut Stroke, brush: Brush, at: At, below: Below)</code> The brush once, in a stroke that goes on. · Вызовы и конструкции <code>dab</code>
- [L504](../../../native/hots-map-project/src/project.rs#L504) <code>pub fn Project::stroked(&amp;mut self, stroke: Stroke, name: &amp;str) -&gt; bool</code> All of the stroke is one step. False: nothing has changed. · Вызовы и конструкции <code>patches, is_empty, named</code>
- [L513](../../../native/hots-map-project/src/project.rs#L513) <code>pub fn Project::unstroked(&amp;mut self, stroke: Stroke)</code> The stroke has not been.
- [L516](../../../native/hots-map-project/src/project.rs#L516) <code>pub fn Project::slope(&amp;mut self, brush: Brush, from: At, to: At, below: Below, name: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>slope, stroked</code>
- [L523](../../../native/hots-map-project/src/project.rs#L523) <code>pub fn Project::ridge(&amp;mut self, brush: Brush, by: i32, from: At, to: At, seed: u32, below: Below, name: &amp;str) -&gt; bool</code> A ridge or a gorge, one step. False: nothing came of it. · Вызовы и конструкции <code>ridge, stroked</code>
- [L530](../../../native/hots-map-project/src/project.rs#L530) <code>pub fn Project::add_ramps(&amp;mut self, all: &amp;[Ramp], name: &amp;str) -&gt; bool</code> Slopes as &#96;Relief::fit&#96; found them, one step. False: there was none. · Вызовы и конструкции <code>for_each, add_ramp, stroked</code>
- [L536](../../../native/hots-map-project/src/project.rs#L536) <code>pub fn Project::drop_ramps(&amp;mut self, place: [f64; 2], name: &amp;str) -&gt; bool</code> The hand&#x27;s own slope at a place goes away, with the one on the other side. · Вызовы и конструкции <code>ramps, filter, is_at, flat_map, once, chain</code>
- [L543](../../../native/hots-map-project/src/project.rs#L543) <code>pub(crate) fn Project::history_mut(&amp;mut self) -&gt; &amp;mut History</code>
- [L546](../../../native/hots-map-project/src/project.rs#L546) <code>pub(crate) fn Project::relief_mut(&amp;mut self) -&gt; &amp;mut Relief</code>
- [L549](../../../native/hots-map-project/src/project.rs#L549) <code>pub(crate) fn Project::paint_mut(&amp;mut self) -&gt; &amp;mut Paint</code>
- [L552](../../../native/hots-map-project/src/project.rs#L552) <code>pub fn Project::paint(&amp;self) -&gt; &amp;Paint</code>
- [L556](../../../native/hots-map-project/src/project.rs#L556) <code>pub fn Project::draw(&amp;mut self, trace: &amp;mut Trace, pencil: Pencil, shape: Shape, sets: Sets)</code> The pencil once, in a stroke that goes on. · Вызовы и конструкции <code>draw</code>
- [L562](../../../native/hots-map-project/src/project.rs#L562) <code>pub fn Project::paint_block(&amp;mut self, block: [i32; 2], sample: impl Fn([f64; 2]) -&gt; [f32; 8])</code> Replace a terrain block from a procedural brush. Samples are taken at texel centres in world coordinates, including along block borders. The caller groups blocks into one undo step via a Trace and drawn(). · Вызовы и конструкции <code>with_capacity, sample, iter_mut, zip, is_finite, clamp</code>
- [L583](../../../native/hots-map-project/src/project.rs#L583) <code>pub fn Project::drawn(&amp;mut self, trace: Trace, name: &amp;str) -&gt; bool</code> All of the stroke is one step. False: nothing has changed. · Вызовы и конструкции <code>dyes, was, is_empty, named</code>
- [L592](../../../native/hots-map-project/src/project.rs#L592) <code>pub fn Project::undrawn(&amp;mut self, trace: Trace)</code> The stroke has not been. · Вызовы и конструкции <code>before</code>
- [L596](../../../native/hots-map-project/src/project.rs#L596) <code>pub fn Project::swap(&amp;mut self, place: u8, texture: Option&lt;&amp;str&gt;, name: &amp;str) -&gt; bool</code> Another texture in a place of the map&#x27;s list, None: the ground&#x27;s own again. All that is painted with this place changes with it. · Вызовы и конструкции <code>swap, named</code>
- [L606](../../../native/hots-map-project/src/project.rs#L606) <code>pub fn Project::lines(&amp;self) -&gt; impl Iterator&lt;Item = (Id, &amp;Line)&gt;</code>
- [L609](../../../native/hots-map-project/src/project.rs#L609) <code>pub fn Project::line(&amp;self, id: Id) -&gt; Option&lt;&amp;Line&gt;</code>
- [L613](../../../native/hots-map-project/src/project.rs#L613) <code>pub fn Project::new_line(&amp;mut self, line: Line) -&gt; Id</code> A line gets a number of its own, as a thing does; it is no step yet. · Вызовы и конструкции <code>insert</code>
- [L620](../../../native/hots-map-project/src/project.rs#L620) <code>pub fn Project::bend(&amp;mut self, id: Id, line: Option&lt;Line&gt;)</code> The line while it is being drawn or dragged: no step yet. · Вызовы и конструкции <code>drop, insert, remove</code>
- [L627](../../../native/hots-map-project/src/project.rs#L627) <code>pub fn Project::bent(&amp;mut self, id: Id, was: Option&lt;Line&gt;, name: &amp;str) -&gt; bool</code> What was done to the line since it was so is one step. False: nothing has changed. · Вызовы и конструкции <code>cloned, named</code>
- [L636](../../../native/hots-map-project/src/project.rs#L636) <code>pub fn Project::bake(&amp;mut self, id: Id, cast: &amp;Cast, name: &amp;str) -&gt; bool</code> The line becomes work of the hand&#x27;s own: &#96;cast&#96; is the hand&#x27;s work with this line alone over it. False: there is no such line. · Вызовы и конструкции <code>remove, let, replace, patches, dyes, named</code>
- [L643](../../../native/hots-map-project/src/project.rs#L643) <code>pub fn Project::areas(&amp;self) -&gt; impl Iterator&lt;Item = (Id, &amp;Area)&gt;</code>
- [L646](../../../native/hots-map-project/src/project.rs#L646) <code>pub fn Project::area(&amp;self, id: Id) -&gt; Option&lt;&amp;Area&gt;</code>
- [L650](../../../native/hots-map-project/src/project.rs#L650) <code>pub fn Project::new_area(&amp;mut self, area: Area) -&gt; Id</code> An area gets a number of its own, as a thing does; it is no step yet. · Вызовы и конструкции <code>insert</code>
- [L657](../../../native/hots-map-project/src/project.rs#L657) <code>pub fn Project::remake(&amp;mut self, id: Id, area: Option&lt;Area&gt;)</code> The area while it is being drawn or dragged: no step yet. · Вызовы и конструкции <code>drop, insert, remove</code>
- [L664](../../../native/hots-map-project/src/project.rs#L664) <code>pub fn Project::remade(&amp;mut self, id: Id, was: Option&lt;Area&gt;, name: &amp;str) -&gt; bool</code> What was done to the area since it was so is one step. False: nothing has changed. · Вызовы и конструкции <code>cloned, named</code>
- [L673](../../../native/hots-map-project/src/project.rs#L673) <code>pub fn Project::sided(&amp;mut self, was: Own, name: &amp;str) -&gt; bool</code> The sides of a map of one&#x27;s own were moved since they were so: one step. · Вызовы и конструкции <code>filter, named, is_some</code>
- [L681](../../../native/hots-map-project/src/project.rs#L681) <code>pub fn Project::bake_area(&amp;mut self, kinds: &amp;Kinds, id: Id, cast: &amp;Cast, name: &amp;str) -&gt; Vec&lt;Change&gt;</code> The area becomes work of the hand&#x27;s own: its ground as &#96;cast&#96; has it (&#96;Caster::alone&#96;), what grew in it stands by itself. · Вызовы и конструкции <code>done, remove, filter, filter_map, retain, let</code>
- [L705](../../../native/hots-map-project/src/project.rs#L705) <code>pub fn Project::grow(&amp;mut self, kinds: &amp;Kinds, caster: &amp;Caster, is_free: &amp;dyn Fn(At, f64) -&gt; bool) -&gt; Vec&lt;Change&gt;</code> What grows in the areas is made again after an edit; what stays the same keeps its number. &#96;caster&#96;: as it cast this map last. &#96;is_free&#96;: whether something so wide may stand there, for all that is not of the areas. · Вызовы и конструкции <code>let, Decor, name, raw, for_each, entry</code>
- [L746](../../../native/hots-map-project/src/project.rs#L746) <code>pub fn Project::join_steps(&amp;mut self, from: usize, name: &amp;str)</code> The steps done since there were so many are one. · Вызовы и конструкции <code>join</code>
- [L750](../../../native/hots-map-project/src/project.rs#L750) <code>fn Project::apply(&amp;mut self, step: &amp;Step)</code> Вызовы и конструкции <code>for_each, put, drop, swap, bend, remake</code>
- [L771](../../../native/hots-map-project/src/project.rs#L771) <code>pub fn Project::undo(&amp;mut self) -&gt; Vec&lt;Change&gt;</code> The changes as they have been done to the map: what is shown follows them. · Вызовы и конструкции <code>back, apply</code>
- [L776](../../../native/hots-map-project/src/project.rs#L776) <code>pub fn Project::redo(&amp;mut self) -&gt; Vec&lt;Change&gt;</code> Вызовы и конструкции <code>again, apply</code>
- [L782](../../../native/hots-map-project/src/project.rs#L782) <code>pub fn Project::go_to(&amp;mut self, done: usize) -&gt; Vec&lt;Change&gt;</code> To where so many steps are done, as one change of each thing. · Вызовы и конструкции <code>undo, min, redo, keys, chain, copied</code>
- [L794](../../../native/hots-map-project/src/project.rs#L794) <code>fn named(name: &amp;str, ids: &amp;[Id]) -&gt; String</code>

## [native/hots-map-project/src/ramps.rs](../../../native/hots-map-project/src/ramps.rs)

Slopes from one height of the cliffs down to another, as the engine makes them of a map&#x27;s &#96;rampList&#96;. None of the game&#x27;s own maps has one, so

Типы и модули <code>Level, Ramp, Box, tests</code>

- [L43](../../../native/hots-map-project/src/ramps.rs#L43) <code>pub fn Ramp::long(&amp;self) -&gt; i32</code> Вызовы и конструкции <code>saturating_sub</code>
- [L46](../../../native/hots-map-project/src/ramps.rs#L46) <code>pub fn Ramp::down(&amp;self) -&gt; [i32; 2]</code>
- [L50](../../../native/hots-map-project/src/ramps.rs#L50) <code>pub fn Ramp::place(&amp;self, far: i32, aside: i32) -&gt; [i32; 2]</code> So far down from the upper edge and so far to the left of one who goes down. · Вызовы и конструкции <code>down</code>
- [L55](../../../native/hots-map-project/src/ramps.rs#L55) <code>pub fn Ramp::of(&amp;self, [x, y]: [f64; 2]) -&gt; [f64; 2]</code> The other way round, for any place. · Вызовы и конструкции <code>let, down</code>
- [L60](../../../native/hots-map-project/src/ramps.rs#L60) <code>fn Ramp::cell(&amp;self, far: i32, aside: i32) -&gt; [i32; 2]</code> The lower left corner of the cell between that place and the next one down and to the left. · Вызовы и конструкции <code>let, place, min</code>
- [L65](../../../native/hots-map-project/src/ramps.rs#L65) <code>pub fn Ramp::cells(&amp;self) -&gt; impl Iterator&lt;Item = ([i32; 2], i32, bool)&gt; + &#x27;_</code> All its cells of the ground: how far down each lies, and whether one walks there or a side wall stands on it. · Вызовы и конструкции <code>long, flat_map, cell, contains</code>
- [L70](../../../native/hots-map-project/src/ramps.rs#L70) <code>pub fn Ramp::corners(&amp;self) -&gt; impl Iterator&lt;Item = ([i32; 2], u8, i32)&gt; + &#x27;_</code> The corners of its cells below the upper edge: which height they count for, and how high they are. · Вызовы и конструкции <code>let, long, min, flat_map, abs, place</code>
- [L82](../../../native/hots-map-project/src/ramps.rs#L82) <code>pub fn Ramp::level(&amp;self, far: i32, is_way: bool) -&gt; u16</code> What the simulation has for a cell so far down, in 1/64 of a step: a quarter of a step from cell to cell, which is the most that does not count as an edge (0xb62c00). · Вызовы и конструкции <code>saturating_sub</code>
- [L86](../../../native/hots-map-project/src/ramps.rs#L86) <code>pub fn Ramp::boxes(&amp;self) -&gt; [Box; 6]</code> The boxes of the file: &#96;leftLo leftHi rightLo rightHi base mid&#96;, left for one who goes up. · Вызовы и конструкции <code>let, long, place, side, whole</code>
- [L95](../../../native/hots-map-project/src/ramps.rs#L95) <code>pub fn Ramp::under(&amp;self) -&gt; BTreeSet&lt;[i32; 2]&gt;</code> The cells of the cliffs under it, by their lower left corners halved. · Вызовы и конструкции <code>cells, div_euclid</code>
- [L98](../../../native/hots-map-project/src/ramps.rs#L98) <code>fn Ramp::is_even(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>place, all, rem_euclid, contains, wrapping_sub</code>
- [L103](../../../native/hots-map-project/src/ramps.rs#L103) <code>fn Ramp::wants(&amp;self, level: Level) -&gt; Option&lt;i32&gt;</code> How many corners must be put onto its lower height for it, None: there is no cliff for it. · Вызовы и конструкции <code>is_even, let, long, step_by, place, level</code>
- [L124](../../../native/hots-map-project/src/ramps.rs#L124) <code>pub(crate) fn Ramp::stands(&amp;self, level: Level) -&gt; bool</code> Вызовы и конструкции <code>wants, is_some</code>
- [L128](../../../native/hots-map-project/src/ramps.rs#L128) <code>pub(crate) fn Ramp::ledges(&amp;self, level: Level) -&gt; Vec&lt;([i32; 2], u8)&gt;</code> The corners of the cliffs&#x27; cells as it needs them: under it, and beside its upper edge. · Вызовы и конструкции <code>place, into_iter, filter, level, is_some_and, contains</code>
- [L134](../../../native/hots-map-project/src/ramps.rs#L134) <code>pub fn Ramp::fit(level: Level, is_free: &amp;dyn Fn([i32; 2]) -&gt; bool, place: [f64; 2], wide: i32, is_made: bool) -&gt; Option&lt;Self&gt;</code> The one that fits the cliff nearest to a place, down from its wall if there is room. &#96;is_free&#96;: whether a cell of the cliffs is no other&#x27;s. · Вызовы и конструкции <code>clamp, round, level, filter, saturating_sub, max</code>
- [L162](../../../native/hots-map-project/src/ramps.rs#L162) <code>pub(crate) fn Ramp::moved(&amp;self, to: &amp;dyn Fn([i32; 2]) -&gt; [i32; 2]) -&gt; Option&lt;Self&gt;</code> Where the corners come to &#96;to&#96;: the same slope there. · Вызовы и конструкции <code>let, place, position</code>
- [L168](../../../native/hots-map-project/src/ramps.rs#L168) <code>pub fn Ramp::mirrored(&amp;self, symmetry: Symmetry, middle: At) -&gt; Option&lt;Self&gt;</code> The one on the other side, when the grid of the cliffs is the same there. · Вызовы и конструкции <code>place, raw, let, then_some, whole, position</code>
- [L178](../../../native/hots-map-project/src/ramps.rs#L178) <code>pub fn Ramp::is_at(&amp;self, place: [f64; 2], radius: f64) -&gt; bool</code> Whether a place lies on it, or so near. · Вызовы и конструкции <code>long, abs</code>
- [L183](../../../native/hots-map-project/src/ramps.rs#L183) <code>pub(crate) fn Ramp::text(&amp;self) -&gt; String</code>
- [L187](../../../native/hots-map-project/src/ramps.rs#L187) <code>pub(crate) fn Ramp::read(text: &amp;str) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>split_whitespace, parse, map_err, clamp, is_even</code>
- [L200](../../../native/hots-map-project/src/ramps.rs#L200) <code>fn mountain(high: u8) -&gt; impl Fn(i32, i32) -&gt; Option&lt;u8&gt;</code> A table mountain from 20 to 40 both ways. · Вызовы и конструкции <code>contains, then</code>
- [L204](../../../native/hots-map-project/src/ramps.rs#L204) <code>fn it_goes_down_from_the_nearest_wall()</code> Вызовы и конструкции <code>fit, mountain, wants, cells, count, long</code>
- [L220](../../../native/hots-map-project/src/ramps.rs#L220) <code>fn its_ground_goes_down_evenly()</code> Вызовы и конструкции <code>corners, find, level</code>
- [L229](../../../native/hots-map-project/src/ramps.rs#L229) <code>fn its_boxes_are_left_and_right_for_one_who_goes_up()</code> Вызовы и конструкции <code>boxes</code>
- [L239](../../../native/hots-map-project/src/ramps.rs#L239) <code>fn the_other_side_has_the_same()</code> Вызовы и конструкции <code>mirrored</code>

## [native/hots-map-project/src/relief.rs](../../../native/hots-map-project/src/relief.rs)

What the user made of the ground: how much higher or lower a corner of a cell is than on the ground below, and where one cannot walk any more

Типы и модули <code>Pass, Square, Text, Patch, Relief, Does, Brush, Below, Stroke</code>

- [L44](../../../native/hots-map-project/src/relief.rs#L44) <code>fn Square::default() -&gt; Self</code>
- [L61](../../../native/hots-map-project/src/relief.rs#L61) <code>fn Text::from(square: Square) -&gt; Self</code> Вызовы и конструкции <code>to_string, join, sign</code>
- [L70](../../../native/hots-map-project/src/relief.rs#L70) <code>fn Square::try_from(text: Text) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>is_empty, split_whitespace, parse, map_err, try_into, chars</code>
- [L103](../../../native/hots-map-project/src/relief.rs#L103) <code>fn split(x: i32, y: i32) -&gt; ([i32; 2], usize)</code> Вызовы и конструкции <code>div_euclid, rem_euclid</code>
- [L106](../../../native/hots-map-project/src/relief.rs#L106) <code>fn ledge_at(x: i32, y: i32) -&gt; usize</code> Вызовы и конструкции <code>rem_euclid</code>
- [L110](../../../native/hots-map-project/src/relief.rs#L110) <code>pub fn Relief::is_empty(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_empty</code>
- [L114](../../../native/hots-map-project/src/relief.rs#L114) <code>pub fn Relief::height(&amp;self, x: i32, y: i32) -&gt; i32</code> How much higher the corner is than on the ground below. · Вызовы и конструкции <code>let, split, map_or</code>
- [L119](../../../native/hots-map-project/src/relief.rs#L119) <code>pub fn Relief::pass(&amp;self, x: i32, y: i32) -&gt; Pass</code> The cell whose lower left corner is there. · Вызовы и конструкции <code>let, split, map_or</code>
- [L123](../../../native/hots-map-project/src/relief.rs#L123) <code>fn Relief::change(&amp;mut self, x: i32, y: i32, how: impl FnOnce(&amp;mut Square, usize))</code> Вызовы и конструкции <code>let, split, entry, or_default, how, remove</code>
- [L131](../../../native/hots-map-project/src/relief.rs#L131) <code>pub(crate) fn Relief::set_height(&amp;mut self, x: i32, y: i32, height: i32)</code> Вызовы и конструкции <code>change, clamp</code>
- [L134](../../../native/hots-map-project/src/relief.rs#L134) <code>pub(crate) fn Relief::set_pass(&amp;mut self, x: i32, y: i32, pass: Pass)</code> Вызовы и конструкции <code>change</code>
- [L138](../../../native/hots-map-project/src/relief.rs#L138) <code>pub fn Relief::ledge(&amp;self, x: i32, y: i32) -&gt; Ledge</code> What was made of a corner of the cliffs&#x27; cells: both numbers are even. · Вызовы и конструкции <code>let, split, map_or, ledge_at</code>
- [L142](../../../native/hots-map-project/src/relief.rs#L142) <code>pub(crate) fn Relief::set_ledge(&amp;mut self, x: i32, y: i32, ledge: Ledge)</code> Вызовы и конструкции <code>change, ledge_at</code>
- [L145](../../../native/hots-map-project/src/relief.rs#L145) <code>pub fn Relief::ramps(&amp;self) -&gt; impl Iterator&lt;Item = &amp;Ramp&gt;</code> Вызовы и конструкции <code>values, flat_map</code>
- [L148](../../../native/hots-map-project/src/relief.rs#L148) <code>pub(crate) fn Relief::add_ramp(&amp;mut self, ramp: Ramp)</code> Вызовы и конструкции <code>change</code>
- [L152](../../../native/hots-map-project/src/relief.rs#L152) <code>pub(crate) fn Relief::drop_ramps(&amp;mut self, is_one: &amp;dyn Fn(&amp;Ramp) -&gt; bool)</code> Вызовы и конструкции <code>ramps, filter, is_one, copied, change, retain</code>
- [L159](../../../native/hots-map-project/src/relief.rs#L159) <code>pub fn Relief::level(&amp;self, below: Level, x: i32, y: i32) -&gt; Option&lt;u8&gt;</code> Which of the heights a corner stands on with what was made of it; &#96;below&#96;: on the ground below. · Вызовы и конструкции <code>below, ledge, level, unwrap_or</code>
- [L163](../../../native/hots-map-project/src/relief.rs#L163) <code>pub fn Relief::fit(&amp;self, below: Level, place: [f64; 2], wide: i32, is_made: bool, symmetry: Symmetry, middle: At) -&gt; Vec&lt;Ramp&gt;</code> The slopes that would be made at a place: the one that fits, and the same on the other side. · Вызовы и конструкции <code>level, ramps, filter, stands, flat_map, fit</code>
- [L172](../../../native/hots-map-project/src/relief.rs#L172) <code>pub fn Relief::ledges(&amp;self) -&gt; impl Iterator&lt;Item = [i32; 2]&gt; + &#x27;_</code> All of them that are not the ground&#x27;s own, halved. · Вызовы и конструкции <code>flat_map, filter, level, is_some</code>
- [L177](../../../native/hots-map-project/src/relief.rs#L177) <code>pub fn Relief::differs(&amp;self, other: &amp;Self) -&gt; Vec&lt;[i32; 4]&gt;</code> The corners and cells of squares that are not the same in the other one: left, bottom, right, top of each. · Вызовы и конструкции <code>patches, into_iter</code>
- [L181](../../../native/hots-map-project/src/relief.rs#L181) <code>pub(crate) fn Relief::patches(&amp;self, was: &amp;Self) -&gt; Vec&lt;Patch&gt;</code> From the other one to this one. · Вызовы и конструкции <code>keys, chain, copied, into_iter, cloned, filter</code>
- [L185](../../../native/hots-map-project/src/relief.rs#L185) <code>pub(crate) fn Relief::put(&amp;mut self, at: [i32; 2], square: Option&lt;&amp;Square&gt;)</code> Вызовы и конструкции <code>drop, insert, remove</code>
- [L191](../../../native/hots-map-project/src/relief.rs#L191) <code>pub(crate) fn Relief::at(&amp;self, at: [i32; 2]) -&gt; Option&lt;&amp;Square&gt;</code>
- [L194](../../../native/hots-map-project/src/relief.rs#L194) <code>pub(crate) fn Relief::all(&amp;self) -&gt; Vec&lt;Patch&gt;</code> Вызовы и конструкции <code>patches</code>
- [L245](../../../native/hots-map-project/src/relief.rs#L245) <code>pub fn Stroke::new(before: &amp;Relief) -&gt; Self</code>
- [L251](../../../native/hots-map-project/src/relief.rs#L251) <code>fn weight(square: i64, radius: i64, soft: i32) -&gt; i32</code> 256 inside, 0 at the rim, without a kink at either end. The distances are squared and whole, so that a place and its mirrored one get the same. · Вызовы и конструкции <code>sqrt, max, clamp, round</code>
- [L263](../../../native/hots-map-project/src/relief.rs#L263) <code>fn far(from: At, [x, y]: [i64; 2]) -&gt; i64</code> Вызовы и конструкции <code>let</code>
- [L267](../../../native/hots-map-project/src/relief.rs#L267) <code>fn toward(now: i32, to: i32, part: i32) -&gt; i32</code> Вызовы и конструкции <code>abs, signum, round</code>
- [L275](../../../native/hots-map-project/src/relief.rs#L275) <code>fn Relief::places(at: At, symmetry: Symmetry, middle: At) -&gt; Vec&lt;At&gt;</code> Every place of the brush on the map: with the other side&#x27;s, when the sides are the same. · Вызовы и конструкции <code>place</code>
- [L279](../../../native/hots-map-project/src/relief.rs#L279) <code>fn Relief::around(places: &amp;[At], radius: i32) -&gt; impl Iterator&lt;Item = [i32; 2]&gt;</code> Вызовы и конструкции <code>flat_map, let, div_euclid, into_iter</code>
- [L288](../../../native/hots-map-project/src/relief.rs#L288) <code>pub fn Relief::dab(&amp;mut self, stroke: &amp;mut Stroke, brush: Brush, at: At, symmetry: Symmetry, middle: At, below: Below)</code> The brush once at a place. · Вызовы и конструкции <code>places, max, weight, far, unwrap_or, around</code>
- [L395](../../../native/hots-map-project/src/relief.rs#L395) <code>fn Relief::washed(at: At, radius: i64, by: i32, salt: u32, total: &amp;dyn Fn(i32, i32) -&gt; Option&lt;i32&gt;) -&gt; Option&lt;Net&gt;</code> What one shower makes of the ground around a place: how much each corner has gone up or down, in parts. · Вызовы и конструкции <code>div_euclid, total, unwrap_or, real, place, hypot</code>
- [L410](../../../native/hots-map-project/src/relief.rs#L410) <code>pub fn Relief::ridge(&amp;mut self, brush: Brush, by: i32, from: At, to: At, seed: u32, symmetry: Symmetry, middle: At, below: Below)</code> A ridge from one place to another, its crest so many parts high and never quite the same; below 0: a gorge. Its ends run out. · Вызовы и конструкции <code>let, real, max, rough, sqrt, clamp</code>
- [L447](../../../native/hots-map-project/src/relief.rs#L447) <code>pub fn Relief::slope(&amp;mut self, brush: Brush, from: At, to: At, symmetry: Symmetry, middle: At, below: Below)</code> A slope from one place to another, as high at its ends as the ground is there now; what was shut under it is open again. · Вызовы и конструкции <code>place, below, height, let, div_euclid, rem_euclid</code>
- [L501](../../../native/hots-map-project/src/relief.rs#L501) <code>fn far_in(places: &amp;[At], place: [i64; 2], radius: i64) -&gt; bool</code> Вызовы и конструкции <code>any, far</code>

## [native/hots-map-project/src/role.rs](../../../native/hots-map-project/src/role.rs)

What a unit is in the mechanics of a map: a point the sides fight for, a machine a hero gets into. The game&#x27;s own script does both

Типы и модули <code>Role, Machine</code>

- [L34](../../../native/hots-map-project/src/role.rs#L34) <code>fn Machine::default() -&gt; Self</code> Вызовы и конструкции <code>Fixed</code>
- [L49](../../../native/hots-map-project/src/role.rs#L49) <code>pub fn needs_own_ground(name: &amp;str) -&gt; bool</code> Whether a unit is there on a ground made for the map alone. · Вызовы и конструкции <code>contains</code>
- [L71](../../../native/hots-map-project/src/role.rs#L71) <code>pub fn belt(name: &amp;str) -&gt; Option&lt;f64&gt;</code> Which way a belt carries, in degrees. · Вызовы и конструкции <code>strip_prefix</code>
- [L86](../../../native/hots-map-project/src/role.rs#L86) <code>pub fn Role::of(name: &amp;str) -&gt; Option&lt;Self&gt;</code> What a unit of this name is from the beginning. · Вызовы и конструкции <code>any, Machine</code>

## [native/hots-map-project/src/rules.rs](../../../native/hots-map-project/src/rules.rs)

What happens on a map while it is played: when something has come to pass, things are done. Whoever plays the map asks &#96;Course&#96; every few loops;

Типы и модули <code>Who, When, Deed, Rule, Life, Sight, Course</code>

- [L24](../../../native/hots-map-project/src/rules.rs#L24) <code>pub fn Who::is(self, player: u8) -&gt; bool</code> The players 1 to 5 are the blue ones, 6 to 10 the red ones. · Вызовы и конструкции <code>contains</code>
- [L32](../../../native/hots-map-project/src/rules.rs#L32) <code>pub fn Who::has(self, player: u8) -&gt; bool</code> The side&#x27;s own, its computer&#x27;s too. · Вызовы и конструкции <code>contains</code>
- [L39](../../../native/hots-map-project/src/rules.rs#L39) <code>pub fn Who::other(self) -&gt; Self</code>
- [L47](../../../native/hots-map-project/src/rules.rs#L47) <code>pub fn Who::computer(self) -&gt; u8</code> The side&#x27;s computer; &#96;Any&#96;: nobody.
- [L135](../../../native/hots-map-project/src/rules.rs#L135) <code>pub fn Rule::things(&amp;mut self) -&gt; Vec&lt;&amp;mut Id&gt;</code> The things it names, each once for every time.
- [L150](../../../native/hots-map-project/src/rules.rs#L150) <code>pub fn Rule::places(&amp;mut self) -&gt; Vec&lt;&amp;mut At&gt;</code> And the places on the map. · Вызовы и конструкции <code>extend, iter_mut</code>
- [L166](../../../native/hots-map-project/src/rules.rs#L166) <code>pub fn Rule::new(all: &amp;[Rule]) -&gt; Self</code> Вызовы и конструкции <code>max, map_or, Fixed</code>
- [L205](../../../native/hots-map-project/src/rules.rs#L205) <code>fn loops(seconds: Fixed) -&gt; u32</code> Вызовы и конструкции <code>real, max, round</code>
- [L209](../../../native/hots-map-project/src/rules.rs#L209) <code>pub fn Course::is_over(&amp;self) -&gt; bool</code>
- [L212](../../../native/hots-map-project/src/rules.rs#L212) <code>pub fn Course::happened(&amp;self) -&gt; impl Iterator&lt;Item = u32&gt; + &#x27;_</code> Вызовы и конструкции <code>keys, copied</code>
- [L216](../../../native/hots-map-project/src/rules.rs#L216) <code>pub fn Course::go_on(&amp;mut self, rules: &amp;[Rule], seen: &amp;Sight) -&gt; Vec&lt;usize&gt;</code> The rules whose deeds are to be done now, by their places in &#96;rules&#96;, in the order of their time. · Вызовы и конструкции <code>filter_map, contains, copied, filter, retain, unwrap_or</code>
- [L305](../../../native/hots-map-project/src/rules.rs#L305) <code>fn Course::happens(&amp;mut self, rule: &amp;Rule, now: u32)</code> Вызовы и конструкции <code>entry, and_modify, or_insert, push_back, loops, make_contiguous</code>

## [native/hots-map-project/src/scatter.rs](../../../native/hots-map-project/src/scatter.rs)

Decorations strewn by a brush: where they fall, how they are turned and how large they are is left to chance, but never too near to one another.

Типы и модули <code>Seed, Strew, Chance</code>

- [L31](../../../native/hots-map-project/src/scatter.rs#L31) <code>pub fn Chance::next(&amp;mut self) -&gt; f64</code> Вызовы и конструкции <code>wrapping_add, wrapping_mul</code>
- [L40](../../../native/hots-map-project/src/scatter.rs#L40) <code>pub fn strew(chance: &amp;mut Chance, seeds: &amp;[Seed], strew: Strew, at: At, there: &amp;[At], is_free: &amp;dyn Fn(At, f64) -&gt; bool) -&gt; Vec&lt;Thing&gt;</code> The brush once at a place. &#96;is_free&#96;: whether one so wide may stand there; &#96;there&#96;: the middles of those that stand already. · Вызовы и конструкции <code>is_empty, max, real, hypot, filter, far</code>

## [native/hots-map-project/src/scene.rs](../../../native/hots-map-project/src/scene.rs)

What a map has beside its ground and its things: what is heard on it, how far the camera goes, who walks in the waves, a picture to draw after,

Типы и модули <code>Music, Tune, Sound, Group, Waves, Told, Backdrop, tests, Picture</code>

- [L16](../../../native/hots-map-project/src/scene.rs#L16) <code>const fn whole(label: &amp;&#x27;static str, names: [&amp;&#x27;static str; 4]) -&gt; Tune</code>
- [L19](../../../native/hots-map-project/src/scene.rs#L19) <code>const fn one(label: &amp;&#x27;static str, name: &amp;&#x27;static str) -&gt; Tune</code>
- [L128](../../../native/hots-map-project/src/scene.rs#L128) <code>fn Waves::default() -&gt; Self</code> As the game has it: every 30 seconds (&#96;libCore_gv_bALMinionWaveInterval&#96;), and libCore_gt_DataMinionWaveCompositionData_Func. · Вызовы и конструкции <code>group</code>
- [L147](../../../native/hots-map-project/src/scene.rs#L147) <code>pub fn Waves::told(&amp;self) -&gt; Vec&lt;Told&gt;</code> Вызовы и конструкции <code>into_iter, unwrap_or, filter, is_empty, take, enumerate</code>
- [L183](../../../native/hots-map-project/src/scene.rs#L183) <code>pub fn Project::view_bounds(&amp;self) -&gt; Option&lt;[f64; 4]&gt;</code> Left, bottom, right, top of where the camera goes; none: everywhere. · Вызовы и конструкции <code>min, max, then_some</code>
- [L194](../../../native/hots-map-project/src/scene.rs#L194) <code>fn a_wave_has_numbers_the_script_knows()</code> Вызовы и конструкции <code>told, to_vec, all, contains, sort_unstable, dedup</code>
- [L220](../../../native/hots-map-project/src/scene.rs#L220) <code>fn String::from(picture: Picture) -&gt; Self</code>
- [L226](../../../native/hots-map-project/src/scene.rs#L226) <code>fn Picture::try_from(text: String) -&gt; Result&lt;Self, String&gt;</code> Вызовы и конструкции <code>is_ascii, from_str_radix, Self, map_err, to_string</code>

## [native/hots-map-project/src/sculpt.rs](../../../native/hots-map-project/src/sculpt.rs)

The ground of the whole map at once: hills out of a map of noise, what rain and slides make of any ground, and textures laid over it by how steep,

Типы и модули <code>Make, Rolling, Weather, Layer, Sculpt, Bed, Up</code>

- [L17](../../../native/hots-map-project/src/sculpt.rs#L17) <code>fn noise([x, y]: [f64; 2], salt: u64) -&gt; f64</code> 0 to 1, about one cell from hill to hill. Slopes at the corners of its net and not heights: nothing of the net itself is seen in it. · Вызовы и конструкции <code>let, floor, part, hash, sin_cos, ease</code>
- [L30](../../../native/hots-map-project/src/sculpt.rs#L30) <code>fn finer([x, y]: [f64; 2]) -&gt; [f64; 2]</code> The next finer noise lies turned over the one before.
- [L33](../../../native/hots-map-project/src/sculpt.rs#L33) <code>fn many(mut place: [f64; 2], octaves: usize, salt: u64, how: impl Fn(f64) -&gt; f64) -&gt; f64</code> Вызовы и конструкции <code>let, how, noise, wrapping_add, finer</code>
- [L42](../../../native/hots-map-project/src/sculpt.rs#L42) <code>fn cloud(place: [f64; 2], salt: u64) -&gt; f64</code> Вызовы и конструкции <code>many</code>
- [L61](../../../native/hots-map-project/src/sculpt.rs#L61) <code>fn Make::at(self, place: [f64; 2], detail: f64, bend: f64, salt: u64) -&gt; f64</code> 0 to 1 at a place, one of the shapes about one cell wide. · Вызовы и конструкции <code>many, off, clamp, fine, noise, finer</code>
- [L91](../../../native/hots-map-project/src/sculpt.rs#L91) <code>fn stepped(high: f64, part: f64) -&gt; f64</code> Even at whole numbers, &#96;part&#96; of the way from one to the next goes up. · Вызовы и конструкции <code>floor, smooth</code>
- [L110](../../../native/hots-map-project/src/sculpt.rs#L110) <code>fn Rolling::default() -&gt; Self</code>
- [L143](../../../native/hots-map-project/src/sculpt.rs#L143) <code>fn Layer::default() -&gt; Self</code>
- [L177](../../../native/hots-map-project/src/sculpt.rs#L177) <code>pub fn Bed::new(project: &amp;Project, size: [i32; 2], below: &amp;dyn Fn(i32, i32) -&gt; Option&lt;i32&gt;) -&gt; Self</code> &#96;size&#96;: corners from side to side; &#96;below&#96;: as for the brush. · Вызовы и конструкции <code>extend, real, chain, things, Decor, Camp</code>
- [L238](../../../native/hots-map-project/src/sculpt.rs#L238) <code>pub fn Bed::size(&amp;self) -&gt; [i32; 2]</code>
- [L241](../../../native/hots-map-project/src/sculpt.rs#L241) <code>fn Bed::k(&amp;self, x: i32, y: i32) -&gt; Option&lt;usize&gt;</code> Вызовы и конструкции <code>contains, then</code>
- [L244](../../../native/hots-map-project/src/sculpt.rs#L244) <code>fn Bed::net(&amp;self) -&gt; Net</code>
- [L248](../../../native/hots-map-project/src/sculpt.rs#L248) <code>fn Bed::heights(&amp;self) -&gt; Net</code> The heights as they were, in cells. Where the map has none: as its floor. · Вызовы и конструкции <code>net, map_or, height</code>
- [L252](../../../native/hots-map-project/src/sculpt.rs#L252) <code>fn Bed::sides(&amp;self, [x, y]: [f64; 2], band: f64) -&gt; ([f64; 2], [f64; 2])</code> How much of a place&#x27;s own number counts there, and how much of the other side&#x27;s: together they are the same on both sides without a seam. · Вызовы и конструкции <code>real, let, max, smooth</code>
- [L266](../../../native/hots-map-project/src/sculpt.rs#L266) <code>fn Bed::even(&amp;self, place: [f64; 2], band: f64, how: impl Fn([f64; 2]) -&gt; f64) -&gt; f64</code> Вызовы и конструкции <code>let, sides, how</code>
- [L271](../../../native/hots-map-project/src/sculpt.rs#L271) <code>fn Bed::noise(&amp;self, rolling: &amp;Rolling) -&gt; Net</code> The map of noise itself, 0 to 1 at every corner. · Вызовы и конструкции <code>max, wrapping_mul, net, even, clamp, sort_by</code>
- [L284](../../../native/hots-map-project/src/sculpt.rs#L284) <code>pub fn Bed::picture(&amp;self, rolling: &amp;Rolling, wide: usize) -&gt; ([usize; 2], Vec&lt;u8&gt;)</code> ... as a picture, white where it is high; its first row is the upper one. · Вызовы и конструкции <code>noise, round, max</code>
- [L292](../../../native/hots-map-project/src/sculpt.rs#L292) <code>pub fn Bed::sculpt(&amp;self, sculpt: &amp;Sculpt, layer: &amp;(dyn Fn([i32; 2], usize) -&gt; Option&lt;u8&gt; + Sync)) -&gt; (Relief, Paint)</code> The hand&#x27;s work with all of it in it. &#96;layer&#96;: which of its eight the set of a block has for each of the layers; none: that is not the map, or it has none. · Вызовы и конструкции <code>heights, net, noise, iter_mut, enumerate, clamp</code>
- [L324](../../../native/hots-map-project/src/sculpt.rs#L324) <code>fn Bed::is_sheer(&amp;self, net: &amp;Net, k: usize) -&gt; bool</code> Вызовы и конструкции <code>let, flat_map, filter_map, any, abs, is_wall</code>
- [L329](../../../native/hots-map-project/src/sculpt.rs#L329) <code>fn Bed::is_wall(&amp;self, a: usize, b: usize) -&gt; bool</code> By the ground below alone: what the hand has raised may be washed. · Вызовы и конструкции <code>zip, is_some_and, abs</code>
- [L332](../../../native/hots-map-project/src/sculpt.rs#L332) <code>fn Bed::lay(&amp;self, relief: &amp;mut Relief, was: &amp;Net, now: &amp;Net)</code> Вызовы и конструкции <code>enumerate, let, round, height, set_height, clamp</code>
- [L344](../../../native/hots-map-project/src/sculpt.rs#L344) <code>fn Bed::total(&amp;self, relief: &amp;Relief) -&gt; Net</code> Вызовы и конструкции <code>net, map_or, height</code>
- [L348](../../../native/hots-map-project/src/sculpt.rs#L348) <code>fn Bed::shut(&amp;self, relief: &amp;mut Relief, was: &amp;Net, most: f64)</code> Only what this has made steep: the game&#x27;s own cliffs say themselves who goes there. · Вызовы и конструкции <code>total, any, is_none, pass, tilt, set_pass</code>
- [L368](../../../native/hots-map-project/src/sculpt.rs#L368) <code>fn Bed::dress(&amp;self, relief: &amp;Relief, sculpt: &amp;Sculpt, layer: &amp;(dyn Fn([i32; 2], usize) -&gt; Option&lt;u8&gt; + Sync)) -&gt; Paint</code> Вызовы и конструкции <code>total, net, hypot, ring, wrapping_mul, max</code>
- [L451](../../../native/hots-map-project/src/sculpt.rs#L451) <code>fn tilt([a, b, c, d]: [f64; 4]) -&gt; f64</code> How far up a cell goes for one cell of way. · Вызовы и конструкции <code>hypot</code>
- [L457](../../../native/hots-map-project/src/sculpt.rs#L457) <code>pub(crate) fn wash(net: &amp;mut Net, may: &amp;[f64], much: f64, salt: u64)</code> Rain: all of it runs off to the sides of the net, brooks meet, and the more water goes over a place, the deeper it is cut. What has no way out fills up until it has one. &#96;may&#96;: how much of that counts at a corner. · Вызовы и конструкции <code>all, let, filter_map, contains, then, round</code>
- [L522](../../../native/hots-map-project/src/sculpt.rs#L522) <code>fn Up::partial_cmp(&amp;self, other: &amp;Self) -&gt; Option&lt;Ordering&gt;</code> Вызовы и конструкции <code>cmp</code>
- [L527](../../../native/hots-map-project/src/sculpt.rs#L527) <code>fn Up::cmp(&amp;self, other: &amp;Self) -&gt; Ordering</code> Вызовы и конструкции <code>total_cmp</code>
- [L532](../../../native/hots-map-project/src/sculpt.rs#L532) <code>pub(crate) fn slide(net: &amp;mut Net, may: &amp;[f64], much: f64)</code> What is steeper than ground can lie goes down to the lower neighbours, a part of it each time. · Вызовы и конструкции <code>min, for_each, slide_by</code>
- [L541](../../../native/hots-map-project/src/sculpt.rs#L541) <code>pub(crate) fn slide_once(net: &amp;mut Net, may: &amp;[f64], much: f64)</code> ... once: the brush comes again and again by itself. · Вызовы и конструкции <code>slide_by, clamp</code>
- [L544](../../../native/hots-map-project/src/sculpt.rs#L544) <code>fn slide_by(net: &amp;mut Net, may: &amp;[f64], lies: f64)</code> Вызовы и конструкции <code>filter_map, let, contains, then, then_some, reduce</code>
- [L575](../../../native/hots-map-project/src/sculpt.rs#L575) <code>pub fn Project::sculpted(&amp;mut self, (relief, paint): (Relief, Paint))</code> The hand&#x27;s work is this one while the numbers are being chosen: no step yet.
- [L579](../../../native/hots-map-project/src/sculpt.rs#L579) <code>pub fn Project::settled(&amp;mut self, (relief, paint): &amp;(Relief, Paint), name: &amp;str) -&gt; bool</code> All that has become of the hand&#x27;s work since it was so is one step. False: nothing has. · Вызовы и конструкции <code>let, patches, dyes, is_empty, named</code>
- [L589](../../../native/hots-map-project/src/sculpt.rs#L589) <code>pub(crate) fn mixed(all: impl Iterator&lt;Item = (i32, f64)&gt;) -&gt; Option&lt;(i32, f64)&gt;</code> Where a shape of the brush is asked for beyond one place: what each of them has there, the stronger ones more. So both sides get the same. · Вызовы и конструкции <code>let, filter, max, then</code>
- [L599](../../../native/hots-map-project/src/sculpt.rs#L599) <code>pub(crate) fn rough([x, y]: [f64; 2], size: f64, seed: u32) -&gt; f64</code> The numbers of a brush that grows hills out of noise: from -1 to 1. · Вызовы и конструкции <code>wrapping_mul, cloud</code>
- [L603](../../../native/hots-map-project/src/sculpt.rs#L603) <code>pub(crate) fn terrace(high: f64, step: f64) -&gt; f64</code> Вызовы и конструкции <code>stepped</code>
- [L607](../../../native/hots-map-project/src/sculpt.rs#L607) <code>pub fn layers_of(layers: &amp;[Layer], names: &amp;[String], sets: &amp;BTreeMap&lt;[i32; 2], usize&gt;) -&gt; impl Fn([i32; 2], usize) -&gt; Option&lt;u8&gt; + Sync</code> The blocks that a map of so many corners has a layer for: by the names each set has. For &#96;Bed::sculpt&#96;. · Вызовы и конструкции <code>chunks, position, is_empty, eq_ignore_ascii_case, copied, flatten</code>

## [native/hots-map-project/src/stand.rs](../../../native/hots-map-project/src/stand.rs)

What the engine has to do after an edit, and which of its units is which thing of the map: the engine&#x27;s numbers change with every opening.

Типы и модули <code>Wish, Stand</code>

- [L21](../../../native/hots-map-project/src/stand.rs#L21) <code>pub fn wishes(changes: &amp;[Change]) -&gt; Vec&lt;Wish&gt;</code> Taken away first: a hero that comes takes his player&#x27;s place. · Вызовы и конструкции <code>let, Remove, Make, Hero, extend</code>
- [L72](../../../native/hots-map-project/src/stand.rs#L72) <code>pub fn Stand::unit(&amp;self, id: Id) -&gt; Option&lt;u32&gt;</code> Вызовы и конструкции <code>copied</code>
- [L75](../../../native/hots-map-project/src/stand.rs#L75) <code>pub fn Stand::thing(&amp;self, unit: u32) -&gt; Option&lt;Id&gt;</code> Вызовы и конструкции <code>copied</code>
- [L78](../../../native/hots-map-project/src/stand.rs#L78) <code>pub fn Stand::coming(&amp;self) -&gt; usize</code>
- [L81](../../../native/hots-map-project/src/stand.rs#L81) <code>pub fn Stand::waits_for(&amp;self, id: Id) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L84](../../../native/hots-map-project/src/stand.rs#L84) <code>pub fn Stand::asked(&amp;mut self, id: Id, thing: &amp;Thing)</code> Вызовы и конструкции <code>forget, is_unit, name</code>
- [L91](../../../native/hots-map-project/src/stand.rs#L91) <code>pub fn Stand::forget(&amp;mut self, id: Id)</code> Вызовы и конструкции <code>retain, remove</code>
- [L98](../../../native/hots-map-project/src/stand.rs#L98) <code>pub fn Stand::made(&amp;mut self, unit: u32, name: &amp;str, player: u8, at: At) -&gt; Option&lt;Id&gt;</code> The engine has made this unit. A hero comes some loops after what was asked for later, so not the order but what it is tells which it is. · Вызовы и конструкции <code>minus, pow, filter, min_by_key, far, remove</code>
- [L110](../../../native/hots-map-project/src/stand.rs#L110) <code>pub fn Stand::missing(&amp;self, project: &amp;Project, alive: impl Fn(u32) -&gt; bool) -&gt; Vec&lt;Id&gt;</code> Those the engine did not make, or that a match has broken. A decoration and a camp are no units. · Вызовы и конструкции <code>all_things, filter, is_unit, unit, is_some_and</code>

## [native/hots-map-project/src/story.rs](../../../native/hots-map-project/src/story.rs)

The film before a map is played: what the camera looks at, one picture after another, and what is told meanwhile.

Типы и модули <code>Shot, Seen</code>

- [L25](../../../native/hots-map-project/src/story.rs#L25) <code>fn Shot::default() -&gt; Self</code>
- [L39](../../../native/hots-map-project/src/story.rs#L39) <code>fn Shot::seen(&amp;self) -&gt; Seen</code> Вызовы и конструкции <code>real, degrees</code>
- [L44](../../../native/hots-map-project/src/story.rs#L44) <code>pub fn seen_at(shots: &amp;[Shot], seconds: f64) -&gt; Option&lt;(usize, Seen)&gt;</code> What is seen so many seconds after the beginning, and by which shot; none: the film is over. · Вызовы и конструкции <code>max, enumerate, real, let, seen, rem_euclid</code>
- [L72](../../../native/hots-map-project/src/story.rs#L72) <code>pub fn length(shots: &amp;[Shot]) -&gt; f64</code> Вызовы и конструкции <code>enumerate, real, max, sum</code>

## [native/hots-map-project/src/swatch.rs](../../../native/hots-map-project/src/swatch.rs)

A piece of the map taken as it is, to be put elsewhere: what the hand made of the ground there, the paint, the slopes, the roads and areas that

Типы и модули <code>Takes, Spin, Swatch, Laid</code>

- [L29](../../../native/hots-map-project/src/swatch.rs#L29) <code>fn Takes::default() -&gt; Self</code>
- [L43](../../../native/hots-map-project/src/swatch.rs#L43) <code>fn Spin::place(self, [x, y]: [i32; 2], [wide, high]: [i32; 2]) -&gt; [i32; 2]</code> A place of a field of so many, counted from 0.
- [L51](../../../native/hots-map-project/src/swatch.rs#L51) <code>fn Spin::at(self, at: At) -&gt; At</code> About the middle. · Вызовы и конструкции <code>around, place</code>
- [L76](../../../native/hots-map-project/src/swatch.rs#L76) <code>pub fn frame(from: At, to: At) -&gt; [i32; 4]</code> The cells between two places, onto the cliffs&#x27; cells and no more than the largest piece: left, bottom, wide, high. · Вызовы и конструкции <code>let, min, div_euclid, max, clamp, one</code>
- [L84](../../../native/hots-map-project/src/swatch.rs#L84) <code>fn field([wide, high]: [i32; 2]) -&gt; impl Iterator&lt;Item = [i32; 2]&gt;</code> Вызовы и конструкции <code>flat_map</code>
- [L87](../../../native/hots-map-project/src/swatch.rs#L87) <code>fn middle([x, y]: [i32; 2], [wide, high]: [i32; 2]) -&gt; At</code> Вызовы и конструкции <code>raw</code>
- [L92](../../../native/hots-map-project/src/swatch.rs#L92) <code>pub fn Swatch::of(project: &amp;Project, [left, bottom, wide, high]: [i32; 4], names: &amp;[String], sets: Sets) -&gt; Self</code> &#96;names&#96;: the map&#x27;s textures, eight for each of its sets. · Вызовы и конструкции <code>let, middle, relief, contains, things, filter</code>
- [L118](../../../native/hots-map-project/src/swatch.rs#L118) <code>pub fn Swatch::size(&amp;self) -&gt; [i32; 2]</code>
- [L122](../../../native/hots-map-project/src/swatch.rs#L122) <code>pub fn Swatch::holds(&amp;self) -&gt; [usize; 3]</code> How many things, lines and areas are in it.
- [L126](../../../native/hots-map-project/src/swatch.rs#L126) <code>pub fn Swatch::things(&amp;self, corner: [i32; 2]) -&gt; Vec&lt;crate::Thing&gt;</code> The things as they would stand when its lower left corner lies there. · Вызовы и конструкции <code>middle</code>
- [L130](../../../native/hots-map-project/src/swatch.rs#L130) <code>pub fn Swatch::corner(&amp;self, at: At) -&gt; [i32; 2]</code> Where its lower left corner lies when its middle is held there. · Вызовы и конструкции <code>div_euclid, one</code>
- [L134](../../../native/hots-map-project/src/swatch.rs#L134) <code>pub fn Swatch::spin(&amp;mut self, kinds: &amp;Kinds, how: Spin)</code> Вызовы и конструкции <code>iter_mut, for_each, place, filter_map, moved, flat_map</code>
- [L166](../../../native/hots-map-project/src/swatch.rs#L166) <code>pub fn Project::lay(&amp;mut self, kinds: &amp;Kinds, piece: &amp;Swatch, [left, bottom]: [i32; 2], takes: Takes, names: &amp;[String], sets: Sets, below: Below) -&gt; Laid</code> The piece with its lower left corner there, and the same on the other side when the sides are the same. One step. · Вызовы и конструкции <code>let, place, raw, div_euclid, then_some, into_iter</code>

## [native/hots-map-project/src/template.rs](../../../native/hots-map-project/src/template.rs)

What areas are begun with: a sort (forest, swamp, village) out of a family of the game&#x27;s own things (gardens, docks, desert). The outline, the

Типы и модули <code>Kinds, Family, Sort</code>

- [L121](../../../native/hots-map-project/src/template.rs#L121) <code>pub fn Family::of(key: &amp;str) -&gt; &amp;&#x27;static Self</code> Вызовы и конструкции <code>find, unwrap_or</code>
- [L125](../../../native/hots-map-project/src/template.rs#L125) <code>pub fn Family::texture(&amp;self, stuff: Stuff) -&gt; &amp;&#x27;static str</code> The texture of its ground for a paint&#x27;s stuff.
- [L137](../../../native/hots-map-project/src/template.rs#L137) <code>pub fn Family::stuffs(&amp;self) -&gt; [(&amp;&#x27;static str, &amp;&#x27;static [&amp;&#x27;static str]); 7]</code> What the client falls back to where the map&#x27;s own list has not the texture itself: of what each is made, as the game&#x27;s data has it.
- [L144](../../../native/hots-map-project/src/template.rs#L144) <code>pub fn Family::dress(&amp;self) -&gt; Vec&lt;Layer&gt;</code> What its open ground looks like: grass and bare earth in spots, wet hollows, rock where it is steep, stones on what stands high. · Вызовы и конструкции <code>dedup_by</code>
- [L157](../../../native/hots-map-project/src/template.rs#L157) <code>pub(crate) fn Family::look(&amp;self, name: &amp;str) -&gt; (f64, [u8; 3])</code> How large a thing of it is from above, and its color there. · Вызовы и конструкции <code>any, contains, dark</code>
- [L175](../../../native/hots-map-project/src/template.rs#L175) <code>pub(crate) fn Family::shore(&amp;self) -&gt; &amp;&#x27;static str</code>
- [L178](../../../native/hots-map-project/src/template.rs#L178) <code>pub(crate) fn Family::way(&amp;self) -&gt; &amp;&#x27;static str</code>
- [L238](../../../native/hots-map-project/src/template.rs#L238) <code>pub fn Sort::of(key: &amp;str) -&gt; Option&lt;Self&gt;</code> Вызовы и конструкции <code>find</code>
- [L241](../../../native/hots-map-project/src/template.rs#L241) <code>pub fn Sort::key(self) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>find, map_or</code>
- [L244](../../../native/hots-map-project/src/template.rs#L244) <code>pub fn Sort::label(self) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>find, map_or</code>
- [L249](../../../native/hots-map-project/src/template.rs#L249) <code>fn seeds(kinds: Kinds) -&gt; Vec&lt;Seed&gt;</code> Вызовы и конструкции <code>flat_map</code>
- [L252](../../../native/hots-map-project/src/template.rs#L252) <code>fn grows(kinds: Kinds, every: f64, share: f64, clumps: f64, zone: Zone) -&gt; Growth</code> Вызовы и конструкции <code>seeds</code>
- [L255](../../../native/hots-map-project/src/template.rs#L255) <code>fn tint(texture: &amp;str, share: f64, size: f64, zone: Zone) -&gt; Tint</code>
- [L259](../../../native/hots-map-project/src/template.rs#L259) <code>fn stands(kinds: Kinds, order: Order, every: f64, aisle: f64, share: f64, zone: Zone) -&gt; Growth</code> The same in an order: rows, or rings, so far from each other. · Вызовы и конструкции <code>Fixed, grows</code>
- [L262](../../../native/hots-map-project/src/template.rs#L262) <code>fn lies(texture: &amp;str, grain: GrainForm, share: f64, size: f64, zone: Zone) -&gt; Tint</code> Вызовы и конструкции <code>tint</code>
- [L271](../../../native/hots-map-project/src/template.rs#L271) <code>pub fn area(sort: Sort, family: &amp;Family) -&gt; Area</code> An area of that sort without an outline: &#96;Area::round&#96;, or points, give it one. · Вызовы и конструкции <code>key, seeds, tint, grows, herds, houses</code>
- [L450](../../../native/hots-map-project/src/template.rs#L450) <code>pub fn again(old: &amp;Area, sort: Sort, family: &amp;Family) -&gt; Area</code> The same area made of another family or as another sort: its outline, its chance and what the map says of it stay. · Вызовы и конструкции <code>area</code>

## [native/hots-map-project/src/town.rs](../../../native/hots-map-project/src/town.rs)

Towns: a fort or a keep with the towers, the gate, the walls and the well around it. The game&#x27;s library gives out by them who has lost what, when

Типы и модули <code>Town, tests</code>

- [L28](../../../native/hots-map-project/src/town.rs#L28) <code>fn far(a: At, b: At) -&gt; f64</code> Вызовы и конструкции <code>minus, real, hypot</code>
- [L33](../../../native/hots-map-project/src/town.rs#L33) <code>fn off(at: At, way: &amp;[At]) -&gt; f64</code> From a place to a way of straight pieces. · Вызовы и конструкции <code>real, windows, let, max, clamp, hypot</code>
- [L45](../../../native/hots-map-project/src/town.rs#L45) <code>pub fn Project::towns(&amp;self) -&gt; Vec&lt;Town&gt;</code> Only a map of one&#x27;s own with lanes has them. · Вызовы и конструкции <code>let, lanes, is_empty, things, filter_map, Unit</code>
- [L79](../../../native/hots-map-project/src/town.rs#L79) <code>fn what_stands_around_a_hall_is_its_town()</code> Вызовы и конструкции <code>let, slug, middle, towns, real, new_line</code>

## [native/hots-map-project/src/view.rs](../../../native/hots-map-project/src/view.rs)

A map from above as a picture, out of the project alone: how a new one will be, before the engine has it.

Типы и модули <code>View</code>

- [L20](../../../native/hots-map-project/src/view.rs#L20) <code>pub fn minimap(project: &amp;mut Project, kinds: &amp;Kinds, textures: &amp;[String; 8], tone: &amp;dyn Fn(&amp;str) -&gt; [u8; 3], cell: usize) -&gt; Option&lt;View&gt;</code> The whole map as its minimap has it, so many pixels to a cell: without what the game marks there itself. · Вызовы и конструкции <code>whole, drawn</code>
- [L25](../../../native/hots-map-project/src/view.rs#L25) <code>pub fn view(project: &amp;mut Project, kinds: &amp;Kinds, textures: &amp;[String; 8], tone: &amp;dyn Fn(&amp;str) -&gt; [u8; 3], wide: usize) -&gt; Option&lt;View&gt;</code> Its floor and its surroundings are of the map&#x27;s own ground (&#96;Project.own&#96;). &#96;textures&#96;: the eight of its set, &#96;tone&#96;: the color of one from far. · Вызовы и конструкции <code>square, drawn</code>
- [L30](../../../native/hots-map-project/src/view.rs#L30) <code>fn drawn(project: &amp;mut Project, kinds: &amp;Kinds, textures: &amp;[String; 8], tone: &amp;dyn Fn(&amp;str) -&gt; [u8; 3], wide: usize, [left, bottom, right, top]: [f64; 4], has_marks: bool) -&gt; Option&lt;View&gt;</code> Вызовы и конструкции <code>from_fn, paint, textures, unwrap_or, whole, contains</code>

## [native/hots-map-project/tests/areas.rs](../../../native/hots-map-project/tests/areas.rs)

Areas, a ground of one&#x27;s own and whole new maps: what they promise to the editor.

- [L4](../../../native/hots-map-project/tests/areas.rs#L4) <code>fn flat() -&gt; impl Fn(i32, i32) -&gt; Option&lt;i32&gt;</code> Вызовы и конструкции <code>contains, then_some</code>
- [L8](../../../native/hots-map-project/tests/areas.rs#L8) <code>fn grown(project: &amp;mut Project) -&gt; Cast</code> Cast and grown, as the client does it. · Вызовы и конструкции <code>let, flat, cast, below, grow, is_covered</code>
- [L14](../../../native/hots-map-project/tests/areas.rs#L14) <code>fn things(project: &amp;Project) -&gt; Vec&lt;(Id, Thing)&gt;</code> Вызовы и конструкции <code>all_things</code>
- [L17](../../../native/hots-map-project/tests/areas.rs#L17) <code>fn forest(at: [f64; 2]) -&gt; Project</code> Вызовы и конструкции <code>area_of, round, new_area</code>
- [L24](../../../native/hots-map-project/tests/areas.rs#L24) <code>fn folder(name: &amp;str) -&gt; std::path::PathBuf</code> Вызовы и конструкции <code>temp_dir, join, remove_dir_all</code>
- [L31](../../../native/hots-map-project/tests/areas.rs#L31) <code>fn the_same_area_grows_the_same()</code> Вызовы и конструкции <code>let, forest, grown, all_things, count, things</code>
- [L44](../../../native/hots-map-project/tests/areas.rs#L44) <code>fn an_area_is_taken_back_and_done_again()</code> Вызовы и конструкции <code>forest, areas, next, remade, grown, things</code>
- [L66](../../../native/hots-map-project/tests/areas.rs#L66) <code>fn the_starts_move_as_one_step()</code> Вызовы и конструкции <code>fresh, bare, as_mut, sided, undo, redo</code>
- [L77](../../../native/hots-map-project/tests/areas.rs#L77) <code>fn a_new_map_is_kept_and_opened()</code> Вызовы и конструкции <code>fresh, grown, folder, save, open, areas</code>
- [L90](../../../native/hots-map-project/tests/areas.rs#L90) <code>fn a_ground_is_all_in_its_name()</code> Вызовы и конструкции <code>of_slug, slug, let, whole, square</code>
- [L106](../../../native/hots-map-project/tests/areas.rs#L106) <code>fn any_new_map_can_be_played()</code> Whatever is wished for: the ways lead from core to core, nothing blocks them, and the engine can bear what grows. · Вызовы и конструкции <code>scope, into_iter, enumerate, spawn, with_family, fresh</code>
- [L137](../../../native/hots-map-project/tests/areas.rs#L137) <code>fn walls_stand_the_same_on_both_sides_and_nothing_grows_on_them()</code> Вызовы и конструкции <code>to_vec, area_of, new_area, grown, cells, filter</code>
- [L166](../../../native/hots-map-project/tests/areas.rs#L166) <code>fn an_area_of_ones_own_is_kept_without_its_place_and_laid_over_another_outline()</code> Вызовы и конструкции <code>temp_dir, join, area_of, round, save, all_in</code>
- [L184](../../../native/hots-map-project/tests/areas.rs#L184) <code>fn nothing_grows_over_a_pit_without_a_floor()</code> Вызовы и конструкции <code>new_area, area_of, round, of_slug, from_fn, view</code>
- [L197](../../../native/hots-map-project/tests/areas.rs#L197) <code>fn a_plateau_has_its_ways_up_on_both_sides()</code> Вызовы и конструкции <code>area_of, round, new_area, grown, ramps, contains</code>
- [L229](../../../native/hots-map-project/tests/areas.rs#L229) <code>fn a_slope_of_the_hand_is_kept_undone_and_waits_for_its_cliff()</code> Вызовы и конструкции <code>folder, let, flat, relief, dab, Cliff</code>
- [L262](../../../native/hots-map-project/tests/areas.rs#L262) <code>fn every_sort_of_area_grows_something_and_stays_the_same()</code> Вызовы и конструкции <code>into_iter, enumerate, now, new_area, area_of, round</code>
- [L285](../../../native/hots-map-project/tests/areas.rs#L285) <code>fn a_maze_can_be_walked_from_one_way_out_to_the_other()</code> Вызовы и конструкции <code>new_area, area_of, round, grown, all_things, filter</code>
- [L318](../../../native/hots-map-project/tests/areas.rs#L318) <code>fn fruit_hangs_in_the_crown_of_a_tree()</code> Вызовы и конструкции <code>new_area, area_of, round, grown, all_things, filter</code>

## [native/hots-map-project/tests/check.rs](../../../native/hots-map-project/tests/check.rs)

What the check of a map finds, and what it leaves alone.

- [L5](../../../native/hots-map-project/tests/check.rs#L5) <code>fn found(project: &amp;Project, wall: Option&lt;f64&gt;) -&gt; Vec&lt;Finding&gt;</code> A ground of 100 x 68 with a wall from top to bottom at x = &#96;wall&#96;, open where &#96;gap&#96; says. · Вызовы и конструкции <code>square, real, is_none_or, abs, then, hypot</code>
- [L14](../../../native/hots-map-project/tests/check.rs#L14) <code>fn plain() -&gt; Project</code> Вызовы и конструкции <code>slug, middle, new_line, to_vec, put, hero</code>
- [L23](../../../native/hots-map-project/tests/check.rs#L23) <code>fn has(found: &amp;[Finding], words: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>any, contains</code>
- [L28](../../../native/hots-map-project/tests/check.rs#L28) <code>fn a_whole_map_has_nothing_wrong()</code> Вызовы и конструкции <code>found, plain</code>
- [L32](../../../native/hots-map-project/tests/check.rs#L32) <code>fn a_wall_between_the_sides_is_the_gravest()</code> Вызовы и конструкции <code>plain, put, camp, plus, found, real</code>
- [L43](../../../native/hots-map-project/tests/check.rs#L43) <code>fn who_is_nearer_is_said_unless_the_other_has_the_same()</code> Вызовы и конструкции <code>plain, camp, plus, put, has, found</code>
- [L53](../../../native/hots-map-project/tests/check.rs#L53) <code>fn what_stands_wrong_is_found()</code> Вызовы и конструкции <code>plain, unit, plus, put, tower, found</code>
- [L65](../../../native/hots-map-project/tests/check.rs#L65) <code>fn rules_that_lead_nowhere_are_found()</code> Вызовы и конструкции <code>plain, rule, found, has</code>
- [L81](../../../native/hots-map-project/tests/check.rs#L81) <code>fn more_than_the_game_holds_is_told()</code> Вызовы и конструкции <code>plain, camp, plus, put, has, found</code>
- [L89](../../../native/hots-map-project/tests/check.rs#L89) <code>fn what_a_map_has_beside_its_things_is_kept()</code> Вызовы и конструкции <code>plain, Fixed, unpacked, packed, places, view_bounds</code>

## [native/hots-map-project/tests/clips.rs](../../../native/hots-map-project/tests/clips.rs)

A group with its rules goes to another place of the map, and back into a file.

- [L5](../../../native/hots-map-project/tests/clips.rs#L5) <code>fn a_groups_rules_go_with_it()</code> Вызовы и конструкции <code>let, put, unit, rule, from_str, to_string</code>

## [native/hots-map-project/tests/duty.rs](../../../native/hots-map-project/tests/duty.rs)

What the units of a map do when it is played.

- [L4](../../../native/hots-map-project/tests/duty.rs#L4) <code>fn map() -&gt; (Project, Kinds)</code>
- [L9](../../../native/hots-map-project/tests/duty.rs#L9) <code>fn way() -&gt; Vec&lt;At&gt;</code>
- [L14](../../../native/hots-map-project/tests/duty.rs#L14) <code>fn a_way_goes_the_other_way_on_the_other_side_and_with_its_unit()</code> Вызовы и конструкции <code>let, put, unit, change, way, places</code>
- [L31](../../../native/hots-map-project/tests/duty.rs#L31) <code>fn each_habit_goes_its_own_way()</code> Вызовы и конструкции <code>way, let, next, steps</code>
- [L49](../../../native/hots-map-project/tests/duty.rs#L49) <code>fn the_ones_of_a_group_do_not_stand_in_each_other()</code> Вызовы и конструкции <code>stands, real, enumerate, all, hypot</code>

## [native/hots-map-project/tests/kinds.rs](../../../native/hots-map-project/tests/kinds.rs)

The rule for gates and walls against the game&#x27;s own data, where it has been taken out of the installation (.codex-local, not in the project).

- [L5](../../../native/hots-map-project/tests/kinds.rs#L5) <code>fn data() -&gt; Option&lt;Vec&lt;Kind&gt;&gt;</code> Вызовы и конструкции <code>join, read_to_string, let, text, parse, root_element</code>
- [L22](../../../native/hots-map-project/tests/kinds.rs#L22) <code>fn shape(ground: impl Iterator&lt;Item = [i32; 2]&gt;) -&gt; Vec&lt;[i32; 2]&gt;</code> Вызовы и конструкции <code>min, iter_mut, for_each, sort</code>
- [L31](../../../native/hots-map-project/tests/kinds.rs#L31) <code>fn a_brother_lies_as_the_mirrored_one_would()</code> Вызовы и конструкции <code>data, filter, starts_with, contains, let, turned</code>
- [L56](../../../native/hots-map-project/tests/kinds.rs#L56) <code>fn a_wall_goes_round_in_24_steps()</code> Вызовы и конструкции <code>data, let, turned, contains, step, copied</code>
- [L76](../../../native/hots-map-project/tests/kinds.rs#L76) <code>fn a_new_one_stands_as_the_engine_puts_it()</code> What the engine of 98785 made of &#96;unit KIND 11 X Y&#96; with the match standing still (.codex-local/port/try/me2.txt): the place and the facing. · Вызовы и конструкции <code>data, seat, degrees, rem_euclid, abs</code>
- [L94](../../../native/hots-map-project/tests/kinds.rs#L94) <code>fn a_belt_that_is_turned_carries_another_way()</code> Вызовы и конструкции <code>turned, mirrored, step, into_iter</code>

## [native/hots-map-project/tests/lines.rs](../../../native/hots-map-project/tests/lines.rs)

Roads and rivers over the ground: what lay under one comes back when it goes, both sides are alike, the way back, the file. Strewn things and prefabs.

- [L6](../../../native/hots-map-project/tests/lines.rs#L6) <code>fn below(x: i32, y: i32) -&gt; Option&lt;i32&gt;</code> Вызовы и конструкции <code>contains, then_some</code>
- [L10](../../../native/hots-map-project/tests/lines.rs#L10) <code>fn sets([x, y]: [i32; 2]) -&gt; Option&lt;usize&gt;</code> The highest row of blocks has another set, and there is no road in it. · Вызовы и конструкции <code>contains, then_some</code>
- [L13](../../../native/hots-map-project/tests/lines.rs#L13) <code>fn layer(set: usize, name: &amp;str) -&gt; Option&lt;u8&gt;</code> Вызовы и конструкции <code>position, filter</code>
- [L17](../../../native/hots-map-project/tests/lines.rs#L17) <code>fn level(x: i32, y: i32) -&gt; Option&lt;u8&gt;</code> Вызовы и конструкции <code>below</code>
- [L21](../../../native/hots-map-project/tests/lines.rs#L21) <code>fn map(symmetry: Symmetry) -&gt; Project</code>
- [L26](../../../native/hots-map-project/tests/lines.rs#L26) <code>fn line(course: Course, points: &amp;[(f64, f64)], symmetry: Symmetry) -&gt; Line</code>
- [L31](../../../native/hots-map-project/tests/lines.rs#L31) <code>fn add(map: &amp;mut Project, line: Line) -&gt; Id</code> Вызовы и конструкции <code>new_line, bent</code>
- [L37](../../../native/hots-map-project/tests/lines.rs#L37) <code>fn worked(symmetry: Symmetry) -&gt; Project</code> The hand&#x27;s work under the lines: a hill and a patch of paint. · Вызовы и конструкции <code>relief, dab, Raise, stroked, paint, draw</code>
- [L47](../../../native/hots-map-project/tests/lines.rs#L47) <code>fn cast(map: &amp;Project) -&gt; Cast</code> Вызовы и конструкции <code>cast</code>
- [L52](../../../native/hots-map-project/tests/lines.rs#L52) <code>fn a_road_moved_away_gives_back_what_lay_under_it()</code> Вызовы и конструкции <code>worked, cast, relief, paint, add, line</code>
- [L89](../../../native/hots-map-project/tests/lines.rs#L89) <code>fn both_sides_are_alike()</code> Вызовы и конструкции <code>into_iter, skip, worked, add, line, sets</code>
- [L118](../../../native/hots-map-project/tests/lines.rs#L118) <code>fn a_river_has_a_bed_banks_water_and_a_ford_where_a_road_crosses_it()</code> Вызовы и конструкции <code>line, add, cast, height, abs, pass</code>
- [L156](../../../native/hots-map-project/tests/lines.rs#L156) <code>fn the_file_keeps_the_lines_and_a_line_is_found_under_the_pointer()</code> Вызовы и конструкции <code>worked, line, add, cloned, bend, bent</code>
- [L182](../../../native/hots-map-project/tests/lines.rs#L182) <code>fn strewn_things_keep_apart_and_a_stroke_is_one_step()</code> Вызовы и конструкции <code>Chance, history, done, things, real, strew</code>
- [L214](../../../native/hots-map-project/tests/lines.rs#L214) <code>fn prefabs_lie_in_a_folder_and_none_takes_the_place_of_another()</code> Вызовы и конструкции <code>temp_dir, join, decor, Fixed, one, let</code>
- [L228](../../../native/hots-map-project/tests/lines.rs#L228) <code>fn a_baked_road_looks_the_same_and_can_be_painted_over()</code> Вызовы и конструкции <code>worked, add, line, let, cast, alone</code>

## [native/hots-map-project/tests/paint.rs](../../../native/hots-map-project/tests/paint.rs)

The paint over the ground: alike on both sides, never more than whole, the way back, the file.

- [L6](../../../native/hots-map-project/tests/paint.rs#L6) <code>fn sets([x, y]: [i32; 2]) -&gt; Option&lt;usize&gt;</code> Five blocks by five; the uppermost row has another set. · Вызовы и конструкции <code>contains, then_some</code>
- [L9](../../../native/hots-map-project/tests/paint.rs#L9) <code>fn plain(at: [i32; 2]) -&gt; Option&lt;usize&gt;</code> Вызовы и конструкции <code>sets</code>
- [L12](../../../native/hots-map-project/tests/paint.rs#L12) <code>fn map(symmetry: Symmetry) -&gt; Project</code>
- [L17](../../../native/hots-map-project/tests/paint.rs#L17) <code>fn pencil(does: Dyes, radius: f64, soft: i32, force: i32) -&gt; Pencil</code>
- [L20](../../../native/hots-map-project/tests/paint.rs#L20) <code>fn put(layer: u8) -&gt; Dyes</code> Вызовы и конструкции <code>Put</code>
- [L23](../../../native/hots-map-project/tests/paint.rs#L23) <code>fn once(map: &amp;mut Project, pencil: Pencil, shape: Shape, sets: Sets) -&gt; bool</code> Вызовы и конструкции <code>paint, draw, drawn</code>
- [L30](../../../native/hots-map-project/tests/paint.rs#L30) <code>fn both_sides_are_alike_a_point_is_whole_and_every_stroke_goes_back()</code> Вызовы и конструкции <code>put, Way, Area, Soften, paint, once</code>
- [L68](../../../native/hots-map-project/tests/paint.rs#L68) <code>fn a_stroke_covers_once_however_often_it_goes_over_a_place()</code> Вызовы и конструкции <code>let, pencil, put, paint, draw, Way</code>
- [L89](../../../native/hots-map-project/tests/paint.rs#L89) <code>fn a_block_whose_set_has_not_the_texture_stays_and_nothing_goes_off_the_map()</code> Вызовы и конструкции <code>Area, once, pencil, Put, paint, coats</code>
- [L112](../../../native/hots-map-project/tests/paint.rs#L112) <code>fn the_paint_is_written_down_and_read_again_with_its_history()</code> Вызовы и конструкции <code>temp_dir, join, Way, once, pencil, put</code>
- [L138](../../../native/hots-map-project/tests/paint.rs#L138) <code>fn a_mix_is_alike_on_both_sides_and_lies_the_same_however_it_is_drawn()</code> Вызовы и конструкции <code>is_empty, filter, count, enumerate, Mix, let</code>

## [native/hots-map-project/tests/project.rs](../../../native/hots-map-project/tests/project.rs)

The model: a hundred edits by chance and the way back, pairs, files, and an engine that only does what it is told and still has the same map.

Типы и модули <code>Chance, Engine</code>

- [L7](../../../native/hots-map-project/tests/project.rs#L7) <code>fn Chance::next(&amp;mut self, below: usize) -&gt; usize</code> Вызовы и конструкции <code>max</code>
- [L13](../../../native/hots-map-project/tests/project.rs#L13) <code>fn Chance::at(&amp;mut self) -&gt; At</code> Вызовы и конструкции <code>next</code>
- [L18](../../../native/hots-map-project/tests/project.rs#L18) <code>fn kinds() -&gt; Kinds</code> Walls in 24 directions and gates in 8, with grounds of a shape that has no symmetry of its own. · Вызовы и конструкции <code>let, to_radians, sin_cos, round, ground, enumerate</code>
- [L32](../../../native/hots-map-project/tests/project.rs#L32) <code>fn Engine::hear(&amp;mut self, changes: &amp;[Change])</code> Вызовы и конструкции <code>wishes, Remove, remove, is_some, Make, Hero</code>
- [L59](../../../native/hots-map-project/tests/project.rs#L59) <code>fn Engine::has(&amp;self, project: &amp;Project) -&gt; bool</code> The pairs are not the engine&#x27;s business. · Вызовы и конструкции <code>things, count, all, is_some_and, plain</code>
- [L64](../../../native/hots-map-project/tests/project.rs#L64) <code>fn sound(project: &amp;Project)</code> Вызовы и конструкции <code>things, expect, place, name, other_side, filter</code>
- [L80](../../../native/hots-map-project/tests/project.rs#L80) <code>fn some(chance: &amp;mut Chance, project: &amp;Project) -&gt; Vec&lt;Id&gt;</code> Вызовы и конструкции <code>things, next, filter_map, copied</code>
- [L84](../../../native/hots-map-project/tests/project.rs#L84) <code>fn edit(chance: &amp;mut Chance, project: &amp;mut Project, kinds: &amp;Kinds, engine: &amp;mut Engine)</code> Вызовы и конструкции <code>some, next, let, place, hero, unit</code>
- [L137](../../../native/hots-map-project/tests/project.rs#L137) <code>fn a_hundred_edits_and_back()</code> Вызовы и конструкции <code>kinds, Chance, let, things, history, done</code>
- [L175](../../../native/hots-map-project/tests/project.rs#L175) <code>fn saved_and_opened_it_is_the_same()</code> Вызовы и конструкции <code>kinds, temp_dir, join, let, Chance, edit</code>
- [L216](../../../native/hots-map-project/tests/project.rs#L216) <code>fn the_other_side_follows()</code> Вызовы и конструкции <code>kinds, put, unit, name, shift, undo</code>
- [L248](../../../native/hots-map-project/tests/project.rs#L248) <code>fn a_camp_turns_with_its_posts()</code> Вызовы и конструкции <code>let, real, zip, all, abs, posts</code>
- [L271](../../../native/hots-map-project/tests/project.rs#L271) <code>fn the_grid_catches()</code> Вызовы и конструкции <code>place, angle, let, in_line</code>
- [L281](../../../native/hots-map-project/tests/project.rs#L281) <code>fn a_wall_of_barriers_has_no_gap_and_no_overlap()</code> Вызовы и конструкции <code>row, is_empty, last, real, abs, windows</code>
- [L298](../../../native/hots-map-project/tests/project.rs#L298) <code>fn the_engines_units_are_found_again()</code> Вызовы и конструкции <code>kinds, unit, put, tower, for_each, asked</code>

## [native/hots-map-project/tests/relief.rs](../../../native/hots-map-project/tests/relief.rs)

The ground: every brush alike on both sides, a step with its shut side, the way back, the file.

- [L6](../../../native/hots-map-project/tests/relief.rs#L6) <code>fn below(x: i32, y: i32) -&gt; Option&lt;i32&gt;</code> A ground that is not flat and is the same on both sides, 8 cells high. · Вызовы и конструкции <code>contains, then, abs</code>
- [L9](../../../native/hots-map-project/tests/relief.rs#L9) <code>fn flat(x: i32, y: i32) -&gt; Option&lt;i32&gt;</code> Вызовы и конструкции <code>below</code>
- [L12](../../../native/hots-map-project/tests/relief.rs#L12) <code>fn map(symmetry: Symmetry) -&gt; Project</code>
- [L17](../../../native/hots-map-project/tests/relief.rs#L17) <code>fn brush(does: Does, radius: f64, soft: i32) -&gt; Brush</code>
- [L20](../../../native/hots-map-project/tests/relief.rs#L20) <code>fn total(map: &amp;Project, below: Below, x: i32, y: i32) -&gt; i32</code> Вызовы и конструкции <code>below, relief, height</code>
- [L25](../../../native/hots-map-project/tests/relief.rs#L25) <code>fn every_brush_is_the_same_on_both_sides_and_goes_back()</code> Вызовы и конструкции <code>Raise, Smooth, Step, Pass, relief, into_iter</code>
- [L65](../../../native/hots-map-project/tests/relief.rs#L65) <code>fn a_step_is_shut_at_its_side_only_and_a_slope_opens_it()</code> Вызовы и конструкции <code>relief, dab, brush, Step, stroked, total</code>
- [L93](../../../native/hots-map-project/tests/relief.rs#L93) <code>fn the_brush_goes_no_higher_than_the_games_own_maps_and_not_off_the_map()</code> Вызовы и конструкции <code>relief, dab, brush, Raise, total, height</code>
- [L107](../../../native/hots-map-project/tests/relief.rs#L107) <code>fn the_ground_is_written_down_and_read_again_with_its_history()</code> Вызовы и конструкции <code>temp_dir, join, Raise, Step, Pass, into_iter</code>

## [native/hots-map-project/tests/rules.rs](../../../native/hots-map-project/tests/rules.rs)

What happens on a map, and the map in one piece.

Типы и модули <code>Pipe</code>

- [L5](../../../native/hots-map-project/tests/rules.rs#L5) <code>fn rule(id: u32, when: When, wait: f64, again: bool) -&gt; Rule</code>
- [L9](../../../native/hots-map-project/tests/rules.rs#L9) <code>fn run(rules: &amp;[Rule], many: u32, heroes: impl Fn(u32) -&gt; Vec&lt;(u8, [f64; 2])&gt;, life: impl Fn(u32, Id) -&gt; Life) -&gt; Vec&lt;(u32, u32)&gt;</code> The ids that are done at each of the loops. · Вызовы и конструкции <code>step_by, flat_map, let, heroes, life, go_on</code>
- [L21](../../../native/hots-map-project/tests/rules.rs#L21) <code>fn rules_go_by_the_clock_and_after_each_other()</code> Вызовы и конструкции <code>rule, run</code>
- [L29](../../../native/hots-map-project/tests/rules.rs#L29) <code>fn a_hero_comes_in_dies_and_comes_in_again()</code> Вызовы и конструкции <code>pipe, rule, circle, run</code>
- [L40](../../../native/hots-map-project/tests/rules.rs#L40) <code>fn a_thing_falls_only_after_it_has_lived()</code> Вызовы и конструкции <code>rule, run</code>
- [L57](../../../native/hots-map-project/tests/rules.rs#L57) <code>fn the_end_ends_the_rules()</code> Вызовы и конструкции <code>rule, run, all, any</code>
- [L64](../../../native/hots-map-project/tests/rules.rs#L64) <code>fn a_map_goes_in_one_piece_without_its_history()</code> Вызовы и конструкции <code>let, put, unit, change, packed, expect</code>
- [L83](../../../native/hots-map-project/tests/rules.rs#L83) <code>fn pipe&lt;R&gt;(self, how: impl FnOnce(Self) -&gt; R) -&gt; R</code> Вызовы и конструкции <code>how</code>
- [L89](../../../native/hots-map-project/tests/rules.rs#L89) <code>fn an_altar_across_the_map_takes_the_other_sides_gifts()</code> Вызовы и конструкции <code>let, unit, put, who, rule, things</code>

## [native/hots-map-project/tests/sculpt.rs](../../../native/hots-map-project/tests/sculpt.rs)

The whole ground at once: the same on both sides, what stands there keeps its place, rain takes off and lays down, one step back.

- [L5](../../../native/hots-map-project/tests/sculpt.rs#L5) <code>fn below(x: i32, y: i32) -&gt; Option&lt;i32&gt;</code> Вызовы и конструкции <code>contains, then_some</code>
- [L8](../../../native/hots-map-project/tests/sculpt.rs#L8) <code>fn map(symmetry: Symmetry) -&gt; Project</code>
- [L13](../../../native/hots-map-project/tests/sculpt.rs#L13) <code>fn layers() -&gt; Vec&lt;Layer&gt;</code>
- [L17](../../../native/hots-map-project/tests/sculpt.rs#L17) <code>fn sculpt(make: Make) -&gt; Sculpt</code> Вызовы и конструкции <code>layers</code>
- [L20](../../../native/hots-map-project/tests/sculpt.rs#L20) <code>fn any(_: [i32; 2], k: usize) -&gt; Option&lt;u8&gt;</code>
- [L25](../../../native/hots-map-project/tests/sculpt.rs#L25) <code>fn both_sides_are_the_same_and_it_is_one_step()</code> Вызовы и конструкции <code>into_iter, enumerate, relief, paint, sculpt, sculpted</code>
- [L64](../../../native/hots-map-project/tests/sculpt.rs#L64) <code>fn what_stands_there_keeps_its_ground()</code> Вызовы и конструкции <code>new_line, put, camp, let, sculpt, height</code>
- [L76](../../../native/hots-map-project/tests/sculpt.rs#L76) <code>fn rain_and_slides_make_steep_ground_lie_lower_and_nothing_grows_out_of_it()</code> Вызовы и конструкции <code>sculpt, height, abs, max, fold, min</code>
- [L95](../../../native/hots-map-project/tests/sculpt.rs#L95) <code>fn textures_lie_where_they_were_told_to_and_run_into_each_other()</code> Вызовы и конструкции <code>below, abs, max, sculpt, parts, point</code>
- [L115](../../../native/hots-map-project/tests/sculpt.rs#L115) <code>fn a_texture_goes_only_where_the_block_has_it()</code> Вызовы и конструкции <code>layers, to_vec, layers_of</code>
- [L123](../../../native/hots-map-project/tests/sculpt.rs#L123) <code>fn the_new_brushes_are_the_same_on_both_sides()</code> Вызовы и конструкции <code>below, pow, Wear, Crater, into_iter, enumerate</code>

## [native/hots-map-project/tests/story.rs](../../../native/hots-map-project/tests/story.rs)

The film before a map is played.

- [L4](../../../native/hots-map-project/tests/story.rs#L4) <code>fn shots() -&gt; Vec&lt;Shot&gt;</code>
- [L9](../../../native/hots-map-project/tests/story.rs#L9) <code>fn it_stays_flies_and_cuts()</code> Вызовы и конструкции <code>shots, length, seen_at, rem_euclid, round</code>
- [L22](../../../native/hots-map-project/tests/story.rs#L22) <code>fn it_is_kept_with_the_map()</code> Вызовы и конструкции <code>temp_dir, join, shots, put, unit, save</code>

## [native/hots-map-project/tests/swatch.rs](../../../native/hots-map-project/tests/swatch.rs)

A piece of the map taken and put elsewhere.

- [L4](../../../native/hots-map-project/tests/swatch.rs#L4) <code>fn map(symmetry: Symmetry) -&gt; Project</code> Вызовы и конструкции <code>slug, middle</code>
- [L10](../../../native/hots-map-project/tests/swatch.rs#L10) <code>fn names() -&gt; Vec&lt;String&gt;</code>
- [L14](../../../native/hots-map-project/tests/swatch.rs#L14) <code>fn sets([x, y]: [i32; 2]) -&gt; Option&lt;usize&gt;</code> The right half of the map has the other set. · Вызовы и конструкции <code>contains, then_some</code>
- [L17](../../../native/hots-map-project/tests/swatch.rs#L17) <code>fn below(x: i32, y: i32) -&gt; Option&lt;i32&gt;</code> Вызовы и конструкции <code>contains, then_some</code>
- [L20](../../../native/hots-map-project/tests/swatch.rs#L20) <code>fn made(symmetry: Symmetry) -&gt; Project</code> Вызовы и конструкции <code>relief, dab, Raise, stroked, paint, draw</code>
- [L35](../../../native/hots-map-project/tests/swatch.rs#L35) <code>fn the_ground_the_paint_and_the_things_go_together_and_back_in_one_step()</code> Вызовы и конструкции <code>made, relief, paint, history, done, names</code>
- [L53](../../../native/hots-map-project/tests/swatch.rs#L53) <code>fn four_quarters_are_the_piece_again()</code> Вызовы и конструкции <code>made, names, spin, size, lay, relief</code>
- [L77](../../../native/hots-map-project/tests/swatch.rs#L77) <code>fn the_other_side_gets_the_same()</code> Вызовы и конструкции <code>made, names, lay, place, real, relief</code>
- [L87](../../../native/hots-map-project/tests/swatch.rs#L87) <code>fn a_frame_lies_on_the_cells_of_the_cliffs_and_has_an_end()</code> Вызовы и конструкции <code>frame</code>
