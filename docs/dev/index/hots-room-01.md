# Комнаты, подключения и обмен данными

[Все разделы](README.md)

## [native/hots-room/Cargo.toml](../../../native/hots-room/Cargo.toml)

Состав пакета, зависимости и параметры Cargo


## [native/hots-room/src/bin/room-probe.rs](../../../native/hots-room/src/bin/room-probe.rs)

Looks whether a rooms&#x27; server can be reached and how well, without the game.

- [L22](../../../native/hots-room/src/bin/room-probe.rs#L22) <code>fn row(name: &amp;str, mut all: Vec&lt;f32&gt;)</code> Вызовы и конструкции <code>is_empty, sort_by</code>
- [L31](../../../native/hots-room/src/bin/room-probe.rs#L31) <code>fn fold(bytes: &amp;[u8]) -&gt; u64</code> Вызовы и конструкции <code>fold, wrapping_mul</code>
- [L34](../../../native/hots-room/src/bin/room-probe.rs#L34) <code>fn main() -&gt; Result&lt;(), Box&lt;dyn std::error::Error&gt;&gt;</code> Вызовы и конструкции <code>args, skip, position, cloned, option, map_or</code>

## [native/hots-room/src/bin/room-server.rs](../../../native/hots-room/src/bin/room-server.rs)

room-server [--listen 0.0.0.0:7777] [--host NAME:PORT] [--data FOLDER] [--rooms N] [--pass-file FILE] [--teams]

- [L8](../../../native/hots-room/src/bin/room-server.rs#L8) <code>fn main() -&gt; Result&lt;(), Box&lt;dyn std::error::Error + Send + Sync&gt;&gt;</code> Вызовы и конструкции <code>args, position, cloned, option, unwrap_or, parse</code>

## [native/hots-room/src/client.rs](../../../native/hots-room/src/client.rs)

A client&#x27;s side: a thread of its own with the connection. The program gives it actions and takes news, both without waiting.

Типы и модули <code>Say, News, Tell, Client, Named, Round, Outbox, End</code>

- [L54](../../../native/hots-room/src/client.rs#L54) <code>pub fn Client::connect(invite: Invite, engine: u64, name: String, door: Door, tell: Tell) -&gt; Self</code> Вызовы и конструкции <code>let, unbounded_channel, name, spawn, new_current_thread, enable_all</code>
- [L68](../../../native/hots-room/src/client.rs#L68) <code>pub fn Client::say(&amp;self, what: Say)</code> Вызовы и конструкции <code>send</code>
- [L73](../../../native/hots-room/src/client.rs#L73) <code>fn Client::drop(&amp;mut self)</code> Вызовы и конструкции <code>say</code>
- [L82](../../../native/hots-room/src/client.rs#L82) <code>fn Named::verify_server_cert(&amp;self, certificate: &amp;rustls::pki_types::CertificateDer&lt;&#x27;_&gt;, _: &amp;[rustls::pki_types::CertificateDer&lt;&#x27;_&gt;], _: &amp;rustls::pki_types::ServerName&lt;&#x27;_&gt;, _: &amp;[u8], _: rustls::pki_types::UnixTime) -&gt; Result&lt;rustls::client::danger::ServerCertVerified, rustls::Error&gt;</code> Вызовы и конструкции <code>fingerprint, assertion, InvalidCertificate</code>
- [L89](../../../native/hots-room/src/client.rs#L89) <code>fn Named::verify_tls12_signature(&amp;self, _: &amp;[u8], _: &amp;rustls::pki_types::CertificateDer&lt;&#x27;_&gt;, _: &amp;rustls::DigitallySignedStruct) -&gt; Result&lt;rustls::client::danger::HandshakeSignatureValid, rustls::Error&gt;</code> Вызовы и конструкции <code>General</code>
- [L92](../../../native/hots-room/src/client.rs#L92) <code>fn Named::verify_tls13_signature(&amp;self, message: &amp;[u8], certificate: &amp;rustls::pki_types::CertificateDer&lt;&#x27;_&gt;, signed: &amp;rustls::DigitallySignedStruct) -&gt; Result&lt;rustls::client::danger::HandshakeSignatureValid, rustls::Error&gt;</code> Вызовы и конструкции <code>verify_tls13_signature</code>
- [L95](../../../native/hots-room/src/client.rs#L95) <code>fn Named::supported_verify_schemes(&amp;self) -&gt; Vec&lt;rustls::SignatureScheme&gt;</code> Вызовы и конструкции <code>supported_schemes</code>
- [L99](../../../native/hots-room/src/client.rs#L99) <code>pub(crate) fn config(print: &amp;str, alpn: &amp;[u8]) -&gt; Result&lt;quinn::ClientConfig, String&gt;</code> Вызовы и конструкции <code>provider, builder_with_provider, with_protocol_versions, map_err, to_string, dangerous</code>
- [L122](../../../native/hots-room/src/client.rs#L122) <code>fn Round::take(&amp;mut self, epoch: u32, frames: Vec&lt;Frame&gt;) -&gt; Vec&lt;Frame&gt;</code> Вызовы и конструкции <code>entry, or_insert, remove</code>
- [L146](../../../native/hots-room/src/client.rs#L146) <code>fn Outbox::taken(&amp;mut self, upto: u32)</code> Вызовы и конструкции <code>pop_front, is_some</code>
- [L151](../../../native/hots-room/src/client.rs#L151) <code>fn Outbox::datagram(&amp;self, epoch: u32, budget: usize) -&gt; Option&lt;Vec&lt;u8&gt;&gt;</code> Вызовы и конструкции <code>let, write, then, take, cloned</code>
- [L169](../../../native/hots-room/src/client.rs#L169) <code>async fn stay(invite: Invite, engine: u64, name: String, mut door: Door, mut hear: tide::UnboundedReceiver&lt;Say&gt;, tell: &amp;Tell) -&gt; String</code> Вызовы и конструкции <code>from_secs, config, let, now, once, Over</code>
- [L202](../../../native/hots-room/src/client.rs#L202) <code>pub fn words(no: No) -&gt; &amp;&#x27;static str</code>
- [L215](../../../native/hots-room/src/client.rs#L215) <code>pub(crate) async fn dial(invite: &amp;Invite, config: &amp;quinn::ClientConfig) -&gt; Result&lt;(quinn::Endpoint, quinn::Connection), Option&lt;String&gt;&gt;</code> A connection to the server an invitation names; else what the last of its addresses has answered, if anything. · Вызовы и конструкции <code>from_secs, spawn_blocking, to_socket_addrs, is_ipv4, client, connect_with</code>
- [L233](../../../native/hots-room/src/client.rs#L233) <code>async fn once(invite: &amp;Invite, config: &amp;quinn::ClientConfig, hello: &amp;Ask, hear: &amp;mut tide::UnboundedReceiver&lt;Say&gt;, tell: &amp;Tell, round: &amp;mut Round, door: &amp;mut Door, ins: &amp;mut bool) -&gt; End</code> Вызовы и конструкции <code>dial, open_bi, write_message, write, is_none, let</code>

## [native/hots-room/src/invite.rs](../../../native/hots-room/src/invite.rs)

&#96;host:port/CODE/FINGERPRINT&#96;: where the server is, which room, and the certificate it has to show. The certificate is the server&#x27;s own;

Типы и модули <code>Invite</code>

- [L19](../../../native/hots-room/src/invite.rs#L19) <code>fn Invite::fmt(&amp;self, f: &amp;mut std::fmt::Formatter) -&gt; std::fmt::Result</code>
- [L25](../../../native/hots-room/src/invite.rs#L25) <code>fn Invite::from_str(text: &amp;str) -&gt; Result&lt;Self, Self::Err&gt;</code> Вызовы и конструкции <code>trim, split, let, next, to_ascii_uppercase, bytes</code>
- [L37](../../../native/hots-room/src/invite.rs#L37) <code>pub fn random&lt;const N: usize&gt;() -&gt; [u8; N]</code> Вызовы и конструкции <code>fill, expect</code>
- [L43](../../../native/hots-room/src/invite.rs#L43) <code>pub fn new_code() -&gt; String</code> 40 random bits.
- [L46](../../../native/hots-room/src/invite.rs#L46) <code>pub fn fingerprint(certificate: &amp;[u8]) -&gt; String</code> Вызовы и конструкции <code>digest, let</code>

## [native/hots-room/src/lib.rs](../../../native/hots-room/src/lib.rs)

Rooms of the network sandbox. A coach opens one, his pupils come by an invitation. The server puts what everybody does into one order and

Типы и модули <code>client, invite, room, server, team, wire</code>


## [native/hots-room/src/room.rs](../../../native/hots-room/src/room.rs)

A room without a network and without a clock of its own: what comes in, what the turn of a loop makes of it, what goes out.

Типы и модули <code>Person, To, Out, Room</code>

- [L38](../../../native/hots-room/src/room.rs#L38) <code>fn Person::rate(&amp;self) -&gt; (f32, f32)</code>
- [L80](../../../native/hots-room/src/room.rs#L80) <code>pub fn Room::new(code: String, mode: Mode, start: Start, engine: u64, loops: u32) -&gt; Self</code> Вызовы и конструкции <code>then_some</code>
- [L85](../../../native/hots-room/src/room.rs#L85) <code>pub fn Room::on_own_land(mut self, bytes: u32) -&gt; Self</code> On a map of so many bytes that the coach sends next. It stands until he lets it go.
- [L90](../../../native/hots-room/src/room.rs#L90) <code>fn Room::has_its_land(&amp;self) -&gt; bool</code>
- [L93](../../../native/hots-room/src/room.rs#L93) <code>fn Room::send_land(&amp;mut self, id: MemberId)</code> Вызовы и конструкции <code>chunks, into_iter, enumerate, say, One</code>
- [L100](../../../native/hots-room/src/room.rs#L100) <code>pub fn Room::told(&amp;self) -&gt; crate::wire::Room</code>
- [L104](../../../native/hots-room/src/room.rs#L104) <code>pub fn Room::epoch(&amp;self) -&gt; u32</code>
- [L108](../../../native/hots-room/src/room.rs#L108) <code>pub fn Room::frames(&amp;self) -&gt; &amp;[Frame]</code> All frames of the round, one for every loop from 0 on.
- [L111](../../../native/hots-room/src/room.rs#L111) <code>pub fn Room::taken(&amp;self, id: MemberId) -&gt; u32</code> Вызовы и конструкции <code>person, map_or</code>
- [L115](../../../native/hots-room/src/room.rs#L115) <code>pub fn Room::is_over(&amp;self) -&gt; bool</code> It has ended: everybody has been told.
- [L119](../../../native/hots-room/src/room.rs#L119) <code>pub fn Room::empty_for(&amp;self) -&gt; u32</code> Turns since the last member went.
- [L122](../../../native/hots-room/src/room.rs#L122) <code>pub fn Room::set_code(&amp;mut self, code: String)</code>
- [L126](../../../native/hots-room/src/room.rs#L126) <code>fn Room::person(&amp;self, id: MemberId) -&gt; Option&lt;&amp;Person&gt;</code> Вызовы и конструкции <code>find</code>
- [L129](../../../native/hots-room/src/room.rs#L129) <code>fn Room::person_mut(&amp;mut self, id: MemberId) -&gt; Option&lt;&amp;mut Person&gt;</code> Вызовы и конструкции <code>iter_mut, find</code>
- [L132](../../../native/hots-room/src/room.rs#L132) <code>fn Room::say(&amp;mut self, to: To, tell: Tell)</code> Вызовы и конструкции <code>Out</code>
- [L135](../../../native/hots-room/src/room.rs#L135) <code>pub fn Room::is_coach(&amp;self, id: MemberId) -&gt; bool</code> Вызовы и конструкции <code>person, is_some_and</code>
- [L140](../../../native/hots-room/src/room.rs#L140) <code>pub fn Room::enter(&amp;mut self, name: &amp;str, engine: u64, key: [u8; 16]) -&gt; Result&lt;MemberId, No&gt;</code> Somebody new. The first one leads the room. · Вызовы и конструкции <code>position, remove, checked_add, ok_or, trim, chars</code>
- [L158](../../../native/hots-room/src/room.rs#L158) <code>pub fn Room::back(&amp;mut self, key: [u8; 16], engine: u64, epoch: u32, from: u32) -&gt; Result&lt;MemberId, No&gt;</code> Вызовы и конструкции <code>iter_mut, find, same, ok_or, clear, greet</code>
- [L170](../../../native/hots-room/src/room.rs#L170) <code>fn Room::greet(&amp;mut self, id: MemberId, from: u32)</code> The room as it is, and the whole round up to now: he goes through it as fast as he can. · Вызовы и конструкции <code>person, unwrap_or_default, say, One, is_coach, LandComes</code>
- [L186](../../../native/hots-room/src/room.rs#L186) <code>fn Room::send_frames(&amp;mut self, id: MemberId, from: u32)</code> Вызовы и конструкции <code>let, unwrap_or_default, size, is_empty, take, into_iter</code>
- [L205](../../../native/hots-room/src/room.rs#L205) <code>pub fn Room::gone(&amp;mut self, id: MemberId)</code> Вызовы и конструкции <code>person_mut, clear, let_go</code>
- [L215](../../../native/hots-room/src/room.rs#L215) <code>fn Room::let_go(&amp;mut self, slot: u8)</code> The button a player held is up. · Вызовы и конструкции <code>position</code>
- [L223](../../../native/hots-room/src/room.rs#L223) <code>pub fn Room::ask(&amp;mut self, id: MemberId, ask: Ask)</code> Вызовы и конструкции <code>person, give, err, state, min, filter</code>
- [L330](../../../native/hots-room/src/room.rs#L330) <code>fn Room::end(&amp;mut self)</code> Вызовы и конструкции <code>say</code>
- [L335](../../../native/hots-room/src/room.rs#L335) <code>fn Room::fill(&amp;mut self, done: Before, last: bool) -&gt; Result&lt;(), No&gt;</code> What was done before the room was opened becomes its first frames. The coach has them himself, whoever has come meanwhile gets them. · Вызовы и конструкции <code>ok_or, is_of_before, all, end, extend, take</code>
- [L367](../../../native/hots-room/src/room.rs#L367) <code>fn Room::give(&amp;mut self, who: MemberId, member: MemberId, slot: u8) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>is_coach, person, ok_or, side, filter, taken</code>
- [L401](../../../native/hots-room/src/room.rs#L401) <code>fn Room::reset(&amp;mut self)</code> The exercise from its mark; without one the match from its beginning. · Вызовы и конструкции <code>unwrap_or, truncate, sum, clear, min, say</code>
- [L419](../../../native/hots-room/src/room.rs#L419) <code>fn Room::state(&amp;mut self, id: MemberId, at: u32, sum: u64)</code> Вызовы и конструкции <code>person_mut, max, entry, or_default, any, filter</code>
- [L441](../../../native/hots-room/src/room.rs#L441) <code>pub fn Room::actions(&amp;mut self, id: MemberId, epoch: u32, first: u32, actions: Vec&lt;Done&gt;)</code> Actions of a member. What is out of turn or too much is left: he sends it again until it is said to be taken. · Вызовы и конструкции <code>let, person_mut, into_iter, enumerate, saturating_add, contains</code>
- [L479](../../../native/hots-room/src/room.rs#L479) <code>pub fn Room::turn(&amp;mut self) -&gt; bool</code> The turn of a loop, 16 times a second. True: a frame was closed. · Вызовы и конструкции <code>any, let, rate, min, end, wait_for</code>
- [L507](../../../native/hots-room/src/room.rs#L507) <code>fn Room::wait_for(&amp;mut self, reached: u32)</code> Вызовы и конструкции <code>filter, find, Waiting</code>
- [L533](../../../native/hots-room/src/room.rs#L533) <code>fn Room::close(&amp;mut self, at: u32)</code> Вызовы и конструкции <code>extend, enumerate, sort_unstable, person, size_of_action, contains_key</code>
- [L573](../../../native/hots-room/src/room.rs#L573) <code>fn size_of_action(done: &amp;Done) -&gt; usize</code> Вызовы и конструкции <code>write</code>
- [L576](../../../native/hots-room/src/room.rs#L576) <code>fn size(frame: &amp;Frame) -&gt; usize</code> Вызовы и конструкции <code>write</code>
- [L580](../../../native/hots-room/src/room.rs#L580) <code>fn same(a: &amp;[u8; 16], b: &amp;[u8; 16]) -&gt; bool</code> Takes as long wherever they differ. · Вызовы и конструкции <code>zip, fold</code>
- [L585](../../../native/hots-room/src/room.rs#L585) <code>pub fn pack(epoch: u32, taken: u32, frames: &amp;[Frame], budget: usize) -&gt; Option&lt;Vec&lt;u8&gt;&gt;</code> The newest frames that fit, one after the other; none: the newest alone is too long and goes by the stream. · Вызовы и конструкции <code>let, size, then, write, to_vec</code>

## [native/hots-room/src/server.rs](../../../native/hots-room/src/server.rs)

The server: QUIC connections, and one task for every room, which alone owns it.

Типы и модули <code>Rules, Identity, Event, Link, Hall, Shared</code>

- [L39](../../../native/hots-room/src/server.rs#L39) <code>fn Rules::default() -&gt; Self</code>
- [L50](../../../native/hots-room/src/server.rs#L50) <code>pub fn Identity::new() -&gt; Self</code> Вызовы и конструкции <code>generate_simple_self_signed, expect, der, to_vec, serialize_der</code>
- [L55](../../../native/hots-room/src/server.rs#L55) <code>pub fn Identity::of(folder: &amp;Path) -&gt; std::io::Result&lt;Self&gt;</code> The one of the folder, made at the first start: invitations go on being good after a restart. · Вызовы и конструкции <code>let, join, read, create_dir_all, write, create</code>
- [L70](../../../native/hots-room/src/server.rs#L70) <code>pub fn Identity::fingerprint(&amp;self) -&gt; String</code> Вызовы и конструкции <code>fingerprint</code>
- [L75](../../../native/hots-room/src/server.rs#L75) <code>fn Identity::default() -&gt; Self</code>
- [L93](../../../native/hots-room/src/server.rs#L93) <code>fn Link::say(&amp;self, bytes: Arc&lt;Vec&lt;u8&gt;&gt;)</code> Вызовы и конструкции <code>try_send, is_err, close</code>
- [L107](../../../native/hots-room/src/server.rs#L107) <code>fn hall(shared: &amp;Shared) -&gt; std::sync::MutexGuard&lt;&#x27;_, Hall&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L112](../../../native/hots-room/src/server.rs#L112) <code>pub fn listen(at: SocketAddr, identity: Identity, rules: Rules) -&gt; Result&lt;Endpoint, Box&lt;dyn std::error::Error + Send + Sync&gt;&gt;</code> Listens until the endpoint is closed. To be called inside a tokio runtime. · Вызовы и конструкции <code>builder_with_provider, provider, with_protocol_versions, with_no_client_auth, with_single_cert, transpose</code>
- [L163](../../../native/hots-room/src/server.rs#L163) <code>pub(crate) fn provider() -&gt; rustls::crypto::CryptoProvider</code> &#96;ring&#96; needs no assembler and no C of its own on any of the systems; what it lacks (an exchange of keys safe from quantum computers) a sandbox does not need. · Вызовы и конструкции <code>default_provider</code>
- [L167](../../../native/hots-room/src/server.rs#L167) <code>pub(crate) fn transport() -&gt; quinn::TransportConfig</code> Вызовы и конструкции <code>max_idle_timeout, from_secs, try_into, expect, keep_alive_interval, max_concurrent_bidi_streams</code>
- [L177](../../../native/hots-room/src/server.rs#L177) <code>pub(crate) async fn read_message(stream: &amp;mut RecvStream) -&gt; Option&lt;Vec&lt;u8&gt;&gt;</code> Вызовы и конструкции <code>read_exact, from_le_bytes</code>
- [L188](../../../native/hots-room/src/server.rs#L188) <code>pub(crate) async fn write_message(stream: &amp;mut SendStream, bytes: &amp;[u8]) -&gt; Option&lt;()&gt;</code> Вызовы и конструкции <code>write_all, to_le_bytes</code>
- [L193](../../../native/hots-room/src/server.rs#L193) <code>async fn visitor(shared: &amp;Shared, incoming: quinn::Incoming) -&gt; Option&lt;()&gt;</code> Вызовы и конструкции <code>timeout, handshake_data, as_deref, hall, visitor, let</code>
- [L311](../../../native/hots-room/src/server.rs#L311) <code>fn open_room(shared: &amp;Shared, mode: Mode, start: Start, engine: u64, loops: u32, land: u32) -&gt; Result&lt;mpsc::Sender&lt;Event&gt;, No&gt;</code> Вызовы и конструкции <code>let, channel, hall, repeat_with, find, contains_key</code>
- [L327](../../../native/hots-room/src/server.rs#L327) <code>async fn life(shared: Shared, mut room: Room, mut code: String, mut events: mpsc::Receiver&lt;Event&gt;, me: mpsc::WeakSender&lt;Event&gt;)</code> Вызовы и конструкции <code>interval_at, now, set_missed_tick_behavior, tick, turn, let</code>

## [native/hots-room/src/team/client.rs](../../../native/hots-room/src/team/client.rs)

A client&#x27;s side of the teams: a thread of its own that stays connected as long as the program runs. Files go one after the other, everything else

Типы и модули <code>Say, News, Hears, Client, End, Moving, Work</code>

- [L55](../../../native/hots-room/src/team/client.rs#L55) <code>pub fn Client::connect(server: Invite, token: Token, name: String, hears: Hears) -&gt; Self</code> Вызовы и конструкции <code>let, unbounded_channel, name, spawn, new_current_thread, enable_all</code>
- [L67](../../../native/hots-room/src/team/client.rs#L67) <code>pub fn Client::say(&amp;self, what: Say)</code> The thread ends when the client is dropped. · Вызовы и конструкции <code>send</code>
- [L89](../../../native/hots-room/src/team/client.rs#L89) <code>async fn stay(server: Invite, token: Token, mut name: String, mut hear: tide::UnboundedReceiver&lt;Say&gt;, hears: &amp;Hears)</code> Вызовы и конструкции <code>from_secs, config, hears, Lost, let, now</code>
- [L116](../../../native/hots-room/src/team/client.rs#L116) <code>async fn once(server: &amp;Invite, config: &amp;quinn::ClientConfig, token: &amp;Token, name: &amp;mut String, hear: &amp;mut tide::UnboundedReceiver&lt;Say&gt;, hears: &amp;Hears, work: &amp;mut Work) -&gt; End</code> Вызовы и конструкции <code>let, dial, contains, Lost, open_bi, write_message</code>

## [native/hots-room/src/team/desk.rs](../../../native/hots-room/src/team/desk.rs)

The teams as the server keeps them, without a network: who is in them and what he may do, their matches, who is called where. All of it stands in

Типы и модули <code>Rules, Account, Accounts, Kept, Entry, Whole, To, Reply, Desk</code>

- [L27](../../../native/hots-room/src/team/desk.rs#L27) <code>pub fn Rules::of(folder: PathBuf, pass: String) -&gt; Self</code>
- [L111](../../../native/hots-room/src/team/desk.rs#L111) <code>fn now() -&gt; i64</code> Вызовы и конструкции <code>now, duration_since, map_or, as_secs</code>
- [L114](../../../native/hots-room/src/team/desk.rs#L114) <code>pub fn hex(bytes: &amp;[u8]) -&gt; String</code>
- [L117](../../../native/hots-room/src/team/desk.rs#L117) <code>pub fn unhex(text: &amp;str) -&gt; Option&lt;Key&gt;</code> Вызовы и конструкции <code>is_ascii, iter_mut, enumerate, from_str_radix</code>
- [L127](../../../native/hots-room/src/team/desk.rs#L127) <code>pub fn sum(bytes: &amp;[u8]) -&gt; [u8; 32]</code> Вызовы и конструкции <code>digest, try_into, expect</code>
- [L131](../../../native/hots-room/src/team/desk.rs#L131) <code>fn write(path: &amp;Path, bytes: &amp;[u8]) -&gt; Result&lt;(), No&gt;</code> The old file stands until the new one is whole on the disk. · Вызовы и конструкции <code>with_extension, create, write_all, sync_all, rename, map_err</code>
- [L139](../../../native/hots-room/src/team/desk.rs#L139) <code>fn json&lt;T: Serialize&gt;(path: &amp;Path, what: &amp;T) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>write, to_vec, map_err</code>
- [L144](../../../native/hots-room/src/team/desk.rs#L144) <code>pub fn Desk::open(rules: Rules) -&gt; std::io::Result&lt;Self&gt;</code> Вызовы и конструкции <code>create_dir_all, other, display, join, read, from_slice</code>
- [L183](../../../native/hots-room/src/team/desk.rs#L183) <code>fn Desk::folder(&amp;self, team: TeamId) -&gt; PathBuf</code> Вызовы и конструкции <code>join, to_string</code>
- [L186](../../../native/hots-room/src/team/desk.rs#L186) <code>fn Desk::file(&amp;self, team: TeamId, key: &amp;Key, ending: &amp;str) -&gt; PathBuf</code> Вызовы и конструкции <code>folder, join, hex</code>
- [L190](../../../native/hots-room/src/team/desk.rs#L190) <code>pub fn Desk::gathering(&amp;self, number: u64) -&gt; PathBuf</code> Where a file gathers while it comes. &#96;number&#96;: of the connection. · Вызовы и конструкции <code>join</code>
- [L193](../../../native/hots-room/src/team/desk.rs#L193) <code>fn Desk::save_accounts(&amp;self) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>json, join</code>
- [L196](../../../native/hots-room/src/team/desk.rs#L196) <code>fn Desk::save_team(&amp;self, team: TeamId) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>json, folder, join</code>
- [L199](../../../native/hots-room/src/team/desk.rs#L199) <code>fn Desk::save_match(&amp;self, team: TeamId, key: &amp;Key) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>json, file</code>
- [L202](../../../native/hots-room/src/team/desk.rs#L202) <code>fn Desk::account(&amp;self, who: AccountId) -&gt; Option&lt;&amp;Account&gt;</code> Вызовы и конструкции <code>or_else</code>
- [L206](../../../native/hots-room/src/team/desk.rs#L206) <code>fn Desk::settle(&amp;mut self, who: AccountId) -&gt; Result&lt;(), No&gt;</code> From now on he is known after a restart of the server too. · Вызовы и конструкции <code>remove, insert, save_accounts</code>
- [L212](../../../native/hots-room/src/team/desk.rs#L212) <code>fn Desk::person(&amp;self, team: TeamId, who: AccountId) -&gt; Result&lt;&amp;Person, No&gt;</code> Вызовы и конструкции <code>find, ok_or</code>
- [L216](../../../native/hots-room/src/team/desk.rs#L216) <code>fn Desk::may(&amp;self, team: TeamId, who: AccountId, rank: Rank) -&gt; Result&lt;&amp;Person, No&gt;</code> His place in the team, if his rank is high enough. · Вызовы и конструкции <code>person</code>
- [L220](../../../native/hots-room/src/team/desk.rs#L220) <code>fn Desk::teams_of(&amp;self, who: AccountId) -&gt; Vec&lt;TeamId&gt;</code> Вызовы и конструкции <code>filter, any</code>
- [L224](../../../native/hots-room/src/team/desk.rs#L224) <code>fn Desk::shown(&amp;self, team: TeamId, who: AccountId) -&gt; Option&lt;Team&gt;</code> The team as this one sees it. · Вызовы и конструкции <code>person, contains_key</code>
- [L232](../../../native/hots-room/src/team/desk.rs#L232) <code>fn Desk::tell_team(&amp;mut self, team: TeamId)</code> Everybody of the team who is here hears how it is now. · Вызовы и конструкции <code>filter, contains_key, shown, Account, Team</code>
- [L243](../../../native/hots-room/src/team/desk.rs#L243) <code>pub fn Desk::enter(&amp;mut self, protocol: u32, token: &amp;Token, name: &amp;str) -&gt; Result&lt;AccountId, No&gt;</code> A connection begins. Who is not known yet becomes known by this token. · Вызовы и конструкции <code>name, ok_or, hex, sum, insert, entry</code>
- [L274](../../../native/hots-room/src/team/desk.rs#L274) <code>pub fn Desk::gone(&amp;mut self, who: AccountId)</code> Вызовы и конструкции <code>get_mut, remove, teams_of, into_iter, for_each, tell_team</code>
- [L285](../../../native/hots-room/src/team/desk.rs#L285) <code>fn Desk::rename(&amp;mut self, who: AccountId, name: String) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>get_mut, save_accounts, teams_of, iter_mut, find, save_team</code>
- [L304](../../../native/hots-room/src/team/desk.rs#L304) <code>pub fn Desk::ask(&amp;mut self, who: AccountId, number: u32, ask: Ask) -&gt; Result&lt;Reply, No&gt;</code> Вызовы и конструкции <code>Name, rename, name, ok_or, make, join</code>
- [L431](../../../native/hots-room/src/team/desk.rs#L431) <code>fn Desk::kept(&amp;mut self, team: TeamId) -&gt; &amp;mut Kept</code> Вызовы и конструкции <code>get_mut, expect</code>
- [L434](../../../native/hots-room/src/team/desk.rs#L434) <code>fn Desk::one(&amp;mut self, team: TeamId, person: PersonId) -&gt; Result&lt;&amp;mut Person, No&gt;</code> Вызовы и конструкции <code>kept, iter_mut, find, ok_or</code>
- [L437](../../../native/hots-room/src/team/desk.rs#L437) <code>fn Desk::changed(&amp;mut self, team: TeamId) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>save_team, tell_team</code>
- [L442](../../../native/hots-room/src/team/desk.rs#L442) <code>fn Desk::free_code(&amp;self) -&gt; String</code> Вызовы и конструкции <code>repeat_with, find, values, all, expect</code>
- [L446](../../../native/hots-room/src/team/desk.rs#L446) <code>fn Desk::may_change(&amp;self, who: AccountId, team: TeamId, person: PersonId) -&gt; Result&lt;(), No&gt;</code> One changes himself; a coach those below him. · Вызовы и конструкции <code>may, find, ok_or</code>
- [L451](../../../native/hots-room/src/team/desk.rs#L451) <code>fn Desk::make(&amp;mut self, who: AccountId, name: &amp;str, pass: &amp;str) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>name, ok_or, account, is_some_and, is_empty, sum</code>
- [L474](../../../native/hots-room/src/team/desk.rs#L474) <code>fn Desk::add(&amp;mut self, team: TeamId, account: AccountId, name: String, nicks: Vec&lt;String&gt;, rank: Rank, part: Part) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>kept, now</code>
- [L485](../../../native/hots-room/src/team/desk.rs#L485) <code>fn Desk::join(&amp;mut self, who: AccountId, code: &amp;str, nicks: &amp;[String]) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>trim, to_ascii_uppercase, find, ok_or, nicks, person</code>
- [L509](../../../native/hots-room/src/team/desk.rs#L509) <code>fn Desk::rank(&amp;mut self, who: AccountId, team: TeamId, person: PersonId, rank: Rank) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>may, one, changed</code>
- [L526](../../../native/hots-room/src/team/desk.rs#L526) <code>fn Desk::take_out(&amp;mut self, team: TeamId, person: PersonId) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>one, kept, retain, iter_mut, filter, for_each</code>
- [L534](../../../native/hots-room/src/team/desk.rs#L534) <code>fn Desk::close(&amp;mut self, team: TeamId) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>remove_file, folder, join, map_err, remove_dir_all, remove</code>
- [L544](../../../native/hots-room/src/team/desk.rs#L544) <code>fn Desk::drop_match(&amp;mut self, team: TeamId, key: &amp;Key)</code> Вызовы и конструкции <code>remove_file, file, get_mut, remove, hex, drain</code>
- [L557](../../../native/hots-room/src/team/desk.rs#L557) <code>fn Desk::matches(&amp;mut self, who: AccountId, number: u32, team: TeamId, since: u32) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>person, filter, extend, filter_map, unhex, sort_by_key</code>
- [L581](../../../native/hots-room/src/team/desk.rs#L581) <code>fn Desk::offer(&amp;self, who: AccountId, team: TeamId, key: &amp;Key, what: What, card: &amp;[u8], size: u32) -&gt; Result&lt;Reply, No&gt;</code> Whether this file is taken. It is asked again when all of it has come: others bring matches meanwhile. · Вызовы и конструкции <code>may, is_some, any, unhex, is_empty, ok_or</code>
- [L604](../../../native/hots-room/src/team/desk.rs#L604) <code>pub fn Desk::put(&amp;mut self, who: AccountId, team: TeamId, key: &amp;Key, what: What, card: Vec&lt;u8&gt;, size: u32, from: &amp;Path) -&gt; Result&lt;(), No&gt;</code> The file has come whole and right (the connection has looked at its sum); it stands under &#96;from&#96;. · Вызовы и конструкции <code>offer, person, rename, file, map_err, write</code>
- [L630](../../../native/hots-room/src/team/desk.rs#L630) <code>pub fn Desk::takes(&amp;mut self, ticket: &amp;str) -&gt; bool</code> A word that opens one room: it is used up by that. · Вызовы и конструкции <code>remove, is_some_and, elapsed</code>
- [L634](../../../native/hots-room/src/team/desk.rs#L634) <code>pub fn Desk::sweep(&amp;self) -&gt; std::io::Result&lt;()&gt;</code> What a server that ended in the middle of something has left behind. · Вызовы и конструкции <code>read_dir, flatten, path, extension, is_some_and, remove_file</code>

## [native/hots-room/src/team/mod.rs](../../../native/hots-room/src/team/mod.rs)

Teams: who is in them and as what, the matches they gather, who calls whom to play. They live behind the port of the rooms and speak a protocol of

Типы и модули <code>client, desk, server, wire</code>


## [native/hots-room/src/team/server.rs](../../../native/hots-room/src/team/server.rs)

The connections of the teams&#x27; side. What a question does stands in &#96;desk&#96;; its files are written on threads that may wait, never on those that

Типы и модули <code>Out, Inside, Office, Coming</code>

- [L40](../../../native/hots-room/src/team/server.rs#L40) <code>pub fn Office::open(rules: Rules) -&gt; std::io::Result&lt;Arc&lt;Self&gt;&gt;</code> Вызовы и конструкции <code>open, sweep</code>
- [L45](../../../native/hots-room/src/team/server.rs#L45) <code>fn Office::lock(&amp;self) -&gt; MutexGuard&lt;&#x27;_, Inside&gt;</code> Вызовы и конструкции <code>lock, unwrap_or_else, into_inner</code>
- [L50](../../../native/hots-room/src/team/server.rs#L50) <code>async fn Office::at_the_desk&lt;T: Send + &#x27;static&gt;(self: &amp;Arc&lt;Self&gt;, what: impl FnOnce(&amp;mut Inside) -&gt; T + Send + &#x27;static) -&gt; Option&lt;(T, Vec&lt;Tell&gt;)&gt;</code> Something is done at the desk; the others hear of it before anybody else gets there, so nobody is told an older state after a newer one. What is for the one who asked is given back. · Вызовы и конструкции <code>spawn_blocking, lock, what, take, Account, write</code>
- [L75](../../../native/hots-room/src/team/server.rs#L75) <code>pub async fn Office::takes(self: &amp;Arc&lt;Self&gt;, ticket: String) -&gt; bool</code> Whether this word opens a room. · Вызовы и конструкции <code>at_the_desk, takes, is_some_and</code>
- [L97](../../../native/hots-room/src/team/server.rs#L97) <code>fn Coming::take(mut self, part: &amp;[u8], last: bool) -&gt; Result&lt;Result&lt;Self, Self&gt;, No&gt;</code> None: more is to come. · Вызовы и конструкции <code>saturating_add, fails, update, extend, take, saturating_sub</code>
- [L119](../../../native/hots-room/src/team/server.rs#L119) <code>fn Coming::fails&lt;T&gt;(self, no: No) -&gt; Result&lt;T, No&gt;</code> Вызовы и конструкции <code>drop, remove_file</code>
- [L127](../../../native/hots-room/src/team/server.rs#L127) <code>pub async fn visitor(office: Arc&lt;Office&gt;, connection: Connection, link: u64) -&gt; Option&lt;()&gt;</code> One connection from its beginning to its end. &#96;link&#96;: its number. · Вызовы и конструкции <code>let, timeout, accept_bi, read_message, spawn, recv</code>
- [L162](../../../native/hots-room/src/team/server.rs#L162) <code>async fn enter(office: &amp;Arc&lt;Office&gt;, connection: &amp;Connection, link: u64, out: &amp;Out, hello: &amp;[u8]) -&gt; Option&lt;AccountId&gt;</code> Вызовы и конструкции <code>let, at_the_desk, enter, entry, or_default, send</code>
- [L188](../../../native/hots-room/src/team/server.rs#L188) <code>async fn talk(office: &amp;Arc&lt;Office&gt;, out: &amp;Out, receive: &amp;mut quinn::RecvStream, me: AccountId, link: u64)</code> Вызовы и конструкции <code>read_message, as_deref, take, spawn_blocking, at_the_desk, drop</code>
- [L275](../../../native/hots-room/src/team/server.rs#L275) <code>async fn give(office: &amp;Arc&lt;Office&gt;, out: &amp;Out, number: u32, path: PathBuf) -&gt; Result&lt;(), No&gt;</code> A file goes out in parts, as fast as the client takes them. · Вызовы и конструкции <code>acquire, map_err, spawn_blocking, open, metadata, min</code>
- [L294](../../../native/hots-room/src/team/server.rs#L294) <code>pub fn sum_of(bytes: &amp;[u8]) -&gt; [u8; 32]</code> The sum a client announces a file by. · Вызовы и конструкции <code>sum</code>

## [native/hots-room/src/team/wire.rs](../../../native/hots-room/src/team/wire.rs)

What a client and the teams&#x27; side of the server say to each other. The server knows nothing of the game: a match is a file, a card of it that only

Типы и модули <code>AccountId, TeamId, PersonId, Key, Token, Rank, Part, Person, Team, Match, What, Kind, Call, Ask, Asked, Tell, No</code>

- [L205](../../../native/hots-room/src/team/wire.rs#L205) <code>pub fn words(no: No) -&gt; &amp;&#x27;static str</code>
- [L224](../../../native/hots-room/src/team/wire.rs#L224) <code>pub fn name(text: &amp;str) -&gt; Option&lt;String&gt;</code> A name as it may stand: without spaces around it, not empty, not long, and without signs that change how the rest is read. · Вызовы и конструкции <code>trim, is_control, is_empty, chars, count, any</code>
- [L229](../../../native/hots-room/src/team/wire.rs#L229) <code>pub fn nicks(all: &amp;[String]) -&gt; Option&lt;Vec&lt;String&gt;&gt;</code> Вызовы и конструкции <code>filter, trim, is_empty, name, any, same_nick</code>
- [L240](../../../native/hots-room/src/team/wire.rs#L240) <code>pub fn same_nick(a: &amp;str, b: &amp;str) -&gt; bool</code> &#96;Nick&#96; stands for every &#96;Nick#number&#96;; two with numbers have to have the same one. · Вызовы и конструкции <code>let, trim, split_once, map_or, to_lowercase, parts</code>

## [native/hots-room/src/wire.rs](../../../native/hots-room/src/wire.rs)

What goes over the wire. Only named actions of the match, never lines of text for the engine, paths or files.

Типы и модули <code>Fixed, Aim, Action, Word, Done, Frame, MemberId, Mode, Stage, Why, Member, Start, Before, Room, Ask, Door, Tell, No, Mark, Board, Look, Up, Down</code>

- [L22](../../../native/hots-room/src/wire.rs#L22) <code>pub fn fixed(x: f32) -&gt; Fixed</code> Вызовы и конструкции <code>round, clamp</code>
- [L25](../../../native/hots-room/src/wire.rs#L25) <code>pub fn real(x: Fixed) -&gt; f32</code>
- [L89](../../../native/hots-room/src/wire.rs#L89) <code>pub fn Action::is_of_own_maps(&amp;self) -&gt; bool</code> Only a server that knows maps of one&#x27;s own can read it.
- [L93](../../../native/hots-room/src/wire.rs#L93) <code>pub fn Action::is_of_a_player(&amp;self) -&gt; bool</code> A player may do it with the hero of his own place; the rest is for who leads the room.
- [L97](../../../native/hots-room/src/wire.rs#L97) <code>pub fn Action::chooses_for(&amp;self) -&gt; Option&lt;u8&gt;</code> Whose hero is made or dressed: a player may do that too, for his own place, when the coach lets him.
- [L104](../../../native/hots-room/src/wire.rs#L104) <code>pub fn Action::is_his_own(&amp;self, slot: u8, choice: bool) -&gt; bool</code> A player&#x27;s own affair though it is a change of the world: his hero, when that is free, and that the game&#x27;s AI does not lead it any more. · Вызовы и конструкции <code>chooses_for</code>
- [L108](../../../native/hots-room/src/wire.rs#L108) <code>pub fn Action::is_for_a_pause(&amp;self) -&gt; bool</code> It can be done while the match stands. · Вызовы и конструкции <code>is_of_a_player</code>
- [L112](../../../native/hots-room/src/wire.rs#L112) <code>pub fn Action::is_sound(&amp;self) -&gt; bool</code> The bounds that can be known without the world. · Вызовы и конструкции <code>all, contains, is_empty, chars, is_ascii_alphanumeric, name</code>
- [L229](../../../native/hots-room/src/wire.rs#L229) <code>pub fn Done::is_of_before(&amp;self) -&gt; bool</code> Вызовы и конструкции <code>is_sound</code>
- [L366](../../../native/hots-room/src/wire.rs#L366) <code>pub fn write&lt;T: Serialize&gt;(what: &amp;T) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>to_stdvec, expect</code>
- [L369](../../../native/hots-room/src/wire.rs#L369) <code>pub fn read&lt;&#x27;a, T: Deserialize&lt;&#x27;a&gt;&gt;(bytes: &amp;&#x27;a [u8]) -&gt; Option&lt;T&gt;</code> Вызовы и конструкции <code>take_from_bytes</code>

## [native/hots-room/tests/rooms.rs](../../../native/hots-room/tests/rooms.rs)

The rooms without an engine: a coach and his pupils over the real protocol, once straight and once over a way that loses datagrams, delays

Типы и модули <code>Server, One</code>

- [L17](../../../native/hots-room/tests/rooms.rs#L17) <code>fn start() -&gt; Start</code>
- [L22](../../../native/hots-room/tests/rooms.rs#L22) <code>fn order(slot: u8, n: u32) -&gt; Done</code> Вызовы и конструкции <code>Place</code>
- [L30](../../../native/hots-room/tests/rooms.rs#L30) <code>fn server(rules: Rules) -&gt; Server</code> Вызовы и конструкции <code>fingerprint, block_on, listen, parse, local_addr</code>
- [L38](../../../native/hots-room/tests/rooms.rs#L38) <code>fn bad_way(to: SocketAddr, loses: u32) -&gt; SocketAddr</code> Passes datagrams on both ways: one of &#96;loses&#96; is lost, the others come up to 40 ms late, so also out of order. · Вызовы и конструкции <code>bind, local_addr, spawn, wrapping_mul, wrapping_add, set_nonblocking</code>
- [L96](../../../native/hots-room/tests/rooms.rs#L96) <code>fn One::new(at: SocketAddr, print: &amp;str, engine: u64, door: Door) -&gt; Self</code> Вызовы и конструкции <code>let, channel, to_string, send, connect</code>
- [L106](../../../native/hots-room/tests/rooms.rs#L106) <code>fn One::hear(&amp;mut self)</code> Вызовы и конструкции <code>try_recv, Room, clear, extend, Look, Land</code>
- [L131](../../../native/hots-room/tests/rooms.rs#L131) <code>fn One::report(&amp;self, sum: u64)</code> As an engine would: it says how far it is. · Вызовы и конструкции <code>say, Ask</code>
- [L135](../../../native/hots-room/tests/rooms.rs#L135) <code>fn until(all: &amp;mut [One], seconds: u64, what: &amp;str, mut is: impl FnMut(&amp;mut [One]) -&gt; bool)</code> Вызовы и конструкции <code>now, from_secs, iter_mut, for_each, report, sleep</code>
- [L152](../../../native/hots-room/tests/rooms.rs#L152) <code>fn whole(one: &amp;One, first: u32)</code> The frames of a client from the first one of the match on: one for every loop. · Вызовы и конструкции <code>enumerate</code>
- [L157](../../../native/hots-room/tests/rooms.rs#L157) <code>fn play_together(at: SocketAddr, print: &amp;str)</code> Вызовы и конструкции <code>start, until, is_some, order, say, Ask</code>
- [L250](../../../native/hots-room/tests/rooms.rs#L250) <code>fn together()</code> Вызовы и конструкции <code>server, play_together</code>
- [L255](../../../native/hots-room/tests/rooms.rs#L255) <code>fn together_over_a_bad_way()</code> Вызовы и конструкции <code>server, play_together, bad_way</code>
- [L260](../../../native/hots-room/tests/rooms.rs#L260) <code>fn doors()</code> Вызовы и конструкции <code>server, start, until, is_some, contains, ends</code>
- [L280](../../../native/hots-room/tests/rooms.rs#L280) <code>fn an_invitation_reads_as_it_is_written()</code> Вызовы и конструкции <code>repeat, to_string, is_err</code>
- [L289](../../../native/hots-room/tests/rooms.rs#L289) <code>fn outs(room: &amp;mut Room, id: MemberId) -&gt; Vec&lt;Tell&gt;</code> ---- the room alone, without a network · Вызовы и конструкции <code>drain, filter, Out, One, Others</code>
- [L293](../../../native/hots-room/tests/rooms.rs#L293) <code>fn waits_for_who_plays_and_not_for_who_looks_on()</code> Вызовы и конструкции <code>start, enter, ask, turn, frames, say</code>
- [L334](../../../native/hots-room/tests/rooms.rs#L334) <code>fn a_long_exercise_goes_on_from_its_mark()</code> Taken back to its mark, or opened out of a long match, the room does not wait for reports that nobody can give before new frames come. · Вызовы и конструкции <code>start, enter, ask, order, turn, told</code>
- [L359](../../../native/hots-room/tests/rooms.rs#L359) <code>fn two_matches_that_differ_stand()</code> Вызовы и конструкции <code>start, enter, ask, turn, told, outs</code>
- [L383](../../../native/hots-room/tests/rooms.rs#L383) <code>fn a_place_changes_hands()</code> Вызовы и конструкции <code>start, enter, ask, told, find, slot</code>
- [L409](../../../native/hots-room/tests/rooms.rs#L409) <code>fn nobody_floods_the_match()</code> Вызовы и конструкции <code>start, enter, ask, actions, taken, order</code>
- [L434](../../../native/hots-room/tests/rooms.rs#L434) <code>fn on_a_map_of_ones_own()</code> The coach&#x27;s own map goes to whoever comes, before it is whole and after; the match stands until the coach lets it go, and begins there again. · Вызовы и конструкции <code>server, wrapping_mul, start, until, is_some_and, is_empty</code>

## [native/hots-room/tests/teams.rs](../../../native/hots-room/tests/teams.rs)

Teams over the real protocol: who may what, matches there and back, what a restart leaves, calls into a room.

Типы и модули <code>Folder, Server, One</code>

- [L24](../../../native/hots-room/tests/teams.rs#L24) <code>fn Folder::new(name: &amp;str) -&gt; Self</code> Вызовы и конструкции <code>temp_dir, join, remove_dir_all, Self</code>
- [L31](../../../native/hots-room/tests/teams.rs#L31) <code>fn Folder::drop(&amp;mut self)</code> Вызовы и конструкции <code>remove_dir_all</code>
- [L41](../../../native/hots-room/tests/teams.rs#L41) <code>fn Server::new(folder: Option&lt;&amp;Path&gt;, change: impl FnOnce(&amp;mut desk::Rules)) -&gt; Self</code> Вызовы и конструкции <code>map_or_else, fingerprint, join, change, block_on, listen</code>
- [L54](../../../native/hots-room/tests/teams.rs#L54) <code>fn Server::stop(mut self)</code> Вызовы и конструкции <code>close, take, shutdown_timeout, from_secs</code>
- [L66](../../../native/hots-room/tests/teams.rs#L66) <code>fn One::new(server: &amp;Server, token: u8, name: &amp;str) -&gt; Self</code> Вызовы и конструкции <code>let, channel, connect, drop, send, until</code>
- [L73](../../../native/hots-room/tests/teams.rs#L73) <code>fn One::until&lt;T&gt;(&amp;mut self, mut is: impl FnMut(&amp;News) -&gt; Option&lt;T&gt;) -&gt; T</code> Вызовы и конструкции <code>now, from_secs, recv_timeout, saturating_duration_since, expect, Team</code>
- [L91](../../../native/hots-room/tests/teams.rs#L91) <code>fn One::ask(&amp;mut self, ask: Ask) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>say, Ask, until, Done</code>
- [L99](../../../native/hots-room/tests/teams.rs#L99) <code>fn One::put(&amp;mut self, team: TeamId, key: Key, what: What, card: &amp;[u8], file: Vec&lt;u8&gt;) -&gt; Result&lt;(), No&gt;</code> Вызовы и конструкции <code>say, to_vec, until, then_some</code>
- [L103](../../../native/hots-room/tests/teams.rs#L103) <code>fn One::get(&amp;mut self, team: TeamId, key: Key, what: What) -&gt; Result&lt;Vec&lt;u8&gt;, No&gt;</code> Вызовы и конструкции <code>say, until</code>
- [L107](../../../native/hots-room/tests/teams.rs#L107) <code>fn One::matches(&amp;mut self, team: TeamId, since: u32) -&gt; (Vec&lt;Match&gt;, u32)</code> Вызовы и конструкции <code>say, Ask, until, extend, then_some</code>
- [L116](../../../native/hots-room/tests/teams.rs#L116) <code>fn One::team(&amp;self) -&gt; &amp;Team</code>
- [L119](../../../native/hots-room/tests/teams.rs#L119) <code>fn One::mine(&amp;self) -&gt; &amp;Person</code> Вызовы и конструкции <code>team, find</code>
- [L123](../../../native/hots-room/tests/teams.rs#L123) <code>fn replay(seed: u8, long: usize) -&gt; Vec&lt;u8&gt;</code> Вызовы и конструкции <code>copied, chain, wrapping_mul, wrapping_add</code>
- [L128](../../../native/hots-room/tests/teams.rs#L128) <code>fn a_team_and_its_ranks()</code> Вызовы и конструкции <code>ask, let, team, find, to_lowercase, mine</code>
- [L179](../../../native/hots-room/tests/teams.rs#L179) <code>fn matches_there_and_back()</code> Вызовы и конструкции <code>ask, let, team, replay, put, to_vec</code>
- [L234](../../../native/hots-room/tests/teams.rs#L234) <code>fn calls_into_a_room()</code> Вызовы и конструкции <code>say, Ask, until, ask, let, team</code>
- [L284](../../../native/hots-room/tests/teams.rs#L284) <code>fn a_server_without_teams_says_so()</code> Вызовы и конструкции <code>let, channel, connect, drop, send, Lost</code>
