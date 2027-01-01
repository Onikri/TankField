# hots-replay-core

[Все разделы](README.md)

## [engine/hots-replay-core/src/sync_checksum.rs](../../../engine/hots-replay-core/src/sync_checksum.rs)

[сессия sim-host, 2026-12-02] The &#96;replay.sync&#96; checksum of Base98785, transcribed from the game code.

Типы и модули <code>subsystems, heard, GameObjectSync, SyncRecord, BitWriter, SessionMessage, ClientSync, ReplayMessage, UserJoin, UnsupportedEvent, PlaybackSync, LobbySlot, MapPlayer, LobbyError, RngSync, tests</code>

- [L45](../../../engine/hots-replay-core/src/sync_checksum.rs#L45) <code>pub fn crc_bytes(crc: u32, bytes: &amp;[u8]) -&gt; u32</code> Raw CRC-32 register update over bytes (&#96;0x2d7b20&#96;): no inversion in or out. · Вызовы и конструкции <code>fold, load, update, caller</code>
- [L63](../../../engine/hots-replay-core/src/sync_checksum.rs#L63) <code>pub fn begin()</code> Вызовы и конструкции <code>with_borrow_mut, store</code>
- [L67](../../../engine/hots-replay-core/src/sync_checksum.rs#L67) <code>pub fn end()</code> Вызовы и конструкции <code>store</code>
- [L68](../../../engine/hots-replay-core/src/sync_checksum.rs#L68) <code>pub(super) fn update(before: u32, bytes: &amp;[u8], after: u32, by: &amp;&#x27;static Location&lt;&#x27;static&gt;)</code> Вызовы и конструкции <code>with_borrow_mut, then, copied, flatten, to_vec, insert</code>
- [L76](../../../engine/hots-replay-core/src/sync_checksum.rs#L76) <code>pub fn of(word: u32) -&gt; Option&lt;String&gt;</code> The updates that gave the checksum &#96;word&#96; (inverted, as the record has it), a line each: the bytes and the place in the source. None: no checksum of this value was made since &#96;begin&#96;. · Вызовы и конструкции <code>with_borrow, file, rsplit, next, unwrap_or, line</code>
- [L93](../../../engine/hots-replay-core/src/sync_checksum.rs#L93) <code>pub fn crc_words(mut crc: u32, words: &amp;[u32]) -&gt; u32</code> Raw CRC-32 register update over little-endian words (&#96;0x2d7cd0&#96; and the inline slicing-by-4 updates). · Вызовы и конструкции <code>crc_bytes, to_le_bytes</code>
- [L101](../../../engine/hots-replay-core/src/sync_checksum.rs#L101) <code>pub fn crc32(bytes: &amp;[u8]) -&gt; u32</code> zlib CRC-32 (&#96;0x1a72160&#96; / &#96;0x1a72170&#96; / &#96;0x1a72150&#96;). · Вызовы и конструкции <code>crc_bytes</code>
- [L106](../../../engine/hots-replay-core/src/sync_checksum.rs#L106) <code>pub fn fold16(sum: u32) -&gt; u16</code> The 16 bits &#96;replay.sync&#96; carries (&#96;0x132a7a0&#96;).
- [L150](../../../engine/hots-replay-core/src/sync_checksum.rs#L150) <code>pub fn GameObjectSync::hash(&amp;self) -&gt; u32</code> &#96;0x985a40&#96;. · Вызовы и конструкции <code>crc_words</code>
- [L163](../../../engine/hots-replay-core/src/sync_checksum.rs#L163) <code>pub fn SyncRecord::playback(game: &amp;GameObjectSync) -&gt; Self</code> The record of replay playback: &#96;words[0]&#96; only (&#96;0x987bd0&#96;, mode 4). · Вызовы и конструкции <code>hash</code>
- [L170](../../../engine/hots-replay-core/src/sync_checksum.rs#L170) <code>pub fn SyncRecord::at_offset(&amp;self, offset: u16) -&gt; Option&lt;u32&gt;</code> CRC of a subsystem by its byte offset in the ring entry (&#96;+0x08&#96; = &#96;words[0]&#96;). · Вызовы и конструкции <code>checked_sub, copied</code>
- [L176](../../../engine/hots-replay-core/src/sync_checksum.rs#L176) <code>pub fn SyncRecord::serialize(&amp;self) -&gt; Vec&lt;u8&gt;</code> Bit serialization of &#96;0x1a6c670&#96;: 8-bit count, then 32 bits per word. · Вызовы и конструкции <code>write, into_bytes</code>
- [L195](../../../engine/hots-replay-core/src/sync_checksum.rs#L195) <code>pub fn BitWriter::write(&amp;mut self, count: u32, value: u32)</code> Вызовы и конструкции <code>min, last_mut, expect</code>
- [L210](../../../engine/hots-replay-core/src/sync_checksum.rs#L210) <code>pub fn BitWriter::bit_len(&amp;self) -&gt; usize</code>
- [L214](../../../engine/hots-replay-core/src/sync_checksum.rs#L214) <code>pub fn BitWriter::into_bytes(self) -&gt; Vec&lt;u8&gt;</code>
- [L253](../../../engine/hots-replay-core/src/sync_checksum.rs#L253) <code>pub fn ClientSync::chain(&amp;self) -&gt; u32</code> &#96;0x131a420&#96; (raw register, start &#96;0xffffffff&#96;). · Вызовы и конструкции <code>crc_words, crc_bytes</code>
- [L266](../../../engine/hots-replay-core/src/sync_checksum.rs#L266) <code>pub fn ClientSync::user_player(&amp;self, user: u8) -&gt; u8</code> &#96;0x1324e20&#96; (client virtual &#96;+0x110&#96;): the player of a user, &#96;+0xa13c8[user]&#96;; 16 for a user ≥ 16.
- [L271](../../../engine/hots-replay-core/src/sync_checksum.rs#L271) <code>pub fn ClientSync::user_active(&amp;self, user: u8) -&gt; bool</code> Whether the user&#x27;s bit of &#96;+0xa13b8&#96; is set (&#96;0x132b929&#96;).
- [L287](../../../engine/hots-replay-core/src/sync_checksum.rs#L287) <code>pub fn ClientSync::execute(&amp;mut self, message: &amp;ReplayMessage) -&gt; Result&lt;bool, UnsupportedEvent&gt;</code> [сессия sim-host, 2026-12-03] &#96;0x132b8c0&#96; for one replay event, in file order. It is dropped (neither hashed nor executed) when its user is not in the mask &#96;+0xa13b8&#96;, unless it is event 43, 102 (user join) or 5 (&#96;0x132b8f4&#96;..&#96;0x132b931&#96;; a user ≥ 16 is dropped too). Otherwise &#96;+0xa13c0&#96; takes it ([&#96;command_crc&#96;], with the pl · Вызовы и конструкции <code>ok_or, is_some_and, user_active, command_crc, user_player</code>
- [L322](../../../engine/hots-replay-core/src/sync_checksum.rs#L322) <code>pub fn ClientSync::from_raw(raw: &amp;[u8], messages: Vec&lt;SessionMessage&gt;) -&gt; Option&lt;Self&gt;</code> Parses the 0x48 bytes at &#96;+0xa13b0&#96; (as &#96;snapshot_host.py --sync-records&#96; writes them) and a message list. · Вызовы и конструкции <code>from_le_bytes, copy_from_slice, word</code>
- [L342](../../../engine/hots-replay-core/src/sync_checksum.rs#L342) <code>pub fn command_crc(crc: u32, message: &amp;SessionMessage, player: u8) -&gt; u32</code> &#96;+0xa13c0&#96; update for one executed message (&#96;0x132b960&#96;): word &#96;message+0x2c&#96; (= list &#96;+0x24&#96;, tick), byte &#96;message+0x2a&#96;, word &#96;0x1351cb0(message)&#96;. Reset to &#96;0xffffffff&#96; at &#96;0x1320ff5&#96;. [сессия sim-host, 2026-12-03] The byte is &#96;message+0x2a&#96; = client virtual &#96;+0x110&#96; (&#96;0x1324e20&#96;) of the message&#x27;s user, set at &#96;0x132b8e9&#96;: · Вызовы и конструкции <code>crc_words, crc_bytes</code>
- [L351](../../../engine/hots-replay-core/src/sync_checksum.rs#L351) <code>pub fn next_command_crc(frame: &amp;ClientSync) -&gt; u32</code> &#96;+0xa13c0&#96; of the next frame: this frame&#x27;s value and this frame&#x27;s messages, in list order (the event kinds are not in the list, so the user mask filter of [&#96;ClientSync::execute&#96;] is not applied: for frames without user joins or leaves). · Вызовы и конструкции <code>fold, command_crc, user_player</code>
- [L356](../../../engine/hots-replay-core/src/sync_checksum.rs#L356) <code>pub fn fold(client_chain: u32, record: &amp;SyncRecord) -&gt; u32</code> &#96;0x132cc20&#96;: the new sum from the client chain and the record. · Вызовы и конструкции <code>crc_words, crc32, serialize</code>
- [L363](../../../engine/hots-replay-core/src/sync_checksum.rs#L363) <code>pub fn playback_sum(previous_frame: &amp;ClientSync, command_crc: u32, previous_record: &amp;SyncRecord) -&gt; u32</code> Sum of one playback frame from the state the fold sees. Fold-time values, from the game&#x27;s sums on every captured frame: the record and the client fields are those after the previous frame, except &#96;command_crc&#96;, which already holds the previous frame&#x27;s messages; the message list is empty at fold time. · Вызовы и конструкции <code>fold, chain</code>
- [L370](../../../engine/hots-replay-core/src/sync_checksum.rs#L370) <code>pub fn next_playback_sum(previous_frame: &amp;ClientSync, previous_record: &amp;SyncRecord) -&gt; u32</code> The sum of the next frame from the previous frame&#x27;s state alone (client fields, its message list and its record). · Вызовы и конструкции <code>playback_sum, next_command_crc</code>
- [L411](../../../engine/hots-replay-core/src/sync_checksum.rs#L411) <code>fn UnsupportedEvent::fmt(&amp;self, f: &amp;mut std::fmt::Formatter&lt;&#x27;_&gt;) -&gt; std::fmt::Result</code>
- [L422](../../../engine/hots-replay-core/src/sync_checksum.rs#L422) <code>pub fn ReplayMessage::is_user_session(&amp;self) -&gt; bool</code> [сессия sim-host, 2026-12-03] A user leave (101, &#96;0x30065&#96;) or join (102, &#96;0x30066&#96;). The frame routes these into the queue &#96;+0xbfde0&#96; (&#96;0x132afe5&#96;), not the list &#96;+0xbfdd8&#96;: they are not in the hashed list and are executed (&#96;0x132bcb0&#96; → &#96;0x132b8c0&#96;) in the frame of their own game loop.
- [L428](../../../engine/hots-replay-core/src/sync_checksum.rs#L428) <code>fn SessionMessage::from(m: ReplayMessage) -&gt; Self</code>
- [L449](../../../engine/hots-replay-core/src/sync_checksum.rs#L449) <code>pub fn PlaybackSync::new(client: ClientSync, record: SyncRecord, mut pending: Vec&lt;ReplayMessage&gt;) -&gt; Self</code> State after a frame (for example a host sample: its client fields and record) and that frame&#x27;s replay events (its message list; user leaves and joins, already executed by that frame, are left out). · Вызовы и конструкции <code>retain, is_user_session</code>
- [L455](../../../engine/hots-replay-core/src/sync_checksum.rs#L455) <code>pub fn PlaybackSync::next_loop(&amp;self) -&gt; u32</code> Game loop of the next frame. · Вызовы и конструкции <code>wrapping_add</code>
- [L464](../../../engine/hots-replay-core/src/sync_checksum.rs#L464) <code>pub fn PlaybackSync::frame(&amp;mut self, messages: &amp;[ReplayMessage], game: &amp;GameObjectSync) -&gt; Result&lt;u32, UnsupportedEvent&gt;</code> One frame: the previous frame&#x27;s messages are executed ([&#96;ClientSync::execute&#96;]: &#96;+0xa13c0&#96;, user mask), then the user leaves and joins among &#96;messages&#96; ([&#96;ReplayMessage::is_user_session&#96;]; checked on a join: &#96;+0xa13c0&#96; of the game equals this order, not the join first), then the client folds the sum (&#96;0x132cc20&#96;; &#96;replay.sync · Вызовы и конструкции <code>take, execute, playback_sum, filter, is_user_session, next_loop</code>
- [L497](../../../engine/hots-replay-core/src/sync_checksum.rs#L497) <code>fn LobbySlot::plays(&amp;self) -&gt; bool</code> &#96;0x97c325&#96;: a slot that takes a map player (no observer, no tandem leader or leader 16). · Вызовы и конструкции <code>is_none_or</code>
- [L534](../../../engine/hots-replay-core/src/sync_checksum.rs#L534) <code>pub fn client_tables(slots: &amp;[LobbySlot], map_players: &amp;[MapPlayer]) -&gt; Result&lt;([u8; 2], [u8; 48]), LobbyError&gt;</code> [сессия sim-host, 2026-12-03] The client fields the game start sets from the lobby and the map: the user mask &#96;+0xa13b8&#96; and the tables &#96;+0xa13c8&#96; (user → player), &#96;+0xa13d8&#96; (slot → player), &#96;+0xa13e8&#96; (user → slot). - Constructor &#96;0x1320de0&#96;: mask 0, the tables 16. - Mask (&#96;0x1338370&#96;, over the slots): bit &#96;m_userId&#96; of eve · Вызовы и конструкции <code>user_mask, filter, PlayerId, plays, ok_or, HumanWithoutUser</code>
- [L598](../../../engine/hots-replay-core/src/sync_checksum.rs#L598) <code>pub fn lobby_hash(serialized: &amp;[u8], bits: usize) -&gt; u32</code> [сессия sim-host, 2026-12-03] The client word &#96;+0xa13b0&#96; (&#96;0x1339b80&#96;, cached once: flag &#96;+0x1d43c&#96;, value &#96;+0x1d438&#96; of the lobby &#96;client+0x83f78&#96;). &#96;0x1339e30&#96; serializes the lobby (type 775 &#96;SyncLobbyState&#96;, schema &#96;0x393eb90&#96;, &#96;0x1a6bc60&#96;) with a bit writer of vtable &#96;0x26a84d0&#96; whose 0x400-byte buffer is flushed by &#96;0x97 · Вызовы и конструкции <code>div_ceil, min, crc_bytes, saturating_sub, last, crc_words</code>
- [L609](../../../engine/hots-replay-core/src/sync_checksum.rs#L609) <code>pub fn user_mask(slots: &amp;[LobbySlot]) -&gt; [u8; 2]</code> The user mask &#96;+0xa13b8&#96; at game start (&#96;0x1338370&#96;): bit &#96;m_userId&#96; of every slot of control 2. · Вызовы и конструкции <code>filter, unwrap_or</code>
- [L631](../../../engine/hots-replay-core/src/sync_checksum.rs#L631) <code>pub fn RngSync::seeded(seed: u32) -&gt; Self</code> After game seeding &#96;0xb61e90&#96;: header qword 1, streams &#96;seeded(seed)&#96;, backup streams &#96;seeded(0)&#96;. · Вызовы и конструкции <code>seeded_streams</code>
- [L640](../../../engine/hots-replay-core/src/sync_checksum.rs#L640) <code>pub fn RngSync::hash(&amp;self) -&gt; u32</code> &#96;0xb61c40&#96;: &#96;~crc&#96; over the 62 words. Full records only, so no game sample yet (playback writes 0). · Вызовы и конструкции <code>crc_words, chain</code>
- [L650](../../../engine/hots-replay-core/src/sync_checksum.rs#L650) <code>pub fn compare_records(expected: &amp;SyncRecord, actual: &amp;SyncRecord) -&gt; Vec&lt;(u16, u32, u32, u32)&gt;</code> Mismatch of one record against a reference: (byte offset, hasher RVA or 0 for &#96;+0x08&#96;, expected, actual). · Вызовы и конструкции <code>once, chain, copied, let, at_offset, unwrap_or</code>
- [L679](../../../engine/hots-replay-core/src/sync_checksum.rs#L679) <code>fn hex_u32(s: &amp;str) -&gt; u32</code> Вызовы и конструкции <code>from_str_radix, expect</code>
- [L683](../../../engine/hots-replay-core/src/sync_checksum.rs#L683) <code>fn hex_bytes(s: &amp;str) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>step_by, from_str_radix, expect</code>
- [L687](../../../engine/hots-replay-core/src/sync_checksum.rs#L687) <code>fn frames() -&gt; Vec&lt;Frame&gt;</code> Вызовы и конструкции <code>parse</code>
- [L691](../../../engine/hots-replay-core/src/sync_checksum.rs#L691) <code>fn parse(text: &amp;str) -&gt; Vec&lt;Frame&gt;</code> Вызовы и конструкции <code>lines, filter, starts_with, trim, is_empty, split_whitespace</code>
- [L731](../../../engine/hots-replay-core/src/sync_checksum.rs#L731) <code>fn crc_matches_zlib_and_the_game_table()</code> Вызовы и конструкции <code>crc32, crc_words, crc_bytes, fold16</code>
- [L739](../../../engine/hots-replay-core/src/sync_checksum.rs#L739) <code>fn lobby_hash_is_crc_of_the_stream_crc_with_the_tail_masked()</code> Вызовы и конструкции <code>crc32, lobby_hash, to_le_bytes</code>
- [L748](../../../engine/hots-replay-core/src/sync_checksum.rs#L748) <code>fn record_word_matches_the_game_on_every_sample()</code> Вызовы и конструкции <code>frames, playback, at_offset, hash</code>
- [L760](../../../engine/hots-replay-core/src/sync_checksum.rs#L760) <code>fn serialization_is_byte_identical_to_the_game()</code> &#96;serialized&#96; of a frame is the game&#x27;s 0x1a6c670 output for the record it folded: the previous frame&#x27;s. · Вызовы и конструкции <code>frames, windows, write, bit_len, serialize</code>
- [L775](../../../engine/hots-replay-core/src/sync_checksum.rs#L775) <code>fn client_chain_matches_the_game_on_every_sample()</code> Вызовы и конструкции <code>frames, chain</code>
- [L782](../../../engine/hots-replay-core/src/sync_checksum.rs#L782) <code>fn playback_sum_matches_the_game_on_every_sample()</code> Вызовы и конструкции <code>frames, windows, let, playback_sum, fold16</code>
- [L793](../../../engine/hots-replay-core/src/sync_checksum.rs#L793) <code>fn command_crc_matches_the_game_on_every_sample()</code> Вызовы и конструкции <code>frames, windows, next_command_crc</code>
- [L805](../../../engine/hots-replay-core/src/sync_checksum.rs#L805) <code>fn next_sum_from_the_previous_frame_alone()</code> The whole chain from the previous frame only: what a Rust run needs to produce &#96;replay.sync&#96;. · Вызовы и конструкции <code>frames, windows, next_playback_sum, playback</code>
- [L816](../../../engine/hots-replay-core/src/sync_checksum.rs#L816) <code>fn playback_runs_from_one_state_with_replay_messages_and_game_words()</code> From the first sample alone, frame after frame with only the messages (as replay events) and the game object words of each frame: every sum equals the game&#x27;s, and so does the state after each frame. · Вызовы и конструкции <code>frames, events, all, next_loop, frame</code>
- [L846](../../../engine/hots-replay-core/src/sync_checksum.rs#L846) <code>fn whole_capture()</code> Every frame of a whole capture: &#96;SYNC_FIXTURE=&lt;sync_fixture.py --frames 1000000 output&gt;&#96; &#96;cargo test -p hots-replay-core -- --ignored whole_capture&#96;. · Вызовы и конструкции <code>var, expect, parse, read_to_string, windows, let</code>
- [L867](../../../engine/hots-replay-core/src/sync_checksum.rs#L867) <code>fn client_tables_of_snapshot_06()</code> snapshot_06: &#96;replay.initData&#96; slots (10 users in slots 0..9, teams 0 ×5 and 1 ×5, six open observer slots) and the map&#x27;s player list as the game holds it (ids 0..12, 15; controls 3, 1 ×10, 4 ×3) give the client&#x27;s &#96;+0xa13b8&#96; and &#96;+0xa13c8..+0xa13f8&#96; bytes of that snapshot. · Вызовы и конструкции <code>extend, let, client_tables, replace, as_bytes, chunks</code>
- [L887](../../../engine/hots-replay-core/src/sync_checksum.rs#L887) <code>fn tandem_slot_joins_its_leaders_player()</code> Вызовы и конструкции <code>human, let, client_tables</code>
- [L902](../../../engine/hots-replay-core/src/sync_checksum.rs#L902) <code>fn leave_clears_the_users_bit_after_hashing_the_leave()</code> After a user&#x27;s leave event its later messages are not hashed; the leave itself is. · Вызовы и конструкции <code>frames, execute, message, user_active, is_err</code>
- [L920](../../../engine/hots-replay-core/src/sync_checksum.rs#L920) <code>fn join_sets_the_bit_and_the_users_player()</code> A join sets the user&#x27;s bit after hashing the join with the player byte it had; an observer gets player 16, a hijacking user the player of the user it clones. · Вызовы и конструкции <code>frames, execute, join, command_crc, is_err</code>
- [L951](../../../engine/hots-replay-core/src/sync_checksum.rs#L951) <code>fn compare_reports_the_subsystem()</code> Вызовы и конструкции <code>compare_records, is_empty</code>
- [L960](../../../engine/hots-replay-core/src/sync_checksum.rs#L960) <code>fn rng_hash_covers_all_62_words()</code> Вызовы и конструкции <code>seeded, hash, chain, extend, flat_map, to_le_bytes</code>

## [engine/hots-replay-core/src/sync_checksum/crc_ai.rs](../../../engine/hots-replay-core/src/sync_checksum/crc_ai.rs)

Base98785 0x1ce2bd0. Collections must be in native traversal order.

Типы и модули <code>Group, Side, Lane, Goal, Player, State</code>

- [L57](../../../engine/hots-replay-core/src/sync_checksum/crc_ai.rs#L57) <code>fn Chain::ai_lane(&amp;mut self, lane: &amp;Lane&lt;&#x27;_&gt;)</code> 0x1d352f0 -&gt; 0x1d35770 and twice 0x1d34a30. · Вызовы и конструкции <code>count, words, bytes, short</code>
- [L85](../../../engine/hots-replay-core/src/sync_checksum/crc_ai.rs#L85) <code>pub(super) fn Chain::ai_state(&amp;mut self, state: &amp;State&lt;&#x27;_&gt;) -&gt; Result&lt;()&gt;</code> 0x1ce2bd0 -&gt; 0x1d35450 -&gt; 0x1d345e0, then goals, teams and players. · Вызовы и конструкции <code>words, count, ai_lane, short, bytes, unwrap_or</code>
- [L140](../../../engine/hots-replay-core/src/sync_checksum/crc_ai.rs#L140) <code>fn crc_ai_state_order()</code> 0x1ce2bd0 checks the absence of padding and propagation of a missing team. · Вызовы и конструкции <code>Missing, Chain, child, AiState, Byte, extend</code>
- [L181](../../../engine/hots-replay-core/src/sync_checksum/crc_ai.rs#L181) <code>fn crc_ai_lane_order()</code> 0x1d352f0 places both variable-length sides after the waypoints. · Вызовы и конструкции <code>into_iter, flat_map, extend, Chain, ai_lane, crc_bytes</code>

## [engine/hots-replay-core/src/sync_checksum/crc_behavior.rs](../../../engine/hots-replay-core/src/sync_checksum/crc_behavior.rs)

Base98785 0xa93b30 virtual +118 and lists shared by 0x975640,

Типы и модули <code>NamedRow, LinkedLists, BuffStack, Buff</code>

- [L49](../../../engine/hots-replay-core/src/sync_checksum/crc_behavior.rs#L49) <code>pub(super) fn Chain::named_rows&lt;const N: usize&gt;(&amp;mut self, rows: &amp;[NamedRow&lt;&#x27;_, N&gt;])</code> 0xb22d70 / 0xb24f60 -&gt; 0x2d2fa0 and 0xb19c90. · Вызовы и конструкции <code>count, bytes, is_some, word, words</code>
- [L63](../../../engine/hots-replay-core/src/sync_checksum/crc_behavior.rs#L63) <code>pub(super) fn Chain::linked_lists(&amp;mut self, lists: &amp;LinkedLists&lt;&#x27;_&gt;)</code> 0xb770f0 visits +10 and +20 before the pointers at +0 and +8. · Вызовы и конструкции <code>words, word, bytes, is_some, named_rows</code>
- [L80](../../../engine/hots-replay-core/src/sync_checksum/crc_behavior.rs#L80) <code>pub(super) fn Chain::buff(&amp;mut self, buff: &amp;Buff&lt;&#x27;_&gt;) -&gt; Result&lt;()&gt;</code> 0xa93f90 hashes +78 before setting its transient bit. 0xc10e70 counts the actual ring independently of the stored +f2 short. · Вызовы и конструкции <code>word, bytes, short, field, TaggedLink, count</code>
- [L110](../../../engine/hots-replay-core/src/sync_checksum/crc_behavior.rs#L110) <code>fn crc_behavior_lists()</code> 0xb770f0 distinguishes absent lists, present empty lists, and zero terminators. · Вызовы и конструкции <code>Chain, field, LinkedLists, crc_words, crc_bytes</code>
- [L130](../../../engine/hots-replay-core/src/sync_checksum/crc_behavior.rs#L130) <code>fn crc_behavior_buff()</code> 0xc10e70 -&gt; 0xc11500. Verify widths and placement of the stack count. · Вызовы и конструкции <code>Missing, Chain, buff, LinkedLists, extend, repeat</code>

## [engine/hots-replay-core/src/sync_checksum/crc_children.rs](../../../engine/hots-replay-core/src/sync_checksum/crc_children.rs)

Nested Base98785 serializers. All arrays are in traversal order.

Типы и модули <code>Child, tests</code>

- [L102](../../../engine/hots-replay-core/src/sync_checksum/crc_children.rs#L102) <code>pub(super) fn Chain::player_lists(&amp;mut self, lists: &amp;[[&amp;[u32]; 16]])</code> 0xa94e10 and 0xb6cb80 hash a zero word after every list. · Вызовы и конструкции <code>count, flatten, words, word</code>
- [L111](../../../engine/hots-replay-core/src/sync_checksum/crc_children.rs#L111) <code>pub(super) fn Chain::child(&amp;mut self, child: &amp;Child&lt;&#x27;_&gt;) -&gt; Result&lt;()&gt;</code> Nested serializers called from 0x9708a0, RVAs on Child variants. · Вызовы и конструкции <code>AiState, ai_state, GameList, count, records, words</code>
- [L302](../../../engine/hots-replay-core/src/sync_checksum/crc_children.rs#L302) <code>fn crc_children_thread_entry()</code> 0xabe290 counts slots, including the 0xa362f0 null marker. · Вызовы и конструкции <code>Thread, Short, Child, into_iter, flat_map, extend</code>
- [L323](../../../engine/hots-replay-core/src/sync_checksum/crc_children.rs#L323) <code>fn crc_children_pool_list_terminators()</code> 0xa94e10 / 0xb6cb80 must not conflate adjacent lists. · Вызовы и конструкции <code>extend, to_le_bytes, Pool68, checksum, crc32, Units</code>
- [L351](../../../engine/hots-replay-core/src/sync_checksum/crc_children.rs#L351) <code>fn crc_children_vm_buffers_and_handles()</code> 0x1ff7a20 buffer presence and 0x1ff5df0 handle slot indexing. · Вызовы и конструкции <code>Byte, extend, Chain, child, crc32</code>
- [L376](../../../engine/hots-replay-core/src/sync_checksum/crc_children.rs#L376) <code>fn crc_children_pool_live_payload()</code> 0x1ff75f0 and 0xabde60 use different index widths. · Вызовы и конструкции <code>Missing, Chain, child, VmPool, ThreadPool</code>
- [L405](../../../engine/hots-replay-core/src/sync_checksum/crc_children.rs#L405) <code>fn crc_children_bank_widths_and_controller_order()</code> 0xa08f00, 0x1cf8e10, 0x9f8a50 and 0x9f5c70. · Вызовы и конструкции <code>Chain, child, AiController, ManagerBank, ManagerRows, extend</code>
- [L435](../../../engine/hots-replay-core/src/sync_checksum/crc_children.rs#L435) <code>fn crc_children_trigger_and_members()</code> 0xa8b790, 0xa362f0, 0xaee020 and 0x20310f0. · Вызовы и конструкции <code>Chain, child, Child, Thread, Byte, Scheduler</code>
- [L468](../../../engine/hots-replay-core/src/sync_checksum/crc_children.rs#L468) <code>fn crc_children_incomplete_records_abort()</code> 0xb22d70, 0x9d5730, 0xa93b30, 0xa18aa0 and 0xb687d0. · Вызовы и конструкции <code>Missing, GameList, Short, Word, Byte, Chain</code>

## [engine/hots-replay-core/src/sync_checksum/crc_effect_node.rs](../../../engine/hots-replay-core/src/sync_checksum/crc_effect_node.rs)

Base98785 0xa18aa0 effect node children. Only resolved references belong

Типы и модули <code>EffectLocation, EffectTail, tests</code>

- [L38](../../../engine/hots-replay-core/src/sync_checksum/crc_effect_node.rs#L38) <code>pub(super) fn Chain::effect_location(&amp;mut self, loc: &amp;EffectLocation)</code> 0x686820 -&gt; 0x2019e00 (0x5ed790), 0x6869c0. · Вызовы и конструкции <code>word, short, unwrap_or, bytes, words</code>
- [L52](../../../engine/hots-replay-core/src/sync_checksum/crc_effect_node.rs#L52) <code>pub(super) fn Chain::effect_tail(&amp;mut self, node: &amp;EffectTail&lt;&#x27;_&gt;)</code> 0xa18aa0. Neither the pointer padding nor the first two words of +248 (0xbf9170 -&gt; empty 0xb6e4d0) contribute. · Вызовы и конструкции <code>bytes, short, unwrap_or, word, words, count</code>
- [L91](../../../engine/hots-replay-core/src/sync_checksum/crc_effect_node.rs#L91) <code>fn crc_effect_location_signed_components()</code> 0x686820 sign extends each packed component, including negative players. · Вызовы и конструкции <code>extend, to_le_bytes, Chain, child, Location, crc_bytes</code>
- [L114](../../../engine/hots-replay-core/src/sync_checksum/crc_effect_node.rs#L114) <code>fn crc_effect_node_tail_order()</code> 0xa1bbd0 -&gt; 0xa18aa0 has no outer count. Only the +1e0 IDs carry one. Make the +264 byte permutation observable. · Вызовы и конструкции <code>EffectTail, Bytes, Child, extend, flat_map, Objects</code>

## [engine/hots-replay-core/src/sync_checksum/crc_manager.rs](../../../engine/hots-replay-core/src/sync_checksum/crc_manager.rs)

Base98785 0x9f6960 (+2628 and +2630) and 0xa8b790 (+130).

Типы и модули <code>DataTable, DataEntry</code>

- [L21](../../../engine/hots-replay-core/src/sync_checksum/crc_manager.rs#L21) <code>pub(super) fn Chain::data_table(&amp;mut self, table: Option&lt;DataTable&lt;&#x27;_&gt;&gt;)</code> 0xbf7740 writes a full word for table presence. The interned string presence flag (0x2d2fa0) and type at +14 (0xbf77c0) are single bytes. · Вызовы и конструкции <code>word, is_some, count, bytes</code>
- [L40](../../../engine/hots-replay-core/src/sync_checksum/crc_manager.rs#L40) <code>fn crc_manager_table_byte_layout()</code> 0xbf7740 -&gt; 0xbf77c0 -&gt; 0x2d2fa0, including an absent interned key. · Вызовы и конструкции <code>DataTable, Chain, records, crc32, Missing, ManagerA8</code>

## [engine/hots-replay-core/src/sync_checksum/crc_player.rs](../../../engine/hots-replay-core/src/sync_checksum/crc_player.rs)

Base98785 0x9d5730 after Child::Player&#x27;s +44 word.

Типы и модули <code>PlayerRow, PlayerTail</code>

- [L43](../../../engine/hots-replay-core/src/sync_checksum/crc_player.rs#L43) <code>pub(super) fn Chain::player_tail(&amp;mut self, p: &amp;PlayerTail&lt;&#x27;_&gt;) -&gt; Result&lt;()&gt;</code> 0x9d5730 -&gt; 0x5ece30, 0x5ec9b0, 0x5ed130..0x5ed670, 0x5ec6b0, 0x2e3e50, 0x2d2fa0, 0xbf65d0 and 0x9d54b0. · Вызовы и конструкции <code>enumerate, word, short, unwrap_or, words, count</code>
- [L101](../../../engine/hots-replay-core/src/sync_checksum/crc_player.rs#L101) <code>fn Chain::player_row(&amp;mut self, row: &amp;PlayerRow&lt;&#x27;_&gt;)</code> 0x9d54b0. Dword loads at 0x9d55d0..0x9d55df skip the high halves. · Вызовы и конструкции <code>word, count, bytes, to_le_bytes</code>
- [L115](../../../engine/hots-replay-core/src/sync_checksum/crc_player.rs#L115) <code>fn crc_player_row_widths()</code> 0x9d5730 -&gt; 0x9d54b0 includes both halves of dynamic values. · Вызовы и конструкции <code>Chain, player_row, crc_words</code>

## [engine/hots-replay-core/src/sync_checksum/crc_team.rs](../../../engine/hots-replay-core/src/sync_checksum/crc_team.rs)

Base98785 0x1d422e0 -&gt; 0x1d406c0. One team in ai::State::teams.

Типы и модули <code>AiTeam</code>

- [L26](../../../engine/hots-replay-core/src/sync_checksum/crc_team.rs#L26) <code>pub(super) fn Chain::team(&amp;mut self, team: &amp;AiTeam&lt;&#x27;_&gt;)</code> 0x1d406c0. Replay flag zero stops 0x1d3bd50 after its byte. 0x1d6f5b0 (+48) is empty. 0x1d738a0 ends with +78. · Вызовы и конструкции <code>bytes, word, count, words</code>
- [L68](../../../engine/hots-replay-core/src/sync_checksum/crc_team.rs#L68) <code>fn crc_team_replay_layout()</code> 0x1d406c0 omits padding after +38&#x27;s child and each 0x1d422f0 flag pair. · Вызовы и конструкции <code>Chain, field, AiTeam, crc_words, crc_bytes</code>

## [engine/hots-replay-core/src/sync_checksum/crc_trigger.rs](../../../engine/hots-replay-core/src/sync_checksum/crc_trigger.rs)

Embedded records of 0xa8b790, in the order visited by 0xa8b360.

Типы и модули <code>TriggerEntry</code>

- [L23](../../../engine/hots-replay-core/src/sync_checksum/crc_trigger.rs#L23) <code>pub(super) fn Chain::table_a4(&amp;mut self, values: &amp;[u32; 32])</code> 0x9f5e60 visits +74 before +70 for both 0xa8b790 and 0x9f5e60 standalone. · Вызовы и конструкции <code>words, word</code>
- [L32](../../../engine/hots-replay-core/src/sync_checksum/crc_trigger.rs#L32) <code>pub(super) fn Chain::trigger_entry(&amp;mut self, entry: &amp;TriggerEntry&lt;&#x27;_&gt;) -&gt; Result&lt;()&gt;</code> 0xa8bbf0 hashes the low bytes of two sign-extended ints. The 0xbf7740 table at +130 precedes the three words at +124. · Вызовы и конструкции <code>words, records, word, bytes, short, unwrap_or</code>
- [L52](../../../engine/hots-replay-core/src/sync_checksum/crc_trigger.rs#L52) <code>fn crc_trigger_sections()</code> 0xa8b790 checked against the individual fields of Child::Entry. · Вызовы и конструкции <code>Missing, Byte, from_fn, Objects, TriggerEntry, checksum</code>

## [engine/hots-replay-core/src/sync_checksum/crc_unit.rs](../../../engine/hots-replay-core/src/sync_checksum/crc_unit.rs)

Base98785 0xb687d0, following the two links and bytes in Child::Unit.

Типы и модули <code>UnitTail</code>

- [L36](../../../engine/hots-replay-core/src/sync_checksum/crc_unit.rs#L36) <code>pub(super) fn Chain::unit_tail(&amp;mut self, u: &amp;UnitTail&lt;&#x27;_&gt;) -&gt; Result&lt;()&gt;</code> 0xb687d0 visits +1e0 before +168 and +2e4 before +2b4. · Вызовы и конструкции <code>words, bytes, field, records, word, is_some</code>
- [L70](../../../engine/hots-replay-core/src/sync_checksum/crc_unit.rs#L70) <code>fn crc_unit_tail_order()</code> 0xb687d0. A non-null empty +2d0 writes both presence and a zero count. · Вызовы и конструкции <code>Byte, extend, to_le_bytes, repeat, Chain, field</code>

## [engine/hots-replay-core/src/sync_checksum/subsystems.rs](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs)

Base98785 full-record hashers. Inputs are simulation state, in host order.

Типы и модули <code>children, effect_node, ai, manager, player, unit, team, behavior, trigger, OrderSerial, Field, Result, Missing, Chain, Slot, Pool, BitmapPool, Game, PlayerBanks, ClientBank, AiEntry, MapState, BankState, CatalogState, SelectionGroup, Selections, EventTable, EventRegistry, RegionRecord, Input, tests</code>

- [L33](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L33) <code>pub fn scalar(value: u32) -&gt; u32</code> 0x9fe320, 0x98c8f0 (playback path), 0x1ff1e80, 0xb16f90 and 0xb182c0. · Вызовы и конструкции <code>crc_words</code>
- [L38](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L38) <code>pub fn player_masks(words: &amp;[u32; 18], players: u16) -&gt; u32</code> 0xa67570 -&gt; 0xa676f0. The final player mask is exactly two bytes. · Вызовы и конструкции <code>crc_bytes, crc_words, to_le_bytes</code>
- [L44](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L44) <code>pub fn alliances(forward: &amp;[[u32; 16]; 9]) -&gt; u32</code> 0x9a6660 -&gt; 0x75c030. All nine forward tables precede all nine reverse tables. Reverse links are maintained by 0x9a6bc0 for slots 0..15. · Вызовы и конструкции <code>crc_words, enumerate, iter_mut</code>
- [L64](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L64) <code>pub fn include_signature(previous: u32, contents: &amp;[u8]) -&gt; u32</code> 0x1ff2da0 hashes the bytes of each newly loaded, nonempty include. Its raw CRC becomes the register for the preceding signature word. The synthetic entry script is passed directly to the compiler. · Вызовы и конструкции <code>is_empty, crc_words, crc_bytes</code>
- [L76](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L76) <code>pub fn OrderSerial::allocate(&amp;mut self)</code> Вызовы и конструкции <code>wrapping_add, max</code>
- [L80](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L80) <code>pub fn OrderSerial::value(&amp;self) -&gt; u32</code>
- [L84](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L84) <code>pub fn OrderSerial::checksum(&amp;self) -&gt; u32</code> Вызовы и конструкции <code>scalar</code>
- [L122](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L122) <code>fn Chain::bytes(&amp;mut self, data: &amp;[u8])</code> Вызовы и конструкции <code>crc_bytes</code>
- [L126](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L126) <code>fn Chain::short(&amp;mut self, v: u16)</code> Вызовы и конструкции <code>bytes, to_le_bytes</code>
- [L130](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L130) <code>fn Chain::word(&amp;mut self, v: u32)</code> Вызовы и конструкции <code>crc_words</code>
- [L134](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L134) <code>fn Chain::words(&amp;mut self, data: &amp;[u32])</code> Вызовы и конструкции <code>crc_words</code>
- [L138](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L138) <code>fn Chain::count(&amp;mut self, n: usize)</code> Вызовы и конструкции <code>word, try_from, expect</code>
- [L142](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L142) <code>fn Chain::field(&amp;mut self, v: Field&lt;&#x27;_&gt;) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>Byte, bytes, Short, short, Word, word</code>
- [L169](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L169) <code>fn Chain::records(&amp;mut self, records: &amp;[Field&lt;&#x27;_&gt;]) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>field</code>
- [L177](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L177) <code>fn Chain::pool(&amp;mut self, pool: &amp;Pool&lt;&#x27;_&gt;, shift: u32) -&gt; Result&lt;()&gt;</code> The tag and both links participate even for a free slot. · Вызовы и конструкции <code>word, count, enumerate, short, field</code>
- [L201](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L201) <code>fn Chain::bitmap(&amp;mut self, pool: &amp;BitmapPool&lt;&#x27;_&gt;) -&gt; Result&lt;()&gt;</code> 0x970280, 0x202f310. The bit vector selects between the free link and the virtual serializer. Padding bits are included. · Вызовы и конструкции <code>div_ceil, Missing, count, words, enumerate, word</code>
- [L319](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L319) <code>fn Chain::selection(&amp;mut self, group: &amp;SelectionGroup) -&gt; Result&lt;()&gt;</code> Вызовы и конструкции <code>Missing, bytes, words</code>
- [L358](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L358) <code>pub fn EventRegistry::update(&amp;mut self, event: usize, tag: u32, key: Option&lt;Option&lt;u32&gt;&gt;, enable: bool)</code> 0xa388a0 links a trigger once per list. 0xac0450 unlinks the tag on disable but preserves the bucket even when its last tag leaves. · Вызовы и конструкции <code>contains, retain, change, iter_mut, find, max</code>
- [L401](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L401) <code>fn EventRegistry::default() -&gt; Self</code> Вызовы и конструкции <code>from_fn</code>
- [L570](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L570) <code>pub fn Input&lt;&#x27;_&gt;::checksum(self) -&gt; Result&lt;(u16, u32)&gt;</code> Вызовы и конструкции <code>Chain, Game, word, words, bytes, field</code>
- [L1072](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L1072) <code>fn catalog_crc_flag_width_and_order()</code> 0x9bcf57 between the two words and 0x2023430. · Вызовы и конструкции <code>Record, Short, crc_words, crc_bytes, Catalog, checksum</code>
- [L1094](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L1094) <code>fn disable_preserves_the_bucket_and_reenable_moves_the_trigger_to_the_tail()</code> Вызовы и конструкции <code>update</code>
- [L1111](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L1111) <code>fn includes_chain_the_previous_signature_after_the_source()</code> Вызовы и конструкции <code>include_signature, crc32, to_vec, extend, to_le_bytes</code>
- [L1121](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L1121) <code>fn selection_requires_an_index_for_every_tag()</code> Вызовы и конструкции <code>Selection, checksum, is_err, is_ok</code>
- [L1130](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L1130) <code>fn player_rows_include_the_leading_byte()</code> Вызовы и конструкции <code>Bytes, extend, Players, checksum, crc32</code>
- [L1150](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L1150) <code>fn serial_skips_zero()</code> Вызовы и конструкции <code>OrderSerial, allocate, Order, checksum, crc32, to_le_bytes</code>
- [L1160](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L1160) <code>fn bitmap_selects_payload_and_propagates_missing_children()</code> Вызовы и конструкции <code>Record, Missing, Byte, extend, BitmapBc, checksum</code>
- [L1180](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L1180) <code>fn free_slots_keep_links_and_skip_payloads()</code> Вызовы и конструкции <code>Missing, extend, Pool6c, checksum, crc32</code>
- [L1201](../../../engine/hots-replay-core/src/sync_checksum/subsystems.rs#L1201) <code>fn table_moves_word_29_before_28()</code> Вызовы и конструкции <code>from_fn, TableA4, checksum, swap, crc32, into_iter</code>

## [engine/hots-replay-core/src/tick.rs](../../../engine/hots-replay-core/src/tick.rs)

Tick skeleton: the game step &#96;0x983100&#96; (Base98785) - the clock update and the ordered calls of its body.

Типы и модули <code>GameClock, Gate, StepItem, tests</code>

- [L54](../../../engine/hots-replay-core/src/tick.rs#L54) <code>pub fn GameClock::from_header(header: &amp;[u8]) -&gt; Self</code> Reads the fields from the first &#96;0xa0&#96; bytes of the game object. · Вызовы и конструкции <code>from_le_bytes, try_into, word</code>
- [L69](../../../engine/hots-replay-core/src/tick.rs#L69) <code>pub fn GameClock::write_header(&amp;self, header: &amp;mut [u8])</code> Writes the fields back into a copy of the game object header. · Вызовы и конструкции <code>zip, copy_from_slice, to_le_bytes</code>
- [L87](../../../engine/hots-replay-core/src/tick.rs#L87) <code>pub fn GameClock::written(&amp;self) -&gt; (i32, i32, i32, u32, u32)</code> The fields the clock update writes (&#96;flags&#96;, &#96;rate_80&#96;, &#96;word_94&#96; are only read; subsystems of the same step change &#96;word_94&#96; and may change the others).
- [L94](../../../engine/hots-replay-core/src/tick.rs#L94) <code>pub fn GameClock::advance(&amp;mut self)</code> The clock update of the step (&#96;0x985755..0x9857c2&#96;): game time &#96;+0x100&#96;, &#96;+0x78 += +0x80&#96;, mission time &#96;+0x100&#96; unless flag bit 11; each of the three saturates to &#96;0x7fffffff&#96; when it went negative; then &#96;+0x90 = 1&#96;, &#96;+0x98 = +0x94&#96;. · Вызовы и конструкции <code>wrapping_add</code>
- [L111](../../../engine/hots-replay-core/src/tick.rs#L111) <code>pub fn GameClock::overflowed(&amp;self, counter_2f3d130: u32) -&gt; bool</code> The gate of &#96;0x988790&#96; (&#96;0x9857cd..0x9857f2&#96;): the counter &#96;[0x2f3d130]&#96; reached &#96;0x7ffff&#96;, or one of the three times is saturated.
- [L139](../../../engine/hots-replay-core/src/tick.rs#L139) <code>const fn call(site: u32, target: u32) -&gt; StepItem</code>
- [L143](../../../engine/hots-replay-core/src/tick.rs#L143) <code>const fn gated(site: u32, target: u32, gate: Gate) -&gt; StepItem</code>
- [L233](../../../engine/hots-replay-core/src/tick.rs#L233) <code>pub fn step(clock: &amp;mut GameClock, counter_2f3d130: u32, mut run: impl FnMut(u32, u32, &amp;mut GameClock))</code> Runs the step skeleton on &#96;clock&#96;: advances it at its place and hands every call whose gate is open to &#96;run(site, target, clock)&#96; in order. &#96;flags&#96; gates read &#96;clock.flags&#96; as it is when the gate is reached, so a call that changes the flags is seen by the gates after it. &#96;counter_2f3d130&#96; feeds the overflow gate. · Вызовы и конструкции <code>advance, overflowed, FlagClear, run</code>
- [L262](../../../engine/hots-replay-core/src/tick.rs#L262) <code>fn hex(text: &amp;str) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>step_by, from_str_radix</code>
- [L266](../../../engine/hots-replay-core/src/tick.rs#L266) <code>fn parse(text: &amp;str) -&gt; (Vec&lt;Frame&gt;, Vec&lt;(u32, Vec&lt;(u32, u32)&gt;)&gt;)</code> Вызовы и конструкции <code>let, lines, filter, starts_with, is_empty, split_whitespace</code>
- [L296](../../../engine/hots-replay-core/src/tick.rs#L296) <code>fn check_frames(frames: &amp;[Frame])</code> Only the words the clock update writes are compared: the frame changes other header words too (&#96;+0xc&#96; the unit grid CRC, &#96;+0x60&#96;, &#96;+0x94&#96;, &#96;+0x9c&#96;: reported by step_fixture.py). · Вызовы и конструкции <code>from_header, advance, written</code>
- [L308](../../../engine/hots-replay-core/src/tick.rs#L308) <code>fn clock_update_matches_the_game_on_the_sample()</code> Вызовы и конструкции <code>let, parse, check_frames</code>
- [L315](../../../engine/hots-replay-core/src/tick.rs#L315) <code>fn step_calls_match_the_traced_loops()</code> Вызовы и конструкции <code>let, parse, find, expect, from_header, step</code>
- [L329](../../../engine/hots-replay-core/src/tick.rs#L329) <code>fn times_saturate_and_mission_time_stops_on_flag_11()</code> Вызовы и конструкции <code>advance, overflowed</code>
- [L342](../../../engine/hots-replay-core/src/tick.rs#L342) <code>fn clock_update_matches_the_game_on_a_full_fixture()</code> The whole replay: &#96;STEP_FIXTURE=&lt;step_fixture.py output without --sample&gt;&#96;. · Вызовы и конструкции <code>var, read_to_string, let, parse, check_frames</code>

## [engine/hots-replay-core/src/trace_fixture.rs](../../../engine/hots-replay-core/src/trace_fixture.rs)

[сессия sim-host, 2026-12-03] Test support: the call lists of traced function invocations and the check of every

Типы и модули <code>Call, TracedCall, Run</code>

- [L33](../../../engine/hots-replay-core/src/trace_fixture.rs#L33) <code>pub fn Run::call_list(&amp;self) -&gt; Vec&lt;Call&gt;</code> The traced calls without the markers &#96;0:&lt;function&gt;&#96; (a function entered inside a page, &#96;full_trace_tree.py&#96;). · Вызовы и конструкции <code>filter</code>
- [L39](../../../engine/hots-replay-core/src/trace_fixture.rs#L39) <code>pub fn Run::own_calls(&amp;self, own: std::ops::Range&lt;u32&gt;) -&gt; Vec&lt;&amp;TracedCall&gt;</code> The calls made by the function&#x27;s own code (sites in &#96;own&#96;) and the markers of the functions it entered inside a page; the calls of those (sites outside &#96;own&#96;) are left out. · Вызовы и конструкции <code>filter, contains</code>
- [L45](../../../engine/hots-replay-core/src/trace_fixture.rs#L45) <code>pub fn parse(text: &amp;str, tag: Option&lt;&amp;str&gt;) -&gt; Vec&lt;Run&gt;</code> Every line of &#96;text&#96; that starts with &#96;&lt;tag&gt; &#96; (any tag when &#96;tag&#96; is &#96;None&#96;). · Вызовы и конструкции <code>lines, filter, starts_with, trim, is_empty, is_none_or</code>
- [L71](../../../engine/hots-replay-core/src/trace_fixture.rs#L71) <code>pub fn assert_same_calls(port: &amp;[Call], traced: &amp;[Call])</code> The port&#x27;s calls against the traced ones; on a mismatch the first differing position, in hex. · Вызовы и конструкции <code>zip, position, unwrap_or, min, map_or, to_string</code>
- [L82](../../../engine/hots-replay-core/src/trace_fixture.rs#L82) <code>pub fn checkers() -&gt; Vec&lt;(u32, &amp;&#x27;static str, fn(&amp;Run))&gt;</code> The checkers: (function RVA, name, replay of one invocation - panics on a mismatch). · Вызовы и конструкции <code>check_one, check_add</code>
- [L185](../../../engine/hots-replay-core/src/trace_fixture.rs#L185) <code>pub fn replay(runs: &amp;[Run], check: fn(&amp;Run)) -&gt; Vec&lt;String&gt;</code> Replays &#96;runs&#96; with &#96;check&#96;; the panics&#x27; messages of the failing invocations. · Вызовы и конструкции <code>catch_unwind, check, cloned, or_else, to_string, unwrap_or_default</code>
- [L202](../../../engine/hots-replay-core/src/trace_fixture.rs#L202) <code>pub fn replay_with(runs: &amp;[Run], rva: u32, check: fn(&amp;Run, u32)) -&gt; Vec&lt;String&gt;</code> [&#96;replay&#96;] for a checker that also takes the function&#x27;s RVA. · Вызовы и конструкции <code>catch_unwind, check, cloned, unwrap_or_default</code>
- [L214](../../../engine/hots-replay-core/src/trace_fixture.rs#L214) <code>fn parse_both_formats()</code> Вызовы и конструкции <code>parse</code>
- [L225](../../../engine/hots-replay-core/src/trace_fixture.rs#L225) <code>fn full_trace_check()</code> All ported functions against a folder of call lists from a whole-frame page trace, in one run. · Вызовы и конструкции <code>var, take_hook, set_hook, checkers, join, read_to_string</code>

## [engine/hots-replay-core/src/tracked_units.rs](../../../engine/hots-replay-core/src/tracked_units.rs)

The effect on each tracked unit (Base98785): &#96;0xc30250(list, args)&#96; ([&#96;effect_on_tracked&#96;]), called by

Типы и модули <code>TrackedHost, tests</code>

- [L15](../../../engine/hots-replay-core/src/tracked_units.rs#L15) <code>fn read_u8(&amp;mut self, at: u64) -&gt; u8;</code>
- [L16](../../../engine/hots-replay-core/src/tracked_units.rs#L16) <code>fn read_u32(&amp;mut self, at: u64) -&gt; u32;</code>
- [L17](../../../engine/hots-replay-core/src/tracked_units.rs#L17) <code>fn read_u64(&amp;mut self, at: u64) -&gt; u64;</code>
- [L18](../../../engine/hots-replay-core/src/tracked_units.rs#L18) <code>fn write_u8(&amp;mut self, at: u64, value: u8);</code>
- [L19](../../../engine/hots-replay-core/src/tracked_units.rs#L19) <code>fn write_u32(&amp;mut self, at: u64, value: u32);</code>
- [L20](../../../engine/hots-replay-core/src/tracked_units.rs#L20) <code>fn write_u64(&amp;mut self, at: u64, value: u64);</code>
- [L22](../../../engine/hots-replay-core/src/tracked_units.rs#L22) <code>fn global(&amp;mut self, rva: u32) -&gt; u64;</code> The address of the image&#x27;s global at &#96;rva&#96;.
- [L24](../../../engine/hots-replay-core/src/tracked_units.rs#L24) <code>fn local(&amp;mut self, bytes: u32) -&gt; u64;</code> A local of the engine function (stack memory) of &#96;bytes&#96;: its address.
- [L26](../../../engine/hots-replay-core/src/tracked_units.rs#L26) <code>fn f1a21ef0(&amp;mut self, ret: u32, bytes: u64);</code> &#96;0x1a21ef0&#96;: the stack probe of the ids&#x27; room (&#96;bytes&#96;).
- [L28](../../../engine/hots-replay-core/src/tracked_units.rs#L28) <code>fn f63d630(&amp;mut self, ret: u32, id_at: u64) -&gt; u64;</code> &#96;0x63d630(&amp;id)&#96;: a unit (0 = none).
- [L30](../../../engine/hots-replay-core/src/tracked_units.rs#L30) <code>fn f640360(&amp;mut self, ret: u32, args: &amp;[u64; 7]);</code> &#96;0x640360(filter, out, unit, caster, player, &amp;mask, table)&#96;.
- [L32](../../../engine/hots-replay-core/src/tracked_units.rs#L32) <code>fn fa1e580(&amp;mut self, ret: u32, ctx: u64, out: u64, n: u64) -&gt; u64;</code> &#96;0xa1e580(ctx, out, 0)&#96;: an instance.
- [L34](../../../engine/hots-replay-core/src/tracked_units.rs#L34) <code>fn f63ef50(&amp;mut self, ret: u32, at: u64, unit: u64);</code> &#96;0x63ef50(at, unit)&#96;, &#96;0xa234e0(instance)&#96;, &#96;0xa23630(instance)&#96;.
- [L35](../../../engine/hots-replay-core/src/tracked_units.rs#L35) <code>fn fa234e0(&amp;mut self, ret: u32, instance: u64);</code>
- [L36](../../../engine/hots-replay-core/src/tracked_units.rs#L36) <code>fn fa23630(&amp;mut self, ret: u32, instance: u64);</code>
- [L38](../../../engine/hots-replay-core/src/tracked_units.rs#L38) <code>fn fb2f150(&amp;mut self, ret: u32, out: u64, field: u64, instance_at: u64);</code> &#96;0xb2f150(out, field, &amp;instance)&#96; ([&#96;crate::effect_run&#96;]), &#96;0x9b2ea0(&amp;instance)&#96;.
- [L39](../../../engine/hots-replay-core/src/tracked_units.rs#L39) <code>fn f9b2ea0(&amp;mut self, ret: u32, at: u64);</code>
- [L47](../../../engine/hots-replay-core/src/tracked_units.rs#L47) <code>pub fn effect_on_tracked&lt;H: TrackedHost&gt;(h: &amp;mut H, list: u64, args: u64)</code> &#96;0xc30250(list, args)&#96;: &#96;args&#96; = {&#96;&amp;ctx&#96;, &#96;&amp;caster&#96;, &#96;&amp;handle&#96;, filter}. Each id of the list: the unit (&#96;0x63d630&#96;); the filter &#96;0x640360(filter, &amp;out, unit, caster, caster&#x27;s player +0x44, &amp;ANY, 0x2f74268)&#96; passing (&#96;out&#96; = 0): an instance of the context (&#96;0xa1e580&#96;) with the caster (&#96;+0x268&#96; raised, &#96;+0x58&#96; by &#96;0x63ef50&#96;, &#96;+ · Вызовы и конструкции <code>read_u32, wrapping_add, f1a21ef0, local, read_u64, write_u32</code>
- [L124](../../../engine/hots-replay-core/src/tracked_units.rs#L124) <code>fn Tracked::read_u8(&amp;mut self, _: u64) -&gt; u8</code>
- [L127](../../../engine/hots-replay-core/src/tracked_units.rs#L127) <code>fn Tracked::read_u32(&amp;mut self, at: u64) -&gt; u32</code> Вызовы и конструкции <code>filter, count, is_some_and</code>
- [L135](../../../engine/hots-replay-core/src/tracked_units.rs#L135) <code>fn Tracked::read_u64(&amp;mut self, _: u64) -&gt; u64</code>
- [L138](../../../engine/hots-replay-core/src/tracked_units.rs#L138) <code>fn Tracked::write_u8(&amp;mut self, _: u64, _: u8)</code>
- [L139](../../../engine/hots-replay-core/src/tracked_units.rs#L139) <code>fn Tracked::write_u32(&amp;mut self, _: u64, _: u32)</code>
- [L140](../../../engine/hots-replay-core/src/tracked_units.rs#L140) <code>fn Tracked::write_u64(&amp;mut self, _: u64, _: u64)</code>
- [L141](../../../engine/hots-replay-core/src/tracked_units.rs#L141) <code>fn Tracked::global(&amp;mut self, rva: u32) -&gt; u64</code>
- [L144](../../../engine/hots-replay-core/src/tracked_units.rs#L144) <code>fn Tracked::local(&amp;mut self, bytes: u32) -&gt; u64</code> Вызовы и конструкции <code>max</code>
- [L148](../../../engine/hots-replay-core/src/tracked_units.rs#L148) <code>fn Tracked::f1a21ef0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L151](../../../engine/hots-replay-core/src/tracked_units.rs#L151) <code>fn Tracked::f63d630(&amp;mut self, ret: u32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, is_some_and</code>
- [L155](../../../engine/hots-replay-core/src/tracked_units.rs#L155) <code>fn Tracked::f640360(&amp;mut self, ret: u32, args: &amp;[u64; 7])</code> Вызовы и конструкции <code>call</code>
- [L159](../../../engine/hots-replay-core/src/tracked_units.rs#L159) <code>fn Tracked::fa1e580(&amp;mut self, ret: u32, _: u64, out: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L163](../../../engine/hots-replay-core/src/tracked_units.rs#L163) <code>fn Tracked::f63ef50(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L166](../../../engine/hots-replay-core/src/tracked_units.rs#L166) <code>fn Tracked::fa234e0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L169](../../../engine/hots-replay-core/src/tracked_units.rs#L169) <code>fn Tracked::fa23630(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L172](../../../engine/hots-replay-core/src/tracked_units.rs#L172) <code>fn Tracked::fb2f150(&amp;mut self, ret: u32, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L175](../../../engine/hots-replay-core/src/tracked_units.rs#L175) <code>fn Tracked::f9b2ea0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L180](../../../engine/hots-replay-core/src/tracked_units.rs#L180) <code>pub(crate) fn check_effect_on_tracked(run: &amp;Run)</code> Вызовы и конструкции <code>effect_on_tracked, check</code>
- [L187](../../../engine/hots-replay-core/src/tracked_units.rs#L187) <code>fn tracked_in_the_trace_format()</code> Вызовы и конструкции <code>check_effect_on_tracked, parse</code>

## [engine/hots-replay-core/src/trigger_logic.rs](../../../engine/hots-replay-core/src/trigger_logic.rs)

&#96;CTrigger::Logic&#96; (&#96;0xac0c90&#96;, Base98785): the trigger system&#x27;s part of the game step - skeleton.

Типы и модули <code>Call, Trigger, RunPath, TriggerVm, DispatchStats, DispatchHost, tests</code>

- [L56](../../../engine/hots-replay-core/src/trigger_logic.rs#L56) <code>pub fn logic_calls(phase: bool, events: Option&lt;&amp;[Vec&lt;Call&gt;]&gt;) -&gt; Vec&lt;Call&gt;</code> Direct calls of one &#96;0xac0c90&#96; invocation. &#96;events&#96;: &#96;None&#96; when the queue was empty; otherwise, per queued event, the calls its dispatch made (starting with [&#96;DISPATCH_HEAD&#96;]; the trigger runs inside are not modelled here). · Вызовы и конструкции <code>extend, extend_from_slice, repeat, take</code>
- [L79](../../../engine/hots-replay-core/src/trigger_logic.rs#L79) <code>pub fn split_events(dispatch: &amp;[Call]) -&gt; Option&lt;Vec&lt;Vec&lt;Call&gt;&gt;&gt;</code> Splits the dispatch part of a traced invocation into its events: each starts with [&#96;DISPATCH_HEAD&#96;]. · Вызовы и конструкции <code>starts_with, to_vec, last_mut</code>
- [L106](../../../engine/hots-replay-core/src/trigger_logic.rs#L106) <code>pub fn trigger_index(handle: u32) -&gt; Option&lt;u32&gt;</code> Index of a trigger handle in the table: &#96;handle &gt;&gt; 20&#96;; handles &#96;0&#96; and &#96;u32::MAX&#96; are skipped (&#96;lea eax, [r9 - 1]; cmp eax, -3; ja skip&#96;). The dispatch also skips an index not below the table&#x27;s count. · Вызовы и конструкции <code>wrapping_sub, then_some</code>
- [L111](../../../engine/hots-replay-core/src/trigger_logic.rs#L111) <code>pub fn trigger_slot(index: u32) -&gt; (u32, u32)</code> (block, record in the block) of a trigger index.
- [L168](../../../engine/hots-replay-core/src/trigger_logic.rs#L168) <code>fn run_depth(&amp;mut self) -&gt; u32;</code> &#96;0xa8e7d0&#96;: &#96;[0x2f71528]&#96;.
- [L170](../../../engine/hots-replay-core/src/trigger_logic.rs#L170) <code>fn thread_count(&amp;mut self) -&gt; u32;</code> &#96;0xa8dee0&#96;: &#96;[0x364f210]&#96;.
- [L172](../../../engine/hots-replay-core/src/trigger_logic.rs#L172) <code>fn new_thread(&amp;mut self) -&gt; Option&lt;Self::Thread&gt;;</code> &#96;0xa8ee80&#96;.
- [L174](../../../engine/hots-replay-core/src/trigger_logic.rs#L174) <code>fn setup_thread(&amp;mut self, thread: &amp;mut Self::Thread, handle: u32) -&gt; bool;</code> &#96;0xa8ebc0(thread, &amp;handle)&#96;.
- [L176](../../../engine/hots-replay-core/src/trigger_logic.rs#L176) <code>fn release_thread(&amp;mut self, thread: Self::Thread);</code> &#96;0xa8def0&#96;.
- [L178](../../../engine/hots-replay-core/src/trigger_logic.rs#L178) <code>fn set_context(&amp;mut self, thread: &amp;mut Self::Thread);</code> &#96;0xa910b0(thread, context)&#96;.
- [L180](../../../engine/hots-replay-core/src/trigger_logic.rs#L180) <code>fn execute(&amp;mut self, thread: &amp;mut Self::Thread, flags: u32, function: i32) -&gt; bool;</code> &#96;0xa8e190(thread, &amp;flags, function)&#96;: conditions and actions; true when they ran through.
- [L182](../../../engine/hots-replay-core/src/trigger_logic.rs#L182) <code>fn set_thread_successes(&amp;mut self, thread: &amp;mut Self::Thread, successes: u32);</code> &#96;+0x144&#96; of the thread.
- [L185](../../../engine/hots-replay-core/src/trigger_logic.rs#L185) <code>fn report(&amp;mut self, trigger: &amp;Trigger, code: u32);</code> &#96;0x280b70&#96; (text buffer of 0x100) + &#96;0xac1e10(trigger, &amp;{code, text})&#96; + &#96;0x280220&#96; when the text was moved to the heap.
- [L187](../../../engine/hots-replay-core/src/trigger_logic.rs#L187) <code>fn mark_running_thread(&amp;mut self);</code> &#96;0xa8e600()&#96;: the running thread, if any, gets &#96;+0x20 &#124;= 8&#96;.
- [L192](../../../engine/hots-replay-core/src/trigger_logic.rs#L192) <code>pub fn run_trigger&lt;V: TriggerVm&gt;(trigger: &amp;mut Trigger, flags: u32, vm: &amp;mut V) -&gt; RunPath</code> &#96;0xac0540(trigger, &amp;flags, context, out)&#96;: run a trigger&#x27;s conditions and actions on a new thread. The context (&#96;0xa910b0&#96;) and the thread id written to &#96;out&#96; are the caller&#x27;s business ([&#96;TriggerVm::set_context&#96;]). · Вызовы и конструкции <code>run_depth, report, mark_running_thread, thread_count, new_thread, setup_thread</code>
- [L243](../../../engine/hots-replay-core/src/trigger_logic.rs#L243) <code>fn accepts(&amp;mut self) -&gt; bool;</code> &#96;0xa3ac00(0xa3a9a0(), event, list)&#96;: false = the event is not dispatched at all.
- [L245](../../../engine/hots-replay-core/src/trigger_logic.rs#L245) <code>fn matches(&amp;mut self, trigger: &amp;Trigger, index: u32) -&gt; bool;</code> &#96;vt + 0x48&#96; of the trigger&#x27;s event &#96;index&#96;: does it match the dispatched event?
- [L249](../../../engine/hots-replay-core/src/trigger_logic.rs#L249) <code>fn debugger(&amp;mut self) -&gt; bool;</code> &#96;0x7c13e0&#96;: &#96;[[0x34eb420] + 0x948]&#96; when &#96;[0x34eb428]&#96; is set: the trigger debugger is on (it then logs the event before the run and the run after it, &#96;0xac1c30&#96;); the dispatch then sets up its text buffer of 0x100 (&#96;0x280b70&#96;, released by &#96;0x280220&#96; after the run when it moved to the heap).
- [L251](../../../engine/hots-replay-core/src/trigger_logic.rs#L251) <code>fn debug_log(&amp;mut self, trigger: &amp;Trigger, after: bool);</code> &#96;0xac1c30(trigger, text, after)&#96; with the event&#x27;s text (&#96;vt + 0x50&#96; of the event or &#96;0x7c19e0&#96;).
- [L253](../../../engine/hots-replay-core/src/trigger_logic.rs#L253) <code>fn enter_execute_zone(&amp;mut self);</code> &#96;0x274e80&#96;: profiler zone &#96;CTrigger::ExecuteWrapper&#96;, entered while &#96;[0x3674988]&#96; is set.
- [L258](../../../engine/hots-replay-core/src/trigger_logic.rs#L258) <code>pub fn dispatch&lt;H: DispatchHost&gt;( handles: &amp;[u32], triggers: &amp;mut [Trigger], stats: &amp;mut DispatchStats, host: &amp;mut H, )</code> &#96;0xac0160(event, list)&#96;: offers one event to the triggers of &#96;handles&#96; (the list&#x27;s &#96;+0x10&#96; array, &#96;[list]&#96; entries) in order. A trigger runs at most once per event: on its first matching event. · Вызовы и конструкции <code>wrapping_add, accepts, trigger_index, get_mut, find, matches</code>
- [L304](../../../engine/hots-replay-core/src/trigger_logic.rs#L304) <code>fn parse(text: &amp;str) -&gt; Vec&lt;Invocation&gt;</code> Вызовы и конструкции <code>lines, filter, starts_with, split_whitespace, skip, next</code>
- [L335](../../../engine/hots-replay-core/src/trigger_logic.rs#L335) <code>fn Recorder::run_depth(&amp;mut self) -&gt; u32</code>
- [L339](../../../engine/hots-replay-core/src/trigger_logic.rs#L339) <code>fn Recorder::thread_count(&amp;mut self) -&gt; u32</code>
- [L343](../../../engine/hots-replay-core/src/trigger_logic.rs#L343) <code>fn Recorder::new_thread(&amp;mut self) -&gt; Option&lt;()&gt;</code>
- [L347](../../../engine/hots-replay-core/src/trigger_logic.rs#L347) <code>fn Recorder::setup_thread(&amp;mut self, _: &amp;mut (), _: u32) -&gt; bool</code>
- [L351](../../../engine/hots-replay-core/src/trigger_logic.rs#L351) <code>fn Recorder::release_thread(&amp;mut self, _: ())</code>
- [L354](../../../engine/hots-replay-core/src/trigger_logic.rs#L354) <code>fn Recorder::set_context(&amp;mut self, _: &amp;mut ())</code>
- [L357](../../../engine/hots-replay-core/src/trigger_logic.rs#L357) <code>fn Recorder::execute(&amp;mut self, _: &amp;mut (), flags: u32, _: i32) -&gt; bool</code>
- [L362](../../../engine/hots-replay-core/src/trigger_logic.rs#L362) <code>fn Recorder::set_thread_successes(&amp;mut self, _: &amp;mut (), _: u32)</code>
- [L363](../../../engine/hots-replay-core/src/trigger_logic.rs#L363) <code>fn Recorder::report(&amp;mut self, _: &amp;Trigger, _: u32)</code> Вызовы и конструкции <code>last, extend</code>
- [L371](../../../engine/hots-replay-core/src/trigger_logic.rs#L371) <code>fn Recorder::mark_running_thread(&amp;mut self)</code>
- [L377](../../../engine/hots-replay-core/src/trigger_logic.rs#L377) <code>fn Recorder::accepts(&amp;mut self) -&gt; bool</code> Вызовы и конструкции <code>extend</code>
- [L381](../../../engine/hots-replay-core/src/trigger_logic.rs#L381) <code>fn Recorder::matches(&amp;mut self, _: &amp;Trigger, _: u32) -&gt; bool</code> Вызовы и конструкции <code>let, pop_front, expect</code>
- [L386](../../../engine/hots-replay-core/src/trigger_logic.rs#L386) <code>fn Recorder::debugger(&amp;mut self) -&gt; bool</code> Вызовы и конструкции <code>extend</code>
- [L390](../../../engine/hots-replay-core/src/trigger_logic.rs#L390) <code>fn Recorder::debug_log(&amp;mut self, _: &amp;Trigger, _: bool)</code>
- [L393](../../../engine/hots-replay-core/src/trigger_logic.rs#L393) <code>fn Recorder::enter_execute_zone(&amp;mut self)</code>
- [L402](../../../engine/hots-replay-core/src/trigger_logic.rs#L402) <code>fn rebuild_event(event: &amp;[Call]) -&gt; Vec&lt;Call&gt;</code> One traced event rebuilt by [&#96;dispatch&#96;]: the matcher calls (&#96;0xac02a4&#96;) are its questions, a match being the one followed by the &#96;ExecuteWrapper&#96; zone. Triggers that never matched cannot be told apart in the trace (each is given one event of its own: the calls are the same); a matched trigger gets the matchers since the previou · Вызовы и конструкции <code>enumerate, push_back, dispatch, is_empty, filter, count</code>
- [L436](../../../engine/hots-replay-core/src/trigger_logic.rs#L436) <code>fn trigger_run_paths()</code> The error paths of [&#96;run_trigger&#96;], from the machine code of &#96;0xac0540&#96; (the traces show only &#96;Ran&#96;). · Вызовы и конструкции <code>Limits, run_depth, thread_count, new_thread, then_some, setup_thread</code>
- [L497](../../../engine/hots-replay-core/src/trigger_logic.rs#L497) <code>fn check(invocations: &amp;[Invocation]) -&gt; (usize, usize)</code> Rebuilds every invocation from its phase and its events and compares call by call; checks where the RNG and the unit grid changed. · Вызовы и конструкции <code>let, position, expect, split_events, logic_calls, as_deref</code>
- [L533](../../../engine/hots-replay-core/src/trigger_logic.rs#L533) <code>fn trigger_logic_matches_the_traced_loops()</code> Вызовы и конструкции <code>parse, let, check</code>
- [L543](../../../engine/hots-replay-core/src/trigger_logic.rs#L543) <code>fn trigger_logic_matches_a_full_fixture()</code> The whole window: &#96;TRIGGER_FIXTURE=&lt;trigger_fixture.py output without --loops&gt;&#96;. · Вызовы и конструкции <code>var, parse, read_to_string, let, check</code>

## [engine/hots-replay-core/src/trigger_send.rs](../../../engine/hots-replay-core/src/trigger_send.rs)

[сессия sim-host, 2026-12-04] A generic trigger event sent by name from a script (Base98785): the native

Типы и модули <code>TriggerSendHost, tests</code>

- [L19](../../../engine/hots-replay-core/src/trigger_send.rs#L19) <code>fn read_u8(&amp;mut self, at: u64) -&gt; u8;</code>
- [L20](../../../engine/hots-replay-core/src/trigger_send.rs#L20) <code>fn read_u32(&amp;mut self, at: u64) -&gt; u32;</code>
- [L21](../../../engine/hots-replay-core/src/trigger_send.rs#L21) <code>fn read_u64(&amp;mut self, at: u64) -&gt; u64;</code>
- [L22](../../../engine/hots-replay-core/src/trigger_send.rs#L22) <code>fn write_u8(&amp;mut self, at: u64, value: u8);</code>
- [L23](../../../engine/hots-replay-core/src/trigger_send.rs#L23) <code>fn write_u32(&amp;mut self, at: u64, value: u32);</code>
- [L24](../../../engine/hots-replay-core/src/trigger_send.rs#L24) <code>fn write_u64(&amp;mut self, at: u64, value: u64);</code>
- [L26](../../../engine/hots-replay-core/src/trigger_send.rs#L26) <code>fn local(&amp;mut self, bytes: u32) -&gt; u64;</code> A local (stack memory) of &#96;bytes&#96;: its address.
- [L28](../../../engine/hots-replay-core/src/trigger_send.rs#L28) <code>fn f1ff6c20(&amp;mut self, site: u32, handle: u32, reference: u64) -&gt; u64;</code> &#96;0x1ff6c20(handle, &amp;reference)&#96;: the text of a string handle (its object counted into &#96;[reference]&#96;).
- [L30](../../../engine/hots-replay-core/src/trigger_send.rs#L30) <code>fn virtual_call(&amp;mut self, site: u32, object: u64, offset: u32);</code> &#96;[[object] + offset](object)&#96;: &#96;+0x10&#96; a reference taken, &#96;+0x18&#96; let go.
- [L32](../../../engine/hots-replay-core/src/trigger_send.rs#L32) <code>fn describe(&amp;mut self, site: u32, event: u64, text: u64);</code> &#96;[[event] + 0x50](event, &amp;text)&#96;: the event&#x27;s description into a text builder.
- [L35](../../../engine/hots-replay-core/src/trigger_send.rs#L35) <code>fn fbfb7a0(&amp;mut self, site: u32, text: u64);</code> &#96;0xbfb7a0(&amp;text)&#96; ([&#96;send_named&#96;]), &#96;0xbfb130(&amp;text, source)&#96; ([&#96;named_event&#96;]), &#96;0xac14c0(event)&#96; ([&#96;dispatch&#96;]).
- [L36](../../../engine/hots-replay-core/src/trigger_send.rs#L36) <code>fn fbfb130(&amp;mut self, site: u32, text: u64, source: u64) -&gt; u64;</code>
- [L37](../../../engine/hots-replay-core/src/trigger_send.rs#L37) <code>fn fac14c0(&amp;mut self, site: u32, event: u64);</code>
- [L40](../../../engine/hots-replay-core/src/trigger_send.rs#L40) <code>fn fa3a9a0(&amp;mut self, site: u32) -&gt; u64;</code> &#96;0xa3a9a0()&#96;: the game; &#96;0xa3b000(game, 4)&#96;: whether triggers of kind 4 listen; &#96;0xa8e600()&#96;: the running trigger&#x27;s source.
- [L41](../../../engine/hots-replay-core/src/trigger_send.rs#L41) <code>fn fa3b000(&amp;mut self, site: u32, game: u64, kind: u32) -&gt; bool;</code>
- [L42](../../../engine/hots-replay-core/src/trigger_send.rs#L42) <code>fn fa8e600(&amp;mut self, site: u32) -&gt; u64;</code>
- [L44](../../../engine/hots-replay-core/src/trigger_send.rs#L44) <code>fn fa38ab0(&amp;mut self, site: u32, kind: u32) -&gt; u64;</code> &#96;0xa38ab0(4)&#96;: a new event of type 4.
- [L46](../../../engine/hots-replay-core/src/trigger_send.rs#L46) <code>fn f2d2f90(&amp;mut self, site: u32, chars: u64, length: u32, seed: u32) -&gt; u32;</code> &#96;0x2d2f90(chars, length, seed)&#96;: the name&#x27;s hash; &#96;0x2d3c30(&amp;reference, &amp;text, hash)&#96;: the interned name.
- [L47](../../../engine/hots-replay-core/src/trigger_send.rs#L47) <code>fn f2d3c30(&amp;mut self, site: u32, reference: u64, text: u64, hash: u32);</code>
- [L49](../../../engine/hots-replay-core/src/trigger_send.rs#L49) <code>fn fa8e730(&amp;mut self, site: u32, source: u64, value: u32) -&gt; u64;</code> &#96;0xa8e730(source, 0)&#96;, &#96;0xbfaf30(event, a)&#96;: the event&#x27;s source.
- [L50](../../../engine/hots-replay-core/src/trigger_send.rs#L50) <code>fn fbfaf30(&amp;mut self, site: u32, event: u64, a: u64);</code>
- [L52](../../../engine/hots-replay-core/src/trigger_send.rs#L52) <code>fn fabf470(&amp;mut self, site: u32, out: u64, guard: u64, text: u64);</code> &#96;0xabf470(&amp;out, &amp;guard, &amp;text)&#96;: the guard&#x27;s state for the event.
- [L54](../../../engine/hots-replay-core/src/trigger_send.rs#L54) <code>fn fac0160(&amp;mut self, site: u32, event: u64, list: u64);</code> &#96;0xac0160(event, &amp;list)&#96; (ported: &#96;trigger_logic.rs&#96;), &#96;0xa3a860(event)&#96;.
- [L55](../../../engine/hots-replay-core/src/trigger_send.rs#L55) <code>fn fa3a860(&amp;mut self, site: u32, event: u64);</code>
- [L57](../../../engine/hots-replay-core/src/trigger_send.rs#L57) <code>fn f25f5e0(&amp;mut self, site: u32, pool: u64, memory: u64, bytes: u32);</code> &#96;0x25f5e0(0x3014380, memory, bytes)&#96; / &#96;0x280220(memory, 0)&#96;: a buffer freed.
- [L58](../../../engine/hots-replay-core/src/trigger_send.rs#L58) <code>fn f280220(&amp;mut self, site: u32, memory: u64, value: u32);</code>
- [L63](../../../engine/hots-replay-core/src/trigger_send.rs#L63) <code>pub fn send_text&lt;H: TriggerSendHost&gt;(h: &amp;mut H, handle: u32)</code> &#96;0x20dd470(handle)&#96;: the native: the text of the string handle, when it has at least one character, sent as a named event ([&#96;send_named&#96;]); the reference to its object let go. · Вызовы и конструкции <code>local, write_u64, f1ff6c20, read_u64, read_u32, fbfb7a0</code>
- [L88](../../../engine/hots-replay-core/src/trigger_send.rs#L88) <code>pub fn send_named&lt;H: TriggerSendHost&gt;(h: &amp;mut H, text: u64, return_site: u32)</code> &#96;0xbfb7a0(&amp;text)&#96;: when triggers of kind 4 listen, the named event made with the running trigger&#x27;s source and dispatched (a tail call of &#96;0xac14c0&#96;: its return address is the caller&#x27;s). · Вызовы и конструкции <code>fa3a9a0, fa3b000, fa8e600, fbfb130, fac14c0</code>
- [L100](../../../engine/hots-replay-core/src/trigger_send.rs#L100) <code>pub fn named_event&lt;H: TriggerSendHost&gt;(h: &amp;mut H, text: u64, source: u64) -&gt; u64</code> &#96;0xbfb130(&amp;text, source)&#96;: a new event of type 4 named by the interned text (its hash seeded &#96;NAME_SEED&#96;), the source set when it has one. · Вызовы и конструкции <code>fa38ab0, local, write_u64, read_u64, read_u32, f2d2f90</code>
- [L138](../../../engine/hots-replay-core/src/trigger_send.rs#L138) <code>pub fn dispatch&lt;H: TriggerSendHost&gt;(h: &amp;mut H, event: u64)</code> &#96;0xac14c0(event)&#96;: the event described, then, unless the nesting guard (limit 1000) refuses it, dispatched to the triggers (&#96;0xac0160&#96; with an empty list of 0x40, freed after) and finished (&#96;0xa3a860&#96;); the guard&#x27;s depth taken back; the description freed. · Вызовы и конструкции <code>local, write_u32, write_u64, describe, read_u32, write_u8</code>
- [L208](../../../engine/hots-replay-core/src/trigger_send.rs#L208) <code>fn Recorder::new(traced: Vec&lt;Call&gt;) -&gt; Self</code>
- [L211](../../../engine/hots-replay-core/src/trigger_send.rs#L211) <code>fn Recorder::has(&amp;self, site: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L214](../../../engine/hots-replay-core/src/trigger_send.rs#L214) <code>fn Recorder::call(&amp;mut self, site: u32, target: u32)</code>
- [L217](../../../engine/hots-replay-core/src/trigger_send.rs#L217) <code>fn Recorder::byte(&amp;self, at: u64) -&gt; u8</code> Вызовы и конструкции <code>unwrap_or</code>
- [L225](../../../engine/hots-replay-core/src/trigger_send.rs#L225) <code>fn Recorder::read_u8(&amp;mut self, at: u64) -&gt; u8</code> Вызовы и конструкции <code>byte</code>
- [L228](../../../engine/hots-replay-core/src/trigger_send.rs#L228) <code>fn Recorder::read_u32(&amp;mut self, at: u64) -&gt; u32</code> Вызовы и конструкции <code>fold, byte</code>
- [L231](../../../engine/hots-replay-core/src/trigger_send.rs#L231) <code>fn Recorder::read_u64(&amp;mut self, at: u64) -&gt; u64</code> Вызовы и конструкции <code>fold, byte</code>
- [L234](../../../engine/hots-replay-core/src/trigger_send.rs#L234) <code>fn Recorder::write_u8(&amp;mut self, at: u64, value: u8)</code> Вызовы и конструкции <code>insert</code>
- [L237](../../../engine/hots-replay-core/src/trigger_send.rs#L237) <code>fn Recorder::write_u32(&amp;mut self, at: u64, value: u32)</code> Вызовы и конструкции <code>to_le_bytes, into_iter, enumerate, insert</code>
- [L242](../../../engine/hots-replay-core/src/trigger_send.rs#L242) <code>fn Recorder::write_u64(&amp;mut self, at: u64, value: u64)</code> Вызовы и конструкции <code>to_le_bytes, into_iter, enumerate, insert</code>
- [L247](../../../engine/hots-replay-core/src/trigger_send.rs#L247) <code>fn Recorder::local(&amp;mut self, bytes: u32) -&gt; u64</code>
- [L252](../../../engine/hots-replay-core/src/trigger_send.rs#L252) <code>fn Recorder::f1ff6c20(&amp;mut self, site: u32, _handle: u32, reference: u64) -&gt; u64</code> Вызовы и конструкции <code>call, has, write_u64, write_u32</code>
- [L264](../../../engine/hots-replay-core/src/trigger_send.rs#L264) <code>fn Recorder::virtual_call(&amp;mut self, site: u32, _object: u64, _offset: u32)</code> Вызовы и конструкции <code>filter, map_or, call</code>
- [L268](../../../engine/hots-replay-core/src/trigger_send.rs#L268) <code>fn Recorder::describe(&amp;mut self, site: u32, _event: u64, text: u64)</code> Вызовы и конструкции <code>virtual_call, has, write_u32</code>
- [L275](../../../engine/hots-replay-core/src/trigger_send.rs#L275) <code>fn Recorder::fbfb7a0(&amp;mut self, site: u32, _text: u64)</code> Вызовы и конструкции <code>call</code>
- [L278](../../../engine/hots-replay-core/src/trigger_send.rs#L278) <code>fn Recorder::fbfb130(&amp;mut self, _site: u32, _text: u64, _source: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L282](../../../engine/hots-replay-core/src/trigger_send.rs#L282) <code>fn Recorder::fac14c0(&amp;mut self, site: u32, _event: u64)</code> Вызовы и конструкции <code>call</code>
- [L285](../../../engine/hots-replay-core/src/trigger_send.rs#L285) <code>fn Recorder::fa3a9a0(&amp;mut self, site: u32) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L289](../../../engine/hots-replay-core/src/trigger_send.rs#L289) <code>fn Recorder::fa3b000(&amp;mut self, site: u32, _game: u64, _kind: u32) -&gt; bool</code> Вызовы и конструкции <code>call, has</code>
- [L293](../../../engine/hots-replay-core/src/trigger_send.rs#L293) <code>fn Recorder::fa8e600(&amp;mut self, site: u32) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L297](../../../engine/hots-replay-core/src/trigger_send.rs#L297) <code>fn Recorder::fa38ab0(&amp;mut self, site: u32, _kind: u32) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L301](../../../engine/hots-replay-core/src/trigger_send.rs#L301) <code>fn Recorder::f2d2f90(&amp;mut self, site: u32, _chars: u64, _length: u32, _seed: u32) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L305](../../../engine/hots-replay-core/src/trigger_send.rs#L305) <code>fn Recorder::f2d3c30(&amp;mut self, site: u32, reference: u64, _text: u64, _hash: u32)</code> Вызовы и конструкции <code>call, has, write_u64</code>
- [L311](../../../engine/hots-replay-core/src/trigger_send.rs#L311) <code>fn Recorder::fa8e730(&amp;mut self, site: u32, _source: u64, _value: u32) -&gt; u64</code> Вызовы и конструкции <code>call, has</code>
- [L319](../../../engine/hots-replay-core/src/trigger_send.rs#L319) <code>fn Recorder::fbfaf30(&amp;mut self, site: u32, _event: u64, _a: u64)</code> Вызовы и конструкции <code>call</code>
- [L322](../../../engine/hots-replay-core/src/trigger_send.rs#L322) <code>fn Recorder::fabf470(&amp;mut self, site: u32, out: u64, _guard: u64, _text: u64)</code> Вызовы и конструкции <code>call, write_u64, write_u32, write_u8, has</code>
- [L331](../../../engine/hots-replay-core/src/trigger_send.rs#L331) <code>fn Recorder::fac0160(&amp;mut self, site: u32, _event: u64, list: u64)</code> Вызовы и конструкции <code>call, has, write_u64, write_u32</code>
- [L341](../../../engine/hots-replay-core/src/trigger_send.rs#L341) <code>fn Recorder::fa3a860(&amp;mut self, site: u32, _event: u64)</code> Вызовы и конструкции <code>call</code>
- [L344](../../../engine/hots-replay-core/src/trigger_send.rs#L344) <code>fn Recorder::f25f5e0(&amp;mut self, site: u32, _pool: u64, _memory: u64, _bytes: u32)</code> Вызовы и конструкции <code>call</code>
- [L347](../../../engine/hots-replay-core/src/trigger_send.rs#L347) <code>fn Recorder::f280220(&amp;mut self, site: u32, _memory: u64, _value: u32)</code> Вызовы и конструкции <code>call</code>
- [L353](../../../engine/hots-replay-core/src/trigger_send.rs#L353) <code>fn own(run: &amp;Run, range: std::ops::Range&lt;u32&gt;) -&gt; Vec&lt;Call&gt;</code> The calls with their sites in &#96;own&#96;, without the markers. · Вызовы и конструкции <code>own_calls, into_iter, filter</code>
- [L357](../../../engine/hots-replay-core/src/trigger_send.rs#L357) <code>pub fn check_send_text(run: &amp;Run)</code> Вызовы и конструкции <code>call_list, own, send_text, assert_same_calls</code>
- [L368](../../../engine/hots-replay-core/src/trigger_send.rs#L368) <code>pub fn check_send_named(run: &amp;Run)</code> Вызовы и конструкции <code>own_calls, into_iter, filter, chain, call_list, send_named</code>
- [L382](../../../engine/hots-replay-core/src/trigger_send.rs#L382) <code>pub fn check_named_event(run: &amp;Run)</code> Вызовы и конструкции <code>own, named_event, assert_same_calls</code>
- [L388](../../../engine/hots-replay-core/src/trigger_send.rs#L388) <code>pub fn check_dispatch(run: &amp;Run)</code> Вызовы и конструкции <code>own, dispatch, assert_same_calls</code>
- [L395](../../../engine/hots-replay-core/src/trigger_send.rs#L395) <code>fn chain_against_its_call_lists()</code> Вызовы и конструкции <code>var, read_to_string, parse, check</code>

## [engine/hots-replay-core/src/unit_behaviors.rs](../../../engine/hots-replay-core/src/unit_behaviors.rs)

The pass over a unit&#x27;s behaviors in the unit update (Base98785): &#96;0xa5a570(unit)&#96; ([&#96;behaviors_pass&#96;]), called by

Типы и модули <code>BehaviorsHost, tests</code>

- [L11](../../../engine/hots-replay-core/src/unit_behaviors.rs#L11) <code>fn read_u8(&amp;mut self, at: u64) -&gt; u8;</code>
- [L12](../../../engine/hots-replay-core/src/unit_behaviors.rs#L12) <code>fn read_u32(&amp;mut self, at: u64) -&gt; u32;</code>
- [L13](../../../engine/hots-replay-core/src/unit_behaviors.rs#L13) <code>fn read_u64(&amp;mut self, at: u64) -&gt; u64;</code>
- [L14](../../../engine/hots-replay-core/src/unit_behaviors.rs#L14) <code>fn write_u8(&amp;mut self, at: u64, value: u8);</code>
- [L15](../../../engine/hots-replay-core/src/unit_behaviors.rs#L15) <code>fn write_u16(&amp;mut self, at: u64, value: u16);</code>
- [L16](../../../engine/hots-replay-core/src/unit_behaviors.rs#L16) <code>fn write_u64(&amp;mut self, at: u64, value: u64);</code>
- [L18](../../../engine/hots-replay-core/src/unit_behaviors.rs#L18) <code>fn local(&amp;mut self, bytes: u32) -&gt; u64;</code> A local of the engine function (stack memory) of &#96;bytes&#96;: its address.
- [L20](../../../engine/hots-replay-core/src/unit_behaviors.rs#L20) <code>fn fb9c050(&amp;mut self, it: u64);</code> &#96;0xb9c050(&amp;it)&#96;: the first behavior; &#96;0xb9c140(&amp;it)&#96;, &#96;0xb9c0b0(&amp;it)&#96;: the next; &#96;0xb9be90(&amp;it)&#96;.
- [L21](../../../engine/hots-replay-core/src/unit_behaviors.rs#L21) <code>fn fb9c140(&amp;mut self, it: u64);</code>
- [L22](../../../engine/hots-replay-core/src/unit_behaviors.rs#L22) <code>fn fb9c0b0(&amp;mut self, it: u64);</code>
- [L23](../../../engine/hots-replay-core/src/unit_behaviors.rs#L23) <code>fn fb9be90(&amp;mut self, it: u64);</code>
- [L25](../../../engine/hots-replay-core/src/unit_behaviors.rs#L25) <code>fn f980420(&amp;mut self) -&gt; u32;</code> &#96;0x980420()&#96;: the game time.
- [L27](../../../engine/hots-replay-core/src/unit_behaviors.rs#L27) <code>fn fa95f90(&amp;mut self, behavior: u64);</code> &#96;0xa95f90(behavior)&#96;.
- [L29](../../../engine/hots-replay-core/src/unit_behaviors.rs#L29) <code>fn virtual_call(&amp;mut self, object: u64, offset: u32);</code> &#96;[[object] + offset](object)&#96;.
- [L33](../../../engine/hots-replay-core/src/unit_behaviors.rs#L33) <code>fn first_node&lt;H: BehaviorsHost&gt;(h: &amp;mut H, unit: u64) -&gt; u64</code> The list&#x27;s first node: &#96;[[unit + 0x18]] &amp; ~1&#96;, 0 without a list. · Вызовы и конструкции <code>read_u64</code>
- [L41](../../../engine/hots-replay-core/src/unit_behaviors.rs#L41) <code>pub fn behaviors_pass&lt;H: BehaviorsHost&gt;(h: &amp;mut H, unit: u64)</code> &#96;0xa5a570(unit)&#96;: nothing without a list at &#96;+0x18&#96;. Walk 1 (&#96;0xb9c050&#96;, then &#96;0xb9c140&#96; after each): a behavior (&#96;[node + 8 + 8 * index]&#96;) whose &#96;+0x18&#96; is not above &#96;0x980420()&#96; gets its virtual &#96;+0x130&#96;. Walk 2 (&#96;0xb9c0b0&#96; after each): every behavior its virtual &#96;+0x90&#96;; with &#96;+0x78&#96; bit 1 then &#96;0xb9be90(&amp;it)&#96;, &#96;0xa95f90(be · Вызовы и конструкции <code>read_u64, local, write_u64, first_node, write_u8, fb9c050</code>
- [L106](../../../engine/hots-replay-core/src/unit_behaviors.rs#L106) <code>fn Pass::has(&amp;self, site: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L110](../../../engine/hots-replay-core/src/unit_behaviors.rs#L110) <code>fn Pass::step(&amp;mut self, it: u64, more: bool)</code> The iterator&#x27;s node after a step: set while the trace has more behaviors of the walk. · Вызовы и конструкции <code>insert</code>
- [L116](../../../engine/hots-replay-core/src/unit_behaviors.rs#L116) <code>fn Pass::read_u8(&amp;mut self, at: u64) -&gt; u8</code> Вызовы и конструкции <code>unwrap_or</code>
- [L124](../../../engine/hots-replay-core/src/unit_behaviors.rs#L124) <code>fn Pass::read_u32(&amp;mut self, at: u64) -&gt; u32</code> Вызовы и конструкции <code>next_is, unwrap_or</code>
- [L131](../../../engine/hots-replay-core/src/unit_behaviors.rs#L131) <code>fn Pass::read_u64(&amp;mut self, at: u64) -&gt; u64</code> Вызовы и конструкции <code>is_empty, has, contains, unwrap_or</code>
- [L140](../../../engine/hots-replay-core/src/unit_behaviors.rs#L140) <code>fn Pass::write_u8(&amp;mut self, at: u64, value: u8)</code> Вызовы и конструкции <code>insert</code>
- [L143](../../../engine/hots-replay-core/src/unit_behaviors.rs#L143) <code>fn Pass::write_u16(&amp;mut self, at: u64, value: u16)</code> Вызовы и конструкции <code>insert</code>
- [L146](../../../engine/hots-replay-core/src/unit_behaviors.rs#L146) <code>fn Pass::write_u64(&amp;mut self, at: u64, value: u64)</code> Вызовы и конструкции <code>insert</code>
- [L149](../../../engine/hots-replay-core/src/unit_behaviors.rs#L149) <code>fn Pass::local(&amp;mut self, bytes: u32) -&gt; u64</code> Вызовы и конструкции <code>max</code>
- [L153](../../../engine/hots-replay-core/src/unit_behaviors.rs#L153) <code>fn Pass::fb9c050(&amp;mut self, it: u64)</code> Вызовы и конструкции <code>call, next_is, step</code>
- [L158](../../../engine/hots-replay-core/src/unit_behaviors.rs#L158) <code>fn Pass::fb9c140(&amp;mut self, it: u64)</code> Вызовы и конструкции <code>call, next_is, step</code>
- [L163](../../../engine/hots-replay-core/src/unit_behaviors.rs#L163) <code>fn Pass::fb9c0b0(&amp;mut self, it: u64)</code> Вызовы и конструкции <code>call, next_is, step</code>
- [L168](../../../engine/hots-replay-core/src/unit_behaviors.rs#L168) <code>fn Pass::fb9be90(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L171](../../../engine/hots-replay-core/src/unit_behaviors.rs#L171) <code>fn Pass::f980420(&amp;mut self) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L175](../../../engine/hots-replay-core/src/unit_behaviors.rs#L175) <code>fn Pass::fa95f90(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L178](../../../engine/hots-replay-core/src/unit_behaviors.rs#L178) <code>fn Pass::virtual_call(&amp;mut self, _: u64, offset: u32)</code> Вызовы и конструкции <code>virtual_call</code>
- [L183](../../../engine/hots-replay-core/src/unit_behaviors.rs#L183) <code>pub(crate) fn check_behaviors_pass(run: &amp;Run)</code> Вызовы и конструкции <code>behaviors_pass, check</code>
- [L190](../../../engine/hots-replay-core/src/unit_behaviors.rs#L190) <code>fn behavior_passes_in_the_trace_format()</code> Вызовы и конструкции <code>check_behaviors_pass, parse</code>

## [engine/hots-replay-core/src/unit_components.rs](../../../engine/hots-replay-core/src/unit_components.rs)

The unit&#x27;s components step &#96;0x9b6860&#96; (Base98785), called by the unit update ([&#96;crate::unit_update&#96;],

Типы и модули <code>ComponentsHost, tests</code>

- [L19](../../../engine/hots-replay-core/src/unit_components.rs#L19) <code>pub fn active_indices(mask: u64) -&gt; impl Iterator&lt;Item = usize&gt;</code> ! The unit&#x27;s components step &#96;0x9b6860&#96; (Base98785), called by the unit update ([&#96;crate::unit_update&#96;], ! &#96;0x99920f&#96;): the head order&#x27;s ability check &#96;0x9b5370&#96; / &#96;0xb8a5f0&#96;, the step &#96;0x9b5c70&#96; and the tick of every ! active ability: &#96;0xaa6420&#96; walks the 64-bit active mask and calls each ability&#x27;s &#96;vt + 0xb0&#96; (&#96;0xb927f0&#96; attack · Вызовы и конструкции <code>filter</code>
- [L27](../../../engine/hots-replay-core/src/unit_components.rs#L27) <code>fn u8_at(&amp;mut self, unit: Self::Unit, offset: u32) -&gt; u8;</code>
- [L29](../../../engine/hots-replay-core/src/unit_components.rs#L29) <code>fn link_object_u8(&amp;mut self, unit: Self::Unit, link: u32, offset: u32) -&gt; u8;</code> &#96;[([unit + link] &amp; ~0x1f) + offset]&#96; (a byte).
- [L31](../../../engine/hots-replay-core/src/unit_components.rs#L31) <code>fn ability_list_ready(&amp;mut self, unit: Self::Unit) -&gt; bool;</code> &#96;0xaa4d20(unit + 0x140, 1)&#96; != 0.
- [L33](../../../engine/hots-replay-core/src/unit_components.rs#L33) <code>fn state_9961b0(&amp;mut self, unit: Self::Unit) -&gt; u8;</code> &#96;0x9961b0(unit) &amp; 7&#96;.
- [L35](../../../engine/hots-replay-core/src/unit_components.rs#L35) <code>fn order_ability(&amp;mut self, unit: Self::Unit) -&gt; bool;</code> &#96;0x9b5370(unit, head order or 0, 0, 0)&#96;: the ability the head order needs to be checked against (0 = none).
- [L37](../../../engine/hots-replay-core/src/unit_components.rs#L37) <code>fn order_ability_check(&amp;mut self, unit: Self::Unit);</code> &#96;0xb8a5f0(unit, ability)&#96;.
- [L39](../../../engine/hots-replay-core/src/unit_components.rs#L39) <code>fn active_mask(&amp;mut self, unit: Self::Unit) -&gt; u64;</code> The active mask &#96;[([unit + 0x140] &amp; ~3) + 0x58]&#96;.
- [L41](../../../engine/hots-replay-core/src/unit_components.rs#L41) <code>fn ability_tick(&amp;mut self, unit: Self::Unit, index: usize);</code> Ability &#96;index&#96; (&#96;[list + 0x68 + 8 * index]&#96;): its &#96;vt + 0xb0&#96;.
- [L45](../../../engine/hots-replay-core/src/unit_components.rs#L45) <code>fn step_1ce6180(&amp;mut self, unit: Self::Unit) -&gt; bool;</code> 0x9b5c70 &#96;0x1ce6180(unit)&#96; != 0.
- [L48](../../../engine/hots-replay-core/src/unit_components.rs#L48) <code>fn step_count(&amp;mut self, unit: Self::Unit) -&gt; u32;</code> The record of the unit&#x27;s link (&#96;+0x20&#96; with &#96;+0x3a &amp; 4&#96;, else &#96;+0x18&#96;): &#96;[[link] + 0x70][link &amp; 0x1f]&#96;, its &#96;+0x108&#96; (pointer) -&gt; &#96;[p + 0x18]&#96; or, for 0, the default &#96;[0x2f2f7d0]&#96; (u32).
- [L50](../../../engine/hots-replay-core/src/unit_components.rs#L50) <code>fn step_object_flag(&amp;mut self, unit: Self::Unit) -&gt; Option&lt;bool&gt;;</code> &#96;unit + 0x218&#96;: &#96;Some(+0x50 &amp; 1)&#96; of the object, &#96;None&#96; for 0.
- [L52](../../../engine/hots-replay-core/src/unit_components.rs#L52) <code>fn step_body(&amp;mut self, unit: Self::Unit);</code> The rest of &#96;0x9b5c70&#96; from &#96;0x9b5d11&#96; (not ported: not run in the traced window).
- [L56](../../../engine/hots-replay-core/src/unit_components.rs#L56) <code>pub fn step_9b5c70&lt;H: ComponentsHost&gt;(host: &amp;mut H, u: H::Unit)</code> &#96;0x9b5c70&#96; up to its first exits. · Вызовы и конструкции <code>step_1ce6180, step_count, step_object_flag, step_body</code>
- [L70](../../../engine/hots-replay-core/src/unit_components.rs#L70) <code>pub fn components_step&lt;H: ComponentsHost&gt;(host: &amp;mut H, u: H::Unit)</code> The whole components step &#96;0x9b6860&#96;. · Вызовы и конструкции <code>u8_at, ability_list_ready, link_object_u8, state_9961b0, order_ability, order_ability_check</code>
- [L105](../../../engine/hots-replay-core/src/unit_components.rs#L105) <code>fn mask_walk_like_0xaa6420()</code> Вызовы и конструкции <code>active_indices, count</code>
- [L119](../../../engine/hots-replay-core/src/unit_components.rs#L119) <code>fn Recorder::has(&amp;self, site: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L126](../../../engine/hots-replay-core/src/unit_components.rs#L126) <code>fn Recorder::u8_at(&amp;mut self, _: (), o: u32) -&gt; u8</code> Вызовы и конструкции <code>has, is_empty</code>
- [L135](../../../engine/hots-replay-core/src/unit_components.rs#L135) <code>fn Recorder::link_object_u8(&amp;mut self, _: (), _: u32, _: u32) -&gt; u8</code> Вызовы и конструкции <code>has</code>
- [L139](../../../engine/hots-replay-core/src/unit_components.rs#L139) <code>fn Recorder::ability_list_ready(&amp;mut self, _: ()) -&gt; bool</code> Вызовы и конструкции <code>has</code>
- [L143](../../../engine/hots-replay-core/src/unit_components.rs#L143) <code>fn Recorder::state_9961b0(&amp;mut self, _: ()) -&gt; u8</code>
- [L146](../../../engine/hots-replay-core/src/unit_components.rs#L146) <code>fn Recorder::order_ability(&amp;mut self, _: ()) -&gt; bool</code> Вызовы и конструкции <code>has</code>
- [L150](../../../engine/hots-replay-core/src/unit_components.rs#L150) <code>fn Recorder::order_ability_check(&amp;mut self, _: ())</code>
- [L153](../../../engine/hots-replay-core/src/unit_components.rs#L153) <code>fn Recorder::active_mask(&amp;mut self, _: ()) -&gt; u64</code>
- [L157](../../../engine/hots-replay-core/src/unit_components.rs#L157) <code>fn Recorder::ability_tick(&amp;mut self, _: (), i: usize)</code>
- [L160](../../../engine/hots-replay-core/src/unit_components.rs#L160) <code>fn Recorder::step_1ce6180(&amp;mut self, _: ()) -&gt; bool</code>
- [L165](../../../engine/hots-replay-core/src/unit_components.rs#L165) <code>fn Recorder::step_count(&amp;mut self, _: ()) -&gt; u32</code>
- [L168](../../../engine/hots-replay-core/src/unit_components.rs#L168) <code>fn Recorder::step_object_flag(&amp;mut self, _: ()) -&gt; Option&lt;bool&gt;</code>
- [L171](../../../engine/hots-replay-core/src/unit_components.rs#L171) <code>fn Recorder::step_body(&amp;mut self, _: ())</code>
- [L176](../../../engine/hots-replay-core/src/unit_components.rs#L176) <code>fn own(run: &amp;Run, range: std::ops::Range&lt;u32&gt;) -&gt; Vec&lt;Call&gt;</code> Вызовы и конструкции <code>own_calls, into_iter, filter</code>
- [L183](../../../engine/hots-replay-core/src/unit_components.rs#L183) <code>pub(crate) fn check_step(run: &amp;Run, ticks: &amp;[u32])</code> One traced components step replayed with the calls of its &#96;0x9b5c70&#96; and &#96;0xaa6420&#96; (the fixtures of those give them; here the step&#x27;s own list holds &#96;0x9b690c:9b5c70&#96; / &#96;0x9b6949:aa6420&#96; and the recorder expands them from &#96;ticks&#96; - the targets &#96;0xaa6420&#96; called, from its own fixture line of the same order). · Вызовы и конструкции <code>own, extend, to_vec, components_step, assert_same_calls</code>
- [L200](../../../engine/hots-replay-core/src/unit_components.rs#L200) <code>pub(crate) fn check_all(steps: &amp;[Run], inner: &amp;[Run], walks: &amp;[Run]) -&gt; Vec&lt;String&gt;</code> Every traced step of &#96;0x9b6860&#96; (&#96;steps&#96;) with the lists of its &#96;0x9b5c70&#96; (&#96;inner&#96;) and &#96;0xaa6420&#96; (&#96;walks&#96;) matched in order (each step makes one &#96;0x9b5c70&#96; and at most one &#96;0xaa6420&#96;). · Вызовы и конструкции <code>zip, any, next, expect, call_list, catch_unwind</code>
- [L224](../../../engine/hots-replay-core/src/unit_components.rs#L224) <code>fn steps_in_the_trace_format()</code> Вызовы и конструкции <code>parse, repeat, as_str, check_all, is_empty</code>

## [engine/hots-replay-core/src/unit_create.rs](../../../engine/hots-replay-core/src/unit_create.rs)

Units made and missiles launched (Base98785):

Типы и модули <code>LaunchHost, tests</code>

- [L39](../../../engine/hots-replay-core/src/unit_create.rs#L39) <code>fn read_u8(&amp;mut self, at: u64) -&gt; u8;</code>
- [L40](../../../engine/hots-replay-core/src/unit_create.rs#L40) <code>fn read_u16(&amp;mut self, at: u64) -&gt; u16;</code>
- [L41](../../../engine/hots-replay-core/src/unit_create.rs#L41) <code>fn read_u32(&amp;mut self, at: u64) -&gt; u32;</code>
- [L42](../../../engine/hots-replay-core/src/unit_create.rs#L42) <code>fn read_u64(&amp;mut self, at: u64) -&gt; u64;</code>
- [L43](../../../engine/hots-replay-core/src/unit_create.rs#L43) <code>fn write_u8(&amp;mut self, at: u64, value: u8);</code>
- [L44](../../../engine/hots-replay-core/src/unit_create.rs#L44) <code>fn write_u16(&amp;mut self, at: u64, value: u16);</code>
- [L45](../../../engine/hots-replay-core/src/unit_create.rs#L45) <code>fn write_u32(&amp;mut self, at: u64, value: u32);</code>
- [L46](../../../engine/hots-replay-core/src/unit_create.rs#L46) <code>fn write_u64(&amp;mut self, at: u64, value: u64);</code>
- [L48](../../../engine/hots-replay-core/src/unit_create.rs#L48) <code>fn global(&amp;mut self, rva: u32) -&gt; u64;</code> The address of the image&#x27;s global at &#96;rva&#96;.
- [L50](../../../engine/hots-replay-core/src/unit_create.rs#L50) <code>fn local(&amp;mut self, bytes: u32) -&gt; u64;</code> A local of the engine function (stack memory) of &#96;bytes&#96;: its address.
- [L52](../../../engine/hots-replay-core/src/unit_create.rs#L52) <code>fn record(&amp;mut self, effect: u64) -&gt; u64;</code> The effect&#x27;s record: &#96;[object + 0x70][effect &amp; 0x1f]&#96; (object = &#96;effect &amp; ~0x1f&#96;).
- [L54](../../../engine/hots-replay-core/src/unit_create.rs#L54) <code>fn release(&amp;mut self, handle: u64);</code> A handle released: below &#96;0x20&#96; none; else &#96;lock add [(h &amp; ~0x1f) + 0x78], -0x100&#96;, &#96;0x16046d0&#96; at 0.
- [L57](../../../engine/hots-replay-core/src/unit_create.rs#L57) <code>fn warning(&amp;mut self, text: (u32, u32));</code> The debug warning of a text (&#96;0x280b70&#96;, &#96;0x2f7bf0(.., 0x3a74d30, 3, 0x2f36778, ..)&#96;, &#96;0x2f8330&#96;, &#96;0x2819e0&#96;, &#96;0x2f7fe0&#96;, &#96;0x2f7c20&#96;, &#96;0x280220&#96;): a log only.
- [L61](../../../engine/hots-replay-core/src/unit_create.rs#L61) <code>fn b504f0(&amp;mut self, ctx: u64, at: u64) -&gt; u64;</code> 0xc4c400 &#96;0xb504f0(&amp;scope, ctx, at, &amp;{0x263ff08, 0})&#96;: a scope, ended by [&#96;Self::end_scope&#96;] (&#96;0xb4fbe0&#96;).
- [L62](../../../engine/hots-replay-core/src/unit_create.rs#L62) <code>fn end_scope(&amp;mut self, scope: u64);</code>
- [L64](../../../engine/hots-replay-core/src/unit_create.rs#L64) <code>fn a1f4d0(&amp;mut self, ctx: u64, at: u64) -&gt; u64;</code> &#96;0xa1f4d0(&amp;out, ctx, at)&#96;: the address of &#96;out&#96; (its handle at &#96;+8&#96;).
- [L66](../../../engine/hots-replay-core/src/unit_create.rs#L66) <code>fn a224e0(&amp;mut self, ctx: u64, key: u64, at: u64);</code> &#96;0xa224e0(ctx &amp; ~1, key, at)&#96; (&#96;key&#96; the address of an image global).
- [L68](../../../engine/hots-replay-core/src/unit_create.rs#L68) <code>fn f63f2d0(&amp;mut self, target: u64) -&gt; u64;</code> &#96;0x63f2d0(&amp;target)&#96;: its unit (0 = none).
- [L70](../../../engine/hots-replay-core/src/unit_create.rs#L70) <code>fn c44b70(&amp;mut self, ctx: u64, at: u64) -&gt; u64;</code> &#96;0xc44b70(ctx &amp; ~1, at)&#96;: the unit of a target field (0 = none).
- [L72](../../../engine/hots-replay-core/src/unit_create.rs#L72) <code>fn a0fcf0(&amp;mut self, at: u64, unit: u64, ctx: u64);</code> &#96;0xa0fcf0(at, unit, &amp;ctx)&#96;.
- [L74](../../../engine/hots-replay-core/src/unit_create.rs#L74) <code>fn b2f0c0(&amp;mut self, unit: u64, effect: u64, ctx: u64);</code> &#96;0xb2f0c0(unit, &amp;effect, &amp;ctx)&#96;.
- [L76](../../../engine/hots-replay-core/src/unit_create.rs#L76) <code>fn f63d5c0(&amp;mut self, at: u64) -&gt; u8;</code> &#96;0x63d5c0(at)&#96;.
- [L78](../../../engine/hots-replay-core/src/unit_create.rs#L78) <code>fn a27800(&amp;mut self, unit: u64, flag: u8) -&gt; bool;</code> &#96;0xa27800(unit, 0, flag, 0)&#96;.
- [L80](../../../engine/hots-replay-core/src/unit_create.rs#L80) <code>fn f63cfa0(&amp;mut self, at: u64, slot: u64) -&gt; u64;</code> &#96;0x63cfa0(at, &amp;slot)&#96;: a value (&#96;slot&#96; gets an object released by its virtual &#96;+0x18&#96;).
- [L82](../../../engine/hots-replay-core/src/unit_create.rs#L82) <code>fn f1b7a780(&amp;mut self, message: u64, value: u64, ctx: u64) -&gt; u64;</code> &#96;0x1b7a780(&amp;message, value, &amp;ctx)&#96;: the message&#x27;s address.
- [L84](../../../engine/hots-replay-core/src/unit_create.rs#L84) <code>fn f1aba6d0(&amp;mut self, actor: u64, message: u64);</code> &#96;0x1aba6d0(actor, &amp;message)&#96;.
- [L86](../../../engine/hots-replay-core/src/unit_create.rs#L86) <code>fn f9b2ea0(&amp;mut self, at: u64);</code> &#96;0x9b2ea0(&amp;context)&#96;: a context released.
- [L88](../../../engine/hots-replay-core/src/unit_create.rs#L88) <code>fn f1b7b740(&amp;mut self, message: u64);</code> &#96;0x1b7b740(&amp;message)&#96;.
- [L90](../../../engine/hots-replay-core/src/unit_create.rs#L90) <code>fn virtual_call(&amp;mut self, object: u64, offset: u32) -&gt; u64;</code> The virtual function at &#96;offset&#96; of an object&#x27;s vtable, &#96;(object)&#96;.
- [L92](../../../engine/hots-replay-core/src/unit_create.rs#L92) <code>fn c1eca0(&amp;mut self, ctx: u64, unit: u64);</code> &#96;0xc1eca0(&amp;ctx, unit)&#96;.
- [L94](../../../engine/hots-replay-core/src/unit_create.rs#L94) <code>fn f9b2e40(&amp;mut self, at: u64, flag: u8);</code> &#96;0x9b2e40(&amp;context, flag)&#96;: a context made in place.
- [L96](../../../engine/hots-replay-core/src/unit_create.rs#L96) <code>fn a1e490(&amp;mut self, ctx: u64, at: u64) -&gt; u8;</code> &#96;0xa1e490(ctx &amp; ~1, at)&#96;: a byte (the level).
- [L98](../../../engine/hots-replay-core/src/unit_create.rs#L98) <code>fn f201a3e0(&amp;mut self, handle: u64, link: u64, level: u64);</code> &#96;0x201a3e0(&amp;handle, link, &amp;level, 0)&#96;: the catalog handle of a link.
- [L100](../../../engine/hots-replay-core/src/unit_create.rs#L100) <code>fn f201a3a0(&amp;mut self, handle: u64, out: u64) -&gt; u64;</code> &#96;0x201a3a0(&amp;handle, &amp;out)&#96;: an address.
- [L102](../../../engine/hots-replay-core/src/unit_create.rs#L102) <code>fn launch_kind(&amp;mut self, function: u32, out: u64, at: u64);</code> One of [&#96;LAUNCH_KIND&#96;] &#96;(&amp;out, at)&#96;.
- [L104](../../../engine/hots-replay-core/src/unit_create.rs#L104) <code>fn a20a50(&amp;mut self, ctx: u64, out: u64, at: u64) -&gt; u64;</code> &#96;0xa20a50(ctx &amp; ~1, &amp;out, at)&#96;: an address (the point, &#96;x&#96;, &#96;y&#96;: i32).
- [L106](../../../engine/hots-replay-core/src/unit_create.rs#L106) <code>fn f30d620(&amp;mut self, dx: i32, dy: i32) -&gt; u32;</code> &#96;0x30d620(dx, dy)&#96;: the facing of a direction.
- [L108](../../../engine/hots-replay-core/src/unit_create.rs#L108) <code>fn f9b3010(&amp;mut self, at: u64, ctx: u64);</code> &#96;0x9b3010(&amp;context, &amp;ctx)&#96;: a context copied.
- [L110](../../../engine/hots-replay-core/src/unit_create.rs#L110) <code>fn unit_new(&amp;mut self, spec: u64) -&gt; u64 where Self: Sized,</code> &#96;0x996c50(&amp;spec)&#96;: the unit made (0 = none), [&#96;unit_new&#96;]. · Вызовы и конструкции <code>unit_new</code>
- [L117](../../../engine/hots-replay-core/src/unit_create.rs#L117) <code>fn b7e790(&amp;mut self, unit: u64, ctx: u64, out: u64);</code> &#96;0xb7e790(unit, &amp;ctx, &amp;out)&#96;: the missile started.
- [L121](../../../engine/hots-replay-core/src/unit_create.rs#L121) <code>fn f99fd40(&amp;mut self, handle: u64) -&gt; u64;</code> 0x996c50 &#96;0x99fd40(&amp;handle)&#96;: the unit type (0 = none).
- [L123](../../../engine/hots-replay-core/src/unit_create.rs#L123) <code>fn b13450(&amp;mut self) -&gt; u32;</code> &#96;0xb13450()&#96;, &#96;0xa963c0()&#96;: the room left for abilities, behaviors.
- [L124](../../../engine/hots-replay-core/src/unit_create.rs#L124) <code>fn a963c0(&amp;mut self) -&gt; u32;</code>
- [L126](../../../engine/hots-replay-core/src/unit_create.rs#L126) <code>fn f9909b0(&amp;mut self, pool: u64, n: u32) -&gt; u64;</code> &#96;0x9909b0(pool, n)&#96;: a unit of the pool (0 = none).
- [L128](../../../engine/hots-replay-core/src/unit_create.rs#L128) <code>fn f9badb0(&amp;mut self, unit: u64, spec: u64) where Self: Sized,</code> &#96;0x9badb0(unit, &amp;spec)&#96;: the unit&#x27;s init, [&#96;unit_init&#96;]. · Вызовы и конструкции <code>unit_init</code>
- [L137](../../../engine/hots-replay-core/src/unit_create.rs#L137) <code>fn f679f10(&amp;mut self, name: u64, n: u32, text: u64);</code> 0x9badb0 &#96;0x679f10(&amp;record, 0x53, &amp;text)&#96;.
- [L139](../../../engine/hots-replay-core/src/unit_create.rs#L139) <code>fn f989880(&amp;mut self) -&gt; u32;</code> &#96;0x989880()&#96;, &#96;0x978080()&#96;, &#96;0x97ab00()&#96;: the unit&#x27;s &#96;+0x94&#96;, &#96;+0x98&#96;, &#96;+0x9c&#96;.
- [L140](../../../engine/hots-replay-core/src/unit_create.rs#L140) <code>fn f978080(&amp;mut self) -&gt; u32;</code>
- [L141](../../../engine/hots-replay-core/src/unit_create.rs#L141) <code>fn f97ab00(&amp;mut self) -&gt; u32;</code>
- [L143](../../../engine/hots-replay-core/src/unit_create.rs#L143) <code>fn f6fe8a0(&amp;mut self, dst: u64, src: u64);</code> &#96;0x6fe8a0(&amp;dst, &amp;src)&#96;: a catalog handle copied.
- [L145](../../../engine/hots-replay-core/src/unit_create.rs#L145) <code>fn faabf10(&amp;mut self, unit: u64, i: u32);</code> &#96;0xaabf10(unit, i)&#96;.
- [L147](../../../engine/hots-replay-core/src/unit_create.rs#L147) <code>fn f9b8050(&amp;mut self, slot: u64, at: u64);</code> &#96;0x9b8050(slot, at)&#96;.
- [L149](../../../engine/hots-replay-core/src/unit_create.rs#L149) <code>fn f99c120(&amp;mut self, unit: u64, handle: u64);</code> &#96;0x99c120(unit, &amp;handle)&#96;.
- [L151](../../../engine/hots-replay-core/src/unit_create.rs#L151) <code>fn f9b8030(&amp;mut self, unit: u64, i: u32);</code> &#96;0x9b8030(unit, i)&#96;.
- [L153](../../../engine/hots-replay-core/src/unit_create.rs#L153) <code>fn f99c5e0(&amp;mut self, unit: u64, flag: u8);</code> &#96;0x99c5e0(unit, flag)&#96;.
- [L155](../../../engine/hots-replay-core/src/unit_create.rs#L155) <code>fn fae4930(&amp;mut self) -&gt; u64;</code> &#96;0xae4930()&#96;, &#96;0xae81d0(object, n, &amp;id)&#96;.
- [L156](../../../engine/hots-replay-core/src/unit_create.rs#L156) <code>fn fae81d0(&amp;mut self, object: u64, n: u32, id: u64);</code>
- [L158](../../../engine/hots-replay-core/src/unit_create.rs#L158) <code>fn f99e170(&amp;mut self, unit: u64, value: u32);</code> &#96;0x99e170(unit, 0)&#96;.
- [L159](../../../engine/hots-replay-core/src/unit_create.rs#L159) <code>fn fb7deb0(&amp;mut self, unit: u64);</code>
- [L160](../../../engine/hots-replay-core/src/unit_create.rs#L160) <code>fn fb898f0(&amp;mut self, unit: u64);</code>
- [L161](../../../engine/hots-replay-core/src/unit_create.rs#L161) <code>fn f99c960(&amp;mut self, unit: u64);</code>
- [L162](../../../engine/hots-replay-core/src/unit_create.rs#L162) <code>fn f99c9a0(&amp;mut self, unit: u64);</code>
- [L164](../../../engine/hots-replay-core/src/unit_create.rs#L164) <code>fn f1f1d4e0(&amp;mut self, out: u64, min: i32, max: i32, stream: u64) -&gt; u64;</code> &#96;0x1f1d4e0(&amp;out, min, max, stream)&#96; (&#96;RandomFixed&#96;): the address of &#96;out&#96;.
- [L166](../../../engine/hots-replay-core/src/unit_create.rs#L166) <code>fn f997f00(&amp;mut self, unit: u64, facing: u32, value: u32);</code> &#96;0x997f00(unit, facing, 0)&#96;.
- [L168](../../../engine/hots-replay-core/src/unit_create.rs#L168) <code>fn f9984d0(&amp;mut self, unit: u64, spec: u64);</code> &#96;0x9984d0(unit, &amp;spec)&#96;.
- [L170](../../../engine/hots-replay-core/src/unit_create.rs#L170) <code>fn f1a282e0(&amp;mut self, dst: u64, src: u64, n: u32);</code> &#96;0x1a282e0(dst, src, n)&#96;.
- [L172](../../../engine/hots-replay-core/src/unit_create.rs#L172) <code>fn f9b3d10(&amp;mut self, unit: u64, ctx: u64) where Self: Sized,</code> &#96;0x9b3d10(unit, &amp;spec.ctx)&#96;, [&#96;unit_actor&#96;]. · Вызовы и конструкции <code>unit_actor</code>
- [L179](../../../engine/hots-replay-core/src/unit_create.rs#L179) <code>fn f1ab87e0(&amp;mut self, actor: u64, value: u8);</code> &#96;0x1ab87e0(actor, 1)&#96;.
- [L181](../../../engine/hots-replay-core/src/unit_create.rs#L181) <code>fn f1b7a800(&amp;mut self, message: u64, slot: u64, key: u64);</code> &#96;0x1b7a800(&amp;message, &amp;slot, key)&#96;, &#96;0x1b7a930(&amp;message, &amp;slot, key)&#96;.
- [L182](../../../engine/hots-replay-core/src/unit_create.rs#L182) <code>fn f1b7a930(&amp;mut self, message: u64, slot: u64, key: u64);</code>
- [L186](../../../engine/hots-replay-core/src/unit_create.rs#L186) <code>fn f9b4280(&amp;mut self, unit: u64, message: u64, bit8: u8, ctx: u64, at: u64, b30: u8, bit0: u8, bit10: u8, n: u32);</code> &#96;0x9b4280(unit, &amp;message, flags bit 8, &amp;spec.ctx, &amp;spec + 0x24, spec byte +0x30, flags bit 0, flags bit 10, spec +0x1c)&#96;.
- [L188](../../../engine/hots-replay-core/src/unit_create.rs#L188) <code>fn f9b4470(&amp;mut self, unit: u64) -&gt; u64;</code> &#96;0x9b4470(unit)&#96; (0 = none), &#96;0x1b1a610(object, 0)&#96;.
- [L189](../../../engine/hots-replay-core/src/unit_create.rs#L189) <code>fn f1b1a610(&amp;mut self, object: u64, value: u32);</code>
- [L191](../../../engine/hots-replay-core/src/unit_create.rs#L191) <code>fn f9ba850(&amp;mut self, unit: u64, flags: u64);</code> &#96;0x9ba850(unit, &amp;spec.flags)&#96;.
- [L192](../../../engine/hots-replay-core/src/unit_create.rs#L192) <code>fn f133f530(&amp;mut self, unit: u64);</code>
- [L193](../../../engine/hots-replay-core/src/unit_create.rs#L193) <code>fn fa16a40(&amp;mut self, unit: u64);</code>
- [L194](../../../engine/hots-replay-core/src/unit_create.rs#L194) <code>fn f133ed50(&amp;mut self, unit: u64);</code>
- [L195](../../../engine/hots-replay-core/src/unit_create.rs#L195) <code>fn f96fba0(&amp;mut self, unit: u64);</code>
- [L196](../../../engine/hots-replay-core/src/unit_create.rs#L196) <code>fn f99aac0(&amp;mut self, unit: u64);</code>
- [L198](../../../engine/hots-replay-core/src/unit_create.rs#L198) <code>fn fb761b0(&amp;mut self, at: u64, unit: u64);</code> &#96;0xb761b0(unit + 0x208, unit)&#96;, &#96;0xb76650(unit + 0x208, unit, &amp;handle, &amp;type)&#96;.
- [L199](../../../engine/hots-replay-core/src/unit_create.rs#L199) <code>fn fb76650(&amp;mut self, at: u64, unit: u64, handle: u64, type_at: u64);</code>
- [L201](../../../engine/hots-replay-core/src/unit_create.rs#L201) <code>fn faa4ea0(&amp;mut self, at: u64, unit_type: u64, unit: u64);</code> &#96;0xaa4ea0(unit + 0x140, type, unit)&#96;, &#96;0xaa4cb0(unit + 0x140, type + 0x178)&#96;.
- [L202](../../../engine/hots-replay-core/src/unit_create.rs#L202) <code>fn faa4cb0(&amp;mut self, at: u64, from: u64);</code>
- [L204](../../../engine/hots-replay-core/src/unit_create.rs#L204) <code>fn fa40340(&amp;mut self, unit: u64, handle: u64, type_at: u64);</code> &#96;0xa40340(unit, &amp;handle, &amp;type)&#96;.
- [L205](../../../engine/hots-replay-core/src/unit_create.rs#L205) <code>fn f9b6a60(&amp;mut self, unit: u64);</code>
- [L207](../../../engine/hots-replay-core/src/unit_create.rs#L207) <code>fn fbe0720(&amp;mut self, unit: u64, turn: i32);</code> &#96;0xbe0720(unit, turn)&#96;.
- [L208](../../../engine/hots-replay-core/src/unit_create.rs#L208) <code>fn f1abd490(&amp;mut self, actor: u64);</code>
- [L210](../../../engine/hots-replay-core/src/unit_create.rs#L210) <code>fn f1b7b370(&amp;mut self, message: u64, slot: u64, value: u8) -&gt; u64;</code> &#96;0x1b7b370(&amp;message, &amp;slot, 1)&#96;: the message&#x27;s address; &#96;0x9b44b0(unit, message)&#96;.
- [L211](../../../engine/hots-replay-core/src/unit_create.rs#L211) <code>fn f9b44b0(&amp;mut self, unit: u64, message: u64);</code>
- [L213](../../../engine/hots-replay-core/src/unit_create.rs#L213) <code>fn f9a8fa0(&amp;mut self, unit: u64);</code> &#96;0x9a8fa0(unit)&#96;: the unit put in the grid ([&#96;crate::unit_grid&#96;]).
- [L214](../../../engine/hots-replay-core/src/unit_create.rs#L214) <code>fn f99ebb0(&amp;mut self, unit: u64, value: u32);</code>
- [L215](../../../engine/hots-replay-core/src/unit_create.rs#L215) <code>fn f1cf3990(&amp;mut self, unit: u64);</code>
- [L217](../../../engine/hots-replay-core/src/unit_create.rs#L217) <code>fn fadd2b0(&amp;mut self, at: u64, id: u64, at40: u64, at48: u64);</code> &#96;0xadd2b0(&amp;spec + 0x50, &amp;id, &amp;spec + 0x40, &amp;spec + 0x48)&#96;.
- [L219](../../../engine/hots-replay-core/src/unit_create.rs#L219) <code>fn fa18470(&amp;mut self, value: u32, player: u8, id: u64);</code> &#96;0xa18470(1, unit byte +0x5e, &amp;id)&#96;.
- [L221](../../../engine/hots-replay-core/src/unit_create.rs#L221) <code>fn f9d4d50(&amp;mut self, player: u8, value: u32) -&gt; u64;</code> &#96;0x9d4d50(unit byte +0x44, 0)&#96;, &#96;0x9db5f0(object, &amp;id)&#96;.
- [L222](../../../engine/hots-replay-core/src/unit_create.rs#L222) <code>fn f9db5f0(&amp;mut self, object: u64, id: u64);</code>
- [L224](../../../engine/hots-replay-core/src/unit_create.rs#L224) <code>fn f1cfff00(&amp;mut self, text: u64, a: u32, b: u32, c: u32);</code> &#96;0x1cfff00(text, 0x2d, 0x2d, 0x29)&#96;.
- [L226](../../../engine/hots-replay-core/src/unit_create.rs#L226) <code>fn f137f780(&amp;mut self) -&gt; u64;</code> &#96;0x137f780()&#96;, &#96;0x1cf0320(object, value, &amp;id, 4)&#96;.
- [L227](../../../engine/hots-replay-core/src/unit_create.rs#L227) <code>fn f1cf0320(&amp;mut self, object: u64, value: u64, id: u64, n: u32);</code>
- [L229](../../../engine/hots-replay-core/src/unit_create.rs#L229) <code>fn f992980(&amp;mut self, unit: u64, i: u32);</code> &#96;0x992980(unit, i)&#96;.
- [L233](../../../engine/hots-replay-core/src/unit_create.rs#L233) <code>fn f1ab6c10(&amp;mut self) -&gt; u64;</code> 0x9b3d10 &#96;0x1ab6c10()&#96;: the actor.
- [L236](../../../engine/hots-replay-core/src/unit_create.rs#L236) <code>fn model_warning(&amp;mut self, unit: u64);</code> The warning of a model unit without a context (&#96;0x9b3d8c&#96;..&#96;0x9b3fce&#96;: &#96;0x280b70&#96;, &#96;0x2f7bf0&#96;, &#96;0x2f8330&#96;, &#96;0x1c2ecf0&#96;, &#96;0x9b3c90&#96;, &#96;0x634460&#96;, &#96;0x1c2e970&#96;, ...): a log only.
- [L238](../../../engine/hots-replay-core/src/unit_create.rs#L238) <code>fn f63ef50(&amp;mut self, at: u64, unit: u64);</code> &#96;0x63ef50(at, unit)&#96;, &#96;0x63f170(at)&#96;.
- [L239](../../../engine/hots-replay-core/src/unit_create.rs#L239) <code>fn f63f170(&amp;mut self, at: u64);</code>
- [L242](../../../engine/hots-replay-core/src/unit_create.rs#L242) <code>fn b61e60(&amp;mut self, n: u32) -&gt; u64;</code> &#96;0xb61e60(n)&#96;: the engine&#x27;s random stream &#96;n&#96;; &#96;0x1f1cf40(stream)&#96;: its next value ([&#96;crate::random::EngineRandom::next&#96;]).
- [L243](../../../engine/hots-replay-core/src/unit_create.rs#L243) <code>fn f1f1cf40(&amp;mut self, stream: u64) -&gt; u32;</code>
- [L245](../../../engine/hots-replay-core/src/unit_create.rs#L245) <code>fn f1abe7d0(&amp;mut self, actor: u64, seed: u32);</code> &#96;0x1abe7d0(actor, seed)&#96;, &#96;0x1abe8d0(actor, seed)&#96;.
- [L246](../../../engine/hots-replay-core/src/unit_create.rs#L246) <code>fn f1abe8d0(&amp;mut self, actor: u64, seed: u32);</code>
- [L250](../../../engine/hots-replay-core/src/unit_create.rs#L250) <code>fn actor_transform(&amp;mut self, unit: u64);</code> The actor&#x27;s transform (&#96;0x9b4033&#96;..&#96;0x9b41e5&#96;, not ported; display side): &#96;0x991190(unit, &amp;t)&#96; with &#96;t&#96; &#96;{0, 0, 0, 0x1000}&#96;, the guard of &#96;[0x3008804]&#96;, float math on &#96;t&#96; (&#96;[0x264262c]&#96;, &#96;[0x263ffc8]&#96;, &#96;[0x2649f94]&#96;), &#96;0x1a282e0(&amp;q, &amp;hash, 0xc)&#96;, &#96;0x1abe6d0(actor, &amp;q, 1)&#96;.
- [L252](../../../engine/hots-replay-core/src/unit_create.rs#L252) <code>fn f6344a0(&amp;mut self, slot: u64, value: u64);</code> &#96;0x6344a0(&amp;slot, value)&#96;.
- [L254](../../../engine/hots-replay-core/src/unit_create.rs#L254) <code>fn f1b7a9c0(&amp;mut self, message: u64, slot: u64) -&gt; u64;</code> &#96;0x1b7a9c0(&amp;message, &amp;slot)&#96;: the message&#x27;s address.
- [L265](../../../engine/hots-replay-core/src/unit_create.rs#L265) <code>pub fn missile_launch&lt;H: LaunchHost&gt;(h: &amp;mut H, ctx: u64, effect: u64, out: Option&lt;u64&gt;)</code> &#96;0xc4c400(&amp;ctx, &amp;effect, &amp;out)&#96;, the missile of &#96;CEffectLaunchMissile&#96; (&#96;0xc4b620&#96;), in the scopes of the record&#x27;s &#96;+0x10&#96; (launch) and &#96;+0x78&#96; (impact): the launch unit (&#96;0xc44b70&#96; on &#96;+0x10&#96;) gets &#96;0xa0fcf0&#96;, the impact unit (on &#96;+0x78&#96;) &#96;0xb2f0c0&#96;; unless the owner&#x27;s target unit (its &#96;+0x2a8&#96; bit 6, &#96;0x63f2d0&#96; on &#96;+0x288&#96;) · Вызовы и конструкции <code>record, b504f0, a1f4d0, read_u64, release, into_iter</code>
- [L404](../../../engine/hots-replay-core/src/unit_create.rs#L404) <code>pub fn unit_new&lt;H: LaunchHost&gt;(h: &amp;mut H, spec: u64) -&gt; u64</code> &#96;0x996c50(&amp;spec)&#96;: the unit type (&#96;0x99fd40&#96; on the spec&#x27;s &#96;+0x10&#96;); the unit is made from [&#96;UNIT_POOL&#96;] and initialised (&#96;0x9badb0&#96;) unless the type&#x27;s abilities (&#96;+0x40&#96;, a byte) are more than &#96;0xb13450()&#96;, its behaviors (&#96;+0x380&#96;) more than &#96;0xa963c0()&#96;, or the pool is out (each a debug warning, no unit). · Вызовы и конструкции <code>f99fd40, b13450, read_u8, warning, read_u64, read_u32</code>
- [L435](../../../engine/hots-replay-core/src/unit_create.rs#L435) <code>pub fn unit_actor&lt;H: LaunchHost&gt;(h: &amp;mut H, unit: u64, ctx: u64)</code> &#96;0x9b3d10(unit, &amp;spec.ctx)&#96;: the unit&#x27;s actor (&#96;0x1ab6c10&#96;, kept at &#96;+0x210&#96;); a model unit (its type&#x27;s - the handle at &#96;+0x20&#96; with &#96;+0x3a&#96; bit 2, else &#96;+0x18&#96; - &#96;+0xde&#96; bit 3) is put in the spec context&#x27;s list (&#96;+0x120&#96;, &#96;0x63ef50&#96;, &#96;0x63f170&#96;, the word &#96;+0x140&#96; bits 1, 0 cleared) or warned about without a context. The actor · Вызовы и конструкции <code>f1ab6c10, write_u64, read_u8, read_u64, model_warning, f63ef50</code>
- [L478](../../../engine/hots-replay-core/src/unit_create.rs#L478) <code>fn side&lt;H: LaunchHost&gt;(h: &amp;mut H, unit: u64, at: u64, bit: u8) -&gt; u64</code> The &#96;+0x20&#96; handle of a unit when its byte at &#96;at&#96; has &#96;bit&#96;, else the &#96;+0x18&#96; one: the offset. · Вызовы и конструкции <code>read_u8</code>
- [L483](../../../engine/hots-replay-core/src/unit_create.rs#L483) <code>fn catalog_record&lt;H: LaunchHost&gt;(h: &amp;mut H, handle: u64) -&gt; u64</code> The catalog record of a handle: &#96;[(handle &amp; ~0x1f) + 0x70][handle &amp; 0x1f]&#96;. · Вызовы и конструкции <code>read_u64</code>
- [L489](../../../engine/hots-replay-core/src/unit_create.rs#L489) <code>fn text_of&lt;H: LaunchHost&gt;(h: &amp;mut H, text: u64) -&gt; u64</code> A text record &#96;{len &lt;&lt; 2, flags, inline or pointer}&#96;: its characters (&#96;+8&#96;, or the pointer there with flag bit 1). · Вызовы и конструкции <code>read_u32, read_u64</code>
- [L496](../../../engine/hots-replay-core/src/unit_create.rs#L496) <code>pub fn point_hash&lt;H: LaunchHost&gt;(h: &amp;mut H, x: u32, y: u32) -&gt; (u32, u32)</code> The hash of a point &#96;(x, y)&#96; (&#96;0x9bb476&#96;..&#96;0x9bb4e6&#96;) through [&#96;POINT_HASH_TABLE&#96;] (&#96;t&#96;, &#96;0x1000&#96; u32): the bits of &#96;x&#96; and &#96;y&#96; interleaved (&#96;m&#96; = &#96;0x55555555&#96;) into &#96;a = ((x ^ y) &amp; m) ^ y&#96;, &#96;b = ((x ^ y) &amp; m) ^ x&#96;; then &#96;lo = !b + t[((a &gt;&gt; 12) + a) &amp; 0xfff]&#96;, &#96;hi = !a + t[(lo - (lo &gt;&gt; 12)) &amp; 0xfff]&#96;: &#96;(lo, hi)&#96;. · Вызовы и конструкции <code>global, wrapping_add, read_u32, wrapping_sub</code>
- [L514](../../../engine/hots-replay-core/src/unit_create.rs#L514) <code>pub fn unit_init&lt;H: LaunchHost&gt;(h: &amp;mut H, unit: u64, spec: u64)</code> &#96;0x9badb0(unit, &amp;spec)&#96;: the unit&#x27;s init from the spec (layout in [&#96;missile_launch&#96;]) and its type (the handle at &#96;+0x18&#96; / &#96;+0x20&#96;): the text record (&#96;0x679f10&#96;, flags bit 10 clear), the flags (bits 12, 13 into &#96;+0x40&#96;, &#96;+0x41&#96;), the player (&#96;+0x2c&#96;), the handles (&#96;+0x18&#96;, &#96;+0x20&#96;), the scales (&#96;0x1000&#96;) and vitals (&#96;+0x22c&#96;, · Вызовы и конструкции <code>read_u32, local, write_u64, write_u32, read_u8, global</code>
- [L934](../../../engine/hots-replay-core/src/unit_create.rs#L934) <code>fn Launch::new(run: &amp;Run, func: u32) -&gt; Self</code>
- [L937](../../../engine/hots-replay-core/src/unit_create.rs#L937) <code>fn Launch::call(&amp;mut self, site: u32, target: u32)</code> Вызовы и конструкции <code>call</code>
- [L940](../../../engine/hots-replay-core/src/unit_create.rs#L940) <code>fn Launch::traced(&amp;self, target: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L943](../../../engine/hots-replay-core/src/unit_create.rs#L943) <code>fn Launch::next_target(&amp;self) -&gt; Option&lt;u32&gt;</code>
- [L946](../../../engine/hots-replay-core/src/unit_create.rs#L946) <code>fn Launch::nth(&amp;self, target: u32) -&gt; usize</code> Вызовы и конструкции <code>filter, count</code>
- [L950](../../../engine/hots-replay-core/src/unit_create.rs#L950) <code>fn Launch::late(&amp;self) -&gt; bool</code> &#96;0x9badb0&#96; past &#96;0x99aac0&#96; (the late message). · Вызовы и конструкции <code>any</code>
- [L956](../../../engine/hots-replay-core/src/unit_create.rs#L956) <code>fn Launch::read_u8(&amp;mut self, at: u64) -&gt; u8</code> Вызовы и конструкции <code>next_is, traced</code>
- [L984](../../../engine/hots-replay-core/src/unit_create.rs#L984) <code>fn Launch::read_u16(&amp;mut self, _: u64) -&gt; u16</code>
- [L987](../../../engine/hots-replay-core/src/unit_create.rs#L987) <code>fn Launch::read_u32(&amp;mut self, at: u64) -&gt; u32</code> Вызовы и конструкции <code>next_target, position, unwrap_or, next_is, traced</code>
- [L1021](../../../engine/hots-replay-core/src/unit_create.rs#L1021) <code>fn Launch::read_u64(&amp;mut self, at: u64) -&gt; u64</code> Вызовы и конструкции <code>traced, next_is, any</code>
- [L1050](../../../engine/hots-replay-core/src/unit_create.rs#L1050) <code>fn Launch::write_u8(&amp;mut self, _: u64, _: u8)</code>
- [L1051](../../../engine/hots-replay-core/src/unit_create.rs#L1051) <code>fn Launch::write_u16(&amp;mut self, _: u64, _: u16)</code>
- [L1052](../../../engine/hots-replay-core/src/unit_create.rs#L1052) <code>fn Launch::write_u32(&amp;mut self, _: u64, _: u32)</code>
- [L1053](../../../engine/hots-replay-core/src/unit_create.rs#L1053) <code>fn Launch::write_u64(&amp;mut self, _: u64, _: u64)</code>
- [L1054](../../../engine/hots-replay-core/src/unit_create.rs#L1054) <code>fn Launch::global(&amp;mut self, rva: u32) -&gt; u64</code>
- [L1057](../../../engine/hots-replay-core/src/unit_create.rs#L1057) <code>fn Launch::local(&amp;mut self, bytes: u32) -&gt; u64</code>
- [L1065](../../../engine/hots-replay-core/src/unit_create.rs#L1065) <code>fn Launch::record(&amp;mut self, _: u64) -&gt; u64</code>
- [L1068](../../../engine/hots-replay-core/src/unit_create.rs#L1068) <code>fn Launch::release(&amp;mut self, _: u64)</code>
- [L1069](../../../engine/hots-replay-core/src/unit_create.rs#L1069) <code>fn Launch::warning(&amp;mut self, text: (u32, u32))</code> Вызовы и конструкции <code>call</code>
- [L1078](../../../engine/hots-replay-core/src/unit_create.rs#L1078) <code>fn Launch::b504f0(&amp;mut self, _: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>nth, call</code>
- [L1083](../../../engine/hots-replay-core/src/unit_create.rs#L1083) <code>fn Launch::end_scope(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>nth, call</code>
- [L1087](../../../engine/hots-replay-core/src/unit_create.rs#L1087) <code>fn Launch::a1f4d0(&amp;mut self, _: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1091](../../../engine/hots-replay-core/src/unit_create.rs#L1091) <code>fn Launch::a224e0(&amp;mut self, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>nth, call</code>
- [L1095](../../../engine/hots-replay-core/src/unit_create.rs#L1095) <code>fn Launch::f63f2d0(&amp;mut self, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1099](../../../engine/hots-replay-core/src/unit_create.rs#L1099) <code>fn Launch::c44b70(&amp;mut self, _: u64, at: u64) -&gt; u64</code> Вызовы и конструкции <code>let, call, next_is</code>
- [L1105](../../../engine/hots-replay-core/src/unit_create.rs#L1105) <code>fn Launch::a0fcf0(&amp;mut self, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1108](../../../engine/hots-replay-core/src/unit_create.rs#L1108) <code>fn Launch::b2f0c0(&amp;mut self, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1111](../../../engine/hots-replay-core/src/unit_create.rs#L1111) <code>fn Launch::f63d5c0(&amp;mut self, _: u64) -&gt; u8</code> Вызовы и конструкции <code>call</code>
- [L1115](../../../engine/hots-replay-core/src/unit_create.rs#L1115) <code>fn Launch::a27800(&amp;mut self, _: u64, _: u8) -&gt; bool</code> Вызовы и конструкции <code>call, next_is</code>
- [L1119](../../../engine/hots-replay-core/src/unit_create.rs#L1119) <code>fn Launch::f63cfa0(&amp;mut self, _: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1123](../../../engine/hots-replay-core/src/unit_create.rs#L1123) <code>fn Launch::f1b7a780(&amp;mut self, message: u64, _: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1127](../../../engine/hots-replay-core/src/unit_create.rs#L1127) <code>fn Launch::f1aba6d0(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1131](../../../engine/hots-replay-core/src/unit_create.rs#L1131) <code>fn Launch::f9b2ea0(&amp;mut self, at: u64)</code> Вызовы и конструкции <code>call</code>
- [L1135](../../../engine/hots-replay-core/src/unit_create.rs#L1135) <code>fn Launch::f1b7b740(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>late, nth, call</code>
- [L1144](../../../engine/hots-replay-core/src/unit_create.rs#L1144) <code>fn Launch::virtual_call(&amp;mut self, _: u64, _: u32) -&gt; u64</code> Вызовы и конструкции <code>late, nth, virtual_call</code>
- [L1155](../../../engine/hots-replay-core/src/unit_create.rs#L1155) <code>fn Launch::c1eca0(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1158](../../../engine/hots-replay-core/src/unit_create.rs#L1158) <code>fn Launch::f9b2e40(&amp;mut self, _: u64, _: u8)</code> Вызовы и конструкции <code>call</code>
- [L1161](../../../engine/hots-replay-core/src/unit_create.rs#L1161) <code>fn Launch::a1e490(&amp;mut self, _: u64, _: u64) -&gt; u8</code> Вызовы и конструкции <code>call</code>
- [L1165](../../../engine/hots-replay-core/src/unit_create.rs#L1165) <code>fn Launch::f201a3e0(&amp;mut self, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1168](../../../engine/hots-replay-core/src/unit_create.rs#L1168) <code>fn Launch::f201a3a0(&amp;mut self, handle: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>nth, late, call</code>
- [L1180](../../../engine/hots-replay-core/src/unit_create.rs#L1180) <code>fn Launch::launch_kind(&amp;mut self, function: u32, out: u64, _: u64)</code> Вызовы и конструкции <code>position, filter, contains, count, call</code>
- [L1192](../../../engine/hots-replay-core/src/unit_create.rs#L1192) <code>fn Launch::a20a50(&amp;mut self, _: u64, at: u64, record_at: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1197](../../../engine/hots-replay-core/src/unit_create.rs#L1197) <code>fn Launch::f30d620(&amp;mut self, _: i32, _: i32) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L1201](../../../engine/hots-replay-core/src/unit_create.rs#L1201) <code>fn Launch::f9b3010(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1204](../../../engine/hots-replay-core/src/unit_create.rs#L1204) <code>fn Launch::unit_new(&amp;mut self, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, next_is</code>
- [L1208](../../../engine/hots-replay-core/src/unit_create.rs#L1208) <code>fn Launch::b7e790(&amp;mut self, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1211](../../../engine/hots-replay-core/src/unit_create.rs#L1211) <code>fn Launch::f99fd40(&amp;mut self, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, next_is</code>
- [L1219](../../../engine/hots-replay-core/src/unit_create.rs#L1219) <code>fn Launch::b13450(&amp;mut self) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L1223](../../../engine/hots-replay-core/src/unit_create.rs#L1223) <code>fn Launch::a963c0(&amp;mut self) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L1227](../../../engine/hots-replay-core/src/unit_create.rs#L1227) <code>fn Launch::f9909b0(&amp;mut self, _: u64, _: u32) -&gt; u64</code> Вызовы и конструкции <code>call, next_is</code>
- [L1231](../../../engine/hots-replay-core/src/unit_create.rs#L1231) <code>fn Launch::f9badb0(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1234](../../../engine/hots-replay-core/src/unit_create.rs#L1234) <code>fn Launch::f1ab6c10(&amp;mut self) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1238](../../../engine/hots-replay-core/src/unit_create.rs#L1238) <code>fn Launch::model_warning(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1241](../../../engine/hots-replay-core/src/unit_create.rs#L1241) <code>fn Launch::f63ef50(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1244](../../../engine/hots-replay-core/src/unit_create.rs#L1244) <code>fn Launch::f63f170(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1247](../../../engine/hots-replay-core/src/unit_create.rs#L1247) <code>fn Launch::b61e60(&amp;mut self, n: u32) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1253](../../../engine/hots-replay-core/src/unit_create.rs#L1253) <code>fn Launch::f1f1cf40(&amp;mut self, _: u64) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L1257](../../../engine/hots-replay-core/src/unit_create.rs#L1257) <code>fn Launch::f1abe7d0(&amp;mut self, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L1260](../../../engine/hots-replay-core/src/unit_create.rs#L1260) <code>fn Launch::f1abe8d0(&amp;mut self, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L1263](../../../engine/hots-replay-core/src/unit_create.rs#L1263) <code>fn Launch::actor_transform(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1268](../../../engine/hots-replay-core/src/unit_create.rs#L1268) <code>fn Launch::f6344a0(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>late, nth, call</code>
- [L1276](../../../engine/hots-replay-core/src/unit_create.rs#L1276) <code>fn Launch::f1b7a9c0(&amp;mut self, message: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1280](../../../engine/hots-replay-core/src/unit_create.rs#L1280) <code>fn Launch::f9b3d10(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1283](../../../engine/hots-replay-core/src/unit_create.rs#L1283) <code>fn Launch::f679f10(&amp;mut self, _: u64, _: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1286](../../../engine/hots-replay-core/src/unit_create.rs#L1286) <code>fn Launch::f989880(&amp;mut self) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L1290](../../../engine/hots-replay-core/src/unit_create.rs#L1290) <code>fn Launch::f978080(&amp;mut self) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L1294](../../../engine/hots-replay-core/src/unit_create.rs#L1294) <code>fn Launch::f97ab00(&amp;mut self) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L1298](../../../engine/hots-replay-core/src/unit_create.rs#L1298) <code>fn Launch::f6fe8a0(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>nth, call</code>
- [L1302](../../../engine/hots-replay-core/src/unit_create.rs#L1302) <code>fn Launch::faabf10(&amp;mut self, _: u64, i: u32)</code> Вызовы и конструкции <code>call</code>
- [L1305](../../../engine/hots-replay-core/src/unit_create.rs#L1305) <code>fn Launch::f9b8050(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1308](../../../engine/hots-replay-core/src/unit_create.rs#L1308) <code>fn Launch::f99c120(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1311](../../../engine/hots-replay-core/src/unit_create.rs#L1311) <code>fn Launch::f9b8030(&amp;mut self, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L1314](../../../engine/hots-replay-core/src/unit_create.rs#L1314) <code>fn Launch::f99c5e0(&amp;mut self, _: u64, _: u8)</code> Вызовы и конструкции <code>call</code>
- [L1317](../../../engine/hots-replay-core/src/unit_create.rs#L1317) <code>fn Launch::fae4930(&amp;mut self) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1321](../../../engine/hots-replay-core/src/unit_create.rs#L1321) <code>fn Launch::fae81d0(&amp;mut self, _: u64, _: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1324](../../../engine/hots-replay-core/src/unit_create.rs#L1324) <code>fn Launch::f99e170(&amp;mut self, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L1327](../../../engine/hots-replay-core/src/unit_create.rs#L1327) <code>fn Launch::fb7deb0(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1330](../../../engine/hots-replay-core/src/unit_create.rs#L1330) <code>fn Launch::fb898f0(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1333](../../../engine/hots-replay-core/src/unit_create.rs#L1333) <code>fn Launch::f99c960(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1336](../../../engine/hots-replay-core/src/unit_create.rs#L1336) <code>fn Launch::f99c9a0(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1339](../../../engine/hots-replay-core/src/unit_create.rs#L1339) <code>fn Launch::f1f1d4e0(&amp;mut self, out: u64, _: i32, _: i32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1343](../../../engine/hots-replay-core/src/unit_create.rs#L1343) <code>fn Launch::f997f00(&amp;mut self, _: u64, _: u32, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L1346](../../../engine/hots-replay-core/src/unit_create.rs#L1346) <code>fn Launch::f9984d0(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1349](../../../engine/hots-replay-core/src/unit_create.rs#L1349) <code>fn Launch::f1a282e0(&amp;mut self, _: u64, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L1352](../../../engine/hots-replay-core/src/unit_create.rs#L1352) <code>fn Launch::f1ab87e0(&amp;mut self, _: u64, _: u8)</code> Вызовы и конструкции <code>call</code>
- [L1355](../../../engine/hots-replay-core/src/unit_create.rs#L1355) <code>fn Launch::f1b7a800(&amp;mut self, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1358](../../../engine/hots-replay-core/src/unit_create.rs#L1358) <code>fn Launch::f1b7a930(&amp;mut self, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1361](../../../engine/hots-replay-core/src/unit_create.rs#L1361) <code>fn Launch::f9b4280(&amp;mut self, _: u64, _: u64, _: u8, _: u64, _: u64, _: u8, _: u8, _: u8, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L1364](../../../engine/hots-replay-core/src/unit_create.rs#L1364) <code>fn Launch::f9b4470(&amp;mut self, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, next_is</code>
- [L1368](../../../engine/hots-replay-core/src/unit_create.rs#L1368) <code>fn Launch::f1b1a610(&amp;mut self, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L1371](../../../engine/hots-replay-core/src/unit_create.rs#L1371) <code>fn Launch::f9ba850(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1374](../../../engine/hots-replay-core/src/unit_create.rs#L1374) <code>fn Launch::f133f530(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1377](../../../engine/hots-replay-core/src/unit_create.rs#L1377) <code>fn Launch::fa16a40(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1380](../../../engine/hots-replay-core/src/unit_create.rs#L1380) <code>fn Launch::f133ed50(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1383](../../../engine/hots-replay-core/src/unit_create.rs#L1383) <code>fn Launch::f96fba0(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1386](../../../engine/hots-replay-core/src/unit_create.rs#L1386) <code>fn Launch::f99aac0(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1389](../../../engine/hots-replay-core/src/unit_create.rs#L1389) <code>fn Launch::fb761b0(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1392](../../../engine/hots-replay-core/src/unit_create.rs#L1392) <code>fn Launch::fb76650(&amp;mut self, _: u64, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1395](../../../engine/hots-replay-core/src/unit_create.rs#L1395) <code>fn Launch::faa4ea0(&amp;mut self, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1398](../../../engine/hots-replay-core/src/unit_create.rs#L1398) <code>fn Launch::faa4cb0(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1401](../../../engine/hots-replay-core/src/unit_create.rs#L1401) <code>fn Launch::fa40340(&amp;mut self, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1404](../../../engine/hots-replay-core/src/unit_create.rs#L1404) <code>fn Launch::f9b6a60(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1407](../../../engine/hots-replay-core/src/unit_create.rs#L1407) <code>fn Launch::fbe0720(&amp;mut self, _: u64, _: i32)</code> Вызовы и конструкции <code>call</code>
- [L1410](../../../engine/hots-replay-core/src/unit_create.rs#L1410) <code>fn Launch::f1abd490(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1413](../../../engine/hots-replay-core/src/unit_create.rs#L1413) <code>fn Launch::f1b7b370(&amp;mut self, message: u64, _: u64, _: u8) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1417](../../../engine/hots-replay-core/src/unit_create.rs#L1417) <code>fn Launch::f9b44b0(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1420](../../../engine/hots-replay-core/src/unit_create.rs#L1420) <code>fn Launch::f9a8fa0(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1423](../../../engine/hots-replay-core/src/unit_create.rs#L1423) <code>fn Launch::f99ebb0(&amp;mut self, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L1426](../../../engine/hots-replay-core/src/unit_create.rs#L1426) <code>fn Launch::f1cf3990(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1429](../../../engine/hots-replay-core/src/unit_create.rs#L1429) <code>fn Launch::fadd2b0(&amp;mut self, _: u64, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1432](../../../engine/hots-replay-core/src/unit_create.rs#L1432) <code>fn Launch::fa18470(&amp;mut self, _: u32, _: u8, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1435](../../../engine/hots-replay-core/src/unit_create.rs#L1435) <code>fn Launch::f9d4d50(&amp;mut self, _: u8, _: u32) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1439](../../../engine/hots-replay-core/src/unit_create.rs#L1439) <code>fn Launch::f9db5f0(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1442](../../../engine/hots-replay-core/src/unit_create.rs#L1442) <code>fn Launch::f1cfff00(&amp;mut self, _: u64, _: u32, _: u32, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L1445](../../../engine/hots-replay-core/src/unit_create.rs#L1445) <code>fn Launch::f137f780(&amp;mut self) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1449](../../../engine/hots-replay-core/src/unit_create.rs#L1449) <code>fn Launch::f1cf0320(&amp;mut self, _: u64, _: u64, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L1452](../../../engine/hots-replay-core/src/unit_create.rs#L1452) <code>fn Launch::f992980(&amp;mut self, _: u64, i: u32)</code> Вызовы и конструкции <code>call</code>
- [L1457](../../../engine/hots-replay-core/src/unit_create.rs#L1457) <code>pub(crate) fn check_missile_launch(run: &amp;Run)</code> Вызовы и конструкции <code>missile_launch, check</code>
- [L1463](../../../engine/hots-replay-core/src/unit_create.rs#L1463) <code>pub(crate) fn check_unit_new(run: &amp;Run)</code> Вызовы и конструкции <code>unit_new, check</code>
- [L1469](../../../engine/hots-replay-core/src/unit_create.rs#L1469) <code>pub(crate) fn check_unit_init(run: &amp;Run)</code> Вызовы и конструкции <code>unit_init, check</code>
- [L1475](../../../engine/hots-replay-core/src/unit_create.rs#L1475) <code>pub(crate) fn check_unit_actor(run: &amp;Run)</code> Вызовы и конструкции <code>unit_actor, check</code>
- [L1482](../../../engine/hots-replay-core/src/unit_create.rs#L1482) <code>fn launches_and_units_in_the_trace_format()</code> Вызовы и конструкции <code>check_missile_launch, parse, check_unit_new, check_unit_init, check_unit_actor</code>

## [engine/hots-replay-core/src/unit_create_native.rs](../../../engine/hots-replay-core/src/unit_create_native.rs)

The Galaxy native &#96;UnitCreate&#96;&#x27;s implementation &#96;0x205dfd0&#96; (Base98785), call by call. The model of what it does

Типы и модули <code>UnitCreateNativeHost, tests</code>

- [L66](../../../engine/hots-replay-core/src/unit_create_native.rs#L66) <code>fn read_u8(&amp;mut self, at: u64) -&gt; u8;</code>
- [L67](../../../engine/hots-replay-core/src/unit_create_native.rs#L67) <code>fn read_u16(&amp;mut self, at: u64) -&gt; u16;</code>
- [L68](../../../engine/hots-replay-core/src/unit_create_native.rs#L68) <code>fn read_u32(&amp;mut self, at: u64) -&gt; u32;</code>
- [L69](../../../engine/hots-replay-core/src/unit_create_native.rs#L69) <code>fn read_u64(&amp;mut self, at: u64) -&gt; u64;</code>
- [L70](../../../engine/hots-replay-core/src/unit_create_native.rs#L70) <code>fn write_u8(&amp;mut self, at: u64, value: u8);</code>
- [L71](../../../engine/hots-replay-core/src/unit_create_native.rs#L71) <code>fn write_u16(&amp;mut self, at: u64, value: u16);</code>
- [L72](../../../engine/hots-replay-core/src/unit_create_native.rs#L72) <code>fn write_u32(&amp;mut self, at: u64, value: u32);</code>
- [L73](../../../engine/hots-replay-core/src/unit_create_native.rs#L73) <code>fn write_u64(&amp;mut self, at: u64, value: u64);</code>
- [L75](../../../engine/hots-replay-core/src/unit_create_native.rs#L75) <code>fn global(&amp;mut self, rva: u32) -&gt; u64;</code> The address of the image&#x27;s global at &#96;rva&#96;.
- [L77](../../../engine/hots-replay-core/src/unit_create_native.rs#L77) <code>fn local(&amp;mut self, bytes: u32) -&gt; u64;</code> A local of the engine function (stack memory) of &#96;bytes&#96;: its address.
- [L79](../../../engine/hots-replay-core/src/unit_create_native.rs#L79) <code>fn virtual_call(&amp;mut self, ret: u32, object: u64, offset: u32, args: &amp;[u64]) -&gt; u64;</code> A virtual call &#96;[[object] + offset](object, args..)&#96;.
- [L81](../../../engine/hots-replay-core/src/unit_create_native.rs#L81) <code>fn f136f010(&amp;mut self, ret: u32, bytes: u64) -&gt; u64;</code> The group: &#96;0x136f010(bytes)&#96;, &#96;0xae3190(p)&#96;, &#96;0x1ff7280(group)&#96;, &#96;0x64ed80(&amp;count, n)&#96;.
- [L82](../../../engine/hots-replay-core/src/unit_create_native.rs#L82) <code>fn fae3190(&amp;mut self, ret: u32, p: u64) -&gt; u64;</code>
- [L83](../../../engine/hots-replay-core/src/unit_create_native.rs#L83) <code>fn f1ff7280(&amp;mut self, ret: u32, group: u64);</code>
- [L84](../../../engine/hots-replay-core/src/unit_create_native.rs#L84) <code>fn f64ed80(&amp;mut self, ret: u32, at: u64, n: u32);</code>
- [L86](../../../engine/hots-replay-core/src/unit_create_native.rs#L86) <code>fn f9fafd0(&amp;mut self, ret: u32) -&gt; u64;</code> The script: &#96;0x9fafd0()&#96;, &#96;0x9fd640(at, id)&#96;.
- [L87](../../../engine/hots-replay-core/src/unit_create_native.rs#L87) <code>fn f9fd640(&amp;mut self, ret: u32, at: u64, id: u32);</code>
- [L89](../../../engine/hots-replay-core/src/unit_create_native.rs#L89) <code>fn f9b2e40(&amp;mut self, ret: u32, at: u64, k: u8);</code> The parameters: &#96;0x9b2e40(at, 1)&#96;, &#96;0x9b2ea0(at)&#96;, &#96;0x16046d0(object)&#96; (the release at 0).
- [L90](../../../engine/hots-replay-core/src/unit_create_native.rs#L90) <code>fn f9b2ea0(&amp;mut self, ret: u32, at: u64);</code>
- [L91](../../../engine/hots-replay-core/src/unit_create_native.rs#L91) <code>fn f16046d0(&amp;mut self, ret: u32, object: u64);</code>
- [L93](../../../engine/hots-replay-core/src/unit_create_native.rs#L93) <code>fn f1ff6c20(&amp;mut self, ret: u32, name: u32, ref_at: u64) -&gt; u64;</code> The unit type: &#96;0x1ff6c20(name, &amp;ref)&#96;, &#96;0x5e2530(out, &amp;ref)&#96;, &#96;0x201a3e0(&amp;handle, at, &amp;player, 0)&#96;.
- [L94](../../../engine/hots-replay-core/src/unit_create_native.rs#L94) <code>fn f5e2530(&amp;mut self, ret: u32, out: u64, ref_at: u64) -&gt; u64;</code>
- [L95](../../../engine/hots-replay-core/src/unit_create_native.rs#L95) <code>fn f201a3e0(&amp;mut self, ret: u32, out: u64, at: u64, player_at: u64, k: u64);</code>
- [L97](../../../engine/hots-replay-core/src/unit_create_native.rs#L97) <code>fn point_read(&amp;mut self, ret: u32, function: u32, out: u64, point: u64);</code> The point: one of [&#96;POINT_READS&#96;] &#96;(out, point)&#96;, &#96;0x980ca0(&amp;point)&#96;.
- [L98](../../../engine/hots-replay-core/src/unit_create_native.rs#L98) <code>fn f980ca0(&amp;mut self, ret: u32, point_at: u64) -&gt; bool;</code>
- [L101](../../../engine/hots-replay-core/src/unit_create_native.rs#L101) <code>fn fa41d80(&amp;mut self, ret: u32, out: u64, params: u64, k: u64);</code> The units: &#96;0xa41d80(&amp;placement, &amp;params, 0)&#96;, &#96;0xa44200(out, &amp;point, &amp;placement)&#96; (the address of the result), &#96;0x996c50(&amp;params)&#96; (the unit or 0).
- [L102](../../../engine/hots-replay-core/src/unit_create_native.rs#L102) <code>fn fa44200(&amp;mut self, ret: u32, out: u64, point_at: u64, placement: u64) -&gt; u64;</code>
- [L103](../../../engine/hots-replay-core/src/unit_create_native.rs#L103) <code>fn f996c50(&amp;mut self, ret: u32, params: u64) -&gt; u64;</code>
- [L105](../../../engine/hots-replay-core/src/unit_create_native.rs#L105) <code>fn f24bce0(&amp;mut self, ret: u32, pool: u64, old: u64, old_bytes: u32, bytes: u32) -&gt; u64;</code> The group list&#x27;s growth: &#96;0x24bce0(pool, old, old bytes, bytes)&#96;, &#96;0x280320(p, bytes, 1)&#96;.
- [L106](../../../engine/hots-replay-core/src/unit_create_native.rs#L106) <code>fn f280320(&amp;mut self, ret: u32, p: u64, bytes: u64, k: u32) -&gt; u64;</code>
- [L111](../../../engine/hots-replay-core/src/unit_create_native.rs#L111) <code>fn f280b70(&amp;mut self, ret: u32, text: u64, room: u32, k: u32);</code> The messages: texts &#96;0x280b70(text, room, k)&#96;, &#96;0x281560(text, n)&#96;, &#96;0x2814b0(text, n)&#96;, &#96;0x282620(text, &amp;view)&#96;, &#96;0x286070(text, &amp;point)&#96;, &#96;0x7c19e0(&amp;view, text)&#96;, &#96;0x283600(text, &amp;key, &amp;value, 1, -1)&#96;, &#96;0x280b20(at, room, &amp;view, 0)&#96;, &#96;0xa903a0(at)&#96;, &#96;0xa90660(texts)&#96;, &#96;0xa90850(texts)&#96;, &#96;0xacaf10(texts)&#96;, &#96;0xacafb0(texts)&#96;, &#96;0
- [L112](../../../engine/hots-replay-core/src/unit_create_native.rs#L112) <code>fn f281560(&amp;mut self, ret: u32, text: u64, n: u32);</code>
- [L113](../../../engine/hots-replay-core/src/unit_create_native.rs#L113) <code>fn f2814b0(&amp;mut self, ret: u32, text: u64, n: u32);</code>
- [L114](../../../engine/hots-replay-core/src/unit_create_native.rs#L114) <code>fn f282620(&amp;mut self, ret: u32, text: u64, view: u64);</code>
- [L115](../../../engine/hots-replay-core/src/unit_create_native.rs#L115) <code>fn f286070(&amp;mut self, ret: u32, text: u64, point_at: u64);</code>
- [L116](../../../engine/hots-replay-core/src/unit_create_native.rs#L116) <code>fn f7c19e0(&amp;mut self, ret: u32, view: u64, text: u64);</code>
- [L117](../../../engine/hots-replay-core/src/unit_create_native.rs#L117) <code>fn f283600(&amp;mut self, ret: u32, text: u64, key: u64, value: u64, n: u32, k: u32);</code>
- [L118](../../../engine/hots-replay-core/src/unit_create_native.rs#L118) <code>fn f280b20(&amp;mut self, ret: u32, at: u64, room: u32, view: u64, k: u64);</code>
- [L119](../../../engine/hots-replay-core/src/unit_create_native.rs#L119) <code>fn fa903a0(&amp;mut self, ret: u32, at: u64);</code>
- [L120](../../../engine/hots-replay-core/src/unit_create_native.rs#L120) <code>fn fa90660(&amp;mut self, ret: u32, texts: u64);</code>
- [L121](../../../engine/hots-replay-core/src/unit_create_native.rs#L121) <code>fn fa90850(&amp;mut self, ret: u32, texts: u64);</code>
- [L122](../../../engine/hots-replay-core/src/unit_create_native.rs#L122) <code>fn facaf10(&amp;mut self, ret: u32, texts: u64);</code>
- [L123](../../../engine/hots-replay-core/src/unit_create_native.rs#L123) <code>fn facafb0(&amp;mut self, ret: u32, texts: u64);</code>
- [L124](../../../engine/hots-replay-core/src/unit_create_native.rs#L124) <code>fn f280220(&amp;mut self, ret: u32, p: u64, k: u64);</code>
- [L128](../../../engine/hots-replay-core/src/unit_create_native.rs#L128) <code>fn view&lt;H: UnitCreateNativeHost&gt;(h: &amp;mut H, text: u64) -&gt; (u64, u64)</code> A text&#x27;s view &#96;(pointer, length)&#96;: flags &#96;+4&#96; bit 1 = the characters elsewhere (&#96;[+8]&#96;), length &#96;[+0] &gt;&gt; 2&#96;. · Вызовы и конструкции <code>read_u32, read_u64</code>
- [L133](../../../engine/hots-replay-core/src/unit_create_native.rs#L133) <code>fn put_view&lt;H: UnitCreateNativeHost&gt;(h: &amp;mut H, at: u64, (ptr, len): (u64, u64))</code> Вызовы и конструкции <code>write_u64</code>
- [L138](../../../engine/hots-replay-core/src/unit_create_native.rs#L138) <code>fn put_global_view&lt;H: UnitCreateNativeHost&gt;(h: &amp;mut H, at: u64, (rva, len): (u32, u64))</code> Вызовы и конструкции <code>global, put_view</code>
- [L144](../../../engine/hots-replay-core/src/unit_create_native.rs#L144) <code>fn free_text&lt;H: UnitCreateNativeHost&gt;(h: &amp;mut H, text: u64, ret: u32)</code> The text&#x27;s own characters freed (flags bits 0 and 1). · Вызовы и конструкции <code>read_u32, read_u64, f280220</code>
- [L154](../../../engine/hots-replay-core/src/unit_create_native.rs#L154) <code>fn post&lt;H: UnitCreateNativeHost&gt;(h: &amp;mut H, at: u64, view_at: u64, rets: [u32; 3])</code> A message&#x27;s view (at &#96;at&#96;, 0x10 bytes after a zeroed word) built and posted (&#96;0x280b20&#96; + &#96;0xa903a0&#96;), its copy freed when it has its own characters (&#96;+0xc &amp; 3 == 3&#96;). · Вызовы и конструкции <code>write_u32, f280b20, fa903a0, read_u32, read_u64, f280220</code>
- [L167](../../../engine/hots-replay-core/src/unit_create_native.rs#L167) <code>pub fn unit_create&lt;H: UnitCreateNativeHost&gt;( h: &amp;mut H, count: u32, unit_type: u32, flags: u32, player: u32, point: u32, angle: u32, creator_at: u64, ) -&gt; u32</code> &#96;0x205dfd0&#96;: see the module. &#96;count&#96;, &#96;unit_type&#96; (a name id), &#96;flags&#96;, &#96;player&#96; from the registers; &#96;point&#96; (a handle), &#96;angle&#96; and &#96;creator_at&#96; from the stack. The group&#x27;s id. · Вызовы и конструкции <code>local, write_u32, write_u64, global, read_u64, f136f010</code>
- [L270](../../../engine/hots-replay-core/src/unit_create_native.rs#L270) <code>fn create&lt;H: UnitCreateNativeHost&gt;(h: &amp;mut H, rsp: u64, rbp: u64, group: u64, count: u32, flags: u32, player: u32)</code> &#96;0x205e1c6..0x205e8c3&#96;: the unit type&#x27;s record, the point, the units. · Вызовы и конструкции <code>write_u8, f5e2530, f201a3e0, read_u64, f280b70, put_global_view</code>
- [L392](../../../engine/hots-replay-core/src/unit_create_native.rs#L392) <code>fn group_add&lt;H: UnitCreateNativeHost&gt;(h: &amp;mut H, group: u64, tag: u32)</code> &#96;0x205e6b3..0x205e7ba&#96;: a unit added to the group, the group listed once. · Вызовы и конструкции <code>read_u32, write_u32, f64ed80, read_u64, write_u64, global</code>
- [L465](../../../engine/hots-replay-core/src/unit_create_native.rs#L465) <code>fn Creates::has(&amp;self, site: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L468](../../../engine/hots-replay-core/src/unit_create_native.rs#L468) <code>fn Creates::next(&amp;self) -&gt; Option&lt;(u32, u32)&gt;</code> Вызовы и конструкции <code>copied</code>
- [L471](../../../engine/hots-replay-core/src/unit_create_native.rs#L471) <code>fn Creates::get(&amp;self, at: u64, n: u64) -&gt; u64</code> Вызовы и конструкции <code>unwrap_or, sum</code>
- [L474](../../../engine/hots-replay-core/src/unit_create_native.rs#L474) <code>fn Creates::put(&amp;mut self, at: u64, n: u64, v: u64)</code> Вызовы и конструкции <code>insert</code>
- [L482](../../../engine/hots-replay-core/src/unit_create_native.rs#L482) <code>fn Creates::read_u8(&amp;mut self, at: u64) -&gt; u8</code>
- [L485](../../../engine/hots-replay-core/src/unit_create_native.rs#L485) <code>fn Creates::read_u16(&amp;mut self, at: u64) -&gt; u16</code>
- [L488](../../../engine/hots-replay-core/src/unit_create_native.rs#L488) <code>fn Creates::read_u32(&amp;mut self, at: u64) -&gt; u32</code>
- [L491](../../../engine/hots-replay-core/src/unit_create_native.rs#L491) <code>fn Creates::read_u64(&amp;mut self, at: u64) -&gt; u64</code>
- [L494](../../../engine/hots-replay-core/src/unit_create_native.rs#L494) <code>fn Creates::write_u8(&amp;mut self, at: u64, v: u8)</code> Вызовы и конструкции <code>put</code>
- [L497](../../../engine/hots-replay-core/src/unit_create_native.rs#L497) <code>fn Creates::write_u16(&amp;mut self, at: u64, v: u16)</code> Вызовы и конструкции <code>put</code>
- [L500](../../../engine/hots-replay-core/src/unit_create_native.rs#L500) <code>fn Creates::write_u32(&amp;mut self, at: u64, v: u32)</code> Вызовы и конструкции <code>put</code>
- [L503](../../../engine/hots-replay-core/src/unit_create_native.rs#L503) <code>fn Creates::write_u64(&amp;mut self, at: u64, v: u64)</code> Вызовы и конструкции <code>put</code>
- [L506](../../../engine/hots-replay-core/src/unit_create_native.rs#L506) <code>fn Creates::global(&amp;mut self, rva: u32) -&gt; u64</code>
- [L509](../../../engine/hots-replay-core/src/unit_create_native.rs#L509) <code>fn Creates::local(&amp;mut self, bytes: u32) -&gt; u64</code>
- [L513](../../../engine/hots-replay-core/src/unit_create_native.rs#L513) <code>fn Creates::virtual_call(&amp;mut self, ret: u32, _: u64, _: u32, _: &amp;[u64]) -&gt; u64</code> Вызовы и конструкции <code>next_is, virtual_call</code>
- [L519](../../../engine/hots-replay-core/src/unit_create_native.rs#L519) <code>fn Creates::f136f010(&amp;mut self, ret: u32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L523](../../../engine/hots-replay-core/src/unit_create_native.rs#L523) <code>fn Creates::fae3190(&amp;mut self, ret: u32, p: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L527](../../../engine/hots-replay-core/src/unit_create_native.rs#L527) <code>fn Creates::f1ff7280(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L530](../../../engine/hots-replay-core/src/unit_create_native.rs#L530) <code>fn Creates::f64ed80(&amp;mut self, ret: u32, at: u64, n: u32)</code> Вызовы и конструкции <code>call, put</code>
- [L535](../../../engine/hots-replay-core/src/unit_create_native.rs#L535) <code>fn Creates::f9fafd0(&amp;mut self, ret: u32) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L539](../../../engine/hots-replay-core/src/unit_create_native.rs#L539) <code>fn Creates::f9fd640(&amp;mut self, ret: u32, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L542](../../../engine/hots-replay-core/src/unit_create_native.rs#L542) <code>fn Creates::f9b2e40(&amp;mut self, ret: u32, _: u64, _: u8)</code> Вызовы и конструкции <code>call</code>
- [L545](../../../engine/hots-replay-core/src/unit_create_native.rs#L545) <code>fn Creates::f9b2ea0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L548](../../../engine/hots-replay-core/src/unit_create_native.rs#L548) <code>fn Creates::f16046d0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L551](../../../engine/hots-replay-core/src/unit_create_native.rs#L551) <code>fn Creates::f1ff6c20(&amp;mut self, ret: u32, _: u32, ref_at: u64) -&gt; u64</code> Вызовы и конструкции <code>call, has, put, next, is_some_and</code>
- [L557](../../../engine/hots-replay-core/src/unit_create_native.rs#L557) <code>fn Creates::f5e2530(&amp;mut self, ret: u32, out: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L561](../../../engine/hots-replay-core/src/unit_create_native.rs#L561) <code>fn Creates::f201a3e0(&amp;mut self, ret: u32, out: u64, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call, next, is_some_and, put, has</code>
- [L569](../../../engine/hots-replay-core/src/unit_create_native.rs#L569) <code>fn Creates::point_read(&amp;mut self, ret: u32, function: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L572](../../../engine/hots-replay-core/src/unit_create_native.rs#L572) <code>fn Creates::f980ca0(&amp;mut self, ret: u32, _: u64) -&gt; bool</code> Вызовы и конструкции <code>call, next, is_some_and</code>
- [L576](../../../engine/hots-replay-core/src/unit_create_native.rs#L576) <code>fn Creates::fa41d80(&amp;mut self, ret: u32, out: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call, put</code>
- [L580](../../../engine/hots-replay-core/src/unit_create_native.rs#L580) <code>fn Creates::fa44200(&amp;mut self, ret: u32, _: u64, _: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, next, is_some_and</code>
- [L584](../../../engine/hots-replay-core/src/unit_create_native.rs#L584) <code>fn Creates::f996c50(&amp;mut self, ret: u32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, next, is_some_and</code>
- [L589](../../../engine/hots-replay-core/src/unit_create_native.rs#L589) <code>fn Creates::f24bce0(&amp;mut self, ret: u32, _: u64, _: u64, _: u32, bytes: u32) -&gt; u64</code> Вызовы и конструкции <code>call, local</code>
- [L593](../../../engine/hots-replay-core/src/unit_create_native.rs#L593) <code>fn Creates::f280320(&amp;mut self, ret: u32, _: u64, bytes: u64, _: u32) -&gt; u64</code> Вызовы и конструкции <code>call, local</code>
- [L597](../../../engine/hots-replay-core/src/unit_create_native.rs#L597) <code>fn Creates::f280b70(&amp;mut self, ret: u32, _: u64, _: u32, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L600](../../../engine/hots-replay-core/src/unit_create_native.rs#L600) <code>fn Creates::f281560(&amp;mut self, ret: u32, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L603](../../../engine/hots-replay-core/src/unit_create_native.rs#L603) <code>fn Creates::f2814b0(&amp;mut self, ret: u32, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L606](../../../engine/hots-replay-core/src/unit_create_native.rs#L606) <code>fn Creates::f282620(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L609](../../../engine/hots-replay-core/src/unit_create_native.rs#L609) <code>fn Creates::f286070(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L612](../../../engine/hots-replay-core/src/unit_create_native.rs#L612) <code>fn Creates::f7c19e0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L615](../../../engine/hots-replay-core/src/unit_create_native.rs#L615) <code>fn Creates::f283600(&amp;mut self, ret: u32, _: u64, _: u64, _: u64, _: u32, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L618](../../../engine/hots-replay-core/src/unit_create_native.rs#L618) <code>fn Creates::f280b20(&amp;mut self, ret: u32, _: u64, _: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L621](../../../engine/hots-replay-core/src/unit_create_native.rs#L621) <code>fn Creates::fa903a0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L624](../../../engine/hots-replay-core/src/unit_create_native.rs#L624) <code>fn Creates::fa90660(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L627](../../../engine/hots-replay-core/src/unit_create_native.rs#L627) <code>fn Creates::fa90850(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L630](../../../engine/hots-replay-core/src/unit_create_native.rs#L630) <code>fn Creates::facaf10(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L633](../../../engine/hots-replay-core/src/unit_create_native.rs#L633) <code>fn Creates::facafb0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L636](../../../engine/hots-replay-core/src/unit_create_native.rs#L636) <code>fn Creates::f280220(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L644](../../../engine/hots-replay-core/src/unit_create_native.rs#L644) <code>pub(crate) fn check_unit_create(run: &amp;Run)</code> One traced run of &#96;0x205dfd0&#96;: the group from the free list unless the trace makes one, the player above 15 when the trace builds that message, the point read of the trace&#x27;s index, flag 2 when no &#96;0xa44200&#96; shows, as many units as &#96;0x996c50&#96; calls (the group grown when &#96;0x64ed80&#96; shows, listed for the first time). · Вызовы и конструкции <code>has, put, filter, count, position, unwrap_or</code>
- [L671](../../../engine/hots-replay-core/src/unit_create_native.rs#L671) <code>fn unit_create_in_the_trace_format()</code> Вызовы и конструкции <code>check_unit_create, parse</code>

## [engine/hots-replay-core/src/unit_facing.rs](../../../engine/hots-replay-core/src/unit_facing.rs)

Crowd-pass facing step &#96;0xb891e0(unit)&#96; (Base98785, phase 1 of &#96;0xb855b0&#96;).

Типы и модули <code>tests</code>

- [L9](../../../engine/hots-replay-core/src/unit_facing.rs#L9) <code>fn u8_at(b: &amp;[u8], off: usize) -&gt; u8</code>
- [L13](../../../engine/hots-replay-core/src/unit_facing.rs#L13) <code>fn i32_at(b: &amp;[u8], off: usize) -&gt; i32</code> Вызовы и конструкции <code>from_le_bytes, try_into</code>
- [L17](../../../engine/hots-replay-core/src/unit_facing.rs#L17) <code>fn u32_at(b: &amp;[u8], off: usize) -&gt; u32</code> Вызовы и конструкции <code>from_le_bytes, try_into</code>
- [L21](../../../engine/hots-replay-core/src/unit_facing.rs#L21) <code>fn set_i32(b: &amp;mut [u8], off: usize, v: i32)</code> Вызовы и конструкции <code>copy_from_slice, to_le_bytes</code>
- [L25](../../../engine/hots-replay-core/src/unit_facing.rs#L25) <code>fn w_at(b: &amp;[u8], off: usize) -&gt; [u32; 2]</code> Вызовы и конструкции <code>u32_at</code>
- [L31](../../../engine/hots-replay-core/src/unit_facing.rs#L31) <code>pub fn high_byte_only_mask(unit: &amp;PlannerUnit) -&gt; bool</code> &#96;0xb7df50(unit)&#96;: true when the effective collision mask &#96;(type[+0x48] &#124; unit[+0x2e4]) &amp; !unit[+0x2e8]&#96; has at least one bit in the high byte (&#96;0xff00_0000&#96;) and zero in the low 24 bits (&#96;0x00ff_ffff&#96;). · Вызовы и конструкции <code>u32_at</code>
- [L39](../../../engine/hots-replay-core/src/unit_facing.rs#L39) <code>pub fn turn_time_scale(unit: &amp;PlannerUnit, parent_time_scale: i32) -&gt; i32</code> &#96;0xb17a60(unit + 0x294, &amp;out)&#96;: multiplies the unit&#x27;s time scale (&#96;unit + 0x294&#96;) by &#96;parent_time_scale&#96; (resolved from the player record &#96;+0x198&#96; via &#96;0x9d4d50&#96; or global &#96;[game + 0xa0]&#96; via &#96;0x9884a0&#96;, 4096 = 1.0) and clamps to &#96;&gt;= 0&#96;. · Вызовы и конструкции <code>i32_at, max</code>
- [L46](../../../engine/hots-replay-core/src/unit_facing.rs#L46) <code>fn start_stationary_turn(unit: &amp;mut PlannerUnit, delta: i32, max_step: i32)</code> &#96;0xb88380(unit, delta, max_step)&#96;: starts a stationary turn animation when &#96;unit[+0x43] &amp; 0x10 == 0&#96;. · Вызовы и конструкции <code>u8_at, wrapping_add, i32_at, set_i32</code>
- [L60](../../../engine/hots-replay-core/src/unit_facing.rs#L60) <code>pub fn stationary_turn_active(unit: &amp;mut PlannerUnit, delta: i32) -&gt; Result&lt;bool, String&gt;</code> &#96;0x999360(unit, delta)&#96;: returns true when the unit enters/continues a stationary turn (&#96;0xb88380&#96;) and should skip immediate &#96;+0x7c&#96; rotation. · Вызовы и конструкции <code>u8_at, i32_at, wrapping_sub, start_stationary_turn</code>
- [L97](../../../engine/hots-replay-core/src/unit_facing.rs#L97) <code>fn clear_stationary_turn(unit: &amp;mut PlannerUnit)</code> &#96;0xb7c5f0(unit)&#96;: resets stationary-turn state (&#96;+0x43 &amp;= ~0x10&#96;, &#96;+0x2d8 = 0&#96;) when active. · Вызовы и конструкции <code>u8_at, set_i32</code>
- [L107](../../../engine/hots-replay-core/src/unit_facing.rs#L107) <code>pub fn apply_facing_delta(unit: &amp;mut PlannerUnit, delta: i32, check_stationary: bool) -&gt; Result&lt;(), String&gt;</code> &#96;0x9915d0(unit, delta, check_stationary)&#96;: adds &#96;delta&#96; to &#96;unit+0x7c&#96;, wraps to &#96;-0x3fff..=0x4000&#96;, and sets &#96;unit+0x39 &#124;= 0x10&#96;. · Вызовы и конструкции <code>stationary_turn_active, clear_stationary_turn, i32_at, wrapping_add, wrapping_shl, wrapping_sub</code>
- [L123](../../../engine/hots-replay-core/src/unit_facing.rs#L123) <code>pub fn step_facing(unit: &amp;mut PlannerUnit, codec: &amp;PointCodec, parent_time_scale: i32) -&gt; Result&lt;(), String&gt;</code> Engine &#96;0xb891e0(unit)&#96; (phase 1 of &#96;0xb855b0&#96;): updates &#96;unit+0x7c&#96; (and &#96;+0x3a &amp;= 0x7f&#96;, &#96;+0x39 &#124;= 0x10&#96;). &#96;parent_time_scale&#96; is the resolved parent scale from &#96;0xb17a60&#96; (player &#96;+0x198&#96; or global &#96;[game + 0xa0]&#96;, 4096 = 1.0). · Вызовы и конструкции <code>u8_at, w_at, wrapping_sub, high_byte_only_mask, wrapping_add, atan2</code>
- [L237](../../../engine/hots-replay-core/src/unit_facing.rs#L237) <code>fn unhex(s: &amp;str) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>from_str_radix</code>
- [L246](../../../engine/hots-replay-core/src/unit_facing.rs#L246) <code>fn hero_facing_matches_replay_join_68_100()</code> Replays &#96;0xb891e0&#96; against every loop 68..100 of &#96;hero-move-join-raw.txt&#96;, feeding each loop&#x27;s raw unit bytes with &#96;+0x7c&#96; from the previous loop and checking that &#96;+0x7c&#96; matches the recording. · Вызовы и конструкции <code>let, read_to_string, read, from_le_bytes, try_into, lines</code>
- [L298](../../../engine/hots-replay-core/src/unit_facing.rs#L298) <code>fn stationary_turn_and_guards_fail_closed_when_type_short()</code> Вызовы и конструкции <code>set_i32, set, copy_from_slice, to_le_bytes, concat, step_facing</code>

## [engine/hots-replay-core/src/unit_free.rs](../../../engine/hots-replay-core/src/unit_free.rs)

A unit taken off the game (Base98785): &#96;0x992580(unit)&#96; ([&#96;unit_free&#96;]), called by the unit pass when a unit&#x27;s

Типы и модули <code>FreeHost, tests</code>

- [L25](../../../engine/hots-replay-core/src/unit_free.rs#L25) <code>fn read_u8(&amp;mut self, at: u64) -&gt; u8;</code>
- [L26](../../../engine/hots-replay-core/src/unit_free.rs#L26) <code>fn read_u16(&amp;mut self, at: u64) -&gt; u16;</code>
- [L27](../../../engine/hots-replay-core/src/unit_free.rs#L27) <code>fn read_u32(&amp;mut self, at: u64) -&gt; u32;</code>
- [L28](../../../engine/hots-replay-core/src/unit_free.rs#L28) <code>fn read_u64(&amp;mut self, at: u64) -&gt; u64;</code>
- [L29](../../../engine/hots-replay-core/src/unit_free.rs#L29) <code>fn write_u8(&amp;mut self, at: u64, value: u8);</code>
- [L30](../../../engine/hots-replay-core/src/unit_free.rs#L30) <code>fn write_u16(&amp;mut self, at: u64, value: u16);</code>
- [L31](../../../engine/hots-replay-core/src/unit_free.rs#L31) <code>fn write_u32(&amp;mut self, at: u64, value: u32);</code>
- [L32](../../../engine/hots-replay-core/src/unit_free.rs#L32) <code>fn write_u64(&amp;mut self, at: u64, value: u64);</code>
- [L34](../../../engine/hots-replay-core/src/unit_free.rs#L34) <code>fn global(&amp;mut self, rva: u32) -&gt; u64;</code> The address of the image&#x27;s global at &#96;rva&#96;.
- [L36](../../../engine/hots-replay-core/src/unit_free.rs#L36) <code>fn local(&amp;mut self, bytes: u32) -&gt; u64;</code> A local of the engine function (stack memory) of &#96;bytes&#96;: its address.
- [L38](../../../engine/hots-replay-core/src/unit_free.rs#L38) <code>fn fae7140(&amp;mut self, tag_at: u64);</code> &#96;0xae7140(&amp;tag)&#96;, &#96;0x9f0b20(&amp;tag)&#96;.
- [L39](../../../engine/hots-replay-core/src/unit_free.rs#L39) <code>fn f9f0b20(&amp;mut self, tag_at: u64);</code>
- [L41](../../../engine/hots-replay-core/src/unit_free.rs#L41) <code>fn fab2260(&amp;mut self, unit: u64);</code> &#96;0xab2260(unit)&#96;.
- [L43](../../../engine/hots-replay-core/src/unit_free.rs#L43) <code>fn f9a9620(&amp;mut self, unit: u64);</code> &#96;0x9a9620(unit)&#96;: the grid remove ([&#96;crate::unit_grid&#96;]).
- [L45](../../../engine/hots-replay-core/src/unit_free.rs#L45) <code>fn f1f1eb90(&amp;mut self, heap: u64, node: u64);</code> &#96;0x1f1eb90(heap, node)&#96;.
- [L47](../../../engine/hots-replay-core/src/unit_free.rs#L47) <code>fn f1cf44e0(&amp;mut self, unit: u64);</code> &#96;0x1cf44e0(unit)&#96;.
- [L49](../../../engine/hots-replay-core/src/unit_free.rs#L49) <code>fn f997a40(&amp;mut self, pool: u64, unit: u64, pool2: u64, at: u64);</code> &#96;0x997a40(pool, unit, pool, pool + 0xc)&#96;.
- [L51](../../../engine/hots-replay-core/src/unit_free.rs#L51) <code>fn virtual_call(&amp;mut self, object: u64, offset: u32, arg: u64);</code> &#96;[[object] + offset](object, arg)&#96;.
- [L60](../../../engine/hots-replay-core/src/unit_free.rs#L60) <code>pub fn unit_free&lt;H: FreeHost&gt;(h: &amp;mut H, unit: u64)</code> &#96;0x992580(unit)&#96;: &#96;0xae7140(&amp;tag)&#96;, &#96;0xab2260&#96;, &#96;0x9f0b20(&amp;tag)&#96; (tag &#96;+0x10&#96;), &#96;+0x39 &#124;= 8&#96;, &#96;0x9a9620&#96;; each node of the list at &#96;+0x1a8&#96; unlinked, cleared and freed (&#96;0x1f1eb90(0x34f04d0, node)&#96;); &#96;0x1cf44e0&#96;, &#96;0x997a40(0x2f3d470, unit, 0x2f3d470, 0x2f3d47c)&#96;. Then the tag&#x27;s low 22 bits raised by one (wrapping in them); the u · Вызовы и конструкции <code>local, read_u32, write_u32, fae7140, fab2260, f9f0b20</code>
- [L154](../../../engine/hots-replay-core/src/unit_free.rs#L154) <code>fn Frees::value(&amp;self, at: u64) -&gt; u64</code> Вызовы и конструкции <code>any, contains, filter, count</code>
- [L178](../../../engine/hots-replay-core/src/unit_free.rs#L178) <code>fn Frees::read_u8(&amp;mut self, at: u64) -&gt; u8</code> Вызовы и конструкции <code>value</code>
- [L181](../../../engine/hots-replay-core/src/unit_free.rs#L181) <code>fn Frees::read_u16(&amp;mut self, at: u64) -&gt; u16</code> Вызовы и конструкции <code>value</code>
- [L184](../../../engine/hots-replay-core/src/unit_free.rs#L184) <code>fn Frees::read_u32(&amp;mut self, at: u64) -&gt; u32</code> Вызовы и конструкции <code>value</code>
- [L187](../../../engine/hots-replay-core/src/unit_free.rs#L187) <code>fn Frees::read_u64(&amp;mut self, at: u64) -&gt; u64</code> Вызовы и конструкции <code>value</code>
- [L190](../../../engine/hots-replay-core/src/unit_free.rs#L190) <code>fn Frees::write_u8(&amp;mut self, at: u64, value: u8)</code> Вызовы и конструкции <code>insert</code>
- [L193](../../../engine/hots-replay-core/src/unit_free.rs#L193) <code>fn Frees::write_u16(&amp;mut self, at: u64, value: u16)</code> Вызовы и конструкции <code>insert</code>
- [L196](../../../engine/hots-replay-core/src/unit_free.rs#L196) <code>fn Frees::write_u32(&amp;mut self, at: u64, value: u32)</code> Вызовы и конструкции <code>insert</code>
- [L199](../../../engine/hots-replay-core/src/unit_free.rs#L199) <code>fn Frees::write_u64(&amp;mut self, at: u64, value: u64)</code> Вызовы и конструкции <code>contains, insert</code>
- [L205](../../../engine/hots-replay-core/src/unit_free.rs#L205) <code>fn Frees::global(&amp;mut self, rva: u32) -&gt; u64</code>
- [L208](../../../engine/hots-replay-core/src/unit_free.rs#L208) <code>fn Frees::local(&amp;mut self, bytes: u32) -&gt; u64</code> Вызовы и конструкции <code>max</code>
- [L212](../../../engine/hots-replay-core/src/unit_free.rs#L212) <code>fn Frees::fae7140(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L215](../../../engine/hots-replay-core/src/unit_free.rs#L215) <code>fn Frees::f9f0b20(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L218](../../../engine/hots-replay-core/src/unit_free.rs#L218) <code>fn Frees::fab2260(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L221](../../../engine/hots-replay-core/src/unit_free.rs#L221) <code>fn Frees::f9a9620(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L224](../../../engine/hots-replay-core/src/unit_free.rs#L224) <code>fn Frees::f1f1eb90(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L227](../../../engine/hots-replay-core/src/unit_free.rs#L227) <code>fn Frees::f1cf44e0(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L230](../../../engine/hots-replay-core/src/unit_free.rs#L230) <code>fn Frees::f997a40(&amp;mut self, _: u64, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L233](../../../engine/hots-replay-core/src/unit_free.rs#L233) <code>fn Frees::virtual_call(&amp;mut self, _: u64, offset: u32, _: u64)</code> Вызовы и конструкции <code>virtual_call</code>
- [L239](../../../engine/hots-replay-core/src/unit_free.rs#L239) <code>pub(crate) fn check_unit_free(run: &amp;Run)</code> Вызовы и конструкции <code>unit_free, check</code>
- [L246](../../../engine/hots-replay-core/src/unit_free.rs#L246) <code>fn unit_frees_in_the_trace_format()</code> Вызовы и конструкции <code>check_unit_free, parse</code>
- [L260](../../../engine/hots-replay-core/src/unit_free.rs#L260) <code>fn the_tag_and_the_lists()</code> Вызовы и конструкции <code>parse, insert, unit_free</code>

## [engine/hots-replay-core/src/unit_grid.rs](../../../engine/hots-replay-core/src/unit_grid.rs)

Unit spatial grid, its running CRC and the per-frame unit list relink (Base98785).

Типы и модули <code>GridElement, Bucket, Link, UnitGrid, CircleSearch, UnitList, tests</code>

- [L62](../../../engine/hots-replay-core/src/unit_grid.rs#L62) <code>pub fn GridElement::from_bytes(b: [u8; 12]) -&gt; Self</code> Вызовы и конструкции <code>from_le_bytes</code>
- [L71](../../../engine/hots-replay-core/src/unit_grid.rs#L71) <code>pub fn GridElement::to_bytes(self) -&gt; [u8; 12]</code> Вызовы и конструкции <code>copy_from_slice, to_le_bytes</code>
- [L81](../../../engine/hots-replay-core/src/unit_grid.rs#L81) <code>pub fn GridElement::unit_index(self) -&gt; u16</code> Unit index an entry belongs to (&#96;0x9a9810&#96;: &#96;entry &amp; 0x3fff&#96;, &#96;0x3ff&#96; = none).
- [L85](../../../engine/hots-replay-core/src/unit_grid.rs#L85) <code>fn GridElement::cell(self) -&gt; usize</code>
- [L91](../../../engine/hots-replay-core/src/unit_grid.rs#L91) <code>fn mix(crc: u32, e: GridElement) -&gt; u32</code> &#96;0x9a89c0&#96;: word 0, u16 x, u16 y, word radius — the element&#x27;s 12 bytes in order. · Вызовы и конструкции <code>crc_bytes, to_bytes</code>
- [L127](../../../engine/hots-replay-core/src/unit_grid.rs#L127) <code>pub fn UnitGrid::new(enabled: bool) -&gt; Self</code>
- [L144](../../../engine/hots-replay-core/src/unit_grid.rs#L144) <code>pub fn UnitGrid::sync_word(&amp;self) -&gt; u32</code> Game object word &#96;+0xc&#96; (&#96;0x986800&#96;): the inverted running CRC.
- [L150](../../../engine/hots-replay-core/src/unit_grid.rs#L150) <code>pub fn UnitGrid::subsystem_crc(&amp;self) -&gt; u32</code> 0x9a7b20, full-record +0x2c. Includes the running register, all cell heads and the whole allocated prefix of the pool, including free buckets. · Вызовы и конструкции <code>crc_words, crc_bytes, to_le_bytes, mix, min</code>
- [L173](../../../engine/hots-replay-core/src/unit_grid.rs#L173) <code>pub fn UnitGrid::indices_in_query_order(&amp;self) -&gt; impl Iterator&lt;Item = u16&gt; + &#x27;_</code> The order of the region query (0x9a9260 / 0x9a7980). It visits cells by row, walks each bucket chain, then visits the large elements. · Вызовы и конструкции <code>copied, flat_map, successors, then_some, chain, unit_index</code>
- [L186](../../../engine/hots-replay-core/src/unit_grid.rs#L186) <code>fn UnitGrid::bucket(&amp;mut self, i: u16) -&gt; &amp;mut Bucket</code> Вызовы и конструкции <code>resize</code>
- [L194](../../../engine/hots-replay-core/src/unit_grid.rs#L194) <code>fn UnitGrid::get(&amp;self, link: Link) -&gt; u16</code> Вызовы и конструкции <code>Head, Next</code>
- [L201](../../../engine/hots-replay-core/src/unit_grid.rs#L201) <code>fn UnitGrid::set(&amp;mut self, link: Link, v: u16)</code> Вызовы и конструкции <code>Head, Next</code>
- [L209](../../../engine/hots-replay-core/src/unit_grid.rs#L209) <code>fn UnitGrid::cell_insert(&amp;mut self, e: GridElement) -&gt; u32</code> &#96;0x9a8880&#96;: first bucket of the cell chain with room, else a free or new bucket at the chain end. · Вызовы и конструкции <code>cell, Head, bucket, Next, wrapping_add, max</code>
- [L243](../../../engine/hots-replay-core/src/unit_grid.rs#L243) <code>fn UnitGrid::cell_remove(&amp;mut self, cell: usize, slot: u32)</code> &#96;0x9a9810&#96;: the chain&#x27;s last entry fills the hole (its unit&#x27;s handle is rewritten); an emptied last bucket goes to the free list. · Вызовы и конструкции <code>let, Head, Next, set</code>
- [L274](../../../engine/hots-replay-core/src/unit_grid.rs#L274) <code>fn UnitGrid::big_remove(&amp;mut self, index: usize)</code> &#96;0x9a9710&#96;: the last big element fills the hole. · Вызовы и конструкции <code>unit_index, pop</code>
- [L285](../../../engine/hots-replay-core/src/unit_grid.rs#L285) <code>fn UnitGrid::insert(&amp;mut self, e: GridElement) -&gt; u32</code> &#96;0x9a8e80&#96;. · Вызовы и конструкции <code>max, cell_insert</code>
- [L301](../../../engine/hots-replay-core/src/unit_grid.rs#L301) <code>fn UnitGrid::remove(&amp;mut self, handle: u32)</code> &#96;0x9a95c0&#96; body. · Вызовы и конструкции <code>let, big_remove, cell_remove</code>
- [L314](../../../engine/hots-replay-core/src/unit_grid.rs#L314) <code>fn UnitGrid::update(&amp;mut self, handle: u32, e: GridElement) -&gt; u32</code> &#96;0x9aa0c0&#96;: same cell (or big stays big) rewrites in place, otherwise remove and insert. · Вызовы и конструкции <code>cell, max, remove, insert</code>
- [L339](../../../engine/hots-replay-core/src/unit_grid.rs#L339) <code>pub fn UnitGrid::insert_unit(&amp;mut self, index: u16, e: GridElement)</code> &#96;0x9a8fa0&#96;: crc = W(mix(crc, e), new handle). · Вызовы и конструкции <code>insert, crc_words, mix</code>
- [L346](../../../engine/hots-replay-core/src/unit_grid.rs#L346) <code>pub fn UnitGrid::move_unit(&amp;mut self, index: u16, e: GridElement)</code> &#96;0x9aa2c0&#96;: crc = W(W(mix(crc, e), old), new). · Вызовы и конструкции <code>update, crc_words, mix</code>
- [L354](../../../engine/hots-replay-core/src/unit_grid.rs#L354) <code>pub fn UnitGrid::remove_unit(&amp;mut self, index: u16)</code> &#96;0x9a9620&#96;: crc = W(crc, old), then removal; the handle becomes 0. · Вызовы и конструкции <code>crc_words, remove</code>
- [L368](../../../engine/hots-replay-core/src/unit_grid.rs#L368) <code>pub fn UnitGrid::circle_candidates(&amp;self, search: &amp;CircleSearch, map_size: [i32; 2], limit: i32) -&gt; Vec&lt;GridElement&gt;</code> The grid elements a circle search ([&#96;CircleSearch&#96;]) visits, in its order, each passing [&#96;CircleSearch::rejects&#96;] on the stored entry: &#96;0x9a8b10&#96; (the box), &#96;0x9a9170&#96; / &#96;0x9a9260&#96; (cells, bucket chains, entries &#96;index != 0x3ff&#96;; a cell entry is tested as &#96;{w0, cell x, cell y, radius class &lt;&lt; 10}&#96;), &#96;0x9a7670&#96; (&#96;reach &lt; limit · Вызовы и конструкции <code>wrapping_add, wrapping_sub, box_candidates</code>
- [L379](../../../engine/hots-replay-core/src/unit_grid.rs#L379) <code>pub fn UnitGrid::rect_search(&amp;self, [min_x, min_y]: [i32; 2], [max_x, max_y]: [i32; 2], limit: i32) -&gt; (CircleSearch, [i32; 4])</code> A rectangle search (&#96;0x9a8370(search, &amp;min, &amp;max)&#96;): the centre is the middle of the rectangle, &#96;+8&#96; and &#96;+0xc&#96; the limit &#96;[0x2f3d59c]&#96; (so every non-empty cell is visited and no distance is tested), and &#96;0x9a8b10&#96; gets the rectangle grown by &#96;[0x35b2128] + 0x2d5&#96; on every side. · Вызовы и конструкции <code>wrapping_add, wrapping_sub</code>
- [L399](../../../engine/hots-replay-core/src/unit_grid.rs#L399) <code>pub fn UnitGrid::box_candidates( &amp;self, search: &amp;CircleSearch, [min_x, min_y, max_x, max_y]: [i32; 4], map_size: [i32; 2], limit: i32, ) -&gt; Vec&lt;GridElement&gt;</code> The cell walk of [&#96;Self::circle_candidates&#96;] over an explicit box (&#96;0x9a8b10&#96;&#x27;s four bounds). · Вызовы и конструкции <code>let, cell, max, cell_up, min, head</code>
- [L505](../../../engine/hots-replay-core/src/unit_grid.rs#L505) <code>pub fn CircleSearch::new(center: [i32; 2], radius: i32, max_radius: u32) -&gt; Self</code> &#96;0x9a8450&#96; with &#96;0x9a8b10&#96;&#x27;s &#96;+0x2c = 0x80000000&#96;, &#96;+0x30 = 0&#96; (the element&#x27;s bit 31 rejects); the excluded indices &#96;+0x34..+0x40&#96; stay &#96;0x3ff&#96; and &#96;+0x44&#96; stays 0. · Вызовы и конструкции <code>wrapping_add</code>
- [L521](../../../engine/hots-replay-core/src/unit_grid.rs#L521) <code>pub fn CircleSearch::rejects(&amp;self, e: GridElement, limit: i32) -&gt; bool</code> &#96;0x9a9050(search, &amp;element)&#96;: true = the element is rejected. The owner must be in &#96;owners&#96;, the flags must match, and below &#96;limit&#96; (&#96;[0x2f3d59c]&#96;) its quantised point (cell &#96;&lt;&lt; 13&#96; + sub-cell &#96;* 0x400&#96; + &#96;0x200&#96;) must be within &#96;radius + reach&#96; (&#96;(dx^2 &gt;&gt; 12) + (dy^2 &gt;&gt; 12) &lt;= (r^2 &gt;&gt; 12)&#96;, 32-bit sums). · Вызовы и конструкции <code>wrapping_add, distance_key</code>
- [L534](../../../engine/hots-replay-core/src/unit_grid.rs#L534) <code>pub fn CircleSearch::distance_key(&amp;self, e: GridElement) -&gt; i32</code> Quantised squared distance used by the ordered search (0x9a9bd0). · Вызовы и конструкции <code>wrapping_add, wrapping_sub, let</code>
- [L561](../../../engine/hots-replay-core/src/unit_grid.rs#L561) <code>pub fn UnitList::new() -&gt; Self</code>
- [L565](../../../engine/hots-replay-core/src/unit_grid.rs#L565) <code>pub fn UnitList::from_order(order: &amp;[u16]) -&gt; Self</code> Вызовы и конструкции <code>rev, push_front</code>
- [L574](../../../engine/hots-replay-core/src/unit_grid.rs#L574) <code>pub fn UnitList::push_front(&amp;mut self, i: u16)</code> &#96;0x990900&#96;. · Вызовы и конструкции <code>wrapping_add</code>
- [L585](../../../engine/hots-replay-core/src/unit_grid.rs#L585) <code>pub fn UnitList::unlink(&amp;mut self, i: u16)</code> &#96;0x997a40&#96; (same list: the tag is not touched). · Вызовы и конструкции <code>let, wrapping_sub</code>
- [L602](../../../engine/hots-replay-core/src/unit_grid.rs#L602) <code>pub fn UnitList::crc_links(&amp;self, i: u16) -&gt; (u16, u16)</code> Live allocator links of slot &#96;i&#96; (&#96;unit+0x14&#96; next, &#96;unit+0x16&#96; previous). Both are &#96;0xffff&#96; for a slot that is on no list.
- [L606](../../../engine/hots-replay-core/src/unit_grid.rs#L606) <code>pub fn UnitList::order(&amp;self) -&gt; Vec&lt;u16&gt;</code> Вызовы и конструкции <code>with_capacity</code>
- [L618](../../../engine/hots-replay-core/src/unit_grid.rs#L618) <code>pub fn UnitList::relink_with(&amp;mut self, mut decide: impl FnMut() -&gt; bool)</code> &#96;0x99a190&#96;: walk the list (the next unit is read before the move); a unit whose decision is true is unlinked and pushed to the front. · Вызовы и конструкции <code>decide, unlink, push_front</code>
- [L631](../../../engine/hots-replay-core/src/unit_grid.rs#L631) <code>pub fn UnitList::relink(&amp;mut self, stream: &amp;mut EngineRandom, table: &amp;RandomTable)</code> [&#96;Self::relink_with&#96;] with the game&#x27;s decision: one draw of stream [&#96;RELINK_STREAM&#96;] per unit, odd = move. · Вызовы и конструкции <code>relink_with, next</code>
- [L637](../../../engine/hots-replay-core/src/unit_grid.rs#L637) <code>fn UnitList::default() -&gt; Self</code>
- [L648](../../../engine/hots-replay-core/src/unit_grid.rs#L648) <code>fn hex(s: &amp;str) -&gt; u32</code> Вызовы и конструкции <code>from_str_radix</code>
- [L652](../../../engine/hots-replay-core/src/unit_grid.rs#L652) <code>fn element(s: &amp;str) -&gt; GridElement</code> Вызовы и конструкции <code>from_str_radix, from_bytes, try_into</code>
- [L657](../../../engine/hots-replay-core/src/unit_grid.rs#L657) <code>fn pairs(rest: &amp;[&amp;str]) -&gt; Vec&lt;(u16, GridElement)&gt;</code> Вызовы и конструкции <code>let, split_once, parse, element</code>
- [L667](../../../engine/hots-replay-core/src/unit_grid.rs#L667) <code>fn read_grid&lt;&#x27;a&gt;(lines: &amp;mut impl Iterator&lt;Item = &amp;&#x27;a str&gt;) -&gt; UnitGrid</code> Grid from the &#96;grid&#96; / &#96;heads&#96; / &#96;bucket&#96; / &#96;big&#96; lines. · Вызовы и конструкции <code>next, split, skip, parse, let, split_once</code>
- [L696](../../../engine/hots-replay-core/src/unit_grid.rs#L696) <code>fn handles_crc(g: &amp;UnitGrid, alive: &amp;[u16]) -&gt; u32</code> Вызовы и конструкции <code>to_vec, sort_unstable, extend_from_slice, to_le_bytes, crc32</code>
- [L707](../../../engine/hots-replay-core/src/unit_grid.rs#L707) <code>fn table() -&gt; Option&lt;RandomTable&gt;</code> Вызовы и конструкции <code>var, unwrap_or_else, to_string, read, from_executable</code>
- [L719](../../../engine/hots-replay-core/src/unit_grid.rs#L719) <code>fn grid_and_list_follow_the_game_frame_by_frame()</code> Replays the sample: every frame&#x27;s grid CRC, handles and list order equal the game&#x27;s, and the final grid state equals the game&#x27;s byte for byte. With the installed executable the relink decisions come from RNG stream 12 (and its state is checked every frame); without it, from the recorded decisions. · Вызовы и конструкции <code>replay</code>
- [L726](../../../engine/hots-replay-core/src/unit_grid.rs#L726) <code>fn whole_grid_capture()</code> Every frame of a whole capture: &#96;GRID_FIXTURE=&lt;grid_fixture.py --frames 1000000 output&gt;&#96;. · Вызовы и конструкции <code>var, expect, replay, read_to_string</code>
- [L732](../../../engine/hots-replay-core/src/unit_grid.rs#L732) <code>fn replay(text: &amp;str) -&gt; usize</code> Вызовы и конструкции <code>table, lines, filter, starts_with, peekable, read_grid</code>
- [L835](../../../engine/hots-replay-core/src/unit_grid.rs#L835) <code>fn full_grid_crc_covers_unused_entries_and_excludes_handle_cache()</code> Вызовы и конструкции <code>subsystem_crc</code>
- [L850](../../../engine/hots-replay-core/src/unit_grid.rs#L850) <code>fn removing_from_the_middle_moves_the_last_entry_and_rewrites_its_handle()</code> Вызовы и конструкции <code>insert_unit, remove_unit</code>
- [L872](../../../engine/hots-replay-core/src/unit_grid.rs#L872) <code>fn relink_moves_chosen_units_to_the_front_in_reverse_walk_order()</code> Вызовы и конструкции <code>from_order, into_iter, relink_with, next, order</code>

## [engine/hots-replay-core/src/unit_move_step.rs](../../../engine/hots-replay-core/src/unit_move_step.rs)

The unit pass&#x27;s movement step (Base98785), call by call from the machine code: &#96;0x996ac0&#96; (called by the unit

Типы и модули <code>MoveStepHost, Places, tests</code>

- [L41](../../../engine/hots-replay-core/src/unit_move_step.rs#L41) <code>fn read_u8(&amp;mut self, at: u64) -&gt; u8;</code>
- [L42](../../../engine/hots-replay-core/src/unit_move_step.rs#L42) <code>fn read_u16(&amp;mut self, at: u64) -&gt; u16;</code>
- [L43](../../../engine/hots-replay-core/src/unit_move_step.rs#L43) <code>fn read_u32(&amp;mut self, at: u64) -&gt; u32;</code>
- [L44](../../../engine/hots-replay-core/src/unit_move_step.rs#L44) <code>fn read_u64(&amp;mut self, at: u64) -&gt; u64;</code>
- [L45](../../../engine/hots-replay-core/src/unit_move_step.rs#L45) <code>fn write_u8(&amp;mut self, at: u64, v: u8);</code>
- [L46](../../../engine/hots-replay-core/src/unit_move_step.rs#L46) <code>fn write_u32(&amp;mut self, at: u64, v: u32);</code>
- [L47](../../../engine/hots-replay-core/src/unit_move_step.rs#L47) <code>fn write_u64(&amp;mut self, at: u64, v: u64);</code>
- [L49](../../../engine/hots-replay-core/src/unit_move_step.rs#L49) <code>fn global(&amp;mut self, rva: u32) -&gt; u64;</code> The address of the image&#x27;s &#96;rva&#96;.
- [L51](../../../engine/hots-replay-core/src/unit_move_step.rs#L51) <code>fn local(&amp;mut self, bytes: u32) -&gt; u64;</code> A zeroed stack buffer of &#96;bytes&#96;.
- [L53](../../../engine/hots-replay-core/src/unit_move_step.rs#L53) <code>fn virtual_call(&amp;mut self, ret: u32, object: u64, offset: u32, args: &amp;[u64]) -&gt; u64;</code> &#96;call [[object] + offset]&#96; returning to &#96;ret&#96;; &#96;rax&#96;.
- [L55](../../../engine/hots-replay-core/src/unit_move_step.rs#L55) <code>fn virtual_jump(&amp;mut self, object: u64, offset: u32);</code> &#96;jmp [[object] + offset]&#96;: a tail jump (no return site in this function).
- [L58](../../../engine/hots-replay-core/src/unit_move_step.rs#L58) <code>fn fb80b60(&amp;mut self, _ret: u32, unit: u64) where Self: Sized,</code> &#96;0xb80b60(unit)&#96; called from &#96;ret&#96; (0: the tail jump &#96;0x996b6e&#96;). · Вызовы и конструкции <code>move_step</code>
- [L64](../../../engine/hots-replay-core/src/unit_move_step.rs#L64) <code>fn fb898f0(&amp;mut self, ret: u32, unit: u64);</code>
- [L66](../../../engine/hots-replay-core/src/unit_move_step.rs#L66) <code>fn f201c400(&amp;mut self, ret: u32, handle: u64, out: u64) -&gt; u64;</code> &#96;0x201c400(&amp;handle, &amp;out)&#96;: the link&#x27;s catalog entry; the address of the result.
- [L67](../../../engine/hots-replay-core/src/unit_move_step.rs#L67) <code>fn fb884e0(&amp;mut self, ret: u32, unit: u64);</code>
- [L69](../../../engine/hots-replay-core/src/unit_move_step.rs#L69) <code>fn f30c740(&amp;mut self, ret: u32, v: u64) -&gt; u32;</code> &#96;0x30c740(&amp;v)&#96;: normalizes &#96;v&#96; in place, returns its length (&#96;crate::engine_math::normalize&#96;).
- [L70](../../../engine/hots-replay-core/src/unit_move_step.rs#L70) <code>fn fb7df50(&amp;mut self, ret: u32, unit: u64) -&gt; bool;</code>
- [L71](../../../engine/hots-replay-core/src/unit_move_step.rs#L71) <code>fn f9961b0(&amp;mut self, ret: u32, unit: u64) -&gt; u8;</code>
- [L73](../../../engine/hots-replay-core/src/unit_move_step.rs#L73) <code>fn fpoint(&amp;mut self, ret: u32, target: u32, out: u64, at: u64);</code> One of &#96;crate::move_target::POINT_GET&#96; &#96;(out, at)&#96;.
- [L75](../../../engine/hots-replay-core/src/unit_move_step.rs#L75) <code>fn f828f80(&amp;mut self, ret: u32, unit: u64) -&gt; u64;</code> &#96;0x828f80(unit)&#96;: the address of its radius.
- [L77](../../../engine/hots-replay-core/src/unit_move_step.rs#L77) <code>fn f9a8450(&amp;mut self, ret: u32, search: u64, point: u64, radius: u32);</code> &#96;0x9a8450(search, &amp;point, radius)&#96;, &#96;0x9a8d40(search, unit)&#96;, &#96;0x9a9bd0(search)&#96;, &#96;0x9a87f0(search)&#96;.
- [L78](../../../engine/hots-replay-core/src/unit_move_step.rs#L78) <code>fn f9a8d40(&amp;mut self, ret: u32, search: u64, unit: u64);</code>
- [L79](../../../engine/hots-replay-core/src/unit_move_step.rs#L79) <code>fn f9a9bd0(&amp;mut self, ret: u32, search: u64);</code>
- [L80](../../../engine/hots-replay-core/src/unit_move_step.rs#L80) <code>fn f9a87f0(&amp;mut self, ret: u32, search: u64);</code>
- [L82](../../../engine/hots-replay-core/src/unit_move_step.rs#L82) <code>fn f9a9170(&amp;mut self, ret: u32, search: u64) -&gt; bool;</code> &#96;0x9a9170(search)&#96;: another unit found.
- [L84](../../../engine/hots-replay-core/src/unit_move_step.rs#L84) <code>fn f9a9e20(&amp;mut self, ret: u32, search: u64) -&gt; u64;</code> &#96;0x9a9e20(search)&#96;: the found unit (0 = none).
- [L86](../../../engine/hots-replay-core/src/unit_move_step.rs#L86) <code>fn f63f2d0(&amp;mut self, ret: u32, at: u64) -&gt; u64;</code> &#96;0x63f2d0(at)&#96;: the unit of a target (0 = none).
- [L88](../../../engine/hots-replay-core/src/unit_move_step.rs#L88) <code>fn f30d980(&amp;mut self, ret: u32, angle: u32) -&gt; i32;</code> &#96;0x30d980(angle)&#96;: the engine sine (&#96;crate::engine_math::sin_binary&#96;).
- [L89](../../../engine/hots-replay-core/src/unit_move_step.rs#L89) <code>fn f992e60(&amp;mut self, ret: u32, unit: u64) -&gt; u64;</code>
- [L91](../../../engine/hots-replay-core/src/unit_move_step.rs#L91) <code>fn f98acf0(&amp;mut self, ret: u32, at: u64, from: u64, to: u64, reach: u32) -&gt; bool;</code> &#96;0x98acf0(at, &amp;from, &amp;to, reach)&#96;.
- [L93](../../../engine/hots-replay-core/src/unit_move_step.rs#L93) <code>fn f201c340(&amp;mut self, ret: u32, handle: u64) -&gt; u32;</code> &#96;0x201c340(&amp;handle)&#96;: the link&#x27;s movement kind.
- [L94](../../../engine/hots-replay-core/src/unit_move_step.rs#L94) <code>fn fb816f0(&amp;mut self, ret: u32, unit: u64);</code>
- [L95](../../../engine/hots-replay-core/src/unit_move_step.rs#L95) <code>fn fb849c0(&amp;mut self, ret: u32, unit: u64);</code>
- [L97](../../../engine/hots-replay-core/src/unit_move_step.rs#L97) <code>fn fb17a60(&amp;mut self, ret: u32, at: u64, out: u64) -&gt; u64;</code> &#96;0xb17a60(at, &amp;out)&#96;: the address of the result.
- [L98](../../../engine/hots-replay-core/src/unit_move_step.rs#L98) <code>fn f980420(&amp;mut self, ret: u32, actor: u64) -&gt; u32;</code>
- [L101](../../../engine/hots-replay-core/src/unit_move_step.rs#L101) <code>fn i8_at&lt;H: MoveStepHost&gt;(h: &amp;mut H, at: u64) -&gt; i8</code> Вызовы и конструкции <code>read_u8</code>
- [L106](../../../engine/hots-replay-core/src/unit_move_step.rs#L106) <code>fn record&lt;H: MoveStepHost&gt;(h: &amp;mut H, unit: u64, at: u64) -&gt; u64</code> The catalog record of the field &#96;[unit + at]&#96;: &#96;[[field &amp; ~0x1f] + 0x70] + (field &amp; 0x1f) * 8&#96;. · Вызовы и конструкции <code>read_u64</code>
- [L113](../../../engine/hots-replay-core/src/unit_move_step.rs#L113) <code>fn type_field&lt;H: MoveStepHost&gt;(h: &amp;mut H, unit: u64) -&gt; u64</code> &#96;+0x18&#96;, or &#96;+0x20&#96; when bit 7 of &#96;+0x39&#96; is set (&#96;movsx; sar 0x3f; and 8&#96;). · Вызовы и конструкции <code>i8_at</code>
- [L122](../../../engine/hots-replay-core/src/unit_move_step.rs#L122) <code>fn entry_id&lt;H: MoveStepHost&gt;(h: &amp;mut H, entry: u64) -&gt; u16</code> &#96;[entry + 0x40]&#96; of a catalog entry pointer, &#96;0xffff&#96; for none (&#96;0xb80c22..0xb80c40&#96;). · Вызовы и конструкции <code>read_u16</code>
- [L131](../../../engine/hots-replay-core/src/unit_move_step.rs#L131) <code>fn read_point&lt;H: MoveStepHost&gt;(h: &amp;mut H, rets: &amp;[u32; 16], out: u64, at: u64)</code> A point read through the table &#96;[0x3366118]&#96; into the zeroed &#96;out&#96; (no call for an index above 15). · Вызовы и конструкции <code>write_u64, global, read_u32, fpoint</code>
- [L140](../../../engine/hots-replay-core/src/unit_move_step.rs#L140) <code>fn scale12(v: i32, by: i32) -&gt; i32</code>
- [L145](../../../engine/hots-replay-core/src/unit_move_step.rs#L145) <code>pub fn actor_value&lt;H: MoveStepHost&gt;(h: &amp;mut H, unit: u64, value: i32)</code> &#96;0x9b4a00(unit, value)&#96;: &#96;0x1abe680(unit+0x210, value)&#96;. · Вызовы и конструкции <code>read_u64, actor_value_set</code>
- [L151](../../../engine/hots-replay-core/src/unit_move_step.rs#L151) <code>pub fn actor_value_set&lt;H: MoveStepHost&gt;(h: &amp;mut H, actor: u64, value: i32)</code> &#96;0x1abe680(actor, value)&#96;: &#96;+0x2f4 = +0x2f0&#96;, &#96;+0x2fc = 0x980420(actor)&#96;, &#96;+0x2f0 = f32(value) / 4096&#96;. · Вызовы и конструкции <code>f980420, read_u32, write_u32, from_bits, to_bits</code>
- [L161](../../../engine/hots-replay-core/src/unit_move_step.rs#L161) <code>fn step_value&lt;H: MoveStepHost&gt;(h: &amp;mut H, ret: u32, unit: u64) -&gt; i32</code> &#96;((i64)[p] &lt;&lt; 8) &gt;&gt; 12&#96; of the &#96;0xb17a60&#96; result (&#96;0x996af2&#96;, &#96;0x996b9f&#96;). · Вызовы и конструкции <code>local, fb17a60, read_u32</code>
- [L169](../../../engine/hots-replay-core/src/unit_move_step.rs#L169) <code>pub fn unit_move_pass&lt;H: MoveStepHost&gt;(h: &amp;mut H, unit: u64)</code> &#96;0x996ac0(unit)&#96;. · Вызовы и конструкции <code>read_u64, fb80b60, step_value, wrapping_add, read_u32, write_u32</code>
- [L230](../../../engine/hots-replay-core/src/unit_move_step.rs#L230) <code>pub fn move_step&lt;H: MoveStepHost&gt;(h: &amp;mut H, unit: u64)</code> &#96;0xb80b60(unit)&#96;. · Вызовы и конструкции <code>fb898f0, i8_at, read_u8, read_u64, write_u8, record</code>
- [L352](../../../engine/hots-replay-core/src/unit_move_step.rs#L352) <code>fn scale_velocity&lt;H: MoveStepHost&gt;(h: &amp;mut H, unit: u64, by: i32)</code> &#96;+0x74 = +0x74 · by &gt;&gt; 12&#96;, &#96;+0x78&#96; the same (the velocity is normalized by then). · Вызовы и конструкции <code>read_u32, write_u32, scale12</code>
- [L361](../../../engine/hots-replay-core/src/unit_move_step.rs#L361) <code>fn push_apart&lt;H: MoveStepHost&gt;(h: &amp;mut H, unit: u64, limit: i32, step: i32) -&gt; bool</code> &#96;0xb80de5..0xb81525&#96;: the pass over the units around; true when it stored the velocity and returned (&#96;0xb815b1&#96;). · Вызовы и конструкции <code>local, read_point, f828f80, read_u32, wrapping_add, f9a8450</code>
- [L415](../../../engine/hots-replay-core/src/unit_move_step.rs#L415) <code>fn push_from&lt;H: MoveStepHost&gt;( h: &amp;mut H, unit: u64, other: u64, places: Places, own_mask: u32, kinds: u32, limit: i32, step: i32, ) -&gt; bool</code> One found unit of [&#96;push_apart&#96;] (&#96;0xb8107a..0xb81502&#96;); true at &#96;0xb815b1&#96; with the new velocity in &#96;places.vector&#96;. · Вызовы и конструкции <code>read_u8, i8_at, type_field, record, read_u32, read_u64</code>
- [L533](../../../engine/hots-replay-core/src/unit_move_step.rs#L533) <code>fn body_radius&lt;H: MoveStepHost&gt;(h: &amp;mut H, unit: u64) -&gt; i32</code> &#96;[type + 0x5d8]&#96; of the unit&#x27;s type (&#96;+0x18&#96;/&#96;+0x20&#96; by bit 7 of &#96;+0x39&#96;), 0 when &#96;+0x39 &amp; 6&#96;. · Вызовы и конструкции <code>read_u8, type_field, read_u64, read_u32</code>
- [L544](../../../engine/hots-replay-core/src/unit_move_step.rs#L544) <code>fn facing_vector&lt;H: MoveStepHost&gt;(h: &amp;mut H, facing: u32, rets: [u32; 2]) -&gt; (i32, i32)</code> &#96;0xb812b4..0xb812fc&#96;: &#96;(&#124;sin(f &lt;&lt; 17)&#124; &gt;&gt; 18, &#124;sin((f − 0x2000) &lt;&lt; 17)&#124; &gt;&gt; 18)&#96;, each with the sign of its angle word (&#96;sar 0x12; xor s; sub s&#96; with &#96;s = angle &gt;&gt; 31&#96;). · Вызовы и конструкции <code>f30d980, wrapping_sub, wrapping_add</code>
- [L579](../../../engine/hots-replay-core/src/unit_move_step.rs#L579) <code>fn Moves::has(&amp;self, site: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L582](../../../engine/hots-replay-core/src/unit_move_step.rs#L582) <code>fn Moves::next(&amp;self) -&gt; Option&lt;(u32, u32)&gt;</code> Вызовы и конструкции <code>copied</code>
- [L585](../../../engine/hots-replay-core/src/unit_move_step.rs#L585) <code>fn Moves::get(&amp;self, at: u64, n: u64) -&gt; u64</code> Вызовы и конструкции <code>unwrap_or, sum</code>
- [L588](../../../engine/hots-replay-core/src/unit_move_step.rs#L588) <code>fn Moves::put(&amp;mut self, at: u64, n: u64, v: u64)</code> Вызовы и конструкции <code>insert</code>
- [L594](../../../engine/hots-replay-core/src/unit_move_step.rs#L594) <code>fn Moves::new(run: &amp;Run) -&gt; Self</code> Вызовы и конструкции <code>put, has</code>
- [L633](../../../engine/hots-replay-core/src/unit_move_step.rs#L633) <code>fn Moves::read_u8(&amp;mut self, at: u64) -&gt; u8</code>
- [L636](../../../engine/hots-replay-core/src/unit_move_step.rs#L636) <code>fn Moves::read_u16(&amp;mut self, at: u64) -&gt; u16</code>
- [L639](../../../engine/hots-replay-core/src/unit_move_step.rs#L639) <code>fn Moves::read_u32(&amp;mut self, at: u64) -&gt; u32</code>
- [L642](../../../engine/hots-replay-core/src/unit_move_step.rs#L642) <code>fn Moves::read_u64(&amp;mut self, at: u64) -&gt; u64</code>
- [L645](../../../engine/hots-replay-core/src/unit_move_step.rs#L645) <code>fn Moves::write_u8(&amp;mut self, at: u64, v: u8)</code> Вызовы и конструкции <code>put</code>
- [L648](../../../engine/hots-replay-core/src/unit_move_step.rs#L648) <code>fn Moves::write_u32(&amp;mut self, at: u64, v: u32)</code> Вызовы и конструкции <code>put</code>
- [L651](../../../engine/hots-replay-core/src/unit_move_step.rs#L651) <code>fn Moves::write_u64(&amp;mut self, at: u64, v: u64)</code> Вызовы и конструкции <code>put</code>
- [L654](../../../engine/hots-replay-core/src/unit_move_step.rs#L654) <code>fn Moves::global(&amp;mut self, rva: u32) -&gt; u64</code>
- [L657](../../../engine/hots-replay-core/src/unit_move_step.rs#L657) <code>fn Moves::local(&amp;mut self, bytes: u32) -&gt; u64</code>
- [L661](../../../engine/hots-replay-core/src/unit_move_step.rs#L661) <code>fn Moves::virtual_call(&amp;mut self, ret: u32, _: u64, offset: u32, _: &amp;[u64]) -&gt; u64</code> Вызовы и конструкции <code>virtual_call, next, is_some_and</code>
- [L670](../../../engine/hots-replay-core/src/unit_move_step.rs#L670) <code>fn Moves::virtual_jump(&amp;mut self, _: u64, _: u32)</code>
- [L671](../../../engine/hots-replay-core/src/unit_move_step.rs#L671) <code>fn Moves::fb80b60(&amp;mut self, ret: u32, unit: u64)</code> Вызовы и конструкции <code>next_is, call, move_step</code>
- [L678](../../../engine/hots-replay-core/src/unit_move_step.rs#L678) <code>fn Moves::fb898f0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L681](../../../engine/hots-replay-core/src/unit_move_step.rs#L681) <code>fn Moves::f201c400(&amp;mut self, ret: u32, _: u64, out: u64) -&gt; u64</code> Вызовы и конструкции <code>call, put</code>
- [L686](../../../engine/hots-replay-core/src/unit_move_step.rs#L686) <code>fn Moves::fb884e0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L689](../../../engine/hots-replay-core/src/unit_move_step.rs#L689) <code>fn Moves::f30c740(&amp;mut self, ret: u32, v: u64) -&gt; u32</code> Вызовы и конструкции <code>call, normalize, put</code>
- [L697](../../../engine/hots-replay-core/src/unit_move_step.rs#L697) <code>fn Moves::fb7df50(&amp;mut self, ret: u32, _: u64) -&gt; bool</code> Вызовы и конструкции <code>call, next, is_some_and, contains</code>
- [L702](../../../engine/hots-replay-core/src/unit_move_step.rs#L702) <code>fn Moves::f9961b0(&amp;mut self, ret: u32, _: u64) -&gt; u8</code> Вызовы и конструкции <code>call</code>
- [L706](../../../engine/hots-replay-core/src/unit_move_step.rs#L706) <code>fn Moves::fpoint(&amp;mut self, ret: u32, target: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L709](../../../engine/hots-replay-core/src/unit_move_step.rs#L709) <code>fn Moves::f828f80(&amp;mut self, ret: u32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L713](../../../engine/hots-replay-core/src/unit_move_step.rs#L713) <code>fn Moves::f9a8450(&amp;mut self, ret: u32, _: u64, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L716](../../../engine/hots-replay-core/src/unit_move_step.rs#L716) <code>fn Moves::f9a8d40(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L719](../../../engine/hots-replay-core/src/unit_move_step.rs#L719) <code>fn Moves::f9a9bd0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L722](../../../engine/hots-replay-core/src/unit_move_step.rs#L722) <code>fn Moves::f9a87f0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L725](../../../engine/hots-replay-core/src/unit_move_step.rs#L725) <code>fn Moves::f9a9170(&amp;mut self, ret: u32, _: u64) -&gt; bool</code> Вызовы и конструкции <code>call</code>
- [L729](../../../engine/hots-replay-core/src/unit_move_step.rs#L729) <code>fn Moves::f9a9e20(&amp;mut self, ret: u32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L733](../../../engine/hots-replay-core/src/unit_move_step.rs#L733) <code>fn Moves::f63f2d0(&amp;mut self, ret: u32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L737](../../../engine/hots-replay-core/src/unit_move_step.rs#L737) <code>fn Moves::f30d980(&amp;mut self, ret: u32, _: u32) -&gt; i32</code> Вызовы и конструкции <code>call</code>
- [L741](../../../engine/hots-replay-core/src/unit_move_step.rs#L741) <code>fn Moves::f992e60(&amp;mut self, ret: u32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L745](../../../engine/hots-replay-core/src/unit_move_step.rs#L745) <code>fn Moves::f98acf0(&amp;mut self, ret: u32, _: u64, _: u64, _: u64, _: u32) -&gt; bool</code> Вызовы и конструкции <code>call</code>
- [L749](../../../engine/hots-replay-core/src/unit_move_step.rs#L749) <code>fn Moves::f201c340(&amp;mut self, ret: u32, _: u64) -&gt; u32</code> Вызовы и конструкции <code>call, next, contains</code>
- [L760](../../../engine/hots-replay-core/src/unit_move_step.rs#L760) <code>fn Moves::fb816f0(&amp;mut self, _: u32, _: u64)</code> &#96;0xb816f0&#96; runs inside this page and is modelled (not call by call) in &#96;engine_mover.rs&#96;: its own calls (sites in [&#96;GROUND_MOVER&#96;]) are taken from the trace. · Вызовы и конструкции <code>next, filter, contains, call</code>
- [L765](../../../engine/hots-replay-core/src/unit_move_step.rs#L765) <code>fn Moves::fb849c0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L768](../../../engine/hots-replay-core/src/unit_move_step.rs#L768) <code>fn Moves::fb17a60(&amp;mut self, ret: u32, _: u64, out: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L772](../../../engine/hots-replay-core/src/unit_move_step.rs#L772) <code>fn Moves::f980420(&amp;mut self, ret: u32, _: u64) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L778](../../../engine/hots-replay-core/src/unit_move_step.rs#L778) <code>pub(crate) fn check_unit_move_pass(run: &amp;Run)</code> Вызовы и конструкции <code>unit_move_pass, check</code>
- [L784](../../../engine/hots-replay-core/src/unit_move_step.rs#L784) <code>pub(crate) fn check_move_step(run: &amp;Run)</code> Вызовы и конструкции <code>call_list, first, move_step, check</code>
- [L797](../../../engine/hots-replay-core/src/unit_move_step.rs#L797) <code>fn move_steps_in_the_trace_format()</code> Вызовы и конструкции <code>check_unit_move_pass, parse, check_move_step</code>
- [L822](../../../engine/hots-replay-core/src/unit_move_step.rs#L822) <code>fn push_from_moves_away_from_a_close_unit()</code> One found unit of the push pass on made-up values: own point (0x1000, 0), the other unit&#x27;s at the origin (table index past 15: no point read, the zeroed point stays), radii 0x1000 each, step 0x20: the new velocity points away from the other unit, &#96;(0x20, 0)&#96;, and state 1 (&lt; 4) stores it. · Вызовы и конструкции <code>parse, put, push_from</code>

## [engine/hots-replay-core/src/unit_object_1c8.rs](../../../engine/hots-replay-core/src/unit_object_1c8.rs)

The unit&#x27;s object &#96;+0x1c8&#96; (Base98785): &#96;0xb7e790(unit, &amp;instance, link)&#96; ([&#96;object_start&#96;]), called by

Типы и модули <code>ObjectHost, Piece, Append, tests</code>

- [L53](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L53) <code>fn read_u8(&amp;mut self, at: u64) -&gt; u8;</code>
- [L54](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L54) <code>fn read_u16(&amp;mut self, at: u64) -&gt; u16;</code>
- [L55](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L55) <code>fn read_u32(&amp;mut self, at: u64) -&gt; u32;</code>
- [L56](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L56) <code>fn read_u64(&amp;mut self, at: u64) -&gt; u64;</code>
- [L57](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L57) <code>fn write_u8(&amp;mut self, at: u64, value: u8);</code>
- [L58](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L58) <code>fn write_u16(&amp;mut self, at: u64, value: u16);</code>
- [L59](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L59) <code>fn write_u32(&amp;mut self, at: u64, value: u32);</code>
- [L60](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L60) <code>fn write_u64(&amp;mut self, at: u64, value: u64);</code>
- [L62](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L62) <code>fn global(&amp;mut self, rva: u32) -&gt; u64;</code> The address of the image&#x27;s global at &#96;rva&#96;.
- [L64](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L64) <code>fn local(&amp;mut self, bytes: u32) -&gt; u64;</code> A local of the engine function (stack memory) of &#96;bytes&#96;: its address.
- [L66](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L66) <code>fn virtual_call(&amp;mut self, ret: u32, object: u64, offset: u32, args: &amp;[u64]) -&gt; u64;</code> A virtual call &#96;[[object] + offset](object, args..)&#96;. The object&#x27;s &#96;+0&#96; is [&#96;object_begin&#96;].
- [L68](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L68) <code>fn fpoint(&amp;mut self, ret: u32, target: u32, a: u64, b: u64);</code> A table point function &#96;target(a, b)&#96; ([&#96;POINT_GET&#96;]).
- [L72](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L72) <code>fn f201a3a0(&amp;mut self, ret: u32, at: u64, out: u64);</code> The log: &#96;0x201a3a0(at, &amp;out)&#96; (an id), &#96;0x2f7bf0(log, kind, 3, arg, s)&#96;, &#96;0x2f8330(log)&#96;, &#96;0x2f7c20(log)&#96;, &#96;0xb77f60(s, &amp;piece)&#96;; the texts &#96;0x280b70(s, 0x80, 1)&#96;, &#96;0x2819e0(s, &amp;piece)&#96;, &#96;0x5e4ed0(s, &amp;id)&#96;, &#96;0x2f7fe0(log, &amp;view)&#96;, &#96;0x280220(p, 0)&#96;.
- [L73](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L73) <code>fn f2f7bf0(&amp;mut self, ret: u32, log: u64, kind: u64, n: u32, arg: u64, s: u64);</code>
- [L74](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L74) <code>fn f2f8330(&amp;mut self, ret: u32, log: u64);</code>
- [L75](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L75) <code>fn f2f7c20(&amp;mut self, ret: u32, log: u64);</code>
- [L76](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L76) <code>fn fb77f60(&amp;mut self, ret: u32, s: u64, piece: u64) -&gt; u64;</code>
- [L77](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L77) <code>fn f280b70(&amp;mut self, ret: u32, s: u64, size: u32, n: u32);</code>
- [L78](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L78) <code>fn f2819e0(&amp;mut self, ret: u32, s: u64, piece: u64);</code>
- [L79](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L79) <code>fn f5e4ed0(&amp;mut self, ret: u32, s: u64, id: u64);</code>
- [L80](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L80) <code>fn f2f7fe0(&amp;mut self, ret: u32, log: u64, view: u64);</code>
- [L81](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L81) <code>fn f280220(&amp;mut self, ret: u32, p: u64, n: u32);</code>
- [L83](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L83) <code>fn f201f580(&amp;mut self, ret: u32, at: u64) -&gt; u32;</code> &#96;0x201f580(at)&#96;, &#96;0x5e54b0(at)&#96;: the catalog ids compared.
- [L84](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L84) <code>fn f5e54b0(&amp;mut self, ret: u32, at: u64) -&gt; u32;</code>
- [L86](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L86) <code>fn f63f900(&amp;mut self, ret: u32, at: u64) -&gt; u8;</code> &#96;0x63f900(at)&#96;: a flag of the instance&#x27;s &#96;+0x50 + 0x238&#96;.
- [L89](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L89) <code>fn fb3b780(&amp;mut self, ret: u32, object: u64);</code> &#96;0xb3b780(object)&#96;: the object&#x27;s end; &#96;0xb3de10(object, at, &amp;flag)&#96;; &#96;0xb3d740(at, &amp;flag)&#96;: a new object; &#96;0xb3dcd0(object)&#96;: its check.
- [L90](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L90) <code>fn fb3de10(&amp;mut self, ret: u32, object: u64, at: u64, flag: u64);</code>
- [L91](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L91) <code>fn fb3d740(&amp;mut self, ret: u32, at: u64, flag: u64) -&gt; u64;</code>
- [L92](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L92) <code>fn fb3dcd0(&amp;mut self, ret: u32, object: u64) -&gt; bool;</code>
- [L94](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L94) <code>fn fb87ef0(&amp;mut self, ret: u32, unit: u64, link: u64) -&gt; u64;</code> &#96;0xb87ef0(unit, link)&#96;: the link&#x27;s mover.
- [L96](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L96) <code>fn f9b9870(&amp;mut self, ret: u32, unit: u64, on: u8);</code> &#96;0x9b9870(unit, on)&#96;.
- [L98](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L98) <code>fn f30c740(&amp;mut self, ret: u32, v: u64);</code> &#96;0x30c740(&amp;v)&#96;: normalize in place.
- [L100](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L100) <code>fn fb3ca40(&amp;mut self, _ret: u32, object: u64) -&gt; bool where Self: Sized,</code> &#96;0xb3ca40(object)&#96;: [&#96;object_launch&#96;]. · Вызовы и конструкции <code>object_launch</code>
- [L107](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L107) <code>fn f993040(&amp;mut self, ret: u32) -&gt; u64;</code> &#96;0x993040()&#96;: the current unit; &#96;0x994ea0()&#96;; &#96;0x999160(unit)&#96;: the unit update ([&#96;crate::unit_update&#96;]).
- [L108](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L108) <code>fn f994ea0(&amp;mut self, ret: u32) -&gt; bool;</code>
- [L109](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L109) <code>fn f999160(&amp;mut self, ret: u32, unit: u64);</code>
- [L111](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L111) <code>fn f9b3010(&amp;mut self, ret: u32, at: u64);</code> &#96;0x9b3010(at)&#96;, &#96;0xb22730(at, &amp;v)&#96;.
- [L112](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L112) <code>fn fb22730(&amp;mut self, ret: u32, at: u64, v: u64);</code>
- [L114](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L114) <code>fn f828fd0(&amp;mut self, ret: u32, instance: u64, at: u64) -&gt; u64;</code> &#96;0x828fd0(instance, at)&#96;, &#96;0x8297f0(kind)&#96;, &#96;0xa23e80(x, n)&#96;: the made object.
- [L115](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L115) <code>fn f8297f0(&amp;mut self, ret: u32, kind: u32) -&gt; u32;</code>
- [L116](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L116) <code>fn fa23e80(&amp;mut self, ret: u32, x: u64, n: u32) -&gt; u64;</code>
- [L119](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L119) <code>fn fa20a50(&amp;mut self, ret: u32, instance: u64, out: u64, at: u64) -&gt; u64;</code> &#96;0xa20a50(instance, &amp;out, at)&#96;, &#96;0x828a40(instance, &amp;out, at)&#96;: the instance&#x27;s points and targets; the address of the result.
- [L120](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L120) <code>fn f828a40(&amp;mut self, ret: u32, instance: u64, out: u64, at: u64) -&gt; u64;</code>
- [L122](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L122) <code>fn f980a50(&amp;mut self, ret: u32, p: u64, at: u64, q: u64, v: u64, n: u64);</code> &#96;0x980a50(&amp;p, at, &amp;p, &amp;v, &amp;n)&#96;, &#96;0x998810(unit, &amp;point)&#96;, &#96;0x998a60(unit, &amp;facing)&#96;.
- [L123](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L123) <code>fn f998810(&amp;mut self, ret: u32, unit: u64, point: u64);</code>
- [L124](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L124) <code>fn f998a60(&amp;mut self, ret: u32, unit: u64, at: u64);</code>
- [L126](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L126) <code>fn fb3b9c0(&amp;mut self, ret: u32, out: u64, at: u64, unit: u64, instance_at: u64, target: u64);</code> &#96;0xb3b9c0(&amp;out, at, unit, &amp;instance, &amp;target)&#96;.
- [L128](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L128) <code>fn f16046d0(&amp;mut self, ret: u32, object: u64);</code> &#96;0x16046d0(object)&#96;: the release at 0.
- [L130](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L130) <code>fn fb3d7d0(&amp;mut self, ret: u32, object: u64);</code> &#96;0xb3d7d0(object)&#96;.
- [L134](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L134) <code>fn f6474b0(&amp;mut self, ret: u32, dst: u64, src: u64);</code> The target calls: &#96;0x6474b0(dst, src)&#96;, &#96;0x645c50(dst, src)&#96; (handle copies), &#96;0x63d5c0(at)&#96;, &#96;0x63f3b0(target, b, 0)&#96;, &#96;0x63dc00(target, &amp;out)&#96;, &#96;0x63e130(target, &amp;out)&#96;, &#96;0x68fef0(target, &amp;point)&#96;, &#96;0x63f2d0(target)&#96; (its unit).
- [L135](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L135) <code>fn f645c50(&amp;mut self, ret: u32, dst: u64, src: u64);</code>
- [L136](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L136) <code>fn f63d5c0(&amp;mut self, ret: u32, at: u64) -&gt; u8;</code>
- [L137](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L137) <code>fn f63f3b0(&amp;mut self, ret: u32, target: u64, b: u8, n: u32);</code>
- [L138](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L138) <code>fn f63dc00(&amp;mut self, ret: u32, target: u64, out: u64) -&gt; u64;</code>
- [L139](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L139) <code>fn f63e130(&amp;mut self, ret: u32, target: u64, out: u64) -&gt; u64;</code>
- [L140](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L140) <code>fn f68fef0(&amp;mut self, ret: u32, target: u64, point: u64);</code>
- [L141](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L141) <code>fn f63f2d0(&amp;mut self, ret: u32, target: u64) -&gt; u64;</code>
- [L143](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L143) <code>fn f993c20(&amp;mut self, ret: u32, unit: u64, out: u64) -&gt; u64;</code> &#96;0x993c20(unit, &amp;out)&#96;: the unit&#x27;s height; the address of the result.
- [L145](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L145) <code>fn fa22400(&amp;mut self, ret: u32, instance: u64, at: u64, target: u64);</code> &#96;0xa22400(instance, at, target)&#96;, &#96;0xa22360(instance, target)&#96;, &#96;0xa222f0(instance)&#96;.
- [L146](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L146) <code>fn fa22360(&amp;mut self, ret: u32, instance: u64, target: u64);</code>
- [L147](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L147) <code>fn fa222f0(&amp;mut self, ret: u32, instance: u64);</code>
- [L149](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L149) <code>fn f2e7f80(&amp;mut self, ret: u32, out: u64, v: u64);</code> &#96;0x2e7f80(&amp;out, &amp;v)&#96;: the facing of a way.
- [L151](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L151) <code>fn f9961d0(&amp;mut self, ret: u32, unit: u64, x: u64);</code> &#96;0x9961d0(unit, x)&#96;, &#96;0xb7c870(unit)&#96;, &#96;0x9b2ea0(at)&#96;, &#96;0x978080()&#96;, &#96;0xc57280(unit, target)&#96;.
- [L152](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L152) <code>fn fb7c870(&amp;mut self, ret: u32, unit: u64) -&gt; u8;</code>
- [L153](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L153) <code>fn f9b2ea0(&amp;mut self, ret: u32, at: u64);</code>
- [L154](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L154) <code>fn f978080(&amp;mut self, ret: u32) -&gt; u32;</code>
- [L155](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L155) <code>fn fc57280(&amp;mut self, ret: u32, unit: u64, target: u64) -&gt; bool;</code>
- [L157](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L157) <code>fn fb7ff30(&amp;mut self, ret: u32, unit: u64, target: u64, a: u32, b: u32, c: u32, flags: u32) -&gt; u8;</code> &#96;0xb7ff30(unit, target, a, b, c, flags)&#96; ([&#96;crate::move_target::unit_target&#96;]).
- [L159](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L159) <code>fn fb3b280(&amp;mut self, ret: u32, object: u64);</code> &#96;0xb3b280(object)&#96;.
- [L163](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L163) <code>pub fn record&lt;H: ObjectHost&gt;(h: &amp;mut H, at: u64) -&gt; u64</code> The record of a catalog handle at &#96;at&#96;. · Вызовы и конструкции <code>read_u64</code>
- [L170](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L170) <code>fn release&lt;H: ObjectHost&gt;(h: &amp;mut H, handle: u64, ret: u32)</code> A held handle let go: &#96;[object + 0x78] -= 0x100&#96;, at 0 &#96;0x16046d0(object)&#96;. · Вызовы и конструкции <code>read_u32, wrapping_sub, write_u32, f16046d0</code>
- [L183](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L183) <code>fn copy_target&lt;H: ObjectHost&gt;(h: &amp;mut H, dst: u64, src: u64, ret: u32)</code> The 0x28-byte target &#96;dst = src&#96;: id, the handle &#96;+8&#96; (&#96;0x6474b0&#96;), &#96;+0x20&#96; u16, &#96;+0x22&#96; u8. · Вызовы и конструкции <code>read_u32, write_u32, f6474b0, read_u16, write_u16, read_u8</code>
- [L194](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L194) <code>fn name_piece&lt;H: ObjectHost&gt;(h: &amp;mut H, object: u64, piece: u64)</code> The name text of a catalog object (&#96;+0x30 + 0x18&#96;, else &#96;0x2f2f7d0&#96;) as a piece &#96;{ptr, len}&#96; at &#96;piece&#96;. · Вызовы и конструкции <code>read_u64, global, read_u32, write_u64</code>
- [L221](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L221) <code>fn append&lt;H: ObjectHost&gt;(h: &amp;mut H, log: u64, what: Piece, a: &amp;Append) -&gt; bool</code> The log &#96;log&#96; (&#96;+0x1c&#96; off, &#96;+0x1d&#96; through a text, else straight into &#96;[+8]&#96;) gets &#96;what&#96;. False when off. · Вызовы и конструкции <code>read_u8, Text, global, write_u64, f2819e0, f5e4ed0</code>
- [L258](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L258) <code>fn log_start&lt;H: ObjectHost&gt;(h: &amp;mut H, unit: u64, rbp: u64, rsp: u64, rets: [u32; 4])</code> The log line&#x27;s start: the unit&#x27;s id (&#96;0x201a3a0&#96; of &#96;+0x18&#96;, &#96;+0x20&#96; with &#96;+0x39 &amp; 0x20&#96;) into &#96;id&#96;, the text &#96;rbp - 0x70&#96;, the log &#96;rbp + 0x18&#96; (&#96;0x2f7bf0&#96;, &#96;0x2f8330&#96;). · Вызовы и конструкции <code>read_u8, f201a3a0, f280b70, write_u64, let, global</code>
- [L269](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L269) <code>fn log_end&lt;H: ObjectHost&gt;(h: &amp;mut H, rbp: u64, rets: [u32; 2])</code> The log line&#x27;s end: &#96;0x2f7c20&#96; and the text&#x27;s heap freed. · Вызовы и конструкции <code>f2f7c20, read_u32, read_u64, f280220</code>
- [L284](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L284) <code>pub fn object_start&lt;H: ObjectHost&gt;(h: &amp;mut H, unit: u64, instance_at: u64, link: u64) -&gt; u8</code> &#96;0xb7e790(unit, &amp;instance, link)&#96;: with the unit&#x27;s &#96;+0x39 &amp; 6&#96; a log line (the instance&#x27;s and the link&#x27;s names, the unit&#x27;s id). Nothing (with &#96;link&#96;) while &#96;+0x3d &amp; 0x40&#96;. The object &#96;+0x1c8&#96;: one whose catalog id differs from the instance&#x27;s &#96;+0x1a0&#96; ends (&#96;0xb3b780&#96;), one that matches is renewed (&#96;0xb3de10&#96;); none, a new one (&#96; · Вызовы и конструкции <code>local, read_u8, read_u64, name_piece, global, write_u64</code>
- [L437](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L437) <code>pub fn object_launch&lt;H: ObjectHost&gt;(h: &amp;mut H, o: u64) -&gt; bool</code> &#96;0xb3ca40(object)&#96;: false with &#96;+0x50 &amp; 1&#96; or no catalog handle (&#96;0x9b3010(+0x58)&#96; before the latter). With the catalog&#x27;s &#96;+0x130&#96; bit 1 &#96;0xb22730(+0xd8, instance&#x27;s +0x50 +0x124)&#96;. A made object (&#96;0x828fd0&#96;, &#96;0x8297f0&#96;, &#96;0xa23e80&#96;) by the record&#x27;s kind ([&#96;LAUNCH_KINDS&#96;]); when it is not the unit, or the record&#x27;s &#96;+0xe0..+0xe8&#96; v · Вызовы и конструкции <code>read_u8, f9b3010, read_u64, local, read_u32, write_u32</code>
- [L524](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L524) <code>pub fn object_begin&lt;H: ObjectHost&gt;(h: &amp;mut H, o: u64, target: u64) -&gt; u32</code> &#96;0xb3cda0(object, target)&#96;: 1 without a catalog handle. The target into &#96;+0x60&#96;; &#96;+0x50 &#124;= 0x10&#96;, &#96;+0xdc..+0xec&#96; cleared; the instance&#x27;s target of the record&#x27;s &#96;+0x10&#96; (&#96;0x828a40&#96;) held; a copy of &#96;target&#96; (&#96;0x63f3b0&#96; with &#96;0x63d5c0&#96; of the instance&#x27;s &#96;+0x50 + 0x238&#96;). The unit&#x27;s mover (&#96;+0x1d0&#96;): its virtual &#96;+8&#96;; with &#96;+0x50 &amp; · Вызовы и конструкции <code>local, write_u32, read_u64, copy_target, read_u32, write_u64</code>
- [L735](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L735) <code>fn begin_end&lt;H: ObjectHost&gt;(h: &amp;mut H, rsp: u64, rbp: u64, result: u32) -&gt; u32</code> [&#96;object_begin&#96;]&#x27;s end: the copy&#x27;s handle and the held target&#x27;s let go. · Вызовы и конструкции <code>read_u64, release</code>
- [L769](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L769) <code>pub fn Objects::new(run: &amp;Run) -&gt; Self</code> Вызовы и конструкции <code>put</code>
- [L781](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L781) <code>fn Objects::next(&amp;self) -&gt; Option&lt;(u32, u32)&gt;</code> Вызовы и конструкции <code>copied</code>
- [L784](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L784) <code>fn Objects::get(&amp;self, at: u64, n: u64) -&gt; u64</code> Вызовы и конструкции <code>unwrap_or, sum</code>
- [L787](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L787) <code>fn Objects::put(&amp;mut self, at: u64, n: u64, v: u64)</code> Вызовы и конструкции <code>insert</code>
- [L795](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L795) <code>fn Objects::read_u8(&amp;mut self, at: u64) -&gt; u8</code> Вызовы и конструкции <code>read_u32</code>
- [L798](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L798) <code>fn Objects::read_u16(&amp;mut self, at: u64) -&gt; u16</code> Вызовы и конструкции <code>read_u32</code>
- [L804](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L804) <code>fn Objects::read_u32(&amp;mut self, at: u64) -&gt; u32</code> Вызовы и конструкции <code>next_is</code>
- [L814](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L814) <code>fn Objects::read_u64(&amp;mut self, at: u64) -&gt; u64</code>
- [L817](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L817) <code>fn Objects::write_u8(&amp;mut self, at: u64, v: u8)</code> Вызовы и конструкции <code>put</code>
- [L820](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L820) <code>fn Objects::write_u16(&amp;mut self, at: u64, v: u16)</code> Вызовы и конструкции <code>put</code>
- [L823](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L823) <code>fn Objects::write_u32(&amp;mut self, at: u64, v: u32)</code> Вызовы и конструкции <code>put</code>
- [L826](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L826) <code>fn Objects::write_u64(&amp;mut self, at: u64, v: u64)</code> Вызовы и конструкции <code>put</code>
- [L829](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L829) <code>fn Objects::global(&amp;mut self, rva: u32) -&gt; u64</code>
- [L832](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L832) <code>fn Objects::local(&amp;mut self, bytes: u32) -&gt; u64</code>
- [L836](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L836) <code>fn Objects::virtual_call(&amp;mut self, ret: u32, object: u64, offset: u32, args: &amp;[u64]) -&gt; u64</code> Вызовы и конструкции <code>object_begin, next_is, virtual_call</code>
- [L846](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L846) <code>fn Objects::fpoint(&amp;mut self, ret: u32, target: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L849](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L849) <code>fn Objects::f201a3a0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L852](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L852) <code>fn Objects::f2f7bf0(&amp;mut self, ret: u32, _: u64, _: u64, _: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L855](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L855) <code>fn Objects::f2f8330(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L858](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L858) <code>fn Objects::f2f7c20(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L861](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L861) <code>fn Objects::fb77f60(&amp;mut self, ret: u32, s: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L865](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L865) <code>fn Objects::f280b70(&amp;mut self, ret: u32, _: u64, _: u32, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L868](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L868) <code>fn Objects::f2819e0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L871](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L871) <code>fn Objects::f5e4ed0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L874](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L874) <code>fn Objects::f2f7fe0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L877](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L877) <code>fn Objects::f280220(&amp;mut self, ret: u32, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L880](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L880) <code>fn Objects::f201f580(&amp;mut self, ret: u32, _: u64) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L884](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L884) <code>fn Objects::f5e54b0(&amp;mut self, ret: u32, _: u64) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L888](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L888) <code>fn Objects::f63f900(&amp;mut self, ret: u32, _: u64) -&gt; u8</code> Вызовы и конструкции <code>call</code>
- [L892](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L892) <code>fn Objects::fb3b780(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L895](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L895) <code>fn Objects::fb3de10(&amp;mut self, ret: u32, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L898](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L898) <code>fn Objects::fb3d740(&amp;mut self, ret: u32, _: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L902](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L902) <code>fn Objects::fb3dcd0(&amp;mut self, ret: u32, _: u64) -&gt; bool</code> Вызовы и конструкции <code>call</code>
- [L906](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L906) <code>fn Objects::fb87ef0(&amp;mut self, ret: u32, _: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L910](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L910) <code>fn Objects::f9b9870(&amp;mut self, ret: u32, _: u64, _: u8)</code> Вызовы и конструкции <code>call</code>
- [L913](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L913) <code>fn Objects::f30c740(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L916](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L916) <code>fn Objects::fb3ca40(&amp;mut self, ret: u32, _: u64) -&gt; bool</code> Вызовы и конструкции <code>call</code>
- [L920](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L920) <code>fn Objects::f993040(&amp;mut self, ret: u32) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L924](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L924) <code>fn Objects::f994ea0(&amp;mut self, ret: u32) -&gt; bool</code> Вызовы и конструкции <code>call, next, is_some_and</code>
- [L928](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L928) <code>fn Objects::f999160(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L931](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L931) <code>fn Objects::f9b3010(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L934](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L934) <code>fn Objects::fb22730(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L937](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L937) <code>fn Objects::f828fd0(&amp;mut self, ret: u32, _: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, next, is_some_and</code>
- [L941](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L941) <code>fn Objects::f8297f0(&amp;mut self, ret: u32, _: u32) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L945](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L945) <code>fn Objects::fa23e80(&amp;mut self, ret: u32, _: u64, _: u32) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L949](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L949) <code>fn Objects::fa20a50(&amp;mut self, ret: u32, _: u64, out: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L953](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L953) <code>fn Objects::f828a40(&amp;mut self, ret: u32, _: u64, out: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, put</code>
- [L959](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L959) <code>fn Objects::f980a50(&amp;mut self, ret: u32, _: u64, _: u64, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L962](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L962) <code>fn Objects::f998810(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L965](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L965) <code>fn Objects::f998a60(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L968](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L968) <code>fn Objects::fb3b9c0(&amp;mut self, ret: u32, _: u64, _: u64, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L971](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L971) <code>fn Objects::f16046d0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L974](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L974) <code>fn Objects::fb3d7d0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L977](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L977) <code>fn Objects::f6474b0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L980](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L980) <code>fn Objects::f645c50(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L983](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L983) <code>fn Objects::f63d5c0(&amp;mut self, ret: u32, _: u64) -&gt; u8</code> Вызовы и конструкции <code>call</code>
- [L987](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L987) <code>fn Objects::f63f3b0(&amp;mut self, ret: u32, _: u64, _: u8, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L990](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L990) <code>fn Objects::f63dc00(&amp;mut self, ret: u32, _: u64, out: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L994](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L994) <code>fn Objects::f63e130(&amp;mut self, ret: u32, _: u64, out: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L998](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L998) <code>fn Objects::f68fef0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1001](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1001) <code>fn Objects::f63f2d0(&amp;mut self, ret: u32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, next, is_some_and</code>
- [L1005](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1005) <code>fn Objects::f993c20(&amp;mut self, ret: u32, _: u64, out: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L1009](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1009) <code>fn Objects::fa22400(&amp;mut self, ret: u32, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1012](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1012) <code>fn Objects::fa22360(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1015](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1015) <code>fn Objects::fa222f0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1018](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1018) <code>fn Objects::f2e7f80(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1021](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1021) <code>fn Objects::f9961d0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1024](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1024) <code>fn Objects::fb7c870(&amp;mut self, ret: u32, _: u64) -&gt; u8</code> Вызовы и конструкции <code>call</code>
- [L1028](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1028) <code>fn Objects::f9b2ea0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1031](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1031) <code>fn Objects::f978080(&amp;mut self, ret: u32) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L1035](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1035) <code>fn Objects::fc57280(&amp;mut self, ret: u32, _: u64, _: u64) -&gt; bool</code> Вызовы и конструкции <code>call</code>
- [L1039](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1039) <code>fn Objects::fb7ff30(&amp;mut self, ret: u32, _: u64, _: u64, _: u32, _: u32, _: u32, _: u32) -&gt; u8</code> Вызовы и конструкции <code>call</code>
- [L1043](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1043) <code>fn Objects::fb3b280(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L1048](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1048) <code>pub(crate) fn check_object_start(run: &amp;Run)</code> Вызовы и конструкции <code>any, object_start, check</code>
- [L1055](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1055) <code>pub(crate) fn check_object_launch(run: &amp;Run)</code> Вызовы и конструкции <code>object_launch, check</code>
- [L1062](../../../engine/hots-replay-core/src/unit_object_1c8.rs#L1062) <code>fn objects_in_the_trace_format()</code> Вызовы и конструкции <code>check_object_start, parse, check_object_launch</code>

## [engine/hots-replay-core/src/unit_object_step.rs](../../../engine/hots-replay-core/src/unit_object_step.rs)

The step of a unit object of vtable &#96;0x26e91f0&#96; (the &#96;+0x1c8&#96; object of [&#96;crate::unit_object_1c8&#96;]; Base98785).

Типы и модули <code>Check, StepHost, tests</code>

- [L79](../../../engine/hots-replay-core/src/unit_object_step.rs#L79) <code>fn read_u8(&amp;mut self, at: u64) -&gt; u8;</code>
- [L80](../../../engine/hots-replay-core/src/unit_object_step.rs#L80) <code>fn read_u16(&amp;mut self, at: u64) -&gt; u16;</code>
- [L81](../../../engine/hots-replay-core/src/unit_object_step.rs#L81) <code>fn read_u32(&amp;mut self, at: u64) -&gt; u32;</code>
- [L82](../../../engine/hots-replay-core/src/unit_object_step.rs#L82) <code>fn read_u64(&amp;mut self, at: u64) -&gt; u64;</code>
- [L83](../../../engine/hots-replay-core/src/unit_object_step.rs#L83) <code>fn write_u8(&amp;mut self, at: u64, value: u8);</code>
- [L84](../../../engine/hots-replay-core/src/unit_object_step.rs#L84) <code>fn write_u16(&amp;mut self, at: u64, value: u16);</code>
- [L85](../../../engine/hots-replay-core/src/unit_object_step.rs#L85) <code>fn write_u32(&amp;mut self, at: u64, value: u32);</code>
- [L86](../../../engine/hots-replay-core/src/unit_object_step.rs#L86) <code>fn write_u64(&amp;mut self, at: u64, value: u64);</code>
- [L88](../../../engine/hots-replay-core/src/unit_object_step.rs#L88) <code>fn global(&amp;mut self, rva: u32) -&gt; u64;</code> The address of the image&#x27;s global at &#96;rva&#96;.
- [L90](../../../engine/hots-replay-core/src/unit_object_step.rs#L90) <code>fn local(&amp;mut self, bytes: u32) -&gt; u64;</code> A local of the engine function (stack memory) of &#96;bytes&#96;: its address.
- [L93](../../../engine/hots-replay-core/src/unit_object_step.rs#L93) <code>fn virtual_call(&amp;mut self, ret: u32, object: u64, offset: u32, args: &amp;[u64]) -&gt; u64;</code> A virtual call &#96;[[object] + offset](object, args..)&#96;: the object&#x27;s methods &#96;+0x48&#96; ([&#96;object_stop&#96;]), &#96;+0x50&#96; ([&#96;object_check&#96;], with &#96;ret&#96; for its tail jump), &#96;+0x58&#96; ([&#96;object_effect&#96;]), &#96;+0x60&#96; ([&#96;object_finish&#96;]).
- [L95](../../../engine/hots-replay-core/src/unit_object_step.rs#L95) <code>fn fb3b9c0(&amp;mut self, _ret: u32, out: u64, link: u64, unit: u64, ctx_at: u64, target: u64) -&gt; u64 where Self: Sized,</code> &#96;0xb3b9c0&#96;: [&#96;run_effect&#96;]. · Вызовы и конструкции <code>run_effect</code>
- [L102](../../../engine/hots-replay-core/src/unit_object_step.rs#L102) <code>fn fb3d7d0(&amp;mut self, _ret: u32, object: u64) where Self: Sized,</code> &#96;0xb3d7d0&#96;: [&#96;object_repeat&#96;]; &#96;0xb3b870&#96;: [&#96;unit_event&#96;]. · Вызовы и конструкции <code>object_repeat</code>
- [L108](../../../engine/hots-replay-core/src/unit_object_step.rs#L108) <code>fn fb3b870(&amp;mut self, _ret: u32, object: u64, event: u32) where Self: Sized,</code> Вызовы и конструкции <code>unit_event</code>
- [L114](../../../engine/hots-replay-core/src/unit_object_step.rs#L114) <code>fn fb3e1a0(&amp;mut self, ret: u32, object: u64);</code>
- [L116](../../../engine/hots-replay-core/src/unit_object_step.rs#L116) <code>fn fb17a60(&amp;mut self, ret: u32, clock: u64, out: u64) -&gt; u64;</code> &#96;0xb17a60(clock, &amp;out)&#96;: the address of a time.
- [L117](../../../engine/hots-replay-core/src/unit_object_step.rs#L117) <code>fn f5f1510(&amp;mut self, ret: u32, at: u64) -&gt; bool;</code>
- [L120](../../../engine/hots-replay-core/src/unit_object_step.rs#L120) <code>fn f63d3c0(&amp;mut self, ret: u32, at: u64);</code> The target struct: &#96;0x63d3c0(at)&#96;, &#96;0x68fef0(target, &amp;point)&#96;, &#96;0x645c50(&amp;handle, &amp;handle)&#96;, &#96;0x6474b0(&amp;handle, &amp;handle)&#96;, &#96;0x63f2d0(&amp;target)&#96;.
- [L121](../../../engine/hots-replay-core/src/unit_object_step.rs#L121) <code>fn f68fef0(&amp;mut self, ret: u32, target: u64, point: u64);</code>
- [L122](../../../engine/hots-replay-core/src/unit_object_step.rs#L122) <code>fn f645c50(&amp;mut self, ret: u32, dst: u64, src: u64);</code>
- [L123](../../../engine/hots-replay-core/src/unit_object_step.rs#L123) <code>fn f6474b0(&amp;mut self, ret: u32, dst: u64, src: u64);</code>
- [L124](../../../engine/hots-replay-core/src/unit_object_step.rs#L124) <code>fn f63f2d0(&amp;mut self, ret: u32, target: u64) -&gt; u64;</code>
- [L127](../../../engine/hots-replay-core/src/unit_object_step.rs#L127) <code>fn fa20a50(&amp;mut self, ret: u32, instance: u64, out: u64, at: u64) -&gt; u64;</code> The record&#x27;s target: &#96;0xa20a50(instance, out, at)&#96; (a point&#x27;s address), &#96;0x828fd0(instance, at)&#96;, &#96;0x8297f0(kind)&#96;, &#96;0xa20300(x, k)&#96; (a target&#x27;s address), &#96;0x828a40(instance, out, at)&#96; (its address).
- [L128](../../../engine/hots-replay-core/src/unit_object_step.rs#L128) <code>fn f828fd0(&amp;mut self, ret: u32, instance: u64, at: u64) -&gt; u64;</code>
- [L129](../../../engine/hots-replay-core/src/unit_object_step.rs#L129) <code>fn f8297f0(&amp;mut self, ret: u32, kind: u32) -&gt; u32;</code>
- [L130](../../../engine/hots-replay-core/src/unit_object_step.rs#L130) <code>fn fa20300(&amp;mut self, ret: u32, x: u64, k: u32) -&gt; u64;</code>
- [L131](../../../engine/hots-replay-core/src/unit_object_step.rs#L131) <code>fn f828a40(&amp;mut self, ret: u32, instance: u64, out: u64, at: u64) -&gt; u64;</code>
- [L133](../../../engine/hots-replay-core/src/unit_object_step.rs#L133) <code>fn f16046d0(&amp;mut self, ret: u32, object: u64);</code> &#96;0x16046d0(object)&#96;: the release at 0.
- [L137](../../../engine/hots-replay-core/src/unit_object_step.rs#L137) <code>fn f63ef50(&amp;mut self, ret: u32, at: u64, unit: u64);</code> The instance: &#96;0x63ef50(at, unit)&#96;, &#96;0xa22f20(at, unit)&#96;, &#96;0x9b2bb0(out, &amp;target, 1, 1, 1, 0)&#96;, &#96;0xa1e580(ctx, out, 0)&#96;, &#96;0x9b2d80(out, &amp;instance, 1)&#96;, &#96;0xa234e0&#96;, &#96;0xa23630&#96;, &#96;0xb31a10(instance, &amp;target, 0)&#96;, &#96;0x9b2ea0(&amp;instance)&#96;, &#96;0xa225b0(instance, table, &amp;point)&#96;, &#96;0xa1d870(instance)&#96;.
- [L138](../../../engine/hots-replay-core/src/unit_object_step.rs#L138) <code>fn fa22f20(&amp;mut self, ret: u32, at: u64, unit: u64);</code>
- [L139](../../../engine/hots-replay-core/src/unit_object_step.rs#L139) <code>fn f9b2bb0(&amp;mut self, ret: u32, out: u64, target: u64, a: u8, b: u8, c: u8, d: u8);</code>
- [L140](../../../engine/hots-replay-core/src/unit_object_step.rs#L140) <code>fn fa1e580(&amp;mut self, ret: u32, ctx: u64, out: u64, n: u64);</code>
- [L141](../../../engine/hots-replay-core/src/unit_object_step.rs#L141) <code>fn f9b2d80(&amp;mut self, ret: u32, out: u64, at: u64, k: u8);</code>
- [L142](../../../engine/hots-replay-core/src/unit_object_step.rs#L142) <code>fn fa234e0(&amp;mut self, ret: u32, instance: u64);</code>
- [L143](../../../engine/hots-replay-core/src/unit_object_step.rs#L143) <code>fn fa23630(&amp;mut self, ret: u32, instance: u64);</code>
- [L144](../../../engine/hots-replay-core/src/unit_object_step.rs#L144) <code>fn fb31a10(&amp;mut self, ret: u32, instance: u64, target: u64, k: u64);</code>
- [L145](../../../engine/hots-replay-core/src/unit_object_step.rs#L145) <code>fn f9b2ea0(&amp;mut self, ret: u32, at: u64);</code>
- [L146](../../../engine/hots-replay-core/src/unit_object_step.rs#L146) <code>fn fa225b0(&amp;mut self, ret: u32, instance: u64, table: u64, point: u64);</code>
- [L147](../../../engine/hots-replay-core/src/unit_object_step.rs#L147) <code>fn fa1d870(&amp;mut self, ret: u32, instance: u64);</code>
- [L149](../../../engine/hots-replay-core/src/unit_object_step.rs#L149) <code>fn fb2f150(&amp;mut self, ret: u32, out: u64, link: u64, instance_at: u64);</code> &#96;0xb2f150(out, &amp;link, &amp;instance)&#96;: the effect run.
- [L152](../../../engine/hots-replay-core/src/unit_object_step.rs#L152) <code>fn fb8dee0(&amp;mut self, ret: u32, unit: u64);</code> The unit: &#96;0xb8dee0(unit)&#96;, &#96;0xb806c0(unit, out)&#96; (a point&#x27;s address), &#96;0xb7fe50(unit)&#96;, &#96;0xb7deb0(unit)&#96;, &#96;0xb80ac0(unit, at)&#96;, &#96;0xaa90f0(unit, instance)&#96;, one of [&#96;crate::move_target::POINT_GET&#96;] &#96;(out, at)&#96;.
- [L153](../../../engine/hots-replay-core/src/unit_object_step.rs#L153) <code>fn fb806c0(&amp;mut self, ret: u32, unit: u64, out: u64) -&gt; u64;</code>
- [L154](../../../engine/hots-replay-core/src/unit_object_step.rs#L154) <code>fn fb7fe50(&amp;mut self, ret: u32, unit: u64) -&gt; u32;</code>
- [L155](../../../engine/hots-replay-core/src/unit_object_step.rs#L155) <code>fn fb7deb0(&amp;mut self, ret: u32, unit: u64);</code>
- [L156](../../../engine/hots-replay-core/src/unit_object_step.rs#L156) <code>fn fb80ac0(&amp;mut self, ret: u32, unit: u64, at: u64);</code>
- [L157](../../../engine/hots-replay-core/src/unit_object_step.rs#L157) <code>fn faa90f0(&amp;mut self, ret: u32, unit: u64, instance: u64);</code>
- [L158](../../../engine/hots-replay-core/src/unit_object_step.rs#L158) <code>fn point_get(&amp;mut self, ret: u32, function: u32, out: u64, at: u64);</code>
- [L160](../../../engine/hots-replay-core/src/unit_object_step.rs#L160) <code>fn fb22470(&amp;mut self, ret: u32, at: u64) -&gt; bool;</code> The object&#x27;s &#96;+0xd8&#96;: &#96;0xb22470(at)&#96;, &#96;0xb22ae0(at)&#96;. &#96;0x201c400(at, out)&#96;: the address of a link.
- [L161](../../../engine/hots-replay-core/src/unit_object_step.rs#L161) <code>fn fb22ae0(&amp;mut self, ret: u32, at: u64);</code>
- [L162](../../../engine/hots-replay-core/src/unit_object_step.rs#L162) <code>fn f201c400(&amp;mut self, ret: u32, at: u64, out: u64) -&gt; u64;</code>
- [L166](../../../engine/hots-replay-core/src/unit_object_step.rs#L166) <code>fn record&lt;H: StepHost&gt;(h: &amp;mut H, handle: u64) -&gt; u64</code> The record of a catalog handle: &#96;[[handle &amp; !0x1f] + 0x70] + level * 8&#96;. · Вызовы и конструкции <code>read_u64</code>
- [L172](../../../engine/hots-replay-core/src/unit_object_step.rs#L172) <code>fn release&lt;H: StepHost&gt;(h: &amp;mut H, handle: u64, ret: u32)</code> A held handle let go: &#96;[object + 0x78] -= 0x100&#96;, at 0 &#96;0x16046d0(object)&#96;. · Вызовы и конструкции <code>read_u32, wrapping_sub, write_u32, f16046d0</code>
- [L186](../../../engine/hots-replay-core/src/unit_object_step.rs#L186) <code>fn empty_target&lt;H: StepHost&gt;(h: &amp;mut H, t: u64, ret: u32, keep_22: bool)</code> An empty target struct at &#96;t&#96; (id 0, handle &#96;0x10&#96;, &#96;0x63d3c0&#96; on &#96;+0x10&#96;, &#96;+0x1c = 0x40000000&#96;, &#96;+0x20 = 0xf&#96;, &#96;+0x22 = 0&#96; unless &#96;keep_22&#96;). · Вызовы и конструкции <code>write_u32, write_u64, f63d3c0, write_u16, write_u8</code>
- [L198](../../../engine/hots-replay-core/src/unit_object_step.rs#L198) <code>pub fn object_step&lt;H: StepHost&gt;(h: &amp;mut H, object: u64, ret: u32)</code> &#96;0xb3dfb0(object)&#96;: see the module. · Вызовы и конструкции <code>read_u8, local, fb3e1a0, read_u64, global, fb17a60</code>
- [L221](../../../engine/hots-replay-core/src/unit_object_step.rs#L221) <code>pub fn object_repeat&lt;H: StepHost&gt;(h: &amp;mut H, object: u64)</code> &#96;0xb3d7d0(object)&#96;: see the module. · Вызовы и конструкции <code>local, write_u32, read_u64, record, f5f1510, read_u32</code>
- [L325](../../../engine/hots-replay-core/src/unit_object_step.rs#L325) <code>pub fn object_check&lt;H: StepHost&gt;(h: &amp;mut H, object: u64, ret: u32) -&gt; u32</code> &#96;0xb3e030(object)&#96;: see the module. &#96;ret&#96; is where it was called from: its tail jump (the virtual &#96;+0x58&#96;) returns there. · Вызовы и конструкции <code>read_u64, local, read_u32, virtual_call, write_u32, read_u16</code>
- [L363](../../../engine/hots-replay-core/src/unit_object_step.rs#L363) <code>pub fn object_effect&lt;H: StepHost&gt;(h: &amp;mut H, object: u64, flag: u8) -&gt; u32</code> &#96;0xb3af10(object, flag)&#96;: see the module; 1. · Вызовы и конструкции <code>read_u64, local, empty_target, effect_on_target, record, fb3b9c0</code>
- [L387](../../../engine/hots-replay-core/src/unit_object_step.rs#L387) <code>fn effect_on_target&lt;H: StepHost&gt;(h: &amp;mut H, object: u64, flag: u8, rsp: u64) -&gt; bool</code> &#96;0xb3af4f..0xb3b098&#96;: whether [&#96;object_effect&#96;] runs its effect, its target at &#96;rsp + 0x60&#96; set. · Вызовы и конструкции <code>read_u64, virtual_call, read_u32, fb22470, write_u32, f6474b0</code>
- [L434](../../../engine/hots-replay-core/src/unit_object_step.rs#L434) <code>pub fn object_finish&lt;H: StepHost&gt;(h: &amp;mut H, object: u64) -&gt; u32</code> &#96;0xb3de70(object)&#96;: see the module; 1. · Вызовы и конструкции <code>read_u64, read_u32, fb22ae0, record, fb3b870</code>
- [L451](../../../engine/hots-replay-core/src/unit_object_step.rs#L451) <code>pub fn object_end&lt;H: StepHost&gt;(h: &amp;mut H, object: u64, _ret: u32)</code> &#96;0xb3b280(object)&#96;: see the module. Entered by [&#96;object_step&#96;]&#x27;s tail jump (&#96;ret&#96;: where that was called from). · Вызовы и конструкции <code>local, read_u32, read_u64, write_u32, wrapping_add, virtual_call</code>
- [L486](../../../engine/hots-replay-core/src/unit_object_step.rs#L486) <code>pub fn object_stop&lt;H: StepHost&gt;(h: &amp;mut H, object: u64)</code> &#96;0xb3b3c0(object)&#96;: see the module. · Вызовы и конструкции <code>read_u8, local, read_u32, read_u64, write_u64, global</code>
- [L560](../../../engine/hots-replay-core/src/unit_object_step.rs#L560) <code>pub fn run_effect&lt;H: StepHost&gt;(h: &amp;mut H, out: u64, link: u64, unit: u64, ctx_at: u64, target: u64) -&gt; u64</code> &#96;0xb3b9c0(out, &amp;link, unit, &amp;ctx, &amp;target)&#96;: see the module; &#96;out&#96;. · Вызовы и конструкции <code>read_u64, f5f1510, write_u32, global, write_u64, local</code>
- [L601](../../../engine/hots-replay-core/src/unit_object_step.rs#L601) <code>pub fn unit_event&lt;H: StepHost&gt;(h: &amp;mut H, object: u64, event: u32)</code> &#96;0xb3b870(object, event)&#96;: see the module. · Вызовы и конструкции <code>read_u64, read_u8, local, empty_target, f63ef50, fa22f20</code>
- [L665](../../../engine/hots-replay-core/src/unit_object_step.rs#L665) <code>fn Steps::has(&amp;self, site: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L668](../../../engine/hots-replay-core/src/unit_object_step.rs#L668) <code>fn Steps::next(&amp;self) -&gt; Option&lt;(u32, u32)&gt;</code> Вызовы и конструкции <code>copied</code>
- [L671](../../../engine/hots-replay-core/src/unit_object_step.rs#L671) <code>fn Steps::get(&amp;self, at: u64, n: u64) -&gt; u64</code> Вызовы и конструкции <code>unwrap_or, sum</code>
- [L674](../../../engine/hots-replay-core/src/unit_object_step.rs#L674) <code>fn Steps::put(&amp;mut self, at: u64, n: u64, v: u64)</code> Вызовы и конструкции <code>insert</code>
- [L680](../../../engine/hots-replay-core/src/unit_object_step.rs#L680) <code>fn Steps::shown(&amp;mut self, ret: u32, target: u32) -&gt; bool</code> A call the trace shows at &#96;ret&#96; is recorded; else the function ran inside the caller&#x27;s page. · Вызовы и конструкции <code>next_is, call</code>
- [L688](../../../engine/hots-replay-core/src/unit_object_step.rs#L688) <code>fn Steps::new(run: &amp;Run, func: u32) -&gt; Self</code> Вызовы и конструкции <code>put, has</code>
- [L724](../../../engine/hots-replay-core/src/unit_object_step.rs#L724) <code>fn Steps::read_u8(&amp;mut self, at: u64) -&gt; u8</code>
- [L727](../../../engine/hots-replay-core/src/unit_object_step.rs#L727) <code>fn Steps::read_u16(&amp;mut self, at: u64) -&gt; u16</code>
- [L730](../../../engine/hots-replay-core/src/unit_object_step.rs#L730) <code>fn Steps::read_u32(&amp;mut self, at: u64) -&gt; u32</code>
- [L733](../../../engine/hots-replay-core/src/unit_object_step.rs#L733) <code>fn Steps::read_u64(&amp;mut self, at: u64) -&gt; u64</code>
- [L736](../../../engine/hots-replay-core/src/unit_object_step.rs#L736) <code>fn Steps::write_u8(&amp;mut self, at: u64, v: u8)</code> Вызовы и конструкции <code>put</code>
- [L739](../../../engine/hots-replay-core/src/unit_object_step.rs#L739) <code>fn Steps::write_u16(&amp;mut self, at: u64, v: u16)</code> Вызовы и конструкции <code>put</code>
- [L742](../../../engine/hots-replay-core/src/unit_object_step.rs#L742) <code>fn Steps::write_u32(&amp;mut self, at: u64, v: u32)</code> Вызовы и конструкции <code>put</code>
- [L745](../../../engine/hots-replay-core/src/unit_object_step.rs#L745) <code>fn Steps::write_u64(&amp;mut self, at: u64, v: u64)</code> Вызовы и конструкции <code>put</code>
- [L748](../../../engine/hots-replay-core/src/unit_object_step.rs#L748) <code>fn Steps::global(&amp;mut self, rva: u32) -&gt; u64</code>
- [L751](../../../engine/hots-replay-core/src/unit_object_step.rs#L751) <code>fn Steps::local(&amp;mut self, bytes: u32) -&gt; u64</code>
- [L755](../../../engine/hots-replay-core/src/unit_object_step.rs#L755) <code>fn Steps::virtual_call(&amp;mut self, ret: u32, object: u64, offset: u32, args: &amp;[u64]) -&gt; u64</code> Вызовы и конструкции <code>object_stop, next_is, object_check, object_effect, virtual_call, next</code>
- [L781](../../../engine/hots-replay-core/src/unit_object_step.rs#L781) <code>fn Steps::fb3b9c0(&amp;mut self, ret: u32, out: u64, link: u64, unit: u64, ctx_at: u64, target: u64) -&gt; u64</code> Вызовы и конструкции <code>shown, run_effect</code>
- [L787](../../../engine/hots-replay-core/src/unit_object_step.rs#L787) <code>fn Steps::fb3d7d0(&amp;mut self, ret: u32, object: u64)</code> Вызовы и конструкции <code>shown, object_repeat</code>
- [L792](../../../engine/hots-replay-core/src/unit_object_step.rs#L792) <code>fn Steps::fb3b870(&amp;mut self, ret: u32, object: u64, event: u32)</code> Вызовы и конструкции <code>shown, unit_event</code>
- [L797](../../../engine/hots-replay-core/src/unit_object_step.rs#L797) <code>fn Steps::fb3e1a0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L800](../../../engine/hots-replay-core/src/unit_object_step.rs#L800) <code>fn Steps::fb17a60(&amp;mut self, ret: u32, _: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L804](../../../engine/hots-replay-core/src/unit_object_step.rs#L804) <code>fn Steps::f5f1510(&amp;mut self, ret: u32, _: u64) -&gt; bool</code> Вызовы и конструкции <code>call, next, is_some_and</code>
- [L808](../../../engine/hots-replay-core/src/unit_object_step.rs#L808) <code>fn Steps::f63d3c0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L811](../../../engine/hots-replay-core/src/unit_object_step.rs#L811) <code>fn Steps::f68fef0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L814](../../../engine/hots-replay-core/src/unit_object_step.rs#L814) <code>fn Steps::f645c50(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L817](../../../engine/hots-replay-core/src/unit_object_step.rs#L817) <code>fn Steps::f6474b0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L820](../../../engine/hots-replay-core/src/unit_object_step.rs#L820) <code>fn Steps::f63f2d0(&amp;mut self, ret: u32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, next, is_some_and</code>
- [L824](../../../engine/hots-replay-core/src/unit_object_step.rs#L824) <code>fn Steps::fa20a50(&amp;mut self, ret: u32, _: u64, out: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L828](../../../engine/hots-replay-core/src/unit_object_step.rs#L828) <code>fn Steps::f828fd0(&amp;mut self, ret: u32, _: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, next, is_some_and</code>
- [L832](../../../engine/hots-replay-core/src/unit_object_step.rs#L832) <code>fn Steps::f8297f0(&amp;mut self, ret: u32, _: u32) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L836](../../../engine/hots-replay-core/src/unit_object_step.rs#L836) <code>fn Steps::fa20300(&amp;mut self, ret: u32, _: u64, _: u32) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L840](../../../engine/hots-replay-core/src/unit_object_step.rs#L840) <code>fn Steps::f828a40(&amp;mut self, ret: u32, _: u64, out: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L844](../../../engine/hots-replay-core/src/unit_object_step.rs#L844) <code>fn Steps::f16046d0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L847](../../../engine/hots-replay-core/src/unit_object_step.rs#L847) <code>fn Steps::f63ef50(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L850](../../../engine/hots-replay-core/src/unit_object_step.rs#L850) <code>fn Steps::fa22f20(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L853](../../../engine/hots-replay-core/src/unit_object_step.rs#L853) <code>fn Steps::f9b2bb0(&amp;mut self, ret: u32, out: u64, _: u64, _: u8, _: u8, _: u8, _: u8)</code> Вызовы и конструкции <code>call, put</code>
- [L857](../../../engine/hots-replay-core/src/unit_object_step.rs#L857) <code>fn Steps::fa1e580(&amp;mut self, ret: u32, _: u64, out: u64, _: u64)</code> Вызовы и конструкции <code>call, put</code>
- [L861](../../../engine/hots-replay-core/src/unit_object_step.rs#L861) <code>fn Steps::f9b2d80(&amp;mut self, ret: u32, out: u64, _: u64, _: u8)</code> Вызовы и конструкции <code>call, put</code>
- [L865](../../../engine/hots-replay-core/src/unit_object_step.rs#L865) <code>fn Steps::fa234e0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L868](../../../engine/hots-replay-core/src/unit_object_step.rs#L868) <code>fn Steps::fa23630(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L871](../../../engine/hots-replay-core/src/unit_object_step.rs#L871) <code>fn Steps::fb31a10(&amp;mut self, ret: u32, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L874](../../../engine/hots-replay-core/src/unit_object_step.rs#L874) <code>fn Steps::f9b2ea0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L877](../../../engine/hots-replay-core/src/unit_object_step.rs#L877) <code>fn Steps::fa225b0(&amp;mut self, ret: u32, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L880](../../../engine/hots-replay-core/src/unit_object_step.rs#L880) <code>fn Steps::fa1d870(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L883](../../../engine/hots-replay-core/src/unit_object_step.rs#L883) <code>fn Steps::fb2f150(&amp;mut self, ret: u32, _: u64, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L886](../../../engine/hots-replay-core/src/unit_object_step.rs#L886) <code>fn Steps::fb8dee0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L889](../../../engine/hots-replay-core/src/unit_object_step.rs#L889) <code>fn Steps::fb806c0(&amp;mut self, ret: u32, _: u64, out: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L893](../../../engine/hots-replay-core/src/unit_object_step.rs#L893) <code>fn Steps::fb7fe50(&amp;mut self, ret: u32, _: u64) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L897](../../../engine/hots-replay-core/src/unit_object_step.rs#L897) <code>fn Steps::fb7deb0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L900](../../../engine/hots-replay-core/src/unit_object_step.rs#L900) <code>fn Steps::fb80ac0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L903](../../../engine/hots-replay-core/src/unit_object_step.rs#L903) <code>fn Steps::faa90f0(&amp;mut self, ret: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L906](../../../engine/hots-replay-core/src/unit_object_step.rs#L906) <code>fn Steps::point_get(&amp;mut self, ret: u32, function: u32, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L909](../../../engine/hots-replay-core/src/unit_object_step.rs#L909) <code>fn Steps::fb22470(&amp;mut self, ret: u32, _: u64) -&gt; bool</code> Вызовы и конструкции <code>call</code>
- [L913](../../../engine/hots-replay-core/src/unit_object_step.rs#L913) <code>fn Steps::fb22ae0(&amp;mut self, ret: u32, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L916](../../../engine/hots-replay-core/src/unit_object_step.rs#L916) <code>fn Steps::f201c400(&amp;mut self, ret: u32, _: u64, out: u64) -&gt; u64</code> Вызовы и конструкции <code>call, next, is_some_and, put</code>
- [L925](../../../engine/hots-replay-core/src/unit_object_step.rs#L925) <code>fn check(run: &amp;Run, func: u32)</code> Вызовы и конструкции <code>object_step, object_repeat, object_check, object_effect, object_finish, run_effect</code>
- [L946](../../../engine/hots-replay-core/src/unit_object_step.rs#L946) <code>pub(crate) fn check_object_step(run: &amp;Run)</code> Вызовы и конструкции <code>check</code>
- [L949](../../../engine/hots-replay-core/src/unit_object_step.rs#L949) <code>pub(crate) fn check_object_repeat(run: &amp;Run)</code> Вызовы и конструкции <code>check</code>
- [L952](../../../engine/hots-replay-core/src/unit_object_step.rs#L952) <code>pub(crate) fn check_object_check(run: &amp;Run)</code> Вызовы и конструкции <code>check</code>
- [L955](../../../engine/hots-replay-core/src/unit_object_step.rs#L955) <code>pub(crate) fn check_object_effect(run: &amp;Run)</code> Вызовы и конструкции <code>check</code>
- [L958](../../../engine/hots-replay-core/src/unit_object_step.rs#L958) <code>pub(crate) fn check_object_finish(run: &amp;Run)</code> Вызовы и конструкции <code>check</code>
- [L961](../../../engine/hots-replay-core/src/unit_object_step.rs#L961) <code>pub(crate) fn check_run_effect(run: &amp;Run)</code> Вызовы и конструкции <code>check</code>
- [L966](../../../engine/hots-replay-core/src/unit_object_step.rs#L966) <code>fn steps_in_the_trace_format()</code> Вызовы и конструкции <code>check_object_step, parse, check_object_effect, check_object_finish, check_object_check, check_object_repeat</code>

## [engine/hots-replay-core/src/unit_pass.rs](../../../engine/hots-replay-core/src/unit_pass.rs)

The unit pass &#96;0x999550&#96; (Base98785): the part of the game step that runs every unit - five walks over the unit

Типы и модули <code>Call, Timer, DecodeAt, ActorEntry, UnitPassHost, tests</code>

- [L50](../../../engine/hots-replay-core/src/unit_pass.rs#L50) <code>pub fn unit_address(lo: u32, hi: u32, xor_key: u32, add_key: u32, index: u16) -&gt; Option&lt;u64&gt;</code> &#96;0x999602..&#96;: the address of unit &#96;index&#96; - page &#96;index &gt;&gt; 4&#96; (pointer words &#96;lo&#96;, &#96;hi&#96; from &#96;0x34f02c8&#96;, keys &#96;[0x32c38b4]&#96; / &#96;[0x32c55d0]&#96;), slot &#96;index &amp; 15&#96;. &#96;None&#96; for [&#96;NO_UNIT&#96;]. · Вызовы и конструкции <code>wrapping_add</code>
- [L71](../../../engine/hots-replay-core/src/unit_pass.rs#L71) <code>pub fn timer_step(timer: i32, flags_3d: u8) -&gt; Timer</code> The branch of [&#96;Timer&#96;] for &#96;+0x90&#96; (signed) and &#96;+0x3d&#96;.
- [L85](../../../engine/hots-replay-core/src/unit_pass.rs#L85) <code>pub fn owner_timer(flags_3d: u8, v: i32) -&gt; (u8, i32)</code> &#96;0x9997e4..0x99981f&#96;: after &#96;0x99d170&#96;, from the owner record&#x27;s &#96;+0x98&#96; (&#96;v&#96;): &#96;+0x3d&#96; bit &#96;0x20&#96; set when &#96;v &gt;= 0&#96;, cleared when &#96;v &lt; 0&#96;; &#96;+0x90 = max(v, 0)&#96;. Returns (&#96;+0x3d&#96;, &#96;+0x90&#96;). · Вызовы и конструкции <code>max</code>
- [L93](../../../engine/hots-replay-core/src/unit_pass.rs#L93) <code>pub fn speed_fields(b4: i32, b0: i32, scale_on: bool, scale: i32, limit: i32) -&gt; (i32, i32)</code> &#96;0x9999cc..0x999a8e&#96;: the speed fields. &#96;+0x118&#96; = type record &#96;+0xb4&#96;, &#96;+0x11c&#96; = &#96;+0xb0&#96;; with the motion input&#x27;s scale on (&#96;input + 0x38&#96; byte != 0) and not 1.0 (&#96;input + 0x34&#96; != &#96;0x1000&#96;), both are multiplied by the scale clamped to &#96;[-limit, limit]&#96; (&#96;limit&#96; = &#96;+0x148&#96; of the unit&#x27;s link object), &#96;(v * s) &gt;&gt; 12&#96; in 64 bits · Вызовы и конструкции <code>wrapping_neg, mul</code>
- [L105](../../../engine/hots-replay-core/src/unit_pass.rs#L105) <code>pub fn link_offset(flags_3a: u8, bit: u8) -&gt; u32</code> The link of a unit that the pass reads the type data from: &#96;+0x20&#96; when the flag byte has &#96;bit&#96;, else &#96;+0x18&#96; (&#96;+0x3a &amp; 2&#96; for the speeds, &#96;+0x3a &amp; 4&#96; for the owner of the timer).
- [L136](../../../engine/hots-replay-core/src/unit_pass.rs#L136) <code>fn set_in_pass(&amp;mut self, on: bool);</code> globals of the pass &#96;[0x34f0280]&#96;: 1 during the pass.
- [L138](../../../engine/hots-replay-core/src/unit_pass.rs#L138) <code>fn set_in_movers(&amp;mut self, on: bool);</code> &#96;[0x34f0281]&#96;: 1 during walk 3.
- [L140](../../../engine/hots-replay-core/src/unit_pass.rs#L140) <code>fn set_current(&amp;mut self, unit: Option&lt;Self::Unit&gt;);</code> &#96;[0x34f0288]&#96;: the unit being processed (0 between walks).
- [L142](../../../engine/hots-replay-core/src/unit_pass.rs#L142) <code>fn clear_page_cache(&amp;mut self);</code> &#96;0x1a28750(cache, 0, 0x200)&#96;: the local page cache.
- [L146](../../../engine/hots-replay-core/src/unit_pass.rs#L146) <code>fn head(&amp;mut self) -&gt; Option&lt;Self::Unit&gt;;</code> the list &#96;[0x2f3d470]&#96;.
- [L148](../../../engine/hots-replay-core/src/unit_pass.rs#L148) <code>fn next(&amp;mut self, unit: Self::Unit) -&gt; Option&lt;Self::Unit&gt;;</code> &#96;unit + 0x14&#96;.
- [L150](../../../engine/hots-replay-core/src/unit_pass.rs#L150) <code>fn walk4_head(&amp;mut self) -&gt; Option&lt;Self::Unit&gt;;</code> &#96;0x992e10()&#96;: the head walk 4 starts from.
- [L153](../../../engine/hots-replay-core/src/unit_pass.rs#L153) <code>fn u8_at(&amp;mut self, unit: Self::Unit, offset: u32) -&gt; u8;</code> unit memory
- [L154](../../../engine/hots-replay-core/src/unit_pass.rs#L154) <code>fn set_u8_at(&amp;mut self, unit: Self::Unit, offset: u32, value: u8);</code>
- [L155](../../../engine/hots-replay-core/src/unit_pass.rs#L155) <code>fn i32_at(&amp;mut self, unit: Self::Unit, offset: u32) -&gt; i32;</code>
- [L156](../../../engine/hots-replay-core/src/unit_pass.rs#L156) <code>fn set_i32_at(&amp;mut self, unit: Self::Unit, offset: u32, value: i32);</code>
- [L158](../../../engine/hots-replay-core/src/unit_pass.rs#L158) <code>fn link_object_i32(&amp;mut self, unit: Self::Unit, link: u32, offset: u32) -&gt; i32;</code> &#96;[([unit + link] &amp; ~0x1f) + offset]&#96;.
- [L160](../../../engine/hots-replay-core/src/unit_pass.rs#L160) <code>fn link_record_i32(&amp;mut self, unit: Self::Unit, link: u32, offset: u32) -&gt; i32;</code> The record &#96;[[([unit + link] &amp; ~0x1f) + 0x70] + 8 * ([unit + link] &amp; 0x1f)]&#96;, its &#96;+offset&#96;.
- [L162](../../../engine/hots-replay-core/src/unit_pass.rs#L162) <code>fn actor(&amp;mut self, unit: Self::Unit) -&gt; Option&lt;Self::Actor&gt;;</code> &#96;unit + 0x1c8&#96;.
- [L164](../../../engine/hots-replay-core/src/unit_pass.rs#L164) <code>fn actor_flags(&amp;mut self, actor: Self::Actor) -&gt; u8;</code> &#96;actor + 0x50&#96;.
- [L166](../../../engine/hots-replay-core/src/unit_pass.rs#L166) <code>fn actor_keeps_position(&amp;mut self, actor: Self::Actor) -&gt; bool;</code> &#96;([([actor + 0x100] &amp; ~0x1f) + 0x130] &gt;&gt; 8) &amp; 1&#96;.
- [L168](../../../engine/hots-replay-core/src/unit_pass.rs#L168) <code>fn decode_point(&amp;mut self, unit: Self::Unit, at: DecodeAt) -&gt; [i32; 2];</code> &#96;[0x3366118] k &lt;= 15&#96;: the decoder [&#96;POINT_DECODERS&#96;]\[k\] on &#96;unit + 0x60&#96; (a call); &#96;None&#96; = no call, 0.
- [L171](../../../engine/hots-replay-core/src/unit_pass.rs#L171) <code>fn actor_tick(&amp;mut self, actor: Self::Actor);</code> calls, walk 1-2
- [L172](../../../engine/hots-replay-core/src/unit_pass.rs#L172) <code>fn game_time(&amp;mut self) -&gt; u32;</code> 0xb3bf90
- [L173](../../../engine/hots-replay-core/src/unit_pass.rs#L173) <code>fn unit_update(&amp;mut self, unit: Self::Unit);</code> 0x980420
- [L174](../../../engine/hots-replay-core/src/unit_pass.rs#L174) <code>fn update_aa6ad0(&amp;mut self, unit: Self::Unit);</code> 0x999160
- [L176](../../../engine/hots-replay-core/src/unit_pass.rs#L176) <code>fn step_time(&amp;mut self) -&gt; i32;</code> 0xaa6ad0 &#96;*0xb17a60(0x2f72968, tmp)&#96;: the step&#x27;s time.
- [L177](../../../engine/hots-replay-core/src/unit_pass.rs#L177) <code>fn owner_changed(&amp;mut self, unit: Self::Unit);</code>
- [L178](../../../engine/hots-replay-core/src/unit_pass.rs#L178) <code>fn expire_9bca00(&amp;mut self, unit: Self::Unit);</code> 0x99d170
- [L179](../../../engine/hots-replay-core/src/unit_pass.rs#L179) <code>fn expire_992580(&amp;mut self, unit: Self::Unit);</code> 0x9bca00
- [L182](../../../engine/hots-replay-core/src/unit_pass.rs#L182) <code>fn before_movers(&amp;mut self);</code> 0x992580 walk 3
- [L184](../../../engine/hots-replay-core/src/unit_pass.rs#L184) <code>fn actor_capacity(&amp;mut self) -&gt; usize;</code> 0xb34290, 0xb58a50 &#96;0x280490(24 * [0x36dfc50])&#96;: the entry count.
- [L186](../../../engine/hots-replay-core/src/unit_pass.rs#L186) <code>fn motion_input(&amp;mut self, unit: Self::Unit) -&gt; [u8; 0x3c];</code> &#96;0x9971e0(&amp;tmp, unit)&#96;: the motion input (0x3c bytes; &#96;+0x34&#96; scale, &#96;+0x38&#96; scale on).
- [L187](../../../engine/hots-replay-core/src/unit_pass.rs#L187) <code>fn motion_99b020(&amp;mut self, unit: Self::Unit, input: &amp;[u8; 0x3c]);</code>
- [L188](../../../engine/hots-replay-core/src/unit_pass.rs#L188) <code>fn actor_update(&amp;mut self, actor: Self::Actor);</code> 0x99b020
- [L189](../../../engine/hots-replay-core/src/unit_pass.rs#L189) <code>fn actor_b7c7d0(&amp;mut self, unit: Self::Unit);</code> actor vt + 8
- [L190](../../../engine/hots-replay-core/src/unit_pass.rs#L190) <code>fn actor_b3dd40(&amp;mut self);</code> 0xb7c7d0
- [L191](../../../engine/hots-replay-core/src/unit_pass.rs#L191) <code>fn mover(&amp;mut self, unit: Self::Unit);</code> 0xb3dd40
- [L194](../../../engine/hots-replay-core/src/unit_pass.rs#L194) <code>fn before_grid(&amp;mut self);</code> 0x996ac0 walk 4
- [L196](../../../engine/hots-replay-core/src/unit_pass.rs#L196) <code>fn resolve_attachment(&amp;mut self, unit: Self::Unit) -&gt; Option&lt;Self::Unit&gt;;</code> 0xb9cf00, then current = 0, 0x993a20, 0xb855b0 &#96;0x64bfe0(unit + 0x28)&#96;: the unit the attachment handle names.
- [L197](../../../engine/hots-replay-core/src/unit_pass.rs#L197) <code>fn move_to(&amp;mut self, unit: Self::Unit, point: [i32; 2], z: i32);</code>
- [L198](../../../engine/hots-replay-core/src/unit_pass.rs#L198) <code>fn grid_move(&amp;mut self, unit: Self::Unit);</code> 0x998810
- [L199](../../../engine/hots-replay-core/src/unit_pass.rs#L199) <code>fn grid_b76f60(&amp;mut self, unit: Self::Unit);</code> 0x9aa2c0
- [L200](../../../engine/hots-replay-core/src/unit_pass.rs#L200) <code>fn grid_9b4510(&amp;mut self, unit: Self::Unit);</code> 0xb76f60(unit + 0x208, unit)
- [L201](../../../engine/hots-replay-core/src/unit_pass.rs#L201) <code>fn link_1c0(&amp;mut self, unit: Self::Unit) -&gt; bool;</code> 0x9b4510
- [L202](../../../engine/hots-replay-core/src/unit_pass.rs#L202) <code>fn grid_b9cbe0(&amp;mut self, unit: Self::Unit);</code> unit + 0x1c0 != 0
- [L205](../../../engine/hots-replay-core/src/unit_pass.rs#L205) <code>fn actor_place(&amp;mut self, actor: Self::Actor, position: [i32; 2]);</code> 0xb9cbe0([unit + 0x1c0], unit + 0x294) walk 5 and the end
- [L207](../../../engine/hots-replay-core/src/unit_pass.rs#L207) <code>fn grid_crc(&amp;mut self) -&gt; u32;</code> 0xb3bba0 &#96;[0x2f3d5b4]&#96;: the grid&#x27;s running CRC.
- [L208](../../../engine/hots-replay-core/src/unit_pass.rs#L208) <code>fn store_grid_sync(&amp;mut self, word: u32);</code>
- [L209](../../../engine/hots-replay-core/src/unit_pass.rs#L209) <code>fn relink(&amp;mut self);</code> 0x986800
- [L210](../../../engine/hots-replay-core/src/unit_pass.rs#L210) <code>fn free_actor_entries(&amp;mut self);</code> 0x99a190
- [L214](../../../engine/hots-replay-core/src/unit_pass.rs#L214) <code>pub fn attachment_valid(handle: i32) -&gt; bool</code> &#96;[unit + 0x28]&#96; names another unit: not 0 and not -1 (&#96;0x999cab&#96;: &#96;(v - 1) as u32 &lt;= 0xfffffffd&#96;). · Вызовы и конструкции <code>wrapping_sub</code>
- [L220](../../../engine/hots-replay-core/src/unit_pass.rs#L220) <code>pub fn attachment_root&lt;H: UnitPassHost + ?Sized&gt;(host: &amp;mut H, unit: H::Unit) -&gt; Option&lt;H::Unit&gt;</code> &#96;0x999ca0..0x999d21&#96;: the root of an attachment chain - follow &#96;+0x28&#96; until a unit names itself (or nothing) or the chain comes back to &#96;unit&#96;. &#96;None&#96; when the unit is not attached (or names itself). · Вызовы и конструкции <code>attachment_valid, i32_at, resolve_attachment, unwrap_or, follow</code>
- [L240](../../../engine/hots-replay-core/src/unit_pass.rs#L240) <code>pub fn run_unit_pass&lt;H: UnitPassHost&gt;(host: &amp;mut H)</code> The whole pass &#96;0x999550&#96;. · Вызовы и конструкции <code>set_in_pass, clear_page_cache, head, next, set_current, actor</code>
- [L397](../../../engine/hots-replay-core/src/unit_pass.rs#L397) <code>fn arithmetic_like_the_code()</code> Вызовы и конструкции <code>unit_address, timer_step, owner_timer, speed_fields, link_offset, attachment_valid</code>
- [L418](../../../engine/hots-replay-core/src/unit_pass.rs#L418) <code>fn attachment_chain_like_the_code()</code> Вызовы и конструкции <code>Chain, i32_at, map_or, resolve_attachment, set_in_pass, set_in_movers</code>
- [L497](../../../engine/hots-replay-core/src/unit_pass.rs#L497) <code>fn Piece::has(&amp;self, site: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L511](../../../engine/hots-replay-core/src/unit_pass.rs#L511) <code>fn pieces(own: &amp;[Call]) -&gt; ([Vec&lt;Piece&gt;; 5], usize)</code> (walk-2, walk-3, walk-4 pieces, actors of walk 1) of a pass&#x27;s own calls. · Вызовы и конструкции <code>filter, count, let, last, is_none_or, has</code>
- [L536](../../../engine/hots-replay-core/src/unit_pass.rs#L536) <code>fn Recorder::piece(&amp;self, unit: usize) -&gt; &amp;Piece</code>
- [L544](../../../engine/hots-replay-core/src/unit_pass.rs#L544) <code>fn Recorder::set_in_pass(&amp;mut self, _: bool)</code>
- [L545](../../../engine/hots-replay-core/src/unit_pass.rs#L545) <code>fn Recorder::set_in_movers(&amp;mut self, _: bool)</code>
- [L546](../../../engine/hots-replay-core/src/unit_pass.rs#L546) <code>fn Recorder::set_current(&amp;mut self, _: Option&lt;usize&gt;)</code>
- [L547](../../../engine/hots-replay-core/src/unit_pass.rs#L547) <code>fn Recorder::clear_page_cache(&amp;mut self)</code>
- [L548](../../../engine/hots-replay-core/src/unit_pass.rs#L548) <code>fn Recorder::head(&amp;mut self) -&gt; Option&lt;usize&gt;</code> in the first invocation (protection split), checked there · Вызовы и конструкции <code>then_some</code>
- [L553](../../../engine/hots-replay-core/src/unit_pass.rs#L553) <code>fn Recorder::next(&amp;mut self, u: usize) -&gt; Option&lt;usize&gt;</code> Вызовы и конструкции <code>then_some</code>
- [L557](../../../engine/hots-replay-core/src/unit_pass.rs#L557) <code>fn Recorder::walk4_head(&amp;mut self) -&gt; Option&lt;usize&gt;</code> Вызовы и конструкции <code>is_empty, then_some</code>
- [L562](../../../engine/hots-replay-core/src/unit_pass.rs#L562) <code>fn Recorder::u8_at(&amp;mut self, u: usize, o: u32) -&gt; u8</code> Вызовы и конструкции <code>piece, contains, has</code>
- [L583](../../../engine/hots-replay-core/src/unit_pass.rs#L583) <code>fn Recorder::set_u8_at(&amp;mut self, _: usize, _: u32, _: u8)</code>
- [L584](../../../engine/hots-replay-core/src/unit_pass.rs#L584) <code>fn Recorder::i32_at(&amp;mut self, u: usize, o: u32) -&gt; i32</code> Вызовы и конструкции <code>piece, has</code>
- [L597](../../../engine/hots-replay-core/src/unit_pass.rs#L597) <code>fn Recorder::set_i32_at(&amp;mut self, _: usize, _: u32, _: i32)</code>
- [L598](../../../engine/hots-replay-core/src/unit_pass.rs#L598) <code>fn Recorder::link_object_i32(&amp;mut self, _: usize, _: u32, _: u32) -&gt; i32</code>
- [L601](../../../engine/hots-replay-core/src/unit_pass.rs#L601) <code>fn Recorder::link_record_i32(&amp;mut self, _: usize, _: u32, _: u32) -&gt; i32</code>
- [L604](../../../engine/hots-replay-core/src/unit_pass.rs#L604) <code>fn Recorder::actor(&amp;mut self, u: usize) -&gt; Option&lt;usize&gt;</code> Вызовы и конструкции <code>then_some, piece, has</code>
- [L610](../../../engine/hots-replay-core/src/unit_pass.rs#L610) <code>fn Recorder::actor_flags(&amp;mut self, a: usize) -&gt; u8</code> Вызовы и конструкции <code>piece, has</code>
- [L614](../../../engine/hots-replay-core/src/unit_pass.rs#L614) <code>fn Recorder::actor_keeps_position(&amp;mut self, _: usize) -&gt; bool</code>
- [L617](../../../engine/hots-replay-core/src/unit_pass.rs#L617) <code>fn Recorder::decode_point(&amp;mut self, _: usize, at: DecodeAt) -&gt; [i32; 2]</code>
- [L620](../../../engine/hots-replay-core/src/unit_pass.rs#L620) <code>fn Recorder::actor_tick(&amp;mut self, _: usize)</code>
- [L623](../../../engine/hots-replay-core/src/unit_pass.rs#L623) <code>fn Recorder::game_time(&amp;mut self) -&gt; u32</code>
- [L627](../../../engine/hots-replay-core/src/unit_pass.rs#L627) <code>fn Recorder::unit_update(&amp;mut self, _: usize)</code> Вызовы и конструкции <code>extend</code>
- [L631](../../../engine/hots-replay-core/src/unit_pass.rs#L631) <code>fn Recorder::update_aa6ad0(&amp;mut self, _: usize)</code>
- [L634](../../../engine/hots-replay-core/src/unit_pass.rs#L634) <code>fn Recorder::step_time(&amp;mut self) -&gt; i32</code>
- [L638](../../../engine/hots-replay-core/src/unit_pass.rs#L638) <code>fn Recorder::owner_changed(&amp;mut self, _: usize)</code>
- [L641](../../../engine/hots-replay-core/src/unit_pass.rs#L641) <code>fn Recorder::expire_9bca00(&amp;mut self, _: usize)</code>
- [L644](../../../engine/hots-replay-core/src/unit_pass.rs#L644) <code>fn Recorder::expire_992580(&amp;mut self, _: usize)</code>
- [L647](../../../engine/hots-replay-core/src/unit_pass.rs#L647) <code>fn Recorder::before_movers(&amp;mut self)</code> Вызовы и конструкции <code>extend</code>
- [L650](../../../engine/hots-replay-core/src/unit_pass.rs#L650) <code>fn Recorder::actor_capacity(&amp;mut self) -&gt; usize</code>
- [L654](../../../engine/hots-replay-core/src/unit_pass.rs#L654) <code>fn Recorder::motion_input(&amp;mut self, _: usize) -&gt; [u8; 0x3c]</code>
- [L658](../../../engine/hots-replay-core/src/unit_pass.rs#L658) <code>fn Recorder::motion_99b020(&amp;mut self, _: usize, _: &amp;[u8; 0x3c])</code>
- [L661](../../../engine/hots-replay-core/src/unit_pass.rs#L661) <code>fn Recorder::actor_update(&amp;mut self, a: usize)</code> Вызовы и конструкции <code>piece, find, map_or</code>
- [L666](../../../engine/hots-replay-core/src/unit_pass.rs#L666) <code>fn Recorder::actor_b7c7d0(&amp;mut self, _: usize)</code>
- [L669](../../../engine/hots-replay-core/src/unit_pass.rs#L669) <code>fn Recorder::actor_b3dd40(&amp;mut self)</code>
- [L672](../../../engine/hots-replay-core/src/unit_pass.rs#L672) <code>fn Recorder::mover(&amp;mut self, _: usize)</code>
- [L675](../../../engine/hots-replay-core/src/unit_pass.rs#L675) <code>fn Recorder::before_grid(&amp;mut self)</code> Вызовы и конструкции <code>extend</code>
- [L678](../../../engine/hots-replay-core/src/unit_pass.rs#L678) <code>fn Recorder::resolve_attachment(&amp;mut self, _: usize) -&gt; Option&lt;usize&gt;</code>
- [L681](../../../engine/hots-replay-core/src/unit_pass.rs#L681) <code>fn Recorder::move_to(&amp;mut self, _: usize, _: [i32; 2], _: i32)</code>
- [L684](../../../engine/hots-replay-core/src/unit_pass.rs#L684) <code>fn Recorder::grid_move(&amp;mut self, _: usize)</code>
- [L687](../../../engine/hots-replay-core/src/unit_pass.rs#L687) <code>fn Recorder::grid_b76f60(&amp;mut self, _: usize)</code>
- [L690](../../../engine/hots-replay-core/src/unit_pass.rs#L690) <code>fn Recorder::grid_9b4510(&amp;mut self, _: usize)</code>
- [L693](../../../engine/hots-replay-core/src/unit_pass.rs#L693) <code>fn Recorder::link_1c0(&amp;mut self, u: usize) -&gt; bool</code> Вызовы и конструкции <code>piece, has</code>
- [L696](../../../engine/hots-replay-core/src/unit_pass.rs#L696) <code>fn Recorder::grid_b9cbe0(&amp;mut self, _: usize)</code>
- [L699](../../../engine/hots-replay-core/src/unit_pass.rs#L699) <code>fn Recorder::actor_place(&amp;mut self, _: usize, _: [i32; 2])</code>
- [L702](../../../engine/hots-replay-core/src/unit_pass.rs#L702) <code>fn Recorder::grid_crc(&amp;mut self) -&gt; u32</code>
- [L707](../../../engine/hots-replay-core/src/unit_pass.rs#L707) <code>fn Recorder::store_grid_sync(&amp;mut self, _: u32)</code>
- [L710](../../../engine/hots-replay-core/src/unit_pass.rs#L710) <code>fn Recorder::relink(&amp;mut self)</code>
- [L713](../../../engine/hots-replay-core/src/unit_pass.rs#L713) <code>fn Recorder::free_actor_entries(&amp;mut self)</code>
- [L720](../../../engine/hots-replay-core/src/unit_pass.rs#L720) <code>pub(crate) fn check_pass(run: &amp;Run)</code> One traced pass replayed (panics on a mismatch). The first invocation (return address &#96;0x9858e8&#96;) holds only the page-cache memset before the protection&#x27;s continuation; the second (&#96;0x9e22e1&#96;) the body. · Вызовы и конструкции <code>own_calls, into_iter, filter, contains, let, pieces</code>
- [L742](../../../engine/hots-replay-core/src/unit_pass.rs#L742) <code>fn pieces_split_the_walks()</code> Вызовы и конструкции <code>let, pieces</code>
- [L752](../../../engine/hots-replay-core/src/unit_pass.rs#L752) <code>fn a_pass_in_the_trace_format()</code> Вызовы и конструкции <code>parse, check_pass</code>

## [engine/hots-replay-core/src/unit_timer.rs](../../../engine/hots-replay-core/src/unit_timer.rs)

A timer with a weighted pick (Base98785): &#96;0x978e70(config, clock, &amp;timer, &amp;out)&#96; ([&#96;timer_pick&#96;]), called by the

Типы и модули <code>WeightedTimer, TimerHost, tests</code>

- [L20](../../../engine/hots-replay-core/src/unit_timer.rs#L20) <code>fn pick_weight(weights: [u8; 4], mut total: u32, draw: u32) -&gt; Option&lt;u32&gt;</code> Вызовы и конструкции <code>into_iter, enumerate, rev</code>
- [L32](../../../engine/hots-replay-core/src/unit_timer.rs#L32) <code>pub fn WeightedTimer::advance(&amp;self, left: &amp;mut i32, step: i32, stream: &amp;mut EngineRandom, table: &amp;RandomTable) -&gt; Option&lt;u32&gt;</code> Вызовы и конструкции <code>random_fixed, wrapping_sub, into_iter, sum, next, pick_weight</code>
- [L52](../../../engine/hots-replay-core/src/unit_timer.rs#L52) <code>fn read_u8(&amp;mut self, at: u64) -&gt; u8;</code>
- [L53](../../../engine/hots-replay-core/src/unit_timer.rs#L53) <code>fn read_u32(&amp;mut self, at: u64) -&gt; u32;</code>
- [L54](../../../engine/hots-replay-core/src/unit_timer.rs#L54) <code>fn write_u32(&amp;mut self, at: u64, value: u32);</code>
- [L56](../../../engine/hots-replay-core/src/unit_timer.rs#L56) <code>fn local(&amp;mut self, bytes: u32) -&gt; u64;</code> A local of the engine function (stack memory) of &#96;bytes&#96;: its address.
- [L58](../../../engine/hots-replay-core/src/unit_timer.rs#L58) <code>fn fb61e60(&amp;mut self, stream: u32) -&gt; u64;</code> &#96;0xb61e60(stream)&#96;: the RNG stream.
- [L60](../../../engine/hots-replay-core/src/unit_timer.rs#L60) <code>fn f1f1d4e0(&amp;mut self, out: u64, min: u32, max: u32, stream: u64) -&gt; u64;</code> &#96;0x1f1d4e0(&amp;out, min, max, stream)&#96;: &#96;RandomFixed&#96; ([&#96;crate::random&#96;]); the address of the result.
- [L62](../../../engine/hots-replay-core/src/unit_timer.rs#L62) <code>fn f1f1cf40(&amp;mut self, stream: u64) -&gt; u32;</code> &#96;0x1f1cf40(stream)&#96;: a stream step ([&#96;crate::random&#96;]).
- [L64](../../../engine/hots-replay-core/src/unit_timer.rs#L64) <code>fn fb17a60(&amp;mut self, clock: u64, out: u64) -&gt; u64;</code> &#96;0xb17a60(clock, &amp;out)&#96;: the step&#x27;s time; the address of the result.
- [L71](../../../engine/hots-replay-core/src/unit_timer.rs#L71) <code>pub fn timer_pick&lt;H: TimerHost&gt;(h: &amp;mut H, config: u64, clock: u64, timer_at: u64, out_at: u64) -&gt; bool</code> &#96;0x978e70(config, clock, &amp;timer, &amp;out)&#96;: false when the config&#x27;s &#96;+4&#96; is 0. A timer at 0 or below gets &#96;RandomFixed(+8, +4)&#96; of stream 12 (false). Otherwise the step&#x27;s time (&#96;0xb17a60(clock)&#96;) is taken off it; while above 0, false. At 0 or below: of the weights &#96;+0..+4&#96; (bytes, total &#96;t&#96;), a draw &#96;r = step * t &gt;&gt; 32&#96; (0 when &#96;t&#96; · Вызовы и конструкции <code>read_u32, fb61e60, local, f1f1d4e0, write_u32, fb17a60</code>
- [L132](../../../engine/hots-replay-core/src/unit_timer.rs#L132) <code>fn Timers::read_u8(&amp;mut self, at: u64) -&gt; u8</code> Вызовы и конструкции <code>unwrap_or</code>
- [L135](../../../engine/hots-replay-core/src/unit_timer.rs#L135) <code>fn Timers::read_u32(&amp;mut self, at: u64) -&gt; u32</code> Вызовы и конструкции <code>unwrap_or</code>
- [L138](../../../engine/hots-replay-core/src/unit_timer.rs#L138) <code>fn Timers::write_u32(&amp;mut self, at: u64, value: u32)</code> Вызовы и конструкции <code>insert</code>
- [L141](../../../engine/hots-replay-core/src/unit_timer.rs#L141) <code>fn Timers::local(&amp;mut self, bytes: u32) -&gt; u64</code> Вызовы и конструкции <code>max</code>
- [L145](../../../engine/hots-replay-core/src/unit_timer.rs#L145) <code>fn Timers::fb61e60(&amp;mut self, _: u32) -&gt; u64</code> Вызовы и конструкции <code>any, call</code>
- [L152](../../../engine/hots-replay-core/src/unit_timer.rs#L152) <code>fn Timers::f1f1d4e0(&amp;mut self, _: u64, _: u32, _: u32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, insert</code>
- [L159](../../../engine/hots-replay-core/src/unit_timer.rs#L159) <code>fn Timers::f1f1cf40(&amp;mut self, _: u64) -&gt; u32</code> Вызовы и конструкции <code>call</code>
- [L165](../../../engine/hots-replay-core/src/unit_timer.rs#L165) <code>fn Timers::fb17a60(&amp;mut self, _: u64, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L173](../../../engine/hots-replay-core/src/unit_timer.rs#L173) <code>pub(crate) fn check_timer(run: &amp;Run)</code> Вызовы и конструкции <code>any, insert, is_empty, has, timer_pick, check</code>
- [L187](../../../engine/hots-replay-core/src/unit_timer.rs#L187) <code>fn timers_in_the_trace_format()</code> Вызовы и конструкции <code>check_timer, parse</code>
- [L195](../../../engine/hots-replay-core/src/unit_timer.rs#L195) <code>fn the_weighted_pick()</code> Вызовы и конструкции <code>insert, timer_pick</code>

## [engine/hots-replay-core/src/unit_update.rs](../../../engine/hots-replay-core/src/unit_update.rs)

The unit update &#96;0x999160&#96; (Base98785), called by the unit pass ([&#96;crate::unit_pass&#96;], walk 2) for every unit

Типы и модули <code>UnitUpdateHost, tests</code>

- [L27](../../../engine/hots-replay-core/src/unit_update.rs#L27) <code>pub fn life_timer(timer: i32, dt: i32) -&gt; i32</code> ! The unit update &#96;0x999160&#96; (Base98785), called by the unit pass ([&#96;crate::unit_pass&#96;], walk 2) for every unit ! whose time has come: the life timers, the fixed chain of component updates, the order queue&#x27;s answer and the idle ! timer, then the tail call &#96;0xaac220&#96;. The functions it calls stay behind [&#96;UnitUpdateHost&#96;]. ! ! [се · Вызовы и конструкции <code>wrapping_add</code>
- [L37](../../../engine/hots-replay-core/src/unit_update.rs#L37) <code>fn u8_at(&amp;mut self, unit: Self::Unit, offset: u32) -&gt; u8;</code>
- [L38](../../../engine/hots-replay-core/src/unit_update.rs#L38) <code>fn set_u8_at(&amp;mut self, unit: Self::Unit, offset: u32, value: u8);</code>
- [L39](../../../engine/hots-replay-core/src/unit_update.rs#L39) <code>fn i32_at(&amp;mut self, unit: Self::Unit, offset: u32) -&gt; i32;</code>
- [L40](../../../engine/hots-replay-core/src/unit_update.rs#L40) <code>fn set_i32_at(&amp;mut self, unit: Self::Unit, offset: u32, value: i32);</code>
- [L43](../../../engine/hots-replay-core/src/unit_update.rs#L43) <code>fn step_time(&amp;mut self, unit: Self::Unit, second: bool) -&gt; i32;</code> &#96;*0xb17a60(unit + 0x294, tmp)&#96; (the call at &#96;0x99918c&#96; / &#96;0x9991bd&#96;).
- [L44](../../../engine/hots-replay-core/src/unit_update.rs#L44) <code>fn b89670(&amp;mut self, unit: Self::Unit);</code>
- [L45](../../../engine/hots-replay-core/src/unit_update.rs#L45) <code>fn movement_state(&amp;mut self, unit: Self::Unit);</code>
- [L46](../../../engine/hots-replay-core/src/unit_update.rs#L46) <code>fn b99a660(&amp;mut self, unit: Self::Unit);</code> 0xb79f80
- [L47](../../../engine/hots-replay-core/src/unit_update.rs#L47) <code>fn b99ee80(&amp;mut self, unit: Self::Unit);</code> 0x99a660(unit, 0)
- [L48](../../../engine/hots-replay-core/src/unit_update.rs#L48) <code>fn b8df50(&amp;mut self, unit: Self::Unit);</code>
- [L49](../../../engine/hots-replay-core/src/unit_update.rs#L49) <code>fn components(&amp;mut self, unit: Self::Unit);</code>
- [L50](../../../engine/hots-replay-core/src/unit_update.rs#L50) <code>fn behaviors(&amp;mut self, unit: Self::Unit);</code> 0x9b6860
- [L51](../../../engine/hots-replay-core/src/unit_update.rs#L51) <code>fn b9bbd70(&amp;mut self, unit: Self::Unit) -&gt; bool;</code> 0xa5a570(unit + 0x148)
- [L52](../../../engine/hots-replay-core/src/unit_update.rs#L52) <code>fn b774f0(&amp;mut self, unit: Self::Unit);</code>
- [L53](../../../engine/hots-replay-core/src/unit_update.rs#L53) <code>fn order_queue(&amp;mut self, unit: Self::Unit);</code>
- [L55](../../../engine/hots-replay-core/src/unit_update.rs#L55) <code>fn head_order_answer(&amp;mut self, unit: Self::Unit) -&gt; Option&lt;bool&gt;;</code> 0xb8c760 The head order&#x27;s &#96;vt + 0x70&#96;; &#96;None&#96; = no order (&#96;[unit + 0x130] == 0&#96;).
- [L57](../../../engine/hots-replay-core/src/unit_update.rs#L57) <code>fn idle_allowed(&amp;mut self, unit: Self::Unit) -&gt; bool;</code> Bit 9 of &#96;[0x9bad60(unit) + 0x40]&#96;.
- [L59](../../../engine/hots-replay-core/src/unit_update.rs#L59) <code>fn idle_timer(&amp;mut self, unit: Self::Unit, link: u32) -&gt; Option&lt;i32&gt;;</code> &#96;0x978e70(link + 0x848, unit + 0x294, unit + 0x90, &amp;out)&#96;: &#96;Some(out)&#96; when it fires.
- [L60](../../../engine/hots-replay-core/src/unit_update.rs#L60) <code>fn idle_fire(&amp;mut self, unit: Self::Unit, value: i32);</code>
- [L61](../../../engine/hots-replay-core/src/unit_update.rs#L61) <code>fn tail(&amp;mut self, unit: Self::Unit);</code> 0x992b20
- [L65](../../../engine/hots-replay-core/src/unit_update.rs#L65) <code>pub fn update_unit&lt;H: UnitUpdateHost&gt;(host: &amp;mut H, u: H::Unit)</code> The whole update &#96;0x999160&#96;. · Вызовы и конструкции <code>u8_at, set_u8_at, step_time, life_timer, i32_at, set_i32_at</code>
- [L127](../../../engine/hots-replay-core/src/unit_update.rs#L127) <code>fn life_timer_like_the_code()</code> Вызовы и конструкции <code>life_timer</code>
- [L142](../../../engine/hots-replay-core/src/unit_update.rs#L142) <code>fn Recorder::has(&amp;self, site: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L149](../../../engine/hots-replay-core/src/unit_update.rs#L149) <code>fn Recorder::u8_at(&amp;mut self, _: (), o: u32) -&gt; u8</code> Вызовы и конструкции <code>has</code>
- [L159](../../../engine/hots-replay-core/src/unit_update.rs#L159) <code>fn Recorder::set_u8_at(&amp;mut self, _: (), _: u32, _: u8)</code>
- [L160](../../../engine/hots-replay-core/src/unit_update.rs#L160) <code>fn Recorder::i32_at(&amp;mut self, _: (), _: u32) -&gt; i32</code>
- [L163](../../../engine/hots-replay-core/src/unit_update.rs#L163) <code>fn Recorder::set_i32_at(&amp;mut self, _: (), _: u32, _: i32)</code>
- [L164](../../../engine/hots-replay-core/src/unit_update.rs#L164) <code>fn Recorder::step_time(&amp;mut self, _: (), second: bool) -&gt; i32</code>
- [L168](../../../engine/hots-replay-core/src/unit_update.rs#L168) <code>fn Recorder::b89670(&amp;mut self, _: ())</code>
- [L171](../../../engine/hots-replay-core/src/unit_update.rs#L171) <code>fn Recorder::movement_state(&amp;mut self, _: ())</code>
- [L174](../../../engine/hots-replay-core/src/unit_update.rs#L174) <code>fn Recorder::b99a660(&amp;mut self, _: ())</code>
- [L177](../../../engine/hots-replay-core/src/unit_update.rs#L177) <code>fn Recorder::b99ee80(&amp;mut self, _: ())</code>
- [L180](../../../engine/hots-replay-core/src/unit_update.rs#L180) <code>fn Recorder::b8df50(&amp;mut self, _: ())</code>
- [L183](../../../engine/hots-replay-core/src/unit_update.rs#L183) <code>fn Recorder::components(&amp;mut self, _: ())</code>
- [L186](../../../engine/hots-replay-core/src/unit_update.rs#L186) <code>fn Recorder::behaviors(&amp;mut self, _: ())</code>
- [L189](../../../engine/hots-replay-core/src/unit_update.rs#L189) <code>fn Recorder::b9bbd70(&amp;mut self, _: ()) -&gt; bool</code> Вызовы и конструкции <code>has</code>
- [L193](../../../engine/hots-replay-core/src/unit_update.rs#L193) <code>fn Recorder::b774f0(&amp;mut self, _: ())</code>
- [L196](../../../engine/hots-replay-core/src/unit_update.rs#L196) <code>fn Recorder::order_queue(&amp;mut self, _: ())</code>
- [L199](../../../engine/hots-replay-core/src/unit_update.rs#L199) <code>fn Recorder::head_order_answer(&amp;mut self, _: ()) -&gt; Option&lt;bool&gt;</code> Вызовы и конструкции <code>copied, find, has</code>
- [L204](../../../engine/hots-replay-core/src/unit_update.rs#L204) <code>fn Recorder::idle_allowed(&amp;mut self, _: ()) -&gt; bool</code> Вызовы и конструкции <code>has</code>
- [L208](../../../engine/hots-replay-core/src/unit_update.rs#L208) <code>fn Recorder::idle_timer(&amp;mut self, _: (), _: u32) -&gt; Option&lt;i32&gt;</code> Вызовы и конструкции <code>has, then_some</code>
- [L212](../../../engine/hots-replay-core/src/unit_update.rs#L212) <code>fn Recorder::idle_fire(&amp;mut self, _: (), _: i32)</code>
- [L215](../../../engine/hots-replay-core/src/unit_update.rs#L215) <code>fn Recorder::tail(&amp;mut self, _: ())</code>
- [L219](../../../engine/hots-replay-core/src/unit_update.rs#L219) <code>pub(crate) fn check_update(run: &amp;Run)</code> One traced update replayed (panics on a mismatch). · Вызовы и конструкции <code>own_calls, into_iter, filter, update_unit, assert_same_calls</code>
- [L228](../../../engine/hots-replay-core/src/unit_update.rs#L228) <code>fn updates_in_the_trace_format()</code> Вызовы и конструкции <code>parse, check_update</code>

## [engine/hots-replay-core/src/unit_weapons.rs](../../../engine/hots-replay-core/src/unit_weapons.rs)

The attack ability&#x27;s tick &#96;0xb927f0&#96; (its &#96;vt + 0xb0&#96;, called by the components step [&#96;crate::unit_components&#96;])

Типы и модули <code>AttackHost, WeaponsHost, tests</code>

- [L26](../../../engine/hots-replay-core/src/unit_weapons.rs#L26) <code>fn flags(&amp;mut self) -&gt; u32;</code>
- [L27](../../../engine/hots-replay-core/src/unit_weapons.rs#L27) <code>fn set_flags(&amp;mut self, v: u32);</code> ability + 0x18
- [L28](../../../engine/hots-replay-core/src/unit_weapons.rs#L28) <code>fn set_6c(&amp;mut self, v: u32);</code>
- [L29](../../../engine/hots-replay-core/src/unit_weapons.rs#L29) <code>fn has_owner(&amp;mut self) -&gt; bool;</code>
- [L30](../../../engine/hots-replay-core/src/unit_weapons.rs#L30) <code>fn mask(&amp;mut self) -&gt; u64;</code> ability + 0x20 != 0
- [L31](../../../engine/hots-replay-core/src/unit_weapons.rs#L31) <code>fn turrets(&amp;mut self) -&gt; bool;</code> container + 0
- [L32](../../../engine/hots-replay-core/src/unit_weapons.rs#L32) <code>fn b15780(&amp;mut self);</code> container + 8 &amp; 1
- [L34](../../../engine/hots-replay-core/src/unit_weapons.rs#L34) <code>fn target(&amp;mut self, second: bool) -&gt; bool;</code> &#96;0xb916f0(ability)&#96;: the head attack order&#x27;s target (&#96;false&#96; = 0); &#96;second&#96; = the call at &#96;0xb92869&#96;.
- [L35](../../../engine/hots-replay-core/src/unit_weapons.rs#L35) <code>fn b15650(&amp;mut self, at: u32);</code>
- [L36](../../../engine/hots-replay-core/src/unit_weapons.rs#L36) <code>fn b155e0(&amp;mut self);</code>
- [L37](../../../engine/hots-replay-core/src/unit_weapons.rs#L37) <code>fn follow(&amp;mut self);</code>
- [L38](../../../engine/hots-replay-core/src/unit_weapons.rs#L38) <code>fn weapons_tick(&amp;mut self) -&gt; bool;</code> 0xbbc7d0(container, target)
- [L39](../../../engine/hots-replay-core/src/unit_weapons.rs#L39) <code>fn turrets_tick(&amp;mut self);</code> 0xbbce50(container)
- [L40](../../../engine/hots-replay-core/src/unit_weapons.rs#L40) <code>fn bbbb00(&amp;mut self, at: u32);</code> 0xbbc3e0(container, owner, target)
- [L41](../../../engine/hots-replay-core/src/unit_weapons.rs#L41) <code>fn bbb730(&amp;mut self);</code>
- [L45](../../../engine/hots-replay-core/src/unit_weapons.rs#L45) <code>pub fn attack_tick&lt;H: AttackHost&gt;(h: &amp;mut H)</code> The whole tick &#96;0xb927f0&#96;. · Вызовы и конструкции <code>b15780, target, flags, set_flags, b15650, set_6c</code>
- [L90](../../../engine/hots-replay-core/src/unit_weapons.rs#L90) <code>fn mask(&amp;mut self) -&gt; u64;</code>
- [L91](../../../engine/hots-replay-core/src/unit_weapons.rs#L91) <code>fn set_mask(&amp;mut self, v: u64);</code>
- [L92](../../../engine/hots-replay-core/src/unit_weapons.rs#L92) <code>fn counter(&amp;mut self) -&gt; u8;</code>
- [L93](../../../engine/hots-replay-core/src/unit_weapons.rs#L93) <code>fn current(&amp;mut self) -&gt; u8;</code> +0xc
- [L94](../../../engine/hots-replay-core/src/unit_weapons.rs#L94) <code>fn set_current(&amp;mut self, v: u8);</code> +0xd
- [L95](../../../engine/hots-replay-core/src/unit_weapons.rs#L95) <code>fn sync(&amp;mut self) -&gt; u8;</code>
- [L96](../../../engine/hots-replay-core/src/unit_weapons.rs#L96) <code>fn set_sync(&amp;mut self, v: u8);</code> +0xe
- [L97](../../../engine/hots-replay-core/src/unit_weapons.rs#L97) <code>fn count(&amp;mut self) -&gt; u8;</code>
- [L98](../../../engine/hots-replay-core/src/unit_weapons.rs#L98) <code>fn start(&amp;mut self, w: usize) -&gt; u32;</code> +0x10
- [L99](../../../engine/hots-replay-core/src/unit_weapons.rs#L99) <code>fn weapon_flags(&amp;mut self, w: usize) -&gt; u32;</code> weapon + 0x18
- [L100](../../../engine/hots-replay-core/src/unit_weapons.rs#L100) <code>fn sync_source(&amp;mut self, w: usize) -&gt; bool;</code> weapon + 0x50
- [L102](../../../engine/hots-replay-core/src/unit_weapons.rs#L102) <code>fn period_base(&amp;mut self, w: usize) -&gt; i32;</code> weapon + 0x52 &amp; 1 &#96;sext(record + 0xf0)&#96; of the weapon&#x27;s link.
- [L103](../../../engine/hots-replay-core/src/unit_weapons.rs#L103) <code>fn game_time(&amp;mut self) -&gt; u32;</code>
- [L105](../../../engine/hots-replay-core/src/unit_weapons.rs#L105) <code>fn tick(&amp;mut self, w: usize, act: bool);</code> 0x980420 &#96;vt + 0x60(weapon, act, 1)&#96;: the weapon&#x27;s own tick.
- [L106](../../../engine/hots-replay-core/src/unit_weapons.rs#L106) <code>fn enabled(&amp;mut self, w: usize, at: u32) -&gt; bool;</code>
- [L107](../../../engine/hots-replay-core/src/unit_weapons.rs#L107) <code>fn v88(&amp;mut self, w: usize, at: u32) -&gt; bool;</code> 0xbddc10
- [L108](../../../engine/hots-replay-core/src/unit_weapons.rs#L108) <code>fn ranged_value(&amp;mut self, w: usize, at: u32) -&gt; i32;</code> vt + 0x88
- [L109](../../../engine/hots-replay-core/src/unit_weapons.rs#L109) <code>fn align(&amp;mut self, w: usize, top: i32, any: bool);</code> *0xbdc820(weapon, &amp;out)
- [L111](../../../engine/hots-replay-core/src/unit_weapons.rs#L111) <code>fn speed(&amp;mut self, w: usize, at: u32) -&gt; i32;</code> 0xbde220 &#96;sext([0xbda090(weapon) + 0x78])&#96;: the speed.
- [L112](../../../engine/hots-replay-core/src/unit_weapons.rs#L112) <code>fn set_period(&amp;mut self, w: usize, period: i32, v88: bool);</code>
- [L115](../../../engine/hots-replay-core/src/unit_weapons.rs#L115) <code>fn set_bit&lt;H: WeaponsHost + ?Sized&gt;(h: &amp;mut H, i: usize, on: bool)</code> Вызовы и конструкции <code>mask, set_mask</code>
- [L122](../../../engine/hots-replay-core/src/unit_weapons.rs#L122) <code>pub fn weapon_period(base: i32, speed: i32) -&gt; i64</code> &#96;(base &lt;&lt; 12) / speed&#96;, 64-bit signed (&#96;0xbbd0b8&#96;, &#96;0xbbd150&#96;).
- [L127](../../../engine/hots-replay-core/src/unit_weapons.rs#L127) <code>pub fn weapons_tick&lt;H: WeaponsHost&gt;(h: &amp;mut H) -&gt; bool</code> The whole weapons tick &#96;0xbbce50&#96;; &#96;false&#96; when a weapon&#x27;s tick changed the container (counter &#96;+0xc&#96;). · Вызовы и конструкции <code>current, count, mask, set_current, let, start</code>
- [L222](../../../engine/hots-replay-core/src/unit_weapons.rs#L222) <code>fn period_like_the_code()</code> Вызовы и конструкции <code>weapon_period</code>
- [L230](../../../engine/hots-replay-core/src/unit_weapons.rs#L230) <code>fn own(run: &amp;Run, range: std::ops::Range&lt;u32&gt;) -&gt; Vec&lt;Call&gt;</code> Вызовы и конструкции <code>own_calls, into_iter, filter</code>
- [L245](../../../engine/hots-replay-core/src/unit_weapons.rs#L245) <code>fn Attack::has(&amp;self, site: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L251](../../../engine/hots-replay-core/src/unit_weapons.rs#L251) <code>fn Attack::flags(&amp;mut self) -&gt; u32</code>
- [L254](../../../engine/hots-replay-core/src/unit_weapons.rs#L254) <code>fn Attack::set_flags(&amp;mut self, v: u32)</code>
- [L257](../../../engine/hots-replay-core/src/unit_weapons.rs#L257) <code>fn Attack::set_6c(&amp;mut self, _: u32)</code>
- [L258](../../../engine/hots-replay-core/src/unit_weapons.rs#L258) <code>fn Attack::has_owner(&amp;mut self) -&gt; bool</code> Вызовы и конструкции <code>has</code>
- [L261](../../../engine/hots-replay-core/src/unit_weapons.rs#L261) <code>fn Attack::mask(&amp;mut self) -&gt; u64</code> Вызовы и конструкции <code>has</code>
- [L264](../../../engine/hots-replay-core/src/unit_weapons.rs#L264) <code>fn Attack::turrets(&amp;mut self) -&gt; bool</code> Вызовы и конструкции <code>has</code>
- [L267](../../../engine/hots-replay-core/src/unit_weapons.rs#L267) <code>fn Attack::b15780(&amp;mut self)</code>
- [L270](../../../engine/hots-replay-core/src/unit_weapons.rs#L270) <code>fn Attack::target(&amp;mut self, second: bool) -&gt; bool</code> Вызовы и конструкции <code>has</code>
- [L274](../../../engine/hots-replay-core/src/unit_weapons.rs#L274) <code>fn Attack::b15650(&amp;mut self, at: u32)</code>
- [L277](../../../engine/hots-replay-core/src/unit_weapons.rs#L277) <code>fn Attack::b155e0(&amp;mut self)</code>
- [L280](../../../engine/hots-replay-core/src/unit_weapons.rs#L280) <code>fn Attack::follow(&amp;mut self)</code>
- [L283](../../../engine/hots-replay-core/src/unit_weapons.rs#L283) <code>fn Attack::weapons_tick(&amp;mut self) -&gt; bool</code>
- [L288](../../../engine/hots-replay-core/src/unit_weapons.rs#L288) <code>fn Attack::turrets_tick(&amp;mut self)</code>
- [L291](../../../engine/hots-replay-core/src/unit_weapons.rs#L291) <code>fn Attack::bbbb00(&amp;mut self, at: u32)</code>
- [L294](../../../engine/hots-replay-core/src/unit_weapons.rs#L294) <code>fn Attack::bbb730(&amp;mut self)</code>
- [L299](../../../engine/hots-replay-core/src/unit_weapons.rs#L299) <code>pub(crate) fn check_attack(run: &amp;Run)</code> Вызовы и конструкции <code>own, any, has, attack_tick, assert_same_calls</code>
- [L331](../../../engine/hots-replay-core/src/unit_weapons.rs#L331) <code>fn Weapons::mask(&amp;mut self) -&gt; u64</code>
- [L334](../../../engine/hots-replay-core/src/unit_weapons.rs#L334) <code>fn Weapons::set_mask(&amp;mut self, v: u64)</code>
- [L337](../../../engine/hots-replay-core/src/unit_weapons.rs#L337) <code>fn Weapons::counter(&amp;mut self) -&gt; u8</code>
- [L340](../../../engine/hots-replay-core/src/unit_weapons.rs#L340) <code>fn Weapons::current(&amp;mut self) -&gt; u8</code>
- [L343](../../../engine/hots-replay-core/src/unit_weapons.rs#L343) <code>fn Weapons::set_current(&amp;mut self, v: u8)</code>
- [L346](../../../engine/hots-replay-core/src/unit_weapons.rs#L346) <code>fn Weapons::sync(&amp;mut self) -&gt; u8</code>
- [L349](../../../engine/hots-replay-core/src/unit_weapons.rs#L349) <code>fn Weapons::set_sync(&amp;mut self, v: u8)</code>
- [L352](../../../engine/hots-replay-core/src/unit_weapons.rs#L352) <code>fn Weapons::count(&amp;mut self) -&gt; u8</code>
- [L355](../../../engine/hots-replay-core/src/unit_weapons.rs#L355) <code>fn Weapons::start(&amp;mut self, w: usize) -&gt; u32</code>
- [L358](../../../engine/hots-replay-core/src/unit_weapons.rs#L358) <code>fn Weapons::weapon_flags(&amp;mut self, w: usize) -&gt; u32</code>
- [L361](../../../engine/hots-replay-core/src/unit_weapons.rs#L361) <code>fn Weapons::sync_source(&amp;mut self, _: usize) -&gt; bool</code>
- [L364](../../../engine/hots-replay-core/src/unit_weapons.rs#L364) <code>fn Weapons::period_base(&amp;mut self, _: usize) -&gt; i32</code>
- [L367](../../../engine/hots-replay-core/src/unit_weapons.rs#L367) <code>fn Weapons::game_time(&amp;mut self) -&gt; u32</code>
- [L371](../../../engine/hots-replay-core/src/unit_weapons.rs#L371) <code>fn Weapons::tick(&amp;mut self, _: usize, _: bool)</code>
- [L374](../../../engine/hots-replay-core/src/unit_weapons.rs#L374) <code>fn Weapons::enabled(&amp;mut self, _: usize, at: u32) -&gt; bool</code>
- [L378](../../../engine/hots-replay-core/src/unit_weapons.rs#L378) <code>fn Weapons::v88(&amp;mut self, _: usize, at: u32) -&gt; bool</code>
- [L382](../../../engine/hots-replay-core/src/unit_weapons.rs#L382) <code>fn Weapons::ranged_value(&amp;mut self, _: usize, at: u32) -&gt; i32</code>
- [L386](../../../engine/hots-replay-core/src/unit_weapons.rs#L386) <code>fn Weapons::align(&amp;mut self, _: usize, _: i32, _: bool)</code>
- [L389](../../../engine/hots-replay-core/src/unit_weapons.rs#L389) <code>fn Weapons::speed(&amp;mut self, _: usize, _: u32) -&gt; i32</code>
- [L392](../../../engine/hots-replay-core/src/unit_weapons.rs#L392) <code>fn Weapons::set_period(&amp;mut self, _: usize, _: i32, _: bool)</code>
- [L397](../../../engine/hots-replay-core/src/unit_weapons.rs#L397) <code>pub(crate) fn check_weapons(run: &amp;Run)</code> Вызовы и конструкции <code>own, any, find, map_or, filter, count</code>
- [L423](../../../engine/hots-replay-core/src/unit_weapons.rs#L423) <code>fn ticks_in_the_trace_format()</code> Вызовы и конструкции <code>parse, check_attack, check_weapons</code>

## [engine/hots-replay-core/src/weapon_fire.rs](../../../engine/hots-replay-core/src/weapon_fire.rs)

The weapon&#x27;s fire &#96;0xbdc9e0(w, target)&#96; (Base98785), called by the attack step

Типы и модули <code>FireHost, tests</code>

- [L20](../../../engine/hots-replay-core/src/weapon_fire.rs#L20) <code>fn weapon_u32(&amp;mut self, w: Self::Weapon, offset: u32) -&gt; u32;</code>
- [L21](../../../engine/hots-replay-core/src/weapon_fire.rs#L21) <code>fn set_weapon_u32(&amp;mut self, w: Self::Weapon, offset: u32, value: u32);</code>
- [L23](../../../engine/hots-replay-core/src/weapon_fire.rs#L23) <code>fn target_id(&amp;mut self, t: &amp;Self::Target) -&gt; u32;</code> The target&#x27;s u32 &#96;+0x0&#96; (the unit id), byte &#96;+0x20&#96; (bit 5: a unit target, bit 6: a unit is set).
- [L24](../../../engine/hots-replay-core/src/weapon_fire.rs#L24) <code>fn target_flags(&amp;mut self, t: &amp;Self::Target) -&gt; u8;</code>
- [L26](../../../engine/hots-replay-core/src/weapon_fire.rs#L26) <code>fn record_u8(&amp;mut self, w: Self::Weapon, offset: u32) -&gt; u8;</code> The weapon link&#x27;s record (&#96;[w + 8]&#96;): its byte / u64 at &#96;offset&#96;.
- [L27](../../../engine/hots-replay-core/src/weapon_fire.rs#L27) <code>fn record_u64(&amp;mut self, w: Self::Weapon, offset: u32) -&gt; u64;</code>
- [L29](../../../engine/hots-replay-core/src/weapon_fire.rs#L29) <code>fn unit_id(&amp;mut self, w: Self::Weapon) -&gt; u32;</code> &#96;[[w + 0x10] + 0x10]&#96; (the unit&#x27;s id).
- [L32](../../../engine/hots-replay-core/src/weapon_fire.rs#L32) <code>fn c57280(&amp;mut self, w: Self::Weapon) -&gt; bool;</code> &#96;0xc57280([w + 0x10])&#96;.
- [L34](../../../engine/hots-replay-core/src/weapon_fire.rs#L34) <code>fn target_unit(&amp;mut self, t: &amp;Self::Target) -&gt; u64;</code> &#96;0x63f2d0(t)&#96;: the target&#x27;s unit (0 = none).
- [L36](../../../engine/hots-replay-core/src/weapon_fire.rs#L36) <code>fn effect_handle(&amp;mut self, w: Self::Weapon, id: u64) -&gt; u64;</code> &#96;0x201f7b0(&amp;handle, &amp;id, &amp;unit +0x5e, 0)&#96; from the handle &#96;0x10&#96;: the effect handle (low 5 bits an index).
- [L38](../../../engine/hots-replay-core/src/weapon_fire.rs#L38) <code>fn drop_handle(&amp;mut self, handle: u64);</code> The handle released (&#96;0x16046d0&#96; when its count drops to 0).
- [L40](../../../engine/hots-replay-core/src/weapon_fire.rs#L40) <code>fn b221d0(&amp;mut self, handle: u64) -&gt; Option&lt;u32&gt;;</code> &#96;0xb221d0(handle)&#96;: &#96;Some(*result)&#96; when not null.
- [L42](../../../engine/hots-replay-core/src/weapon_fire.rs#L42) <code>fn adcec0(&amp;mut self, w: Self::Weapon, target_id: u32, unit_id: u32);</code> &#96;0xadcec0(&amp;target id, &amp;unit id, 0x2020ae0(w + 8, &amp;tmp))&#96;.
- [L45](../../../engine/hots-replay-core/src/weapon_fire.rs#L45) <code>fn new_context(&amp;mut self, w: Self::Weapon) -&gt; u64;</code> The context: a local target of the unit (&#96;{0, 0x10, 0x63d3c0(..), 0x40000000, 0xf, 0}&#96;, &#96;0x63ef50(&amp;local, unit)&#96;, &#96;0xa22f20(&amp;local, unit)&#96;), &#96;0x9b2bb0(&amp;ctx, &amp;local, 1, 1, 1, 0)&#96;, the local released.
- [L46](../../../engine/hots-replay-core/src/weapon_fire.rs#L46) <code>fn ctx_add_u32(&amp;mut self, ctx: u64, offset: u32, delta: u32);</code>
- [L47](../../../engine/hots-replay-core/src/weapon_fire.rs#L47) <code>fn ctx_set_u8(&amp;mut self, ctx: u64, offset: u32, value: u8);</code>
- [L49](../../../engine/hots-replay-core/src/weapon_fire.rs#L49) <code>fn ctx_set_unit(&amp;mut self, ctx: u64, w: Self::Weapon);</code> &#96;0x63ef50(ctx + 0x58, [w + 0x10])&#96;.
- [L51](../../../engine/hots-replay-core/src/weapon_fire.rs#L51) <code>fn a234e0(&amp;mut self, ctx: u64);</code> &#96;0xa234e0(ctx)&#96;.
- [L53](../../../engine/hots-replay-core/src/weapon_fire.rs#L53) <code>fn ctx_set_target(&amp;mut self, ctx: u64, t: &amp;Self::Target);</code> &#96;ctx + 0xa8&#96; = the target (u32, handle &#96;0x6474b0&#96;, u16 &#96;+0x20&#96;, u8 &#96;+0x22&#96;).
- [L55](../../../engine/hots-replay-core/src/weapon_fire.rs#L55) <code>fn a23630(&amp;mut self, ctx: u64);</code> &#96;0xa23630(ctx)&#96;.
- [L57](../../../engine/hots-replay-core/src/weapon_fire.rs#L57) <code>fn a22ef0(&amp;mut self, ctx: u64, w: Self::Weapon);</code> &#96;0xa22ef0(ctx, w + 8)&#96;.
- [L59](../../../engine/hots-replay-core/src/weapon_fire.rs#L59) <code>fn a22820(&amp;mut self, ctx: u64, w: Self::Weapon);</code> &#96;0xa22820(ctx, w + 0x5c)&#96;.
- [L62](../../../engine/hots-replay-core/src/weapon_fire.rs#L62) <code>fn ctx_b6e740(&amp;mut self, ctx: u64, w: Self::Weapon);</code> &#96;0xb6e740([w + 0x10], record + 0x58)&#96; into the local &#96;{0, 0}&#96; (&#96;0xbf93b0&#96;), &#96;0xa22ce0(ctx, &amp;local)&#96;, &#96;0xbf93b0(&amp;local, 0)&#96;.
- [L64](../../../engine/hots-replay-core/src/weapon_fire.rs#L64) <code>fn effect_run(&amp;mut self, ctx: u64, id: u64);</code> &#96;0xb2f150(&amp;out, &amp;id, &amp;ctx)&#96;: the effect run.
- [L66](../../../engine/hots-replay-core/src/weapon_fire.rs#L66) <code>fn end_context(&amp;mut self, ctx: u64);</code> &#96;0x9b2ea0(&amp;ctx)&#96;.
- [L70](../../../engine/hots-replay-core/src/weapon_fire.rs#L70) <code>fn b30d10(&amp;mut self, ctx: u64);</code> 0xbdcf50 &#96;0xb30d10(owner + 8)&#96; (owner = &#96;[ctx + 0x50]&#96;).
- [L72](../../../engine/hots-replay-core/src/weapon_fire.rs#L72) <code>fn key_empty(&amp;mut self, key: u32) -&gt; bool;</code> &#96;0x634720(key)&#96;.
- [L75](../../../engine/hots-replay-core/src/weapon_fire.rs#L75) <code>fn add_tag(&amp;mut self, ctx: u64, key: u32, n: u32);</code> The tag &#96;{0, 0x634460(.., key), 0, [0x2f35c30], n}&#96; from &#96;0x634690()&#96; (and &#96;[0x2f35c20]&#96; = 8), added by &#96;0xa1f820(owner + 8, ..)&#96;.
- [L79](../../../engine/hots-replay-core/src/weapon_fire.rs#L79) <code>fn list_lookup(&amp;mut self, w: Self::Weapon, offset: u32, ctx: u64) -&gt; u64;</code> 0xbdc900 &#96;0x5f3950(list, &amp;out, owner +0x13c)&#96; (list = the link object &#96;+offset&#96;): &#96;out&#96; (0 = none).
- [L81](../../../engine/hots-replay-core/src/weapon_fire.rs#L81) <code>fn f2290(&amp;mut self, out: u64) -&gt; bool;</code> &#96;0x5f2290(&amp;out)&#96;.
- [L83](../../../engine/hots-replay-core/src/weapon_fire.rs#L83) <code>fn list_u32(&amp;mut self, w: Self::Weapon, offset: u32, field: u32) -&gt; u32;</code> The list&#x27;s count &#96;+0x8&#96;, flags &#96;+0xc&#96;, value &#96;+0x10&#96;.
- [L85](../../../engine/hots-replay-core/src/weapon_fire.rs#L85) <code>fn behavior_add(&amp;mut self, w: Self::Weapon, out: u64, ctx: u64);</code> &#96;0xa57760(unit + 0x148, &amp;out, ctx, unit)&#96;: the behavior added ([&#96;crate::effect_apply_behavior&#96;]).
- [L87](../../../engine/hots-replay-core/src/weapon_fire.rs#L87) <code>fn behavior_search(&amp;mut self, w: Self::Weapon, out: u64) -&gt; u64;</code> &#96;0xa963d0(unit, 3, &amp;out, 0)&#96;: the unit&#x27;s behavior (0 = none).
- [L89](../../../engine/hots-replay-core/src/weapon_fire.rs#L89) <code>fn behavior_kind(&amp;mut self, behavior: u64) -&gt; u32;</code> The behavior&#x27;s &#96;vt + 0x140&#96;.
- [L91](../../../engine/hots-replay-core/src/weapon_fire.rs#L91) <code>fn c1a830(&amp;mut self, behavior: u64, value: u32);</code> &#96;0xc1a830(behavior, value)&#96;.
- [L98](../../../engine/hots-replay-core/src/weapon_fire.rs#L98) <code>pub fn fire&lt;H: FireHost&gt;(h: &amp;mut H, w: H::Weapon, t: &amp;H::Target)</code> &#96;0xbdc9e0(w, t)&#96;: the fire. · Вызовы и конструкции <code>target_flags, weapon_u32, c57280, record_u8, target_unit, record_u64</code>
- [L146](../../../engine/hots-replay-core/src/weapon_fire.rs#L146) <code>pub fn tag&lt;H: FireHost&gt;(h: &amp;mut H, ctx: u64, key: u32, n: u32)</code> &#96;0xbdcf50(ctx, key, n)&#96;: the context&#x27;s owner tagged with &#96;key&#96; = &#96;n&#96;. · Вызовы и конструкции <code>b30d10, key_empty, add_tag</code>
- [L156](../../../engine/hots-replay-core/src/weapon_fire.rs#L156) <code>pub fn behaviors&lt;H: FireHost&gt;(h: &amp;mut H, w: H::Weapon, ctx: u64, list: u32)</code> &#96;0xbdc900(w, &amp;ctx, list)&#96;: the list&#x27;s behavior (&#96;+0x8&#96; times) on the unit; with flag &#96;+0xc &amp; 1&#96; a behavior of kind 3 already on the unit gets &#96;0xc1a830(.., +0x10)&#96;. · Вызовы и конструкции <code>list_lookup, f2290, list_u32, behavior_add, behavior_search, behavior_kind</code>
- [L190](../../../engine/hots-replay-core/src/weapon_fire.rs#L190) <code>fn Recorder::has(&amp;self, site: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L193](../../../engine/hots-replay-core/src/weapon_fire.rs#L193) <code>fn Recorder::call(&amp;mut self, site: u32, target: u32)</code>
- [L196](../../../engine/hots-replay-core/src/weapon_fire.rs#L196) <code>fn Recorder::virtual_call(&amp;mut self, site: u32)</code> Вызовы и конструкции <code>find, expect, call</code>
- [L202](../../../engine/hots-replay-core/src/weapon_fire.rs#L202) <code>fn Recorder::found(&amp;self) -&gt; bool</code> The list&#x27;s lookup found a behavior (the run after &#96;0x5f3950&#96; goes on) - per list, from the calls between the two lookups. · Вызовы и конструкции <code>enumerate, filter</code>
- [L213](../../../engine/hots-replay-core/src/weapon_fire.rs#L213) <code>fn Recorder::weapon_u32(&amp;mut self, _: (), o: u32) -&gt; u32</code>
- [L220](../../../engine/hots-replay-core/src/weapon_fire.rs#L220) <code>fn Recorder::set_weapon_u32(&amp;mut self, _: (), _: u32, _: u32)</code>
- [L221](../../../engine/hots-replay-core/src/weapon_fire.rs#L221) <code>fn Recorder::target_id(&amp;mut self, _: &amp;()) -&gt; u32</code> Вызовы и конструкции <code>has</code>
- [L224](../../../engine/hots-replay-core/src/weapon_fire.rs#L224) <code>fn Recorder::target_flags(&amp;mut self, _: &amp;()) -&gt; u8</code> Вызовы и конструкции <code>has</code>
- [L228](../../../engine/hots-replay-core/src/weapon_fire.rs#L228) <code>fn Recorder::record_u8(&amp;mut self, _: (), o: u32) -&gt; u8</code>
- [L232](../../../engine/hots-replay-core/src/weapon_fire.rs#L232) <code>fn Recorder::record_u64(&amp;mut self, _: (), _: u32) -&gt; u64</code>
- [L235](../../../engine/hots-replay-core/src/weapon_fire.rs#L235) <code>fn Recorder::unit_id(&amp;mut self, _: ()) -&gt; u32</code>
- [L238](../../../engine/hots-replay-core/src/weapon_fire.rs#L238) <code>fn Recorder::c57280(&amp;mut self, _: ()) -&gt; bool</code> Вызовы и конструкции <code>call</code>
- [L242](../../../engine/hots-replay-core/src/weapon_fire.rs#L242) <code>fn Recorder::target_unit(&amp;mut self, _: &amp;()) -&gt; u64</code> Вызовы и конструкции <code>call, has</code>
- [L246](../../../engine/hots-replay-core/src/weapon_fire.rs#L246) <code>fn Recorder::effect_handle(&amp;mut self, _: (), _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, has</code>
- [L250](../../../engine/hots-replay-core/src/weapon_fire.rs#L250) <code>fn Recorder::drop_handle(&amp;mut self, _: u64)</code>
- [L251](../../../engine/hots-replay-core/src/weapon_fire.rs#L251) <code>fn Recorder::b221d0(&amp;mut self, _: u64) -&gt; Option&lt;u32&gt;</code> Вызовы и конструкции <code>call</code>
- [L255](../../../engine/hots-replay-core/src/weapon_fire.rs#L255) <code>fn Recorder::adcec0(&amp;mut self, _: (), _: u32, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L259](../../../engine/hots-replay-core/src/weapon_fire.rs#L259) <code>fn Recorder::new_context(&amp;mut self, _: ()) -&gt; u64</code> Вызовы и конструкции <code>call</code>
- [L265](../../../engine/hots-replay-core/src/weapon_fire.rs#L265) <code>fn Recorder::ctx_add_u32(&amp;mut self, _: u64, _: u32, _: u32)</code>
- [L266](../../../engine/hots-replay-core/src/weapon_fire.rs#L266) <code>fn Recorder::ctx_set_u8(&amp;mut self, _: u64, _: u32, _: u8)</code>
- [L267](../../../engine/hots-replay-core/src/weapon_fire.rs#L267) <code>fn Recorder::ctx_set_unit(&amp;mut self, _: u64, _: ())</code> Вызовы и конструкции <code>call</code>
- [L270](../../../engine/hots-replay-core/src/weapon_fire.rs#L270) <code>fn Recorder::a234e0(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L273](../../../engine/hots-replay-core/src/weapon_fire.rs#L273) <code>fn Recorder::ctx_set_target(&amp;mut self, _: u64, _: &amp;())</code> Вызовы и конструкции <code>call</code>
- [L276](../../../engine/hots-replay-core/src/weapon_fire.rs#L276) <code>fn Recorder::a23630(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L279](../../../engine/hots-replay-core/src/weapon_fire.rs#L279) <code>fn Recorder::a22ef0(&amp;mut self, _: u64, _: ())</code> Вызовы и конструкции <code>call</code>
- [L282](../../../engine/hots-replay-core/src/weapon_fire.rs#L282) <code>fn Recorder::a22820(&amp;mut self, _: u64, _: ())</code> Вызовы и конструкции <code>call</code>
- [L285](../../../engine/hots-replay-core/src/weapon_fire.rs#L285) <code>fn Recorder::ctx_b6e740(&amp;mut self, _: u64, _: ())</code> Вызовы и конструкции <code>call</code>
- [L290](../../../engine/hots-replay-core/src/weapon_fire.rs#L290) <code>fn Recorder::effect_run(&amp;mut self, _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L293](../../../engine/hots-replay-core/src/weapon_fire.rs#L293) <code>fn Recorder::end_context(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L296](../../../engine/hots-replay-core/src/weapon_fire.rs#L296) <code>fn Recorder::b30d10(&amp;mut self, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L299](../../../engine/hots-replay-core/src/weapon_fire.rs#L299) <code>fn Recorder::key_empty(&amp;mut self, key: u32) -&gt; bool</code> Вызовы и конструкции <code>call, has</code>
- [L304](../../../engine/hots-replay-core/src/weapon_fire.rs#L304) <code>fn Recorder::add_tag(&amp;mut self, _: u64, _: u32, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L309](../../../engine/hots-replay-core/src/weapon_fire.rs#L309) <code>fn Recorder::list_lookup(&amp;mut self, _: (), list: u32, _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, found</code>
- [L314](../../../engine/hots-replay-core/src/weapon_fire.rs#L314) <code>fn Recorder::f2290(&amp;mut self, _: u64) -&gt; bool</code> Вызовы и конструкции <code>call, any</code>
- [L318](../../../engine/hots-replay-core/src/weapon_fire.rs#L318) <code>fn Recorder::list_u32(&amp;mut self, _: (), _: u32, field: u32) -&gt; u32</code> Вызовы и конструкции <code>filter, count, has</code>
- [L325](../../../engine/hots-replay-core/src/weapon_fire.rs#L325) <code>fn Recorder::behavior_add(&amp;mut self, _: (), _: u64, _: u64)</code> Вызовы и конструкции <code>call</code>
- [L328](../../../engine/hots-replay-core/src/weapon_fire.rs#L328) <code>fn Recorder::behavior_search(&amp;mut self, _: (), _: u64) -&gt; u64</code> Вызовы и конструкции <code>call, has</code>
- [L332](../../../engine/hots-replay-core/src/weapon_fire.rs#L332) <code>fn Recorder::behavior_kind(&amp;mut self, _: u64) -&gt; u32</code> Вызовы и конструкции <code>virtual_call, has</code>
- [L336](../../../engine/hots-replay-core/src/weapon_fire.rs#L336) <code>fn Recorder::c1a830(&amp;mut self, _: u64, _: u32)</code> Вызовы и конструкции <code>call</code>
- [L342](../../../engine/hots-replay-core/src/weapon_fire.rs#L342) <code>pub(crate) fn check_fire(run: &amp;Run)</code> One traced fire (its list with the calls of &#96;0xbdcf50&#96; and the two &#96;0xbdc900&#96; inside its page). · Вызовы и конструкции <code>call_list, fire, assert_same_calls</code>
- [L350](../../../engine/hots-replay-core/src/weapon_fire.rs#L350) <code>fn fires_in_the_trace_format()</code> Вызовы и конструкции <code>check_fire, parse</code>
