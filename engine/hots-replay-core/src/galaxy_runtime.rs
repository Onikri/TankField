//! Standalone host for bytecode produced from Galaxy sources. Guest addresses
//! refer to Rust-owned storage. The replay supplies the game state and clock.

use crate::galaxy_compile::{Abi, Program};
use crate::galaxy_scheduler::{Continuation, ThreadScheduler};
use crate::galaxy_vm::{self, CountUse, NativeArg, NativeStub, VmHost};
use crate::galaxy_vm_entry::WAITING;
use crate::tick::{GameClock, TICK};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const TABLE: u64 = 0x10_0000_0000;
const RECORDS: u64 = 0x20_0000_0000;
const OFFSETS: u64 = 0x30_0000_0000;
const THREADS: u64 = 0x40_0000_0000;
const TEMP: u64 = 0x50_0000_0000;
const HOST_ERROR: u32 = 0x2008_ff00;
const START_TRIGGER: u32 = 0x2008_ff01;
const PAGE: usize = 4096;

#[derive(Default)]
struct Memory(BTreeMap<u64, Box<[u8; PAGE]>>);

impl Memory {
    fn read<const N: usize>(&self, address: u64) -> [u8; N] {
        std::array::from_fn(|index| {
            let address = address.wrapping_add(index as u64);
            self.0
                .get(&(address / PAGE as u64))
                .map_or(0, |page| page[address as usize % PAGE])
        })
    }

    fn write(&mut self, mut address: u64, mut data: &[u8]) {
        while !data.is_empty() {
            let offset = address as usize % PAGE;
            let len = data.len().min(PAGE - offset);
            let page = self
                .0
                .entry(address / PAGE as u64)
                .or_insert_with(|| Box::new([0; PAGE]));
            page[offset..offset + len].copy_from_slice(&data[..len]);
            address = address.wrapping_add(len as u64);
            data = &data[len..];
        }
    }
}

#[derive(Copy, Clone)]
struct Entry {
    index: u16,
    pc: u32,
    locals: u32,
    argument_bytes: u32,
}

#[derive(Debug)]
pub struct RuntimeError {
    pub tick: u64,
    pub function: Option<String>,
    pub native: Option<String>,
    pub detail: String,
}

/// The script-facing callbacks into the application's replay world. Returning
/// an error stops the VM before the next instruction.
pub trait NativeWorld {
    fn invoke(
        &mut self,
        thread: u64,
        name: &str,
        args: &[u32],
        objects: &mut Objects,
    ) -> Result<u32, String>;
    fn finish_thread(&mut self, _thread: u64, _objects: &mut Objects) {}
    /// A thread run outside any trigger entry (`0x6ac300` -> `0x28e4cc0`: `lib*_InitLib`, `InitMap`).
    fn begin_entryless(&mut self, _thread: u64) {}
    /// Called after each world native: the world hands over the engine events it raised.
    fn after_native(&mut self, _objects: &mut Objects) {}
    /// `0xbfb130` -> `0xbfaf30`: a generic event `name` sent by `sender`; the world copies into the event's table the
    /// sender's thread-table entries whose key starts with `event.<name>.` (none without a thread record).
    fn send_event(&mut self, _sender: u64, _name: &str, _event: u64, _objects: &mut Objects) -> Result<(), String> {
        Ok(())
    }
    /// A thread created for generic event `event` (record `+0x10`): its `DataTableGet` reads that event's table first
    /// (`0x208b5f0`: `0xa8e620`, kind 4, `+0x28`).
    fn bind_event(&mut self, _thread: u64, _event: u64) {}
    /// The event freed (`0x9f98b0` on its table `+0x28`).
    fn drop_event(&mut self, _event: u64, _objects: &mut Objects) -> Result<(), String> {
        Ok(())
    }
    /// Called when the game clock moves.
    fn advance_clock(&mut self, _clock: &GameClock, _objects: &mut Objects) {}
    /// The step's revealer walk `0xaed480` (`0x985910`): after the unit pass, before phase 1's `0xac0c90`; a world
    /// releases the handles its timed revealers held.
    fn advance_revealers(&mut self, _objects: &mut Objects) {}
    /// `SoundtrackWait` (`0x20d60f0`) waits only on a resolved soundtrack link (`0x5e17d0`, `0x5f1cd0`).
    fn soundtrack_link(&self, _catalog: &str) -> bool {
        false
    }
    /// The players a soundtrack wait needs (`0xa8d710` kind 4): playing (`PlayerStatus` 1) and of type 1.
    fn soundtrack_wait_players(&self) -> u16 {
        0
    }
    /// The owner of a live unit (`0xf2d630` -> `0x9bad60` `+0x22`), for event players resolved through the
    /// unit (`EventPlayer` `0x20ba710` when the event's `vt+0x60` gives 16); `None` when the tag is not live.
    fn unit_owner(&self, _tag: u32) -> Option<u8> {
        None
    }
    /// The position of a live, not dying unit (`0x63dc00` reads a context block's unit position only then).
    fn unit_position(&self, _tag: u32) -> Option<[i32; 2]> {
        None
    }
    /// Whether the catalog `family` holds `id`, for registrations that keep a link (`0x5de4b0`, `0x5e30f0`
    /// look the id up and keep null when it is absent); `None` when the world has no catalog.
    fn catalog_link(&self, _family: &str, _id: &str) -> Option<bool> {
        None
    }
    /// Mirror subscription changes for worlds that serialize the dispatch tables.
    fn event_subscription(&mut self, _event: &Subscription<'_>, _objects: &Objects, _enabled: bool) {}
    /// The handles game start makes before the Galaxy constants (`Runtime::install_start_handles`), in the
    /// engine's order; none by default.
    fn map_object_handles(&mut self, _objects: &mut Objects) -> Result<(), String> {
        Ok(())
    }
    /// `TriggerAddEventUnitRegion` (`0x2046fb0`) with a region object (kind 0xd, object `-0x120`): its event
    /// joins the region tracker `[0x36e00f8]` (`0xade500` -> `0xadcb20` -> `0xb4add0`). `Ok(false)` when the
    /// handle is no region, so nothing is registered.
    fn watch_region(&mut self, _region: u32, _objects: &Objects) -> Result<bool, String> {
        Err("TriggerAddEventUnitRegion needs the region tracker 0xb4a270".into())
    }
    /// The region tracker pass `0xb4a270` of `[ThreadLogic]` in phase 1: each unit that entered or left a
    /// tracked region, in the order `0xaddc00` raises event 0x33.
    fn region_changes(&mut self, _objects: &Objects) -> Result<Vec<RegionChange>, String> {
        Ok(Vec::new())
    }
}

/// Trigger event 0x33 (`0xaddc00`, vtable `0x26ad938`): `+0x24` the unit tag, `+0x28` the region handle,
/// `+0x2c` 1 entered / 0 left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionChange {
    pub unit: u32,
    pub region: u32,
    pub entered: bool,
}

/// A behavior change event (`0xadcf80`, trigger event `0x3e`): `+0x24` unit tag, `+0x30` behavior link,
/// `+0x28` change kind (`c_unitBehaviorChange*`: 0 Create, 1 Destroy, 2 Refresh, 3 Increase, 4 Decrease,
/// 5 Activate, 6 Deactivate). `unported` names an engine point whose timing this world does not reproduce:
/// such an event stops the replay when a subscription matches it.
///
/// [wave 12, 2026-12-09] Every `0xadcf80` call site is followed by `0xadd000` with the same arguments: when a
/// script registered event `0x3f` (`TriggerAddEventUnitBehaviorChangeFromCategory`, `0x2044790`), it queues one
/// `0x3f` event per set bit of the behavior's `BehaviorCategories` mask (catalog entry `+0x160`), lowest bit first,
/// `+0x40` = the bit (`EBehaviorCategory`). `categories` carries that mask's bits (the world reads the catalog);
/// `category` is `None` for the `0x3e` event and the bit for a `0x3f` one (`EventUnit`, `EventUnitBehavior`
/// `0x2040320` and `EventUnitBehaviorChange` `0x20404e0` read both types).
#[derive(Clone, Debug)]
pub struct BehaviorChange {
    /// Stack caster copied into event +0x38 by 0xadcf80.
    pub caster: u32,
    pub unit: u32,
    pub behavior: String,
    pub kind: i8,
    pub unported: Option<&'static str>,
    pub categories: Vec<u8>,
    pub category: Option<u8>,
}

/// A unit created event (`0xadd2b0`, trigger event `0x2e`, raised by unit creation `0x996c50` -> `0x9badb0`
/// after the type behaviors and the grid insert): `+0x24` the creator (`spec+0x50`, 0 for none), `+0x28` the new
/// unit, `+0x30` / `+0x38` the ability and behavior links that made it (null: `None`).
#[derive(Clone, Debug)]
pub struct UnitCreated {
    pub creator: u32,
    pub unit: u32,
    pub abil: Option<String>,
    pub behavior: Option<String>,
}

/// The unit events the world raises, in the order of the engine's single queue (`0xac1370`).
#[derive(Clone, Debug)]
pub enum WorldEvent {
    Ping(PingInput),
    TalentSelected(u8),
    Behavior(BehaviorChange),
    UnitCreated(UnitCreated),
    /// Trigger event 0x2f (`0xaddc80`, vtable `0x26ad778`): `+0x24` the unit. `0xaa90f0` raises it for a removal
    /// (reason 1, `UnitRemove` 0xaaaca0) or a death of reason 0x14 or more.
    UnitRemoved(u32),
    PlayerJoin(u8),
    Selection(u8, u32, bool),
    /// Event 0x1f/0x20 of an effect run: the effect, its context's caster, source and target units, and the
    /// point of its target block when the target is a point (slot 7, see `EventPlayerEffectUsedPoint`), and its
    /// launch and impact units (`EventPlayerEffectUsedUnitLaunch` / `...Impact`; `None` where the effect class's
    /// description is not ported).
    EffectUsed(String, u32, u32, u32, Option<[i32; 2]>, Option<[u32; 2]>),
    TargetMode(TargetModeInput),
    /// A unit order or ability event (`0xadcda0` / `0xadd670` / `0xadcf30` -> `0xac1370`) in the same queue.
    Script(ScriptEvent),
    /// Token counter event 0x47 (`0xadddf0`).
    UnitToken(TokenInput),
    /// Damage event 0x29 (`0xadd520`) of a hit that did not kill.
    UnitDamaged(DamageInput),
    /// Experience event 0x30 (`0xbfe480` -> `0xbfe270` -> `0xadceb0`) of the unit's veterancy behavior: raw delta.
    Experience { unit: u32, player: u8, delta: i32 },
}

/// Trigger event 0x47 (`0xadddf0`, vtable `0x26ae188`): `+0x24` the unit, `+0x28` the event id, `+0x30` the counter,
/// `+0x38` the context unit, then the new value, the one before, `Max` and `Min`.
#[derive(Clone, Debug)]
pub struct TokenInput {
    pub unit: u32,
    pub event: String,
    pub behavior: String,
    pub context: u32,
    pub values: [i32; 4],
}

/// Trigger event 0x29 (`0xade0a0`, vtable `0x26ad3f8`): `+0x24` the unit, `+0x90` the effect, `+0x78` its kind.
#[derive(Clone, Debug)]
pub struct DamageInput {
    pub unit: u32,
    pub source: u32,
    pub effect: String,
    pub kind: u32,
    /// `+0x30`, `+0x34`: the damage attempted and dealt. `+0x38` / `+0x3c`, what responses took, are 0: no ported hit has one.
    pub attempted: i32,
    pub amount: i32,
    /// The player of the source block `+0x50`, and the type links `+0x98` (source) and `+0xa0` (unit).
    pub source_player: u8,
    pub source_type: String,
    pub unit_type: String,
    /// `+0x4c`: the unit's `KillXP` and its bonus.
    pub kill_xp: i32,
}

/// Trigger event 0x1e (`0xab4cd0`, case 0x1b of the trigger listener `0xc27af0`, replay event
/// `STriggerTargetModeUpdateEvent`): `+0x20` the player, `+0x28` the ability link (`0x5de620` of the message's u16),
/// `+0x30` the command index, `+0x31` the state byte.
#[derive(Clone, Debug)]
pub struct TargetModeInput {
    pub player: u8,
    pub abil: String,
    pub index: u8,
    pub state: u8,
}

/// A trigger event the world raises outside a native (`0xa38ab0` builds it only when a script registered one).
#[derive(Clone, Debug)]
pub enum ScriptEvent {
    /// 0xaaaa50 -> 0xadd720 / 0xadd810. One registration property per event.
    UnitProperty { unit: u32, property: u32 },
    /// Event 0x3c (`0xb189b0` -> `0xadcda0`): an order of `abil`'s command `index` reached `stage`.
    UnitAbility { unit: u32, abil: String, index: u8, stage: i32, target: Option<[i32; 2]> },
    /// Event 0x3b (`0xadd670`): `unit` took or retargeted an order of `abil`'s command `index`.
    UnitOrder { unit: u32, abil: String, index: u8, target: Option<[i32; 2]> },
    /// Event 0x37 (`0xadcf30`): `unit` became idle or busy.
    UnitBecomesIdle { unit: u32 },
    /// Event 7. A registered chat filter may require script dispatch.
    ChatMessage { player: u8, text: String },
    /// Event 0x11 (`0xb0da60`): a dialog control event of `player`.
    DialogControl { player: u8, control: u32, kind: u32 },
}

impl ScriptEvent {
    /// The native that registers this event.
    pub fn native(&self) -> &'static str {
        match self {
            Self::UnitProperty { .. } => "TriggerAddEventUnitProperty",
            Self::UnitAbility { .. } => "TriggerAddEventUnitAbility",
            Self::UnitOrder { .. } => "TriggerAddEventUnitOrder",
            Self::UnitBecomesIdle { .. } => "TriggerAddEventUnitBecomesIdle",
            Self::ChatMessage { .. } => "TriggerAddEventChatMessage",
            Self::DialogControl { .. } => "TriggerAddEventDialogControl",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Object {
    String(String),
    TextLiteral(String),
    TextParts(Vec<Object>),
    /// `FixedToText(value, precision)` (`0x20625a0`): the text the float formatter `0x114ae70` makes of
    /// `value * (1 / 4096.0)` with at most `precision` (4 when negative) decimals; kept unformatted until a
    /// reader of its characters exists.
    FixedText {
        value: i32,
        precision: i32,
    },
    ExternalText(String),
    TextExpression {
        key: String,
        tokens: BTreeMap<String, Object>,
    },
    PlayerGroup(u16),
    Point([i32; 2]),
    PointWithFacing {
        position: [i32; 3],
        facing: i32,
    },
    MapRegion(u32),
    MapBounds([i32; 4]),
    CircleRegion {
        center: [i32; 2],
        radius: i32,
    },
    UnitGroup(Vec<u32>),
    UnitRefVariable(String),
    /// `UnitRefFromUnit` (0x20553c0): a unit reference (handle kind 0x17, allocated by 0x20433d0) holding the unit
    /// value at `+0x10`, no variable (`+0x14` = -1).
    UnitRefUnit(u32),
    UnitFilter([u32; 4]),
    Timer(GalaxyTimer),
    Bank,
    SoundLink {
        catalog: String,
        variant: i32,
    },
    /// A sound handle (handle type 0xf). `players` is the mask `0xac5ed0` stores at sound `+0xa0`: the player
    /// group's mask (`+0x10`) of `SoundPlayForPlayer`, `0xffffffff` without a group (`0x20d61c0`).
    SoundPlayback {
        id: u32,
        catalog: String,
        stopped: bool,
        players: u32,
    },
    /// An actor handle (type 1, `0x2070600`) naming a client actor: its presentation id (0: none).
    Actor(u32),
    /// An actor scope handle (type 2, `0x2070670`): its presentation id (0: none).
    ActorScope(u32),
    CameraInfo {
        target: Option<[i32; 3]>,
        values: BTreeMap<u32, u32>,
    },
    /// A transmission source (`0x20daf70`, handle type 0x14): `unit` `+0x14`, `flags` `+0x148`, the animation
    /// props `+0x158` / `+0x160`. `unported` names the constructor whose fields (`+0x10` type, `+0x18` / `+0x20`
    /// links, `+0x28` name) are not ported.
    TransmissionSource {
        unit: u32,
        flags: u32,
        anim_props: Vec<u16>,
        unported: Option<&'static str>,
    },
    Order { catalog: String, index: u8, point: Option<[i32; 2]> },
    AbilityCommand {
        catalog: String,
        index: i32,
    },
}

/// Timer state behind the Galaxy handle (Base98785 0xc29660 / 0xaee860).
#[derive(Clone, Debug, Default)]
pub struct GalaxyTimer {
    duration: i32,
    elapsed: i32,
    last_game_time: Option<i32>,
    periodic: bool,
    paused: bool,
    expired: bool,
    /// Engine `+0x14` clock selector (1 for `TimerCreate`, 0 for game clock).
    clock: i32,
    /// Engine `+0x13`: set by `TriggerAddEventTimeElapsed/Periodic` (`0xc2acd0`).
    event_timer: bool,
}

impl GalaxyTimer {
    /// Raw timeline fields for the Galaxy VM CRC adapter (`0xae92b0`).
    pub fn crc_fields(&self) -> (i32, i32, Option<i32>, bool, bool, bool) {
        (self.duration, self.elapsed, self.last_game_time, self.periodic, self.paused, self.expired)
    }

    /// Engine `+0x14` clock byte and `+0x13` event-timer flag (`0xae92b0`).
    pub fn crc_event_and_clock(&self) -> (bool, i32) {
        (self.event_timer, self.clock)
    }

    fn restart(&mut self, now: i32) {
        self.elapsed = 0;
        self.last_game_time = Some(now);
        self.paused = false;
        self.expired = false;
    }

    fn set_elapsed(&mut self, elapsed: i32, now: i32) -> bool {
        self.elapsed = elapsed;
        if self.duration < 0 || elapsed < self.duration {
            return false;
        }
        self.expired = true;
        if self.periodic {
            self.restart(now);
        }
        true
    }

    // 0xaee4e0 samples the clock even while paused and resets a repeating
    // timer to zero rather than carrying the elapsed overshoot into its next period.
    fn advance(&mut self, now: i32) -> bool {
        let Some(last) = self.last_game_time else {
            return false;
        };
        if self.expired {
            return false;
        }
        self.last_game_time = Some(now);
        !self.paused && self.set_elapsed(self.elapsed.wrapping_add(now.wrapping_sub(last)), now)
    }
}

struct Handle {
    value: Object,
    refs: u16,
}

#[derive(Default)]
pub struct Objects {
    handles: BTreeMap<u32, Handle>,
    // 0xac61b0 appends a sound on construction. 0xac62d0 erases it
    // without reordering the other entries, even when a slot is reused.
    sounds: Vec<u32>,
    next_slot: u32,
    /// Released slots with the generation of their next handle; the engine's list `[0x4120990]` (`entry + 2` links)
    /// is a stack: `0x1ff71f0` pushes, `0x1ff7280` pops.
    free: Vec<(u16, u16)>,
    /// Engine table `+2` per slot: the free-list link left by the last release.
    slot_links: Vec<u16>,
    /// Catalog callbacks run synchronously before control returns to the script that created the unit.
    initializers: VecDeque<String>,
    experience_events: VecDeque<ExperienceInput>,
    behavior_events: VecDeque<WorldEvent>,
    unit_property_events: u32,
    /// Diagnostics (`TANK_TRACE_GALAXY_HANDLES`): every handle made (`+`) and released (`-`), with the
    /// function and native or VM step that did it.
    pub trace: Option<Vec<String>>,
    pub trace_context: String,
}

impl Objects {
    pub fn sound_handles(&self) -> &[u32] {
        &self.sounds
    }

    /// CRC adapters: next fresh handle slot (at least 2), released slots with
    /// their next generation in release (push) order, and live objects.
    pub fn crc_table(&self) -> (u32, &[(u16, u16)], impl Iterator<Item = (u32, u16, &Object)> + '_) {
        (
            self.next_slot.max(2),
            &self.free,
            self.handles.iter().map(|(&handle, entry)| (handle, entry.refs, &entry.value)),
        )
    }

    /// CRC adapters: the object behind handle `handle` and its reference count.
    pub fn crc_entry(&self, handle: u32) -> Option<(u16, &Object)> {
        self.handles.get(&handle).map(|entry| (entry.refs, &entry.value))
    }

    /// CRC adapter: header `+100000`, the head of the free stack (`0` when empty).
    pub fn crc_free_head(&self) -> u32 {
        self.free.last().map_or(0, |&(slot, _)| u32::from(slot))
    }

    /// CRC adapter: table entry `+2` for `slot` (free link retained by a
    /// recycled live slot, 0 for a slot never released).
    pub fn crc_slot_link(&self, slot: u16) -> u16 {
        self.slot_links.get(usize::from(slot)).copied().unwrap_or(0)
    }

    pub fn queue_unit_initializer(&mut self, function: &str) {
        self.initializers.push_back(function.to_owned());
    }

    /// `0xaaa800` calls with a change (trigger event 0x32, `TriggerAddEventUnitProperty`); not dispatched.
    pub fn queue_unit_property(&mut self, count: u32) {
        self.unit_property_events = self.unit_property_events.saturating_add(count);
    }

    /// `0xadcf80` -> `0xac1370`: the event is queued; its trigger threads start after the thread walk.
    pub fn queue_behavior_change(&mut self, change: BehaviorChange) {
        self.behavior_events.push_back(WorldEvent::Behavior(change));
    }

    /// `0xadcf80` / `0xadd2b0` -> `0xac1370`: one queue for behavior and unit created events.
    pub fn queue_world_event(&mut self, event: WorldEvent) {
        self.behavior_events.push_back(event);
    }

    pub fn queue_experience(&mut self, unit: u32, player: u8, delta: i32) {
        self.experience_events.push_back(ExperienceInput {
            unit,
            player,
            delta,
        });
    }

    /// `0x1ff7280`: the top released slot, else the next fresh one (`[0x4120994]`, 2 after `0x22a600`); the slot's
    /// generation (`entry + 0`) counts up per handle, wrapping.
    pub fn create(&mut self, value: Object) -> Result<u32, String> {
        let (slot, generation) = if let Some(recycled) = self.free.pop() {
            recycled
        } else {
            let slot = self.next_slot.max(2);
            let index = u16::try_from(slot).map_err(|_| "Galaxy handle table exhausted")?;
            self.next_slot = slot + 1;
            (index, 1)
        };
        if self.slot_links.len() <= usize::from(slot) {
            self.slot_links.resize(usize::from(slot) + 1, 0);
        }
        let id = (u32::from(generation) << 16) | u32::from(slot);
        if let Some(trace) = &mut self.trace {
            let kind = format!("{value:?}");
            trace.push(format!("+ {slot} g{generation} {} @ {}", &kind[..kind.len().min(80)], self.trace_context));
        }
        if matches!(value, Object::SoundPlayback { .. }) {
            self.sounds.push(id);
        }
        self.handles.insert(id, Handle { value, refs: 0 });
        Ok(id)
    }

    /// A string handle as `0x1ff6b90` / `0x1ff68f0` / `0x1ff6970` make one: the empty string is the shared handle 1
    /// (no slot taken), any other text a new object.
    pub fn create_string(&mut self, text: String) -> Result<u32, String> {
        if text.is_empty() {
            return Ok(1);
        }
        self.create(Object::String(text))
    }

    /// Keep a reference for an object owned by the map for the lifetime of the VM.
    pub fn create_map_object(&mut self, value: Object) -> Result<u32, String> {
        let handle = self.create(value)?;
        self.handles.get_mut(&handle).expect("new object").refs = 1;
        Ok(handle)
    }

    pub fn get(&self, handle: u32) -> Option<&Object> {
        self.handles.get(&handle).map(|entry| &entry.value)
    }

    pub fn get_mut(&mut self, handle: u32) -> Option<&mut Object> {
        self.handles.get_mut(&handle).map(|entry| &mut entry.value)
    }

    pub fn string(&self, handle: u32) -> Result<&str, String> {
        match self.get(handle) {
            Some(Object::String(text)) => Ok(text),
            None if handle <= 1 => Ok(""),
            _ => Err(format!("invalid Galaxy string handle {handle:#x}")),
        }
    }

    pub fn point_position(&self, handle: u32) -> Option<[i32; 3]> {
        match self.get(handle)? {
            Object::Point([x, y]) => Some([*x, *y, 0]),
            Object::PointWithFacing { position, .. } => Some(*position),
            _ => None,
        }
    }

    pub fn remove_unit_from_groups(&mut self, tag: u32) {
        for handle in self.handles.values_mut() {
            if let Object::UnitGroup(units) = &mut handle.value {
                units.retain(|&member| member != tag);
            }
        }
    }

    pub fn retain(&mut self, handle: u32) -> Result<(), String> {
        if handle > 1 {
            let entry = self
                .handles
                .get_mut(&handle)
                .ok_or("invalid Galaxy handle")?;
            entry.refs = entry
                .refs
                .checked_add(1)
                .ok_or("Galaxy reference count exhausted")?;
        }
        Ok(())
    }

    pub fn release(&mut self, handle: u32) {
        if let Some(entry) = self.handles.get_mut(&handle) {
            entry.refs -= 1;
            if entry.refs == 0 {
                self.remove(handle);
            }
        }
    }

    fn remove(&mut self, handle: u32) {
        if let Some(entry) = self.handles.remove(&handle) {
            if matches!(entry.value, Object::SoundPlayback { .. }) {
                self.sounds.retain(|&sound| sound != handle);
            }
            let slot = handle & 0xffff;
            let link = self.free.last().map_or(0, |&(head, _)| head);
            if self.slot_links.len() <= slot as usize {
                self.slot_links.resize(slot as usize + 1, 0);
            }
            self.slot_links[slot as usize] = link;
            self.free.push((handle as u16, ((handle >> 16) as u16).wrapping_add(1)));
            if let Some(trace) = &mut self.trace {
                trace.push(format!("- {} g{} @ {}", handle & 0xffff, handle >> 16, self.trace_context));
            }
        }
    }
}

struct Host<'a, W> {
    program: &'a Program,
    mem: Memory,
    world: W,
    objects: Objects,
    natives: BTreeMap<u16, (&'a str, &'a [u8])>,
    functions: Vec<&'a str>,
    current: u64,
    tick: u64,
    game_time: i32,
    sleep_until: Option<u64>,
    wait_for_soundtrack: Option<String>,
    wait_for_sound: Option<u32>,
    /// Every handle a `SoundWait` armed: only such a sound carries a wait offset (`0xac63e0`) for the client to
    /// report, so an offset event on any other handle means the handle numbering differs from the engine's.
    waited_sounds: BTreeSet<u32>,
    start_trigger: Option<TriggerCall>,
    /// Triggers started and not yet back in `0xac0540`: the trigger and its flags (1 conditions, 2 actions).
    launches: BTreeMap<u64, (u32, u32)>,
    /// `+0x144` of a thread's record: the trigger's run number.
    thread_runs: BTreeMap<u64, u32>,
    initializers: BTreeMap<u64, VecDeque<String>>,
    dispatch: BTreeMap<u64, VecDeque<u32>>,
    events: VecDeque<QueuedEvent>,
    error: Option<RuntimeError>,
    scratch: u64,
    seen: BTreeSet<&'a str>,
    random_trace: Option<Vec<(u64, &'a str, &'a str, [i32; 2])>>,
    triggers: Vec<Trigger>,
    subscriptions: Vec<Subscription<'a>>,
    thread_triggers: BTreeMap<u64, u32>,
    thread_flags: BTreeMap<u64, u32>,
    timers: Vec<u32>,
    last_started_timers: BTreeMap<u64, u32>,
    thread_events: BTreeMap<u64, EventContext>,
    /// Generic events alive: the references the queue (or an instant send) and the thread records that got the
    /// event hold; the last one frees it.
    event_refs: BTreeMap<u64, u32>,
    next_event: u64,
    /// The generic event a thread record holds (`+0x10`), released when the record is freed (`0xa8e020`).
    event_holders: BTreeMap<u64, u64>,
    /// `TriggerSendInstantEvent`: the event the sender's handlers get, by sender.
    instant_events: BTreeMap<u64, u64>,
}

/// Borrowed view of the queued event fields consumed by the replay checksum.
#[derive(Debug)]
pub enum SyncEvent<'a> {
    Generic(&'a str, u64),
    Removal(u32),
    Behavior(&'a BehaviorChange),
    Effect(&'a str, u32),
    Token(&'a TokenInput),
    Damage(&'a DamageInput),
    Unknown,
}

enum QueuedEvent {
    /// A generic event (`0xbfb700`) and its id.
    Generic(String, u64),
    Timer(u32),
    Key(KeyInput),
    Ping(PingInput),
    Experience(ExperienceInput),
    Behavior(BehaviorChange),
    UnitCreated(UnitCreated),
    UnitRemoved(u32),
    PlayerJoin(u8),
    Selection(u8, u32, bool),
    EffectUsed(String, u32, u32, u32, Option<[i32; 2]>, Option<[u32; 2]>),
    TargetMode(TargetModeInput),
    TalentSelected(u8),
    PlayerLeft { player: u8, result: u32 },
    /// Event type 0 (`0xa3b620(0)` at `0x986cb2`, after the script wrapper `0xac0a70` ran `InitMap`).
    MapInit,
    UnitRegion(RegionChange),
    UnitToken(TokenInput),
    UnitDamaged(DamageInput),
    Script(ScriptEvent),
}

#[derive(Clone)]
enum EventContext {
    /// A generic event (type 4, `0x26a...`): only its data table (`+0x28`) is read.
    Generic(u64),
    Timer(u32),
    Key(KeyInput),
    Ping(PingInput),
    Experience(ExperienceInput),
    Behavior(BehaviorChange),
    UnitCreated(UnitCreated),
    UnitRemoved(u32),
    PlayerJoin(u8),
    Selection(u8, u32),
    TargetMode(TargetModeInput),
    EffectUsed(String, u32, u32, u32, Option<[i32; 2]>, Option<[u32; 2]>),
    /// Trigger event 0x10 (vtable `0x26ace48`, `vt+0x28` = 1: a player event, player byte `+0x20`).
    TalentSelected(u8),
    PlayerLeft(u8),
    UnitRegion(RegionChange),
    UnitToken(TokenInput),
    UnitDamaged(DamageInput),
    Script(ScriptEvent),
}

#[derive(Clone, Copy)]
struct ExperienceInput {
    unit: u32,
    player: u8,
    delta: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct PingInput {
    pub player: u8,
    pub point: [i32; 2],
    pub unit: u32,
    pub minimap: bool,
    pub option: i32,
}

#[derive(Clone, Copy)]
pub struct KeyInput {
    pub player: u8,
    pub key: i8,
    pub flags: u8,
}

struct Trigger {
    function: String,
    enabled: bool,
    /// `+0xc` starts that tested the conditions, `+0x10` of them that returned false, `+0x14` runs of the actions.
    counts: [u32; 3],
}

/// The definition of a trigger (`0xabe290`), in creation order.
pub struct TriggerRecord<'a> {
    pub name: &'a str,
    pub function: u16,
    pub enabled: bool,
    pub counts: [u32; 3],
}

struct TriggerCall {
    trigger: u32,
    function: String,
    conditions: u32,
    wait: bool,
}

struct Caller {
    continuation: Continuation,
    wait: bool,
}

pub struct Subscription<'a> {
    pub trigger: u32,
    pub native: &'a str,
    pub args: Vec<u32>,
    /// The parameters the registration copies instead of keeping the handle, by parameter index: an ability
    /// command (`a`) becomes its link and command index in the event (0x2043890, 0x2043a90, 0x20464b0, 0x20a52e0,
    /// 0x20a6150 read the abilcmd's `+0x10` / `+0x18` and never take a reference).
    pub copies: Vec<Option<Object>>,
    /// The serialized event of the trigger pool's hasher (`0xa362f0`), made on the first use.
    pub body: std::cell::OnceCell<Vec<u8>>,
}

impl<'a, W: NativeWorld> Host<'a, W> {
    fn register(&mut self, event: Subscription<'a>) {
        if self.triggers.get(event.trigger.wrapping_sub(1) as usize).is_some_and(|t| t.enabled) {
            self.world.event_subscription(&event, &self.objects, true);
        }
        self.subscriptions.push(event);
    }

    /// Keep managed registration parameters alive after the VM pops its arguments; ability commands are copied
    /// (see [`Subscription::copies`]).
    fn subscribe(
        &mut self,
        native: &'a str,
        trigger: u32,
        parameters: &[u32],
        slots: &[NativeArg],
        signature: &[u8],
    ) -> Result<u32, String> {
        let mut copies = Vec::with_capacity(parameters.len());
        for (value, slot) in parameters.iter().zip(slots) {
            let slot = match *slot {
                NativeArg::Ref(slot) | NativeArg::Value(slot) | NativeArg::Byte(slot) => slot,
            };
            let kind = signature.get(usize::from(slot)).copied();
            if kind == Some(b'a') {
                copies.push(self.objects.get(*value).cloned());
                continue;
            }
            copies.push(None);
            if kind.is_some_and(|kind| kind.is_ascii_lowercase()) {
                if let Some(handle) = self.objects.handles.get_mut(value) {
                    handle.refs = handle.refs.saturating_add(1);
                }
            }
        }
        self.register(Subscription { trigger, native, args: parameters.to_vec(), copies, body: Default::default() });
        Ok(0)
    }
}

impl<W: NativeWorld> Host<'_, W> {
    // 0xaddc80 checks 0xa3b000(0x2f) before allocating a removal event.
    // Disabled definitions still have subscriptions, but no active listener.
    fn listens_for_removals(&self) -> bool {
        self.listens_for("TriggerAddEventUnitRemoved")
    }

    /// `0xa3b000(0x29)`.
    fn listens_for_damage(&self) -> bool {
        ["TriggerAddEventUnitDamaged", "TriggerAddEventUnitDealsDamage", "TriggerAddDamageEvent"]
            .iter()
            .any(|native| self.listens_for(native))
    }

    fn listens_for(&self, native: &str) -> bool {
        self.subscriptions.iter().any(|e| {
            e.native == native
                && self.triggers.get(e.trigger.wrapping_sub(1) as usize).is_some_and(|t| t.enabled)
        })
    }

    /// `0xadc380` over the damage registrations, in their order (event 0x29 has no listener key): the unit (0 / -1 any),
    /// `+0x28` (0, damage), the unit types, `+0x2c` fatal (0 any, 1 fatal, 2 not), the kind
    /// (-1 any) and the effect (null any). A null type passes; a unit reference that is not a unit is an error.
    fn damage_list(&self, input: &DamageInput) -> Result<VecDeque<u32>, String> {
        let mut seen = BTreeSet::new();
        let mut triggers = VecDeque::new();
        for event in &self.subscriptions {
            let (unit, types, [kind, fatal, effect]) = match (event.native, event.args.as_slice()) {
                // 0x2045580 and 0x2045870 fill the same registration: both name the damaged unit.
                ("TriggerAddEventUnitDamaged" | "TriggerAddEventUnitDealsDamage", &[unit, kind, fatal, effect]) => (unit, [0; 2], [kind, fatal, effect]),
                ("TriggerAddDamageEvent", &[source, target, kind, fatal, effect]) => (0, [source, target], [kind, fatal, effect]),
                _ => continue,
            };
            let any = |handle: u32, own: &str| handle == 0
                || self.objects.string(handle).is_ok_and(|text| text.is_empty() || text == own);
            if self.unit_reference_matches(unit, input.unit)
                && any(types[0], &input.source_type)
                && any(types[1], &input.unit_type)
                && fatal != 1
                && (kind == u32::MAX || kind == input.kind)
                && any(effect, &input.effect)
                && seen.insert(event.trigger)
            {
                triggers.push_back(event.trigger);
            }
        }
        Ok(triggers)
    }

    /// The engine events the world raised (experience `0xbfe67a`, behavior changes `0xadcf80`), in order.
    fn take_world_events(&mut self) {
        let removals = self.objects.behavior_events.iter().any(|e| matches!(e, WorldEvent::UnitRemoved(_)))
            && self.listens_for_removals();
        let tokens = self.listens_for("TriggerAddEventUnitToken");
        let damages = self.listens_for_damage();
        let by_category = self
            .subscriptions
            .iter()
            .any(|event| event.native == "TriggerAddEventUnitBehaviorChangeFromCategory");
        self.events.extend(
            self.objects
                .experience_events
                .drain(..)
                .map(QueuedEvent::Experience),
        );
        self.events.extend(
            self.objects
                .behavior_events
                .drain(..)
                .flat_map(|event| match event {
                    WorldEvent::Behavior(change) => {
                        // 0xadcf80 (event 0x3e), then 0xadd000: event 0x3f per category bit when one is
                        // registered (0xa3b000(0x3f))
                        let mut queued = vec![QueuedEvent::Behavior(BehaviorChange { category: None, ..change.clone() })];
                        if by_category {
                            queued.extend(change.categories.iter().map(|&bit| {
                                QueuedEvent::Behavior(BehaviorChange { category: Some(bit), ..change.clone() })
                            }));
                        }
                        queued
                    }
                    WorldEvent::Ping(input) => vec![QueuedEvent::Ping(input)],
                    WorldEvent::TalentSelected(player) => vec![QueuedEvent::TalentSelected(player)],
                    WorldEvent::Selection(p,u,on) => vec![QueuedEvent::Selection(p,u,on)],
                    WorldEvent::EffectUsed(id,c,s,t,p,u) => vec![QueuedEvent::EffectUsed(id,c,s,t,p,u)],
                    WorldEvent::PlayerJoin(player) => vec![QueuedEvent::PlayerJoin(player)],
                    WorldEvent::UnitCreated(created) => vec![QueuedEvent::UnitCreated(created)],
                    WorldEvent::UnitRemoved(_) if !removals => Vec::new(),
                    WorldEvent::UnitRemoved(unit) => vec![QueuedEvent::UnitRemoved(unit)],
                    WorldEvent::TargetMode(input) => vec![QueuedEvent::TargetMode(input)],
                    WorldEvent::Script(event) => vec![QueuedEvent::Script(event)],
                    WorldEvent::UnitDamaged(_) if !damages => Vec::new(),
                    WorldEvent::UnitDamaged(input) => vec![QueuedEvent::UnitDamaged(input)],
                    WorldEvent::UnitToken(_) if !tokens => Vec::new(),
                    WorldEvent::UnitToken(input) => vec![QueuedEvent::UnitToken(input)],
                    WorldEvent::Experience { unit, player, delta } => {
                        vec![QueuedEvent::Experience(ExperienceInput { unit, player, delta })]
                    }
                })
                .collect::<Vec<_>>(),
        );
    }

    fn create_timer(&mut self, timer: GalaxyTimer) -> Result<u32, String> {
        let id = self.objects.create(Object::Timer(timer))?;
        self.timers.push(id);
        Ok(id)
    }

    fn remember_started_timer(&mut self, id: u32) -> Result<u32, String> {
        self.objects.retain(id)?;
        if let Some(old) = self.last_started_timers.insert(self.current, id) {
            self.objects.release(old);
        }
        Ok(0)
    }

    fn timer_list(&self, timer: u32) -> VecDeque<u32> {
        let mut seen = BTreeSet::new();
        self.subscriptions
            .iter()
            .filter(|event| event.native == "TriggerAddEventTimer" && event.args == [timer])
            .filter(|event| seen.insert(event.trigger))
            .map(|event| event.trigger)
            .collect()
    }

    fn update_timers(&mut self) {
        self.timers.retain(|&id| {
            let Some(Object::Timer(timer)) = self.objects.get_mut(id) else {
                return false;
            };
            if timer.advance(self.game_time) {
                self.events.push_back(QueuedEvent::Timer(id));
            }
            true
        });
    }

    fn generic_list(&self, name: &str) -> VecDeque<u32> {
        let mut seen = BTreeSet::new();
        self.subscriptions
            .iter()
            .filter(|event| {
                event.native == "TriggerAddEventGeneric"
                    && event
                        .args
                        .first()
                        .is_some_and(|handle| self.objects.string(*handle) == Ok(name))
            })
            .filter(|event| seen.insert(event.trigger))
            .map(|event| event.trigger)
            .collect()
    }

    fn key_list(&self, input: KeyInput) -> VecDeque<u32> {
        let mut seen = BTreeSet::new();
        self.subscriptions
            .iter()
            .filter(|event| {
                if event.native != "TriggerAddEventKeyPressed" {
                    return false;
                }
                let [player, key, down, shift, control, alt] = event.args.as_slice() else {
                    return false;
                };
                // 0x20a5ab0 packs the required and forbidden bits in the
                // registered event. The input event carries shift/ctrl/alt/down.
                let modifiers = [(*shift, 1), (*control, 2), (*alt, 4)];
                let required = modifiers
                    .iter()
                    .fold(u8::from(*down != 0) << 3, |mask, &(state, bit)| {
                        mask | if state == 1 { bit } else { 0 }
                    });
                let forbidden = modifiers
                    .iter()
                    .fold(u8::from(*down == 0) << 3, |mask, &(state, bit)| {
                        mask | if state == 2 { bit } else { 0 }
                    });
                (*player as u8 == input.player || *player as u8 == 16)
                    && *key as i8 == input.key
                    && input.flags & required == required
                    && input.flags & forbidden == 0
            })
            .filter(|event| seen.insert(event.trigger))
            .map(|event| event.trigger)
            .collect()
    }

    fn key_input(&self) -> Option<KeyInput> {
        match self.thread_events.get(&self.current) {
            Some(EventContext::Key(input)) => Some(*input),
            _ => None,
        }
    }

    /// `0xb9e4c0` over the `TriggerAddEventPlayerLeft` registrations (`0x20c5230`: player byte `+0x20`, result
    /// `+0x28`, no registration for a result above 3): `0xa3b390` takes player 16 as any, else the same player;
    /// result 0 (`c_gameResultUndecided`) is any, else the same result.
    fn player_left_list(&self, player: u8, result: u32) -> VecDeque<u32> {
        let mut seen = BTreeSet::new();
        self.subscriptions
            .iter()
            .filter(|event| {
                event.native == "TriggerAddEventPlayerLeft"
                    && matches!(event.args.as_slice(), [p, r]
                        if *r <= 3 && (*p as u8 == 16 || *p as u8 == player) && (*r == 0 || *r == result))
            })
            .filter(|event| seen.insert(event.trigger))
            .map(|event| event.trigger)
            .collect()
    }

    /// `0xae4fa0`: the unit a reference holds, or the one its variable (`0xae7510`) holds now.
    fn referenced_unit(&self, reference: u32) -> u32 {
        match self.objects.get(reference) {
            Some(&Object::UnitRefUnit(unit)) => unit,
            Some(Object::UnitRefVariable(name)) => self
                .program
                .unit_variable(name)
                .map_or(0, |offset| u32::from_le_bytes(self.mem.read(galaxy_vm::MEMORY + u64::from(offset)))),
            _ => reference,
        }
    }

    /// `0xadbac0`: a registration's unit reference against an event's unit: 0 / -1 any (with `[0x35ca5a0] & 1`, set
    /// in a game, not when a variable holds it: `0xae8240`), otherwise the tag itself.
    fn unit_reference_matches(&self, reference: u32, unit: u32) -> bool {
        match self.referenced_unit(reference) {
            0 | u32::MAX => !matches!(self.objects.get(reference), Some(Object::UnitRefVariable(name))
                if self.program.unit_variable(name).is_some()),
            target => target == unit,
        }
    }

    /// `0xadc8e0` (vt+0x48 of event 0x33) over the `TriggerAddEventUnitRegion` registrations: the unit
    /// (`0xadbac0`), the same region handle `+0x28`, and both enter flags `+0x2c` set or both clear.
    fn region_list(&self, change: RegionChange) -> Result<VecDeque<u32>, String> {
        let mut seen = BTreeSet::new();
        let mut triggers = VecDeque::new();
        for event in &self.subscriptions {
            if event.native != "TriggerAddEventUnitRegion" {
                continue;
            }
            let [unit, region, enter] = event.args.as_slice() else {
                return Err(format!("TriggerAddEventUnitRegion registration has {} arguments", event.args.len()));
            };
            if self.unit_reference_matches(*unit, change.unit)
                && *region == change.region
                && (*enter != 0) == change.entered
                && seen.insert(event.trigger)
            {
                triggers.push_back(event.trigger);
            }
        }
        Ok(triggers)
    }

    fn region_input(&self) -> Option<RegionChange> {
        match self.thread_events.get(&self.current) {
            Some(EventContext::UnitRegion(change)) => Some(*change),
            _ => None,
        }
    }

    fn experience_list(&self, input: ExperienceInput) -> VecDeque<u32> {
        let mut seen = BTreeSet::new();
        self.subscriptions
            .iter()
            .filter(|event| {
                event.native == "TriggerAddEventUnitGainExperience"
                    && matches!(event.args.as_slice(), [tag] if *tag == 0 || *tag == input.unit)
            })
            .filter(|event| seen.insert(event.trigger))
            .map(|event| event.trigger)
            .collect()
    }

    /// `0xadbfd0` over the `TriggerAddEventUnitBehaviorChange` registrations (`0x2044380`): unit 0 / -1 any
    /// (`0xadbac0`), otherwise the tag; kind -1 any; an empty behavior any, otherwise the same link (a link the
    /// catalog lacks is never registered, so it matches nothing either way).
    /// `0xadc9e0` over the `TriggerAddEventUnitToken` registrations (`0x2047980`: event id, unit, behavior): the unit
    /// as for a behavior change, the same event id, no behavior or the same one.
    fn token_list(&self, input: &TokenInput) -> VecDeque<u32> {
        let mut seen = BTreeSet::new();
        self.subscriptions
            .iter()
            .filter(|event| {
                let ("TriggerAddEventUnitToken", [id, unit, behavior]) = (event.native, event.args.as_slice()) else {
                    return false;
                };
                (*unit == 0 || *unit == u32::MAX || *unit == input.unit)
                    && self.objects.string(*id).is_ok_and(|id| id == input.event)
                    && self.objects.string(*behavior).is_ok_and(|link| link.is_empty() || link == input.behavior)
            })
            .filter(|event| seen.insert(event.trigger))
            .map(|event| event.trigger)
            .collect()
    }

    fn behavior_list(&self, input: &BehaviorChange) -> VecDeque<u32> {
        let mut seen = BTreeSet::new();
        if let Some(category) = input.category {
            // 0xadc060 over the 0x3f registrations (0x2044790: unit, category +0x40, kind +0x28; no link): the unit
            // as for 0x3e, kind -1 any, the same category.
            return self
                .subscriptions
                .iter()
                .filter(|event| {
                    if event.native != "TriggerAddEventUnitBehaviorChangeFromCategory" {
                        return false;
                    }
                    let [unit, wanted, kind] = event.args.as_slice() else {
                        return false;
                    };
                    (*unit == 0 || *unit == u32::MAX || *unit == input.unit)
                        && (*kind as i32 == -1 || *kind as i32 == i32::from(input.kind))
                        && *wanted == u32::from(category)
                })
                .filter(|event| seen.insert(event.trigger))
                .map(|event| event.trigger)
                .collect();
        }
        // 0xa3ac00 copies unkeyed registrations (+0x900) before consulting the link
        // bucket (+0xfc8). The same trigger may subscribe to both.
        let mut matches = VecDeque::new();
        for keyed in [false, true] {
            for event in &self.subscriptions {
                if event.native != "TriggerAddEventUnitBehaviorChange" {
                    continue;
                }
                let [unit, behavior, kind] = event.args.as_slice() else {
                    continue;
                };
                let Ok(link) = self.objects.string(*behavior) else {
                    continue;
                };
                if (*unit == 0 || *unit == u32::MAX || *unit == input.unit)
                    && (*kind as i32 == -1 || *kind as i32 == i32::from(input.kind))
                    && (if keyed { link == input.behavior } else { link.is_empty() })
                    && seen.insert(event.trigger)
                {
                    matches.push_back(event.trigger);
                }
            }
        }
        matches
    }

    /// `0xadc190` over the `TriggerAddEventUnitCreated` registrations (`0x2044fe0`): the unit (`0xadbac0`, 0 / -1
    /// any, a reference resolved through `0xae4fa0`) against the creator `+0x24`; the ability and the behavior: a
    /// null registration link any, otherwise the same link (an event without one carries 0xffff, so it differs).
    /// The registration keeps null for an empty or absent id (`0x5de4b0`, `0x5e30f0`); an absent non-empty id is
    /// not decided here and stops the replay.
    fn unit_created_list(
        &self,
        input: &UnitCreated,
        catalog_link: &dyn Fn(&str, &str) -> Option<bool>,
    ) -> Result<VecDeque<u32>, String> {
        let mut seen = BTreeSet::new();
        let mut triggers = VecDeque::new();
        for event in &self.subscriptions {
            if event.native != "TriggerAddEventUnitCreated" {
                continue;
            }
            let [unit, abil, behavior] = event.args.as_slice() else {
                return Err(format!("TriggerAddEventUnitCreated registration has {} arguments", event.args.len()));
            };
            let unit = self.unit_reference_matches(*unit, input.creator);
            let link = |family: &str, arg: u32, wanted: &Option<String>| -> Result<bool, String> {
                let id = match self.objects.string(arg) {
                    Ok(id) => id,
                    Err(_) if arg == 0 => return Ok(true),
                    Err(error) => return Err(error),
                };
                if id.is_empty() {
                    return Ok(true);
                }
                match catalog_link(family, id) {
                    Some(true) => Ok(wanted.as_deref() == Some(id)),
                    _ => Err(format!(
                        "TriggerAddEventUnitCreated {family} {id} is not a catalog link (0x5de4b0 / 0x5e30f0 null)"
                    )),
                }
            };
            if unit
                && link("abil", *abil, &input.abil)?
                && link("behavior", *behavior, &input.behavior)?
                && seen.insert(event.trigger)
            {
                triggers.push_back(event.trigger);
            }
        }
        Ok(triggers)
    }

    /// Event 0x1e's vt+0x48 (`0xab4780`) over the `TriggerAddEventTargetModeUpdate` registrations, as the native
    /// (`0x20a6150`) stores them: the player `+0x20` (16 any, `0xa3b390`); the ability link `+0x28` (null any), taken
    /// with the command index `+0x30` from an ability command handle (kind 0), otherwise null and index 0xff (any);
    /// the state `+0x31` (-1, 0 or 1; 0xff any).
    fn target_mode_list(&self, input: &TargetModeInput) -> Result<VecDeque<u32>, String> {
        let mut seen = BTreeSet::new();
        let mut triggers = VecDeque::new();
        for event in &self.subscriptions {
            if event.native != "TriggerAddEventTargetModeUpdate" {
                continue;
            }
            let [player, command, state] = event.args.as_slice() else {
                return Err(format!("TriggerAddEventTargetModeUpdate registration has {} arguments", event.args.len()));
            };
            let state = *state as i32;
            if !(-1..=1).contains(&state) {
                return Err(format!("TriggerAddEventTargetModeUpdate state {state} (0x20a6150 refuses it)"));
            }
            // 0x20a6150 copies the abilcmd's link and index into the event; the handle may be gone since.
            let (link, index) = match event.copies.get(1).and_then(Option::as_ref) {
                Some(Object::AbilityCommand { catalog, index }) if catalog.is_empty() => {
                    return Err(format!("TriggerAddEventTargetModeUpdate empty ability link (0x5f11d0), index {index}"))
                }
                Some(Object::AbilityCommand { catalog, index }) => (Some(catalog.as_str()), *index as u8),
                // A null abilcmd: no link, index [0x26a8718] = 0xff.
                None if *command == 0 => (None, 0xff),
                _ => return Err(format!("TriggerAddEventTargetModeUpdate command {command:#x} was not copied (0x20a6150)")),
            };
            let player = *player as u8;
            if (player == 16 || player == input.player)
                && link.is_none_or(|link| link == input.abil)
                && (index == 0xff || index == input.index)
                && (state as u8 == 0xff || state as u8 == input.state)
                && seen.insert(event.trigger)
            {
                triggers.push_back(event.trigger);
            }
        }
        Ok(triggers)
    }

    /// Event 0x2f's vt+0x48 (`0xadbac0`) over the `TriggerAddEventUnitRemoved` registrations: the unit only.
    fn unit_removed_list(&self, unit: u32) -> Result<VecDeque<u32>, String> {
        let mut seen = BTreeSet::new();
        let mut triggers = VecDeque::new();
        for event in &self.subscriptions {
            if event.native != "TriggerAddEventUnitRemoved" {
                continue;
            }
            let [reference] = event.args.as_slice() else {
                return Err(format!("TriggerAddEventUnitRemoved registration has {} arguments", event.args.len()));
            };
            if self.unit_reference_matches(*reference, unit) && seen.insert(event.trigger) {
                triggers.push_back(event.trigger);
            }
        }
        Ok(triggers)
    }

    fn unit_created_input(&self) -> Option<&UnitCreated> {
        match self.thread_events.get(&self.current) {
            Some(EventContext::UnitCreated(input)) => Some(input),
            _ => None,
        }
    }

    fn damage_input(&self) -> Option<&DamageInput> {
        match self.thread_events.get(&self.current) {
            Some(EventContext::UnitDamaged(input)) => Some(input),
            _ => None,
        }
    }

    fn token_input(&self) -> Option<&TokenInput> {
        match self.thread_events.get(&self.current) {
            Some(EventContext::UnitToken(input)) => Some(input),
            _ => None,
        }
    }

    fn behavior_input(&self) -> Option<&BehaviorChange> {
        match self.thread_events.get(&self.current) {
            Some(EventContext::Behavior(input)) => Some(input),
            _ => None,
        }
    }

    fn next_event_call(&mut self, state: u64) -> Option<TriggerCall> {
        let queue = self.dispatch.get_mut(&state)?;
        while let Some(trigger) = queue.pop_front() {
            let entry = &self.triggers[(trigger - 1) as usize];
            if entry.enabled {
                return Some(TriggerCall {
                    trigger,
                    function: entry.function.clone(),
                    conditions: 1,
                    wait: false,
                });
            }
        }
        self.dispatch.remove(&state);
        if let Some(id) = self.instant_events.remove(&state) {
            self.release_event(id);
        }
        None
    }

    /// `0xac0540` after the first run of a trigger's thread (`0xa8e190`), which returns the function's result, or
    /// true when the thread suspended (`0xa8e39e`).
    fn launched(&mut self, state: u64, result: bool) {
        let Some((trigger, flags)) = self.launches.remove(&state) else {
            return;
        };
        let counts = &mut self.triggers[(trigger - 1) as usize].counts;
        if flags & 1 != 0 {
            counts[0] = counts[0].wrapping_add(1);
            counts[1] = counts[1].wrapping_add(u32::from(!result));
        }
        if flags & 2 != 0 && result {
            counts[2] = counts[2].wrapping_add(1);
            self.thread_runs.insert(state, counts[2]);
        }
    }

    /// A generic event with its data table (`0xbfb130`): one reference, the sender's.
    fn new_event(&mut self, name: &str) -> Result<u64, String> {
        let id = self.next_event;
        self.next_event += 1;
        self.world.send_event(self.current, name, id, &mut self.objects)?;
        self.event_refs.insert(id, 1);
        Ok(id)
    }

    /// A reference to generic event `id` dropped; the last one frees the event and its table.
    fn release_event(&mut self, id: u64) {
        let Some(count) = self.event_refs.get_mut(&id) else {
            return;
        };
        *count -= 1;
        if *count == 0 {
            self.event_refs.remove(&id);
            if let Err(detail) = self.world.drop_event(id, &mut self.objects) {
                self.fault(None, detail);
            }
        }
    }

    /// The event context a trigger started from `parent`'s dispatch gets: an instant event's, else the parent's.
    fn dispatch_context(&self, parent: u64) -> Option<EventContext> {
        self.instant_events
            .get(&parent)
            .map(|&id| EventContext::Generic(id))
            .or_else(|| self.thread_events.get(&parent).cloned())
    }

    fn fault(&mut self, native: Option<String>, detail: impl Into<String>) {
        if self.error.is_none() {
            let index = u16::from_le_bytes(self.mem.read(self.current + galaxy_vm::FUNCTION));
            self.error = Some(RuntimeError {
                tick: self.tick,
                function: self
                    .functions
                    .get(usize::from(index))
                    .map(ToString::to_string),
                native,
                detail: detail.into(),
            });
        }
    }

    fn trace_step(&mut self, step: &str) {
        if self.objects.trace.is_some() {
            let index = u16::from_le_bytes(self.mem.read(self.current + galaxy_vm::FUNCTION));
            let function = self.functions.get(usize::from(index)).copied().unwrap_or("?");
            self.objects.trace_context = format!("{} {function} {step}", self.tick);
        }
    }

    fn text_at(&self, address: u64) -> Result<String, String> {
        let mut bytes = vec![];
        for offset in 0..65536 {
            let [byte] = self.mem.read(address + offset);
            if byte == 0 {
                return String::from_utf8(bytes).map_err(|error| error.to_string());
            }
            bytes.push(byte);
        }
        Err("unterminated Galaxy string".into())
    }
}

impl<W: NativeWorld> VmHost for Host<'_, W> {
    fn interrupt(&self) -> Option<u32> {
        self.error.as_ref().map(|_| HOST_ERROR)
    }
    fn read_u8(&mut self, at: u64) -> u8 {
        self.mem.read::<1>(at)[0]
    }
    fn read_u16(&mut self, at: u64) -> u16 {
        u16::from_le_bytes(self.mem.read(at))
    }
    fn read_u32(&mut self, at: u64) -> u32 {
        u32::from_le_bytes(self.mem.read(at))
    }
    fn read_u64(&mut self, at: u64) -> u64 {
        if at == galaxy_vm::HANDLES {
            self.fault(
                None,
                "Galaxy object-table access is unavailable in standalone VM",
            );
        }
        u64::from_le_bytes(self.mem.read(at))
    }
    fn write_u8(&mut self, at: u64, value: u8) {
        self.mem.write(at, &[value]);
    }
    fn write_u16(&mut self, at: u64, value: u16) {
        self.mem.write(at, &value.to_le_bytes());
    }
    fn write_u32(&mut self, at: u64, value: u32) {
        self.mem.write(at, &value.to_le_bytes());
    }
    fn write_u64(&mut self, at: u64, value: u64) {
        self.mem.write(at, &value.to_le_bytes());
    }

    fn local(&mut self, bytes: u32) -> u64 {
        let address = self.scratch;
        self.scratch += u64::from(bytes).next_multiple_of(16);
        address
    }

    fn handle_count(&mut self, handle: u32, _: CountUse) -> u16 {
        self.objects
            .handles
            .get(&handle)
            .map_or(0, |entry| entry.refs)
    }
    fn set_handle_count(&mut self, handle: u32, count: u16) {
        if let Some(entry) = self.objects.handles.get_mut(&handle) {
            entry.refs = count;
        } else if handle > 1 {
            self.fault(None, format!("invalid Galaxy object {handle:#x}"));
        }
    }
    fn same_object(&mut self, a: u32, b: u32) -> bool {
        if a == b && self.objects.get(a).is_some() {
            return true;
        }
        // 0x20adb30 / 0x20b0850 / 0x2054380 store the resolved ability (`0x5de630`) at +0x10 of both
        // AbilityCommand and Order; 0x1ffa31b compares only that qword, so the command index (+0x18) and
        // the target do not take part.
        fn ability(object: &Object) -> Option<(&str, u8)> {
            match object {
                Object::AbilityCommand { catalog, index } => Some((catalog.as_str(), *index as u8)),
                Object::Order { catalog, index, .. } => Some((catalog.as_str(), *index)),
                _ => None,
            }
        }
        if let (Some((ca, ia)), Some((cb, ib))) =
            (self.objects.get(a).and_then(ability), self.objects.get(b).and_then(ability))
        {
            return ca == cb && ia == ib;
        }
        if let (Some([ax, ay, _]), Some([bx, by, _])) = (
            self.objects.point_position(a),
            self.objects.point_position(b),
        ) {
            return [ax, ay] == [bx, by];
        }
        if matches!(self.objects.get(a), Some(Object::Actor(_) | Object::ActorScope(_)))
            && matches!(self.objects.get(b), Some(Object::Actor(_) | Object::ActorScope(_)))
        {
            return false;
        }
        // A timer has one handle (`create_timer` is its only constructor and nothing copies one): two handles are
        // two timers.
        if matches!(self.objects.get(a), Some(Object::Timer(_))) && matches!(self.objects.get(b), Some(Object::Timer(_))) {
            return false;
        }
        self.fault(
            None,
            format!("comparison of Galaxy handles {a:#x} and {b:#x} needs a typed object key"),
        );
        false
    }
    fn f1a21ef0(&mut self, _: u32) {
        self.scratch = TEMP;
    }
    fn f200e770(&mut self) -> u32 {
        crate::galaxy_vm_natives::NATIVE_STUBS.len() as u32
    }
    fn f1ff65e0(&mut self, _: u32) -> u32 {
        if self.error.is_some() {
            HOST_ERROR
        } else {
            0
        }
    }
    fn f1ff71f0(&mut self, handle: u32, _: u32) {
        self.objects.remove(handle);
    }

    fn f1ff6b90(&mut self, text: u64, _: u32) -> u32 {
        self.trace_step("literal");
        match self
            .text_at(text)
            .and_then(|value| self.objects.create_string(value))
        {
            Ok(handle) => handle,
            Err(error) => {
                self.fault(None, error);
                0
            }
        }
    }

    fn string_op(&mut self, target: u32, _: u32, a: u32, b: u32) -> u64 {
        // 0x1ff64c0 returns the other operand for a null handle, otherwise
        // dispatches through the left object's vtable. Text keeps its tokens
        // and formatting until localized, independent of the UI renderer.
        if target == 0x1ff64c0 {
            if a == 0 || b == 0 {
                return u64::from(a | b);
            }
            if matches!(self.objects.get(a), Some(Object::TextLiteral(_) | Object::ExternalText(_)
                | Object::TextExpression { .. } | Object::FixedText { .. } | Object::TextParts(_))) {
                let mut parts = Vec::new();
                for handle in [a, b] {
                    match self.objects.get(handle) {
                        Some(Object::TextParts(items)) => parts.extend_from_slice(items),
                        Some(part @ (Object::TextLiteral(_) | Object::ExternalText(_)
                            | Object::TextExpression { .. } | Object::FixedText { .. })) => parts.push(part.clone()),
                        _ => {
                            self.fault(None, format!("invalid Galaxy text handle {handle:#x}"));
                            return 0;
                        }
                    }
                }
                return match self.objects.create(Object::TextParts(parts)) {
                    Ok(handle) => u64::from(handle),
                    Err(error) => {
                        self.fault(None, error);
                        0
                    }
                };
            }
        }
        let result = self.objects.string(a).and_then(|left| {
            let right = self.objects.string(b)?;
            match target {
                0x1ff6570 => Ok(Ok(u64::from(left == right))),
                0x1ff64c0 => Ok(Err([left, right].concat())),
                _ => Err(format!("unimplemented Galaxy string operation {target:#x}")),
            }
        });
        match result.and_then(|out| match out {
            Ok(value) => Ok(value),
            Err(text) => self.objects.create(Object::String(text)).map(u64::from),
        }) {
            Ok(value) => value,
            Err(error) => {
                self.fault(None, error);
                0
            }
        }
    }

    fn f1ff6540(&mut self, _: u32, site: u32) -> u64 {
        self.fault(
            None,
            format!("unimplemented Galaxy object layout at {site:#x}"),
        );
        0
    }
    fn virtual_call(&mut self, _: u64, _: u32, site: u32) -> u64 {
        self.fault(
            None,
            format!("unimplemented Galaxy object operation at {site:#x}"),
        );
        0
    }
    fn text_call(&mut self, _: u32, site: u32, _: [u64; 4]) {
        self.fault(
            None,
            format!("unimplemented Galaxy text builder at {site:#x}"),
        );
    }
    fn join_strings(&mut self, cells: &[u32]) -> Option<u32> {
        self.trace_step("concatenate");
        let mut text = String::new();
        for &handle in cells.iter().filter(|&&handle| handle >= 2) {
            if let Some(Object::String(part)) = self.objects.get(handle) {
                text.push_str(part);
            }
        }
        Some(match self.objects.create_string(text) {
            Ok(handle) => handle,
            Err(error) => {
                self.fault(None, error);
                0
            }
        })
    }

    fn native(&mut self, index: u32, stub: &NativeStub, args: &[u64]) -> u64 {
        let Some(&(name, signature)) = self.natives.get(&(index as u16)) else {
            self.fault(None, format!("unknown Galaxy native {index}"));
            return 0;
        };
        if self.error.is_some() {
            return 0;
        }
        self.seen.insert(name);
        self.trace_step(name);
        let args: Vec<_> = args
            .iter()
            .zip(stub.args)
            .map(|(&value, kind)| {
                if matches!(kind, NativeArg::Ref(_)) {
                    self.read_u32(value)
                } else {
                    value as u32
                }
            })
            .collect();
        if matches!(name, "RandomInt" | "RandomFixed") {
            if let (Some(trace), [min, max]) = (&mut self.random_trace, args.as_slice()) {
                let index = u16::from_le_bytes(self.mem.read(self.current + galaxy_vm::FUNCTION));
                trace.push((
                    self.tick,
                    self.functions[usize::from(index)],
                    name,
                    [*min as i32, *max as i32],
                ));
            }
        }
        let result = if name == "Wait" {
            match args.as_slice() {
                // 0xc2ab80 stores zero too. Yield the thread even when it
                // is immediately eligible for the next 0xa8ed90 walk.
                [duration, 0] if *duration as i32 >= 0 => {
                    let delay = u64::from(*duration).div_ceil(TICK as u64);
                    match self.tick.checked_add(delay) {
                        Some(wake) => {
                            self.sleep_until = Some(wake);
                            self.write_u32(self.current + galaxy_vm::STATUS, WAITING);
                            Ok(0)
                        }
                        None => Err("Galaxy game clock overflow".into()),
                    }
                }
                _ => Err("Wait requires a nonnegative duration on the game clock".into()),
            }
        } else {
            match (name, args.as_slice()) {
                ("TriggerCreate", [function]) => {
                    self.objects.string(*function).and_then(|function| {
                        if !self.functions.contains(&function) {
                            return Err(format!("trigger function `{function}` was not compiled"));
                        }
                        self.triggers.push(Trigger {
                            function: function.into(),
                            enabled: true,
                            counts: [0; 3],
                        });
                        Ok(self.triggers.len() as u32)
                    })
                }
                // The natives `TriggerEnable` `0x20dcc40`, `TriggerIsEnabled` `0x20dd1a0` and `TriggerExecute`
                // `0x20dcf80` resolve the handle with `0xabfff0`, which yields null for 0, -1, an index past the
                // trigger table or a stale slot; on null they return at once (false for `TriggerIsEnabled`).
                ("TriggerEnable", [trigger, enabled]) => {
                    if let Some(entry) = self.triggers.get_mut(trigger.wrapping_sub(1) as usize) {
                        // 0xac0450 removes the registrations on disable. A rising edge adds them
                        // again at the tail of each event list (0xa388a0), in registration order.
                        if !entry.enabled && *enabled != 0 {
                            self.subscriptions.sort_by_key(|event| event.trigger == *trigger);
                        }
                        if entry.enabled != (*enabled != 0) {
                            for event in self.subscriptions.iter().filter(|s| s.trigger == *trigger) {
                                self.world.event_subscription(event, &self.objects, *enabled != 0);
                            }
                        }
                        entry.enabled = *enabled != 0;
                    }
                    Ok(0)
                }
                ("TriggerIsEnabled", [trigger]) => Ok(self
                    .triggers
                    .get(trigger.wrapping_sub(1) as usize)
                    .map_or(0, |trigger| u32::from(trigger.enabled))),
                // 0x20dc410 counts the matching trigger IDs (+8) in the active
                // thread list, including suspended callers and sleeping threads.
                ("TriggerActiveCount", [trigger]) => Ok(self.thread_triggers.values()
                    .filter(|&id| id == trigger).count() as u32),
                // 0x20dc9c0 -> 0xa91120 updates the mask on the current thread
                // record (+0x58). It persists across waits, not across launches.
                ("TriggerCurrentTriggerThreadSetFlags", [mask, set]) => {
                    let flags = self.thread_flags.entry(self.current).or_default();
                    if *set != 0 {
                        *flags |= mask;
                    } else {
                        *flags &= !mask;
                    }
                    Ok(0)
                }
                ("TriggerGetCurrent", []) => Ok(self
                    .thread_triggers
                    .get(&self.current)
                    .copied()
                    .unwrap_or(0)),
                ("TimerCreate", []) => self.create_timer(GalaxyTimer {
                    paused: true,
                    clock: 1,
                    ..GalaxyTimer::default()
                }),
                ("TimerLastStarted", []) => Ok(self
                    .last_started_timers
                    .get(&self.current)
                    .copied()
                    .unwrap_or(0)),
                ("EventTimer", []) => Ok(match self.thread_events.get(&self.current) {
                    Some(EventContext::Timer(timer)) => *timer,
                    _ => 0,
                }),
                ("EventPingPoint" | "EventPingOption" | "EventPingUnit" | "EventPingedMinimap" | "EventPlayer", [])
                    if matches!(self.thread_events.get(&self.current), Some(EventContext::Ping(_))) => {
                    let Some(EventContext::Ping(input)) = self.thread_events.get(&self.current) else { unreachable!() };
                    match name {
                        "EventPingPoint" => self.objects.create(Object::Point(input.point)),
                        "EventPingOption" => Ok(input.option as u32),
                        "EventPingUnit" => Ok(input.unit),
                        "EventPingedMinimap" => Ok(u32::from(input.minimap)),
                        _ => Ok(u32::from(input.player)),
                    }
                }
                ("EventPlayer", []) if matches!(self.thread_events.get(&self.current),
                    Some(EventContext::Script(ScriptEvent::UnitAbility { .. }))) => {
                    let Some(EventContext::Script(ScriptEvent::UnitAbility { unit, .. })) =
                        self.thread_events.get(&self.current) else { unreachable!() };
                    Ok(u32::from(self.world.unit_owner(*unit).unwrap_or(16)))
                }
                ("EventPlayer", [])
                    if matches!(
                        self.thread_events.get(&self.current),
                        Some(
                            EventContext::Key(_)
                                | EventContext::Experience(_)
                                | EventContext::Behavior(_)
                                | EventContext::Selection(..)
                                | EventContext::EffectUsed(..)
                                | EventContext::UnitCreated(_)
                                | EventContext::UnitRemoved(_)
                                | EventContext::TargetMode(_)
                                | EventContext::TalentSelected(_)
                                | EventContext::PlayerJoin(_)
                                | EventContext::PlayerLeft(_)
                                | EventContext::UnitRegion(_)
                        )
                    ) =>
                {
                    Ok(match self.thread_events.get(&self.current) {
                        Some(EventContext::Selection(p,..)) => u32::from(*p),
                        Some(EventContext::EffectUsed(_,caster,..)) => u32::from(self.world.unit_owner(*caster).unwrap_or(16)),
                        Some(EventContext::Key(input)) => u32::from(input.player),
                        // Event 0x1e's vt+0x28 is 1 (0x7798b0): a player event, the byte +0x20.
                        Some(EventContext::TargetMode(input)) => u32::from(input.player),
                        Some(EventContext::Experience(input)) => u32::from(input.player),
                        // 0x20ba710: a player event (vt+0x28 = 1) gives its byte +0x20.
                        Some(EventContext::TalentSelected(player) | EventContext::PlayerJoin(player) | EventContext::PlayerLeft(player)) => u32::from(*player),
                        // 0x20ba710: unit event (vt+0x28 = 2), vt+0x60 of event 0x3e is 16 (0xa3ab20), so the
                        // unit's owner, or 16 when the unit is gone.
                        Some(EventContext::Behavior(input)) => {
                            u32::from(self.world.unit_owner(input.unit).unwrap_or(16))
                        }
                        // Event 0x2e is a unit event too: the creator's owner, or 16 without one.
                        Some(EventContext::UnitCreated(input)) => {
                            u32::from(self.world.unit_owner(input.creator).unwrap_or(16))
                        }
                        // Event 0x2f's vt+0x60 is 0xa3ab20 too (16): the unit's owner, 16 once it is gone.
                        Some(EventContext::UnitRemoved(unit)) => u32::from(self.world.unit_owner(*unit).unwrap_or(16)),
                        // Event 0x33's vt+0x60 is 0xa3ab20 as well (16): the unit's owner.
                        Some(EventContext::UnitRegion(change)) => {
                            u32::from(self.world.unit_owner(change.unit).unwrap_or(16))
                        }
                        _ => unreachable!("checked event context"),
                    })
                }
                // 0x2040830: event 0x2e's `+0x28`; 0x203ff50 gives a unit event's `+0x24`, here the creator.
                ("EventUnitCreatedUnit", []) if self.unit_created_input().is_some() => {
                    Ok(self.unit_created_input().expect("unit created event").unit)
                }
                // 0x2042190: event 0x33's `+0x28` (no reference taken), 0 for any other event; 0x203ff50: `+0x24`.
                ("EventUnitRegion", []) => Ok(self.region_input().map_or(0, |change| change.region)),
                ("EventUnit", []) if matches!(self.thread_events.get(&self.current),Some(EventContext::Selection(..))) => {
                    let Some(EventContext::Selection(_,unit)) = self.thread_events.get(&self.current) else { unreachable!() };
                    Ok(*unit)
                }
                // 0x20bb0b0: the event's effect context (`+0x30`), slot `0x8298c0(selector)` read by `0xa23ea0` (0 when
                // the slot's bit 6 is clear). The selector is an EEffectUnit: 0 Caster is slot 3 (`[ctx+0x50]+0x288`),
                // 2 Source slot 5 (`+0x58`), 3 Target slot 7 (the target block), as the effect unit selectors resolve.
                ("EventPlayerEffectUsedUnit", [selector]) => {
                    match self.thread_events.get(&self.current) {
                        Some(EventContext::EffectUsed(_,c,s,t,..)) => match *selector {
                            0 => Ok(*c),
                            2 => Ok(*s),
                            3 => Ok(*t),
                            _ => Err(format!("effect needs unit selector {selector}")),
                        },
                        _ => Ok(0),
                    }
                }
                // 0x20bb2c0: outside an effect event (`vt+0x20` neither 0x1f nor 0x20) 16. Otherwise `0xa208d0` maps the
                // EEffectPlayer through `0xa20a28` to a slot of `0xa1e4a0`: 3 Caster `[ctx+0x50]+0x288`, 5 Source
                // `+0x58`, 6 Target the target block; `0x63d5c0` gives the owner (`+0x44`) of the block's unit when
                // it is there (and, with the block's bit 0, not dying), else the player the block keeps in `+0x1c`,
                // which the port does not; the other players (Origin, Focus, Creator, Outer, TargetOuter, Neutral,
                // Hostile) are not kept either.
                ("EventPlayerEffectUsedUnitOwner", [selector]) => {
                    match self.thread_events.get(&self.current) {
                        Some(EventContext::EffectUsed(id,c,s,t,..)) => {
                            match *selector {
                                3 => Ok(*c),
                                5 => Ok(*s),
                                6 => Ok(*t),
                                other => Err(format!("effect {id}: the owner of effect player {other}")),
                            }.and_then(|unit| (unit != 0 && self.world.unit_position(unit).is_some())
                                .then(|| self.world.unit_owner(unit)).flatten().map(u32::from).ok_or_else(|| format!(
                                    "effect {id}: player {selector} without a live unit needs the block's own player"
                                )))
                        }
                        _ => Ok(16),
                    }
                }
                // 0x20bacb0: the event's effect context, slot `0x8297f0(location)` (EEffectLocation: 0..2 Caster slot 3,
                // 3..5 Source slot 5, 9..11 Target slot 7, as the unit slots above) read by `0xa215c0` -> `0x63dc00`:
                // the block's unit position when its unit is present (and alive with the block's bit 0), else the
                // block's own point (`+0x10`); a new point (`0xa306e0`) gets it. The port's context keeps only the
                // slot units, so a slot without one (a point target) is refused.
                ("EventPlayerEffectUsedPoint", [location]) => {
                    match self.thread_events.get(&self.current) {
                        Some(EventContext::EffectUsed(id,c,s,t,point,_)) => {
                            // The port keeps a block's own point only for the target block.
                            let block = match *location {
                                0..=2 => Some((*c, None)),
                                3..=5 => Some((*s, None)),
                                9..=11 => Some((*t, *point)),
                                _ => None,
                            };
                            match block.map(|(unit, own)| if unit != 0 { self.world.unit_position(unit) } else { own }) {
                                None => Err(format!("effect {id} needs location {location}")),
                                Some(Some(at)) => self.objects.create(Object::Point(at)),
                                Some(None) => Err(format!(
                                    "effect {id} location {location}: the context block's own point is not kept"
                                )),
                            }
                        }
                        _ => Err("EventPlayerEffectUsedPoint outside an effect event".into()),
                    }
                }
                // 0x20bb2a0 / 0x20bb280 -> 0x20bb8b0 (`GetEffectUsedEventEffectInfo`): the effect class's description
                // (`0xb2abf0`) fills a context whose launch (`+0x180`, kind `+0x190`) and impact (`+0x188`, `+0x191`)
                // name a location or a unit selector; that slot of the event's context gives the unit. The world
                // resolves them when it raises the event.
                ("EventPlayerEffectUsedUnitLaunch" | "EventPlayerEffectUsedUnitImpact", []) => {
                    match self.thread_events.get(&self.current) {
                        Some(EventContext::EffectUsed(id,_,_,_,_,units)) => {
                            let which = usize::from(name == "EventPlayerEffectUsedUnitImpact");
                            units.map(|units| units[which]).ok_or_else(|| {
                                format!("effect {id}: {name} needs its class's launch and impact (0xb2abf0)")
                            })
                        }
                        _ => Err(format!("{name} outside an effect event")),
                    }
                }
                // Capture the order target at dispatch. A queued order can replace it before Galaxy runs.
                ("EventUnitTargetPoint", []) if matches!(self.thread_events.get(&self.current),
                    Some(EventContext::Script(ScriptEvent::UnitAbility { target: Some(_), .. }))) => {
                    let Some(EventContext::Script(ScriptEvent::UnitAbility { target: Some(point), .. })) =
                        self.thread_events.get(&self.current) else { unreachable!() };
                    self.objects.create(Object::Point(*point))
                }
                // 0x203ff50: a unit event's `+0x24`; 0xadcda0 writes the order's unit there for event 0x3c.
                ("EventUnit", [])
                    if matches!(self.thread_events.get(&self.current), Some(EventContext::Script(ScriptEvent::UnitAbility { .. } | ScriptEvent::UnitProperty { .. } | ScriptEvent::UnitOrder { .. }))) =>
                {
                    let Some(EventContext::Script(ScriptEvent::UnitAbility { unit, .. } | ScriptEvent::UnitProperty { unit, .. } | ScriptEvent::UnitOrder { unit, .. })) = self.thread_events.get(&self.current) else { unreachable!() };
                    Ok(*unit)
                }
                // Event 0x3b (0xadd670): the order it names, captured at dispatch (ability command and point target).
                ("EventUnitOrder", []) if matches!(self.thread_events.get(&self.current), Some(EventContext::Script(ScriptEvent::UnitOrder { .. }))) => {
                    let Some(EventContext::Script(ScriptEvent::UnitOrder { abil, index, target, .. })) = self.thread_events.get(&self.current).cloned() else { unreachable!() };
                    self.objects.create(Object::Order { catalog: abil, index, point: target })
                }
                ("EventUnit", []) if self.region_input().is_some() => {
                    Ok(self.region_input().expect("region event").unit)
                }
                // 0x203ff50: event 0x2f's `+0x24`.
                ("EventUnit", []) if matches!(self.thread_events.get(&self.current), Some(EventContext::UnitRemoved(_))) => {
                    let Some(EventContext::UnitRemoved(unit)) = self.thread_events.get(&self.current) else { unreachable!() };
                    Ok(*unit)
                }
                ("EventUnit", []) if self.unit_created_input().is_some() => {
                    Ok(self.unit_created_input().expect("unit created event").creator)
                }
                // 0x203ff50, 0x20ba710 (a unit event: the unit's owner), 0x20408d0, 0x2040990, 0x2040a30, 0x2040ad0,
                // 0x2040b70, 0x2040cc0, 0x2040db0, 0x2040f30, 0x20412e0.
                ("EventUnit" | "EventPlayer" | "EventUnitDamageAbsorbed" | "EventUnitDamageAmount" | "EventUnitDamageAttempted"
                    | "EventUnitDamageAttemptedVitals" | "EventUnitDamageBehaviorShield" | "EventUnitDamageEffect"
                    | "EventUnitDamageKillXP" | "EventUnitDamageSourcePlayer" | "EventUnitDamageSourceUnit", [])
                    if self.damage_input().is_some() =>
                {
                    let input = self.damage_input().expect("damage event").clone();
                    match name {
                        "EventUnit" => Ok(input.unit),
                        "EventPlayer" => Ok(u32::from(self.world.unit_owner(input.unit).unwrap_or(16))),
                        "EventUnitDamageAbsorbed" | "EventUnitDamageAmount" => Ok(input.amount as u32),
                        "EventUnitDamageAttempted" | "EventUnitDamageAttemptedVitals" => Ok(input.attempted as u32),
                        "EventUnitDamageBehaviorShield" => Ok(0),
                        "EventUnitDamageEffect" => self.objects.create(Object::String(input.effect)),
                        "EventUnitDamageKillXP" => Ok(input.kill_xp as u32),
                        "EventUnitDamageSourcePlayer" => Ok(u32::from(input.source_player)),
                        _ => Ok(input.source),
                    }
                }
                // 0x203ff50, 0x2042690 (`+0x30` link id), 0x2042730 (`+0x38`).
                ("EventUnit", []) if self.token_input().is_some() => {
                    Ok(self.token_input().expect("token event").unit)
                }
                ("EventUnitTokenContextUnit", []) if self.token_input().is_some() => {
                    Ok(self.token_input().expect("token event").context)
                }
                ("EventUnitTokenBehavior", []) if self.token_input().is_some() => {
                    let link = self.token_input().expect("token event").behavior.clone();
                    self.objects.create(Object::String(link))
                }
                // 0x203ff50 (unit event: `+0x24`), 0x2040320 (`+0x30` link id), 0x20404e0 (`+0x28`).
                ("EventUnit", []) if self.behavior_input().is_some() => {
                    Ok(self.behavior_input().expect("behavior event").unit)
                }
                ("EventUnitBehavior", []) if self.behavior_input().is_some() => {
                    let link = self.behavior_input().expect("behavior event").behavior.clone();
                    self.objects.create(Object::String(link))
                }
                ("EventUnitBehaviorChange", []) if self.behavior_input().is_some() => {
                    Ok(self.behavior_input().expect("behavior event").kind as i32 as u32)
                }
                ("EventUnit" | "EventUnitXPDelta", []) => {
                    if let Some(EventContext::Experience(input)) =
                        self.thread_events.get(&self.current)
                    {
                        Ok(if name == "EventUnit" {
                            input.unit
                        } else {
                            input.delta as u32
                        })
                    } else {
                        self.world
                            .invoke(self.current, name, &args, &mut self.objects)
                    }
                }
                ("EventKeyPressed", []) => Ok(self
                    .key_input()
                    .map_or(u32::MAX, |input| input.key as i32 as u32)),
                ("EventKeyShift" | "EventKeyControl" | "EventKeyAlt", []) => {
                    let mask = match name {
                        "EventKeyShift" => 1,
                        "EventKeyControl" => 2,
                        _ => 4,
                    };
                    Ok(u32::from(
                        self.key_input()
                            .is_some_and(|input| input.flags & mask != 0),
                    ))
                }
                ("SoundtrackWait", [catalog]) => self.objects.string(*catalog).map(|catalog| {
                    if self.world.soundtrack_link(catalog) {
                        self.wait_for_soundtrack = Some(catalog.to_owned());
                        self.mem
                            .write(self.current + galaxy_vm::STATUS, &WAITING.to_le_bytes());
                    }
                    0
                }),
                // SoundWait 0x20d5550(sound, offset, type): only a sound handle (type 0xf) with type < 2 waits;
                // otherwise the engine only logs. 0xac63e0 keeps the offset and type on the sound (+0xcc, +0xc8,
                // +0xd0 = 0) for the audio side; 0xa8e600 / 0xa8f8f0 make the thread's wait kind 3 on the handle.
                ("SoundWait", [sound, _offset, kind]) => {
                    if *kind < 2 && matches!(self.objects.get(*sound), Some(Object::SoundPlayback { .. })) {
                        self.wait_for_sound = Some(*sound);
                        self.waited_sounds.insert(*sound);
                        self.mem
                            .write(self.current + galaxy_vm::STATUS, &WAITING.to_le_bytes());
                    }
                    Ok(0)
                }
                ("TimerStart", [id, duration, periodic, clock]) => {
                    if *clock != 0 {
                        Err(format!(
                            "Galaxy timer clock {clock} is unavailable during replay"
                        ))
                    } else if let Some(Object::Timer(timer)) = self.objects.get_mut(*id) {
                        timer.duration = if (*duration as i32) < 0 {
                            -4096
                        } else {
                            *duration as i32
                        };
                        timer.periodic = *periodic != 0;
                        timer.clock = *clock as i32;
                        timer.restart(self.game_time);
                        self.remember_started_timer(*id)
                    } else {
                        Err("TimerStart needs a Galaxy timer".into())
                    }
                }
                ("TimerRestart", [id]) => {
                    if let Some(Object::Timer(timer)) = self.objects.get_mut(*id) {
                        if timer.last_game_time.is_none() {
                            Err("TimerRestart on a fresh timer needs the real clock".into())
                        } else {
                            timer.restart(self.game_time);
                            self.remember_started_timer(*id)
                        }
                    } else {
                        Err("TimerRestart needs a Galaxy timer".into())
                    }
                }
                ("TimerPause", [id, paused]) => {
                    if let Some(Object::Timer(timer)) = self.objects.get_mut(*id) {
                        timer.paused = *paused != 0;
                    }
                    Ok(0)
                }
                ("TimerSetElapsed", [id, elapsed]) => {
                    if let Some(Object::Timer(timer)) = self.objects.get_mut(*id) {
                        timer.set_elapsed(*elapsed as i32, self.game_time);
                        Ok(0)
                    } else {
                        Err("TimerSetElapsed needs a Galaxy timer".into())
                    }
                }
                (
                    "TimerGetDuration" | "TimerGetElapsed" | "TimerGetRemaining" | "TimerIsPaused",
                    [id],
                ) => match self.objects.get(*id) {
                    Some(Object::Timer(timer)) => Ok(match name {
                        "TimerGetDuration" => timer.duration as u32,
                        "TimerGetElapsed" => timer.elapsed as u32,
                        "TimerGetRemaining" if timer.duration < 0 => (-4096_i32) as u32,
                        "TimerGetRemaining" => timer.duration.wrapping_sub(timer.elapsed) as u32,
                        _ => u32::from(timer.paused),
                    }),
                    _ => Ok(0),
                },
                (
                    "TriggerAddEventTimeElapsed" | "TriggerAddEventTimePeriodic",
                    [trigger, duration, clock],
                ) => {
                    if self
                        .triggers
                        .get(trigger.wrapping_sub(1) as usize)
                        .is_none()
                    {
                        Err("invalid event trigger handle".into())
                    } else if *clock != 0 {
                        Err(format!(
                            "Galaxy timer clock {clock} is unavailable during replay"
                        ))
                    } else {
                        let timer = GalaxyTimer {
                            duration: *duration as i32,
                            last_game_time: Some(self.game_time),
                            periodic: name == "TriggerAddEventTimePeriodic",
                            event_timer: true,
                            clock: *clock as i32,
                            ..GalaxyTimer::default()
                        };
                        self.create_timer(timer).and_then(|id| {
                            self.objects.retain(id)?;
                            self.register(Subscription {
                                trigger: *trigger,
                                native: "TriggerAddEventTimer",
                                args: vec![id],
                                copies: Vec::new(),
                                body: Default::default(),
                            });
                            Ok(0)
                        })
                    }
                }
                ("TriggerEventParamName", [event, field]) => {
                    let key = self.objects.string(*event).and_then(|event| {
                        let field = self.objects.string(*field)?;
                        Ok(format!("event.{event}.{field}"))
                    });
                    key.and_then(|key| self.objects.create(Object::String(key)))
                }
                ("TriggerSendEvent" | "TriggerSendInstantEvent", [event]) => {
                    match self.objects.string(*event).map(str::to_owned) {
                        Err(error) => Err(error),
                        Ok(event) if event.is_empty() => Ok(0),
                        // 0xbfb700: no event at all unless a trigger is registered for type 4 (0xa3b000).
                        Ok(_)
                            if !self
                                .subscriptions
                                .iter()
                                .any(|event| event.native == "TriggerAddEventGeneric") =>
                        {
                            Ok(0)
                        }
                        Ok(event) if name == "TriggerSendEvent" => {
                            // 0xbfb130 builds it with the sender's entries, 0xac1370 queues it.
                            self.new_event(&event).map(|id| {
                                self.events.push_back(QueuedEvent::Generic(event, id));
                                0
                            })
                        }
                        Ok(event) => self.new_event(&event).map(|id| {
                            self.instant_events.insert(self.current, id);
                            self.dispatch
                                .insert(self.current, self.generic_list(&event));
                            if let Some(call) = self.next_event_call(self.current) {
                                self.start_trigger = Some(call);
                                self.write_u32(self.current + galaxy_vm::STATUS, START_TRIGGER);
                            }
                            0
                        }),
                    }
                }
                ("TriggerExecute", [trigger, conditions, wait]) => {
                    if let Some(entry) = self.triggers.get(trigger.wrapping_sub(1) as usize) {
                        self.start_trigger = Some(TriggerCall {
                            trigger: *trigger,
                            function: entry.function.clone(),
                            conditions: *conditions,
                            wait: *wait != 0,
                        });
                        self.write_u32(self.current + galaxy_vm::STATUS, START_TRIGGER);
                    }
                    Ok(0)
                }
                (name, [trigger, parameters @ ..])
                    if name.starts_with("TriggerAddEvent") || name == "TriggerAddDamageEvent" =>
                {
                    if self
                        .triggers
                        .get(trigger.wrapping_sub(1) as usize)
                        .is_none()
                    {
                        Err("invalid event trigger handle".into())
                    } else if let ("TriggerAddEventUnitRegion", [unit, region, _]) = (name, parameters) {
                        // 0x2046fb0: a unit reference resolving to -1 (0xae4fa0) or a handle that is no region
                        // registers nothing; otherwise the region joins the tracker.
                        match self.referenced_unit(*unit) {
                            u32::MAX if *unit != u32::MAX => Ok(0),
                            _ => match self.world.watch_region(*region, &self.objects) {
                                Err(error) => Err(error),
                                Ok(false) => Ok(0),
                                Ok(true) => self.subscribe(name, *trigger, parameters, &stub.args[1..], signature),
                            },
                        }
                    } else {
                        self.subscribe(name, *trigger, parameters, &stub.args[1..], signature)
                    }
                }
                _ => {
                    let value = self
                        .world
                        .invoke(self.current, name, &args, &mut self.objects);
                    self.world.after_native(&mut self.objects);
                    value
                }
            }
        };
        // 0xaaa800 fires event 0x32 only when a script subscribed to it (0xa3b000); its dispatch is not
        // ported, so a change with a subscriber stops the replay.
        let property_events = std::mem::take(&mut self.objects.unit_property_events);
        let result = result.and_then(|value| {
            if property_events != 0 && self.listens_for("TriggerAddEventUnitProperty") {
                Err("a vital property changed: needs the TriggerAddEventUnitProperty dispatch 0xaaa800".into())
            } else {
                Ok(value)
            }
        });
        match result {
            Ok(value) => {
                self.take_world_events();
                if !self.objects.initializers.is_empty() {
                    self.initializers.insert(self.current, std::mem::take(&mut self.objects.initializers));
                    self.write_u32(self.current + galaxy_vm::STATUS, START_TRIGGER);
                }
                u64::from(value)
            }
            Err(error) => {
                self.fault(Some(name.to_string()), error);
                0
            }
        }
    }
}

/// One live Galaxy thread state as the VM CRC adapter (`0x1ff7a20`) sees it.
#[derive(Clone, Debug)]
pub struct CrcVmThread {
    pub state: u64,
    pub status: u32,
    pub pc: u32,
    pub frame: u32,
    pub sp: u32,
    pub slot: u32,
    pub function: u16,
    pub takes_result: u32,
    /// Saved VM stack (`STACK + 0..sp`) at suspension.
    pub stack: Vec<u8>,
    /// Saved handle-slot stack (`SLOTS + 0..slot`).
    pub slots: Vec<u8>,
    /// 0 time, 3 sound offset, 4 soundtrack.
    pub wait_kind: u8,
    pub wait_arg: u64,
}

pub struct Runtime<'a, W> {
    host: Host<'a, W>,
    entries: BTreeMap<&'a str, Entry>,
    scheduler: ThreadScheduler,
    next_thread: u64,
    callers: BTreeMap<u64, Caller>,
    map_init_threads: BTreeSet<u64>,
    initial_phase: bool,
    /// `[0x364f510] > 0`: a thread walk (`0xa8ed90`) is in progress.
    walking: bool,
    /// `0x364f1f8`: the records of threads that finished during a walk, freed (`0xa8e020`) in this order by
    /// `0xac1730` -> `0xa8fa80`.
    finished_records: Vec<u64>,
}

impl<'a, W: NativeWorld> Runtime<'a, W> {
    pub fn new(program: &'a Program, abi: &'a Abi, world: W) -> Self {
        let mut mem = Memory::default();
        mem.write(galaxy_vm::CODE, &program.code);
        mem.write(galaxy_vm::MEMORY, &program.initial_globals);
        mem.write(galaxy_vm::FUNCTIONS, &TABLE.to_le_bytes());
        let mut refs = OFFSETS;
        let mut entries = BTreeMap::new();
        let mut functions = Vec::new();
        for (index, function) in program.functions.iter().enumerate() {
            let record = RECORDS + index as u64 * 32;
            mem.write(TABLE + index as u64 * 8, &record.to_le_bytes());
            mem.write(record, &function.record(refs));
            for offset in &function.handle_locals {
                mem.write(refs, &offset.to_le_bytes());
                refs += 2;
            }
            let name = function.name.as_str();
            functions.push(name);
            entries.insert(
                name,
                Entry {
                    index: index as u16,
                    pc: function.code_offset,
                    locals: function.local_words,
                    argument_bytes: function.argument_bytes,
                },
            );
        }
        Self {
            host: Host {
                program,
                mem,
                world,
                objects: Objects::default(),
                natives: abi
                    .natives
                    .iter()
                    .map(|(name, binding)| {
                        (binding.index, (name.as_str(), binding.types.as_slice()))
                    })
                    .collect(),
                functions,
                current: 0,
                tick: 0,
                game_time: 0,
                sleep_until: None,
                wait_for_soundtrack: None,
                wait_for_sound: None,
                waited_sounds: BTreeSet::new(),
                start_trigger: None,
                launches: BTreeMap::new(),
                thread_runs: BTreeMap::new(),
                initializers: BTreeMap::new(),
                dispatch: BTreeMap::new(),
                events: VecDeque::new(),
                error: None,
                scratch: TEMP,
                seen: BTreeSet::new(),
                random_trace: None,
                triggers: Vec::new(),
                subscriptions: Vec::new(),
                thread_triggers: BTreeMap::new(),
                thread_flags: BTreeMap::new(),
                timers: Vec::new(),
                last_started_timers: BTreeMap::new(),
                thread_events: BTreeMap::new(),
                event_refs: BTreeMap::new(),
                next_event: 1,
                event_holders: BTreeMap::new(),
                instant_events: BTreeMap::new(),
            },
            entries,
            scheduler: ThreadScheduler::default(),
            next_thread: THREADS,
            callers: BTreeMap::new(),
            map_init_threads: BTreeSet::new(),
            initial_phase: false,
            walking: false,
            finished_records: Vec::new(),
        }
    }

    pub fn seen_natives(&self) -> impl Iterator<Item = &str> {
        self.host.seen.iter().copied()
    }

    pub fn enable_random_trace(&mut self) {
        self.host.random_trace = Some(Vec::new());
    }

    pub fn random_trace(&self) -> &[(u64, &str, &str, [i32; 2])] {
        self.host.random_trace.as_deref().unwrap_or_default()
    }

    pub fn world(&self) -> &W {
        &self.host.world
    }

    /// The handle table as the engine keeps it (`0x1ff7280`): the next fresh slot, the released slots top first
    /// with their next generation, and each live handle with its object kind.
    pub fn handle_table(&self) -> (u32, Vec<(u16, u16)>, Vec<(u32, String)>) {
        let objects = &self.host.objects;
        let live = objects
            .handles
            .iter()
            .map(|(&handle, entry)| {
                let kind = format!("{:?}", entry.value);
                let end = kind.find(|c: char| !c.is_alphanumeric()).unwrap_or(kind.len());
                (handle, kind[..end].to_owned())
            })
            .collect();
        (objects.next_slot.max(2), objects.free.iter().rev().copied().collect(), live)
    }

    /// The texts of the live string handles (diagnostics: `TANK_DUMP_GALAXY_HANDLES`).
    pub fn string_texts(&self) -> Vec<(u32, String)> {
        self.host
            .objects
            .handles
            .iter()
            .filter_map(|(&handle, entry)| match &entry.value {
                Object::String(text) => Some((handle, text.clone())),
                _ => None,
            })
            .collect()
    }

    /// Live VM thread states for the Galaxy VM CRC adapter (`0x1ff75f0`),
    /// oldest state address first.
    pub fn crc_vm_threads(&self) -> Vec<CrcVmThread> {
        let mut rows = Vec::new();
        for (state, kind, arg, stack, slots) in self.scheduler.crc_sleeping() {
            let read = |off: u64| self.host.mem.read::<4>(state + off);
            rows.push(CrcVmThread {
                state,
                status: u32::from_le_bytes(read(galaxy_vm::STATUS)),
                pc: u32::from_le_bytes(read(galaxy_vm::PC)),
                frame: u32::from_le_bytes(read(galaxy_vm::FRAME)),
                sp: u32::from_le_bytes(read(galaxy_vm::SP)),
                slot: u32::from_le_bytes(read(galaxy_vm::SLOT)),
                function: u16::from_le_bytes(self.host.mem.read(state + galaxy_vm::FUNCTION)),
                takes_result: u32::from_le_bytes(read(galaxy_vm::TAKES_RESULT)),
                stack: stack.to_vec(),
                slots: slots.to_vec(),
                wait_kind: kind,
                wait_arg: arg,
            });
        }
        rows.sort_by_key(|row| row.state);
        rows
    }

    /// CRC adapter (`0xae90e0`): offset of a `unitref` variable in the
    /// globals (`0x1d33740` through the compiled symbol table).
    pub fn crc_unit_variable(&self, name: &str) -> Option<u32> {
        self.host.program.unit_variable(name)
    }

    /// CRC adapter (`0xae92b0`): current game time stored at timer `+0x20`.
    pub fn crc_game_time(&self) -> i32 {
        self.host.game_time
    }

    /// Number of script entries started (`Runtime::enter`), for diagnostics of
    /// the engine VM state allocator counter (`0x41209a8` pool `+8` trailer).
    pub fn crc_thread_entries(&self) -> u64 {
        self.next_thread.saturating_sub(THREADS) / 64
    }

    /// Diagnostics for the live VM CRC inputs (`crcw_c4_live`).
    pub fn crcw_thread_debug(&self) -> String {
        let mut out = format!("next_state_offset={} sleeping={}\n",
            self.next_thread.saturating_sub(THREADS),
            self.scheduler.crc_sleeping().len());
        let mut rows = Vec::new();
        for (state, kind, arg, stack, slots) in self.scheduler.crc_sleeping() {
            let read = |off: u64| self.host.mem.read::<4>(state + off);
            let status = u32::from_le_bytes(read(galaxy_vm::STATUS));
            let pc = u32::from_le_bytes(read(galaxy_vm::PC));
            let frame = u32::from_le_bytes(read(galaxy_vm::FRAME));
            let sp = u32::from_le_bytes(read(galaxy_vm::SP));
            let slot = u32::from_le_bytes(read(galaxy_vm::SLOT));
            let func = u16::from_le_bytes(self.host.mem.read(state + galaxy_vm::FUNCTION));
            let takes = u32::from_le_bytes(read(galaxy_vm::TAKES_RESULT));
            rows.push((state, status, pc, frame, sp, slot, func, takes, kind, arg, stack.to_vec(), slots.to_vec()));
        }
        rows.sort_by_key(|r| r.0);
        for r in rows {
            let stack_head: String = r.10.iter().take(16).map(|b| format!("{b:02x}")).collect();
            out.push_str(&format!("state={:#x} st={:#x} pc={:#x} fr={:#x} sp={:#x} sl={} fn={:#x} take={:#x} wait={}/{} stack={} [{}] slots={:x?}\n",
                r.0, r.1, r.2, r.3, r.4, r.5, r.6, r.7, r.8, r.9, r.10.len(), stack_head, r.11));
        }
        out
    }

    /// The handles that exist before the map script runs, made in the engine's order: the world's map objects
    /// (game start `0x97b010`: `0x1ce60e0`'s unit group, then the map's regions and points), then each string
    /// constant of `program` (`StringConstant`): its handle in its global, and for a script constant also in its
    /// literal cell's cache, counted once per holder.
    pub fn install_start_handles(&mut self, program: &Program) -> Result<(), String> {
        self.host.world.map_object_handles(&mut self.host.objects)?;
        for constant in &program.string_constants {
            let handle = self.host.objects.create_string(constant.text.clone())?;
            let holders = 1 + u16::from(constant.literal.is_some());
            if let Some(entry) = self.host.objects.handles.get_mut(&handle) {
                entry.refs = holders;
            }
            let global = galaxy_vm::MEMORY + u64::from(constant.global);
            self.host.mem.write(global, &handle.to_le_bytes());
            if let Some(literal) = constant.literal {
                let cell = galaxy_vm::MEMORY + u64::from(literal) - 4;
                self.host.mem.write(cell, &handle.to_le_bytes());
            }
        }
        Ok(())
    }

    /// Diagnostics: record every handle made and released (`take_handle_trace`).
    pub fn enable_handle_trace(&mut self) {
        self.host.objects.trace = Some(Vec::new());
    }

    pub fn take_handle_trace(&mut self) -> Vec<String> {
        self.host.objects.trace.as_mut().map(std::mem::take).unwrap_or_default()
    }

    pub fn world_and_objects(&mut self) -> (&mut W, &mut Objects) {
        (&mut self.host.world, &mut self.host.objects)
    }

    /// `0xb9e730(player, result)`: trigger event 0x10 when some registration of that kind exists (`0xa3b000`).
    pub fn queue_player_left(&mut self, player: u8, result: u32) {
        self.host.events.push_back(QueuedEvent::PlayerLeft { player, result });
    }

    pub fn queue_key_input(&mut self, input: KeyInput) {
        self.host.events.push_back(QueuedEvent::Key(input));
    }

    /// The registrations through `native`: (trigger function, each argument as its object or its raw value).
    pub fn registrations(&self, native: &str) -> Vec<(String, Vec<String>)> {
        self.host
            .subscriptions
            .iter()
            .filter(|event| event.native == native)
            .map(|event| {
                let entry = &self.host.triggers[(event.trigger - 1) as usize];
                let args = event
                    .args
                    .iter()
                    .map(|&arg| match self.host.objects.get(arg) {
                        Some(object) => format!("{arg:#x}={object:?}"),
                        None => format!("{arg:#x}"),
                    })
                    .collect();
                (format!("{:?}", entry.function), args)
            })
            .collect()
    }

    /// An enabled trigger whose registration may match `event`, by name. Disabled triggers do not run
    /// (`next_event_call`). Unit and ability events follow the engine's matchers; a field this cannot decide
    /// (a unit reference expression, shared abilities, a link the catalog lacks: `is_abil`) counts as a match.
    pub fn enabled_listener(&self, event: &ScriptEvent, is_abil: &dyn Fn(&str) -> bool) -> Option<String> {
        self.host
            .subscriptions
            .iter()
            .filter(|registration| registration.native == event.native())
            .filter(|registration| self.host.triggers[(registration.trigger - 1) as usize].enabled)
            .find(|registration| self.may_match(event, registration, is_abil))
            .map(|registration| self.host.triggers[(registration.trigger - 1) as usize].function.clone())
    }

    /// The triggers a queued unit order / ability event starts (`0xac1370`'s walk over the registrations of the
    /// event's type, in registration order, each trigger once), with the filters of [`Self::may_match`] decided
    /// exactly. A filter the port cannot decide (a unit reference expression, an unknown argument shape, a chat or
    /// dialog event) is an error.
    fn script_list(&self, event: &ScriptEvent) -> Result<VecDeque<u32>, String> {
        let objects = &self.host.objects;
        let world = &self.host.world;
        let is_abil = |link: &str| {
            world.catalog_link("abil", link).ok_or_else(|| format!("abil link {link}: the world has no catalog"))
        };
        let mut seen = BTreeSet::new();
        let mut list = VecDeque::new();
        for registration in self.host.subscriptions.iter().filter(|r| r.native == event.native()) {
            let args = registration.args.as_slice();
            let copy = |position: usize| registration.copies.get(position).and_then(Option::as_ref);
            let unit_matches = |arg: u32, unit: u32| -> Result<bool, String> { Ok(self.host.unit_reference_matches(arg, unit)) };
            let command_matches = |position: usize, shared: bool, abil: &str, index: u8| -> Result<bool, String> {
                if args[position] == 0 {
                    return Ok(true);
                }
                match copy(position) {
                    Some(Object::AbilityCommand { catalog, index: wanted }) => {
                        let link = catalog.is_empty() || !is_abil(catalog)? || catalog == abil || shared;
                        Ok(link && (*wanted as u8 == 0xff || *wanted as u8 == index))
                    }
                    other => Err(format!("{}: ability command argument {other:?}", event.native())),
                }
            };
            let enabled = self.host.triggers[(registration.trigger - 1) as usize].enabled;
            let matched = (|| -> Result<bool, String> { Ok(match (event, args) {
                (ScriptEvent::UnitAbility { unit, abil, index, stage, .. }, [unit_arg, _, wanted, shared, ..]) => {
                    unit_matches(*unit_arg, *unit)?
                        && command_matches(1, *shared != 0, abil, *index)?
                        && (*wanted as i32 == -1 || *wanted as i32 == *stage)
                }
                (ScriptEvent::UnitOrder { unit, abil, index, .. }, [unit_arg, _, ..]) => {
                    unit_matches(*unit_arg, *unit)? && command_matches(1, false, abil, *index)?
                }
                (ScriptEvent::UnitProperty { unit, property }, [arg, wanted]) => {
                    property == wanted && unit_matches(*arg, *unit)?
                }
                (ScriptEvent::UnitBecomesIdle { unit }, [unit_arg, ..]) => unit_matches(*unit_arg, *unit)?,
                _ => {
                    return Err(format!(
                        "{event:?}: the dispatch of {} with arguments {args:?} is not ported",
                        event.native()
                    ))
                }
            }) })();
            // A filter only matters for a trigger that can run: the dispatch skips a disabled one (enabling one
            // from an earlier trigger of the same event is not modelled for an undecided filter).
            let matched = match matched {
                Ok(matched) => matched,
                Err(_) if !enabled => false,
                Err(error) => return Err(error),
            };
            if matched && seen.insert(registration.trigger) {
                list.push_back(registration.trigger);
            }
        }
        Ok(list)
    }

    fn may_match(&self, event: &ScriptEvent, registration: &Subscription<'_>, is_abil: &dyn Fn(&str) -> bool) -> bool {
        let objects = &self.host.objects;
        let args = registration.args.as_slice();
        let copy = |position: usize| registration.copies.get(position).and_then(Option::as_ref);
        // 0xadbac0: unit 0 / -1 any, a unit its tag; a reference expression is evaluated at dispatch.
        let unit_matches = |arg: u32, unit: u32| {
            matches!(objects.get(arg), Some(Object::UnitRefVariable(_))) || self.host.unit_reference_matches(arg, unit)
        };
        // 0xadbc00 over the registration of 0x2043890 / 0x20464b0: a null command stores link 0 and index 0xff
        // ([0x26a8718], any). A link matches when it is null or empty (`[[link+0x30]+0x18] & ~3`, the id length),
        // missing from the catalog (0x5f11d0), the same entry, or, with includeSharedAbils (+0x38 & 1), one of a
        // shared group (`+0xc8`). Then the command index: 0xff any, else equal.
        let command_matches = |position: usize, shared: bool, abil: &str, index: u8| match copy(position) {
            _ if args[position] == 0 => true,
            Some(Object::AbilityCommand { catalog, index: wanted }) => {
                let link = catalog.is_empty() || !is_abil(catalog) || catalog == abil || shared;
                link && (*wanted as u8 == 0xff || *wanted as u8 == index)
            }
            _ => true,
        };
        match (event, args) {
            (ScriptEvent::ChatMessage { player, text }, [who, filter, exact]) => {
                if *who as u8 != 16 && *who as u8 != *player { return false; }
                let Some(Object::String(pattern)) = objects.get(*filter) else { return true };
                let (message, pattern) = (text.to_lowercase(), pattern.to_lowercase());
                if *exact != 0 { message == pattern } else { message.contains(&pattern) }
            }
            // 0x20994b0 writes player, control and kind. 0xb0da00 first checks the
            // player (0xa3b390), then control 0 / type -1 as wildcards. The last
            // filter at +0x30 remains zero for this registration.
            (ScriptEvent::DialogControl { player, control, kind }, [who, id, ty]) => {
                (*who as u8 == 16 || *who as u8 == *player)
                    && (*id == 0 || id == control)
                    && (*ty == u32::MAX || ty == kind)
            }
            // 0xadbe50: 0xadbc00, the target (only for +0x68 & 0x30, not set by the registration), then the stage:
            // -1 (c_unitAbilStageAll) any, else equal.
            (ScriptEvent::UnitAbility { unit, abil, index, stage, .. }, [unit_arg, _, wanted, shared, ..]) => {
                unit_matches(*unit_arg, *unit)
                    && command_matches(1, *shared != 0, abil, *index)
                    && (*wanted as i32 == -1 || *wanted as i32 == *stage)
            }
            (ScriptEvent::UnitOrder { unit, abil, index, .. }, [unit_arg, _, ..]) => {
                unit_matches(*unit_arg, *unit) && command_matches(1, false, abil, *index)
            }
            (ScriptEvent::UnitProperty { unit, property }, [arg, wanted]) => {
                property == wanted && unit_matches(*arg, *unit)
            }
            (ScriptEvent::UnitBecomesIdle { unit }, [unit_arg, ..]) => unit_matches(*unit_arg, *unit),
            _ => true,
        }
    }

    /// Whether a script registered a trigger event through `native` (`TriggerAddEvent...`). Registrations are
    /// never dropped here, so this over-reports, which only refuses more.
    pub fn subscribed(&self, native: &str) -> bool {
        self.host.subscriptions.iter().any(|event| event.native == native)
    }

    pub fn pending_soundtracks(&self) -> impl Iterator<Item = &str> {
        self.scheduler.soundtrack_waits()
    }

    /// `STriggerSoundOffsetEvent` (case 5 of `0xc27af0`): `0xa8f4b0(player, handle)` marks the player on every
    /// kind-3 wait on that sound. (`0xac60e0` before it only resets the sound's audio-side offset state.)
    pub fn sound_offset(&mut self, player: u8, handle: u32) -> Result<(), String> {
        if !self.host.waited_sounds.contains(&handle) {
            return Err(format!(
                "STriggerSoundOffsetEvent names sound handle {handle:#x}, which no SoundWait armed (handle numbering; armed {:x?})",
                self.host.waited_sounds
            ));
        }
        self.scheduler.sound_offset(player, handle);
        Ok(())
    }

    /// `STriggerSoundtrackDoneEvent` (message `0x30040`, case 6 of `0xc27af0`): `0xa8f5b0(player, link)`.
    pub fn soundtrack_done(&mut self, player: u8, catalog: &str) {
        self.scheduler.soundtrack_done(player, catalog);
    }

    pub fn pending_map_init_threads(&self) -> usize {
        self.map_init_threads.len()
    }

    pub fn initialize_map(&mut self) -> Result<(), RuntimeError> {
        self.initialize_map_with_libraries(&[])
    }

    /// The tail of the script wrapper 0x6ac300: after the compile it runs `lib<Id>_InitLib` (strings at 0x2656fe0
    /// and 0x2656fe8) through 0x28e4cc0 for every library it included, in list order, then `InitMap` (0x2657020).
    pub fn initialize_map_with_libraries(&mut self, libraries: &[String]) -> Result<(), RuntimeError> {
        for library in libraries {
            // `enter` runs the thread it numbers `next_thread`.
            self.host.world.begin_entryless(self.next_thread);
            let (state, status) = self.enter(&format!("lib{library}_InitLib"), &[], None, None)?;
            self.map_init_threads.insert(state);
            self.finish(state, status)?;
        }
        self.host.world.begin_entryless(self.next_thread);
        let (state, status) = self.enter("InitMap", &[], None, None)?;
        self.map_init_threads.insert(state);
        self.finish(state, status)?;
        // 0x986cb2: `0xa3b620(0)` queues one event of type 0 when a script registered for it ([0x35d4880] > 0);
        // the first `0xac0c90` pass (0x986cfa) dispatches it after its `[ThreadLogic]`.
        if self
            .host
            .subscriptions
            .iter()
            .any(|event| event.native == "TriggerAddEventMapInit")
        {
            self.host.events.push_back(QueuedEvent::MapInit);
        }
        Ok(())
    }

    /// A `0xac0c90` pass with `cl = 1` outside the step: the first one (`0x986cfa`), and the one the player-leave
    /// handler `0xb60c10` runs right after `0x9de8e0(player)` (then `0xac1730`). Phase 1's `[ThreadLogic]`, the region
    /// tracker included, then the queued events.
    /// The timer step of phase 1 stays out of it as before (its loop-zero behavior is not decided).
    pub fn advance_initial_phase(&mut self, clock: &GameClock) -> Result<(), RuntimeError> {
        self.initial_phase = true;
        let result = self.advance_phase(clock, false);
        self.initial_phase = false;
        result
    }

    /// [ThreadLogic] 0xa8ed90: one walk over the threads waiting when it starts, newest first.
    fn walk_threads(&mut self, tick: u64, soundtrack_players: u16) -> Result<(), RuntimeError> {
        for state in self.scheduler.walk() {
            self.host.current = state;
            // 0xa8d710 kind 3: a handle that no longer names a sound ends the wait.
            let sound_players = |handle: u32| match self.host.objects.get(handle) {
                Some(Object::SoundPlayback { players, .. }) => Some(*players),
                _ => None,
            };
            let due = self.scheduler.is_due(state, tick, soundtrack_players, &sound_players);
            if !due {
                continue;
            }
            if let Some(status) = self.scheduler.resume(&mut self.host, state) {
                self.finish(state, status)?;
            }
        }
        Ok(())
    }

    /// `0xa8e020` on a finished thread's record: the handles its block (`+0x78`, `0x9fa360`) kept.
    fn free_record(&mut self, state: u64) {
        if let Some(timer) = self.host.last_started_timers.remove(&state) {
            self.host.objects.release(timer);
        }
        // 0xa8e020: the record's event (+0x10, 0xa3a860) before its table (+0x130) and block (+0x78).
        if let Some(id) = self.host.event_holders.remove(&state) {
            self.host.release_event(id);
        }
        self.host.world.finish_thread(state, &mut self.host.objects);
    }

    /// `0xac1730` -> `0xa8fa80`: the records queued during the walks freed in their order. The step calls it at
    /// `0x9859cb`, after phase 1; the player-leave handler `0xb60c10` right after its pass (`0xb60d14`).
    pub fn free_finished_records(&mut self) {
        for state in std::mem::take(&mut self.finished_records) {
            self.free_record(state);
        }
    }

    /// Begin a script entry with the scalar arguments supplied by the world.
    pub fn start(&mut self, name: &str, args: &[u32]) -> Result<(), RuntimeError> {
        let (state, status) = self.enter(name, args, None, None)?;
        self.finish(state, status)
    }

    fn enter(
        &mut self,
        name: &str,
        args: &[u32],
        trigger: Option<u32>,
        event: Option<EventContext>,
    ) -> Result<(u64, u32), RuntimeError> {
        let Some(entry) = self
            .entries
            .get(name)
            .filter(|entry| entry.argument_bytes as usize == args.len() * 4)
            .copied()
        else {
            return Err(RuntimeError {
                tick: self.host.tick,
                function: Some(name.into()),
                native: None,
                detail: "missing function or incompatible entry signature".into(),
            });
        };
        let state = self.next_thread;
        self.next_thread += 64;
        if let Some(id) = trigger {
            self.host.thread_triggers.insert(state, id);
            if let [conditions, actions] = args {
                let flags = u32::from(*conditions != 0) | u32::from(*actions != 0) << 1;
                self.host.launches.insert(state, (id, flags));
            }
            // 0x1ff4ab0 takes the function's result.
            self.host.write_u32(state + galaxy_vm::TAKES_RESULT, 0x10000);
        }
        if let Some(event) = event {
            if let EventContext::Generic(id) = event {
                // 0xac0540: the record keeps the event (+0x10) until it is freed.
                *self.host.event_refs.entry(id).or_insert(0) += 1;
                self.host.event_holders.insert(state, id);
                self.host.world.bind_event(state, id);
            }
            self.host.thread_events.insert(state, event);
        }
        let frame = 12 + entry.argument_bytes;
        for (index, value) in args.iter().rev().enumerate() {
            self.host
                .write_u32(galaxy_vm::STACK + 4 + 4 * index as u64, *value);
        }
        self.host
            .write_u64(galaxy_vm::STACK + u64::from(frame) - 8, 0);
        self.host.mem.write(
            galaxy_vm::STACK + u64::from(frame),
            &vec![0; entry.locals as usize * 4],
        );
        self.host.write_u16(galaxy_vm::SLOTS, 0);
        self.host.current = state;
        self.host
            .write_u32(state + galaxy_vm::STATUS, galaxy_vm::RUNNING);
        self.host.write_u32(state + galaxy_vm::PC, entry.pc);
        self.host.write_u32(state + galaxy_vm::FRAME, frame);
        self.host
            .write_u32(state + galaxy_vm::SP, frame + entry.locals * 4);
        self.host.write_u32(state + galaxy_vm::SLOT, 2);
        self.host
            .write_u16(state + galaxy_vm::FUNCTION, entry.index);
        let status = galaxy_vm::interpret(&mut self.host, state);
        Ok((state, status))
    }

    /// Run both Galaxy phases. Live gameplay uses `advance_phase` on either
    /// side of the unit pass.
    pub fn advance(&mut self, clock: &GameClock) -> Result<(), RuntimeError> {
        self.advance_phase(clock, false)?;
        self.advance_phase(clock, true)?;
        self.free_finished_records();
        Ok(())
    }

    pub fn advance_phase(
        &mut self,
        clock: &GameClock,
        after_units: bool,
    ) -> Result<(), RuntimeError> {
        let tick = u64::try_from(clock.game_time).map_err(|_| RuntimeError {
            tick: self.host.tick,
            function: None,
            native: None,
            detail: "negative Galaxy game time".into(),
        })? / TICK as u64;
        if tick < self.host.tick {
            return Err(RuntimeError {
                tick: self.host.tick,
                function: None,
                native: None,
                detail: "Galaxy game clock cannot move backwards".into(),
            });
        }
        self.host.tick = tick;
        if !after_units || self.host.game_time != clock.game_time {
            self.host.world.advance_clock(clock, &mut self.host.objects);
        }
        if after_units {
            self.host.world.advance_revealers(&mut self.host.objects);
        }
        self.host.game_time = clock.game_time;
        // [ThreadLogic] 0xa8ed90: one walk over the threads waiting when it starts, newest first.
        let soundtrack_players = self.host.world.soundtrack_wait_players();
        self.walking = true;
        let walked = self.walk_threads(tick, soundtrack_players);
        self.walking = false;
        walked?;
        // Events raised in the unit pass already precede the phase-one timer expirations.
        self.host.world.after_native(&mut self.host.objects);
        self.host.take_world_events();
        if after_units {
            self.host.update_timers();
        }
        // 0xb4a270, the last call of phase 1's [ThreadLogic]: event 0x33 per region change (0xaddc00 -> 0xac1370).
        if after_units || self.initial_phase {
            let changes = self
                .host
                .world
                .region_changes(&self.host.objects)
                .map_err(|detail| RuntimeError {
                    tick: self.host.tick,
                    function: None,
                    native: None,
                    detail,
                })?;
            // 0xaddc00 builds the event only when a script listens (0xa3b000(.., 0x33)).
            if self.host.subscriptions.iter().any(|event| event.native == "TriggerAddEventUnitRegion") {
                self.host.events.extend(changes.into_iter().map(QueuedEvent::UnitRegion));
            }
        }
        // The queue owns the entire batch during dispatch. Releasing an event
        // early lets the next trigger reuse its table's handles (notably sound).
        let mut queued_refs = Vec::new();
        for event in std::mem::take(&mut self.host.events) {
            let map_init = matches!(event, QueuedEvent::MapInit);
            if std::env::var_os("TANK_TRACE_EVENTS").is_some() {
                let kind = match &event {
                    QueuedEvent::Generic(name, _) => format!("generic {name}"),
                    QueuedEvent::Timer(t) => format!("timer {t:#x}"),
                    QueuedEvent::Key(_) => "key".into(),
                    QueuedEvent::Ping(_) => "ping".into(),
                    QueuedEvent::Experience(_) => "experience".into(),
                    QueuedEvent::Behavior(b) => format!("behavior {} kind {} unit {:#x} category {:?}", b.behavior, b.kind, b.unit, b.category),
                    QueuedEvent::Selection(p,u,on) => format!("selection {p} {u:#x} {on}"),
                    QueuedEvent::EffectUsed(id,c,..) => format!("effect {id} {c:#x}"),
                    QueuedEvent::UnitCreated(c) => format!("unit created {:#x}", c.unit),
                    QueuedEvent::UnitRemoved(unit) => format!("unit removed {unit:#x}"),
                    QueuedEvent::TargetMode(t) => format!("target mode {} {} {} player {}", t.abil, t.index, t.state, t.player),
                    QueuedEvent::TalentSelected(player) => format!("talent selected {player}"),
                    QueuedEvent::PlayerJoin(player) => format!("player join {player}"),
                    QueuedEvent::PlayerLeft { player, .. } => format!("player left {player}"),
                    QueuedEvent::MapInit => "map init".into(),
                    QueuedEvent::UnitToken(input) => format!("{input:?}"),
                    QueuedEvent::UnitDamaged(input) => format!("{input:?}"),
                    QueuedEvent::UnitRegion(c) => format!("region {:#x} unit {:#x} {}", c.region, c.unit, c.entered),
                    QueuedEvent::Script(e) => format!("{e:?}"),
                };
                eprintln!("event @{} after_units={after_units} {kind}", self.host.tick);
            }
            let (triggers, context) = match event {
                // 0xac0160 over the type-0 registrations (0x26ac8a8: no fields to compare).
                QueuedEvent::MapInit => {
                    let mut seen = BTreeSet::new();
                    let triggers: VecDeque<u32> = self
                        .host
                        .subscriptions
                        .iter()
                        .filter(|event| event.native == "TriggerAddEventMapInit" && event.args.is_empty())
                        .filter(|event| seen.insert(event.trigger))
                        .map(|event| event.trigger)
                        .collect();
                    (triggers, None)
                }
                QueuedEvent::UnitRegion(change) => (
                    self.host.region_list(change).map_err(|detail| RuntimeError {
                        tick: self.host.tick,
                        function: None,
                        native: None,
                        detail,
                    })?,
                    Some(EventContext::UnitRegion(change)),
                ),
                QueuedEvent::Generic(event, id) => {
                    queued_refs.push(id);
                    (self.host.generic_list(&event), Some(EventContext::Generic(id)))
                }
                QueuedEvent::Timer(timer) => (
                    self.host.timer_list(timer),
                    Some(EventContext::Timer(timer)),
                ),
                QueuedEvent::Ping(input) => {
                    let mut seen = BTreeSet::new();
                    let listeners = self.host.subscriptions.iter()
                        .filter(|event| event.native == "TriggerAddEventPing"
                            && matches!(event.args.as_slice(), [p] if *p == 16 || *p == u32::from(input.player)))
                        .filter(|event| seen.insert(event.trigger))
                        .map(|event| event.trigger)
                        .collect();
                    (listeners, Some(EventContext::Ping(input)))
                }
                QueuedEvent::Key(input) => {
                    (self.host.key_list(input), Some(EventContext::Key(input)))
                }
                QueuedEvent::Experience(input) => (
                    self.host.experience_list(input),
                    Some(EventContext::Experience(input)),
                ),
                QueuedEvent::TalentSelected(player) => {
                    let mut seen = BTreeSet::new();
                    let listeners = self.host.subscriptions.iter()
                        .filter(|event| event.native == "TriggerAddEventHeroTalentTreeSelected"
                            && matches!(event.args.as_slice(), [p] if *p == 16 || *p == u32::from(player)))
                        .filter(|event| seen.insert(event.trigger))
                        .map(|event| event.trigger)
                        .collect();
                    (listeners, Some(EventContext::TalentSelected(player)))
                }
                QueuedEvent::PlayerJoin(player) => {
                    let mut seen = BTreeSet::new();
                    let listeners = self.host.subscriptions.iter()
                        .filter(|e| e.native == "TriggerAddEventPlayerJoin"
                            && matches!(e.args.as_slice(), [p] if *p == 16 || *p == u32::from(player))
                            && seen.insert(e.trigger))
                        .map(|e| e.trigger)
                        .collect();
                    (listeners, Some(EventContext::PlayerJoin(player)))
                }
                QueuedEvent::PlayerLeft { player, result } => (
                    self.host.player_left_list(player, result),
                    Some(EventContext::PlayerLeft(player)),
                ),
                QueuedEvent::UnitDamaged(input) => {
                    let triggers = self.host.damage_list(&input).map_err(|detail| RuntimeError {
                        tick: self.host.tick,
                        function: None,
                        native: None,
                        detail,
                    })?;
                    (triggers, Some(EventContext::UnitDamaged(input)))
                }
                QueuedEvent::UnitToken(input) => (self.host.token_list(&input), Some(EventContext::UnitToken(input))),
                QueuedEvent::Behavior(input) => {
                    let triggers = self.host.behavior_list(&input);
                    if let (Some(point), false) = (input.unported, triggers.is_empty()) {
                        return Err(RuntimeError {
                            tick: self.host.tick,
                            function: None,
                            native: None,
                            detail: format!(
                                "behavior {} change {} of unit {:#x} has a trigger: needs {point}",
                                input.behavior, input.kind, input.unit
                            ),
                        });
                    }
                    (triggers, Some(EventContext::Behavior(input)))
                }
                QueuedEvent::Selection(player,unit,selected) => {
                    let mut seen = BTreeSet::new();
                    let list = self.host.subscriptions.iter().filter(|e| {
                        e.native == "TriggerAddEventUnitSelected"
                            && matches!(e.args.as_slice(), [u,p,on] if (*u == 0 || *u == unit)
                                && (*p == 16 || *p == u32::from(player)) && (*on != 0) == selected)
                            && seen.insert(e.trigger)
                    }).map(|e|e.trigger).collect();
                    (list,Some(EventContext::Selection(player,unit)))
                }
                QueuedEvent::EffectUsed(id,caster,source,target,point,units) => {
                    let owner = self.host.world.unit_owner(caster).unwrap_or(16);
                    let mut seen = BTreeSet::new();
                    let list = self.host.subscriptions.iter().filter(|e| {
                        e.native == "TriggerAddEventPlayerEffectUsed"
                            && matches!(e.args.as_slice(), [p,link] if (*p == 16 || *p == u32::from(owner))
                                && self.host.objects.string(*link).is_ok_and(|s|s.is_empty() || s == id))
                            && seen.insert(e.trigger)
                    }).map(|e|e.trigger).collect();
                    (list,Some(EventContext::EffectUsed(id,caster,source,target,point,units)))
                }
                QueuedEvent::TargetMode(input) => (
                    self.host.target_mode_list(&input).map_err(|detail| RuntimeError {
                        tick: self.host.tick,
                        function: None,
                        native: None,
                        detail,
                    })?,
                    Some(EventContext::TargetMode(input)),
                ),
                QueuedEvent::UnitRemoved(unit) => (
                    self.host.unit_removed_list(unit).map_err(|detail| RuntimeError {
                        tick: self.host.tick,
                        function: None,
                        native: None,
                        detail,
                    })?,
                    Some(EventContext::UnitRemoved(unit)),
                ),
                QueuedEvent::Script(event) => {
                    let triggers = self.script_list(&event).map_err(|detail| RuntimeError {
                        tick: self.host.tick,
                        function: None,
                        native: None,
                        detail,
                    })?;
                    (triggers, Some(EventContext::Script(event)))
                }
                QueuedEvent::UnitCreated(input) => {
                    let world = &self.host.world;
                    let triggers = self
                        .host
                        .unit_created_list(&input, &|family, id| world.catalog_link(family, id))
                        .map_err(|detail| RuntimeError {
                            tick: self.host.tick,
                            function: None,
                            native: None,
                            detail,
                        })?;
                    (triggers, Some(EventContext::UnitCreated(input)))
                }
            };
            for id in triggers {
                let trigger = &self.host.triggers[(id - 1) as usize];
                if trigger.enabled {
                    let name = trigger.function.clone();
                    let (state, status) = self.enter(&name, &[1, 1], Some(id), context.clone())?;
                    if map_init {
                        self.map_init_threads.insert(state);
                    }
                    self.finish(state, status)?;
                }
            }
        }
        for id in queued_refs {
            self.host.release_event(id);
            if let Some(error) = self.host.error.take() {
                return Err(error);
            }
        }
        Ok(())
    }

    fn enter_initializer(&mut self, parent: u64) -> Result<Option<(u64, u32)>, RuntimeError> {
        let Some(queue) = self.host.initializers.get_mut(&parent) else {
            return Ok(None);
        };
        let function = queue.pop_front().expect("pending unit initializer");
        if queue.is_empty() {
            self.host.initializers.remove(&parent);
        }
        self.host.world.begin_entryless(self.next_thread);
        self.enter(&function, &[], None, None).map(Some)
    }

    fn finish(&mut self, mut state: u64, mut status: u32) -> Result<(), RuntimeError> {
        loop {
            if let Some(error) = self.host.error.take() {
                return Err(error);
            }
            if status == START_TRIGGER {
                let mut ancestor = state;
                let mut depth = 1;
                while let Some(caller) = self.callers.get(&ancestor) {
                    depth += 1;
                    ancestor = caller.continuation.state;
                }
                if depth >= 0x80 {
                    self.host.fault(
                        Some("TriggerExecute".into()),
                        "Galaxy trigger nesting limit reached",
                    );
                    return Err(self.host.error.take().expect("fault recorded"));
                }
                let continuation =
                    Continuation::save(&mut self.host, state).map_err(|error| RuntimeError {
                        tick: self.host.tick,
                        function: None,
                        native: Some("TriggerExecute".into()),
                        detail: format!("invalid caller continuation: {error:?}"),
                    })?;
                if let Some(child) = self.enter_initializer(state)? {
                    (state, status) = child;
                    self.callers.insert(state, Caller { continuation, wait: true });
                    continue;
                }
                let call = self.host.start_trigger.take().expect("pending trigger");
                // 0xa8e190 starts the child immediately. If it suspends and the wait flag is
                // set, the child keeps the caller blocked until its own return.
                let context = self.host.dispatch_context(state);
                (state, status) = self.enter(
                    &call.function,
                    &[call.conditions, 1],
                    Some(call.trigger),
                    context,
                )?;
                self.callers.insert(
                    state,
                    Caller {
                        continuation,
                        wait: call.wait,
                    },
                );
                continue;
            }
            let mut caller_state = state;
            match (
                status,
                self.host.sleep_until.take(),
                self.host.wait_for_soundtrack.take(),
                self.host.wait_for_sound.take(),
            ) {
                (WAITING, wake, soundtrack, sound) => {
                    let tick = self.host.tick;
                    let error = |native: &str, detail: String| RuntimeError {
                        tick,
                        function: None,
                        native: Some(native.into()),
                        detail,
                    };
                    match (wake, soundtrack, sound) {
                        (Some(wake), None, None) => self
                            .scheduler
                            .suspend(&mut self.host, state, wake)
                            .map_err(|why| {
                            error("Wait", format!("invalid Galaxy continuation: {why:?}"))
                        })?,
                        (None, Some(soundtrack), None) => self
                            .scheduler
                            .suspend_soundtrack(&mut self.host, state, soundtrack)
                            .map_err(|why| {
                                error("SoundtrackWait", format!("invalid Galaxy continuation: {why:?}"))
                            })?,
                        (None, None, Some(sound)) => self
                            .scheduler
                            .suspend_sound(&mut self.host, state, sound)
                            .map_err(|why| {
                                error("SoundWait", format!("invalid Galaxy continuation: {why:?}"))
                            })?,
                        _ => {
                            return Err(error("Wait", "missing or ambiguous wait condition".into()))
                        }
                    }
                    // A chain of joined scripts suspends together. Its first detached
                    // caller can continue as soon as the chain stops executing.
                    self.host.launched(state, true);
                    while let Some(caller) = self.callers.get(&caller_state) {
                        if !caller.wait {
                            break;
                        }
                        caller_state = caller.continuation.state;
                        self.host.launched(caller_state, true);
                    }
                }
                (0, None, None, None) => {
                    let result = self.host.read_u32(galaxy_vm::STACK + 4) != 0;
                    self.host.launched(state, result);
                    self.host.thread_runs.remove(&state);
                    self.map_init_threads.remove(&state);
                    self.host.thread_triggers.remove(&state);
                    self.host.thread_flags.remove(&state);
                    self.host.thread_events.remove(&state);
                    // 0xa8e930 / 0xa8def0: a finished thread's record is freed at once (0xa8e020) unless a walk
                    // is in progress ([0x364f510] > 0); then it is queued (0x364f1f8) for 0xac1730.
                    if self.walking {
                        self.finished_records.push(state);
                    } else {
                        self.free_record(state);
                    }
                }
                _ => {
                    self.host
                        .fault(None, format!("Galaxy VM status {status:#x}"));
                    return Err(self.host.error.take().expect("fault recorded"));
                }
            }
            let Some(caller) = self.callers.remove(&caller_state) else {
                return Ok(());
            };
            let parent = caller.continuation.state;
            if let Some(child) = self.enter_initializer(parent)? {
                (state, status) = child;
                self.callers.insert(state, caller);
                continue;
            }
            if let Some(call) = self.host.next_event_call(parent) {
                let context = self.host.dispatch_context(parent);
                (state, status) = self.enter(
                    &call.function,
                    &[call.conditions, 1],
                    Some(call.trigger),
                    context,
                )?;
                self.callers.insert(state, caller);
                continue;
            }
            state = parent;
            self.host.current = state;
            status = caller.continuation.resume(&mut self.host);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galaxy_compile::{self, NativeBinding};

    struct World;

    impl NativeWorld for World {
        fn invoke(
            &mut self,
            _: u64,
            name: &str,
            _: &[u32],
            _: &mut Objects,
        ) -> Result<u32, String> {
            panic!("unexpected world native {name}");
        }
    }

    #[test]
    fn sound_wait_requires_both_slot_and_generation() {
        let abi = Abi {
            natives: [("SoundWait".into(), NativeBinding { index: 1250, types: b"-n34".to_vec() })]
                .into_iter().collect(),
            ..Abi::default()
        };
        let source = "void Listen(sound s) { SoundWait(s, 0.0, 0); }";
        let program = galaxy_compile::compile("MapScript.galaxy", source, |_| unreachable!(), &abi).unwrap();
        let mut runtime = Runtime::new(&program, &abi, World);
        let (_, objects) = runtime.world_and_objects();
        let played = |id| Object::SoundPlayback {
            id, catalog: "Voice".into(), stopped: false, players: 1,
        };
        let old = objects.create(played(1)).unwrap();
        objects.retain(old).unwrap();
        objects.release(old);
        let current = objects.create(played(2)).unwrap();
        objects.retain(current).unwrap();
        let other = objects.create(played(3)).unwrap();
        assert_eq!(current, old + (1 << 16));
        assert_eq!(objects.sound_handles(), &[current, other]);
        runtime.start("Listen", &[current]).unwrap();
        assert!(runtime.sound_offset(0, old).is_err());
        assert!(runtime.sound_offset(0, other).is_err());
        runtime.sound_offset(0, current).unwrap();
    }

    #[test]
    fn compiled_init_triggers_resume_in_active_thread_order_on_game_clock() {
        check_wait_order("0.0625", [0, 7323, 73239982]);
    }

    #[test]
    fn zero_wait_resumes_children_in_second_phase_of_same_tick() {
        check_wait_order("0.0", [0, 7323998, 73239982]);
    }

    fn check_wait_order(duration: &str, expected_order: [u32; 3]) {
        let abi = Abi {
            natives: [
                ("Wait", 1358, b"-34".as_slice()),
                ("TriggerCreate", 1414, b"Ts"),
                ("TriggerAddEventMapInit", 752, b"-T"),
                ("TriggerExecute", 1424, b"-T??"),
            ]
            .into_iter()
            .map(|(name, index, types)| {
                (
                    name.into(),
                    NativeBinding {
                        index,
                        types: types.into(),
                    },
                )
            })
            .collect(),
            ..Abi::default()
        };
        let source = r#"
            int wakeOrder = 0;
            trigger child;
            bool Child(bool conditions, bool actions) {
                wakeOrder = wakeOrder * 10 + 3;
                Wait(CHILD_DELAY, 0);
                wakeOrder = wakeOrder * 10 + 9;
                return conditions && actions;
            }
            bool First(bool conditions, bool actions) {
                int local = 2;
                Wait(0.125, 0);
                wakeOrder = wakeOrder * 10 + local;
                TriggerExecute(child, true, false);
                Wait(0.0625, 0);
                wakeOrder = wakeOrder * 10 + local;
                return actions;
            }
            bool Second(bool conditions, bool actions) {
                int local = 7;
                Wait(0.125, 0);
                wakeOrder = wakeOrder * 10 + local;
                TriggerExecute(child, true, true);
                wakeOrder = wakeOrder * 10 + 8;
                return actions;
            }
            void InitMap() {
                child = TriggerCreate("Child");
                TriggerAddEventMapInit(TriggerCreate("First"));
                TriggerAddEventMapInit(TriggerCreate("Second"));
            }
        "#;
        let source = source.replace("CHILD_DELAY", duration);
        let program =
            galaxy_compile::compile("MapScript.galaxy", &source, |_| unreachable!(), &abi).unwrap();
        let mut runtime = Runtime::new(&program, &abi, World);
        runtime.initialize_map().unwrap();
        let mut clock = GameClock::default();
        // 0x986cfa: the first 0xac0c90 pass dispatches the queued map-init event at loop 0.
        runtime.advance_initial_phase(&clock).unwrap();
        for expected in expected_order {
            clock.advance();
            runtime.advance(&clock).unwrap();
            assert_eq!(runtime.host.read_u32(galaxy_vm::MEMORY), expected);
        }
    }
}

impl<W: NativeWorld> Runtime<'_, W> {
    /// Timer IDs in 0xaee020 serialization order. 0xaee5c0 appends and
    /// 0xaee6b0 removes an ID without moving any of the surviving IDs.
    pub fn crc_timer_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.host.timers.iter().copied().filter(|&id| {
            matches!(self.host.objects.get(id), Some(Object::Timer(_)))
        })
    }

    /// The trigger definitions (`0xabf000`), in creation order.
    pub fn crc_triggers(&self) -> impl Iterator<Item = TriggerRecord<'_>> + '_ {
        self.host.triggers.iter().map(|trigger| TriggerRecord {
            name: &trigger.function,
            // The engine's function 0 is `$GIStackInit`.
            function: self.entries[trigger.function.as_str()].index + 1,
            enabled: trigger.enabled,
            counts: trigger.counts,
        })
    }

    /// The event registrations; those of one trigger keep their order.
    pub fn crc_subscriptions(&self) -> &[Subscription<'_>] {
        &self.host.subscriptions
    }

    pub fn objects(&self) -> &Objects {
        &self.host.objects
    }

    /// A runtime without trigger definitions has not taken 0xabfc00 or
    /// created a trigger execution record through 0xac0540 -> 0xa8ee80.
    pub fn crc_trigger_pools_pristine(&self) -> bool {
        self.host.triggers.is_empty()
    }

    pub fn sync_events(&self) -> impl Iterator<Item = SyncEvent<'_>> {
        let objects = &self.host.objects;
        let removals = self.host.listens_for_removals();
        // A damage event is queued only for a trigger that may take it (0xa3b000(0x29)).
        let host = &self.host;
        self.host.events.iter().map(|event| match event {
            QueuedEvent::Generic(name, id) => SyncEvent::Generic(name, *id),
            QueuedEvent::UnitRemoved(tag) => SyncEvent::Removal(*tag),
            QueuedEvent::Behavior(change) => SyncEvent::Behavior(change),
            QueuedEvent::UnitToken(input) => SyncEvent::Token(input),
            QueuedEvent::UnitDamaged(input) => SyncEvent::Damage(input),
            QueuedEvent::EffectUsed(id, caster, ..) => SyncEvent::Effect(id, *caster),
            _ => SyncEvent::Unknown,
        }).chain(objects.behavior_events.iter()
            .filter(move |e| match e {
                WorldEvent::UnitRemoved(_) => removals,
                WorldEvent::UnitToken(_) => host.listens_for("TriggerAddEventUnitToken"),
                WorldEvent::UnitDamaged(_) => host.listens_for_damage(),
                _ => true,
            })
            .map(|event| match event {
            WorldEvent::UnitRemoved(tag) => SyncEvent::Removal(*tag),
            WorldEvent::Behavior(change) => SyncEvent::Behavior(change),
            WorldEvent::UnitToken(input) => SyncEvent::Token(input),
            WorldEvent::UnitDamaged(input) => SyncEvent::Damage(input),
            WorldEvent::EffectUsed(id, caster, ..) => SyncEvent::Effect(id, *caster),
            _ => SyncEvent::Unknown,
        })).chain((!objects.experience_events.is_empty()
            || (objects.unit_property_events != 0 && self.host.listens_for("TriggerAddEventUnitProperty")))
            .then_some(SyncEvent::Unknown))
    }

    /// Pending events on 0xac1370's queue need a virtual body from 0xa362f0.
    pub fn crc_event_queue_empty(&self) -> bool {
        self.host.events.is_empty()
            && self.host.objects.experience_events.is_empty()
            && self.host.objects.behavior_events.iter().all(|event| {
                matches!(event, WorldEvent::UnitDamaged(_)) && !self.host.listens_for_damage()
            })
            && (self.host.objects.unit_property_events == 0 || !self.host.listens_for("TriggerAddEventUnitProperty"))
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
