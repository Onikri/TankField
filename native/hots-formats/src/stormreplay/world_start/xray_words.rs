//! Proven Base98785 `0x9708a0` (`CGame` / world checksum) X-ray words for `partial_tick_state`.
//!
//! Each word emitted here matches `~crc32` (`hots_replay_core::sync_checksum::crc32`) initialized
//! at `0xffffffff` in `0x9708a0`.
//!
//! Proven unconditionally empty (`crc32(0u32.to_le_bytes()) == 0x2144df1c`) in `ReplayNativeWorld`:
//! - `+0x84` (`0xb31700`): hashes `u32` `[0x36df728]` (read-only outside replay load `0xb317c0`) and
//!   intrusive list `[0x36df760]` (sole allocator `0xb32550` <- `0xb32930` <- unimplemented effect
//!   handler `0xb25fc0`). Always `0x2144df1c`.
//! - `+0xa0` (`0xac48d0`): hashes count `*(u32*)(0x38619b8 + 8)` and dword array (`0xac4fc0` ->
//!   `0x2f719b8`, sole `.text` xref). Mutated only by unimplemented `0xac5000` (`0xa8e930`),
//!   `0xac4d20` (`0x20dd320`), `0xac5390` (`0x20dd350`), and `0x20dd300`/`0x20dd3a0`. Always
//!   `0x2144df1c`.
//! - `+0xc8` (`0x1ce8a90`): hashes count `*(u32*)([0x34f0220] + 8)` (initialized to `0` by
//!   `0x1ce9a10` from `0x97b010`; sole mutator `0x1cf9250` called only by unimplemented native
//!   registration `0x1ffae13` in `0x1ff94e0`). Always `0x2144df1c`.
//! - `+0xcc` (`0x1cea660`): hashes count `*(u32*)([0x34f0228] + 8)` (initialized to `0` by
//!   `0x1ceadb0` from `0x97b010`; sole mutators `0x1cf93f0`, `0x1cfb3c0`, `0x1cff8d0` called
//!   only by unimplemented native registrations `0x1ffae2c`, `0x1ffae42`, `0x1ffae54` in
//!   `0x1ff94e0`). Always `0x2144df1c`.
//!
//! Partial inputs:
//! - `+0x88` (`0xb55a20`): list length and active entries. The empty
//!   list is handled here. See `PersistentPool::sync_bytes` for `0xb54e20`.
//! - `+0x8c` (`0xb6db80`): calls `0xb683a0` (`VA 0x7ff6f14583a0`), which walks every allocated
//!   `CUnit` in `[0x3de02c0]`/`[0x3de02c4]` and calls the 562-line `0xb687d0(unit, &crc)`
//!   over full `CUnit` internal engine state (`+0x18..+0x2f0`), before hashing `[0x2f3d470]` and
//!   `[0x2f3d458]`/`[0x2f3d468]`. Because `0xb687d0` requires full `CUnit` state unmodeled by
//!   `UnitPool`, `+0x8c` is omitted rather than approximated.

use hots_replay_core::sync_checksum::subsystems::Input;

/// 0xa67c00 clears 9 qwords and sets every bit except 15. 0xb17070
/// enables the switch. No supported messages invoke its setter 0xb17090.
pub(super) fn emit_proven_words(live_persistents: usize, mut emit: impl FnMut(Input<'_>)) {
    emit(Input::PlayerMasks(&[0; 18], u16::MAX >> 1));
    emit(Input::Switch(true));
    emit(Input::List84(0, &[]));
    emit(Input::ArrayA0(&[]));
    emit(Input::RegistrationsC8(&[]));
    emit(Input::RegistrationsCc(&[]));
    if live_persistents == 0 {
        emit(Input::Persistents(0, &[]));
    }
}

pub(super) fn emit_startup_managers(pool7c: &super::pool7c::Pool7c, mut emit: impl FnMut(Input<'_>)) {
    use hots_replay_core::sync_checksum::subsystems::{BitmapPool, Field};

    // Live Pool7c: the engine global notify-area slot pool (0x1ce65b0).
    pool7c.emit(&mut emit);

    // No bitmap entries in these managers on the supported startup path.
    // 0xb4f170 also serializes a count for each player's intrusive list.
    let empty = BitmapPool {
        bits: &[],
        slots: &[],
        trailer: [0; 3],
    };
    // 0xb37a90 dispatches the six registered effect pool serializers
    // (0xb379f0..0xb37a70, then 0xb379d0). Slot zero has no callback.
    emit(Input::Effects(
        0,
        &[
            None,
            Some(&empty),
            Some(&empty),
            Some(&empty),
            Some(&empty),
            Some(&empty),
            Some(&empty),
        ],
    ));
    emit(Input::Bitmap90(&empty));
    emit(Input::Registry(0, 0, &[], &[]));
    emit(Input::ManagerD8(&[], 0));

    // Base98785 initial data at 2f72d58, 2f72830 and 2f722d8 (2f6fb80: `transmissions`).
    // Live list nodes require the corresponding child serializers.
    emit(Input::ListDc([1, 0], &[]));
    emit(Input::ListE4([0, 1, 0], &[]));
    emit(Input::ListE0([1, 0, 0, 0, 0, 0], &[]));

    // 0x9fafd0 returns the global table at 2f6fc50 outside a local override.
    let mut table = [0; 32];
    table[7] = u32::MAX;
    emit(Input::TableA4(&table));
}

/// Start locations in object order. Each player's bit vector contains the
/// opposing team's location indices, trimmed at the last set bit.
pub(super) fn emit_starts(startup: &super::StartupWorld, mut emit: impl FnMut(Input<'_>)) {
    let mut starts = Vec::new();
    for (player, &id) in startup.player_start_ids.iter().enumerate() {
        if startup.lobby_player_slots & (1 << player) == 0 {
            continue;
        }
        let Some(id) = id else { return };
        let Some(point) = startup.points.get(&u64::from(id)) else {
            return;
        };
        let Some(team) = startup
            .lobby_teams
            .iter()
            .position(|mask| mask & (1 << player) != 0)
        else {
            return;
        };
        starts.push((id, player, team, point));
    }
    starts.sort_by_key(|s| s.0);
    if starts.is_empty() || starts.windows(2).any(|s| s[0].0 == s[1].0) {
        return;
    }
    let mut rows = Vec::new();
    let mut data = [[0u8; 2]; 16];
    let mut pairs = [[u32::MAX, 0]; 16];
    for (index, &(id, player, team, point)) in starts.iter().enumerate() {
        rows.push([
            id,
            point.position[0] as u32,
            point.position[1] as u32,
            point.facing as u32,
            1,
            1,
        ]);
        pairs[player][0] = index as u32;
        for (i, &(_, _, other, _)) in starts.iter().enumerate() {
            if other != team {
                data[player][i / 8] |= 1 << (i % 8);
                pairs[player][1] = i as u32 + 1;
            }
        }
    }
    let buffers =
        std::array::from_fn(|p| (pairs[p], &data[p][..(pairs[p][1] as usize).div_ceil(8)]));
    emit(Input::PlayerBuffers(1, &rows, &buffers));
}

/// 0xb221d0 allocates an empty record when a CAbilAugment is
/// constructed (0xc03610) and for the channel stage of a cast order
/// (0xbac570, freed by 0xbad210). Slot ownership survives between ticks.
///
/// The pool header `[0x2f72aa8]` keeps four lists (heads `+0..+6`, counts `+0xc..+0x12`), each pushed at its head
/// (`links = [old head, 0xffff]`): 0 the live records, 1 the records freed in this step (`0xb222f0`; 3 once the
/// generation reaches 0xfffff), 2 the records to reuse. A record off list 0 has the index bits of its tag inverted.
/// `0xb21f40` takes the head of list 2 (`0xb22680`) or else the slot at `limit` (`[0x36d28e0]`, which raises
/// `high` `[0x36d28e4]`; the slot keeps its generation, 0 becomes 1). At the end of the step `0xb224b0` (`0x9859a6`)
/// moves list 1, head first, onto list 2 and `0xb220a0` trims: while slot `limit - 1` is not live it leaves its
/// list, keeps only its generation and `limit` drops.
#[derive(Default)]
pub(super) struct AugmentPool {
    /// `[0x2f72ab0]`: 0xb221d0 counts every allocation; frees do not.
    allocations: u32,
    /// `[0x36d28e0]`: the next fresh slot.
    limit: u32,
    seen: std::collections::BTreeSet<u32>,
    types: std::collections::BTreeMap<String, usize>,
    owners: Vec<Option<u32>>,
    /// Slots up to `high` (`[0x36d28e4]`).
    slots: Vec<hots_replay_core::sync_checksum::subsystems::Slot<'static>>,
    /// The four lists, oldest first (the last is the head).
    lists: [Vec<u16>; 4],
    unsupported: bool,
}

impl AugmentPool {
    const LIVE: usize = 0;
    const FREED: usize = 1;
    const REUSE: usize = 2;
    const SPENT: usize = 3;

    /// Push `index` at the head of `list` (`links = [old head, 0xffff]`, the old head's `+6` = `index`).
    fn push(&mut self, list: usize, index: u16) {
        let head = self.lists[list].last().copied().unwrap_or(u16::MAX);
        if head != u16::MAX {
            self.slots[head as usize].links[1] = index;
        }
        self.slots[index as usize].links = [head, u16::MAX];
        self.lists[list].push(index);
    }

    /// `0xb225f0` / `0xb22680`: unlink `index` from `list`.
    fn unlink(&mut self, list: usize, index: u16) {
        let [prev, next] = self.slots[index as usize].links;
        if prev != u16::MAX {
            self.slots[prev as usize].links[1] = next;
        }
        if next != u16::MAX {
            self.slots[next as usize].links[0] = prev;
        }
        self.slots[index as usize].links = [u16::MAX; 2];
        self.lists[list].retain(|&i| i != index);
    }

    fn flip(&mut self, index: u16) {
        let tag = self.slots[index as usize].tag;
        self.slots[index as usize].tag = (!(tag >> 20) << 20) | (tag & 0xfffff);
    }

    /// `owner`: the unit of a CAbilAugment record, `None` for a channel record.
    fn insert(&mut self, owner: Option<u32>) -> Option<u16> {
        use hots_replay_core::sync_checksum::subsystems::{Field, Slot};
        // 0xb21f40: list 2's head, else the slot at `limit`.
        let index = if let Some(&index) = self.lists[Self::REUSE].last() {
            self.flip(index);
            self.unlink(Self::REUSE, index);
            index
        } else {
            if self.limit >= 0x1000 {
                self.unsupported = true;
                return None;
            }
            let index = self.limit as u16;
            self.limit += 1;
            if self.slots.len() <= index as usize {
                self.slots.push(Slot { tag: 0, links: [u16::MAX; 2], payload: Field::Word(0) });
                self.owners.push(None);
            }
            let slot = &mut self.slots[index as usize];
            let generation = slot.tag & 0xfffff;
            if generation == 0xfffff {
                // 0xb21f40 files an exhausted slot on list 3 and takes the next one.
                self.unsupported = true;
                return None;
            }
            slot.tag = (u32::from(index) << 20) | generation.max(1);
            slot.links = [u16::MAX; 2];
            index
        };
        // 0xb221d0: onto list 0, an empty payload.
        self.push(Self::LIVE, index);
        self.slots[index as usize].payload = Field::Word(0);
        self.owners[index as usize] = owner;
        self.allocations = self.allocations.wrapping_add(1);
        Some(index)
    }

    // 0xb22270 checks generation, 0xb22470 also tests +8.
    pub(super) fn channel_live(&self, id: u32) -> bool {
        id.wrapping_add(1) & !1 != 0 && self.slots.get((id >> 20) as usize).is_some_and(|s| s.tag == id)
    }

    pub(super) fn channel_active(&self, id: u32) -> bool {
        use hots_replay_core::sync_checksum::subsystems::Field;
        self.channel_live(id) && matches!(self.slots[(id >> 20) as usize].payload, Field::Word(n) if n != 0)
    }

    pub(super) fn adjust_channel(&mut self, id: u32, add: bool) -> Result<(), String> {
        use hots_replay_core::sync_checksum::subsystems::Field;
        if !self.channel_live(id) { return Ok(()) }
        let Field::Word(count) = &mut self.slots[(id >> 20) as usize].payload else {
            return Err(format!("invalid channel payload {id:#x}"));
        };
        *count = if add { count.wrapping_add(1) } else { count.wrapping_sub(1) };
        Ok(())
    }

    /// 0xb221d0 for a cast order's channel (0xbac570): the record's id.
    /// The CAbilAugment records of units made earlier come first.
    pub(super) fn allocate_channel(
        &mut self,
        startup: &super::StartupWorld,
        units: &super::unit_pool::UnitPool,
    ) -> Result<u32, String> {
        self.update(startup, units);
        if self.unsupported {
            return Err("0xb221d0: the record pool is not modelled".into());
        }
        let index = self.insert(None).ok_or("0xb221d0: the record pool is full")?;
        Ok(self.slots[index as usize].tag)
    }

    /// 0xbad210 -> 0xb22270 (an id naming no live record does nothing) -> 0xb222f0.
    pub(super) fn free_channel(&mut self, id: u32) -> Result<(), String> {
        let index = (id >> 20) as usize;
        if id.wrapping_add(1) & !1 == 0 || index >= self.slots.len() || self.slots[index].tag != id {
            return Ok(());
        }
        if self.owners[index].is_some() || !self.lists[Self::LIVE].contains(&(index as u16)) {
            return Err(format!("0xbad210: record {id:#x} is not a channel record"));
        }
        self.remove(index as u16);
        Ok(())
    }

    /// `0xb222f0`: off list 0, the generation raised, onto list 1 (3 at 0xfffff) with the index bits inverted.
    fn remove(&mut self, index: u16) {
        let i = index as usize;
        self.owners[i] = None;
        self.unlink(Self::LIVE, index);
        let tag = self.slots[i].tag;
        let tag = (tag & !0xfffff) | (tag.wrapping_add(1) & 0xfffff);
        self.slots[i].tag = tag;
        let list = if tag & 0xfffff < 0xfffff { Self::FREED } else { Self::SPENT };
        self.push(list, index);
        self.flip(index);
    }

    /// `0xb224b0` at `0x9859a6`, after phase 1: list 1 onto list 2, then the trim `0xb220a0(pool, 0)`.
    pub(super) fn retire(&mut self) {
        while let Some(&index) = self.lists[Self::FREED].last() {
            self.unlink(Self::FREED, index);
            self.push(Self::REUSE, index);
        }
        while self.limit > 0 {
            let index = (self.limit - 1) as u16;
            let tag = self.slots[index as usize].tag;
            if tag >> 20 == u32::from(index) {
                break;
            }
            let list = if tag & 0xfffff != 0xfffff { Self::REUSE } else { Self::SPENT };
            self.unlink(list, index);
            self.slots[index as usize].tag = tag & 0xfffff;
            self.limit -= 1;
        }
    }

    pub(super) fn update(
        &mut self,
        startup: &super::StartupWorld,
        units: &super::unit_pool::UnitPool,
    ) {
        if self.unsupported {
            return;
        }
        self.seen.retain(|&tag| units.get(tag).is_some());
        for i in 0..self.owners.len() {
            if self.owners[i].is_some_and(|tag| !self.seen.contains(&tag)) {
                self.remove(i as u16);
            }
        }
        for (tag, unit) in units.iter() {
            if !self.seen.insert(tag) {
                continue;
            }
            let count = if let Some(&n) = self.types.get(&unit.unit_type) {
                n
            } else {
                let Ok(links) = startup.unit_type_abilities(&unit.unit_type) else {
                    self.unsupported = true;
                    return;
                };
                let n = links
                    .iter()
                    .filter(|id| {
                        startup.script_catalog.record_class("abil", id) == Ok("CAbilAugment")
                    })
                    .count();
                self.types.insert(unit.unit_type.clone(), n);
                n
            };
            for _ in 0..count {
                if self.insert(Some(tag)).is_none() {
                    return;
                }
            }
        }
    }

    pub(super) fn emit(&self, mut emit: impl FnMut(Input<'_>)) {
        if self.unsupported {
            return;
        }
        let head = |list: &[u16]| list.last().copied().unwrap_or(u16::MAX);
        let pool = hots_replay_core::sync_checksum::subsystems::Pool {
            limit: self.limit,
            slots: &self.slots,
            head: self.lists.each_ref().map(|list| head(list)),
            count: self.allocations,
            tail: self.lists.each_ref().map(|list| list.len() as u16),
        };
        emit(Input::Pool6c(&pool));
    }
}

/// 0xb1ec40 hashes the inline vector and the spill vector separately, followed
/// by the behavior link and the number of referring behaviors.
pub(super) fn emit_trackers(
    lists: &[super::unit_pool::SharedTracker],
    mut emit: impl FnMut(Input<'_>),
) {
    use hots_replay_core::sync_checksum::subsystems::{Field, Pool, Slot};
    if lists.len() > 512 {
        return;
    }
    let payloads: Vec<_> = lists
        .iter()
        .map(|list| {
            let (inline, spill) = list.tracked.split_at(list.tracked.len().min(8));
            [
                Field::Byte(inline.len() as u8),
                Field::Words(inline),
                Field::Word(spill.len() as u32),
                Field::Words(spill),
                Field::Byte(1),
                Field::Word(super::data_table::key_hash(list.link.as_bytes())),
                Field::Word(list.references),
                Field::Byte(u8::from(list.persistent)),
            ]
        })
        .collect();
    let n = lists.len() as u16;
    let slots: Vec<_> = payloads
        .iter()
        .enumerate()
        .map(|(i, payload)| Slot {
            tag: ((i as u32) << 23) | 1,
            links: [
                (i as u16).wrapping_sub(1),
                if i + 1 == lists.len() {
                    u16::MAX
                } else {
                    i as u16 + 1
                },
            ],
            payload: Field::Record(payload),
        })
        .collect();
    emit(Input::Pool80(&Pool {
        limit: n.into(),
        slots: &slots,
        head: [n.wrapping_sub(1), u16::MAX, u16::MAX, u16::MAX],
        count: n.into(),
        tail: [n, 0, 0, 0],
    }));
}

/// 0xac7aa0 -> 0xac78c0 -> 0xac7c80 -> 0xac6a00. Each occupied table
/// starts at 16 buckets. Each entry hashes its name and its stored lookup hash.
fn integer_bank_crc(section: &str, key: &str, value: i32) -> u32 {
    use super::data_table::key_hash;
    use hots_replay_core::sync_checksum::crc_words;
    let mut crc = !0;
    for label in [section, key, "Value"] {
        let hash = key_hash(label.as_bytes());
        crc = crc_words(crc, &[16, 1, hash, hash]);
    }
    !crc_words(crc, &[2, key_hash(value.to_string().as_bytes())])
}

/// Replay startup loads unsigned local banks. Preserve 0xaca000 load order
/// separately from the 16 per-player tables (0xad0790). More than one entry
/// at any level needs bucket-chain order and potentially resizing.
pub(super) fn emit_banks(
    loads: &[(u32, String)],
    banks: &std::collections::BTreeMap<(u32, String), u32>,
    values: &std::collections::BTreeMap<(u32, String, String), (i32, bool)>,
    mut emit: impl FnMut(Input<'_>),
) {
    use super::data_table::key_hash;
    use hots_replay_core::sync_checksum::subsystems::Field;
    if loads.len() != banks.len() {
        return;
    }
    let mut history = (loads.len() as u32).to_le_bytes().to_vec();
    let mut tables: [Vec<u8>; 16] = std::array::from_fn(|_| vec![0; 8]);
    for bank in loads {
        let Some(&id) = banks.get(bank) else { return };
        let (player, name) = bank;
        let Some(table) = tables.get_mut(*player as usize) else {
            return;
        };
        if table.len() != 8 {
            return;
        }
        let mut entries = values.iter().filter(|((handle, _, _), _)| *handle == id);
        let Some(((_, section, key), &(value, false))) = entries.next() else {
            return;
        };
        if entries.next().is_some() {
            return;
        }
        let hash = key_hash(name.as_bytes()).to_le_bytes();
        history.extend(hash);
        history.push(*player as u8);
        // 0xac7020: player, loaded and valid CRC, no signature, 20 signature bytes.
        table.clear();
        table.extend(16u32.to_le_bytes());
        table.extend(1u32.to_le_bytes());
        table.extend(hash);
        table.extend(hash);
        table.extend([*player as u8, 3, 0]);
        table.extend([0; 20]);
        table.extend(integer_bank_crc(section, key, value).to_le_bytes());
    }
    emit(Input::Names(
        banks.len() as u32,
        Field::Bytes(&history),
        &std::array::from_fn(|i| Field::Bytes(&tables[i])),
        &[[key_hash(b""); 16]; 3],
    ));
}

/// 0xae6bd0 registers objects in loader order. 0xae2220 visits their hash
/// chains, skipping the transient actor handle when the low flag is set.
/// Keep only the serialized fields once map loading finishes.
pub(super) fn map_registry(
    world: &super::StartupWorld,
    regions: &std::collections::BTreeMap<u32, u32>,
    points: &std::collections::BTreeMap<u32, u32>,
    units: &std::collections::BTreeMap<u64, u32>,
) -> Option<Vec<u32>> {
    use super::data_table::{key_hash, DataTable, Entry};
    let mut table = DataTable::default();
    let mut add = |key: String, kind, value| {
        table
            .set(&key, Entry { kind, value })
            .is_none()
            .then_some(())
    };
    for &id in &world.region_order {
        let handle = *regions.get(&id)?;
        add(format!("r{id}"), "region", handle)?;
        if let Some(name) = world.region_names.get(&id) {
            add(format!("r:{name}"), "region", handle)?;
        }
    }
    let mut doodads: Vec<_> = world.doodads.iter().map(|d| d.id).collect::<Option<_>>()?;
    doodads.sort_unstable();
    for id in doodads {
        add(format!("M{id}"), "actor", 0)?;
    }
    for (&id, &handle) in points {
        add(format!("p{id}"), "point", handle)?;
        if let Some(name) = world.point_names.get(&u64::from(id)) {
            add(format!("p:{name}"), "point", handle)?;
        }
    }
    for (&id, &tag) in units {
        add(format!("U{id}"), "unit", tag)?;
    }
    let mut fields = vec![table.bucket_count() as u32, table.ordered().count() as u32];
    for (key, entry) in table.ordered() {
        let hash = key_hash(key.as_bytes());
        let transient = entry.kind == "actor";
        fields.extend([hash, hash, u32::from(transient)]);
        if !transient {
            fields.push(entry.value);
        }
    }
    Some(fields)
}

/// Event dispatch classes in Base98785. The first bank is per event type.
/// Only classes with keyed dispatch also register a wildcard or a key.
pub(super) fn subscription(
    registry: &mut hots_replay_core::sync_checksum::subsystems::EventRegistry,
    world: &super::StartupWorld,
    event: &hots_replay_core::galaxy_runtime::Subscription<'_>,
    objects: &hots_replay_core::galaxy_runtime::Objects,
    enabled: bool,
) -> Option<()> {
    use hots_replay_core::galaxy_runtime::Object;
    let class = match event.native {
        "TriggerAddEventGeneric" => 4,
        "TriggerAddEventMapInit" => 0,
        "TriggerAddEventUnitStartedAttack2" => 44,
        "TriggerAddEventPlayerEffectUsed" => 31,
        "TriggerAddEventUnitBehaviorChange" => 62,
        "TriggerAddEventChatMessage" => 7,
        "TriggerAddEventUnitGainExperience" => 48,
        "TriggerAddEventUnitToken" => 71,
        "TriggerAddEventDialogControl" => 17,
        "TriggerAddEventTimer" => 40,
        "TriggerAddEventUnitBehaviorChangeFromCategory" => 63,
        "TriggerAddEventUnitHealed" => 42,
        "TriggerAddEventUnitDamageAbsorbed" => 68,
        "TriggerAddEventUnitDied" => 41,
        "TriggerAddEventUnitCreated" => 46,
        "TriggerAddEventPlayerLeft" => 16,
        "TriggerAddEventPlayerJoin" => 15,
        "TriggerAddEventPing" => 8,
        "TriggerAddEventUnitSelected" => 56,
        "TriggerAddEventUnitAbility" => 60,
        "TriggerAddEventUnitGainLevel" => 48,
        "TriggerAddEventUnitDamaged" => 41,
        "TriggerAddEventUnitProperty" => 50,
        "TriggerAddEventHeroTalentTreeSelected" => 36,
        "TriggerAddEventKeyPressed" => 21,
        "TriggerAddEventCustomDialogDismissed" => 12,
        "TriggerAddEventPlayerEffectUsedFromScope" => 32,
        "TriggerAddEventUnitClick" => 57,
        "TriggerAddEventUnitRegion" => 51,
        "TriggerAddEventTargetModeUpdate" => 30,
        "TriggerAddEventUnitRemoved" => 47,
        "TriggerAddEventUnitOrder" => 59,
        "TriggerAddDamageEvent" => 41,
        // 0x20462f0 allocates event 0x46 (0x1328ab0); 0x205da90 numbers UnitRemoved 0x2f the same way.
        "TriggerAddEventUnitNextWaypointUpdated" => 70,
        _ => return None,
    };
    let slot = event.trigger.checked_sub(1)?;
    if slot >= 4096 {
        return None;
    }
    let tag = (slot << 20) | 1;
    let key = match class {
        40 => Some(Some(*event.args.first()?)),
        50 | 63 => Some(Some(*event.args.get(1)?)),
        31 | 32 | 60 | 62 => {
            let name = if class == 60 {
                match event.copies.get(1)?.as_ref() {
                    Some(Object::AbilityCommand { catalog, .. }) => catalog.as_str(),
                    None if event.args.get(1) == Some(&0) => "",
                    _ => return None,
                }
            } else {
                objects.string(*event.args.get(1)?).ok()?
            };
            if name.is_empty() {
                Some(None)
            } else if class == 32 {
                Some(Some(super::data_table::key_hash(name.as_bytes())))
            } else {
                let family = match class {
                    31 => "Effect",
                    60 => "Abil",
                    _ => "Behavior",
                };
                Some(Some(
                    world
                        .script_catalog
                        .link_order
                        .as_ref()?
                        .probe_index(family, name)?,
                ))
            }
        }
        _ => None,
    };
    registry.update(class, tag, key, enabled);
    Some(())
}

/// 0x686820, 0x2019e00 and 0x6869c0. The stored 26-bit angle and
/// six-bit player number are sign-extended into separate dwords.
pub(super) fn write_location(
    out: &mut Vec<u8>,
    xyz: [i32; 3],
    unit: Option<(u32, u16, u8, i32)>,
    point: bool,
) {
    let (tag, link, player, facing) = unit.unwrap_or((0, u16::MAX, 16, 0));
    out.extend(tag.to_le_bytes());
    out.extend(link.to_le_bytes());
    out.push(player);
    for value in xyz {
        out.extend(value.to_le_bytes());
    }
    out.extend(((facing << 6) >> 6).to_le_bytes());
    out.extend(i32::from(player).to_le_bytes());
    out.extend(if unit.is_some() {
        [0x60, 0, 0]
    } else {
        [15 | (u8::from(point) << 4), 0, 0]
    });
}

/// Talent manager at 0x3677a30 (0xb0dd10). The selected talent index can
/// itself be zero. Preserve the reset sentinel for all unselected tiers.
/// 0xb103f0 resets three override maps (bucket count, entry count), four
/// generation counters and the final flag. The supported level, tier and
/// talent-selection operations leave these maps and counters untouched.
pub(super) fn emit_talents(
    selections: &[[Option<u32>; 32]; 16],
    levels: &[u32; 16],
    enabled: u32,
    mut emit: impl FnMut(Input<'_>),
) {
    use hots_replay_core::sync_checksum::subsystems::Field;
    let indices = selections.map(|tiers| tiers.map(|index| index.unwrap_or(u32::MAX)));
    emit(Input::PlayerBits(
        &indices,
        levels,
        enabled.to_le_bytes(),
        [Field::Words(&[0, 0]); 3],
        [1, 1, 1, 1, 0],
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talents_keep_index_zero_distinct_from_an_empty_tier() {
        let mut selected = [[None; 32]; 16];
        selected[14][31] = Some(0);
        let mut levels = [0; 16];
        levels[14] = 20;
        let mut checks = Vec::new();
        emit_talents(&selected, &levels, 0x8000_0001, |input| {
            let Input::PlayerBits(rows, players, flags, _, _) = input else { panic!() };
            assert_eq!(rows[14][31], 0);
            assert_eq!(rows[14][30], u32::MAX);
            assert_eq!(players[14], 20);
            assert_eq!(flags, [1, 0, 0, 128]);
            checks.push(input.checksum().unwrap().0);
        });
        assert_eq!(checks, [0x10c]);
    }

    #[test]
    fn registry_preserves_aliases_and_handles() {
        let mut world = super::super::StartupWorld::empty_for_test();
        world.region_order.push(11);
        world.region_names.insert(11, "North".into());
        let registry = map_registry(
            &world,
            &[(11, 77)].into(),
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        assert_eq!(&registry[..2], &[16, 2]);
        let mut names = Vec::new();
        for row in registry[2..].chunks_exact(4) {
            assert_eq!(row[0], row[1]);
            assert_eq!(&row[2..], &[0, 77]);
            names.push(row[0]);
        }
        for key in ["r11", "r:North"] {
            assert!(names.contains(&super::super::data_table::key_hash(key.as_bytes())));
        }
    }

    #[test]
    fn integer_bank_nested_tables_hash_the_text_value() {
        assert_eq!(
            integer_bank_crc("MapPlayCounts", "BattlefieldOfEternity", 1),
            0xe218dead
        );
        assert_ne!(
            integer_bank_crc("MapPlayCounts", "BattlefieldOfEternity", 2),
            0xe218dead
        );
    }

    #[test]
    fn augment_reuses_the_generation_and_unlinks_a_middle_slot() {
        let mut pool = AugmentPool::default();
        for tag in 1..=3 {
            pool.insert(Some(tag));
        }
        pool.remove(1);
        assert_eq!(pool.slots[0].links[1], 2);
        assert_eq!(pool.slots[2].links[0], 0);
        // Freed in this step: list 1, index bits inverted, not reused before 0xb224b0.
        assert_eq!(pool.lists[AugmentPool::FREED], [1]);
        assert_eq!(pool.slots[1].tag, (!1u32 << 20) | 2);
        pool.retire();
        assert_eq!(pool.lists[AugmentPool::REUSE], [1]);
        assert_eq!(pool.limit, 3);
        pool.insert(Some(4));
        assert_eq!(pool.lists[AugmentPool::LIVE], [0, 2, 1]);
        assert_eq!(pool.slots[1].tag, (1 << 20) | 2);
        assert_eq!(pool.slots[1].links, [2, u16::MAX]);
        assert_eq!(pool.owners[1], Some(4));
        // 0xb221d0 counts every allocation ([0x2f72ab0]); 0xb222f0 does not take it back.
        assert_eq!(pool.allocations, 4);
    }

    /// 0xbac570 takes a record for the channel and 0xbad210 gives it back (0xb22270 checks the id first); at the end
    /// of the step the trailing free slot is trimmed: generation only, on no list, `limit` back to 1 (eternal 765).
    #[test]
    fn channel_record_is_freed_by_id_and_trimmed_at_the_end_of_the_step() {
        let mut pool = AugmentPool::default();
        pool.insert(Some(7));
        let index = pool.insert(None).unwrap();
        let id = pool.slots[index as usize].tag;
        assert_eq!(id, (1 << 20) | 1);
        assert!(pool.channel_live(id));
        assert!(!pool.channel_active(id));
        pool.adjust_channel(id, true).unwrap();
        pool.adjust_channel(id, true).unwrap();
        pool.adjust_channel(id, false).unwrap();
        assert!(pool.channel_active(id));
        pool.adjust_channel(id, false).unwrap();
        assert!(!pool.channel_active(id));
        pool.free_channel(id).unwrap();
        assert!(!pool.channel_live(id));
        assert_eq!(pool.lists[AugmentPool::LIVE], [0]);
        assert_eq!(pool.allocations, 2);
        assert_ne!(pool.slots[index as usize].tag, id);
        // A stale id names no live record: nothing happens.
        pool.free_channel(id).unwrap();
        assert_eq!(pool.lists[AugmentPool::LIVE], [0]);
        // The CAbilAugment record is not a channel record.
        assert!(pool.free_channel(pool.slots[0].tag).is_err());
        pool.retire();
        assert_eq!((pool.limit, pool.slots.len()), (1, 2));
        assert_eq!((pool.slots[1].tag, pool.slots[1].links), (2, [u16::MAX; 2]));
        assert!(pool.lists[1..].iter().all(Vec::is_empty));
        // The next fresh slot keeps its generation.
        let again = pool.insert(None).unwrap();
        assert_eq!((again, pool.slots[1].tag), (1, (1 << 20) | 2));
    }

    #[test]
    fn empty_records_hash_their_count_and_active_persistents_are_withheld() {
        let mut words = std::collections::BTreeMap::new();
        emit_proven_words(0, |v| {
            let (offset, crc) = v.checksum().unwrap();
            words.insert(offset, crc);
        });
        for offset in [0x84, 0x88, 0xa0, 0xc8, 0xcc] {
            assert_eq!(words[&offset], 0x2144_df1c);
        }
        emit_proven_words(1, |v| assert_ne!(v.checksum().unwrap().0, 0x88));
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
