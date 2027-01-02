//! [сессия sim-host, 2026-12-02] The `replay.sync` checksum of Base98785, transcribed from the game code.
//!
//! Sources (image RVAs of Base98785, process image `big_98785_04`), checked against the game's own values
//! taken after every frame by `decomp/scripts/snapshot_host.py --sync-records` (snapshot `snapshot_06`):
//! - CRC: standard CRC-32 (table `0x2648210`, slicing-by-4; `table[1] = 0x77073096`). The game keeps the raw
//!   register (start `0xffffffff`, no final inversion) in its chains: `0x2d7b20` (bytes), `0x2d7cd0` (words),
//!   inline word updates; the bit-writer CRC `0x1a72170` is the usual zlib CRC-32 of the bytes.
//! - Fold `0x132cc20` (once a frame from `0x132a9c0`, before the step):
//!   `sum = crc_word(client_chain(), crc32(serialize(record)))`, stored at `obj+0xa13c4`; `replay.sync`
//!   (event `0x40002`) carries `fold16(sum)`, compared in `0x132a7a0`.
//! - Client chain `0x131a420`: word `obj+0xa13b0` (cached by `0x1339b80`), 2 bytes `+0xa13b8`, words
//!   `+0xa13bc`, `+0xa13c0`, `+0xa13c4` (the previous sum), the message list `0x135b490(+0xbfdd8)` (count,
//!   then per message: word `+0x24`, bytes `+0x21`, `+0x22`, word `0x1351cb0`), 48 bytes `+0xa13c8`.
//! - Record: the newest entry of the ring `[0x2f3d328]` = `{u64 count; u32 words[count]}` (copied by
//!   `0x977dc0`), built by `0x987bd0`. In replay playback (mode 4, game object `+4` bit 6 clear) only
//!   `words[0] = 0x985a40()` is written; the 68 subsystem CRCs of `0x9708a0` stay 0 (full records are
//!   built in the other modes; see [`SUBSYSTEMS`]).
//! - `0x985a40`: `~crc32` over the words game `+0xc`, decoded game `+0x14`, game `+0`, game `+4`,
//!   `[0x34ef5b0]` (game object `[0x34f01c0]`).
//! - Serialization `0x1a6c670` (schema `0x393eb90`, type `[0x27beda8]`) with the bit writer `0x1a6bae0`:
//!   values are written from their highest bit, each byte filled from its lowest bit; the record comes out
//!   as an 8-bit count followed by 32 bits per word (2312 bits for 72 words, captured from the game).

pub mod subsystems;

/// CRC-32 table (reflected polynomial `0xedb88320`), equal to the game's table `0x2648210`.
const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
};

/// Raw CRC-32 register update over bytes (`0x2d7b20`): no inversion in or out.
#[track_caller]
pub fn crc_bytes(crc: u32, bytes: &[u8]) -> u32 {
    let after = bytes.iter().fold(crc, |crc, &b| CRC_TABLE[((crc ^ u32::from(b)) & 0xff) as usize] ^ (crc >> 8));
    if heard::LISTENING.load(std::sync::atomic::Ordering::Relaxed) {
        heard::update(crc, bytes, after, std::panic::Location::caller());
    }
    after
}

/// What the checksums are made of, for a comparison with what the engine's hashers were given (`play --listen`).
pub mod heard {
    use std::{cell::RefCell, collections::HashMap, panic::Location, sync::atomic::{AtomicBool, Ordering}};

    pub(super) static LISTENING: AtomicBool = AtomicBool::new(false);
    struct Update { before: Option<usize>, bytes: Vec<u8>, by: &'static Location<'static> }
    /// The updates of this thread and the last one that led to a state of the register.
    type Updates = (Vec<Update>, HashMap<u32, usize>);
    thread_local!(static UPDATES: RefCell<Updates> = RefCell::default());

    pub fn begin() {
        UPDATES.with_borrow_mut(|u| *u = Updates::default());
        LISTENING.store(true, Ordering::Relaxed);
    }
    pub fn end() { LISTENING.store(false, Ordering::Relaxed) }
    pub(super) fn update(before: u32, bytes: &[u8], after: u32, by: &'static Location<'static>) {
        UPDATES.with_borrow_mut(|(all, last)| {
            all.push(Update { before: (before != !0).then(|| last.get(&before).copied()).flatten(), bytes: bytes.to_vec(), by });
            last.insert(after, all.len() - 1);
        });
    }
    /// The updates that gave the checksum `word` (inverted, as the record has it), a line each: the bytes and the place in the
    /// source. None: no checksum of this value was made since `begin`.
    pub fn of(word: u32) -> Option<String> {
        UPDATES.with_borrow(|(all, last)| {
            let mut at = Some(*last.get(&!word)?);
            let mut lines = Vec::new();
            while let Some(k) = at {
                let u = &all[k];
                let bytes: String = u.bytes.iter().map(|b| format!("{b:02x}")).collect();
                lines.push(format!("{bytes} {}:{}\n", u.by.file().rsplit(['/', '\\']).next().unwrap_or(""), u.by.line()));
                at = u.before;
            }
            Some(lines.into_iter().rev().collect())
        })
    }
}

/// Raw CRC-32 register update over little-endian words (`0x2d7cd0` and the inline slicing-by-4 updates).
#[track_caller]
pub fn crc_words(mut crc: u32, words: &[u32]) -> u32 {
    for w in words {
        crc = crc_bytes(crc, &w.to_le_bytes());
    }
    crc
}

/// zlib CRC-32 (`0x1a72160` / `0x1a72170` / `0x1a72150`).
pub fn crc32(bytes: &[u8]) -> u32 {
    !crc_bytes(!0, bytes)
}

/// The 16 bits `replay.sync` carries (`0x132a7a0`).
pub fn fold16(sum: u32) -> u16 {
    ((sum >> 16) ^ (sum & 0xffff)) as u16
}

/// Words in a sync record of Base98785 (`count` of every entry seen, `0x48`).
pub const RECORD_WORDS: usize = 72;

/// Subsystem CRCs of a full record, in the order `0x9708a0` computes them: (byte offset of the CRC in the
/// ring entry, hasher RVA). Each is `~crc` after `crc = 0xffffffff` and the hasher; word index is
/// `(offset - 8) / 4`. Not written in replay playback (see the module notes).
pub const SUBSYSTEMS: [(u16, u32); 68] = [
    (0x110, 0xb1a390), (0x10, 0x975640), (0xf8, 0xacfb50), (0xfc, 0xa09350), (0x18, 0x9fe320),
    (0x1c, 0xb61c40), (0x20, 0xa67570), (0x24, 0xb5f730), (0x30, 0xa9cc10), (0x34, 0xaa2910),
    (0x38, 0x9a4200), (0x3c, 0x9aa720), (0x40, 0xb4c9d0), (0x44, 0xa40c50), (0x28, 0xb62060),
    (0x2c, 0x9a7b20), (0x48, 0x98c8f0), (0x78, 0xaeb110), (0x7c, 0x1ce72f0), (0x80, 0xb1f040),
    (0x4c, 0x9a6660), (0x50, 0xa18040), (0x54, 0x9d9400), (0x58, 0x9d0590), (0x5c, 0xa27cb0),
    (0x60, 0xa48a80), (0xbc, 0x970280), (0x6c, 0xb21f00), (0x70, 0xa1bbd0), (0x74, 0xb4ec50),
    (0x100, 0xa3dce0), (0x64, 0xb121a0), (0x124, 0xb182c0), (0x90, 0x20306a0), (0x68, 0xa94bd0),
    (0x120, 0xb34e40), (0x8c, 0xb6db80), (0x84, 0xb31700), (0x88, 0xb55a20), (0xc0, 0x1ff1e80),
    (0xc4, 0x1ff1690), (0x94, 0xae1730), (0x98, 0xa35530), (0x9c, 0x82c800), (0xa0, 0xac48d0),
    (0xa4, 0x9f5e60), (0xa8, 0x9f6960), (0xac, 0xa8d320), (0xb0, 0xac5cb0), (0xb8, 0xb49260),
    (0xb4, 0xabf000), (0xc8, 0x1ce8a90), (0xcc, 0x1cea660), (0xd0, 0x1ce5660), (0xd4, 0x1cef970),
    (0xd8, 0xb239b0), (0xdc, 0xb46730), (0xe4, 0xb15f90), (0xe8, 0x9bce80), (0xec, 0x9f0090),
    (0xe0, 0xae00b0), (0xf0, 0x9f2460), (0xf4, 0x9d32d0), (0x104, 0xa04fb0), (0x108, 0xaaff90),
    (0x114, 0xa688f0), (0x10c, 0xb0dd10), (0x118, 0xb16f90),
];

/// The game object words `0x985a40` hashes (record `words[0]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameObjectSync {
    /// game object `+0x0`
    pub field_0: u32,
    /// game object `+0x4` (flags; bit 6 selects full records)
    pub field_4: u32,
    /// game object `+0xc`
    pub field_c: u32,
    /// game object `+0x14`, the plain value (the game stores it encoded with the codec `[0x3366118]`)
    pub value_14: u32,
    /// global `[0x34ef5b0]`
    pub global: u32,
}

impl GameObjectSync {
    /// `0x985a40`.
    pub fn hash(&self) -> u32 {
        !crc_words(!0, &[self.field_c, self.value_14, self.field_0, self.field_4, self.global])
    }
}

/// A sync record (`{count; words}`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncRecord {
    pub words: Vec<u32>,
}

impl SyncRecord {
    /// The record of replay playback: `words[0]` only (`0x987bd0`, mode 4).
    pub fn playback(game: &GameObjectSync) -> Self {
        let mut words = vec![0; RECORD_WORDS];
        words[0] = game.hash();
        Self { words }
    }

    /// CRC of a subsystem by its byte offset in the ring entry (`+0x08` = `words[0]`).
    pub fn at_offset(&self, offset: u16) -> Option<u32> {
        let index = usize::from(offset).checked_sub(8)? / 4;
        self.words.get(index).copied()
    }

    /// Bit serialization of `0x1a6c670`: 8-bit count, then 32 bits per word.
    pub fn serialize(&self) -> Vec<u8> {
        let mut writer = BitWriter::default();
        writer.write(8, self.words.len() as u32);
        for &w in &self.words {
            writer.write(32, w);
        }
        writer.into_bytes()
    }
}

/// Bit writer `0x1a6bae0`: a value goes out from its highest bit; each byte is filled from its lowest bit.
/// Unused bits of the last byte are 0 (`0x1a6cb00`).
#[derive(Clone, Debug, Default)]
pub struct BitWriter {
    bytes: Vec<u8>,
    bits: usize,
}

impl BitWriter {
    pub fn write(&mut self, count: u32, value: u32) {
        let mut left = count;
        while left > 0 {
            let offset = (self.bits & 7) as u32;
            let take = (8 - offset).min(left);
            left -= take;
            let chunk = ((u64::from(value) >> left) & ((1u64 << take) - 1)) as u8;
            if offset == 0 {
                self.bytes.push(0);
            }
            *self.bytes.last_mut().expect("byte") |= chunk << offset;
            self.bits += take as usize;
        }
    }

    pub fn bit_len(&self) -> usize {
        self.bits
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// One message of the client's message list (`0x135b490`; message object = list node − 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionMessage {
    /// node `+0x21` (player)
    pub player: u8,
    /// node `+0x22`
    pub kind: u8,
    /// node `+0x24` (game loop of the message)
    pub tick: u32,
    /// `0x1351cb0(message)`: zlib CRC-32 of the message's own bit serialization (virtual `+0x20`)
    pub payload_crc: u32,
}

/// The client fields `0x131a420` hashes (frame object `0x387c2a0`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientSync {
    /// `+0xa13b0`: cached hash of `0x1339b80` (computed once per game)
    pub session_hash: u32,
    /// `+0xa13b8`: 2 bytes (player bit mask, tested by the frame function at `0x132b929`)
    pub players: [u8; 2],
    /// `+0xa13bc`: game loop counter of the client
    pub tick: u32,
    /// `+0xa13c0`: running CRC of executed messages ([`command_crc`])
    pub command_crc: u32,
    /// `+0xa13c4`: the previous sum
    pub previous: u32,
    /// `[+0xbfdd8]`: message list
    pub messages: Vec<SessionMessage>,
    /// `+0xa13c8 .. +0xa13f8`: three arrays of 16 bytes
    pub slots: [u8; 48],
}

impl ClientSync {
    /// `0x131a420` (raw register, start `0xffffffff`).
    pub fn chain(&self) -> u32 {
        let mut c = crc_words(!0, &[self.session_hash]);
        c = crc_bytes(c, &self.players);
        c = crc_words(c, &[self.tick, self.command_crc, self.previous, self.messages.len() as u32]);
        for m in &self.messages {
            c = crc_words(c, &[m.tick]);
            c = crc_bytes(c, &[m.player, m.kind]);
            c = crc_words(c, &[m.payload_crc]);
        }
        crc_bytes(c, &self.slots)
    }

    /// `0x1324e20` (client virtual `+0x110`): the player of a user, `+0xa13c8[user]`; 16 for a user ≥ 16.
    pub fn user_player(&self, user: u8) -> u8 {
        if user < 16 { self.slots[usize::from(user)] } else { 16 }
    }

    /// Whether the user's bit of `+0xa13b8` is set (`0x132b929`).
    pub fn user_active(&self, user: u8) -> bool {
        user < 16 && self.players[usize::from(user >> 3)] & (1 << (user & 7)) != 0
    }

    /// [сессия sim-host, 2026-12-03] `0x132b8c0` for one replay event, in file order. It is dropped (neither
    /// hashed nor executed) when its user is not in the mask `+0xa13b8`, unless it is event 43, 102 (user join)
    /// or 5 (`0x132b8f4`..`0x132b931`; a user ≥ 16 is dropped too). Otherwise `+0xa13c0` takes it
    /// ([`command_crc`], with the player byte read at entry, `0x132b8e3`). Then a user leave (101, `0x30065`)
    /// clears the user's mask bit (`0x132bb3b`); a user join (102, `0x30066`) sets it (`0x132bb1a`) and then
    /// (`0x132bb45`..`0x132bb88`): if `m_observe` ≠ 0 and `+0xa13c8[user]` ≠ 16, `+0xa13c8[user]` = 16; otherwise,
    /// if `m_hijackCloneGameUserId` is present, `+0xa13c8[user]` = `+0xa13c8[clone]` (the 48-byte block read as
    /// one array, as the code indexes it). Refused (not derived): a join without its fields, a join of a user
    /// ≥ 16 (the game's bit and table writes then leave the 16-entry arrays), a clone index ≥ 48.
    /// The second filter at `0x132b937` (`0x9d1cc0` user object `+0x32` against the message's virtual `+0x58`;
    /// 7 for the join message, vtable `0x27bbf10`) is not modelled: the user object is game state. It dropped
    /// nothing in the 12 000 captured frames.
    pub fn execute(&mut self, message: &ReplayMessage) -> Result<bool, UnsupportedEvent> {
        const USER_LEAVE: u32 = 101;
        const USER_JOIN: u32 = 102;
        let unsupported = UnsupportedEvent { game_loop: message.game_loop, event_id: message.event_id };
        let user = message.user_id;
        let join = if message.event_id == USER_JOIN {
            let join = message.join.ok_or(unsupported)?;
            if user >= 16 || join.hijack_clone_user_id.is_some_and(|c| c >= 48) {
                return Err(unsupported);
            }
            Some(join)
        } else {
            None
        };
        if !matches!(message.event_id, 43 | 5 | USER_JOIN) && !self.user_active(user) {
            return Ok(false);
        }
        let session = SessionMessage::from(*message);
        self.command_crc = command_crc(self.command_crc, &session, self.user_player(user));
        if message.event_id == USER_LEAVE && user < 16 {
            self.players[usize::from(user >> 3)] &= !(1 << (user & 7));
        }
        if let Some(join) = join {
            let user = usize::from(user);
            self.players[user >> 3] |= 1 << (user & 7);
            if join.observe != 0 && self.slots[user] != 16 {
                self.slots[user] = 16;
            } else if let Some(clone) = join.hijack_clone_user_id {
                self.slots[user] = self.slots[usize::from(clone)];
            }
        }
        Ok(true)
    }

    /// Parses the 0x48 bytes at `+0xa13b0` (as `snapshot_host.py --sync-records` writes them) and a message list.
    pub fn from_raw(raw: &[u8], messages: Vec<SessionMessage>) -> Option<Self> {
        let word = |o: usize| raw.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let mut slots = [0u8; 48];
        slots.copy_from_slice(raw.get(0x18..0x48)?);
        Some(Self {
            session_hash: word(0)?,
            players: [*raw.get(8)?, *raw.get(9)?],
            tick: word(0xc)?,
            command_crc: word(0x10)?,
            previous: word(0x14)?,
            messages,
            slots,
        })
    }
}

/// `+0xa13c0` update for one executed message (`0x132b960`): word `message+0x2c` (= list `+0x24`, tick),
/// byte `message+0x2a`, word `0x1351cb0(message)`. Reset to `0xffffffff` at `0x1320ff5`.
/// [сессия sim-host, 2026-12-03] The byte is `message+0x2a` = client virtual `+0x110` (`0x1324e20`) of the
/// message's user, set at `0x132b8e9`: `+0xa13c8[user]` (user → player), 16 for a user ≥ 16.
pub fn command_crc(crc: u32, message: &SessionMessage, player: u8) -> u32 {
    let c = crc_words(crc, &[message.tick]);
    let c = crc_bytes(c, &[player]);
    crc_words(c, &[message.payload_crc])
}

/// `+0xa13c0` of the next frame: this frame's value and this frame's messages, in list order (the event kinds are
/// not in the list, so the user mask filter of [`ClientSync::execute`] is not applied: for frames without
/// user joins or leaves).
pub fn next_command_crc(frame: &ClientSync) -> u32 {
    frame.messages.iter().fold(frame.command_crc, |c, m| command_crc(c, m, frame.user_player(m.player)))
}

/// `0x132cc20`: the new sum from the client chain and the record.
pub fn fold(client_chain: u32, record: &SyncRecord) -> u32 {
    crc_words(client_chain, &[crc32(&record.serialize())])
}

/// Sum of one playback frame from the state the fold sees. Fold-time values, from the game's sums on every
/// captured frame: the record and the client fields are those after the previous frame, except
/// `command_crc`, which already holds the previous frame's messages; the message list is empty at fold time.
pub fn playback_sum(previous_frame: &ClientSync, command_crc: u32, previous_record: &SyncRecord) -> u32 {
    let client = ClientSync { command_crc, messages: Vec::new(), ..previous_frame.clone() };
    fold(client.chain(), previous_record)
}

/// The sum of the next frame from the previous frame's state alone (client fields, its message list and its
/// record).
pub fn next_playback_sum(previous_frame: &ClientSync, previous_record: &SyncRecord) -> u32 {
    playback_sum(previous_frame, next_command_crc(previous_frame), previous_record)
}

/// Node `+0x22` of every executed message after its frame (all messages of the 12 000 captured frames).
pub const MESSAGE_KIND_AFTER_FRAME: u8 = 16;

/// [сессия sim-host, 2026-12-03] A `replay.game.events` event as the client executes it: every event of a game
/// loop becomes a message of that loop's frame, in file order (600/600 and 12 000/12 000 frames of snapshot_06),
/// player = `m_userId`, and `0x1351cb0` = CRC32 of the event payload written again from bit 0
/// (`hots_formats::stormreplay::ReplayEvent::payload_crc`, 76 927/76 927 messages).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayMessage {
    pub game_loop: u32,
    pub user_id: u8,
    /// game event id (`replay.game.events`); the message type is `0x30000 + event_id` (`message+0x10`)
    pub event_id: u32,
    pub payload_crc: u32,
    /// [сессия sim-host, 2026-12-03] the fields a user join (102) reads; `None` for other events
    pub join: Option<UserJoin>,
}

/// [сессия sim-host, 2026-12-03] The user join payload fields `0x132b8c0` reads. The payload (schema type 534,
/// `[0x27bed58]`, at `message+0x30`; serialized by virtual `+0x20` = `0x13236c0`) has, in protocol order:
/// `m_observe` +0x30, `m_name` +0x38, optional `m_toonHandle` +0xd0, optional `m_clanTag` +0x138, optional
/// `m_clanLogo` +0x1d8, `m_hijack` +0x201, optional `m_hijackCloneGameUserId` +0x202 (present) / +0x203 (value)
/// (field offsets from the engine schema, `snapshot_host.py --lobby-schema`, `join_schema`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserJoin {
    pub observe: u32,
    pub hijack_clone_user_id: Option<u8>,
}

/// [сессия sim-host, 2026-12-03] A replay event whose effect on the client fields is not derived yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsupportedEvent {
    pub game_loop: u32,
    pub event_id: u32,
}

impl std::fmt::Display for UnsupportedEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "event {} at game loop {}: its client field update is not derived", self.event_id, self.game_loop)
    }
}

impl std::error::Error for UnsupportedEvent {}

impl ReplayMessage {
    /// [сессия sim-host, 2026-12-03] A user leave (101, `0x30065`) or join (102, `0x30066`). The frame routes
    /// these into the queue `+0xbfde0` (`0x132afe5`), not the list `+0xbfdd8`: they are not in the hashed list and
    /// are executed (`0x132bcb0` → `0x132b8c0`) in the frame of their own game loop.
    pub fn is_user_session(&self) -> bool {
        matches!(self.event_id, 101 | 102)
    }
}

impl From<ReplayMessage> for SessionMessage {
    fn from(m: ReplayMessage) -> Self {
        Self { player: m.user_id, kind: MESSAGE_KIND_AFTER_FRAME, tick: m.game_loop, payload_crc: m.payload_crc }
    }
}

/// [сессия sim-host, 2026-12-03] Replay playback, frame by frame: the client fields and the record as they are
/// after a frame. Between frames (checked on 12 000 frames): `+0xa13c4` = the frame's sum, `+0xa13bc` = the frame's
/// game loop, `+0xa13c0` extended by the previous frame's messages, the other client fields unchanged.
/// Inputs a frame needs from outside: the replay events of its loop and the game object words after its step
/// (`+0xc` = [`crate::unit_grid::UnitGrid::sync_word`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaybackSync {
    pub client: ClientSync,
    pub record: SyncRecord,
    /// the messages of the last frame (`client.messages`) with their event ids: executed at the next frame
    pending: Vec<ReplayMessage>,
}

impl PlaybackSync {
    /// State after a frame (for example a host sample: its client fields and record) and that frame's replay
    /// events (its message list; user leaves and joins, already executed by that frame, are left out).
    pub fn new(client: ClientSync, record: SyncRecord, mut pending: Vec<ReplayMessage>) -> Self {
        pending.retain(|m| !m.is_user_session());
        Self { client, record, pending }
    }

    /// Game loop of the next frame.
    pub fn next_loop(&self) -> u32 {
        self.client.tick.wrapping_add(1)
    }

    /// One frame: the previous frame's messages are executed ([`ClientSync::execute`]: `+0xa13c0`, user mask),
    /// then the user leaves and joins among `messages` ([`ReplayMessage::is_user_session`]; checked on a join:
    /// `+0xa13c0` of the game equals this order, not the join first), then the client folds the sum
    /// (`0x132cc20`; `replay.sync` carries [`fold16`] of it), then the step takes the other `messages` (the replay
    /// events of [`Self::next_loop`]) into its list and leaves the game object in state `game` (record `0x987bd0`).
    pub fn frame(&mut self, messages: &[ReplayMessage], game: &GameObjectSync) -> Result<u32, UnsupportedEvent> {
        for m in std::mem::take(&mut self.pending) {
            self.client.execute(&m)?;
        }
        let sum = playback_sum(&self.client, self.client.command_crc, &self.record);
        self.client.previous = sum;
        for m in messages.iter().filter(|m| m.is_user_session()) {
            self.client.execute(m)?;
        }
        self.client.tick = self.next_loop();
        let listed: Vec<ReplayMessage> = messages.iter().copied().filter(|m| !m.is_user_session()).collect();
        self.client.messages = listed.iter().map(|&m| m.into()).collect();
        self.pending = listed;
        self.record = SyncRecord::playback(game);
        Ok(sum)
    }
}

/// [сессия sim-host, 2026-12-03] Fields of a lobby slot the client reads at game start: `replay.initData`
/// `m_syncLobbyState.m_lobbyState.m_slots[i]`. The game's lobby slot (type 730 of schema `0x393eb90`, 0xf28
/// bytes at lobby `+0xe1a8`) has the protocol's 26 fields in the same order: `+0` m_control, `+1/+2` m_userId,
/// `+3` m_teamId, `+0xc` m_observe, `+0x6c8/+0x6c9` m_tandemLeaderUserId.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbySlot {
    pub control: u8,
    pub user_id: Option<u8>,
    pub team_id: u8,
    pub observe: u32,
    pub tandem_leader_user_id: Option<u8>,
}

impl LobbySlot {
    /// `0x97c325`: a slot that takes a map player (no observer, no tandem leader or leader 16).
    fn plays(&self) -> bool {
        self.observe == 0 && self.tandem_leader_user_id.is_none_or(|leader| leader == 16)
    }
}

/// [сессия sim-host, 2026-12-03] A player of the map's player list (map info `[0x34f01f8] + 0x9f0`: count
/// `+0x848`, 0x1b0-byte entries at `[+0x858]`; entry `+0` id, `+4` control: 1 user, 2 computer, 3 neutral,
/// 4 hostile), in list order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapPlayer {
    pub id: u8,
    pub control: u32,
}

/// Why the client cannot start the game from a lobby.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyError {
    /// a playing slot left over after every map player took one (`0x97cf84` → error `0x20010029`)
    SlotWithoutPlayer(u8),
    /// a slot of control 2 without `m_userId`
    HumanWithoutUser(u8),
    /// a map player id ≥ 16
    PlayerId(u8),
}

/// [сессия sim-host, 2026-12-03] The client fields the game start sets from the lobby and the map: the user mask
/// `+0xa13b8` and the tables `+0xa13c8` (user → player), `+0xa13d8` (slot → player), `+0xa13e8` (user → slot).
/// - Constructor `0x1320de0`: mask 0, the tables 16.
/// - Mask (`0x1338370`, over the slots): bit `m_userId` of every slot of control 2.
/// - Players (`0x97bc20`): each map player of control 1 or 2, in list order, takes the next slot that
///   [`LobbySlot::plays`]; its entry gets user = the slot's `m_userId` when the slot's control is 2 (else 16), slot =
///   the slot index (`0x988ca0` makes entries `0x1010`). After that a playing slot of control > 1 left over is an
///   error. Then a slot of control 2 with tandem leader `t` ≠ 16 joins the first player whose first entry has user
///   `t`, when that player's slot was of control 2, `t` is not the slot's own user and the player's team (the
///   slot's `m_teamId`, `0x97cb75`) is the slot's.
/// - Tables (`0x13389c0`, players 0..15, entries in order): `+0xa13d8[slot] = player`; for user < 16 also
///   `+0xa13c8[user] = player`, `+0xa13e8[user] = slot`.
pub fn client_tables(slots: &[LobbySlot], map_players: &[MapPlayer]) -> Result<([u8; 2], [u8; 48]), LobbyError> {
    let mask = user_mask(slots);
    // per player: entries (user, slot), slot of control 2, team
    let mut entries: [Vec<(u8, u8)>; 16] = Default::default();
    let mut human = [false; 16];
    let mut team = [0u8; 16];
    let mut next = 0usize;
    for player in map_players.iter().filter(|p| matches!(p.control, 1 | 2)) {
        if player.id >= 16 {
            return Err(LobbyError::PlayerId(player.id));
        }
        while next < slots.len() && !slots[next].plays() {
            next += 1;
        }
        let Some(slot) = slots.get(next) else { continue };
        let p = usize::from(player.id);
        let index = next as u8;
        next += 1;
        if slot.control == 2 {
            let user = slot.user_id.ok_or(LobbyError::HumanWithoutUser(index))?;
            entries[p].push((user, index));
            human[p] = true;
        } else {
            entries[p].push((16, index));
            if slot.control < 3 && player.control != 2 {
                continue;
            }
        }
        team[p] = slot.team_id;
    }
    if let Some(i) = (next..slots.len()).find(|&i| slots[i].plays() && slots[i].control > 1) {
        return Err(LobbyError::SlotWithoutPlayer(i as u8));
    }
    for (i, slot) in slots.iter().enumerate() {
        let (2, 0, Some(leader)) = (slot.control, slot.observe, slot.tandem_leader_user_id) else { continue };
        if leader == 16 {
            continue;
        }
        let user = slot.user_id.ok_or(LobbyError::HumanWithoutUser(i as u8))?;
        let Some(p) = (0..16).find(|&p| entries[p].first().is_some_and(|e| e.0 == leader)) else { continue };
        if human[p] && entries[p][0].0 != user && team[p] == slot.team_id {
            entries[p].push((user, i as u8));
        }
    }
    let mut tables = [16u8; 48];
    for (p, list) in entries.iter().enumerate() {
        for &(user, slot) in list {
            tables[16 + usize::from(slot)] = p as u8;
            if user < 16 {
                tables[usize::from(user)] = p as u8;
                tables[32 + usize::from(user)] = slot;
            }
        }
    }
    Ok((mask, tables))
}

/// [сессия sim-host, 2026-12-03] The client word `+0xa13b0` (`0x1339b80`, cached once: flag `+0x1d43c`, value
/// `+0x1d438` of the lobby `client+0x83f78`). `0x1339e30` serializes the lobby (type 775 `SyncLobbyState`,
/// schema `0x393eb90`, `0x1a6bc60`) with a bit writer of vtable `0x26a84d0` whose 0x400-byte buffer is flushed
/// by `0x9784b0`: unused bits of the last byte cleared (`0x1a6cb00`), then zlib CRC-32 (`0x1a72170`) of the
/// bytes; the end flushes the tail the same way. The result is `~crc_word(0xffffffff, crc)`, i.e. the zlib
/// CRC-32 of the four little-endian bytes of the stream CRC. `serialized` holds `bits` bits of that stream,
/// packed as the game's writer `0x1a6bae0` packs them (each byte from its low bit).
pub fn lobby_hash(serialized: &[u8], bits: usize) -> u32 {
    let len = bits.div_ceil(8).min(serialized.len());
    let mut crc = crc_bytes(!0, &serialized[..len.saturating_sub(1)]);
    if let Some(&last) = serialized[..len].last() {
        let used = bits % 8;
        crc = crc_bytes(crc, &[if used == 0 { last } else { last & ((1u8 << used) - 1) }]);
    }
    !crc_words(!0, &[!crc])
}

/// The user mask `+0xa13b8` at game start (`0x1338370`): bit `m_userId` of every slot of control 2.
pub fn user_mask(slots: &[LobbySlot]) -> [u8; 2] {
    let mut mask = [0u8; 2];
    for slot in slots.iter().filter(|s| s.control == 2) {
        let user = slot.user_id.unwrap_or(16);
        if user < 16 {
            mask[usize::from(user >> 3)] |= 1 << (user & 7);
        }
    }
    mask
}

/// Engine RNG state as `0xb61c40` (record `+0x1c`, full records only) hashes it: words `0x37613d0`,
/// `0x37613d4`, 15 streams at `0x37613d8`, 15 backup streams at `0x3761450` (each `{acc, packed}`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RngSync {
    pub header: [u32; 2],
    pub streams: [crate::random::EngineRandom; crate::random::STREAM_COUNT],
    pub backup: [crate::random::EngineRandom; crate::random::STREAM_COUNT],
}

impl RngSync {
    /// After game seeding `0xb61e90`: header qword 1, streams `seeded(seed)`, backup streams `seeded(0)`.
    pub fn seeded(seed: u32) -> Self {
        Self {
            header: [1, 0],
            streams: crate::random::seeded_streams(seed),
            backup: crate::random::seeded_streams(0),
        }
    }

    /// `0xb61c40`: `~crc` over the 62 words. Full records only, so no game sample yet (playback writes 0).
    pub fn hash(&self) -> u32 {
        let mut c = crc_words(!0, &self.header);
        for s in self.streams.iter().chain(self.backup.iter()) {
            c = crc_words(c, &[s.acc, s.packed]);
        }
        !c
    }
}

/// Mismatch of one record against a reference: (byte offset, hasher RVA or 0 for `+0x08`, expected, actual).
pub fn compare_records(expected: &SyncRecord, actual: &SyncRecord) -> Vec<(u16, u32, u32, u32)> {
    let mut out = Vec::new();
    let pairs = std::iter::once((8u16, 0u32)).chain(SUBSYSTEMS.iter().copied());
    for (offset, hasher) in pairs {
        let (e, a) = (expected.at_offset(offset).unwrap_or(0), actual.at_offset(offset).unwrap_or(0));
        if e != a {
            out.push((offset, hasher, e, a));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames captured by `snapshot_host.py --sync-records` on `snapshot_06` and cut by
    /// `decomp/scripts/sync_fixture.py`: one line per frame, see that script for the columns.
    const SAMPLES: &str = include_str!("../testdata/sync_98785_snapshot06.txt");

    struct Frame {
        sum: u32,
        game: GameObjectSync,
        record: SyncRecord,
        client: ClientSync,
        client_crc: u32,
        serialized: Vec<u8>,
    }

    fn hex_u32(s: &str) -> u32 {
        u32::from_str_radix(s, 16).expect("hex")
    }

    fn hex_bytes(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
    }

    fn frames() -> Vec<Frame> {
        parse(SAMPLES)
    }

    fn parse(text: &str) -> Vec<Frame> {
        text.lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|line| {
                let f: Vec<&str> = line.split_whitespace().collect();
                let game = GameObjectSync {
                    field_0: hex_u32(f[2]),
                    field_4: hex_u32(f[3]),
                    field_c: hex_u32(f[4]),
                    value_14: hex_u32(f[5]),
                    global: hex_u32(f[6]),
                };
                // the cut checks that the other 71 words were 0 (playback record)
                let mut words = vec![0; RECORD_WORDS];
                words[0] = hex_u32(f[7]);
                let count: usize = f[9].parse().expect("count");
                let messages = (0..count)
                    .map(|k| {
                        let m: Vec<&str> = f[10 + k].split(',').collect();
                        SessionMessage {
                            player: hex_u32(m[0]) as u8,
                            kind: hex_u32(m[1]) as u8,
                            tick: hex_u32(m[2]),
                            payload_crc: hex_u32(m[3]),
                        }
                    })
                    .collect();
                Frame {
                    sum: hex_u32(f[1]),
                    game,
                    record: SyncRecord { words },
                    client: ClientSync::from_raw(&hex_bytes(f[8]), messages).expect("client"),
                    client_crc: hex_u32(f[10 + count]),
                    serialized: hex_bytes(f[11 + count]),
                }
            })
            .collect()
    }

    #[test]
    fn crc_matches_zlib_and_the_game_table() {
        assert_eq!(CRC_TABLE[1], 0x7707_3096);
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc_words(!0, &[0x0403_0201]), crc_bytes(!0, &[1, 2, 3, 4]));
        assert_eq!(fold16(0x1234_5678), 0x1234 ^ 0x5678);
    }

    #[test]
    fn lobby_hash_is_crc_of_the_stream_crc_with_the_tail_masked() {
        // 12 bits: the last byte's high nibble is not part of the stream.
        let stream = [0x5a, 0xf3];
        let crc = crc32(&[0x5a, 0x03]);
        assert_eq!(lobby_hash(&stream, 12), crc32(&crc.to_le_bytes()));
        assert_eq!(lobby_hash(&stream, 16), crc32(&crc32(&stream).to_le_bytes()));
    }

    #[test]
    fn record_word_matches_the_game_on_every_sample() {
        let frames = frames();
        assert!(frames.len() >= 100);
        for f in &frames {
            assert_eq!(f.record.words.len(), RECORD_WORDS);
            assert_eq!(SyncRecord::playback(&f.game), f.record);
            assert_eq!(f.record.at_offset(8), Some(f.game.hash()));
        }
    }

    /// `serialized` of a frame is the game's 0x1a6c670 output for the record it folded: the previous frame's.
    #[test]
    fn serialization_is_byte_identical_to_the_game() {
        let frames = frames();
        for pair in frames.windows(2) {
            let record = &pair[0].record;
            let mut writer = BitWriter::default();
            writer.write(8, record.words.len() as u32);
            for &w in &record.words {
                writer.write(32, w);
            }
            assert_eq!(writer.bit_len(), 2312);
            assert_eq!(record.serialize(), pair[1].serialized);
        }
    }

    #[test]
    fn client_chain_matches_the_game_on_every_sample() {
        for f in &frames() {
            assert_eq!(f.client.chain(), f.client_crc);
        }
    }

    #[test]
    fn playback_sum_matches_the_game_on_every_sample() {
        let frames = frames();
        for pair in frames.windows(2) {
            let (before, now) = (&pair[0], &pair[1]);
            let sum = playback_sum(&before.client, now.client.command_crc, &before.record);
            assert_eq!(sum, now.sum);
            assert_eq!(fold16(sum), fold16(now.sum));
        }
    }

    #[test]
    fn command_crc_matches_the_game_on_every_sample() {
        let frames = frames();
        let mut messages = 0;
        for pair in frames.windows(2) {
            assert_eq!(next_command_crc(&pair[0].client), pair[1].client.command_crc, "loop pair");
            messages += pair[0].client.messages.len();
        }
        assert!(messages > 100);
    }

    /// The whole chain from the previous frame only: what a Rust run needs to produce `replay.sync`.
    #[test]
    fn next_sum_from_the_previous_frame_alone() {
        let frames = frames();
        for pair in frames.windows(2) {
            let sum = next_playback_sum(&pair[0].client, &SyncRecord::playback(&pair[0].game));
            assert_eq!(sum, pair[1].sum);
        }
    }

    /// From the first sample alone, frame after frame with only the messages (as replay events) and the game
    /// object words of each frame: every sum equals the game's, and so does the state after each frame.
    #[test]
    fn playback_runs_from_one_state_with_replay_messages_and_game_words() {
        let frames = frames();
        // the fixture's frames have no user joins or leaves: event id 0 stands for any other event
        let events = |client: &ClientSync| -> Vec<ReplayMessage> {
            client
                .messages
                .iter()
                .map(|m| ReplayMessage {
                    game_loop: m.tick,
                    user_id: m.player,
                    event_id: 0,
                    payload_crc: m.payload_crc,
                    join: None,
                })
                .collect()
        };
        let mut sync = PlaybackSync::new(frames[0].client.clone(), frames[0].record.clone(), events(&frames[0].client));
        for f in &frames[1..] {
            let messages = events(&f.client);
            assert!(messages.iter().all(|m| m.game_loop == sync.next_loop()));
            assert_eq!(sync.frame(&messages, &f.game), Ok(f.sum));
            assert_eq!(sync.client, f.client);
            assert_eq!(sync.record, f.record);
        }
    }

    /// Every frame of a whole capture: `SYNC_FIXTURE=<sync_fixture.py --frames 1000000 output>`
    /// `cargo test -p hots-replay-core -- --ignored whole_capture`.
    #[test]
    #[ignore]
    fn whole_capture() {
        let path = std::env::var("SYNC_FIXTURE").expect("SYNC_FIXTURE");
        let frames = parse(&std::fs::read_to_string(path).expect("fixture"));
        let mut equal = [0usize; 5];
        for pair in frames.windows(2) {
            let (before, now) = (&pair[0], &pair[1]);
            equal[0] += usize::from(SyncRecord::playback(&now.game) == now.record);
            equal[1] += usize::from(now.client.chain() == now.client_crc);
            equal[2] += usize::from(before.record.serialize() == now.serialized);
            equal[3] += usize::from(next_command_crc(&before.client) == now.client.command_crc);
            equal[4] += usize::from(next_playback_sum(&before.client, &before.record) == now.sum);
        }
        println!("{} frame pairs: record {}, client chain {}, serialization {}, +0xa13c0 {}, sum {}",
            frames.len() - 1, equal[0], equal[1], equal[2], equal[3], equal[4]);
        assert!(equal.iter().all(|&n| n == frames.len() - 1));
    }

    /// snapshot_06: `replay.initData` slots (10 users in slots 0..9, teams 0 ×5 and 1 ×5, six open observer
    /// slots) and the map's player list as the game holds it (ids 0..12, 15; controls 3, 1 ×10, 4 ×3) give the
    /// client's `+0xa13b8` and `+0xa13c8..+0xa13f8` bytes of that snapshot.
    #[test]
    fn client_tables_of_snapshot_06() {
        let mut slots: Vec<LobbySlot> = (0..10)
            .map(|u| LobbySlot { control: 2, user_id: Some(u), team_id: u / 5, observe: 0, tandem_leader_user_id: None })
            .collect();
        slots.extend((0..6).map(|_| LobbySlot { control: 1, user_id: None, team_id: 0, observe: 1, tandem_leader_user_id: None }));
        let controls = [(0, 3), (1, 1), (2, 1), (3, 1), (4, 1), (5, 1), (6, 1), (7, 1), (8, 1), (9, 1), (10, 1), (11, 4), (12, 4), (15, 4)];
        let players: Vec<MapPlayer> = controls.iter().map(|&(id, control)| MapPlayer { id, control }).collect();
        let (mask, tables) = client_tables(&slots, &players).unwrap();
        let snapshot = "ff03010203040506070809 0a1010101010100102030405060708090a101010101010000102030405060708091010101010 10";
        let bytes: Vec<u8> = snapshot
            .replace(' ', "")
            .as_bytes()
            .chunks(2)
            .map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap())
            .collect();
        assert_eq!(mask, [bytes[0], bytes[1]]);
        assert_eq!(&tables[..], &bytes[2..]);
    }

    #[test]
    fn tandem_slot_joins_its_leaders_player() {
        let human = |user, team| LobbySlot { control: 2, user_id: Some(user), team_id: team, observe: 0, tandem_leader_user_id: None };
        let mut follower = human(3, 1);
        follower.tandem_leader_user_id = Some(1);
        let slots = [human(0, 0), human(1, 1), follower];
        let players = [MapPlayer { id: 0, control: 3 }, MapPlayer { id: 1, control: 1 }, MapPlayer { id: 2, control: 1 }];
        let (mask, tables) = client_tables(&slots, &players).unwrap();
        assert_eq!(mask, [0b1011, 0]);
        assert_eq!(&tables[..4], &[1, 2, 16, 2]); // user 3 plays player 2 with its leader
        assert_eq!(&tables[16..19], &[1, 2, 2]);
        assert_eq!(&tables[32..36], &[0, 1, 16, 2]);
    }

    /// After a user's leave event its later messages are not hashed; the leave itself is.
    #[test]
    fn leave_clears_the_users_bit_after_hashing_the_leave() {
        let frames = frames();
        let mut client = frames[0].client.clone();
        let message = |event_id| ReplayMessage { game_loop: 7, user_id: 2, event_id, payload_crc: 5, join: None };
        let before = client.command_crc;
        assert_eq!(client.execute(&message(101)), Ok(true));
        assert_ne!(client.command_crc, before);
        assert!(!client.user_active(2));
        let after_leave = client.command_crc;
        assert_eq!(client.execute(&message(27)), Ok(false));
        assert_eq!(client.command_crc, after_leave);
        assert_eq!(client.execute(&message(5)), Ok(true));
        assert!(client.execute(&message(102)).is_err());
    }

    /// A join sets the user's bit after hashing the join with the player byte it had; an observer gets player 16,
    /// a hijacking user the player of the user it clones.
    #[test]
    fn join_sets_the_bit_and_the_users_player() {
        let frames = frames();
        let join = |user_id, observe, clone| ReplayMessage {
            game_loop: 7,
            user_id,
            event_id: 102,
            payload_crc: 5,
            join: Some(UserJoin { observe, hijack_clone_user_id: clone }),
        };
        let mut client = frames[0].client.clone();
        client.execute(&ReplayMessage { event_id: 101, join: None, ..join(2, 0, None) }).unwrap();
        let mut expected = client.clone();
        expected.command_crc = command_crc(client.command_crc, &SessionMessage::from(join(2, 0, None)), client.slots[2]);
        expected.players[0] |= 1 << 2;
        assert_eq!(client.execute(&join(2, 0, None)), Ok(true));
        assert_eq!(client, expected);

        let mut observer = client.clone();
        observer.execute(&join(3, 1, Some(4))).unwrap();
        assert_eq!(observer.slots[3], 16);
        let mut hijack = client.clone();
        hijack.execute(&join(3, 0, Some(4))).unwrap();
        assert_eq!(hijack.slots[3], client.slots[4]);
        let mut observer_without_player = client.clone();
        observer_without_player.slots[3] = 16;
        observer_without_player.execute(&join(3, 1, Some(4))).unwrap();
        assert_eq!(observer_without_player.slots[3], client.slots[4]);
        assert!(client.clone().execute(&join(16, 0, None)).is_err());
    }

    #[test]
    fn compare_reports_the_subsystem() {
        let a = SyncRecord { words: vec![0; RECORD_WORDS] };
        let mut b = a.clone();
        b.words[(0x1c - 8) / 4] = 5;
        assert_eq!(compare_records(&a, &b), vec![(0x1c, 0xb61c40, 0, 5)]);
        assert!(compare_records(&a, &a).is_empty());
    }

    #[test]
    fn rng_hash_covers_all_62_words() {
        let seeded = RngSync::seeded(0x1234);
        let mut changed = seeded.clone();
        changed.backup[14].packed ^= 1;
        assert_ne!(seeded.hash(), changed.hash());
        let mut words = vec![1u32, 0];
        for s in seeded.streams.iter().chain(seeded.backup.iter()) {
            words.extend([s.acc, s.packed]);
        }
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(bytes.len(), 0xf8);
        assert_eq!(seeded.hash(), crc32(&bytes));
    }
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
