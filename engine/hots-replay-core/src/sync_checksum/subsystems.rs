//! Base98785 full-record hashers. Inputs are simulation state, in host order.
//! Emit a word only when all selected paths have their inputs.
use super::{crc_bytes, crc_words};

#[path = "crc_children.rs"]
mod children;
pub use children::Child;
#[path = "crc_effect_node.rs"]
mod effect_node;
pub use effect_node::{EffectLocation, EffectTail};
#[path = "crc_ai.rs"]
pub mod ai;
#[path = "crc_manager.rs"]
mod manager;
pub use manager::{DataEntry, DataTable};
#[path = "crc_player.rs"]
mod player;
pub use player::{PlayerRow, PlayerTail};
#[path = "crc_unit.rs"]
mod unit;
pub use unit::UnitTail;
#[path = "crc_team.rs"]
mod team;
pub use team::AiTeam;
#[path = "crc_behavior.rs"]
mod behavior;
pub use behavior::{Buff, BuffStack, LinkedLists, NamedRow};
#[path = "crc_trigger.rs"]
mod trigger;
pub use trigger::TriggerEntry;

/// 0x9fe320, 0x98c8f0 (playback path), 0x1ff1e80, 0xb16f90 and 0xb182c0.
pub fn scalar(value: u32) -> u32 {
    !crc_words(!0, &[value])
}

/// 0xa67570 -> 0xa676f0. The final player mask is exactly two bytes.
pub fn player_masks(words: &[u32; 18], players: u16) -> u32 {
    !crc_bytes(crc_words(!0, words), &players.to_le_bytes())
}

/// 0x9a6660 -> 0x75c030. All nine forward tables precede all nine
/// reverse tables. Reverse links are maintained by 0x9a6bc0 for slots 0..15.
pub fn alliances(forward: &[[u32; 16]; 9]) -> u32 {
    let mut crc = !0;
    for table in forward {
        crc = crc_words(crc, table);
    }
    for table in forward {
        let mut reverse = [0; 16];
        for (source, mask) in table.iter().enumerate() {
            for (target, bits) in reverse.iter_mut().enumerate() {
                *bits |= ((mask >> target) & 1) << source;
            }
        }
        crc = crc_words(crc, &reverse);
    }
    !crc
}

/// 0x1ff2da0 hashes the bytes of each newly loaded, nonempty include.
/// Its raw CRC becomes the register for the preceding signature word.
/// The synthetic entry script is passed directly to the compiler.
pub fn include_signature(previous: u32, contents: &[u8]) -> u32 {
    if contents.is_empty() {
        return previous;
    }
    !crc_words(crc_bytes(!0, contents), &[previous])
}

/// 0xb18b60 increments the order serial, skipping zero on wrap.
#[derive(Default)]
pub struct OrderSerial(u32);

impl OrderSerial {
    pub fn allocate(&mut self) {
        self.0 = self.0.wrapping_add(1).max(1);
    }

    pub fn value(&self) -> u32 {
        self.0
    }

    pub fn checksum(&self) -> u32 {
        scalar(self.0)
    }
}

/// A nested serializer supplies fields, never a precomputed CRC. A missing
/// child aborts the whole word. Empty arrays are distinct from missing inputs.
#[derive(Clone, Copy)]
pub enum Field<'a> {
    Byte(u8),
    Short(u16),
    Word(u32),
    Words(&'a [u32]),
    Bytes(&'a [u8]),
    Record(&'a [Field<'a>]),
    Child(&'a Child<'a>),
    /// 0xbf7740. Null and allocated-but-empty have distinct encodings.
    DataTable(Option<DataTable<'a>>),
    PlayerTail(&'a PlayerTail<'a>),
    UnitTail(&'a UnitTail<'a>),
    AiTeam(&'a AiTeam<'a>),
    Buff(&'a Buff<'a>),
    LinkedLists(&'a LinkedLists<'a>),
    List40(&'a [NamedRow<'a, 5>]),
    List50(&'a [NamedRow<'a, 2>]),
    TriggerEntry(&'a TriggerEntry<'a>),
    /// 0x201f900, 0x2022000, 0x2019e00 and 0x201d4c0.
    TaggedLink(Option<u16>, u8),
    Missing(u32),
}

pub type Result<T> = std::result::Result<T, Missing>;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Missing(pub u32);

struct Chain(u32);
impl Chain {
    #[track_caller]
    fn bytes(&mut self, data: &[u8]) {
        self.0 = crc_bytes(self.0, data);
    }
    #[track_caller]
    fn short(&mut self, v: u16) {
        self.bytes(&v.to_le_bytes());
    }
    #[track_caller]
    fn word(&mut self, v: u32) {
        self.0 = crc_words(self.0, &[v]);
    }
    #[track_caller]
    fn words(&mut self, data: &[u32]) {
        self.0 = crc_words(self.0, data);
    }
    #[track_caller]
    fn count(&mut self, n: usize) {
        self.word(u32::try_from(n).expect("engine count exceeds u32"));
    }
    #[track_caller]
    fn field(&mut self, v: Field<'_>) -> Result<()> {
        match v {
            Field::Byte(b) => self.bytes(&[b]),
            Field::Short(s) => self.short(s),
            Field::Word(w) => self.word(w),
            Field::Words(w) => self.words(w),
            Field::Bytes(b) => self.bytes(b),
            Field::Record(r) => self.records(r)?,
            Field::Child(child) => self.child(child)?,
            Field::DataTable(table) => self.data_table(table),
            Field::PlayerTail(tail) => self.player_tail(tail)?,
            Field::UnitTail(tail) => self.unit_tail(tail)?,
            Field::AiTeam(team) => self.team(team),
            Field::Buff(buff) => self.buff(buff)?,
            Field::LinkedLists(lists) => self.linked_lists(lists),
            Field::List40(rows) => self.named_rows(rows),
            Field::List50(rows) => self.named_rows(rows),
            Field::TriggerEntry(entry) => self.trigger_entry(entry)?,
            Field::TaggedLink(link, player) => {
                self.short(link.unwrap_or(u16::MAX));
                self.bytes(&[player & 31]);
            }
            Field::Missing(rva) => return Err(Missing(rva)),
        }
        Ok(())
    }
    #[track_caller]
    fn records(&mut self, records: &[Field<'_>]) -> Result<()> {
        for &record in records {
            self.field(record)?;
        }
        Ok(())
    }

    /// The tag and both links participate even for a free slot.
    fn pool(&mut self, pool: &Pool<'_>, shift: u32) -> Result<()> {
        self.word(pool.limit);
        self.count(pool.slots.len());
        for (i, slot) in pool.slots.iter().enumerate() {
            self.word(slot.tag);
            for link in slot.links {
                self.short(link);
            }
            if (i as u32) < pool.limit && slot.tag >> shift == i as u32 {
                self.field(slot.payload)?;
            }
        }
        self.short(pool.head[0]);
        self.word(pool.count);
        self.short(pool.tail[0]);
        for i in 1..4 {
            self.short(pool.head[i]);
            self.short(pool.tail[i]);
        }
        Ok(())
    }

    /// 0x970280, 0x202f310. The bit vector selects between the free
    /// link and the virtual serializer. Padding bits are included.
    fn bitmap(&mut self, pool: &BitmapPool<'_>) -> Result<()> {
        if pool.bits.len() != pool.slots.len().div_ceil(32) {
            return Err(Missing(0x970280));
        }
        self.count(pool.slots.len());
        self.words(pool.bits);
        for (i, &(link, payload)) in pool.slots.iter().enumerate() {
            if pool.bits[i / 32] & (1 << (i % 32)) == 0 {
                self.word(link);
            } else {
                self.field(payload)?;
            }
        }
        self.words(&pool.trailer);
        Ok(())
    }
}

pub struct Slot<'a> {
    pub tag: u32,
    pub links: [u16; 2],
    pub payload: Field<'a>,
}
pub struct Pool<'a> {
    pub limit: u32,
    pub slots: &'a [Slot<'a>],
    pub head: [u16; 4],
    pub tail: [u16; 4],
    pub count: u32,
}
pub struct BitmapPool<'a> {
    pub bits: &'a [u32],
    pub slots: &'a [(u32, Field<'a>)],
    pub trailer: [u32; 3],
}

/// Decoded fields of the object behind 0x34f01c0. Input words keep their
/// original byte offsets divided by four, including holes.
pub struct Game<'a> {
    pub counter: u32,
    pub raw: &'a [u32; 0x29],
    pub clock: u32,
    pub section_40: Field<'a>,
    pub section_50: Field<'a>,
    pub section_b0: Field<'a>,
    pub section_b8: Field<'a>,
    pub c8: [u32; 2],
    pub d0: [u32; 4],
    pub e0: &'a [u32; 68],
    pub field_1f0: &'a [u32; 68],
    pub field_300: [u32; 4],
}
pub struct PlayerBanks<'a> {
    pub players: &'a [Field<'a>; 16],
    pub decoded: [u32; 5],
    pub rows: &'a [[u8; 17]; 16],
    pub flags: [u8; 2],
    pub word: u32,
}
pub struct ClientBank<'a> {
    pub virtual_state: Field<'a>,
    pub id: u16,
    pub flags: [u8; 3],
    pub words: [u32; 16],
    pub at_78: Field<'a>,
    pub at_80: [u32; 3],
    pub indexed: [Field<'a>; 2],
    pub index: u32,
}
pub struct AiEntry<'a> {
    pub data: &'a [u8],
    pub metadata: [u32; 3],
    pub children: Field<'a>,
}
pub struct MapState<'a> {
    pub pairs: &'a [[u32; 2]; 16],
    pub rows: &'a [[u32; 4]; 16],
    pub words: [u32; 16],
    pub wide: [u64; 16],
    pub arrays: &'a [[u32; 16]; 3],
    pub blocks: &'a [(u32, &'a [u8]); 16],
    pub flags: [u8; 64],
    pub indices: [u32; 16],
    /// 0x2830a0 string keys in player, bank and slot order.
    pub keys: &'a [[[u32; 11]; 4]; 16],
}
pub struct BankState<'a> {
    pub first: [Field<'a>; 2],
    pub header: [u32; 2],
    pub ids: &'a [u32],
    pub records: &'a [Field<'a>],
    pub entries: &'a [[u32; 6]],
    pub extra: Field<'a>,
    pub short: u16,
    pub end: [u32; 2],
}
pub struct CatalogState<'a> {
    pub prefix: [Field<'a>; 3],
    pub words: &'a [u32; 0x69],
    pub at_22: [Field<'a>; 2],
    pub at_3a: [Field<'a>; 5],
    pub at_50: [Field<'a>; 3],
    pub at_5c: Field<'a>,
    pub at_62: Field<'a>,
    pub tail: &'a [u32],
}

/// One group at 0x202c7f0. Links and priorities in a subgroup are
/// followed by the subgroup's unit count. The eighth byte is padding.
#[derive(Clone, Debug, Default)]
pub struct SelectionGroup {
    pub active: u8,
    pub tags: Vec<u32>,
    pub indices: Vec<u8>,
    pub subgroups: Vec<[u8; 7]>,
}

impl Chain {
    fn selection(&mut self, group: &SelectionGroup) -> Result<()> {
        let n = group.tags.len();
        if n > 32 || group.indices.len() != n || group.subgroups.len() > 32 {
            return Err(Missing(0x202c7f0));
        }
        self.bytes(&[n as u8, group.subgroups.len() as u8, group.active]);
        self.words(&group.tags);
        self.bytes(&group.indices);
        for subgroup in &group.subgroups {
            self.bytes(subgroup);
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Selections {
    pub players: [SelectionGroup; 16],
    pub player_groups: [[SelectionGroup; 10]; 16],
    pub users: [SelectionGroup; 16],
    pub user_groups: [[SelectionGroup; 10]; 16],
}

/// Event subscriptions in lookup order, including disabled-event gaps
/// in the tag sequence. Keys can include several subscription tags.
#[derive(Default)]
pub struct EventTable {
    pub buckets: u32,
    pub entries: Vec<(u32, Vec<u32>)>,
}

pub struct EventRegistry {
    pub banks: [[Vec<u32>; 72]; 2],
    pub tables: [EventTable; 72],
}

impl EventRegistry {
    /// 0xa388a0 links a trigger once per list. 0xac0450 unlinks the tag
    /// on disable but preserves the bucket even when its last tag leaves.
    pub fn update(&mut self, event: usize, tag: u32, key: Option<Option<u32>>, enable: bool) {
        let change = |tags: &mut Vec<u32>| {
            if enable {
                if !tags.contains(&tag) {
                    tags.push(tag);
                }
            } else {
                tags.retain(|v| *v != tag);
            }
        };
        change(&mut self.banks[0][event]);
        let Some(key) = key else {
            return;
        };
        let Some(key) = key else {
            change(&mut self.banks[1][event]);
            return;
        };
        let table = &mut self.tables[event];
        if let Some((_, tags)) = table.entries.iter_mut().find(|e| e.0 == key) {
            change(tags);
            return;
        }
        if !enable {
            return;
        }
        let mut size = table.buckets.max(16);
        let chain = table
            .entries
            .iter()
            .filter(|e| e.0 % size == key % size)
            .count();
        if size < 4096 && chain > size.ilog2() as usize + 4 {
            size *= 2;
            table.entries.sort_by_key(|e| e.0 % size);
        }
        table.buckets = size;
        let pos = table.entries.partition_point(|e| e.0 % size < key % size);
        table.entries.insert(pos, (key, vec![tag]));
    }
}

impl Default for EventRegistry {
    fn default() -> Self {
        Self {
            banks: std::array::from_fn(|_| std::array::from_fn(|_| Vec::new())),
            tables: std::array::from_fn(|_| EventTable::default()),
        }
    }
}

pub struct RegionRecord<'a> {
    pub header: [u32; 8],
    pub inside: &'a [u32],
}

/// Top-level field order of 0x9708a0 for a full X-ray in replay mode
/// (the hasher's second dword is zero). The data for child calls must
/// come from their serializers. Missing child input prevents emission.
pub enum Input<'a> {
    /// +0x10 g
    Game(&'a Game<'a>),
    /// +0x18 value
    Manager228(u32),
    /// +0x1c rng
    Random(&'a super::RngSync),
    /// +0x20 words, players
    PlayerMasks(&'a [u32; 18], u16),
    /// +0x24
    Empty24,
    /// +0x28 generation, layer
    Navigation(u8, u32),
    /// +0x2c grid
    Grid(&'a crate::unit_grid::UnitGrid),
    /// +0x30
    Replay30,
    /// +0x34
    Replay34,
    /// +0x38
    Replay38,
    /// +0x3c
    Replay3c,
    /// +0x40
    Replay40,
    /// +0x44
    Replay44,
    /// +0x48 counter
    WorldCounter(u32),
    /// +0x4c tables
    Alliances(&'a [[u32; 16]; 9]),
    /// +0x50 lists
    PlayerLists(&'a [[&'a [u32]; 4]; 16]),
    /// +0x54 p
    Players(&'a PlayerBanks<'a>),
    /// +0x58 clients
    Clients(&'a [ClientBank<'a>; 16]),
    /// +0x5c banks
    Selection(&'a Selections),
    /// +0x60 header, rows, buffers
    PlayerBuffers(u32, &'a [[u32; 6]], &'a [([u32; 2], &'a [u8]); 16]),
    /// +0x64 pool, extra
    Pool64(&'a Pool<'a>, u32),
    /// +0x68 pool, lists
    Pool68(&'a Pool<'a>, &'a [[&'a [u32]; 16]]),
    /// +0x6c pool
    Pool6c(&'a Pool<'a>),
    /// +0x70 items
    Objects(&'a [Field<'a>]),
    /// +0x74 first, second, players
    TwoPools(&'a BitmapPool<'a>, &'a BitmapPool<'a>, &'a [Field<'a>; 16]),
    /// +0x78 pool
    Pool78(&'a Pool<'a>),
    /// +0x7c pool
    Pool7c(&'a Pool<'a>),
    /// +0x80 pool
    Pool80(&'a Pool<'a>),
    /// +0x84 header, items
    List84(u32, &'a [Field<'a>]),
    /// +0x88 header, items
    Persistents(u32, &'a [Field<'a>]),
    /// +0x8c pool, lists
    Units(&'a Pool<'a>, &'a [[&'a [u32]; 16]]),
    /// +0x90 pool
    Bitmap90(&'a BitmapPool<'a>),
    /// +0x94 first, rest
    Manager94(u32, Field<'a>),
    /// +0x98 two banks, followed by keyed event lists
    Manager98(&'a EventRegistry),
    /// +0x9c
    Empty9c,
    /// +0xa0 values
    ArrayA0(&'a [u32]),
    /// +0xa4 values
    TableA4(&'a [u32; 32]),
    /// +0xa8 header, bank, pairs, sections, tail, extra
    ManagerA8(
        &'a [u32; 23],
        Field<'a>,
        &'a [[u32; 2]],
        &'a [Field<'a>; 7],
        [u32; 2],
        Field<'a>,
    ),
    /// +0xac pool
    PoolAc(&'a Pool<'a>),
    /// +0xb0 values
    ArrayB0(&'a [u32]),
    /// +0xb4 threads, scheduler, pool
    Threads(&'a [Field<'a>], Field<'a>, Field<'a>),
    /// +0xb8 records, entries, tail
    Regions(&'a [RegionRecord<'a>], &'a [[u32; 4]], &'a [u32]),
    /// +0xbc pool
    BitmapBc(&'a BitmapPool<'a>),
    /// +0xc0 signature
    GalaxyCode(u32),
    /// +0xc4 roots, objects, strings
    GalaxyVm(&'a [u32; 8], Field<'a>, Field<'a>),
    /// +0xc8 entries
    RegistrationsC8(&'a [(Field<'a>, &'a [Field<'a>], [u32; 3])]),
    /// +0xcc entries
    RegistrationsCc(&'a [(&'a [[u32; 2]], Field<'a>, [u32; 5])]),
    /// +0xd0 controller, globals, ids, state, extra
    Ai(Field<'a>, [u32; 4], &'a [u32], Field<'a>, Option<Field<'a>>),
    /// +0xd4 manager
    AiBanks(Option<(&'a [u32; 17], &'a [AiEntry<'a>])>),
    /// +0xd8 items, tail
    ManagerD8(&'a [(u32, &'a [u32], Field<'a>, u32)], u32),
    /// +0xdc header, items
    ListDc([u32; 2], &'a [Field<'a>]),
    /// +0xe0 header, items
    ListE0([u32; 6], &'a [Field<'a>]),
    /// +0xe4 header, items
    ListE4([u32; 3], &'a [Field<'a>]),
    /// +0xe8 s
    Catalog(&'a CatalogState<'a>),
    /// +0xec header, items
    ListEc([u32; 3], &'a [Field<'a>]),
    /// +0xf0 header, items
    ListF0([u32; 12], &'a [Field<'a>]),
    /// +0xf4 header, players, items
    ListF4([u32; 2], &'a [u32; 16], &'a [Field<'a>]),
    /// +0xf8 header, first, players, keys
    Names(u32, Field<'a>, &'a [Field<'a>; 16], &'a [[u32; 16]; 3]),
    /// +0xfc s
    Banks(&'a BankState<'a>),
    /// +0x100 limit, slots, heads, count, tails
    BytePool(u32, &'a [(u32, [u8; 2], Field<'a>)], [u8; 4], u32, [u8; 4]),
    /// +0x104 s
    Map(&'a MapState<'a>),
    /// +0x108 slots, active, records, entries
    Registry(u32, u32, &'a [Field<'a>], &'a [Field<'a>]),
    /// +0x10c bits, players, flags, groups, tail
    PlayerBits(
        &'a [[u32; 32]; 16],
        &'a [u32; 16],
        [u8; 4],
        [Field<'a>; 3],
        [u32; 5],
    ),
    /// +0x110 limit, slots, meta
    Pool110(u32, &'a [([u32; 3], [u32; 2])], &'a [u32; 9]),
    /// +0x114 header, items
    List114([u32; 3], &'a [Field<'a>]),
    /// +0x118 enabled
    Switch(bool),
    /// +0x120 header, callbacks
    Effects(u32, &'a [Option<&'a BitmapPool<'a>>; 7]),
    /// +0x124 serial
    Order(&'a OrderSerial),
}

impl Input<'_> {
    pub fn checksum(self) -> Result<(u16, u32)> {
        use Input::*;
        let mut c = Chain(!0);
        let offset = match self {
            Game(g) => {
                c.word(g.counter);
                c.words(&g.raw[1..5]);
                c.word(g.clock);
                c.word(g.raw[6]);
                c.bytes(&[g.raw[7] as u8]);
                c.words(&g.raw[8..15]);
                c.field(g.section_40)?;
                c.field(g.section_50)?;
                c.words(&g.raw[24..36]);
                c.words(&g.raw[37..41]);
                c.field(g.section_b0)?;
                c.field(g.section_b8)?;
                c.words(&g.c8);
                c.words(&g.d0);
                c.words(g.e0);
                c.words(g.field_1f0);
                c.words(&g.field_300);
                0x10
            }
            Manager228(value) => {
                c.word(value);
                0x18
            }
            Random(rng) => {
                return Ok((0x1c, rng.hash()));
            }
            PlayerMasks(words, players) => {
                return Ok((0x20, player_masks(words, players)));
            }
            Empty24 => 0x24,
            Navigation(generation, layer) => {
                c.bytes(&[generation]);
                c.word(layer);
                0x28
            }
            Grid(grid) => {
                return Ok((0x2c, grid.subsystem_crc()));
            }
            Replay30 => 0x30,
            Replay34 => 0x34,
            Replay38 => 0x38,
            Replay3c => 0x3c,
            Replay40 => 0x40,
            Replay44 => 0x44,
            WorldCounter(counter) => {
                c.word(counter);
                0x48
            }
            Alliances(tables) => {
                return Ok((0x4c, alliances(tables)));
            }
            PlayerLists(lists) => {
                for list in lists.iter().flatten() {
                    c.count(list.len());
                    c.words(list);
                }
                0x50
            }
            Players(p) => {
                c.records(p.players)?;
                c.words(&p.decoded);
                for row in p.rows {
                    c.bytes(row);
                }
                c.bytes(&p.flags);
                c.word(p.word);
                0x54
            }
            Clients(clients) => {
                for p in clients {
                    c.field(p.virtual_state)?;
                    c.short(p.id);
                    c.bytes(&p.flags);
                    c.words(&p.words);
                    c.field(p.at_78)?;
                    c.words(&p.at_80);
                    c.records(&p.indexed)?;
                    c.word(p.index);
                }
                0x58
            }
            Selection(banks) => {
                for (selection, controls) in [
                    (&banks.players, &banks.player_groups),
                    (&banks.users, &banks.user_groups),
                ] {
                    for group in selection.iter().rev() {
                        c.selection(group)?;
                    }
                    for groups in controls.iter().rev() {
                        for group in groups {
                            c.selection(group)?;
                        }
                    }
                }
                0x5c
            }
            PlayerBuffers(header, rows, buffers) => {
                c.word(header);
                c.count(rows.len());
                for row in rows {
                    c.words(row);
                }
                for (pair, data) in buffers {
                    c.words(pair);
                    c.bytes(data);
                }
                0x60
            }
            Pool64(pool, extra) => {
                c.pool(pool, 18)?;
                c.word(extra);
                0x64
            }
            Pool68(pool, lists) => {
                c.pool(pool, 18)?;
                c.player_lists(lists);
                0x68
            }
            Pool6c(pool) => {
                c.pool(pool, 20)?;
                0x6c
            }
            Objects(items) => {
                c.records(items)?;
                0x70
            }
            TwoPools(first, second, players) => {
                c.bitmap(first)?;
                c.bitmap(second)?;
                c.records(players)?;
                0x74
            }
            Pool78(pool) => {
                c.pool(pool, 20)?;
                0x78
            }
            Pool7c(pool) => {
                c.pool(pool, 18)?;
                0x7c
            }
            Pool80(pool) => {
                c.pool(pool, 23)?;
                0x80
            }
            List84(header, items) => {
                c.word(header);
                c.records(items)?;
                0x84
            }
            Persistents(header, items) => {
                c.word(header);
                c.records(items)?;
                0x88
            }
            Units(pool, lists) => {
                c.pool(pool, 22)?;
                c.player_lists(lists);
                0x8c
            }
            Bitmap90(pool) => {
                c.bitmap(pool)?;
                0x90
            }
            Manager94(first, rest) => {
                c.word(first);
                c.field(rest)?;
                0x94
            }
            Manager98(registry) => {
                // 0xa36350 walks both complete arrays before 0xa35950.
                for tags in registry.banks.iter().flatten() {
                    c.count(tags.len());
                    c.words(tags);
                }
                for table in &registry.tables {
                    c.word(table.buckets);
                    c.count(table.entries.len());
                    for (key, tags) in &table.entries {
                        c.word(*key);
                        c.count(tags.len());
                        c.words(tags);
                    }
                }
                0x98
            }
            Empty9c => 0x9c,
            ArrayA0(values) => {
                c.count(values.len());
                c.words(values);
                0xa0
            }
            TableA4(values) => {
                c.table_a4(values);
                0xa4
            }
            ManagerA8(header, bank, pairs, sections, tail, extra) => {
                c.words(header);
                c.field(bank)?;
                c.count(pairs.len());
                for pair in pairs {
                    c.words(pair);
                }
                c.records(sections)?;
                c.words(&tail);
                c.field(extra)?;
                0xa8
            }
            PoolAc(pool) => {
                c.pool(pool, 22)?;
                0xac
            }
            ArrayB0(values) => {
                c.count(values.len());
                c.words(values);
                0xb0
            }
            Threads(threads, scheduler, pool) => {
                c.count(threads.len());
                c.records(threads)?;
                c.field(scheduler)?;
                c.field(pool)?;
                0xb4
            }
            Regions(records, entries, tail) => {
                c.count(records.len());
                for item in records.iter().rev() {
                    c.words(&item.header);
                    c.count(item.inside.len());
                    c.words(item.inside);
                }
                c.count(entries.len());
                for v in entries.iter().rev() {
                    c.words(v);
                }
                c.count(tail.len());
                c.words(tail);
                0xb8
            }
            BitmapBc(pool) => {
                c.bitmap(pool)?;
                0xbc
            }
            GalaxyCode(signature) => {
                c.word(signature);
                0xc0
            }
            GalaxyVm(roots, objects, strings) => {
                c.words(roots);
                c.field(objects)?;
                c.field(strings)?;
                0xc4
            }
            RegistrationsC8(entries) => {
                c.count(entries.len());
                for &(id, items, tail) in entries {
                    c.field(id)?;
                    c.count(items.len());
                    c.records(items)?;
                    c.words(&tail);
                }
                0xc8
            }
            RegistrationsCc(entries) => {
                c.count(entries.len());
                for &(items, id, tail) in entries {
                    c.count(items.len());
                    for pair in items {
                        c.words(pair);
                    }
                    c.field(id)?;
                    c.words(&tail);
                }
                0xcc
            }
            Ai(controller, globals, ids, state, extra) => {
                c.field(controller)?;
                c.words(&globals);
                c.count(ids.len());
                c.words(ids);
                c.field(state)?;
                if let Some(item) = extra {
                    c.field(item)?;
                }
                0xd0
            }
            AiBanks(manager) => {
                if let Some((header, items)) = manager {
                    c.words(header);
                    c.count(items.len());
                    for entry in items {
                        c.count(entry.data.len());
                        c.bytes(entry.data);
                        c.words(&entry.metadata);
                        if entry.metadata[2] > 0 {
                            c.field(entry.children)?;
                        }
                    }
                }
                0xd4
            }
            ManagerD8(items, tail) => {
                c.count(items.len());
                for &(id, words, child, value) in items {
                    c.word(id);
                    c.count(words.len());
                    c.words(words);
                    c.field(child)?;
                    c.word(value);
                }
                c.word(tail);
                0xd8
            }
            ListDc(header, items) => {
                c.words(&header);
                c.records(items)?;
                0xdc
            }
            ListE0(header, items) => {
                c.words(&header);
                c.records(items)?;
                0xe0
            }
            ListE4(header, items) => {
                c.words(&header);
                c.records(items)?;
                0xe4
            }
            Catalog(s) => {
                c.records(&s.prefix)?;
                c.words(&s.words[30..32]);
                // 0x9bcf57 consumes only the low byte at +0x80.
                c.bytes(&[s.words[32] as u8]);
                c.records(&s.at_22)?;
                c.word(s.words[56]);
                c.records(&s.at_3a)?;
                c.words(&s.words[76..79]);
                c.records(&s.at_50)?;
                c.words(&s.words[86..91]);
                c.field(s.at_5c)?;
                c.words(&s.words[94..98]);
                c.field(s.at_62)?;
                c.words(&s.words[100..105]);
                c.count(s.tail.len());
                c.words(s.tail);
                0xe8
            }
            ListEc(header, items) => {
                c.words(&header);
                c.records(items)?;
                0xec
            }
            ListF0(header, items) => {
                c.words(&header);
                c.records(items)?;
                0xf0
            }
            ListF4(header, players, items) => {
                c.words(&header);
                c.words(players);
                c.records(items)?;
                0xf4
            }
            Names(header, first, players, keys) => {
                c.word(header);
                c.field(first)?;
                c.records(players)?;
                // 0xacfc49 hashes the empty string even when the lookup failed.
                for key in keys.iter().flatten() {
                    c.word(*key);
                }
                0xf8
            }
            Banks(s) => {
                c.records(&s.first)?;
                c.word(s.header[1]);
                c.word(s.header[0]);
                c.count(s.ids.len());
                c.words(s.ids);
                c.count(s.records.len());
                c.records(s.records)?;
                c.count(s.entries.len());
                for row in s.entries {
                    c.words(&row[..2]);
                }
                c.field(s.extra)?;
                c.short(s.short);
                c.words(&s.end);
                0xfc
            }
            BytePool(limit, slots, heads, count, tails) => {
                c.word(limit);
                c.count(slots.len());
                for (i, &(tag, links, payload)) in slots.iter().enumerate() {
                    c.word(tag);
                    c.bytes(&links);
                    if (i as u32) < limit && tag >> 24 == i as u32 {
                        c.field(payload)?;
                    }
                }
                c.bytes(&heads[..1]);
                c.word(count);
                c.bytes(&tails[..1]);
                for i in 1..4 {
                    c.bytes(&[heads[i], tails[i]]);
                }
                0x100
            }
            Map(s) => {
                for v in s.pairs {
                    c.words(v);
                }
                for v in s.rows {
                    c.words(&v[..3]);
                    // 0xa05156 hashes the flag at +12 without the padding.
                    c.bytes(&[v[3] as u8]);
                }
                c.words(&s.words);
                for v in s.wide {
                    c.bytes(&v.to_le_bytes());
                }
                for v in s.arrays {
                    c.words(v);
                }
                for &(key, data) in s.blocks {
                    c.word(key);
                    c.bytes(data);
                }
                c.bytes(&s.flags);
                c.words(&s.indices);
                for bank in s.keys.iter().flatten() {
                    c.words(bank);
                }
                0x104
            }
            Registry(slots, active, records, entries) => {
                c.word(slots);
                c.word(active);
                c.records(records)?;
                c.count(entries.len());
                c.records(entries)?;
                0x108
            }
            PlayerBits(bits, players, flags, groups, tail) => {
                for row in bits {
                    c.words(row);
                }
                c.words(players);
                c.bytes(&flags);
                c.records(&groups)?;
                c.words(&tail);
                0x10c
            }
            Pool110(limit, slots, meta) => {
                c.word(limit);
                c.count(slots.len());
                for (i, (head, body)) in slots.iter().enumerate() {
                    c.words(head);
                    if (i as u32) < limit && head[0] >> 20 == i as u32 {
                        c.words(body);
                    }
                }
                for i in [0, 4, 5, 1, 6, 2, 7, 3, 8] {
                    c.word(meta[i]);
                }
                0x110
            }
            List114(header, items) => {
                c.words(&header);
                c.records(items)?;
                0x114
            }
            Switch(enabled) => {
                c.word(u32::from(enabled));
                0x118
            }
            Effects(header, callbacks) => {
                c.word(header);
                for &callback in callbacks.iter().flatten() {
                    c.bitmap(callback)?;
                }
                0x120
            }
            Order(serial) => {
                return Ok((0x124, serial.checksum()));
            }
        };
        Ok((offset, !c.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0x9bcf57 between the two words and 0x2023430.
    #[test]
    fn catalog_crc_flag_width_and_order() {
        let mut words = [0; 0x69];
        words[31] = 7;
        words[32] = 0xaabbccdd;
        let empty = Field::Record(&[]);
        let state = CatalogState {
            prefix: [empty; 3],
            words: &words,
            at_22: [Field::Short(0x1234), empty],
            at_3a: [empty; 5],
            at_50: [empty; 3],
            at_5c: empty,
            at_62: empty,
            tail: &[],
        };
        let crc = crc_words(!0, &[0, 7]);
        let crc = crc_bytes(crc, &[0xdd, 0x34, 0x12]);
        assert_eq!(Input::Catalog(&state).checksum(), Ok((0xe8, !crc_words(crc, &[0; 19]))));
    }
    use crate::sync_checksum::crc32;

    #[test]
    fn disable_preserves_the_bucket_and_reenable_moves_the_trigger_to_the_tail() {
        let mut r = EventRegistry::default();
        for tag in [1, 1, 2] {
            r.update(31, tag, Some(Some(17)), true);
        }
        r.update(31, 1, Some(Some(17)), false);
        r.update(31, 1, Some(Some(17)), true);
        assert_eq!(r.banks[0][31], [2, 1]);
        assert_eq!(r.tables[31].entries, [(17, vec![2, 1])]);
        r.update(31, 3, Some(Some(1)), true);
        r.update(31, 3, Some(Some(1)), false);
        assert_eq!(r.tables[31].entries[0], (1, vec![]));
        r.update(31, 4, Some(None), true);
        assert_eq!(r.banks[1][31], [4]);
    }

    #[test]
    fn includes_chain_the_previous_signature_after_the_source() {
        let first = include_signature(0, b"abc");
        assert_eq!(first, crc32(b"abc\0\0\0\0"));
        assert_eq!(include_signature(first, b""), first);
        let mut bytes = b"def".to_vec();
        bytes.extend(first.to_le_bytes());
        assert_eq!(include_signature(first, b"def"), crc32(&bytes));
    }

    #[test]
    fn selection_requires_an_index_for_every_tag() {
        let mut banks = Selections::default();
        banks.users[2].tags.push(17);
        assert!(Input::Selection(&banks).checksum().is_err());
        banks.users[2].indices.push(0);
        assert!(Input::Selection(&banks).checksum().is_ok());
    }

    #[test]
    fn player_rows_include_the_leading_byte() {
        let mut rows = [[0; 17]; 16];
        rows[0][0] = 9;
        let players = PlayerBanks {
            players: &[Field::Bytes(&[]); 16],
            decoded: [0; 5],
            rows: &rows,
            flags: [1, 2],
            word: 3,
        };
        let mut bytes = vec![0; 20 + 16 * 17];
        bytes[20] = 9;
        bytes.extend([1, 2, 3, 0, 0, 0]);
        assert_eq!(
            Input::Players(&players).checksum(),
            Ok((0x54, crc32(&bytes)))
        );
    }

    #[test]
    fn serial_skips_zero() {
        let mut serial = OrderSerial(u32::MAX);
        serial.allocate();
        assert_eq!(
            Input::Order(&serial).checksum(),
            Ok((0x124, crc32(&1u32.to_le_bytes())))
        );
    }

    #[test]
    fn bitmap_selects_payload_and_propagates_missing_children() {
        let slots = [
            (7, Field::Record(&[Field::Missing(0x1234)])),
            (9, Field::Byte(8)),
        ];
        let mut pool = BitmapPool {
            bits: &[2],
            slots: &slots,
            trailer: [0; 3],
        };
        let mut bytes = vec![2, 0, 0, 0, 2, 0, 0, 0, 7, 0, 0, 0, 8];
        bytes.extend([0; 12]);
        assert_eq!(Input::BitmapBc(&pool).checksum(), Ok((0xbc, crc32(&bytes))));
        pool.bits = &[1];
        assert_eq!(Input::BitmapBc(&pool).checksum(), Err(Missing(0x1234)));
        pool.bits = &[];
        assert!(Input::BitmapBc(&pool).checksum().is_err());
    }

    #[test]
    fn free_slots_keep_links_and_skip_payloads() {
        let slots = [Slot {
            tag: 1,
            links: [2, 3],
            payload: Field::Missing(0xb213c0),
        }];
        let mut pool = Pool {
            slots: &slots,
            limit: 0,
            head: [0; 4],
            tail: [0; 4],
            count: 0,
        };
        let mut bytes = vec![0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 2, 0, 3, 0];
        bytes.extend([0; 20]);
        assert_eq!(Input::Pool6c(&pool).checksum(), Ok((0x6c, crc32(&bytes))));
        pool.limit = 1;
        assert_eq!(Input::Pool6c(&pool).checksum(), Err(Missing(0xb213c0)));
    }

    #[test]
    fn table_moves_word_29_before_28() {
        let mut values = std::array::from_fn(|i| i as u32);
        let got = Input::TableA4(&values).checksum();
        values.swap(28, 29);
        assert_eq!(
            got,
            Ok((
                0xa4,
                crc32(
                    &values
                        .into_iter()
                        .flat_map(u32::to_le_bytes)
                        .collect::<Vec<_>>()
                )
            ))
        );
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
