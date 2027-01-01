# События реплея, расчёты метрик и отчёты

[Все разделы](README.md)

## [native/replay-analytics/Cargo.toml](../../../native/replay-analytics/Cargo.toml)

Состав пакета, зависимости и параметры Cargo


## [native/replay-analytics/src/a_macro.rs](../../../native/replay-analytics/src/a_macro.rs)

Контроль карты, лагеря, опыт и эффективность объектов

- [L10](../../../native/replay-analytics/src/a_macro.rs#L10) <code>pub fn tell(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>objective_buildings, soak, camps, idle, waves</code>
- [L18](../../../native/replay-analytics/src/a_macro.rs#L18) <code>fn keeper(c: &amp;Context, team: u8, lane: usize, at: Tick) -&gt; Option&lt;PlayerId&gt;</code> The hero whose lane it is: who of the side took the last globe there before. · Вызовы и конструкции <code>filter, filter_map, max_by_key</code>
- [L21](../../../native/replay-analytics/src/a_macro.rs#L21) <code>fn soak(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, filter, any, keeper, hero, fighting</code>
- [L49](../../../native/replay-analytics/src/a_macro.rs#L49) <code>fn camps(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, named, number, place, text, filter</code>
- [L76](../../../native/replay-analytics/src/a_macro.rs#L76) <code>fn camp(kind: &amp;str) -&gt; String</code> Вызовы и конструкции <code>to_lowercase</code>
- [L79](../../../native/replay-analytics/src/a_macro.rs#L79) <code>fn idle(c: &amp;Context, out: &amp;mut Report)</code> Everything a hero does that is worth something leaves a mark at a loop; a loop without one in the window around it gave nothing. · Вызовы и конструкции <code>filter, into_iter, filter_map, team, of_team, hero</code>
- [L120](../../../native/replay-analytics/src/a_macro.rs#L120) <code>fn waves(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>enumerate, filter, gates, is_empty, let, keys</code>
- [L138](../../../native/replay-analytics/src/a_macro.rs#L138) <code>fn objective_rates( out: &amp;mut Report, total: [f64; 2], counts: [usize; 2], labels: (&amp;&#x27;static str, &amp;&#x27;static str), )</code> Вызовы и конструкции <code>teams, then</code>
- [L159](../../../native/replay-analytics/src/a_macro.rs#L159) <code>fn activations( game: &amp;crate::source::Game, deliveries: &amp;[HashSet&lt;u32&gt;; 2], ) -&gt; ([usize; 2], (&amp;&#x27;static str, &amp;&#x27;static str))</code> Вызовы и конструкции <code>as_str, number, insert, each_ref, any, is_empty</code>
- [L220](../../../native/replay-analytics/src/a_macro.rs#L220) <code>fn objective_buildings(c: &amp;Context, out: &amp;mut Report)</code> Damage actually applied to buildings. A temple&#x27;s weapon can have a neutral owner. Credit it to the opposing side of the struck building. · Вызовы и конструкции <code>named, next, is_some, number, teams, objective_rates</code>

## [native/replay-analytics/src/b_vision.rs](../../../native/replay-analytics/src/b_vision.rs)

B. Who sees what: time out of the enemy&#x27;s sight, deaths from walking into the dark, the sight before an event of the map.

- [L8](../../../native/replay-analytics/src/b_vision.rs#L8) <code>pub fn tell(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>base, gates, end, enumerate, team, unwrap_or</code>

## [native/replay-analytics/src/bin/decisions.rs](../../../native/replay-analytics/src/bin/decisions.rs)

decisions STREAM.hsim --replay FILE.StormReplay --out OUT.jsonl [--number N] : what the ten decided in a match, one line each: the situation as

Типы и модули <code>Goal, Blow, Guard, Ear, Match, Told</code>

- [L46](../../../native/replay-analytics/src/bin/decisions.rs#L46) <code>fn rule(name: &amp;str) -&gt; f32</code> Вызовы и конструкции <code>find, map_or</code>
- [L47](../../../native/replay-analytics/src/bin/decisions.rs#L47) <code>fn r1(v: f32) -&gt; f64</code> Вызовы и конструкции <code>round</code>
- [L48](../../../native/replay-analytics/src/bin/decisions.rs#L48) <code>fn r2(v: f32) -&gt; f64</code> Вызовы и конструкции <code>round</code>
- [L49](../../../native/replay-analytics/src/bin/decisions.rs#L49) <code>fn share(a: f32, b: f32) -&gt; f64</code>
- [L63](../../../native/replay-analytics/src/bin/decisions.rs#L63) <code>fn Ear&lt;&#x27;_&gt;::on_tick_start(&amp;mut self, tick: Tick, world: &amp;WorldState)</code> Вызовы и конструкции <code>on_tick_start</code>
- [L64](../../../native/replay-analytics/src/bin/decisions.rs#L64) <code>fn Ear&lt;&#x27;_&gt;::on_command(&amp;mut self, tick: Tick, player: PlayerId, cmd: &amp;GameCommand)</code> Вызовы и конструкции <code>on_command</code>
- [L65](../../../native/replay-analytics/src/bin/decisions.rs#L65) <code>fn Ear&lt;&#x27;_&gt;::on_damage(&amp;mut self, e: &amp;DamageEvent)</code> Вызовы и конструкции <code>on_damage</code>
- [L66](../../../native/replay-analytics/src/bin/decisions.rs#L66) <code>fn Ear&lt;&#x27;_&gt;::on_heal(&amp;mut self, e: &amp;HealEvent)</code> Вызовы и конструкции <code>on_heal</code>
- [L67](../../../native/replay-analytics/src/bin/decisions.rs#L67) <code>fn Ear&lt;&#x27;_&gt;::on_cc_applied(&amp;mut self, e: &amp;CrowdControlEvent)</code> Вызовы и конструкции <code>on_cc_applied</code>
- [L68](../../../native/replay-analytics/src/bin/decisions.rs#L68) <code>fn Ear&lt;&#x27;_&gt;::on_xp_orb_expired(&amp;mut self, e: &amp;XpExpiredEvent)</code> Вызовы и конструкции <code>on_xp_orb_expired</code>
- [L69](../../../native/replay-analytics/src/bin/decisions.rs#L69) <code>fn Ear&lt;&#x27;_&gt;::on_talent_effect(&amp;mut self, e: &amp;TalentAttributionEvent)</code> Вызовы и конструкции <code>on_talent_effect</code>
- [L70](../../../native/replay-analytics/src/bin/decisions.rs#L70) <code>fn Ear&lt;&#x27;_&gt;::on_tick_end(&amp;mut self, tick: Tick, world: &amp;WorldState)</code> Вызовы и конструкции <code>let, position, first, copied, filter, on_command</code>
- [L97](../../../native/replay-analytics/src/bin/decisions.rs#L97) <code>fn Match&lt;&#x27;a&gt;::has(&amp;self, kind: &amp;str, what: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>is_some_and, has</code>
- [L98](../../../native/replay-analytics/src/bin/decisions.rs#L98) <code>fn Match&lt;&#x27;a&gt;::side(&amp;self, p: PlayerId) -&gt; u8</code> Вызовы и конструкции <code>team, unwrap_or</code>
- [L99](../../../native/replay-analytics/src/bin/decisions.rs#L99) <code>fn Match&lt;&#x27;a&gt;::foes(&amp;self, p: PlayerId) -&gt; impl Iterator&lt;Item = PlayerId&gt; + &#x27;_</code> Вызовы и конструкции <code>of_team, side</code>
- [L100](../../../native/replay-analytics/src/bin/decisions.rs#L100) <code>fn Match&lt;&#x27;a&gt;::clock(&amp;self, t: Tick) -&gt; String</code> Вызовы и конструкции <code>saturating_sub, gates</code>
- [L102](../../../native/replay-analytics/src/bin/decisions.rs#L102) <code>fn Match&lt;&#x27;a&gt;::nearest(&amp;self, p: PlayerId, t: Tick) -&gt; Option&lt;(PlayerId, f32)&gt;</code> The nearest enemy the hero&#x27;s side sees. · Вызовы и конструкции <code>hero, foes, filter, far, min_by, total_cmp</code>
- [L106](../../../native/replay-analytics/src/bin/decisions.rs#L106) <code>fn Match&lt;&#x27;a&gt;::chance(&amp;self, side: u8, t: Tick) -&gt; f64</code> Вызовы и конструкции <code>min, end, chance, features, round</code>
- [L112](../../../native/replay-analytics/src/bin/decisions.rs#L112) <code>fn Match&lt;&#x27;a&gt;::fell(&amp;self, p: PlayerId, after: Tick, until: Tick) -&gt; Option&lt;[f32; 2]&gt;</code> Whether it fell in that time, by the game&#x27;s own word: Leoric, Tyrael and a Viking fall and the stream still shows a living unit. · Вызовы и конструкции <code>deaths, find</code>
- [L113](../../../native/replay-analytics/src/bin/decisions.rs#L113) <code>fn Match&lt;&#x27;a&gt;::towns(&amp;self, side: u8, t: Tick) -&gt; usize</code> Вызовы и конструкции <code>filter, stands, count</code>
- [L114](../../../native/replay-analytics/src/bin/decisions.rs#L114) <code>fn Match&lt;&#x27;a&gt;::goal_at(&amp;self, t: Tick) -&gt; Option&lt;&amp;Goal&gt;</code> Вызовы и конструкции <code>find</code>
- [L116](../../../native/replay-analytics/src/bin/decisions.rs#L116) <code>fn Match&lt;&#x27;a&gt;::ready(&amp;self, p: PlayerId, t: Tick) -&gt; (usize, usize, Option&lt;bool&gt;)</code> Of the abilities on the hero&#x27;s own keys: ready, all; and the ultimate, when it has one. · Вызовы и конструкции <code>let, range, as_str, heroic_ready, heroic, filter</code>
- [L127](../../../native/replay-analytics/src/bin/decisions.rs#L127) <code>fn Match&lt;&#x27;a&gt;::situation(&amp;self, p: PlayerId, t: Tick) -&gt; Value</code> What the hero&#x27;s side could know at that moment. · Вызовы и конструкции <code>let, side, hero, sight, far, of_team</code>
- [L157](../../../native/replay-analytics/src/bin/decisions.rs#L157) <code>fn Match&lt;&#x27;a&gt;::after(&amp;self, side: u8, p: Option&lt;PlayerId&gt;, t: Tick) -&gt; Value</code> What came of it for the side in 10 and 30 seconds; &#96;p&#96;: and for this hero. · Вызовы и конструкции <code>ticks, min, end, deaths, filter, team</code>
- [L169](../../../native/replay-analytics/src/bin/decisions.rs#L169) <code>fn Match&lt;&#x27;a&gt;::line(&amp;self, kind: &amp;str, t: Tick, p: PlayerId, choice: Value) -&gt; Value</code> Вызовы и конструкции <code>clock, side, hero, role, situation, after</code>
- [L173](../../../native/replay-analytics/src/bin/decisions.rs#L173) <code>fn Match&lt;&#x27;a&gt;::blows_in(&amp;self, p: PlayerId, from: Tick, until: Tick) -&gt; impl Iterator&lt;Item = &amp;Blow&gt;</code> Вызовы и конструкции <code>partition_point, take_while</code>
- [L174](../../../native/replay-analytics/src/bin/decisions.rs#L174) <code>fn Match&lt;&#x27;a&gt;::uses_in(&amp;self, p: PlayerId, from: Tick, until: Tick) -&gt; impl Iterator&lt;Item = &amp;Use&gt;</code> Вызовы и конструкции <code>filter, contains, ability, as_str</code>
- [L180](../../../native/replay-analytics/src/bin/decisions.rs#L180) <code>fn Match&lt;&#x27;a&gt;::doing(&amp;self) -&gt; (Vec&lt;Vec&lt;String&gt;&gt;, Vec&lt;Vec&lt;bool&gt;&gt;)</code> ------------------------------------------------------------ what each hero does, second by second The occupation of every hero in every second from the gates on, and whether it was at it in that very second (an occupation also covers the pauses in it, and those are not counted when the way to another begins). · Вызовы и конструкции <code>end, gates, ticks, filter_map, lane, filter</code>
- [L243](../../../native/replay-analytics/src/bin/decisions.rs#L243) <code>fn Match&lt;&#x27;a&gt;::goes(&amp;self, doing: &amp;[Vec&lt;String&gt;], at_it: &amp;[Vec&lt;bool&gt;], out: &amp;mut Vec&lt;Value&gt;)</code> Вызовы и конструкции <code>enumerate, last_mut, let, position, unwrap_or, rposition</code>
- [L269](../../../native/replay-analytics/src/bin/decisions.rs#L269) <code>fn Match&lt;&#x27;a&gt;::meets(&amp;self, out: &amp;mut Vec&lt;Value&gt;)</code> ------------------------------------------------------------ fights · Вызовы и конструкции <code>sight, let, gates, ticks, rule, end</code>
- [L298](../../../native/replay-analytics/src/bin/decisions.rs#L298) <code>fn Match&lt;&#x27;a&gt;::leaves(&amp;self, out: &amp;mut Vec&lt;Value&gt;)</code> Вызовы и конструкции <code>let, ticks, rule, is_some_and, end, hero</code>
- [L326](../../../native/replay-analytics/src/bin/decisions.rs#L326) <code>fn Match&lt;&#x27;a&gt;::did(&amp;self, p: PlayerId, from: Tick, until: Tick) -&gt; Value</code> What the hero did against it between two loops: the buttons, the first step away, who healed it. · Вызовы и конструкции <code>blows_in, saturating_sub, ticks, filter, hero, fold</code>
- [L341](../../../native/replay-analytics/src/bin/decisions.rs#L341) <code>fn Match&lt;&#x27;a&gt;::dangers(&amp;self, out: &amp;mut Vec&lt;Value&gt;)</code> Вызовы и конструкции <code>filter, copied, hero, saturating_sub, ticks, rule</code>
- [L367](../../../native/replay-analytics/src/bin/decisions.rs#L367) <code>fn Match&lt;&#x27;a&gt;::deaths(&amp;self, out: &amp;mut Vec&lt;Value&gt;)</code> Вызовы и конструкции <code>deaths, filter, index, is_some, gates, saturating_sub</code>
- [L384](../../../native/replay-analytics/src/bin/decisions.rs#L384) <code>fn Match&lt;&#x27;a&gt;::saves(&amp;self, out: &amp;mut Vec&lt;Value&gt;)</code> Вызовы и конструкции <code>filter, gates, end, contains, ability, as_str</code>
- [L413](../../../native/replay-analytics/src/bin/decisions.rs#L413) <code>fn Match&lt;&#x27;a&gt;::combos(&amp;self, out: &amp;mut Vec&lt;Value&gt;)</code> Вызовы и конструкции <code>uses_in, gates, end, ticks, rule, let</code>
- [L436](../../../native/replay-analytics/src/bin/decisions.rs#L436) <code>fn Match&lt;&#x27;a&gt;::homes(&amp;self, doing: &amp;[Vec&lt;String&gt;], out: &amp;mut Vec&lt;Value&gt;)</code> ------------------------------------------------------------ the map · Вызовы и конструкции <code>position, base, side, gates, ticks, end</code>
- [L470](../../../native/replay-analytics/src/bin/decisions.rs#L470) <code>fn Match&lt;&#x27;a&gt;::camps(&amp;self, doing: &amp;[Vec&lt;String&gt;], out: &amp;mut Vec&lt;Value&gt;)</code> Вызовы и конструкции <code>named, let, number, wrapping_sub, find, place</code>
- [L493](../../../native/replay-analytics/src/bin/decisions.rs#L493) <code>fn Match&lt;&#x27;a&gt;::goal_lines(&amp;self, doing: &amp;[Vec&lt;String&gt;], out: &amp;mut Vec&lt;Value&gt;)</code> Вызовы и конструкции <code>min, ticks, rule, end, of_team, saturating_sub</code>
- [L512](../../../native/replay-analytics/src/bin/decisions.rs#L512) <code>fn Match&lt;&#x27;a&gt;::ping_lines(&amp;self, out: &amp;mut Vec&lt;Value&gt;)</code> Вызовы и конструкции <code>filter, gates, ticks, end, hero, far</code>
- [L521](../../../native/replay-analytics/src/bin/decisions.rs#L521) <code>fn Match&lt;&#x27;a&gt;::whole(&amp;self, doing: &amp;[Vec&lt;String&gt;], build: u64, lines: &amp;[Value]) -&gt; Value</code> Вызовы и конструкции <code>end, gates, entry, starts_with, or_default, filter</code>
- [L556](../../../native/replay-analytics/src/bin/decisions.rs#L556) <code>fn slot(a: &amp;Ability) -&gt; &amp;&#x27;static str</code> Вызовы и конструкции <code>as_str</code>
- [L560](../../../native/replay-analytics/src/bin/decisions.rs#L560) <code>fn told(replay: &amp;Path) -&gt; Result&lt;Told&gt;</code> Вызовы и конструкции <code>schema, open, map_err, to_string, let, events</code>
- [L579](../../../native/replay-analytics/src/bin/decisions.rs#L579) <code>fn goals(rec: &amp;Recording, c: &amp;Context, owners: &amp;[(Tick, u32, u8)], table: &amp;Value) -&gt; Vec&lt;Goal&gt;</code> Вызовы и конструкции <code>as_str, as_array, into_iter, flatten, filter_map, words</code>
- [L620](../../../native/replay-analytics/src/bin/decisions.rs#L620) <code>fn run(args: &amp;[String]) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>position, cloned, option, parse, unwrap_or, open</code>
- [L672](../../../native/replay-analytics/src/bin/decisions.rs#L672) <code>fn main()</code> Вызовы и конструкции <code>args, skip, is_empty, run, exit</code>

## [native/replay-analytics/src/bin/fight-lab.rs](../../../native/replay-analytics/src/bin/fight-lab.rs)

fight-lab REPLAY --from M:SS --to M:SS [--after 45] [--vary FILE &#124; --search talents&#124;levels&#124;life&#124;mana&#124;ready&#124;all --side 1&#124;2] [--seeds 3] [--jobs 2]

Типы и модули <code>Way, Outcome, Own, Job, Line</code>

- [L30](../../../native/replay-analytics/src/bin/fight-lab.rs#L30) <code>fn judge(source: &amp;Source, cut: &amp;Cut, side: u8) -&gt; Result&lt;Outcome&gt;</code> Вызовы и конструкции <code>drive, let, min, end, own, gains</code>
- [L64](../../../native/replay-analytics/src/bin/fight-lab.rs#L64) <code>fn search(what: &amp;str, only: Option&lt;PlayerId&gt;, side: u8, source: &amp;Source, at: Tick, rec: &amp;Recording) -&gt; Vec&lt;Way&gt;</code> Ways of one kind for a side: each changes one thing, so what it did is that thing&#x27;s doing. · Вызовы и конструкции <code>of_team, filter, hero, is_none_or, line, split</code>
- [L99](../../../native/replay-analytics/src/bin/fight-lab.rs#L99) <code>fn compare(name: &amp;Way, own: &amp;[Outcome], plain: Option&lt;&amp;[Outcome]&gt;) -&gt; Line</code> Вызовы и конструкции <code>enumerate, map_or, let, mean, unwrap_or, powi</code>
- [L112](../../../native/replay-analytics/src/bin/fight-lab.rs#L112) <code>fn lab(args: &amp;[String]) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>now, absolute, map_err, to_string, read, schema</code>
- [L212](../../../native/replay-analytics/src/bin/fight-lab.rs#L212) <code>fn main()</code> Вызовы и конструкции <code>args, skip, is_empty, exit, lab</code>

## [native/replay-analytics/src/bin/goals.json](../../../native/replay-analytics/src/bin/goals.json)

События начала и завершения целей для каждой карты


## [native/replay-analytics/src/bin/patch-compare.rs](../../../native/replay-analytics/src/bin/patch-compare.rs)

patch-compare [--old 98785] [--new 98858] [--heroes changed&#124;all&#124;Имя,Имя] [--against Muradin] [--level 20] [--duels 3] [--numbers] [--out FILE]

- [L10](../../../native/replay-analytics/src/bin/patch-compare.rs#L10) <code>fn go(args: &amp;[String]) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>now, number, option, unwrap_or, any, compare</code>
- [L51](../../../native/replay-analytics/src/bin/patch-compare.rs#L51) <code>fn main()</code> Вызовы и конструкции <code>args, skip, any, exit</code>

## [native/replay-analytics/src/bin/press-price.rs](../../../native/replay-analytics/src/bin/press-price.rs)

press-price REPLAY [--slots Heroic&#124;all] [--player N] [--at M:SS] [--seconds 8] [--out FILE]

- [L11](../../../native/replay-analytics/src/bin/press-price.rs#L11) <code>fn go(args: &amp;[String]) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>now, absolute, map_err, to_string, file_stem, unwrap_or_default</code>
- [L38](../../../native/replay-analytics/src/bin/press-price.rs#L38) <code>fn main()</code> Вызовы и конструкции <code>args, skip, is_empty, exists, exit</code>

## [native/replay-analytics/src/bin/replay-analyze.rs](../../../native/replay-analytics/src/bin/replay-analyze.rs)

replay-analyze FILE [--out report.json] [--tables] [--only macro,fights] : the report of a match. FILE is a replay (.StormReplay: the engine

- [L15](../../../native/replay-analytics/src/bin/replay-analyze.rs#L15) <code>fn option(args: &amp;[String], name: &amp;str) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>position, cloned</code>
- [L16](../../../native/replay-analytics/src/bin/replay-analyze.rs#L16) <code>fn root() -&gt; Result&lt;PathBuf&gt;</code> Вызовы и конструкции <code>current_dir, current_exe, flatten, flat_map, ancestors, find</code>
- [L20](../../../native/replay-analytics/src/bin/replay-analyze.rs#L20) <code>fn replays(folder: &amp;Path, out: &amp;mut Vec&lt;PathBuf&gt;)</code> Вызовы и конструкции <code>read_dir, into_iter, flatten, path, is_dir, replays</code>
- [L22](../../../native/replay-analytics/src/bin/replay-analyze.rs#L22) <code>fn files(path: &amp;Path, args: &amp;[String]) -&gt; Result&lt;Files&gt;</code> The streams of a match; a replay the engine has not computed yet is computed now. · Вызовы и конструкции <code>extension, is_some_and, file_stem, unwrap_or_default, option, or_else</code>
- [L54](../../../native/replay-analytics/src/bin/replay-analyze.rs#L54) <code>fn report(args: &amp;[String]) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>open, files, now, option, split, from_value</code>
- [L70](../../../native/replay-analytics/src/bin/replay-analyze.rs#L70) <code>fn at(source: &amp;Source, time: &amp;str) -&gt; Result&lt;Tick&gt;</code> Вызовы и конструкции <code>let, split_once, ok_or, map_err, to_string</code>
- [L74](../../../native/replay-analytics/src/bin/replay-analyze.rs#L74) <code>fn threat(args: &amp;[String]) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>open, files, option, ok_or, drive, to_string_pretty</code>
- [L82](../../../native/replay-analytics/src/bin/replay-analyze.rs#L82) <code>fn hologram(args: &amp;[String]) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>open, files, drive, let, finish, now</code>
- [L93](../../../native/replay-analytics/src/bin/replay-analyze.rs#L93) <code>fn bench(args: &amp;[String]) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>open, files, FnMut, now, min, elapsed</code>
- [L102](../../../native/replay-analytics/src/bin/replay-analyze.rs#L102) <code>fn scout(args: &amp;[String]) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>from_slice, read, map_err, entry, or_default, filter</code>
- [L117](../../../native/replay-analytics/src/bin/replay-analyze.rs#L117) <code>fn train(args: &amp;[String]) -&gt; Result&lt;()&gt;</code> A logistic curve through the features at every minute of every match (when the replay tells both sides&#x27; experience); five parts, each once left out to be foretold. · Вызовы и конструкции <code>let, schema, replays, sort, scope, spawn</code>
- [L163](../../../native/replay-analytics/src/bin/replay-analyze.rs#L163) <code>fn rounds(args: &amp;[String]) -&gt; Result&lt;()&gt;</code> rounds FILE --at LOOP [--seconds 20] [--rounds 5] [--ai 1,2,3] [--away 4,5] [--difficulty 13] : a fight again and again, led by the AI. · Вызовы и конструкции <code>option, unwrap_or_default, split, filter_map, let, list</code>
- [L176](../../../native/replay-analytics/src/bin/replay-analyze.rs#L176) <code>fn main()</code> Вызовы и конструкции <code>args, skip, first, threat, hologram, rounds</code>

## [native/replay-analytics/src/c_fights.rs](../../../native/replay-analytics/src/c_fights.rs)

C. Fights: whom a side hit together, controls one after another, ultimates that waited, who came to help and how soon, healing that saved.

- [L12](../../../native/replay-analytics/src/c_fights.rs#L12) <code>pub fn tell(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>focus, chains, ultimates, peeling, healing</code>
- [L20](../../../native/replay-analytics/src/c_fights.rs#L20) <code>pub fn focused(c: &amp;Context, clash: &amp;Clash, team: u8) -&gt; Option&lt;f64&gt;</code> Of all a side dealt within every window what went into its first target. · Вызовы и конструкции <code>let, ticks, filter, team, is_some_and, entry</code>
- [L34](../../../native/replay-analytics/src/c_fights.rs#L34) <code>fn focus(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, ticks, team, entry, or_default, index</code>
- [L65](../../../native/replay-analytics/src/c_fights.rs#L65) <code>fn chains(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, filter, index, is_some, sort_by_key, enumerate</code>
- [L89](../../../native/replay-analytics/src/c_fights.rs#L89) <code>fn ultimates(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, heroic, insert, filter, large, contains</code>
- [L115](../../../native/replay-analytics/src/c_fights.rs#L115) <code>fn peeling(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, of_team, filter, role, large, carries</code>
- [L141](../../../native/replay-analytics/src/c_fights.rs#L141) <code>fn healing(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, ticks, index, own_heal, map_or, max</code>

## [native/replay-analytics/src/context.rs](../../../native/replay-analytics/src/context.rs)

What several modules need of the whole match, once: the fights, the events of the map, the ground, the experience of every globe.

Типы и модули <code>Settings, Clash, Globe, Context</code>

- [L18](../../../native/replay-analytics/src/context.rs#L18) <code>fn Settings::default() -&gt; Self</code>
- [L23](../../../native/replay-analytics/src/context.rs#L23) <code>pub fn Settings::told(&amp;self) -&gt; BTreeMap&lt;String, f64&gt;</code> Вызовы и конструкции <code>into_iter, round</code>
- [L31](../../../native/replay-analytics/src/context.rs#L31) <code>pub fn ticks(seconds: f32) -&gt; Tick</code> Вызовы и конструкции <code>round</code>
- [L32](../../../native/replay-analytics/src/context.rs#L32) <code>pub fn seconds(ticks: impl Into&lt;f64&gt;) -&gt; f64</code>
- [L38](../../../native/replay-analytics/src/context.rs#L38) <code>pub fn Clash::of(&amp;self, rec: &amp;Recording, team: u8) -&gt; Vec&lt;PlayerId&gt;</code> Вызовы и конструкции <code>copied, filter, team</code>
- [L40](../../../native/replay-analytics/src/context.rs#L40) <code>pub fn Clash::large(&amp;self, rec: &amp;Recording) -&gt; bool</code> Three and more of each side. · Вызовы и конструкции <code>all</code>
- [L57](../../../native/replay-analytics/src/context.rs#L57) <code>pub fn is_common(name: &amp;str) -&gt; bool</code> The common scripts&#x27; own stat events (gamelib, supportlib, uilib, mapmechanicslib); the others are the map&#x27;s. · Вызовы и конструкции <code>contains, starts_with, ends_with</code>
- [L62](../../../native/replay-analytics/src/context.rs#L62) <code>pub fn Context&lt;&#x27;a&gt;::new(rec: &amp;&#x27;a Recording&lt;&#x27;a&gt;, set: Settings) -&gt; Self</code> Вызовы и конструкции <code>filter, is_common, flat_map, bytes, let, begins</code>
- [L72](../../../native/replay-analytics/src/context.rs#L72) <code>pub fn Context&lt;&#x27;a&gt;::hero(&amp;self, player: PlayerId) -&gt; &amp;Hero</code>
- [L73](../../../native/replay-analytics/src/context.rs#L73) <code>pub fn Context&lt;&#x27;a&gt;::name(&amp;self, player: PlayerId) -&gt; &amp;str</code> Вызовы и конструкции <code>hero</code>
- [L74](../../../native/replay-analytics/src/context.rs#L74) <code>pub fn Context&lt;&#x27;a&gt;::free(&amp;self, at: [f32; 2]) -&gt; bool</code> Вызовы и конструкции <code>copied, unwrap_or</code>
- [L77](../../../native/replay-analytics/src/context.rs#L77) <code>pub fn Context&lt;&#x27;a&gt;::answer(&amp;self, player: PlayerId, t: Tick, until: Tick, at: Option&lt;PlayerId&gt;) -&gt; Option&lt;(Tick, [f32; 2])&gt;</code> The first order of a hero that answers something at &#96;t&#96;: not sooner than one can (that one was on its way already), and it changes what the hero did: another way than it went, or, &#96;at&#96; an enemy, something done to that one. · Вызовы и конструкции <code>partition_point, ticks, hero, take_while, min, end</code>
- [L92](../../../native/replay-analytics/src/context.rs#L92) <code>pub fn Context&lt;&#x27;a&gt;::sight(&amp;self, player: PlayerId) -&gt; f32</code> What the hero sees around itself, from its data. · Вызовы и конструкции <code>unit_kind, map_or</code>
- [L93](../../../native/replay-analytics/src/context.rs#L93) <code>pub fn Context&lt;&#x27;a&gt;::sees(&amp;self, team: u8, tick: Tick, at: [f32; 2]) -&gt; bool</code> Вызовы и конструкции <code>partition_point</code>
- [L98](../../../native/replay-analytics/src/context.rs#L98) <code>pub fn Context&lt;&#x27;a&gt;::in_clash(&amp;self, player: PlayerId, tick: Tick) -&gt; Option&lt;&amp;Clash&gt;</code> Вызовы и конструкции <code>find, contains</code>
- [L99](../../../native/replay-analytics/src/context.rs#L99) <code>pub fn Context&lt;&#x27;a&gt;::fighting(&amp;self, player: PlayerId, tick: Tick) -&gt; bool</code> Вызовы и конструкции <code>in_clash, is_some</code>
- [L101](../../../native/replay-analytics/src/context.rs#L101) <code>fn Context&lt;&#x27;a&gt;::fights(&amp;self) -&gt; Vec&lt;Clash&gt;</code> Вызовы и конструкции <code>let, ticks, index, team, enumerate, filter</code>
- [L148](../../../native/replay-analytics/src/context.rs#L148) <code>fn Context&lt;&#x27;a&gt;::experience(&amp;self) -&gt; Vec&lt;Globe&gt;</code> Whose minion left the globe and of which lane it was: the one of the other side that died there in that loop. · Вызовы и конструкции <code>let, filter, entry, or_default, filter_map, min_by</code>
- [L166](../../../native/replay-analytics/src/context.rs#L166) <code>fn begins(all: &amp;[(Tick, String)]) -&gt; (Vec&lt;(Tick, String)&gt;, bool)</code> The events that begin something. The scripts name them so: &quot;...Spawned&quot;, &quot;... Started&quot;, &quot;... Start&quot;, or &quot;XActivated&quot; where there is an &quot;XCaptured&quot;. A map without such tells only the ends (&#96;false&#96;): then those are what there is. · Вызовы и конструкции <code>ends_with, strip_suffix, is_some_and, any, filter, starts</code>

## [native/replay-analytics/src/d_mechanics.rs](../../../native/replay-analytics/src/d_mechanics.rs)

D. Hands: basic attacks against what the weapon allows, abilities that hit, sidesteps out of missiles, bodies in the way.

Типы и модули <code>Dodge, Shot</code>

- [L20](../../../native/replay-analytics/src/d_mechanics.rs#L20) <code>pub fn tell(c: &amp;Context, out: &amp;mut Report, shots: &amp;[Shot], dodges: &amp;[Dodge])</code> Вызовы и конструкции <code>attacks, filter, players, count, then, percent</code>
- [L35](../../../native/replay-analytics/src/d_mechanics.rs#L35) <code>fn attacks(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, hero, unit_kind, map_or, any, team</code>
- [L56](../../../native/replay-analytics/src/d_mechanics.rs#L56) <code>fn aimed&lt;&#x27;a&gt;(c: &amp;&#x27;a Context) -&gt; impl Iterator&lt;Item = (&amp;&#x27;a Use, [f32; 2])&gt; + &#x27;a</code> The uses of abilities that were ordered to a point. · Вызовы и конструкции <code>filter, ability, as_str, filter_map, partition_point, take_while</code>
- [L66](../../../native/replay-analytics/src/d_mechanics.rs#L66) <code>pub fn shots(c: &amp;Context) -&gt; Vec&lt;Shot&gt;</code> Вызовы и конструкции <code>aimed, entry, or_insert_with, ability, enumerate, filter</code>
- [L89](../../../native/replay-analytics/src/d_mechanics.rs#L89) <code>fn speed(m: &amp;crate::recording::Missile) -&gt; f32</code> Вызовы и конструкции <code>powi, sqrt, max</code>
- [L90](../../../native/replay-analytics/src/d_mechanics.rs#L90) <code>fn missile_of&lt;&#x27;a&gt;(c: &amp;&#x27;a Context, u: &amp;Use) -&gt; Option&lt;&amp;&#x27;a crate::recording::Missile&gt;</code> Вызовы и конструкции <code>partition_point, take_while, find, speed</code>
- [L94](../../../native/replay-analytics/src/d_mechanics.rs#L94) <code>pub fn dodges(c: &amp;Context) -&gt; Vec&lt;Dodge&gt;</code> Вызовы и конструкции <code>aimed, filter_map, missile_of, partition_point, take_while, any</code>
- [L123](../../../native/replay-analytics/src/d_mechanics.rs#L123) <code>fn aimed_near(c: &amp;Context, m: &amp;crate::recording::Missile) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L126](../../../native/replay-analytics/src/d_mechanics.rs#L126) <code>fn blocking(c: &amp;Context, out: &amp;mut Report)</code> A fleeing enemy that rubs along a hero: how much of its way the body took. · Вызовы и конструкции <code>let, far, hero, max, gates, end</code>

## [native/replay-analytics/src/e_space.rs](../../../native/replay-analytics/src/e_space.rs)

E. Space: who gets where first, three in one circle, ways out.

Типы и модули <code>Reach</code>

- [L12](../../../native/replay-analytics/src/e_space.rs#L12) <code>pub fn tell(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>control, clumps, retreat</code>
- [L21](../../../native/replay-analytics/src/e_space.rs#L21) <code>fn Reach::new() -&gt; Self</code>
- [L22](../../../native/replay-analytics/src/e_space.rs#L22) <code>fn Reach::from(&amp;mut self, c: &amp;Context, all: &amp;[([f32; 2], f32)])</code> Вызовы и конструкции <code>fill, iter_mut, for_each, max, round, enumerate</code>
- [L47](../../../native/replay-analytics/src/e_space.rs#L47) <code>fn control(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>contains, miss, let, filter, gates, div_ceil</code>
- [L85](../../../native/replay-analytics/src/e_space.rs#L85) <code>fn clumps(c: &amp;Context, out: &amp;mut Report)</code> Three of a side inside the circle of an enemy&#x27;s ultimate that is ready and reaches there. · Вызовы и конструкции <code>let, filter_map, heroic, then, sight, gates</code>
- [L127](../../../native/replay-analytics/src/e_space.rs#L127) <code>pub fn ways(c: &amp;Context, player: PlayerId, t: Tick) -&gt; f64</code> The part of the ways around a hero it can still take: ground to walk on, out of the enemy&#x27;s towers, and no enemy there before it. · Вызовы и конструкции <code>let, hero, team, unwrap_or, of_team, filter</code>
- [L142](../../../native/replay-analytics/src/e_space.rs#L142) <code>fn retreat(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>step_by, hero, ways, players, mean, deaths</code>

## [native/replay-analytics/src/f_tempo.rs](../../../native/replay-analytics/src/f_tempo.rs)

F. Tempo: staying too long, dying one by one, levels ahead, coming whole to an event of the map, what each side got for it.

- [L9](../../../native/replay-analytics/src/f_tempo.rs#L9) <code>pub fn tell(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>overstay, staggered, tiers, resets, trades</code>
- [L17](../../../native/replay-analytics/src/f_tempo.rs#L17) <code>fn overstay(c: &amp;Context, out: &amp;mut Report)</code> After a kill the hero may stay on the other half until the dead are back: alive again and ridden from their base to where it stands. · Вызовы и конструкции <code>base, gates, end, step_by, hero, filter</code>
- [L54](../../../native/replay-analytics/src/f_tempo.rs#L54) <code>fn staggered(c: &amp;Context, out: &amp;mut Report)</code> Deaths whose times touch: how long the side was not whole against the longest of them alone. · Вызовы и конструкции <code>of_team, flat_map, dead_spans, into_iter, sort_unstable, last_mut</code>
- [L71](../../../native/replay-analytics/src/f_tempo.rs#L71) <code>fn levels(c: &amp;Context, team: u8) -&gt; BTreeMap&lt;u32, Tick&gt;</code> The loops a side reached its levels. · Вызовы и конструкции <code>named, filter, team, number, entry, or_insert</code>
- [L76](../../../native/replay-analytics/src/f_tempo.rs#L76) <code>fn tiers(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, levels, copied, end, contains, named</code>
- [L96](../../../native/replay-analytics/src/f_tempo.rs#L96) <code>fn resets(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, hero, unit_kind, is_some_and, filter, ticks</code>
- [L119](../../../native/replay-analytics/src/f_tempo.rs#L119) <code>fn trades(c: &amp;Context, out: &amp;mut Report)</code> What each side got from one event of the map to the next: in experience, the game&#x27;s own measure of what a thing is worth at that minute. · Вызовы и конструкции <code>min, end, enumerate, find, ticks, map_or</code>

## [native/replay-analytics/src/g_mind.rs](../../../native/replay-analytics/src/g_mind.rs)

G. The player behind the hero: orders that mean something, how soon it answers, where it looks, which way it steps aside, what its

- [L13](../../../native/replay-analytics/src/g_mind.rs#L13) <code>pub fn tell(c: &amp;Context, out: &amp;mut Report, shots: &amp;[Shot], dodges: &amp;[Dodge])</code> Вызовы и конструкции <code>seconds, end, saturating_sub, gates, orders, players</code>
- [L79](../../../native/replay-analytics/src/g_mind.rs#L79) <code>fn orders(c: &amp;Context, p: PlayerId) -&gt; Vec&lt;Tick&gt;</code> Orders without the clicks that only repeat the last one. · Вызовы и конструкции <code>filter, filter_map, is_some_and, ticks, far, then_some</code>
- [L89](../../../native/replay-analytics/src/g_mind.rs#L89) <code>fn tells(c: &amp;Context, out: &amp;mut Report, orders: &amp;[Vec&lt;Tick&gt;], cameras: &amp;[Vec&lt;(Tick, [f32; 2])&gt;])</code> What a player does otherwise two to four seconds before it falls on an enemy from the dark: against its own usual, in deviations. · Вызовы и конструкции <code>let, checked_sub, partition_point, far, hero, team</code>

## [native/replay-analytics/src/h_verdict.rs](../../../native/replay-analytics/src/h_verdict.rs)

H. The whole: the chance to win over the match and the moments that cost the most of it; where the enemy can reach at a loop.

Типы и модули <code>Zone</code>

- [L11](../../../native/replay-analytics/src/h_verdict.rs#L11) <code>pub fn tell(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, own, miss, gates, end, step_by</code>
- [L62](../../../native/replay-analytics/src/h_verdict.rs#L62) <code>pub fn zones(rec: &amp;Recording, tick: Tick) -&gt; Vec&lt;Zone&gt;</code> Вызовы и конструкции <code>let, hero, heroic_ready, heroic, is_none_or, team</code>

## [native/replay-analytics/src/holo.rs](../../../native/replay-analytics/src/holo.rs)

What the holograms over a running match need (the client&#x27;s ar/): every fight in detail, who was hit by whom and when, every button and where

Типы и модули <code>Person, Tower, Cast, Hold, Focus, Way, Dive, Fall, Line, Bout, Lost, Holo</code>

- [L83](../../../native/replay-analytics/src/holo.rs#L83) <code>fn cut(v: f32) -&gt; f32</code> Вызовы и конструкции <code>round</code>
- [L84](../../../native/replay-analytics/src/holo.rs#L84) <code>fn short(p: [f32; 2]) -&gt; [f32; 2]</code> Вызовы и конструкции <code>cut</code>
- [L85](../../../native/replay-analytics/src/holo.rs#L85) <code>fn middle(all: &amp;[[f32; 2]]) -&gt; Option&lt;[f32; 2]&gt;</code> Вызовы и конструкции <code>then</code>
- [L87](../../../native/replay-analytics/src/holo.rs#L87) <code>pub fn holo(rec: &amp;Recording, set: Settings) -&gt; Holo</code> Вызовы и конструкции <code>casts, kind, role, map_or, heals, end</code>
- [L110](../../../native/replay-analytics/src/holo.rs#L110) <code>fn heals(rec: &amp;Recording, player: PlayerId) -&gt; Option&lt;f32&gt;</code> As far as those abilities reach whose effects healed another hero. · Вызовы и конструкции <code>filter, index, is_some, own_heal, filter_map, keys</code>
- [L118](../../../native/replay-analytics/src/holo.rs#L118) <code>fn aim(c: &amp;Context, u: &amp;Use) -&gt; (Option&lt;[f32; 2]&gt;, Option&lt;u8&gt;)</code> What the order behind a use was aimed at. · Вызовы и конструкции <code>partition_point, take_while, filter, filter_map, is_some_and, ability</code>
- [L129](../../../native/replay-analytics/src/holo.rs#L129) <code>fn casts(c: &amp;Context) -&gt; Vec&lt;Cast&gt;</code> Вызовы и конструкции <code>filter, ability, as_str, let, hero, aim</code>
- [L145](../../../native/replay-analytics/src/holo.rs#L145) <code>fn bout(c: &amp;Context, clash: &amp;Clash, people: &amp;[Person], casts: &amp;[Cast]) -&gt; Bout</code> Вызовы и конструкции <code>min, end, short, copied, large, index</code>
- [L188](../../../native/replay-analytics/src/holo.rs#L188) <code>fn focus(c: &amp;Context, clash: &amp;Clash) -&gt; Vec&lt;Focus&gt;</code> Whom each side hit the most within the last seconds, as long as it stayed the same. · Вызовы и конструкции <code>let, ticks, filter, team, round, sort_unstable</code>
- [L211](../../../native/replay-analytics/src/holo.rs#L211) <code>fn dives(c: &amp;Context, clash: &amp;Clash) -&gt; Vec&lt;Dive&gt;</code> Вызовы и конструкции <code>copied, filter, role, team, far, hero</code>
- [L245](../../../native/replay-analytics/src/holo.rs#L245) <code>fn fall(c: &amp;Context, clash: &amp;Clash, at: Tick, whom: PlayerId, people: &amp;[Person]) -&gt; Fall</code> Вызовы и конструкции <code>team, hero, saturating_sub, max, ticks, let</code>
- [L283](../../../native/replay-analytics/src/holo.rs#L283) <code>fn lines(c: &amp;Context, clash: &amp;Clash, people: &amp;[Person]) -&gt; Vec&lt;Line&gt;</code> Tank, healer and shooter: who holds the line, who keeps it alive, whom it is all for. · Вызовы и конструкции <code>into_iter, filter, contains, role, let, flat_map</code>
- [L298](../../../native/replay-analytics/src/holo.rs#L298) <code>fn said(c: &amp;Context, b: &amp;Bout) -&gt; Vec&lt;(u8, String)&gt;</code> Вызовы и конструкции <code>team, map_or, name, join, first, seconds</code>
- [L330](../../../native/replay-analytics/src/holo.rs#L330) <code>pub fn told(h: &amp;Holo, report: &amp;Report) -&gt; String</code> The fights in words, for trials. · Вызовы и конструкции <code>wrapping_sub, map_or, as_str, clock, name, filter</code>
- [L341](../../../native/replay-analytics/src/holo.rs#L341) <code>fn told_of_the_land(l: &amp;crate::land::Land, gates: u32) -&gt; String</code> Вызовы и конструкции <code>enumerate, filter, count, all, clock</code>

## [native/replay-analytics/src/i_after.rs](../../../native/replay-analytics/src/i_after.rs)

I. What a fight gave after itself: from its last blow until the last of the losers is back (at least &#96;after_window&#96;), but not into the next

Типы и модули <code>Doing, Gain, Worth, Deeds</code>

- [L19](../../../native/replay-analytics/src/i_after.rs#L19) <code>pub fn Doing::title(self) -&gt; &amp;&#x27;static str</code>
- [L43](../../../native/replay-analytics/src/i_after.rs#L43) <code>pub fn Worth::brought(&amp;self, team: usize) -&gt; [f64; 2]</code> What the fight and what the time after it brought a side, in the chance to win.
- [L49](../../../native/replay-analytics/src/i_after.rs#L49) <code>pub fn Deeds::new(c: &amp;Context) -&gt; Self</code> Вызовы и конструкции <code>as_str, is_some_and, has, end, saturating_sub, ceil</code>
- [L76](../../../native/replay-analytics/src/i_after.rs#L76) <code>pub fn Deeds::at(&amp;self, player: PlayerId, tick: Tick) -&gt; Doing</code> Вызовы и конструкции <code>saturating_sub, copied, unwrap_or</code>
- [L80](../../../native/replay-analytics/src/i_after.rs#L80) <code>pub fn gains(c: &amp;Context, deeds: &amp;Deeds, from: Tick, until: Tick) -&gt; [Gain; 2]</code> What both sides took from &#96;from&#96; (not itself) to &#96;until&#96;. · Вызовы и конструкции <code>let, deaths, filter, within, team, named</code>
- [L101](../../../native/replay-analytics/src/i_after.rs#L101) <code>pub fn chance(c: &amp;Context, model: &amp;Model, story: &amp;Story, at: Tick) -&gt; f64</code> The chance of the first side at a loop. · Вызовы и конструкции <code>min, end, chance, features</code>
- [L104](../../../native/replay-analytics/src/i_after.rs#L104) <code>pub fn worth(c: &amp;Context, deeds: &amp;Deeds, story: &amp;Story, model: &amp;Model, clash: &amp;Clash, end: Option&lt;Tick&gt;) -&gt; Worth</code> &#96;end&#96;: where the time after it ends when that is known already (the laboratory compares equal stretches). · Вызовы и конструкции <code>end, find, hero, unwrap_or, max, filter</code>
- [L120](../../../native/replay-analytics/src/i_after.rs#L120) <code>pub fn tell(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, own, miss, filter, large, is_empty</code>

## [native/replay-analytics/src/j_buttons.rs](../../../native/replay-analytics/src/j_buttons.rs)

J. Buttons: what every press of an ability gave and what the moment for it was. Nothing here knows a hero or an ability by name. What an ability

Типы и модули <code>Verdict, Gave, Press, Missed, Can, Judge</code>

- [L55](../../../native/replay-analytics/src/j_buttons.rs#L55) <code>fn Judge&lt;&#x27;a&gt;::new(c: &amp;&#x27;a Context&lt;&#x27;a&gt;) -&gt; Self</code> Вызовы и конструкции <code>filter, contains, ability, as_str, entry, or_insert_with</code>
- [L90](../../../native/replay-analytics/src/j_buttons.rs#L90) <code>fn Judge&lt;&#x27;a&gt;::gave(&amp;self, u: &amp;Use, from: Tick, until: Tick) -&gt; Gave</code> Вызовы и конструкции <code>let, ability, team, partition_point, take_while, filter</code>
- [L126](../../../native/replay-analytics/src/j_buttons.rs#L126) <code>fn Judge&lt;&#x27;a&gt;::reach(&amp;self, player: PlayerId, ability: usize, can: Can, t: Tick) -&gt; u32</code> How many heroes an ability of a player would have reached at a loop: for one with an area as many as fit into it within its range, else one. · Вызовы и конструкции <code>place</code>
- [L128](../../../native/replay-analytics/src/j_buttons.rs#L128) <code>fn Judge&lt;&#x27;a&gt;::aim(&amp;self, player: PlayerId, ability: usize, can: Can, t: Tick) -&gt; Option&lt;u8&gt;</code> Whom to aim it at to get the most. · Вызовы и конструкции <code>place</code>
- [L129](../../../native/replay-analytics/src/j_buttons.rs#L129) <code>fn Judge&lt;&#x27;a&gt;::place(&amp;self, player: PlayerId, ability: usize, can: Can, t: Tick) -&gt; (u32, Option&lt;u8&gt;)</code> Вызовы и конструкции <code>hero, unit_kind, map_or, filter, team, sees_hero</code>
- [L170](../../../native/replay-analytics/src/j_buttons.rs#L170) <code>fn Judge&lt;&#x27;a&gt;::held(&amp;self, player: PlayerId, t: Tick) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L172](../../../native/replay-analytics/src/j_buttons.rs#L172) <code>fn Judge&lt;&#x27;a&gt;::judge(&amp;self, u: &amp;Use, from: Tick, until: Tick, out: &amp;Report) -&gt; Press</code> Вызовы и конструкции <code>let, ability, gave, position, saturating_sub, contains</code>
- [L219](../../../native/replay-analytics/src/j_buttons.rs#L219) <code>fn ordered(c: &amp;Context, u: &amp;Use) -&gt; Tick</code> When the order for a press came: the cooldown may begin later than what it does. · Вызовы и конструкции <code>partition_point, take_while, filter, is_some_and, ability, last</code>
- [L224](../../../native/replay-analytics/src/j_buttons.rs#L224) <code>fn union(mut all: Vec&lt;(Tick, Tick)&gt;) -&gt; Vec&lt;(Tick, Tick)&gt;</code> Вызовы и конструкции <code>sort_unstable, last_mut, max</code>
- [L232](../../../native/replay-analytics/src/j_buttons.rs#L232) <code>pub fn excess(c: &amp;Context, d: &amp;DamageEvent) -&gt; f32</code> What a blow that killed had more than was needed: &#96;attempted&#96; is told before the victim&#x27;s armor, so its share that went in is taken from what remained in full of the same blow&#x27;s own numbers when it did not kill. · Вызовы и конструкции <code>partition_point, ticks, take_while, filter, last, map_or</code>
- [L240](../../../native/replay-analytics/src/j_buttons.rs#L240) <code>pub fn tell(c: &amp;Context, out: &amp;mut Report)</code> Вызовы и конструкции <code>let, judge, any, ticks, into_iter, filter</code>
- [L282](../../../native/replay-analytics/src/j_buttons.rs#L282) <code>fn missed(judge: &amp;Judge, presses: &amp;[Press], out: &amp;Report) -&gt; Vec&lt;Missed&gt;</code> Вызовы и конструкции <code>let, heroic, copied, filter, team, unwrap_or</code>

## [native/replay-analytics/src/lab.rs](../../../native/replay-analytics/src/lab.rs)

The engine as a laboratory: a process of its own that is spoken to by lines, goes back to any loop exactly and plays on from there. Used by

Типы и модули <code>Home, Engine</code>

- [L11](../../../native/replay-analytics/src/lab.rs#L11) <code>pub fn option(args: &amp;[String], name: &amp;str) -&gt; Option&lt;String&gt;</code> Вызовы и конструкции <code>position, cloned</code>
- [L12](../../../native/replay-analytics/src/lab.rs#L12) <code>pub fn number&lt;T: std::str::FromStr&gt;(args: &amp;[String], name: &amp;str, or: T) -&gt; Result&lt;T&gt;</code> Вызовы и конструкции <code>option, map_or, parse, map_err</code>
- [L13](../../../native/replay-analytics/src/lab.rs#L13) <code>pub fn root() -&gt; Result&lt;PathBuf&gt;</code> Вызовы и конструкции <code>current_dir, current_exe, flatten, flat_map, ancestors, find</code>
- [L28](../../../native/replay-analytics/src/lab.rs#L28) <code>pub fn lies_at(home: Home)</code> Вызовы и конструкции <code>set</code>
- [L29](../../../native/replay-analytics/src/lab.rs#L29) <code>fn in_the_project(image: &amp;str, stream: &amp;Path) -&gt; Result&lt;Command&gt;</code> Вызовы и конструкции <code>root, join, var_os, map_or_else, arg, env</code>
- [L37](../../../native/replay-analytics/src/lab.rs#L37) <code>fn scene_of_the_project(build: u32) -&gt; Result&lt;PathBuf&gt;</code> Вызовы и конструкции <code>let, root, image_of, join, exists</code>
- [L43](../../../native/replay-analytics/src/lab.rs#L43) <code>pub fn home() -&gt; Result&lt;&amp;&#x27;static Home&gt;</code> Вызовы и конструкции <code>root, join, get_or_init</code>
- [L48](../../../native/replay-analytics/src/lab.rs#L48) <code>pub fn image_of(build: u32) -&gt; String</code>
- [L54](../../../native/replay-analytics/src/lab.rs#L54) <code>fn free_memory() -&gt; u64</code> The computer&#x27;s free memory in bytes. · Вызовы и конструкции <code>repr, derive, link, GlobalMemoryStatusEx</code>
- [L62](../../../native/replay-analytics/src/lab.rs#L62) <code>fn room() -&gt; Result&lt;()&gt;</code> Waits till there is room for another engine: a series is never worth a computer that stands still. · Вызовы и конструкции <code>lock, free_memory, sleep, from_secs</code>
- [L78](../../../native/replay-analytics/src/lab.rs#L78) <code>fn Engine::drop(&amp;mut self)</code> Вызовы и конструкции <code>kill, wait, into_os_string, remove_file</code>
- [L87](../../../native/replay-analytics/src/lab.rs#L87) <code>pub fn Engine::start(image: &amp;str, name: &amp;str, more: &amp;[(&amp;str, String)]) -&gt; Result&lt;Self&gt;</code> &#96;more&#96;: what else its surroundings say (PLAY_MAPS, PLAY_NUMBERS ...). &#96;name&#96;: what its stream is called, in the folder for them. · Вызовы и конструкции <code>room, home, create_dir_all, map_err, to_string, join</code>
- [L101](../../../native/replay-analytics/src/lab.rs#L101) <code>pub fn Engine::say(&amp;mut self, line: &amp;str) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>write_all, as_bytes, flush, map_err</code>
- [L102](../../../native/replay-analytics/src/lab.rs#L102) <code>pub fn Engine::wait(&amp;mut self, what: &amp;str, seconds: u64) -&gt; Result&lt;String&gt;</code> Вызовы и конструкции <code>now, from_secs, recv_timeout, saturating_duration_since, starts_with, strip_prefix</code>
- [L114](../../../native/replay-analytics/src/lab.rs#L114) <code>pub fn Engine::go(&amp;mut self, to: Tick) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>say, wait</code>
- [L115](../../../native/replay-analytics/src/lab.rs#L115) <code>pub fn Engine::files(&amp;self, replay: &amp;Path) -&gt; Files</code>
- [L118](../../../native/replay-analytics/src/lab.rs#L118) <code>pub fn ends(files: &amp;Files, at: Tick) -&gt; Result&lt;[u64; 3]&gt;</code> Where a loop&#x27;s record ends in each of the streams: the streams are only read, so what is being written behind it does no harm. · Вызовы и конструкции <code>from_le_bytes, try_into, open, beside, map_err, to_string</code>
- [L133](../../../native/replay-analytics/src/lab.rs#L133) <code>pub fn stays(from: Tick) -&gt; Tick</code> A loop up to which the streams stay as they are when the engine goes back to &#96;from&#96;: it goes to a point it keeps (every 160 loops) and writes on from there. What is read while it plays must end before that. · Вызовы и конструкции <code>saturating_sub</code>
- [L134](../../../native/replay-analytics/src/lab.rs#L134) <code>pub fn tails(files: &amp;Files, from: Tick, until: Tick, bytes: [u64; 3]) -&gt; Result&lt;Cut&gt;</code> Вызовы и конструкции <code>ends, open, beside, map_err, to_string, saturating_sub</code>

## [native/replay-analytics/src/land.rs](../../../native/replay-analytics/src/land.rs)

What goes on beside the fights, for the client to show over the match (holo.rs): where the waves of every lane meet and which way that place

Типы и модули <code>Way, Orb, Freeze, Camp, Land, tests</code>

- [L41](../../../native/replay-analytics/src/land.rs#L41) <code>fn hits&lt;&#x27;a&gt;(c: &amp;&#x27;a Context) -&gt; impl Iterator&lt;Item = Orb&gt; + &#x27;a</code> The minions a hero of the other side had the last hit of. · Вызовы и конструкции <code>filter_map, let, lane, team, index, is_some</code>
- [L49](../../../native/replay-analytics/src/land.rs#L49) <code>pub fn freezes(c: &amp;Context) -&gt; Vec&lt;Freeze&gt;</code> The waves meet within the reach of a side&#x27;s own standing tower for longer than from wave to wave. · Вызовы и конструкции <code>filter, gates, any, stands, far, at_home</code>
- [L72](../../../native/replay-analytics/src/land.rs#L72) <code>pub fn land(c: &amp;Context) -&gt; Land</code> Вызовы и конструкции <code>let, div_ceil, end, saturating_sub, filter, round</code>
- [L88](../../../native/replay-analytics/src/land.rs#L88) <code>fn camps(c: &amp;Context) -&gt; Vec&lt;Camp&gt;</code> Вызовы и конструкции <code>let, named, number, text, place, index</code>
- [L118](../../../native/replay-analytics/src/land.rs#L118) <code>fn Land::second(&amp;self, now: f32) -&gt; Option&lt;usize&gt;</code> Вызовы и конструкции <code>then</code>
- [L120](../../../native/replay-analytics/src/land.rs#L120) <code>pub fn Land::meets(&amp;self, lane: usize, now: f32) -&gt; Option&lt;[f32; 2]&gt;</code> Where the waves of this lane meet now, between the seconds as well; none: there are not two. · Вызовы и конструкции <code>second, filter, let, fract, far, map_or</code>
- [L130](../../../native/replay-analytics/src/land.rs#L130) <code>pub fn Land::pace(&amp;self, lane: usize, now: f32, over: usize) -&gt; Option&lt;f32&gt;</code> How fast that place has moved over the last &#96;over&#96; seconds, in cells a second: above 0 towards the second side&#x27;s end. · Вызовы и конструкции <code>second, min, checked_sub, let, far, saturating_sub</code>
- [L143](../../../native/replay-analytics/src/land.rs#L143) <code>pub fn Land::experience(&amp;self, team: u8, lane: Option&lt;u8&gt;, from: f32, now: f32) -&gt; [f32; 2]</code> Of a side on a lane (none: everywhere) from &#96;from&#96; to &#96;now&#96;: taken, and left on the ground. · Вызовы и конструкции <code>filter, is_none_or, contains</code>
- [L148](../../../native/replay-analytics/src/land.rs#L148) <code>pub fn Land::frozen(&amp;self, lane: u8, now: f32) -&gt; Option&lt;&amp;Freeze&gt;</code> Вызовы и конструкции <code>find, contains</code>
- [L152](../../../native/replay-analytics/src/land.rs#L152) <code>pub fn Camp::stands(&amp;self, now: f32) -&gt; bool</code> Its mercenaries stand there; else when they will, in loops from now. None: not any more in this match. · Вызовы и конструкции <code>any</code>
- [L153](../../../native/replay-analytics/src/land.rs#L153) <code>pub fn Camp::comes(&amp;self, now: f32) -&gt; Option&lt;f32&gt;</code> Вызовы и конструкции <code>find</code>
- [L154](../../../native/replay-analytics/src/land.rs#L154) <code>pub fn Camp::last(&amp;self, now: f32) -&gt; Option&lt;(u32, u8)&gt;</code> Вызовы и конструкции <code>copied, filter, last</code>
- [L160](../../../native/replay-analytics/src/land.rs#L160) <code>fn lane(shares: &amp;[i16]) -&gt; Land</code> Вызовы и конструкции <code>to_vec</code>
- [L165](../../../native/replay-analytics/src/land.rs#L165) <code>fn the_place_moves_with_its_pace()</code> Вызовы и конструкции <code>lane, pace, abs, meets</code>
- [L172](../../../native/replay-analytics/src/land.rs#L172) <code>fn no_wave_no_place()</code> Вызовы и конструкции <code>lane, pace, meets</code>
- [L177](../../../native/replay-analytics/src/land.rs#L177) <code>fn a_camp_comes_again()</code> Вызовы и конструкции <code>stands, comes, last</code>

## [native/replay-analytics/src/lib.rs](../../../native/replay-analytics/src/lib.rs)

What a computed match tells about its play. &#96;telemetry&#96; goes over the match and tells a sink; &#96;recording&#96; is the sink the modules ask;

Типы и модули <code>a_macro, b_vision, c_fights, context, d_mechanics, e_space, f_tempo, g_mind, h_verdict, i_after, j_buttons, lab, land, lived, holo, model, parquet, patches, picture, prices, recording, report, rounds, source, telemetry, AnalyticsPipeline</code>

- [L38](../../../native/replay-analytics/src/lib.rs#L38) <code>pub fn AnalyticsPipeline&lt;&#x27;a&gt;::new(source: &amp;&#x27;a Source) -&gt; Self</code> Вызовы и конструкции <code>to_vec</code>
- [L39](../../../native/replay-analytics/src/lib.rs#L39) <code>pub fn AnalyticsPipeline&lt;&#x27;a&gt;::finish(self) -&gt; (Report, Recording&lt;&#x27;a&gt;)</code> Вызовы и конструкции <code>end, map_or, told, role, is_empty, miss</code>
- [L70](../../../native/replay-analytics/src/lib.rs#L70) <code>fn AnalyticsPipeline&lt;&#x27;_&gt;::on_tick_start(&amp;mut self, tick: Tick, world: &amp;WorldState)</code> Вызовы и конструкции <code>on_tick_start</code>
- [L71](../../../native/replay-analytics/src/lib.rs#L71) <code>fn AnalyticsPipeline&lt;&#x27;_&gt;::on_command(&amp;mut self, tick: Tick, player: PlayerId, cmd: &amp;GameCommand)</code> Вызовы и конструкции <code>on_command</code>
- [L72](../../../native/replay-analytics/src/lib.rs#L72) <code>fn AnalyticsPipeline&lt;&#x27;_&gt;::on_damage(&amp;mut self, event: &amp;DamageEvent)</code> Вызовы и конструкции <code>on_damage</code>
- [L73](../../../native/replay-analytics/src/lib.rs#L73) <code>fn AnalyticsPipeline&lt;&#x27;_&gt;::on_heal(&amp;mut self, event: &amp;HealEvent)</code> Вызовы и конструкции <code>on_heal</code>
- [L74](../../../native/replay-analytics/src/lib.rs#L74) <code>fn AnalyticsPipeline&lt;&#x27;_&gt;::on_cc_applied(&amp;mut self, event: &amp;CrowdControlEvent)</code> Вызовы и конструкции <code>on_cc_applied</code>
- [L75](../../../native/replay-analytics/src/lib.rs#L75) <code>fn AnalyticsPipeline&lt;&#x27;_&gt;::on_xp_orb_expired(&amp;mut self, event: &amp;XpExpiredEvent)</code> Вызовы и конструкции <code>on_xp_orb_expired</code>
- [L76](../../../native/replay-analytics/src/lib.rs#L76) <code>fn AnalyticsPipeline&lt;&#x27;_&gt;::on_talent_effect(&amp;mut self, event: &amp;TalentAttributionEvent)</code> Вызовы и конструкции <code>on_talent_effect</code>
- [L77](../../../native/replay-analytics/src/lib.rs#L77) <code>fn AnalyticsPipeline&lt;&#x27;_&gt;::on_tick_end(&amp;mut self, tick: Tick, world: &amp;WorldState)</code> Вызовы и конструкции <code>on_tick_end</code>
- [L80](../../../native/replay-analytics/src/lib.rs#L80) <code>pub fn analyze(source: &amp;Source) -&gt; source::Result&lt;Report&gt;</code> The report of a computed match. · Вызовы и конструкции <code>drive, finish</code>
- [L87](../../../native/replay-analytics/src/lib.rs#L87) <code>pub fn keep(source: &amp;Source, to: &amp;std::path::Path) -&gt; source::Result&lt;()&gt;</code> What a client keeps of a match: TO.report.json, TO.picture.json and TO.holo.json; the report last, so where there is one, all is there. · Вызовы и конструкции <code>drive, let, finish, picture, as_os_str, write</code>
- [L103](../../../native/replay-analytics/src/lib.rs#L103) <code>pub fn export(rec: &amp;Recording, report: &amp;Report, to: &amp;std::path::Path) -&gt; std::io::Result&lt;()&gt;</code> The series of every loop and all events as two tables: NAME.heroes.parquet and NAME.events.parquet. · Вызовы и конструкции <code>enumerate, flat_map, filter, Float, rows, write</code>

## [native/replay-analytics/src/lived.rs](../../../native/replay-analytics/src/lived.rs)

A match that went another way than its replay: from a loop on the engine played it with something changed (the laboratory, bin/fight-lab.rs).

- [L11](../../../native/replay-analytics/src/lived.rs#L11) <code>pub fn lived(source: &amp;Source, cut: Cut, keeps: &amp;[u8]) -&gt; Result&lt;Source&gt;</code> &#96;keeps&#96;: the players who still do what the replay has of them. · Вызовы и конструкции <code>retain, is_some_and, contains, clear, stream, births</code>
- [L32](../../../native/replay-analytics/src/lived.rs#L32) <code>pub fn without_replay(stream: PathBuf, map: &amp;str) -&gt; Result&lt;Source&gt;</code> A match nobody recorded: the computer&#x27;s heroes played it in the engine (&#96;--live&#96; with PLAY_COMBAT=1), there is only what the engine wrote. &#96;map&#96;: its title as a replay has it. Nobody clicked, so there are no commands; who won is not known unless a core fell. · Вызовы и конструкции <code>let, beside, stream, advance, take, find</code>
- [L58](../../../native/replay-analytics/src/lived.rs#L58) <code>fn births(from_file: Box&lt;dyn std::io::Read&gt;, from: Tick, until: Tick, types: &amp;HashMap&lt;u32, String&gt;, game: &amp;mut Game) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>map_err, to_string, enumerate, filter, is_none, flat_map</code>

## [native/replay-analytics/src/model.json](../../../native/replay-analytics/src/model.json)

Параметры модели анализа матча


## [native/replay-analytics/src/model.rs](../../../native/replay-analytics/src/model.rs)

The chance to win at a loop, from what the replay&#x27;s own events say: levels, experience, towns, who is dead, the minute. The weights are

Типы и модули <code>Model, Story</code>

- [L12](../../../native/replay-analytics/src/model.rs#L12) <code>pub fn Model::own() -&gt; Self</code> Вызовы и конструкции <code>from_str, unwrap_or_default</code>
- [L13](../../../native/replay-analytics/src/model.rs#L13) <code>pub fn Model::chance(&amp;self, f: &amp;[f64; FEATURES]) -&gt; f64</code> Вызовы и конструкции <code>zip, exp</code>
- [L18](../../../native/replay-analytics/src/model.rs#L18) <code>pub fn Story::of(g: &amp;Game) -&gt; Self</code> Вызовы и конструкции <code>find, named, team, number, last, is_none_or</code>
- [L34](../../../native/replay-analytics/src/model.rs#L34) <code>pub fn Story::told(&amp;self) -&gt; impl Iterator&lt;Item = u32&gt; + &#x27;_</code> The loops the replay tells the experience of both sides at.
- [L36](../../../native/replay-analytics/src/model.rs#L36) <code>pub fn Story::features(&amp;self, t: u32, xp: Option&lt;(f64, f64)&gt;) -&gt; [f64; FEATURES]</code> &#96;xp&#96;: the experience of both now, when it is known better than by the minute. The first side&#x27;s against the other&#x27;s: for the other side all signs turn, so there is no weight that is not one of these. · Вызовы и конструкции <code>partition_point, last, map_or, saturating_sub, filter, count</code>

## [native/replay-analytics/src/parquet.rs](../../../native/replay-analytics/src/parquet.rs)

Tables by columns, in the open Parquet format (parquet-format 2.x, thrift compact): one row group, plain values, nothing packed. Written

Типы и модули <code>Column, Thrift</code>

- [L7](../../../native/replay-analytics/src/parquet.rs#L7) <code>fn Column::len(&amp;self) -&gt; usize</code> Вызовы и конструкции <code>Int, Float, Text</code>
- [L8](../../../native/replay-analytics/src/parquet.rs#L8) <code>fn Column::kind(&amp;self) -&gt; i64</code> Вызовы и конструкции <code>Int, Float, Text</code>
- [L10](../../../native/replay-analytics/src/parquet.rs#L10) <code>fn Column::ends(&amp;self) -&gt; Option&lt;(Vec&lt;u8&gt;, Vec&lt;u8&gt;)&gt;</code> The least and the most. · Вызовы и конструкции <code>Int, min, to_le_bytes, to_vec, max, Float</code>
- [L17](../../../native/replay-analytics/src/parquet.rs#L17) <code>fn Column::bytes(&amp;self) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>Int, flat_map, to_le_bytes, Float, Text, into_iter</code>
- [L29](../../../native/replay-analytics/src/parquet.rs#L29) <code>fn Thrift::varint(&amp;mut self, mut v: u64)</code>
- [L30](../../../native/replay-analytics/src/parquet.rs#L30) <code>fn Thrift::zigzag(&amp;mut self, v: i64)</code> Вызовы и конструкции <code>varint</code>
- [L31](../../../native/replay-analytics/src/parquet.rs#L31) <code>fn Thrift::begin(&amp;mut self)</code>
- [L32](../../../native/replay-analytics/src/parquet.rs#L32) <code>fn Thrift::end(&amp;mut self)</code> Вызовы и конструкции <code>pop</code>
- [L33](../../../native/replay-analytics/src/parquet.rs#L33) <code>fn Thrift::field(&amp;mut self, id: i16, kind: u8)</code> Вызовы и конструкции <code>last_mut</code>
- [L34](../../../native/replay-analytics/src/parquet.rs#L34) <code>fn Thrift::i32(&amp;mut self, id: i16, v: i64)</code> Вызовы и конструкции <code>field, zigzag</code>
- [L35](../../../native/replay-analytics/src/parquet.rs#L35) <code>fn Thrift::i64(&amp;mut self, id: i16, v: i64)</code> Вызовы и конструкции <code>field, zigzag</code>
- [L36](../../../native/replay-analytics/src/parquet.rs#L36) <code>fn Thrift::text(&amp;mut self, id: i16, v: &amp;str)</code> Вызовы и конструкции <code>field, string</code>
- [L37](../../../native/replay-analytics/src/parquet.rs#L37) <code>fn Thrift::bytes(&amp;mut self, v: &amp;[u8])</code> Вызовы и конструкции <code>varint, extend_from_slice</code>
- [L38](../../../native/replay-analytics/src/parquet.rs#L38) <code>fn Thrift::string(&amp;mut self, v: &amp;str)</code> Вызовы и конструкции <code>varint, extend_from_slice, as_bytes</code>
- [L39](../../../native/replay-analytics/src/parquet.rs#L39) <code>fn Thrift::list(&amp;mut self, id: i16, kind: u8, n: usize)</code> Вызовы и конструкции <code>field, varint</code>
- [L41](../../../native/replay-analytics/src/parquet.rs#L41) <code>pub fn write(path: &amp;std::path::Path, columns: &amp;[(&amp;str, Column)]) -&gt; std::io::Result&lt;()&gt;</code> Вызовы и конструкции <code>first, map_or, to_vec, let, bytes, begin</code>

## [native/replay-analytics/src/patches.rs](../../../native/replay-analytics/src/patches.rs)

Two versions of the game side by side, each in a process of its own: nothing is started twice. First the numbers of the balance as each engine

Типы и модули <code>Data, Numbers, Outcome, Changed, Pair, Stage, Compared, Asked</code>

- [L37](../../../native/replay-analytics/src/patches.rs#L37) <code>fn Stage::open(build: u32) -&gt; Result&lt;Self&gt;</code> Вызовы и конструкции <code>home, start, image_of, to_string, say, display</code>
- [L55](../../../native/replay-analytics/src/patches.rs#L55) <code>fn Stage::put(&amp;mut self, hero: &amp;str, against: &amp;str, level: u32, talents: &amp;str) -&gt; Result&lt;[u32; 2]&gt;</code> The hero and the target stand at &#96;BEGINS&#96;; the trials after it go back there. · Вызовы и конструкции <code>clear, say, join</code>
- [L63](../../../native/replay-analytics/src/patches.rs#L63) <code>fn Stage::trial(&amp;mut self, does: &amp;[String], long: Tick, tags: [u32; 2]) -&gt; Result&lt;Outcome&gt;</code> Вызовы и конструкции <code>clear, say, files, let, stream, advance</code>
- [L94](../../../native/replay-analytics/src/patches.rs#L94) <code>fn Stage::trials(&amp;mut self, hero: &amp;str, against: &amp;str, level: u32, duels: u32) -&gt; Result&lt;Vec&lt;(String, Outcome)&gt;&gt;</code> Вызовы и конструкции <code>filter, unwrap_or_default, is_empty, enumerate, put, trial</code>
- [L113](../../../native/replay-analytics/src/patches.rs#L113) <code>fn owner(data: &amp;Data, entry: &amp;str) -&gt; String</code> Whose an entry of the data is: said by the walk over the heroes&#x27; buttons, else by the longest name of a hero it begins with. · Вызовы и конструкции <code>filter, contains_key, as_str, find, first, flat_map</code>
- [L119](../../../native/replay-analytics/src/patches.rs#L119) <code>pub fn percent(old: f64, new: f64) -&gt; Option&lt;f64&gt;</code> Вызовы и конструкции <code>then, round, abs</code>
- [L133](../../../native/replay-analytics/src/patches.rs#L133) <code>fn Asked::default() -&gt; Self</code>
- [L136](../../../native/replay-analytics/src/patches.rs#L136) <code>pub fn compare(asked: &amp;Asked, tell: &amp;dyn Fn(usize, usize, &amp;str)) -&gt; Result&lt;Compared&gt;</code> &#96;tell&#96;: how many of how many heroes are done, and the last one&#x27;s name. · Вызовы и конструкции <code>let, scope, spawn, open, join, unwrap_or</code>

## [native/replay-analytics/src/picture.rs](../../../native/replay-analytics/src/picture.rs)

What a map beside the report needs: the ground, the buildings, and for every moment where the ten were, how they came there and what

Типы и модули <code>Building, Standing, Scene, Picture</code>

- [L26](../../../native/replay-analytics/src/picture.rs#L26) <code>pub fn picture(rec: &amp;Recording, report: &amp;Report) -&gt; Picture</code> Вызовы и конструкции <code>round, cut, is_empty, saturating_sub, max, filter</code>

## [native/replay-analytics/src/prices.rs](../../../native/replay-analytics/src/prices.rs)

What a press was worth: the engine plays the match by its record, goes back to where a button was pressed and plays the same seconds without it.

Типы и модули <code>Stand, Priced, Way, Item, Asked</code>

- [L30](../../../native/replay-analytics/src/prices.rs#L30) <code>fn went_off(files: &amp;Files, tags: &amp;[(u8, u8, Vec&lt;u32&gt;)], player: u8, clocks: &amp;[String], from: Tick, until: Tick) -&gt; Result&lt;Vec&lt;Tick&gt;&gt;</code> The loops in which the player&#x27;s ability went off, whatever was asked for. · Вызовы и конструкции <code>stream, advance, any, contains, begun, is_some_and</code>
- [L43](../../../native/replay-analytics/src/prices.rs#L43) <code>fn stand(files: &amp;Files, tags: &amp;[(u8, u8, Vec&lt;u32&gt;)], player: u8, from: Tick, until: Tick) -&gt; Result&lt;Stand&gt;</code> Read from the laboratory&#x27;s own stream while its engine stands still. &#96;tags&#96;: the units each hero has in the match. · Вызовы и конструкции <code>find, contains, stream, tails, ends, map_err</code>
- [L68](../../../native/replay-analytics/src/prices.rs#L68) <code>fn agrees(rec: &amp;Recording, player: u8, until: Tick, s: &amp;Stand) -&gt; bool</code> The same from the match as it was analysed: the fight repeated by the laboratory has to agree with it. · Вызовы и конструкции <code>hero, team, sum, abs</code>
- [L76](../../../native/replay-analytics/src/prices.rs#L76) <code>fn Asked::default() -&gt; Self</code> Вызовы и конструкции <code>image_of</code>
- [L79](../../../native/replay-analytics/src/prices.rs#L79) <code>pub fn price(files: Files, asked: &amp;Asked, tell: &amp;dyn Fn(usize, usize)) -&gt; Result&lt;Vec&lt;Priced&gt;&gt;</code> &#96;files&#96;: the whole match, played and written. &#96;tell&#96;: how many of how many presses are done. · Вызовы и конструкции <code>open, drive, let, finish, split, any</code>

## [native/replay-analytics/src/recording.rs](../../../native/replay-analytics/src/recording.rs)

Подготовка записи матча, привязка объектов и эффектов

Типы и модули <code>Use, Missile, Front, Structure, Lane, Recording</code>

- [L19](../../../native/replay-analytics/src/recording.rs#L19) <code>pub fn Structure::stands(&amp;self, at: Tick) -&gt; bool</code>
- [L55](../../../native/replay-analytics/src/recording.rs#L55) <code>pub fn index(player: PlayerId) -&gt; Option&lt;usize&gt;</code> Вызовы и конструкции <code>contains, then</code>
- [L60](../../../native/replay-analytics/src/recording.rs#L60) <code>pub fn Recording&lt;&#x27;a&gt;::new(source: &amp;&#x27;a Source) -&gt; Self</code> Вызовы и конструкции <code>let, enumerate, filter, is_empty, min_by_key, map_or</code>
- [L84](../../../native/replay-analytics/src/recording.rs#L84) <code>pub fn Recording&lt;&#x27;a&gt;::lane(&amp;self, tag: u32) -&gt; Option&lt;usize&gt;</code> The lane a minion walks. · Вызовы и конструкции <code>copied</code>
- [L86](../../../native/replay-analytics/src/recording.rs#L86) <code>pub fn Recording&lt;&#x27;a&gt;::heroic_ready(&amp;self, player: PlayerId, ability: usize, tick: Tick) -&gt; bool</code> Whether the ability could be used at that loop. · Вызовы и конструкции <code>is_some_and, partition_point</code>
- [L88](../../../native/replay-analytics/src/recording.rs#L88) <code>pub fn Recording&lt;&#x27;a&gt;::xp(&amp;self, team: u8, tick: Tick) -&gt; f32</code> The experience a side has at a loop. · Вызовы и конструкции <code>of_team, hero, fold</code>
- [L90](../../../native/replay-analytics/src/recording.rs#L90) <code>pub fn Recording&lt;&#x27;a&gt;::pressed(&amp;self, player: PlayerId, effect: u32) -&gt; bool</code> Whether an effect is of a button the hero presses, not of a trait, a globe or a well. · Вызовы и конструкции <code>let, any, as_str, contains_key</code>
- [L96](../../../native/replay-analytics/src/recording.rs#L96) <code>pub fn Recording&lt;&#x27;a&gt;::own_heal(&amp;self, player: PlayerId, effect: u32) -&gt; bool</code> Whether a heal is the hero&#x27;s own doing. A globe, a well, the stone and the hall heal several heroes who have nothing else in common; the game&#x27;s own score leaves them out as well. · Вызовы и конструкции <code>filter, is_some_and, as_str, index, is_some, contains</code>
- [L101](../../../native/replay-analytics/src/recording.rs#L101) <code>pub fn Recording&lt;&#x27;a&gt;::sees_hero(&amp;self, player: PlayerId, tick: Tick) -&gt; bool</code> Whether the other side sees that hero&#x27;s ground. · Вызовы и конструкции <code>hero</code>
- [L102](../../../native/replay-analytics/src/recording.rs#L102) <code>pub fn Recording&lt;&#x27;a&gt;::end(&amp;self) -&gt; Tick</code>
- [L103](../../../native/replay-analytics/src/recording.rs#L103) <code>pub fn Recording&lt;&#x27;a&gt;::at(&amp;self, tick: Tick) -&gt; &amp;[HeroState; 10]</code> Вызовы и конструкции <code>saturating_sub, min</code>
- [L104](../../../native/replay-analytics/src/recording.rs#L104) <code>pub fn Recording&lt;&#x27;a&gt;::hero(&amp;self, player: PlayerId, tick: Tick) -&gt; &amp;HeroState</code>
- [L105](../../../native/replay-analytics/src/recording.rs#L105) <code>pub fn Recording&lt;&#x27;a&gt;::team(&amp;self, player: PlayerId) -&gt; Option&lt;u8&gt;</code> Вызовы и конструкции <code>team</code>
- [L106](../../../native/replay-analytics/src/recording.rs#L106) <code>pub fn Recording&lt;&#x27;a&gt;::gates(&amp;self) -&gt; Tick</code>
- [L107](../../../native/replay-analytics/src/recording.rs#L107) <code>pub fn Recording&lt;&#x27;a&gt;::of_team(&amp;self, team: u8) -&gt; impl Iterator&lt;Item = PlayerId&gt; + &#x27;_</code> Вызовы и конструкции <code>filter</code>
- [L108](../../../native/replay-analytics/src/recording.rs#L108) <code>pub fn Recording&lt;&#x27;a&gt;::ability(&amp;self, u: &amp;Use) -&gt; &amp;Ability</code>
- [L109](../../../native/replay-analytics/src/recording.rs#L109) <code>pub fn Recording&lt;&#x27;a&gt;::unit_kind(&amp;self, player: PlayerId) -&gt; Option&lt;&amp;UnitKind&gt;</code>
- [L110](../../../native/replay-analytics/src/recording.rs#L110) <code>pub fn Recording&lt;&#x27;a&gt;::role(&amp;self, player: PlayerId) -&gt; &amp;str</code> Вызовы и конструкции <code>map_or</code>
- [L112](../../../native/replay-analytics/src/recording.rs#L112) <code>pub fn Recording&lt;&#x27;a&gt;::base(&amp;self, team: u8) -&gt; [f32; 2]</code> Where a hero comes back to life: the middle of its side&#x27;s returns, else where it was born. · Вызовы и конструкции <code>of_team, filter_map, find, max</code>
- [L118](../../../native/replay-analytics/src/recording.rs#L118) <code>pub fn Recording&lt;&#x27;a&gt;::beyond(&amp;self, team: u8, at: [f32; 2]) -&gt; bool</code> Whether a place lies on the other side&#x27;s half: nearer to its base than to one&#x27;s own. · Вызовы и конструкции <code>far, base</code>
- [L120](../../../native/replay-analytics/src/recording.rs#L120) <code>pub fn Recording&lt;&#x27;a&gt;::clocks(&amp;self, player: PlayerId, ability: &amp;str) -&gt; Vec&lt;String&gt;</code> The cooldowns and charges that begin when a player uses this ability, by the names the facts have for them. · Вызовы и конструкции <code>filter</code>
- [L122](../../../native/replay-analytics/src/recording.rs#L122) <code>pub fn Recording&lt;&#x27;a&gt;::asks(&amp;self, player: PlayerId, ability: &amp;str, from: Tick, until: Tick) -&gt; Vec&lt;Tick&gt;</code> The loops in which a player asked for this ability: people press a button more than once. · Вызовы и конструкции <code>clocks, filter, is_some_and, contains</code>
- [L126](../../../native/replay-analytics/src/recording.rs#L126) <code>pub fn Recording&lt;&#x27;a&gt;::deaths(&amp;self) -&gt; impl Iterator&lt;Item = (Tick, PlayerId, Vec&lt;PlayerId&gt;, [f32; 2])&gt; + &#x27;_</code> Вызовы и конструкции <code>named, number, all, filter, place</code>
- [L130](../../../native/replay-analytics/src/recording.rs#L130) <code>pub fn Recording&lt;&#x27;a&gt;::dead_spans(&amp;self, player: PlayerId) -&gt; Vec&lt;(Tick, Tick)&gt;</code> The loops a hero lay dead. · Вызовы и конструкции <code>let, enumerate, end</code>
- [L140](../../../native/replay-analytics/src/recording.rs#L140) <code>pub fn Recording&lt;&#x27;a&gt;::heroic(&amp;self, player: PlayerId) -&gt; Option&lt;(Tick, usize)&gt;</code> Uses of the ultimate of a hero, and since when it can be used at all: the talent of the fourth tier is chosen. · Вызовы и конструкции <code>named, filter, number, nth, find, ability</code>
- [L149](../../../native/replay-analytics/src/recording.rs#L149) <code>fn lanes(game: &amp;Game, minion: impl Fn(&amp;str) -&gt; bool) -&gt; (Vec&lt;Lane&gt;, HashMap&lt;u32, usize&gt;)</code> The lanes from above to below as the map has them, their ends, and the lane of every unit that walks one. The script numbers the lanes (TownStructureInit, Lane); the places where a side&#x27;s minions are born fall into as many groups, a few steps apart within one. · Вызовы и конструкции <code>named, entry, number, or_default, place, into_iter</code>
- [L195](../../../native/replay-analytics/src/recording.rs#L195) <code>fn Recording&lt;&#x27;_&gt;::on_tick_start(&amp;mut self, tick: Tick, world: &amp;WorldState)</code> Вызовы и конструкции <code>is_empty, end, last, copied, unwrap_or_default</code>
- [L203](../../../native/replay-analytics/src/recording.rs#L203) <code>fn Recording&lt;&#x27;_&gt;::on_command(&amp;mut self, tick: Tick, player: PlayerId, cmd: &amp;GameCommand)</code>
- [L204](../../../native/replay-analytics/src/recording.rs#L204) <code>fn Recording&lt;&#x27;_&gt;::on_damage(&amp;mut self, e: &amp;DamageEvent)</code>
- [L205](../../../native/replay-analytics/src/recording.rs#L205) <code>fn Recording&lt;&#x27;_&gt;::on_heal(&amp;mut self, e: &amp;HealEvent)</code> Вызовы и конструкции <code>index, entry, or_default</code>
- [L209](../../../native/replay-analytics/src/recording.rs#L209) <code>fn Recording&lt;&#x27;_&gt;::on_cc_applied(&amp;mut self, e: &amp;CrowdControlEvent)</code>
- [L210](../../../native/replay-analytics/src/recording.rs#L210) <code>fn Recording&lt;&#x27;_&gt;::on_xp_orb_expired(&amp;mut self, e: &amp;XpExpiredEvent)</code>
- [L211](../../../native/replay-analytics/src/recording.rs#L211) <code>fn Recording&lt;&#x27;_&gt;::on_talent_effect(&amp;mut self, e: &amp;TalentAttributionEvent)</code>
- [L212](../../../native/replay-analytics/src/recording.rs#L212) <code>fn Recording&lt;&#x27;_&gt;::on_tick_end(&amp;mut self, tick: Tick, world: &amp;WorldState)</code> Вызовы и конструкции <code>position, let, filter, partition_point, any, is_some_and</code>

## [native/replay-analytics/src/report.rs](../../../native/replay-analytics/src/report.rs)

The report: numbers of the ten players and of the two sides, moments, curves, and what could not be told and why. Every number says of

Типы и модули <code>Module, Unit, Better, Metric, Moment, Series, Heat, Player, Missing, Fight, Report, Talent, Outline</code>

- [L13](../../../native/replay-analytics/src/report.rs#L13) <code>pub fn Module::title(self) -&gt; &amp;&#x27;static str</code>
- [L72](../../../native/replay-analytics/src/report.rs#L72) <code>pub fn Report::players(&amp;mut self, module: Module, o: Outline, of: impl FnMut(u8) -&gt; Option&lt;f64&gt;)</code> Вызовы и конструкции <code>made</code>
- [L73](../../../native/replay-analytics/src/report.rs#L73) <code>pub fn Report::teams(&amp;mut self, module: Module, o: Outline, of: impl FnMut(u8) -&gt; Option&lt;f64&gt;)</code> Вызовы и конструкции <code>made</code>
- [L74](../../../native/replay-analytics/src/report.rs#L74) <code>pub fn Report::miss(&amp;mut self, module: Module, what: &amp;str, why: &amp;str)</code>
- [L75](../../../native/replay-analytics/src/report.rs#L75) <code>pub fn Report::metric(&amp;self, id: &amp;str) -&gt; Option&lt;&amp;Metric&gt;</code> Вызовы и конструкции <code>find</code>
- [L76](../../../native/replay-analytics/src/report.rs#L76) <code>pub fn Report::clock(&amp;self, tick: u32) -&gt; String</code> Вызовы и конструкции <code>clock</code>
- [L78](../../../native/replay-analytics/src/report.rs#L78) <code>fn made(module: Module, o: Outline) -&gt; Metric</code>
- [L80](../../../native/replay-analytics/src/report.rs#L80) <code>pub fn round(v: f64) -&gt; f64</code> A report says no more digits than mean something; it is the same text every time. · Вызовы и конструкции <code>round</code>
- [L81](../../../native/replay-analytics/src/report.rs#L81) <code>pub fn clock(tick: u32, gates: u32) -&gt; String</code> Вызовы и конструкции <code>div_euclid, abs</code>
- [L82](../../../native/replay-analytics/src/report.rs#L82) <code>pub fn percent(part: f64, whole: f64) -&gt; Option&lt;f64&gt;</code> Вызовы и конструкции <code>then</code>
- [L83](../../../native/replay-analytics/src/report.rs#L83) <code>pub fn mean(all: &amp;[f64]) -&gt; Option&lt;f64&gt;</code> Вызовы и конструкции <code>is_empty, then</code>
- [L84](../../../native/replay-analytics/src/report.rs#L84) <code>pub fn median(all: &amp;[f64]) -&gt; Option&lt;f64&gt;</code> Вызовы и конструкции <code>to_vec, sort_by, is_empty, then</code>

## [native/replay-analytics/src/rounds.rs](../../../native/replay-analytics/src/rounds.rs)

A fight of a replay gone through again and again, without a picture: an engine of its own opens the replay, goes to the moment, and from there on

Типы и модули <code>Part, Asked, Round, Told, tests</code>

- [L26](../../../native/replay-analytics/src/rounds.rs#L26) <code>fn Round::side&lt;T: Copy + std::iter::Sum&lt;T&gt;&gt;(all: &amp;[T], side: usize) -&gt; T</code> Вызовы и конструкции <code>skip, take, copied, sum</code>
- [L27](../../../native/replay-analytics/src/rounds.rs#L27) <code>pub fn Round::dead(&amp;self, side: usize) -&gt; u32</code> Вызовы и конструкции <code>side</code>
- [L28](../../../native/replay-analytics/src/rounds.rs#L28) <code>pub fn Round::dealt(&amp;self, side: usize) -&gt; f32</code> Вызовы и конструкции <code>side</code>
- [L29](../../../native/replay-analytics/src/rounds.rs#L29) <code>pub fn Round::life(&amp;self, side: usize) -&gt; f32</code> Вызовы и конструкции <code>side</code>
- [L31](../../../native/replay-analytics/src/rounds.rs#L31) <code>pub fn Round::winner(&amp;self) -&gt; Option&lt;usize&gt;</code> Who has lost fewer heroes; with the same losses nobody. · Вызовы и конструкции <code>dead, cmp</code>
- [L34](../../../native/replay-analytics/src/rounds.rs#L34) <code>fn end_of(files: &amp;Files, heroes: &amp;[Hero], from: Tick, until: Tick) -&gt; Result&lt;Round&gt;</code> Read from the laboratory&#x27;s own stream while its engine stands still. · Вызовы и конструкции <code>find, contains, tails, ends, stream, map_err</code>
- [L57](../../../native/replay-analytics/src/rounds.rs#L57) <code>pub fn play(replay: &amp;Path, asked: &amp;Asked, tell: &amp;mut dyn FnMut(usize, usize, &amp;Told)) -&gt; Result&lt;Told&gt;</code> &#96;tell&#96;: how many of how many rounds are done, that of the record among them, and what is known so far. · Вызовы и конструкции <code>read, schema, clamp, let, copied, unwrap_or_default</code>
- [L93](../../../native/replay-analytics/src/rounds.rs#L93) <code>pub fn bounds(won: f32, many: usize) -&gt; [f32; 2]</code> Between which shares the true one lies, for 95 of 100 such series (Wilson). · Вызовы и конструкции <code>let, sqrt, max, min</code>
- [L105](../../../native/replay-analytics/src/rounds.rs#L105) <code>fn who_lost_fewer_has_won()</code> Вызовы и конструкции <code>to_vec, round, winner</code>

## [native/replay-analytics/src/source.rs](../../../native/replay-analytics/src/source.rs)

What a match is read from: the replay itself (hots-formats), the engine&#x27;s stream of units (hots-hsim), its facts (cooldowns, buffs, orders:

Типы и модули <code>Result, Bytes, Count, Charge, Buff, Order, UnitFacts, Facts, Change, FactsReader, DamageRecord, HealRecord, Fight, Arms, Sight, CombatReader, UnitKind, Ability, HeroKind, Catalog, Stat, Born, Input, Command, Hero, Game, Files, Cut</code>

- [L12](../../../native/replay-analytics/src/source.rs#L12) <code>fn text_of(e: impl std::fmt::Display) -&gt; String</code> Вызовы и конструкции <code>to_string</code>
- [L19](../../../native/replay-analytics/src/source.rs#L19) <code>fn Bytes::new(from: Box&lt;dyn Read&gt;, name: &amp;str, magic: &amp;[u8; 8]) -&gt; Result&lt;Self&gt;</code> Вызовы и конструкции <code>with_capacity, read_exact, map_err</code>
- [L27](../../../native/replay-analytics/src/source.rs#L27) <code>fn Bytes::get&lt;const N: usize&gt;(&amp;mut self) -&gt; Result&lt;[u8; N]&gt;</code> Вызовы и конструкции <code>read_exact, map_err</code>
- [L33](../../../native/replay-analytics/src/source.rs#L33) <code>fn Bytes::u8(&amp;mut self) -&gt; Result&lt;u8&gt;</code>
- [L34](../../../native/replay-analytics/src/source.rs#L34) <code>fn Bytes::u16(&amp;mut self) -&gt; Result&lt;u16&gt;</code> Вызовы и конструкции <code>from_le_bytes</code>
- [L35](../../../native/replay-analytics/src/source.rs#L35) <code>fn Bytes::u32(&amp;mut self) -&gt; Result&lt;u32&gt;</code> Вызовы и конструкции <code>from_le_bytes</code>
- [L36](../../../native/replay-analytics/src/source.rs#L36) <code>fn Bytes::i32(&amp;mut self) -&gt; Result&lt;i32&gt;</code> Вызовы и конструкции <code>from_le_bytes</code>
- [L37](../../../native/replay-analytics/src/source.rs#L37) <code>fn Bytes::text(&amp;mut self) -&gt; Result&lt;String&gt;</code> Вызовы и конструкции <code>read_exact, map_err, from_utf8_lossy, into_owned</code>
- [L44](../../../native/replay-analytics/src/source.rs#L44) <code>fn Bytes::tag(&amp;mut self) -&gt; Result&lt;Option&lt;u8&gt;&gt;</code> The next record&#x27;s tag, none at the end. · Вызовы и конструкции <code>read, map_err, then_some</code>
- [L58](../../../native/replay-analytics/src/source.rs#L58) <code>pub fn Count::at_loop(&amp;self, now: u32) -&gt; i32</code> Вызовы и конструкции <code>saturating_sub, max</code>
- [L70](../../../native/replay-analytics/src/source.rs#L70) <code>pub fn order_point(o: &amp;Option&lt;Order&gt;) -&gt; Option&lt;[f32; 2]&gt;</code> Where an order to walk or to act goes. · Вызовы и конструкции <code>filter, cells</code>
- [L87](../../../native/replay-analytics/src/source.rs#L87) <code>pub fn FactsReader::new(from: Box&lt;dyn Read&gt;) -&gt; Result&lt;Self&gt;</code> Вызовы и конструкции <code>tag, u32, u16, text</code>
- [L99](../../../native/replay-analytics/src/source.rs#L99) <code>pub fn FactsReader::end_of(mut self, at: u32, whole: u64) -&gt; Result&lt;u64&gt;</code> Where the records of the loops up to &#96;at&#96; end in a stream &#96;whole&#96; bytes long: the next loop&#x27;s begin with five bytes that are read already. · Вызовы и конструкции <code>advance, is_some</code>
- [L101](../../../native/replay-analytics/src/source.rs#L101) <code>pub fn FactsReader::advance(&amp;mut self, to: u32, changes: &amp;mut Vec&lt;(u32, Change)&gt;) -&gt; Result&lt;()&gt;</code> The facts as they are after the loop &#96;to&#96;; every change goes to &#96;changes&#96; with its unit. · Вызовы и конструкции <code>is_some_and, take, unwrap_or, tag, u32, let</code>
- [L170](../../../native/replay-analytics/src/source.rs#L170) <code>pub fn cells(v: i32) -&gt; f32</code>
- [L172](../../../native/replay-analytics/src/source.rs#L172) <code>pub fn CombatReader::new(from: Box&lt;dyn Read&gt;) -&gt; Result&lt;Self&gt;</code> Вызовы и конструкции <code>tag, u32</code>
- [L177](../../../native/replay-analytics/src/source.rs#L177) <code>pub fn CombatReader::end_of(mut self, at: u32, whole: u64) -&gt; Result&lt;u64&gt;</code> Вызовы и конструкции <code>advance, is_some</code>
- [L178](../../../native/replay-analytics/src/source.rs#L178) <code>pub fn CombatReader::advance(&amp;mut self, to: u32, fights: &amp;mut Vec&lt;Fight&gt;) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>is_some_and, take, unwrap_or, tag, u32, text</code>
- [L211](../../../native/replay-analytics/src/source.rs#L211) <code>pub fn UnitKind::has(&amp;self, what: &amp;str) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L237](../../../native/replay-analytics/src/source.rs#L237) <code>pub fn engine_tag(index: u64, recycle: u64) -&gt; u32</code> ---------------------------------------------------------------- the replay The tracker&#x27;s unit (index &lt;&lt; 18 &#124; recycle) as the engine&#x27;s tag (index &lt;&lt; 22 &#124; recycle), as in the stream.
- [L238](../../../native/replay-analytics/src/source.rs#L238) <code>pub fn blob(value: &amp;Value) -&gt; String</code> Вызовы и конструкции <code>String, from_utf8_lossy, as_array, into_iter, flatten, filter_map</code>
- [L247](../../../native/replay-analytics/src/source.rs#L247) <code>fn Stat::of(at: u32, p: &amp;Value) -&gt; Self</code> Вызовы и конструкции <code>as_array, cloned, unwrap_or_default, pairs, into_iter, blob</code>
- [L252](../../../native/replay-analytics/src/source.rs#L252) <code>pub fn Stat::all&lt;&#x27;a&gt;(&amp;&#x27;a self, key: &amp;&#x27;a str) -&gt; impl Iterator&lt;Item = f64&gt; + &#x27;a</code> Вызовы и конструкции <code>filter</code>
- [L253](../../../native/replay-analytics/src/source.rs#L253) <code>pub fn Stat::number(&amp;self, key: &amp;str) -&gt; f64</code> Вызовы и конструкции <code>all, next, unwrap_or</code>
- [L254](../../../native/replay-analytics/src/source.rs#L254) <code>pub fn Stat::text(&amp;self, key: &amp;str) -&gt; &amp;str</code> Вызовы и конструкции <code>find, map_or</code>
- [L255](../../../native/replay-analytics/src/source.rs#L255) <code>pub fn Stat::place(&amp;self) -&gt; [f32; 2]</code> Вызовы и конструкции <code>number</code>
- [L288](../../../native/replay-analytics/src/source.rs#L288) <code>pub fn Game::named&lt;&#x27;a&gt;(&amp;&#x27;a self, name: &amp;&#x27;a str) -&gt; impl Iterator&lt;Item = &amp;&#x27;a Stat&gt; + &#x27;a</code> Вызовы и конструкции <code>filter</code>
- [L289](../../../native/replay-analytics/src/source.rs#L289) <code>pub fn Game::read(replay: &amp;Path, schema: &amp;ReplaySchema) -&gt; Result&lt;Self&gt;</code> Вызовы и конструкции <code>open, map_err, as_array, cloned, unwrap_or_default, blob</code>
- [L350](../../../native/replay-analytics/src/source.rs#L350) <code>pub fn Files::beside(&amp;self, end: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>into_os_string</code>
- [L351](../../../native/replay-analytics/src/source.rs#L351) <code>fn Files::open(&amp;self, end: &amp;str) -&gt; Result&lt;File&gt;</code> Вызовы и конструкции <code>open, beside, map_err</code>
- [L353](../../../native/replay-analytics/src/source.rs#L353) <code>pub fn Files::stream(&amp;self, end: &amp;str, cut: Option&lt;&amp;Cut&gt;) -&gt; Result&lt;Box&lt;dyn Read&gt;&gt;</code> One of the streams: all of it, or its beginning with what a run has written after it. · Вызовы и конструкции <code>open, position, ok_or, take, chain</code>
- [L358](../../../native/replay-analytics/src/source.rs#L358) <code>pub fn Files::whole(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>exists, all, beside</code>
- [L365](../../../native/replay-analytics/src/source.rs#L365) <code>pub fn schema() -&gt; Result&lt;ReplaySchema&gt;</code> Вызовы и конструкции <code>from_str, map_err</code>

## [native/replay-analytics/src/telemetry.rs](../../../native/replay-analytics/src/telemetry.rs)

The match, loop after loop: &#96;drive&#96; reads the streams once and tells a sink what happens. Which sink it is, is known when the program is

Типы и модули <code>Tick, PlayerId, GameCommand, DamageEvent, HealEvent, CrowdControlEvent, XpExpiredEvent, TalentAttributionEvent, HeroState, WorldState, TelemetrySink, NoopSink, Source</code>

- [L40](../../../native/replay-analytics/src/telemetry.rs#L40) <code>pub fn WorldState&lt;&#x27;_&gt;::unit(&amp;self, tag: u32) -&gt; Option&lt;&amp;UnitRecord&gt;</code>
- [L41](../../../native/replay-analytics/src/telemetry.rs#L41) <code>pub fn WorldState&lt;&#x27;_&gt;::kind(&amp;self, r: &amp;UnitRecord) -&gt; &amp;str</code> Вызовы и конструкции <code>map_or</code>
- [L45](../../../native/replay-analytics/src/telemetry.rs#L45) <code>fn on_tick_start(&amp;mut self, _tick: Tick, _world: &amp;WorldState)</code>
- [L46](../../../native/replay-analytics/src/telemetry.rs#L46) <code>fn on_command(&amp;mut self, _tick: Tick, _player: PlayerId, _cmd: &amp;GameCommand)</code>
- [L47](../../../native/replay-analytics/src/telemetry.rs#L47) <code>fn on_damage(&amp;mut self, _event: &amp;DamageEvent)</code>
- [L48](../../../native/replay-analytics/src/telemetry.rs#L48) <code>fn on_heal(&amp;mut self, _event: &amp;HealEvent)</code>
- [L49](../../../native/replay-analytics/src/telemetry.rs#L49) <code>fn on_cc_applied(&amp;mut self, _event: &amp;CrowdControlEvent)</code>
- [L50](../../../native/replay-analytics/src/telemetry.rs#L50) <code>fn on_xp_orb_expired(&amp;mut self, _event: &amp;XpExpiredEvent)</code>
- [L51](../../../native/replay-analytics/src/telemetry.rs#L51) <code>fn on_talent_effect(&amp;mut self, _event: &amp;TalentAttributionEvent)</code>
- [L52](../../../native/replay-analytics/src/telemetry.rs#L52) <code>fn on_tick_end(&amp;mut self, _tick: Tick, _world: &amp;WorldState)</code>
- [L58](../../../native/replay-analytics/src/telemetry.rs#L58) <code>pub fn alive(r: &amp;UnitRecord) -&gt; bool</code>
- [L59](../../../native/replay-analytics/src/telemetry.rs#L59) <code>pub fn place(r: &amp;UnitRecord) -&gt; [f32; 2]</code> Вызовы и конструкции <code>cells</code>
- [L60](../../../native/replay-analytics/src/telemetry.rs#L60) <code>pub fn far(a: [f32; 2], b: [f32; 2]) -&gt; f32</code> Вызовы и конструкции <code>powi, sqrt</code>
- [L66](../../../native/replay-analytics/src/telemetry.rs#L66) <code>pub fn minion_worth(gates: Tick, at: Tick) -&gt; f32</code> What any lane minion is worth, whether its globe is taken or a hero has the last hit, which gives the same at once and leaves no globe: effectdata.xml, ExperienceAcquiredMinions.XP = 80; libGame ExperienceGlobeScaling adds 2 every time the scaling timer ends, 60 s from the gates. · Вызовы и конструкции <code>saturating_sub</code>
- [L73](../../../native/replay-analytics/src/telemetry.rs#L73) <code>pub(crate) fn beside(files: &amp;Files) -&gt; Result&lt;(Catalog, HashMap&lt;u32, String&gt;)&gt;</code> What the engine wrote once for the whole match: the data of its heroes and the names of the kinds of units. · Вызовы и конструкции <code>read, beside, map_err, from_slice, into_iter, filter_map</code>
- [L80](../../../native/replay-analytics/src/telemetry.rs#L80) <code>pub fn Source::open(files: Files) -&gt; Result&lt;Self&gt;</code> Вызовы и конструкции <code>let, beside, read, schema</code>
- [L86](../../../native/replay-analytics/src/telemetry.rs#L86) <code>pub fn Source::team(&amp;self, player: PlayerId) -&gt; Option&lt;u8&gt;</code> Вызовы и конструкции <code>find</code>
- [L92](../../../native/replay-analytics/src/telemetry.rs#L92) <code>pub fn drive&lt;S: TelemetrySink&gt;(source: &amp;Source, sink: &amp;mut S, until: Option&lt;Tick&gt;) -&gt; Result&lt;Tick&gt;</code> The whole match to the fall of the core, or its loops up to &#96;until&#96;. · Вызовы и конструкции <code>stream, map_err, to_string, enumerate, flat_map, filter_map</code>
