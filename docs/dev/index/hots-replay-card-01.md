# Метаданные реплеев для списка матчей

[Все разделы](README.md)

## [native/hots-replay-card/Cargo.toml](../../../native/hots-replay-card/Cargo.toml)

Состав пакета, зависимости и параметры Cargo


## [native/hots-replay-card/src/folders.rs](../../../native/hots-replay-card/src/folders.rs)

Where the game keeps the replays of the user: &#96;Documents\Heroes of the Storm\Accounts\&lt;account&gt;\&lt;region-Hero-realm-player&gt;\Replays&#96;,

Типы и модули <code>tests</code>

- [L9](../../../native/hots-replay-card/src/folders.rs#L9) <code>fn documents() -&gt; Option&lt;PathBuf&gt;</code> The user&#x27;s Documents as Windows has it now. · Вызовы и конструкции <code>SHGetKnownFolderPath, to_string, CoTaskMemFree</code>
- [L24](../../../native/hots-replay-card/src/folders.rs#L24) <code>fn documents() -&gt; Option&lt;PathBuf&gt;</code>
- [L29](../../../native/hots-replay-card/src/folders.rs#L29) <code>fn accounts() -&gt; Vec&lt;PathBuf&gt;</code> The &#96;Accounts&#96; folders there are. Besides the Documents of today: the places a game may have written to before Documents was moved. · Вызовы и конструкции <code>var_os, documents, join, into_iter, flatten, canonicalize</code>
- [L48](../../../native/hots-replay-card/src/folders.rs#L48) <code>fn inside(folder: &amp;Path) -&gt; (Vec&lt;PathBuf&gt;, Vec&lt;PathBuf&gt;)</code> Вызовы и конструкции <code>let, read_dir, into_iter, flatten, file_type, is_dir</code>
- [L63](../../../native/hots-replay-card/src/folders.rs#L63) <code>fn under(accounts: &amp;Path) -&gt; Vec&lt;PathBuf&gt;</code> Every folder under &#96;Replays&#96; of every account and player, the empty ones too: new replays appear in them. · Вызовы и конструкции <code>inside, flat_map, join, filter, is_dir, pop</code>
- [L75](../../../native/hots-replay-card/src/folders.rs#L75) <code>pub fn folders() -&gt; Vec&lt;PathBuf&gt;</code> The game&#x27;s replay folders on this computer. · Вызовы и конструкции <code>accounts, flat_map, under</code>
- [L80](../../../native/hots-replay-card/src/folders.rs#L80) <code>pub fn files() -&gt; Vec&lt;PathBuf&gt;</code> The replays in those folders, the newest file first. · Вызовы и конструкции <code>folders, flat_map, inside, filter, extension, is_some_and</code>
- [L96](../../../native/hots-replay-card/src/folders.rs#L96) <code>fn replay_folders_of_every_account_and_nothing_else()</code> Вызовы и конструкции <code>temp_dir, join, create_dir_all, under, strip_prefix, to_string_lossy</code>

## [native/hots-replay-card/src/lib.rs](../../../native/hots-replay-card/src/lib.rs)

What one &#96;.StormReplay&#96; file tells about its match, without the client&#x27;s interface and without the engine: when and where it was

Типы и модули <code>folders, Card, Mode, Ban, Player, Stats, Told, tests</code>

- [L114](../../../native/hots-replay-card/src/lib.rs#L114) <code>pub fn Card::key(&amp;self) -&gt; String</code> The match&#x27;s fingerprint, 32 hex digits: the same for the files of one match written by different players, in any language of the game. It is made of what the lobby hands to everybody before the match begins: the version, the two random seeds, and the account of every player with the side it is on. · Вызовы и конструкции <code>as_deref, unwrap_or, sort_unstable, join, bytes, wrapping_mul</code>
- [L128](../../../native/hots-replay-card/src/lib.rs#L128) <code>pub fn Card::player(&amp;self, slot: u8) -&gt; Option&lt;&amp;Player&gt;</code> The player with this number in the match (1 to 10). · Вызовы и конструкции <code>find</code>
- [L133](../../../native/hots-replay-card/src/lib.rs#L133) <code>pub fn Card::date_utc(&amp;self) -&gt; Option&lt;[i64; 6]&gt;</code> The day and time of the match in UTC: year, month, day, hour, minute, second. · Вызовы и конструкции <code>let, div_euclid, rem_euclid</code>
- [L151](../../../native/hots-replay-card/src/lib.rs#L151) <code>fn schema() -&gt; Result&lt;&amp;&#x27;static ReplaySchema, String&gt;</code> How the values of a replay follow one another: the client&#x27;s copy of the protocol. · Вызовы и конструкции <code>get_or_init, from_str, map_err</code>
- [L160](../../../native/hots-replay-card/src/lib.rs#L160) <code>pub fn card(path: impl AsRef&lt;Path&gt;) -&gt; Result&lt;Card, String&gt;</code> The card of a replay file. The file is only read. · Вызовы и конструкции <code>metadata, map_err, to_string, card_from_bytes, read</code>
- [L170](../../../native/hots-replay-card/src/lib.rs#L170) <code>pub fn card_from_bytes(bytes: Vec&lt;u8&gt;) -&gt; Result&lt;Card, String&gt;</code> The card of a replay that is in memory (one that came over the network). · Вызовы и конструкции <code>schema, from_bytes, map_err, to_string, from_bytes_without_commands, read_member_bounded</code>
- [L183](../../../native/hots-replay-card/src/lib.rs#L183) <code>fn blob(value: &amp;Value) -&gt; Vec&lt;u8&gt;</code> The bytes of a value the protocol calls a blob. · Вызовы и конструкции <code>as_array, into_iter, flatten, filter_map, try_from, as_u64</code>
- [L187](../../../native/hots-replay-card/src/lib.rs#L187) <code>fn text(value: &amp;Value) -&gt; String</code> Вызовы и конструкции <code>from_utf8_lossy, blob, into_owned</code>
- [L191](../../../native/hots-replay-card/src/lib.rs#L191) <code>fn number(value: &amp;Value) -&gt; Option&lt;u32&gt;</code> Вызовы и конструкции <code>as_u64, try_from</code>
- [L196](../../../native/hots-replay-card/src/lib.rs#L196) <code>fn pair&lt;&#x27;a&gt;(event: &amp;&#x27;a Value, list: &amp;str, key: &amp;str) -&gt; Option&lt;&amp;&#x27;a Value&gt;</code> The value of a key in the pairs of a statistics event. · Вызовы и конструкции <code>as_array, find, blob, as_bytes</code>
- [L209](../../../native/hots-replay-card/src/lib.rs#L209) <code>fn read(replay: &amp;StormReplay, schema: &amp;ReplaySchema, lobby: &amp;[u8]) -&gt; Result&lt;Card, String&gt;</code> Вызовы и конструкции <code>as_array, ok_or, number, events, map_err, to_string</code>
- [L335](../../../native/hots-replay-card/src/lib.rs#L335) <code>fn mode(options: &amp;Value, queue: Option&lt;u32&gt;) -&gt; Mode</code> Вызовы и конструкции <code>as_bool, unwrap_or</code>
- [L355](../../../native/hots-replay-card/src/lib.rs#L355) <code>fn battle_tags(lobby: &amp;[u8], nicks: &amp;[Vec&lt;u8&gt;]) -&gt; Vec&lt;Option&lt;String&gt;&gt;</code> The BattleTags of the players whose nicks are given, from &#96;replay.server.battlelobby&#96;. A tag stands there as a byte with its length and then &#96;nick#digits&#96; (seen in the user&#x27;s replays: the byte before every tag is its length). · Вызовы и конструкции <code>is_empty, saturating_sub, min, all, extend, from_utf8</code>
- [L394](../../../native/hots-replay-card/src/lib.rs#L394) <code>fn lobby(tags: &amp;[&amp;str]) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>extend, bytes</code>
- [L405](../../../native/hots-replay-card/src/lib.rs#L405) <code>fn battle_tags_are_told_by_their_length()</code> Вызовы и конструкции <code>lobby, as_bytes, to_vec, to_string, chain, battle_tags</code>
- [L413](../../../native/hots-replay-card/src/lib.rs#L413) <code>fn the_key_does_not_depend_on_the_language_or_the_order_of_reading()</code> Вызовы и конструкции <code>player, key, reverse</code>
- [L427](../../../native/hots-replay-card/src/lib.rs#L427) <code>fn a_day_and_time_of_a_known_moment()</code> Вызовы и конструкции <code>date_utc</code>

## [native/hots-replay-card/tests/real_replays.rs](../../../native/hots-replay-card/tests/real_replays.rs)

The cards of real replays. They are not in the repository (they hold people&#x27;s nicks), the test is given their folder:

- [L15](../../../native/hots-replay-card/tests/real_replays.rs#L15) <code>fn replays(folder: &amp;Path, found: &amp;mut Vec&lt;PathBuf&gt;)</code> Вызовы и конструкции <code>read_dir, into_iter, flatten, path, is_dir, replays</code>
- [L25](../../../native/hots-replay-card/tests/real_replays.rs#L25) <code>fn check(number: usize, card: &amp;Card)</code> Вызовы и конструкции <code>is_empty, is_some_and, contains, player, is_none_or, split</code>
- [L46](../../../native/hots-replay-card/tests/real_replays.rs#L46) <code>fn cards_of_real_replays()</code> Вызовы и конструкции <code>var_os, replays, sort, is_empty, var, parse</code>
