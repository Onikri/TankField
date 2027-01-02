//! One's own hand in the match: heroes, units and orders, all by the engine's own functions at the beginning of a loop, before the
//! client's frame. The model is decomp/scripts/engine_lab.py (`hero`, `create`, `order`, `native`, `script`); addresses of the script's
//! natives: .codex-local/reports/galaxy-abi-98785.json with engine/hots-replay-core/src/galaxy_vm_natives.rs.
//!
//! An order goes the way a player's goes: the message CmdEvent (0x3001b), filled by the engine's own 0x202adf0 as the client's 0x6d5370
//! does it, put into the client's list of messages for the next step (0x20e8f00, client+0xbfdd8). The frame takes it from there as it
//! takes the ones of a replay (0x132bc10 -> 0x132b8c0 -> 0x2de740 -> 0xb58dd0 -> 0xb603c0). Units of players nobody sits at (the
//! camps, the minions) get theirs by the script's UnitIssueOrder: such a message has to come from a player.
use super::live::{self, Command, Target};
use super::{call, unit};
use crate::rt::{Target as Place, *};
use std::collections::{BTreeMap, VecDeque};

// natives
const POINT: u32 = 0x20641c0; // x, y
const UNIT_CREATE: u32 = 0x204dd40; // count, type, flags, player, point, facing, &group
const UNIT_LAST: u32 = 0x2053b20;
const UNIT_REMOVE: u32 = 0x20554c0; // &unit
const UNIT_POSITION: u32 = 0x2056030; // &unit, point, blend
const UNIT_FACING: u32 = 0x2055890; // &unit, facing, duration
const UNIT_OWNER: u32 = 0x2055d80; // &unit, player, colour
const UNIT_PROPERTY: u32 = 0x2056650; // &unit, property, value
const UNIT_PROPERTY_IS: u32 = 0x20508c0; // &unit, property, current
const UNIT_SET_TOKENS: u32 = 0x2057df0; // &unit, token, count, &from whom
const SELECTION_WITHOUT: u32 = 0x202eaa0; // selection, &tag
const SELECTION_ADD: u32 = 0x202d950; // selection, &tag, unit's type, its rank in the selection, 0
const UNIT_PLACE: u32 = 0x2050450; // &unit
const POINT_X: u32 = 0x2064670; // point
const POINT_Y: u32 = 0x20649a0;
const WORLD_HEIGHT: u32 = 0x209dec0; // which, point
const HAS_TALENT: u32 = 0x20bf3a0; // player, talent
const HEIGHT: u64 = 17; // c_unitPropHeight
const BASE_SPEED: u64 = 28; // c_unitPropBaseMovementSpeed
const SPEED_NOW: u64 = 29; // c_unitPropMovementSpeedCurrent
/// A leap: so many loops, so high.
const LEAP: (u8, f32) = (10, 2.2);
/// CBehaviorBuff Mounted, UnifiedMoveSpeedFactor 0.3.
const RUNS_FASTER: f32 = 1.3;
const COUNT: u32 = 0x2080b90; // catalog, entry, field, player
const UNIT_TYPE: u32 = 0x20521f0; // &unit
const UNIT_ISSUE: u32 = 0x2053940; // &unit, order, queue
const ABILITY: u32 = 0x20adb30; // ability, index
const ORDER: u32 = 0x20adf20; // command
const ORDER_POINT: u32 = 0x20aff30; // command, point
const ORDER_VECTOR: u32 = 0x20afb20; // order, point (OrderSetVectorPoint)
const GAME_SET_SEED: u32 = 0xacd3d0; // seed
const ORDER_UNIT: u32 = 0x20b0760; // command, &unit
const GROUP: u32 = 0x20c8450;
const GROUP_ADD: u32 = 0x20c6b70; // group, &unit
const FIELD: u32 = 0x2080d10; // catalog, entry, field, player
const ENTRY: u32 = 0x207fb40; // catalog, entry
const CLASS: u32 = 0x207f260; // catalog, entry (CatalogEntryClass)
const COMMAND_STATE: u32 = 0x204ceb0; // &unit, command, state (UnitCommandState... as look.rs asks)
const HIDDEN: u64 = 1; const DISABLED: u64 = 0x80;
const ABILITIES: u64 = 0; // c_gameCatalogAbil
const HEROES: u64 = 40; const UNITS: u64 = 83; const ANY: u64 = 16; // c_gameCatalogHero, c_gameCatalogUnit, c_playerAny
const UNIT_FACING_IS: u32 = 0x204fac0; // &unit
const UNIT_ALIVE: u32 = 0x2053770; // &unit
const TYPE_FLAG: u32 = 0x205af50; // unit's type, flag
const BEHAVIORS_OF: u32 = 0x2049ea0; // &unit
const BEHAVIOR_OF: u32 = 0x204a930; // &unit, from 1
const BEHAVIOR_IS: u32 = 0x2053190; // &unit, behavior (UnitHasBehavior2)
const BEHAVIOR_REMOVE: u32 = 0x204b460; // &unit, behavior, count
const BEHAVIOR_ADD: u32 = 0x2049310; // &unit, behavior, &caster, count (UnitBehaviorAdd)
/// The level above the game's best one, its mark, and the game's own best level it stands on: a hero with the mark thinks with the additions to its
/// tree (mind.rs). The grounds of the client's own have the mark in their data (hots-formats/mind.rs); on a map of the game it is kept beside (`BESIDE`).
pub const MASTER: u8 = 14;
const MASTERS: &str = "TankFieldMaster";
const ELITE: u8 = 13;
const UNIT_TOKENS: u32 = 0x2051dc0; // &unit, token
const LEVEL: u64 = 23; const HERO: u64 = 12; const MISSILE: u64 = 19; // c_unitPropLevel, c_unitFlagHero, c_unitFlagMissile
const LIFE: u64 = 0; const ENERGY: u64 = 4; const LIFE_PART: u64 = 1; const ENERGY_PART: u64 = 5; const XP: u64 = 22; // c_unitPropLife, ...Energy, ...LifePercent, ...EnergyPercent
const TABLE_STRING: u32 = 0x208b550; // global, name (DataTableGetString)
const BEHAVIORS: u64 = 13; // c_gameCatalogBehavior
/// Script handles: 16 bytes each, the count of holders at +4, the thing at +8.
const HANDLES: u64 = 0x4020980;

/// ECmdResult from -1 on.
static RESULTS: [&str; 202] = [
    "Unknown", "OKPlaceholder", "NotSupportedPlaceholder", "Error", "CantQueueThatOrder", "Retry", "Cooldown", "QueueIsFull", "RallyQueueIsFull",
    "NotEnoughLife", "NotEnoughShields", "NotEnoughEnergy", "LifeSuppressed", "ShieldsSuppressed", "EnergySuppressed", "NotEnoughCharges",
    "CantAddMoreCharges", "TooMuchLife", "TooMuchShields", "TooMuchEnergy", "MustTargetUnitWithLife", "MustTargetUnitWithShields",
    "MustTargetUnitWithEnergy", "CantTrade", "CantSpend", "CantTargetThatUnit", "CouldntAllocateUnit", "UnitCantMove", "TransportIsHoldingPosition",
    "BuildTechRequirementsNotMet", "CantFindPlacementLocation", "CantBuildOnThat", "CantBuildTooCloseToDropOff", "CantBuildLocationInvalid",
    "CantSeeBuildLocation", "CantBuildTooCloseToCreepSource", "CantBuildTooCloseToResources", "CantBuildTooFarFromWater",
    "CantBuildTooFarFromCreepSource", "CantBuildTooFarFromBuildPowerSource", "CantBuildOnDenseTerrain", "CantTrainTooFarFromTrainPowerSource",
    "CantLandLocationInvalid", "CantSeeLandLocation", "CantLandTooCloseToCreepSource", "CantLandTooCloseToResources", "CantLandTooFarFromWater",
    "CantLandTooFarFromCreepSource", "CantLandTooFarFromBuildPowerSource", "CantLandTooFarFromTrainPowerSource", "CantLandOnDenseTerrain",
    "AddOnTooFarFromBuilding", "MustBuildRefineryFirst", "BuildingIsUnderConstruction", "CantFindDropOff", "CantLoadOtherPlayersUnits",
    "NotEnoughRoomToLoadUnit", "CantUnloadUnitsThere", "CantWarpInUnitsThere", "CantLoadImmobileUnits", "CantRechargeImmobileUnits",
    "CantRechargeUnderConstructionUnits", "CantLoadThatUnit", "NoCargoToUnload", "LoadAllNoTargetsFound", "NotWhileOccupied", "CantAttackWithoutAmmo",
    "CantHoldAnyMoreAmmo", "TechRequirementsNotMet", "MustLockdownUnitFirst", "MustTargetUnit", "MustTargetVisibleUnit", "MustTargetVisibleLocation",
    "MustTargetWalkableLocation", "YouCantControlThatUnit", "YouCantIssueCommandsToThatUnit", "MustTargetResources", "RequiresHealTarget",
    "RequiresRepairTarget", "CantHoldThat", "MustTargetCaster", "CantTargetCaster", "MustTargetOuter", "CantTargetOuter", "MustTargetYourOwnUnits",
    "CantTargetYourOwnUnits", "MustTargetFriendlyUnits", "CantTargetFriendlyUnits", "MustTargetNeutralUnits", "CantTargetNeutralUnits",
    "MustTargetEnemyUnits", "CantTargetEnemyUnits", "MustTargetAirUnits", "CantTargetAirUnits", "MustTargetGroundUnits", "CantTargetGroundUnits",
    "MustTargetStructures", "CantTargetStructures", "MustTargetCreepUnits", "CantTargetCreepUnits", "MustTargetTowerUnits", "CantTargetTowerUnits",
    "MustTargetMinionUnits", "CantTargetMinionUnits", "MustTargetHeroicUnits", "CantTargetHeroicUnits", "MustTargetMercUnits", "CantTargetMercUnits",
    "MustTargetImmuneToAOEUnits", "CantTargetImmuneToAOEUnits", "MustTargetNoMinionAggroUnits", "CantTargetNoMinionAggroUnits",
    "MustTargetImmuneToSkillshotsUnits", "CantTargetImmuneToSkillshotsUnits", "MustTargetMissile", "CantTargetMissile", "MustTargetWorkerUnits",
    "CantTargetWorkerUnits", "MustTargetEnergyCapableUnits", "CantTargetEnergyCapableUnits", "MustTargetShieldCapableUnits",
    "CantTargetShieldCapableUnits", "MustTargetFlyers", "CantTargetFlyers", "MustTargetBuriedUnits", "CantTargetBuriedUnits",
    "MustTargetCloakedUnits", "CantTargetCloakedUnits", "MustTargetUnitsInAStasisField", "CantTargetUnitsInAStasisField",
    "MustTargetUnderConstructionUnits", "CantTargetUnderConstructionUnits", "MustTargetDeadUnits", "CantTargetDeadUnits", "MustTargetRevivableUnits",
    "CantTargetRevivableUnits", "MustTargetHiddenUnits", "CantTargetHiddenUnits", "CantRechargeOtherPlayersUnits", "MustTargetHallucinations",
    "CantTargetHallucinations", "MustTargetInvulnerableUnits", "CantTargetInvulnerableUnits", "MustTargetDetectedUnits", "CantTargetDetectedUnits",
    "CantTargetUnitWithEnergy", "CantTargetUnitWithShields", "MustTargetUncommandableUnits", "CantTargetUncommandableUnits",
    "MustTargetPreventDefeatUnits", "CantTargetPreventDefeatUnits", "MustTargetPreventRevealUnits", "CantTargetPreventRevealUnits",
    "MustTargetPassiveUnits", "CantTargetPassiveUnits", "MustTargetStunnedUnits", "CantTargetStunnedUnits", "MustTargetSummonedUnits",
    "CantTargetSummonedUnits", "MustTargetUser1", "CantTargetUser1", "MustTargetUnstoppableUnits", "CantTargetUnstoppableUnits",
    "MustTargetResistantUnits", "CantTargetResistantUnits", "MustTargetDazedUnits", "CantTargetDazedUnits", "MustTargetPhaseShiftedUnits",
    "CantTargetPhaseShiftedUnits", "CantLockdown", "CantMindControl", "MustTargetDestructibles", "CantTargetDestructibles", "MustTargetItems",
    "CantTargetItems", "NoCalldownAvailable", "WaypointListFull", "MustTargetRace", "CantTargetRace", "MustTargetSimilarUnits",
    "CantTargetSimilarUnits", "CantFindEnoughTargets", "AlreadySpawningLarva", "CantTargetExhaustedResources", "CantUseMinimap", "CantUseInfoPanel",
    "OrderQueueIsFull", "CantHarvestThatResource", "HarvestersNotRequired", "AlreadyTargeted", "CantAttackWeaponsDisabled", "CouldntReachTarget",
    "TargetIsOutOfRange", "TargetIsTooClose", "TargetIsOutOfArc", "CantFindTeleportLocation", "CantFindCancelOrder", "CantCastPassive",
    "HasNoBaseArmor", "HasNoBehaviorArmor", "HasLessThanMinArmor", "CantFindAbil",
];

/// What waits for its loop.
#[derive(Clone)]
enum Step { Stands { player: u8, hero: String, at: [f32; 2], talents: Vec<String>, before: Vec<u32>, until: u32 }, Talents { player: u8, tag: u32, left: VecDeque<String> },
    /// The button of a right click goes up: see `let_go`.
    LetGo { player: u8, user: u8, sequence: u32 },
    /// The game's own AI keeps its hands off this player's hero.
    NoAi { player: u8 },
    /// So many loops of a leap are over; the height before it.
    Leaps { unit: u32, from: i32, gone: u8 },
    /// Runs: the speed of the unit without it, and whether that was one of its own and not its type's.
    Runs { unit: u32, base: i32, own: bool } }
static mut LATER: Vec<(u32, Step)> = Vec::new();
/// The marks of the players' heroes (`Command::Mark`). Looked after every so many loops: a hero that is made anew has none.
static mut MARKS: Vec<(u8, String)> = Vec::new();
const LOOKED_AFTER: u32 = 4;
#[path = "hands.rs"] mod hands;
#[path = "conditions.rs"] pub mod conditions;
pub use hands::{HUNTERS, PREY, captain::gates_at, drill::hears, go_by as hands_go_by, takes, will::told as will_told};
static mut SCRIPTS: Option<BTreeMap<String, (u32, String)>> = None;
static mut SENT: [u32; 16] = [0; 16];

/// Another match: its scripts and units are others.
pub unsafe fn forget() {
    live::only_placed(0);
    super::anim::forget();
    (LATER, SCRIPTS, SENT, TAKEN) = (Vec::new(), None, [0; 16], Vec::new());
    HERO_FIELD = None;
    MARKS = Vec::new();
    (BESIDE, IN_DATA) = (Vec::new(), None);
    hands::forget();
    hands::drill::forget();
    (LOBBY, WORN) = ([None; 16], [const { None }; 16]);
}
/// What is known at a loop, for a match that goes back to it (rewind.rs).
#[derive(Clone)]
pub struct Kept { later: Vec<(u32, Step)>, marks: Vec<(u8, String)>, beside: Vec<(u32, String)>, hands: hands::Were, drill: hands::drill::Were, sent: [u32; 16], lobby: [Option<Looks>; 16], worn: [Option<(String, String)>; 16], placed: usize, animated: Vec<super::anim::Playing> }
pub unsafe fn keep() -> Kept { Kept { later: (*std::ptr::addr_of!(LATER)).clone(), marks: (*std::ptr::addr_of!(MARKS)).clone(), beside: (*std::ptr::addr_of!(BESIDE)).clone(), hands: hands::keep(), drill: hands::drill::keep(), sent: SENT, lobby: LOBBY, worn: (*std::ptr::addr_of!(WORN)).clone(), placed: live::how_many_placed(), animated: super::anim::keep() } }
pub unsafe fn back(kept: Kept) {
    (LATER, SENT, LOBBY, WORN) = (kept.later, kept.sent, kept.lobby, kept.worn);
    (MARKS, BESIDE) = (kept.marks, kept.beside);
    hands::put_back(kept.hands);
    hands::drill::put_back(kept.drill);
    live::only_placed(kept.placed);
    super::anim::taken_back(kept.animated);
}
pub unsafe fn before() {
    super::anim::before();
    let all: &mut Vec<(u32, Step)> = &mut *std::ptr::addr_of_mut!(LATER);
    while let Some(k) = all.iter().position(|s| s.0 <= super::LOOP) {
        let (_, step) = all.remove(k);
        if let Err(e) = given_back(|| go_on(step)) { live::say(live::Event::Refused { text: e }) }
    }
    let marked = (*std::ptr::addr_of!(MARKS)).clone();
    given_back(|| hands::captain::told());
    given_back(|| hands::drill::before());
    if marked.is_empty() { return }
    given_back(|| {
        if super::LOOP % LOOKED_AFTER == 0 { for (player, name) in &marked { marks(*player, name, true) } }
        hands::before(&marked);
    });
}

/// A question to the script's functions without a trace. Every string or point they make takes a slot of the script's table and counts it
/// up (0x1ff7280: slot | count << 16), the numbers lie in the script's memory, and the checksum of the match has them. Afterwards the new
/// ones are given back (0x1ff71f0) and the table is as it was: a match asked much and one asked nothing stay the same.
pub unsafe fn quietly<R>(ask: impl FnOnce() -> R) -> R {
    const TABLE: u64 = 0x4020990; // 16 bytes a slot: +0 count u16, +2 the next free one u16, +6 kind, +8 object
    const HEAD: u64 = 0x4120990; // the first free slot, +4 how many slots were ever used, then what the clearing goes by
    let used = r32(img(HEAD + 4)) as usize;
    let table = std::slice::from_raw_parts(img(TABLE) as *const [u64; 2], used).to_vec();
    let head: [u8; 0x20] = rd(img(HEAD));
    let answer = ask();
    let now = std::slice::from_raw_parts(img(TABLE) as *const [u64; 2], r32(img(HEAD + 4)) as usize).to_vec();
    if table.iter().zip(&now).any(|(a, b)| a[1] != 0 && a[1] != b[1]) { return answer } // something of the script's own has gone: it stays so
    for (slot, _) in now.iter().enumerate().filter(|(k, s)| s[1] != 0 && table.get(*k).is_none_or(|t| t[1] == 0)) { call(Place::Rva(0x1ff71f0), &[slot as u64, 0, 0, 0]); }
    std::ptr::copy_nonoverlapping(table.as_ptr(), img(TABLE) as *mut [u64; 2], used);
    std::ptr::write_bytes(img(TABLE + 16 * used as u64) as *mut [u64; 2], 0, now.len().saturating_sub(used));
    std::ptr::copy_nonoverlapping(head.as_ptr(), img(HEAD) as *mut u8, 0x20);
    answer
}

// ---- calls
fn fixed(x: f32) -> u64 { (x as f64 * 4096.0).round() as i32 as u32 as u64 }
unsafe fn native(rva: u32, args: &[u64]) -> u32 { call(Place::Rva(rva), args) as u32 }
unsafe fn text(s: &str) -> u64 { let z = format!("{s}\0"); passing(native(0x1ff6b90, &[z.as_ptr() as u64]) as u64) }
/// The handles made while `given_back` runs.
static mut PASSING: Option<Vec<u32>> = None;
unsafe fn passing(handle: u64) -> u64 { if let Some(all) = &mut *std::ptr::addr_of_mut!(PASSING) { all.push(handle as u32) } handle }
/// The handles made meanwhile are given back as the script's own machine does it (0x1ff94e0): 0x1ff71f0 for each that nobody holds. The table has
/// 0xffff places, the game takes 19 thousand of them; when it is full the engine stands still for good (some thousand decorations did it).
unsafe fn given_back<R>(does: impl FnOnce() -> R) -> R {
    let around = std::mem::replace(&mut *std::ptr::addr_of_mut!(PASSING), Some(Vec::new())); // one inside another: each its own
    let answer = does();
    for handle in std::mem::replace(&mut *std::ptr::addr_of_mut!(PASSING), around).unwrap_or_default() {
        let slot = r64(img(HANDLES)) + 16 * (handle as u16) as u64;
        if handle >= 2 && r16(slot) as u32 == handle >> 16 && r16(slot + 4) == 0 && r64(slot + 8) != 0 { native(0x1ff71f0, &[handle as u64]); }
    }
    answer
}
unsafe fn point(at: [f32; 2]) -> u64 { passing(native(POINT, &[fixed(at[0]), fixed(at[1])]) as u64) }
/// How long this cooldown of a unit is from its beginning on; 0: it has none of the kind.
pub(crate) unsafe fn whole_cooldown(tag: u32, link: &str) -> f32 { there(tag).map_or(0.0, |unit| super::facts::whole_of(unit, link)) }
/// The upper ten bits of a tag are its unit's place in the table. Who leaves the list gets them turned over, and a new count below them comes with
/// every new unit (0x992580, 0x997a40): so a tag that stands at its own place is in the list. PLAY_PROVE=1 looks there as well.
pub(super) unsafe fn there(tag: u32) -> Result<u64, String> {
    let at = img(0x34f02c8) + 8 * (tag >> 26) as u64;
    // a block that is not there stands in the table as a coded nothing, and the unit would be an offset into it
    let u = if r64(at) == 0 { 0 } else { unit((tag >> 22) as u16) };
    let u = if u < 16 * 0x2f0 { 0 } else { u };
    let found = if u != 0 && r32(u + 0x10) == tag { Ok(u) } else { Err(format!("there is no unit {tag}")) };
    static PROVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *PROVE.get_or_init(|| std::env::var_os("PLAY_PROVE").is_some()) { assert!(found == walked(tag), "unit {tag:x}: {found:x?}, in the list {:x?}", walked(tag)) }
    found
}
/// Which of these attributes the data give this kind of unit first, from 1 on; 0: none.
pub(super) unsafe fn first_attribute(kind: &str, of: &[&str]) -> u8 {
    given_back(|| of.iter().position(|one| field(UNITS, kind, &format!("Attributes[{one}]")) == "1").map_or(0, |k| k as u8 + 1))
}
unsafe fn walked(tag: u32) -> Result<u64, String> {
    let (mut index, mut n) = (r16(img(0x2f3d470)), 0);
    while index != 0xffff && n < 4096 {
        let u = unit(index);
        if r32(u + 0x10) == tag { return Ok(u) }
        index = r16(u + 0x14);
        n += 1;
    }
    Err(format!("there is no unit {tag}"))
}
unsafe fn place_of(tag: u32) -> [f32; 2] {
    let place = passing(native(UNIT_PLACE, &[&(tag as u64) as *const u64 as u64]) as u64);
    [POINT_X, POINT_Y].map(|f| native(f, &[place]) as i32 as f32 / 4096.0)
}
unsafe fn tags() -> Vec<u32> {
    let (mut index, mut all) = (r16(img(0x2f3d470)), Vec::new());
    while index != 0xffff && all.len() < 4096 { let u = unit(index); all.push(r32(u + 0x10)); index = r16(u + 0x14) }
    all
}
unsafe fn c_text(at: u64) -> String { if at == 0 { String::new() } else { std::ffi::CStr::from_ptr(at as *const i8).to_string_lossy().into_owned() } }
/// Every function of the loaded script with its place in the table and its signature.
unsafe fn scripts() -> &'static BTreeMap<String, (u32, String)> {
    let all: &'static mut Option<BTreeMap<String, (u32, String)>> = &mut *std::ptr::addr_of_mut!(SCRIPTS);
    all.get_or_insert_with(|| {
        let (table, count) = (r64(img(0x3b8c5d8)), native(0x1fed3b0, &[]));
        (0..count).filter_map(|k| { let record = r64(table + 8 * k as u64); if record == 0 || r64(record + 0x28) == 0 { None } else { Some((c_text(r64(record + 0x28)), (k, c_text(r64(record + 0x40))))) } }).collect()
    })
}
/// A function of the game's script in a trigger run of its own, as engine_lab.py `script`.
unsafe fn script(name: &str, args: &[u64]) -> Result<u32, String> {
    let (index, signature) = scripts().get(name).ok_or_else(|| format!("the map's script has no {name}"))?.clone();
    let inner = signature.split_once('(').and_then(|(_, s)| s.split_once(')')).map(|(s, _)| s).ok_or("a signature without brackets")?;
    let kinds: Vec<u8> = inner.bytes().filter(|b| *b != b'-').collect();
    if kinds.len() != args.len() { return Err(format!("{name} has the signature {signature}")) }
    let mut slots = vec![signature.as_bytes()[0] as u64];
    for (k, v) in kinds.iter().zip(args) { slots.extend([*k as u64, *v]) }
    if kinds.is_empty() && signature.contains('-') { slots.push(b'-' as u64) }
    slots.push(b')' as u64);
    let (mut thread, mut out, mut previous, zero) = (0u64, 0u64, 0u64, 0u64);
    let at = |x: &mut u64| x as *mut u64 as u64;
    let run = call(Place::Rva(0xa8ee80), &[]);
    if run == 0 || call(Place::Rva(0xa8ebc0), &[run, &zero as *const u64 as u64]) as u8 == 0 { return Err("the script gives no trigger run".into()) }
    call(Place::Rva(0x1ff8f80), &[at(&mut thread), run + 0xc]);
    let (count, items) = (img(0x2f71528), r64(img(0x2f71538)));
    let depth = r32(count);
    w64(items + 8 * depth as u64, run);
    w32(count, depth + 1);
    call(Place::Rva(0x1ff5d40), &[at(&mut previous), run + 0xc, 0]);
    let status = call(Place::Rva(0x1ff90f0), &[thread, index as u64, 0, at(&mut out), slots.as_ptr() as u64]) as u32;
    let mut none = 0u64;
    call(Place::Rva(0x1ff5d40), &[at(&mut none), at(&mut previous), 0]);
    w32(count, depth);
    call(Place::Address(r64(r64(thread) + 0x18)), &[thread]);
    call(Place::Rva(0xa8def0), &[run]);
    match status { 0 => Ok(out as u32), 0x2008006d => Err(format!("{name} waits: it has to be started by a trigger")), s => Err(format!("{name}: the script's status {s:x}")) }
}

// ---- decorations
/// What is only seen: actors of the kind CActorDoodad, made the way the game's scripts make one (libNtve_gf_CreateActorAtPoint). Each goes under a
/// name of its own, as the data names its walls (::global.ForceWallCenter), and is found by it again, also when the match was taken back.
const ACTORS: u64 = 4; // c_gameCatalogActor
/// The numbers there have ever been: more than stand is no harm, the match may have been taken back to where they do.
static mut DECOR: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
unsafe fn named(id: u32) -> u64 { passing(native(0x206cea0, &[text(&format!("::global.TankFieldDecor{id}"))]) as u64) }
unsafe fn tell(actor: u64, message: &str) { native(0x206e080, &[actor, text(message)]); }
unsafe fn undecor(id: u32) {
    if !(*std::ptr::addr_of!(DECOR)).contains(&id) { return }
    let old = named(id);
    if old != 0 { tell(old, "Destroy Immediate") }
}
unsafe fn decor(id: u32, kind: &str, variation: u16, at: [f32; 2], facing: f32, scale: f32, height: f32) -> Result<(), String> {
    let actor = if kind.is_empty() { named(id) } else {
        // "figure:UNIT": how a unit looks and nothing more of it, by the data's own actor for any model. Not by TriggerModel, which
        // libNtve_gf_CreateModelAtPoint takes: it begins with the model's birth, and in a match that stands still that never ends.
        let (kind, maker) = match kind.strip_prefix("figure:") { Some(unit) => (unit, "ModelNoAnims"), None => (kind, kind) };
        if native(ENTRY, &[ACTORS as _, text(kind)]) as u8 == 0 { return Err(format!("the game's data has no decoration {kind}")) }
        undecor(id);
        (*std::ptr::addr_of_mut!(DECOR)).insert(id);
        // libNtve_gf_CreateModelAtPoint gives the model as the first content; the second one is the variation (0x1aeedc0 reads it as a number).
        // A ModelSwap would come too late: while the actor waits for the file of its first model the engine only puts it aside (0x1ae9800,
        // state +0x37a below 4) and never takes it up again. Said nothing, the engine takes one of the variations by chance.
        let model = field(ACTORS as _, kind, "Model");
        // some guards come out of the ground in a model of its own, and the actor then takes the one that has the unit's name
        // (`On AnimDone … ModelSwap TerranHellbatDefender`): a figure stands there already
        let model = if model.strip_suffix("Birth") == Some(kind) { String::new() } else { model };
        // Once a match goes on, the engine takes a variation only if its file has been read already, and else the first one for good (0x1a7e370);
        // with this mark of its own (0x1a80f00) it takes the one asked for and reads the file as it does before a match.
        const READS_WHAT_IS_MISSING: u64 = 0x3b5aaca;
        let before = r8(img(READS_WHAT_IS_MISSING));
        w8(img(READS_WHAT_IS_MISSING), 1);
        let made = passing(native(0x206cdc0, &[0, text(maker), text(if model.is_empty() { kind } else { &model }), text(&variation.to_string()), 0]) as u64);
        w8(img(READS_WHAT_IS_MISSING), before);
        made
    };
    if actor == 0 { return Err(format!("the decoration {id} {kind} was not made")) }
    if !kind.is_empty() { tell(actor, &format!("RefSet ::global.TankFieldDecor{id} ::Self")) }
    if kind.starts_with("figure:") { tell(actor, "AnimPlay Stand Stand PlayForever") }
    // libNtve_gf_CreateModelAtPoint: the height is counted from the ground; libNtve_gf_MakeModelFaceAngle: ahead, then up
    let (sin, cos) = super::steady::sin_cos(facing.to_radians());
    tell(actor, &format!("SetPositionH {{{},{}}} {{{height}}}", at[0], at[1]));
    tell(actor, &format!("SetRotation {{{cos:.5},{sin:.5},0 0,0,1}}"));
    tell(actor, &format!("SetScale {scale}"));
    Ok(())
}

// ---- animations (anim.rs)
/// It moves or has something to do; none: it is dead or gone.
pub unsafe fn is_busy(tag: u32) -> Option<bool> {
    let u = there(tag).ok()?;
    let cell = &(tag as u64) as *const u64 as u64;
    if native(UNIT_ALIVE, &[cell]) as u8 == 0 { return None }
    Some(r32(u + 0x74) != 0 || r32(u + 0x78) != 0 || native(0x2054560, &[cell]) != 0) // its speed as hsim has it; UnitOrderCount
}

// ---- troops
/// A troop of the lanes (the data's attributes Minion and Merc) made the way the game's script makes one (libGame_gf_MinionSpawnMinion,
/// libMapM_gf_JungleCampSpawnMercs...): as strong as the match's hour makes them, with the lane and the waypoint its place gives it, and with
/// the mind the data names for it (AIThinkTree). Without the mind it stands and does not strike back. On a map without lanes the lane is 0:
/// it fights what comes near and stays where it is.
unsafe fn enlist(tag: u32, kind: &str, player: u8, at: [f32; 2]) -> Result<(), String> {
    let has = |name: &str| field(UNITS, kind, name) == "1";
    let merc = has("Attributes[Merc]");
    if !merc && !has("Attributes[Minion]") || field(UNITS, kind, "AIThinkTree").is_empty() || has("FlagArray[CreateAITreeOnSpawn]") { return Ok(()) }
    let cell = |b: &[u8]| img(0x3d0c930) + u32::from_le_bytes([b[0], b[1], b[2], 0]) as u64;
    // `if (libGame_gv_minionScalingEnabled) UpdateScalingForUnit(UnitLastCreated(), libGame_gv_scalingTicks, 0)`: 08 a bool, 48 past it, 02 a number, 07 an int
    let making = code("libGame_gf_MinionSpawnMinion", 0x200)?;
    let by_the_hour = making.windows(13).find(|w| w[0] == 0x08 && w[4] == 0x48 && w[7..12] == [2, 0, 0, 0, 0] && w[12] == 0x07).map(|w| w.as_ptr()).ok_or("MinionSpawnMinion has another form")?;
    let w = std::slice::from_raw_parts(by_the_hour, 16);
    if r8(cell(&w[1..])) != 0 { script("libGame_gf_UpdateScalingForUnit", &[tag as u64, r32(cell(&w[13..])) as u64, 0])?; }
    // `libGame_gv_spawnedMinionLane = 0; libGame_gv_spawnedMinionFirstWaypointIndex = 0; return`: 82 a small number into a global, 44 the end
    let goal = code_of("libGame_gf_CalculateSpawnedMinionGoalPoints")?;
    let w = goal.windows(13).find(|w| w[0] == 0x82 && w[4..7] == [0, 0, 0x82] && w[10..13] == [0, 0, 0x44]).ok_or("CalculateSpawnedMinionGoalPoints has another form")?;
    let (lane, waypoint) = (cell(&w[1..]), cell(&w[7..]));
    script("libGame_gf_CalculateSpawnedMinionGoalPoints", &[player as u64, point(at)])?;
    let (lane, waypoint) = (r32(lane) as u64, r32(waypoint) as u64);
    script("libAIAI_gf_MinionAIStartMinionAI", &[u32::MAX as u64, tag as u64, lane, waypoint, 0, 0, 0, 0, 0])?;
    if !merc { // what the game's own AI reckons with on the lane; the minion's death takes it off again (0: add)
        let team = script("libGame_gf_TeamNumberOfPlayer", &[player as u64])? as u64;
        script("libAIAI_gf_AITeamDelegateAddRemoveMinionThreattoLane", &[team, lane, text(kind), 0])?;
    }
    Ok(())
}

/// Whom a troop of the lanes attacks, as its own mind has it (ai/minionbase.aitree, `AttackFindTarget`): one sort after another, the nearest of the
/// first sort that is there, so many cells away and its own radius more, or as far as its weapon reaches (BumpMaxDistanceToWeaponRange).
const FOES: [(&[&str], f32); 4] = [
    (&["Minion", "Merc", "Hallucination", "MapBoss", "MapCreature"], 5.0), (&["Summoned"], 5.0), (&["AITargetableStructure"], 7.0), (&["Heroic"], 7.0),
];
const NOT_THESE: &str = "NoMinionAggro,Missile,Item,Stasis,Dead,Invulnerable,Benign";
const HAS_MIND: u32 = 0x1d02120; // &unit (UnitHasAIThinkTree)
const WEAPONS: u32 = 0x205b800; // &unit
const WEAPON_RANGE: u32 = 0x205bf20; // &unit, from 1
const REGION_CIRCLE: u32 = 0x20cfdf0; // point, radius
const FILTER: u32 = 0x206bb50; // "all of these;none of those" (UnitFilterStr)
const GROUP_ALLIANCE: u32 = 0x20c70a0; // player, alliance, region, filter, most
const GROUP_COUNT: u32 = 0x20c8240; // group, which (0: all)
const GROUP_UNIT: u32 = 0x20cacc0; // group, from 1
const IN_CATEGORY: u32 = 0x2053430; // &unit, category (UnitHasBehaviorWithCategoryFlag)
const ORDERS: u32 = 0x2054560; // &unit
const ORDER_IS: u32 = 0x2054380; // &unit, from 0
const ORDER_AT: u32 = 0x20ae600; // order (OrderGetTargetUnit)
const ENEMY: u64 = 2; const SLEEPING: u64 = 18; const RADIUS: u64 = 21; // c_unitAllianceEnemy, c_behaviorCategorySleeping, c_unitPropRadius
/// So near its place it has arrived.
const THERE: f32 = 2.0;
unsafe fn foe_of(u: u64, tag: u32) -> Option<u32> {
    let cell = &(tag as u64) as *const u64 as u64;
    let real = |x: u32| x as i32 as f32 / 4096.0;
    let (at, own) = (place_of(tag), real(native(UNIT_PROPERTY_IS, &[cell, RADIUS, 1])));
    let reach = (1..=native(WEAPONS, &[cell]) as u64).map(|k| real(native(WEAPON_RANGE, &[cell, k]))).fold(0.0, f32::max);
    let attack = passing(native(ABILITY, &[text("attack"), 0]) as u64);
    FOES.iter().find_map(|(sorts, far)| {
        let around = passing(native(REGION_CIRCLE, &[passing(point(at)), fixed(far.max(reach) + own)]) as u64);
        let mut all: Vec<(f32, u32)> = Vec::new();
        for sort in *sorts {
            let filter = passing(native(FILTER, &[text(&format!("{sort};{NOT_THESE}"))]) as u64);
            let group = passing(native(GROUP_ALLIANCE, &[r8(u + 0x44) as u64, ENEMY, around, filter, 0]) as u64);
            all.extend((1..=native(GROUP_COUNT, &[group, 0]) as u64).map(|k| native(GROUP_UNIT, &[group, k])).map(|foe| { let there = place_of(foe); (super::steady::long(there[0] - at[0], there[1] - at[1]), foe) }));
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        all.into_iter().map(|one| one.1).find(|foe| {
            let foe = &(*foe as u64) as *const u64 as u64;
            let sleeps = sorts[0] == "Heroic" && native(IN_CATEGORY, &[foe, SLEEPING]) as u8 != 0; // `Ignore Sleeping`
            let order = passing(native(ORDER_UNIT, &[attack, foe]) as u64);
            !sleeps && thing(order) != 0 && verdict(u, order) == 0
        })
    })
}
/// Its mind knows no way but the lane's (UpdateLaneVariables), so it goes without; and an attack on the way would pass by its like, which the data
/// keeps from being chosen so (DoNotAcquire). What the mind would choose is chosen here.
unsafe fn lead(tag: u32, to: [f32; 2]) -> Result<(), String> {
    let u = there(tag)?;
    let cell = &(tag as u64) as *const u64 as u64;
    if native(UNIT_ALIVE, &[cell]) as u8 == 0 { return Err(format!("the unit {tag} is dead")) }
    let begins = native(HAS_MIND, &[cell]) as u8 != 0;
    if begins { script("libAIAI_gf_MinionAIUnhookUnitFromMinionAI", &[tag as u64])?; }
    let does = !begins && native(ORDERS, &[cell]) != 0;
    let at = if does { let order = passing(native(ORDER_IS, &[cell, 0]) as u64); if thing(order) == 0 { 0 } else { native(ORDER_AT, &[order]) } } else { 0 };
    // what is refused now (a hired one that is still getting up takes no orders) is said again the next time
    match foe_of(u, tag) {
        Some(foe) if does && at == foe => Ok(()),
        Some(foe) => { let _ = order(&[tag], "attack", 0, Target::Unit(foe), false); Ok(()) }
        None if does && at == 0 => Ok(()), // on its way
        None => {
            let from = place_of(tag);
            if super::steady::long(from[0] - to[0], from[1] - to[1]) <= THERE && !does { return Ok(()) }
            let _ = order(&[tag], "attack", 0, Target::Point(to), false);
            Ok(())
        }
    }
}

// ---- heroes
unsafe fn code_of(name: &str) -> Result<&'static [u8], String> { code(name, 0xc0) }
unsafe fn code(name: &str, length: usize) -> Result<&'static [u8], String> {
    let (index, _) = scripts().get(name).ok_or_else(|| format!("the map's script has no {name}"))?;
    let record = r64(r64(img(0x3b8c5d8)) + 8 * *index as u64);
    Ok(std::slice::from_raw_parts((img(0x3b8c930) + r32(record + 8) as u64) as *const u8, length))
}
/// Where the script keeps the hero unit of a player: libGame_gv_players[p].lv_heroUnit.
unsafe fn hero_cell(player: u8) -> Result<u64, String> { let (size, field) = hero_field()?; Ok(img(0x3d0c930) + field + size * player as u64) }
unsafe fn hero_field() -> Result<(u64, u64), String> {
    if let Some(known) = HERO_FIELD { return Ok(known) }
    let found = hero_field_read()?;
    HERO_FIELD = Some(found);
    Ok(found)
}
/// Known as long as the loaded script is (SCRIPTS).
static mut HERO_FIELD: Option<(u64, u64)> = None;
unsafe fn hero_field_read() -> Result<(u64, u64), String> {
    let code = code_of("auto_libGame_gf_SpawnHero_TriggerFunc")?;
    // the first global the function reads: 0f, the size of a player's record (2 bytes), the field of player 0 (3 bytes); it comes back to it
    let first = code.iter().position(|b| *b == 0x0f).filter(|k| *k + 6 < 0xa0).ok_or("SpawnHero reads no player")?;
    let read = &code[first..first + 6];
    if code.windows(6).filter(|w| *w == read).count() < 3 { return Err("SpawnHero has another form".into()) }
    Ok((u16::from_le_bytes([read[1], read[2]]) as u64, u32::from_le_bytes([read[3], read[4], read[5], 0]) as u64))
}
/// A field of the player's record: the first one this function of the script reads.
unsafe fn cell_in(name: &str, player: u8) -> Result<u64, String> {
    let (size, code) = (hero_field()?.0, code_of(name)?);
    let read = code.windows(6).find(|w| w[0] == 0x0f && u16::from_le_bytes([w[1], w[2]]) as u64 == size).ok_or_else(|| format!("{name} reads no player"))?;
    Ok(img(0x3d0c930) + u32::from_le_bytes([read[3], read[4], read[5], 0]) as u64 + size * player as u64)
}
/// How a player's hero looks to the script: libGame_gv_players[p].lv_heroIndex, .lv_selectedSkin, .lv_selectedMount (the field before the
/// skin's), numbers from 1 in its lists. When the match starts it has them from the lobby (HeroSelectionSetBNet...ForAllPlayers), and its
/// own way to make all heroes anew hands the last two over as they are (supportlib.galaxy:8567).
type Looks = [u32; 3];
unsafe fn looks(player: u8) -> Result<Looks, String> {
    let skin = cell_in("libGame_gf_HeroSelectionIsSkinAlreadyInUsebyAnyPlayer", player)?;
    Ok([r32(cell_in("libGame_gf_HeroSelectionIsHeroSelectedForAnyPlayer", player)?), r32(skin), r32(skin - 4)])
}
/// The looks from the lobby, kept when a hero is made anew for the first time.
static mut LOBBY: [Option<Looks>; 16] = [None; 16];
/// What the next hero of a player shall wear: the links of skin and mount.
static mut WORN: [Option<(String, String)>; 16] = [const { None }; 16];
/// Skin and mount for the player's next hero, as numbers. The hero he has or had in the lobby: as there. Another one: the plain skin, and the
/// mount he has if it carries this hero, else the hero's own, as HeroSelectionSetBNetMountSelectionsForAllPlayers decides.
unsafe fn dress(player: u8, hero: u32, name: &str) -> Result<(u32, u32), String> {
    let now = looks(player)?;
    let lobby = &mut (*std::ptr::addr_of_mut!(LOBBY))[player as usize];
    if lobby.is_none() && now[0] != 0 { *lobby = Some(now) }
    let mount_of = |link: &str| script("libCore_gf_DataMountGetMountIndexFromMountLink", &[text(link)]);
    if let Some((skin, mount)) = (*std::ptr::addr_of_mut!(WORN))[player as usize].take() {
        let skin = if skin.is_empty() { 1 } else { script("libCore_gf_DataSkinsGetSkinIndexFromSkinLink", &[text(&skin)])?.max(1) };
        return Ok((skin, if mount.is_empty() { 0 } else if mount == live::HIS_MOUNT { dress(player, hero, name)?.1 } else { mount_of(&mount)? }))
    }
    if now[0] == hero { return Ok((now[1], now[2])) }
    // 0: no skin was chosen; the first of the list is the plain one
    if let Some(l) = lobby.filter(|l| l[0] == hero) { return Ok((l[1].max(1), l[2])) }
    let carries = now[2] != 0 && script("libCore_gf_DataMountMountIsValidForHeroSkin", &[hero as u64, 1, now[2] as u64])? as u8 != 0;
    Ok((1, if carries { now[2] } else { mount_of(&field(HEROES, name, "DefaultMount"))? }))
}
/// The player with a living hero, and the allies whose heroes share its body: they are made and dressed together.
pub unsafe fn of_one_body(player: u8) -> Vec<u8> {
    let lives = |p: &u8| hero_of(*p).is_ok_and(|tag| native(UNIT_ALIVE, &[&(tag as u64) as *const u64 as u64]) as u8 != 0);
    let shares = |p: &u8| hero_name(*p).is_ok_and(|hero| field(HEROES, &hero, "Flags[IsSharedControlHero]") == "1");
    let side = if player <= 5 { 1..=5 } else { 6..=10 };
    let both = shares(&player);
    side.filter(|p| *p == player || both && shares(p)).filter(lives).collect()
}
/// The links of the skin and the mount a player's hero wears, from the script's own table (DataSkinsGetSkinLinkFromSkinCatalogIndex, ...).
pub unsafe fn worn(player: u8) -> Result<(String, String), String> {
    let l = looks(player)?;
    let link = |list: &str, k: u32| if k == 0 { String::new() } else { string(native(TABLE_STRING, &[1, text(&format!("{list}_{k}"))])) };
    Ok((link("SkinIndex", l[1]), link("MountIndex", l[2])))
}
/// A hero for a player, as the game's own developers' panel makes or swaps one: what the old one had goes with it (its units, talents, what its
/// levels gave), then the script's SpawnHero and the experience.
unsafe fn spawn(player: u8, hero: String, at: [f32; 2], level: u8, talents: Vec<String>) -> Result<(), String> {
    let index = script("libCore_gf_GetIndexFromHero", &[text(&hero)])?;
    let xp = script("libCore_gf_GetTotalXPForLevel", &[level as u64])?;
    let before = tags();
    let (skin, mount) = dress(player, index, &hero)?;
    script("libUIUI_gf_UIDebugPanelSpawnOrSwapHeroForPlayer", &[index as u64, skin as u64, mount as u64, xp as u64, player as u64, 0])?;
    LATER.push((super::LOOP + 1, Step::Stands { player, hero, at, talents, before, until: super::LOOP + 32 }));
    Ok(())
}
unsafe fn go_on(step: Step) -> Result<(), String> {
    match step {
        Step::Stands { player, hero, at, talents, before, until } => {
            let tag = r32(hero_cell(player)?);
            if before.contains(&tag) || there(tag).is_err() {
                if super::LOOP >= until { return Err(format!("the game's script made no hero {hero} for player {player}")) }
                LATER.push((super::LOOP + 1, Step::Stands { player, hero, at, talents, before, until }));
                return Ok(())
            }
            for new in tags() { if !before.contains(&new) && (new == tag || !live::was_placed(new)) && there(new).is_ok_and(|u| r8(u + 0x44) == player) { native(UNIT_POSITION, &[&(new as u64) as *const u64 as u64, point(at), 0]); } } // a hero of several units
            live::placed(tag);
            // SpawnHero waits 0.125 s before it sets the talents up
            if !talents.is_empty() { LATER.push((super::LOOP + 6, Step::Talents { player, tag, left: talents.into() })) }
        }
        Step::Talents { player, tag, mut left } => {
            let Some(t) = left.pop_front() else { return Ok(()) };
            let (tier, button) = tier_and_button(&t)?;
            if !left.is_empty() { LATER.push((super::LOOP + 1, Step::Talents { player, tag, left })) }
            script("libGame_gf_TalentsChooseTalentForPlayer", &[tier, button, player as u64])?;
        }
        Step::LetGo { player, user, sequence } => let_go(player, user, sequence),
        // The script gives the AI every hero whose player is no person 2.5 s after the gates open (libAIAI_gt_HeroAIGameStarted), also one it
        // has been taken from before.
        Step::NoAi { player } => {
            if script("libAIAI_gf_HeroAIIsAIEnabledForPlayer", &[player as u64])? as u8 != 0 { script("libAIAI_gf_HeroAIDisableAIForPlayer", &[player as u64])?; }
            LATER.push((super::LOOP + 1, Step::NoAi { player }));
        }
        Step::Leaps { unit, from, gone } => if there(unit).is_ok() {
            let part = gone as f32 / LEAP.0 as f32;
            native(UNIT_PROPERTY, &[&(unit as u64) as *const u64 as u64, HEIGHT, (from + (LEAP.1 * 4.0 * part * (1.0 - part) * 4096.0) as i32) as u32 as u64]);
            if gone < LEAP.0 { LATER.push((super::LOOP + 1, Step::Leaps { unit, from, gone: gone + 1 })) }
        },
        // nothing to do, only not to be forgotten when the match is taken back
        step @ Step::Runs { unit, .. } => if there(unit).is_ok() { LATER.push((super::LOOP + 1, step)) },
    }
    Ok(())
}

fn tier_and_button(t: &str) -> Result<(u64, u64), String> {
    t.split_once(':').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).ok_or_else(|| format!("a talent is TIER:BUTTON, not {t}"))
}
/// The characters a script's string stands for, as StringLength (0x2068f50) finds them.
unsafe fn string(handle: u32) -> String {
    let mut object = 0u64;
    native(0x1ff6c20, &[handle as u64, &mut object as *mut u64 as u64]);
    if object == 0 { return String::new() }
    let (at, n) = (object + 0x18, r32(object + 0x18) >> 2);
    let out = String::from_utf8_lossy(std::slice::from_raw_parts(if r32(at + 4) & 2 != 0 { r64(at + 8) } else { at + 8 } as *const u8, n as usize)).into_owned();
    call(Place::Address(r64(r64(object) + 0x18)), &[object]);
    out
}
unsafe fn field(catalog: u64, entry: &str, name: &str) -> String { string(passing(native(FIELD, &[catalog, text(entry), text(name), ANY]) as u64) as u32) }
pub unsafe fn hero_of(player: u8) -> Result<u32, String> {
    if !(1..=10).contains(&player) { return Err(format!("a hero belongs to a player from 1 to 10, not to {player}")) }
    let tag = r32(hero_cell(player)?);
    there(tag).map(|_| tag).map_err(|_| format!("player {player} has no hero"))
}
/// The game makes an order on this unit (0x20b0760).
pub unsafe fn in_play(u: u64) -> bool { r8(u + 0x3c) & 0x10 == 0 && r8(u + 0x41) & 0x10 == 0 && r8(u + 0x4c) as i8 <= 0 }
/// 2.5 s after the gates open the script marks the heroes of all persons with the behavior IsHumanPlayer (libAIAI_gt_HeroAIGameStarted). The think
/// tree of the heroes (ai/herobase.aitree, `Is Human Player`) asks for it first: who has it only goes back to the altar and stands there, which is meant
/// for those who left the match. In a recording these are all ten. Every unit of the player: the script marks his whole group (a D.Va's machine too).
unsafe fn no_person(player: u8) {
    let mark = text("IsHumanPlayer");
    for tag in tags() {
        let (Ok(u), own) = (there(tag), tag as u64) else { continue };
        let c = &own as *const u64 as u64;
        if r8(u + 0x44) == player && native(BEHAVIOR_IS, &[c, mark]) as u8 != 0 { native(BEHAVIOR_REMOVE, &[c, mark, 1]); }
    }
}
/// A mark on every hero of the player that lacks it, or off.
unsafe fn marks(player: u8, name: &str, on: bool) {
    for tag in [hero_of(player).ok(), fighter(player)].into_iter().flatten() { if !on || there(tag).is_ok() { mark(tag, name, on) } }
}
/// The marks of ours on a ground whose data has none of them (every map of the game as it is): the unit and the name. Nothing of the match knows them.
static mut BESIDE: Vec<(u32, String)> = Vec::new();
/// The data of this ground has our marks (hots-formats/mind.rs); asked once a match.
static mut IN_DATA: Option<bool> = None;
unsafe fn in_data() -> bool {
    if IN_DATA.is_none() { IN_DATA = Some(given_back(|| native(ENTRY, &[BEHAVIORS as u64, text(MASTERS)]) as u8 != 0)) }
    IN_DATA == Some(true)
}
fn is_ours(name: &str) -> bool { name.starts_with("TankField") }
/// A mark on this unit?
pub unsafe fn marked(tag: u32, name: &str) -> bool {
    if is_ours(name) && !in_data() { return (*std::ptr::addr_of!(BESIDE)).iter().any(|(t, n)| *t == tag && n == name) }
    native(BEHAVIOR_IS, &[&(tag as u64) as *const u64 as u64, text(name)]) as u8 != 0
}
/// Marks it, or takes the mark off.
pub unsafe fn mark(tag: u32, name: &str, on: bool) {
    let has = marked(tag, name);
    if on == has { return }
    if is_ours(name) && !in_data() {
        let all: &mut Vec<(u32, String)> = &mut *std::ptr::addr_of_mut!(BESIDE);
        if on { all.push((tag, name.into())) } else { all.retain(|(t, n)| *t != tag || n != name) }
        return
    }
    let (own, mark) = (tag as u64, text(name));
    let c = &own as *const u64 as u64;
    if on { native(BEHAVIOR_ADD, &[c, mark, c, 1]); } else { native(BEHAVIOR_REMOVE, &[c, mark, 1]); }
}
unsafe fn set_mark(player: u8, name: &str, on: bool) -> Result<(), String> {
    if on && !(is_ours(name) && !in_data()) && !given_back(|| native(ENTRY, &[BEHAVIORS as u64, text(name)]) as u8 != 0) { return Err(format!("this ground has no {name}")) }
    MARKS.retain(|(p, n)| (*p, n.as_str()) != (player, name));
    if on { MARKS.push((player, name.into())) }
    marks(player, name, on);
    Ok(())
}
/// The unit a player is in the match with. The scripts keep the one he came with; where that one is out of play and he leads another (D.Va's
/// pilot is kept inside her machine), it is the other.
pub unsafe fn fighter(player: u8) -> Option<u32> {
    let hero = hero_of(player).ok()?;
    if there(hero).is_ok_and(|u| in_play(u)) { return Some(hero) }
    led(player).0.into_iter().find(|tag| there(*tag).is_ok_and(|u| r8(u + 0x44) == player && in_play(u))).or(Some(hero))
}
/// The table of all selections and groups (groups.rs).
pub(super) unsafe fn selections() -> u64 { (r32(img(0x35d4798)) ^ r32(img(0x32c55d8))) as u64 | (!r32(img(0x35d479c)).wrapping_sub(r32(img(0x32c2ed0))) as u64) << 32 }
/// The user who plays a player, if one does.
pub(super) unsafe fn plays(player: u8) -> Option<u8> {
    let (users, mut user) = (r64(img(0x2f825f8)) ^ 0x50c23112, [0u8; 8]);
    call(Place::Address(r64(r64(users) + 0x128)), &[users, user.as_mut_ptr() as u64, player as u64, 0]);
    (user[0] < 0x10).then_some(user[0])
}
/// The selected units of a player, as UnitGroupSelected (0x2052e10) finds them: the user's who plays it, or the player's own. 0x1a4 bytes, no pointers.
pub(super) unsafe fn selection(player: u8) -> u64 { selections() + 0x1a4 * plays(player).map_or(player as u64, |user| user as u64 + 0xb0) }
/// One unit into a selection, as 0xa28f50 does it.
unsafe fn select(selected: u64, u: u64) {
    let kind = r64(u + if r8(u + 0x39) & 0x20 == 0 { 0x18 } else { 0x20 }) & !0x1f;
    call(Place::Rva(SELECTION_ADD), &[selected, u + 0x10, kind + 0x770, r8(kind + 0x668).wrapping_add(r8(u + 0x4a)) as u64, 0]);
}
/// Into what a player has selected, or out of it (chosen.rs).
pub unsafe fn choose(player: u8, tag: u32, on: bool) {
    if !(1..=15).contains(&player) { return }
    into_a_selection(selection(player), player, tag, on)
}
pub(super) unsafe fn into_a_selection(at: u64, player: u8, tag: u32, on: bool) {
    if !on { call(Place::Rva(SELECTION_WITHOUT), &[at, &tag as *const u32 as u64]); } else if let Ok(u) = there(tag) { if r8(u + 0x44) == player { select(at, u) } }
}
/// Whom the player leads: what he has selected, or his hero when that is nobody. The game's scripts select what an ability gives him to lead
/// (Abathur's symbiote, a vehicle) and his hero again afterwards.
pub unsafe fn selected(player: u8) -> Option<[u8; 0x1a4]> {
    if !(1..=15).contains(&player) { return None }
    let mut all: [u8; 0x1a4] = rd(selection(player));
    let at = all.as_mut_ptr() as u64;
    let own = (0..all[0].min(0x20) as u64).any(|k| there(r32(at + 4 + 4 * k)).is_ok_and(|u| r8(u + 0x44) == player));
    if !own {
        all = [0; 0x1a4];
        select(all.as_mut_ptr() as u64, there(hero_of(player).ok()?).ok()?);
    }
    Some(all)
}
/// Those, and of them the ones whose buttons are shown: 0x202ec20 and 0x202edd0 with the selection's own number of the group in front.
pub unsafe fn led(player: u8) -> (Vec<u32>, Vec<u32>) {
    let Some(all) = selected(player) else { return Default::default() };
    let (at, mut tags, mut front) = (all.as_ptr() as u64, [0u32; 0x20], [0u32; 0x20]);
    let n = call(Place::Rva(0x202ec20), &[at, tags.as_mut_ptr() as u64, 0x20]) as u8 as usize;
    let m = call(Place::Rva(0x202edd0), &[at, front.as_mut_ptr() as u64, 0x20, all[2] as u64]) as u8 as usize;
    (tags[..n.min(0x20)].to_vec(), front[..m.min(0x20)].to_vec())
}
/// The ability and its command's number, also where the data names it: `stop,Dance`.
pub unsafe fn whole(ability: &str, index: u8) -> Result<(String, u8), String> {
    if ability.contains(',') { command(ability).ok_or_else(|| format!("there is no command {ability}")) } else { Ok((ability.to_owned(), index)) }
}
/// An order without a target as the engine holds it, 0x50 bytes; it lies in the script's table (`quietly`).
pub unsafe fn plain_order(ability: &str, index: u8) -> Result<u64, String> {
    let (ability, index) = whole(ability, index)?;
    let command = passing(native(ABILITY, &[text(&ability), index as u64]) as u64);
    if command == 0 { return Err(format!("there is no ability {ability}")) }
    match thing(passing(native(ORDER, &[command]) as u64)) { 0 => Err(format!("the game makes no order of {ability}")), order => Ok(order + 0x10) }
}
pub unsafe fn is_drawn(ability: &str) -> bool { field(ABILITIES, ability, "VectorRange").split(',').any(|x| x.trim().parse::<f32>().is_ok_and(|x| x != 0.0)) }
pub fn result(code: u32) -> String { RESULTS.get(code as usize + 1).map_or(format!("result {code}"), |s| s.to_string()) }
unsafe fn hero_name(player: u8) -> Result<String, String> {
    let kind = string(passing(native(UNIT_TYPE, &[&(hero_of(player)? as u64) as *const u64 as u64]) as u64) as u32);
    names(HEROES).into_iter().find(|h| field(HEROES, h, "Unit") == kind).ok_or_else(|| format!("no hero has the unit {kind}"))
}
/// Its talents are still on their way (`Hero` with talents).
unsafe fn waits_for_talents(player: u8) -> bool { (*std::ptr::addr_of!(LATER)).iter().any(|s| matches!(&s.1, Step::Stands { player: p, .. } | Step::Talents { player: p, .. } if *p == player)) }
/// The talents of a hero with tier and button, both from 1: the script fills its choices from the same fields
/// (TalentsSetupTalentChoicesFromHeroDataForPlayer: Tier, Column).
unsafe fn tree(hero: &str) -> Vec<(String, u64, u64)> {
    let part = |k: u32, name: &str| field(HEROES, hero, &format!("TalentTreeArray[{k}].{name}"));
    (0..native(COUNT, &[HEROES, text(hero), text("TalentTreeArray"), ANY])).filter_map(|k| Some((part(k, "Talent"), part(k, "Tier").parse().ok()?, part(k, "Column").parse().ok()?))).collect()
}
unsafe fn talent_of(player: u8, name: &str) -> Result<String, String> {
    let hero = hero_name(player)?;
    tree(&hero).into_iter().find(|t| t.0 == name).map(|(_, tier, button)| format!("{tier}:{button}")).ok_or_else(|| format!("{hero} has no talent {name}"))
}

// ---- orders
/// Who speaks for this player: his own person, or, for a hero without one (the second one in a room too), the first person there is.
pub unsafe fn who_speaks_for(player: u8) -> Option<u8> { user_of(player).or_else(|| (1..=10).find_map(|p| user_of(p))) }
/// The user that sits at a player's place, as the client itself tells (method +0x110), among those who are in the match.
pub unsafe fn user_of(player: u8) -> Option<u8> {
    let client = img(super::FRAME_OBJECT);
    (0..16u8).find(|u| r8(client + 0xa13b8 + (*u as u64 >> 3)) >> (u & 7) & 1 != 0 && call(Place::Address(r64(r64(client) + 0x110)), &[client, *u as u64]) as u8 == player)
}
unsafe fn thing(handle: u64) -> u64 { r64(r64(img(HANDLES)) + 16 * (handle & 0xffff) + 8) }
/// The engine's verdict on an order for a unit, nothing changed: 0xa54a10(unit, out, order, 0), the call inside UnitOrderIsValid.
pub unsafe fn verdict(u: u64, order: u64) -> i32 {
    #[repr(align(16))] struct Copy([u8; 0x50]);
    let (mut copy, mut out) = (Copy([0; 0x50]), [-1i32; 8]);
    std::ptr::copy_nonoverlapping((thing(order) + 0x10) as *const u8, copy.0.as_mut_ptr(), 0x50);
    if copy.0[0xa] == 0x10 { copy.0[0xa] = r8(u + 0x44) } // "any player": the unit's owner, as UnitOrderIsValid does
    call(Place::Rva(0xa54a10), &[u, out.as_mut_ptr() as u64, copy.0.as_mut_ptr() as u64, 0]);
    out[0]
}
/// m_cmdFlags as the replays have them: 0x100 a player's, 2 behind the orders there are, 0x80008 the right click, 8 one behind the others.
const BY_A_PLAYER: u32 = 0x100;
const QUEUED: u32 = 2;
const RIGHT_CLICK: u32 = 0x80008;
const DRAWN: u32 = 0x800000; // the message has a vector: every one of the replays' that has
/// `Mount,Execute`, as the data names a command of an ability: the ability and the command's number, found as the catalogs' own reader does it
/// (CAbilCommand: 0x98f290 reads the text, 0x98f410 gives the number).
pub unsafe fn command(name: &str) -> Option<(String, u8)> {
    let ability = name.split(',').next()?.trim().to_string();
    let (text, mut c) = ([name.as_ptr() as u64, name.len() as u64], [0u64; 3]);
    if call(Place::Rva(0x98f290), &[c.as_mut_ptr() as u64, text.as_ptr() as u64]) as u8 == 0 { return None }
    let index = call(Place::Rva(0x98f410), &[c.as_mut_ptr() as u64]) as u8;
    if c[1] != 0 { call(Place::Address(r64(r64(c[1]) + 0x18)), &[c[1]]); } // the command's name is let go
    (index != 0xff).then_some((ability, index))
}
/// Where a click of the mouse on this place of the map lands: 0x74d030(world, ray, point, sort), what the right click (0x74f130 -> 0x751180)
/// asks with the ray of the picture's point; here the ray falls straight down. The ray: start, direction of length 1, length. It meets the
/// models too, and these stand elsewhere by a hair when nothing is drawn: so the place found belongs to the order, as in a replay (`settled`).
unsafe fn clicked(at: [f32; 2]) -> Option<[f32; 3]> {
    let interface = r64(img(0x338b2e8));
    let world = if interface == 0 { 0 } else { r64(interface + 0x248) };
    if world == 0 { return None }
    let (mut ray, mut out, mut sort) = ([at[0], at[1], 200.0, 0.0, 0.0, -1.0, 400.0f32, 0.0], [0i32; 4], 0u64);
    let hit = call(Place::Rva(0x74d030), &[world, ray.as_mut_ptr() as u64, out.as_mut_ptr() as u64, &mut sort as *mut u64 as u64]) as u8 != 0;
    hit.then(|| std::array::from_fn(|k| out[k] as f32 / 4096.0))
}
/// A command with everything in it that depends on the picture: this one is done and kept in the journal.
pub unsafe fn settled(c: Command) -> Command {
    match c {
        Command::Order { units, ability, index, target: Target::Point(at), queued } => {
            let target = units.first().and_then(|u| vector(*u, &ability, index, at, at)).or_else(|| clicked(at).map(Target::Place)).unwrap_or(Target::Point(at));
            Command::Order { units, ability, index, target, queued }
        }
        Command::Order { units, ability, index, target: Target::Vector(a, b), queued } => {
            let target = units.first().and_then(|u| vector(*u, &ability, index, a, b)).unwrap_or(Target::Vector(a, b));
            Command::Order { units, ability, index, target, queued }
        }
        Command::Press { player, slot, at } => match press(player, &slot, &at) {
            Ok((unit, ability, index, target)) => settled(Command::Order { units: vec![unit], ability, index, target, queued: false }),
            Err(_) => Command::Press { player, slot, at }, // refused when it is done
        },
        Command::Talent { player, talent, on } if !talent.contains(':') => {
            let talent = talent_of(player, &talent).unwrap_or(talent);
            Command::Talent { player, talent, on }
        }
        c => c,
    }
}
/// The target of an ability that is aimed with a vector, else none: its command gives a range for it (0xa92d50: the data's VectorRange, for this
/// unit). The client does the same before it sends the order (0x73f6b0): 0xa925e0 puts the drawn end into that range, and where nothing was
/// drawn it is the way the unit looks. All vectors of the replays are that long.
unsafe fn vector(tag: u32, ability: &str, index: u8, from: [f32; 2], to: [f32; 2]) -> Option<Target> {
    let named = if ability.contains(',') { command(ability) } else { None };
    let (ability, index) = named.as_ref().map_or((ability, index), |(a, k)| (a.as_str(), *k));
    let (what, Ok(u)) = (if ability.is_empty() { 0 } else { passing(native(ABILITY, &[text(ability), index as u64]) as u64) }, there(tag)) else { return None };
    if what == 0 { return None }
    // the game makes no order there: it is drawn nowhere either
    let order = thing(passing(native(ORDER_POINT, &[what, point(from)]) as u64));
    if order == 0 { return None }
    let order = order + 0x10;
    let mut range = [0i32; 2];
    call(Place::Rva(0xa92d50), &[range.as_mut_ptr() as u64, order, u]);
    if range[0] > range[1] || range == [0, 0] { return None }
    // where the unit is and how it stands, as the client makes it on its stack: +0 the tag, +8 the type, +0x10 the place, +0x1c the facing, +0x20 flags
    #[repr(align(16))] struct Stands([u8; 0x30]);
    let mut stands = Stands([0; 0x30]);
    let s = stands.0.as_mut_ptr() as u64;
    w64(s + 8, 0x10);
    call(Place::Rva(0x63d3c0), &[s + 0x10]);
    w32(s + 0x1c, 0x40000000);
    w16(s + 0x20, 0xf);
    call(Place::Rva(0x63ef50), &[s, u]);
    let high = |at: [f32; 2]| clicked(at).unwrap_or([at[0], at[1], 0.0]);
    let mut end = high(to).map(|x| fixed(x) as u32 as i32);
    call(Place::Rva(0xa925e0), &[end.as_mut_ptr() as u64, order, s, range.as_mut_ptr() as u64]);
    let held = r64(s + 8);
    if held >= 0x20 { // the type is let go
        let kind = held & !0x1f;
        w32(kind + 0x78, r32(kind + 0x78).wrapping_sub(0x100));
        if r32(kind + 0x78) == 0 { call(Place::Rva(0x16046d0), &[kind]); }
    }
    Some(Target::VectorPlace(high(from), end.map(|x| x as f32 / 4096.0)))
}
const NOT_TAKEN: i32 = i32::MIN; // beside the engine's results: the message is refused
/// The key of a slot of the hero's buttons (the data's CardLayouts: Ability1, Heroic, Trait, Mount, Hearth...), as the client's own keys: of those that
/// share the slot the one that is shown and can be used. The ability gets the first target it takes: none, each unit of `at` and then its place,
/// the hero himself.
unsafe fn press(player: u8, slot: &str, at: &[u32]) -> Result<(u32, String, u8, Target), String> {
    hero_of(player)?; // says why there is none
    let tag = fighter(player).ok_or("no hero")?;
    let own = tag as u64;
    let c = &own as *const u64 as u64;
    let kind = string(passing(native(UNIT_TYPE, &[c]) as u64) as u32);
    let list = "CardLayouts[0].LayoutButtons";
    let mut found: Option<(bool, String, String, u8, u64)> = None;
    for k in 0..native(COUNT, &[UNITS, text(&kind), text(list), ANY]) {
        let of = |name: &str| field(UNITS, &kind, &format!("{list}[{k}].{name}"));
        if of("Slot") != slot { continue }
        let named = of("AbilCmd");
        let Some((ability, index)) = command(&named) else { continue };
        let what = passing(native(ABILITY, &[text(&ability), index as u64]) as u64);
        let is = |state: u64| native(COMMAND_STATE, &[c, what, state]) as u8 != 0;
        if what == 0 || is(HIDDEN) { continue }
        if found.is_none() || !found.as_ref().unwrap().0 && !is(DISABLED) { found = Some((!is(DISABLED), of("Face"), ability, index, what)) }
    }
    let (enabled, face, ability, index, what) = found.ok_or_else(|| format!("{kind} has nothing to press at {slot}"))?;
    let u = there(tag)?;
    let aims = matches!(native(CLASS, &[ABILITIES, text(&ability)]), 9 | 11 | 15); // c_abilClassEffectTarget, MorphPlacement, RedirectTarget: a point or a unit
    let mut targets = if aims { Vec::new() } else { vec![Target::None] };
    for &other in at { there(other)?; let at = place_of(other); if let Some(drawn) = vector(tag, &ability, index, at, at) { targets.push(drawn) } else { targets.extend([Target::Unit(other), Target::Point(at)]) } }
    targets.push(Target::Unit(tag));
    let user = user_of(player);
    let tried: Vec<(Target, i32)> = targets.into_iter().map(|t| {
        let order = match t {
            Target::None => native(ORDER, &[what]) as u64,
            Target::Point(p) | Target::Place([p @ .., _]) => native(ORDER_POINT, &[what, point(p)]) as u64,
            Target::Vector(a, b) | Target::VectorPlace([a @ .., _], [b @ .., _]) => { let order = native(ORDER_POINT, &[what, point(a)]); native(ORDER_VECTOR, &[order as u64, point(b)]); order as u64 }
            Target::Unit(t) => native(ORDER_UNIT, &[what, &(t as u64) as *const u64 as u64]) as u64,
        };
        passing(order);
        #[repr(align(16))] struct Trial([u8; 0x80]);
        let mut trial = Trial([0; 0x80]);
        // a skill shot says yes to a unit too, only its message is refused then: the client sends the place next
        let taken = thing(order) != 0 && user.map_or(true, |user| message(trial.0.as_mut_ptr() as u64, order, user, player, false, false, t, 0));
        (t, if taken { verdict(u, order) } else { NOT_TAKEN })
    }).collect();
    let says = |v: i32| if v == NOT_TAKEN { "no such target" } else { RESULTS.get((v + 1) as usize).copied().unwrap_or("?") };
    let good = tried.iter().find(|t| t.1 == 0);
    if !live::INSIDE {
        let cost = |name: &str| field(ABILITIES, &ability, &format!("Cost[0].{name}"));
        println!("PRESS {} {player} {slot} {kind} {face} {ability},{index} enabled={enabled} target={} cooldown={}/{} charge={}/{} energy={}", super::LOOP,
            good.map_or(tried.iter().map(|t| says(t.1)).collect::<Vec<_>>().join("|"), |t| format!("{:?}", t.0).replace(' ', "")),
            cost("Cooldown.Link"), cost("Cooldown.TimeUse"), cost("Charge.Link"), cost("Charge.CountMax"), cost("Vital[Energy]"));
    }
    good.map(|t| (tag, ability, index, t.0)).ok_or_else(|| tried.iter().map(|t| says(t.1)).collect::<Vec<_>>().join(", "))
}
/// The message of an order, filled in at `m` (0x80 bytes); false: the engine does not take it (0x202aff0: the ability has no use for such a target).
unsafe fn message(m: u64, order: u64, user: u8, player: u8, right: bool, queued: bool, target: Target, group: u32) -> bool {
    std::ptr::write_bytes(m as *mut u8, 0, 0x80);
    w64(m, img(0x2657c78)); w32(m + 0x10, 0x3001b); w64(m + 0x18, img(0x2657ce0)); w8(m + 0x28, 0x10);
    call(Place::Rva(0x202adf0), &[thing(order) + 0x10, m]);
    w8(m + 0x29, user); w8(m + 0x2a, player); w32(m + 0x2c, super::LOOP); w32(m + 0x6c, SENT[user as usize] + 1);
    w32(m + 0x30, BY_A_PLAYER | match (right, queued) { (false, false) => 0, (false, true) => QUEUED, (true, false) => RIGHT_CLICK, (true, true) => QUEUED | 8 } | if matches!(target, Target::Vector(..) | Target::VectorPlace(..)) { DRAWN } else { 0 });
    if right { w8(m + 0x34, 0); w32(m + 0x36, 0); w8(m + 0x3a, 0) }
    if let Target::Place(at) | Target::VectorPlace(at, _) = target { w32(m + 0x48, fixed(at[2]) as u32) }
    if let Target::VectorPlace(_, to) = target { w32(m + 0x68, fixed(to[2]) as u32) }
    w8(m + 0x78, 1); w32(m + 0x7c, group);
    call(Place::Rva(0x202aff0), &[m]) as u8 != 0
}
/// A right click says that the button is down (0x80000 of RIGHT_CLICK). As long as it is, the engine gives the order anew every loop to the units
/// that do not have it any more (0x9d2070 -> 0xbf5d40), so a second click and the first would push each other out without end. The client tells
/// when the button goes up: SCommandManagerStateEvent, 0x30067, state 0, with the order's number (0x6d5660 makes it, 0xb606a0 takes it). In the
/// replays every right click has one, a loop or two later.
unsafe fn let_go(player: u8, user: u8, sequence: u32) {
    let m = call(Place::Rva(0x136f010), &[0x40]);
    call(Place::Rva(0x134dde0), &[m]);
    w32(m + 0x30, 0); w8(m + 0x34, 1); w32(m + 0x38, sequence);
    send(m, user, player);
}
/// The buttons this player of the recording holds down go up: from here on nobody hears where his mouse goes, and the engine would lead the hero
/// back to where it was last with every loop. The orders held for (0xb606a0 looks one up): 0x9d1cb0 has those of a user, a list of 16 bytes an
/// entry from +8, +0x10 of them, each with the order's number at +0x50 (0x2031c30).
pub unsafe fn buttons_up(player: u8) {
    let Some(user) = user_of(player) else { return };
    let all = call(Place::Rva(0x9d1cb0), &[user as u64]);
    if all == 0 { return }
    let held: Vec<u32> = (0..r64(all + 0x10)).map(|k| r64(r64(all + 8) + 16 * k)).filter(|one| *one != 0).map(|one| r32(one + 0x50)).collect();
    for sequence in held { let_go(player, user, sequence) }
}
/// SCmdUpdateTargetPointEvent, 0x30068: the button is still down and the mouse is here now (0x6d57e0 makes it, 0xb60520 takes it); the order goes there.
unsafe fn drawn_along(player: u8, user: u8, sequence: u32, at: [f32; 3]) {
    let m = call(Place::Rva(0x136f010), &[0x48]);
    call(Place::Rva(0x134dd40), &[m]);
    w8(m + 0x30, 1); w32(m + 0x34, sequence);
    for (k, x) in at.iter().enumerate() { w32(m + 0x38 + 4 * k as u64, fixed(*x) as u32) }
    send(m, user, player);
}
/// Into the list of what the clients say in the loop to come.
unsafe fn send(m: u64, user: u8, player: u8) {
    w8(m + 0x29, user); w8(m + 0x2a, player); w32(m + 0x2c, super::LOOP);
    call(Place::Rva(0x20e8f00), &[img(super::FRAME_OBJECT) + 0xbfdd8, m]);
}
/// How long a button counts as held when nothing is heard of it.
const HELD: u32 = 8;
/// The button of this player's last right click is still down, the mouse there; None: it is up. After a click whose button is up nothing happens.
unsafe fn held(player: u8, at: Option<[f32; 3]>) {
    let all: &mut Vec<(u32, Step)> = &mut *std::ptr::addr_of_mut!(LATER);
    if let (None, Some(at)) = (user_of(player), at) {
        // no person, no message: the order is given anew to where the pointer is
        let _ = order(&led(player).0, "", 0, Target::Place(at), false);
        return
    }
    let Some((when, Step::LetGo { user, sequence, .. })) = all.iter_mut().rev().find(|s| matches!(s.1, Step::LetGo { player: p, .. } if p == player)) else { return };
    let Some(at) = at else { *when = super::LOOP; return };
    *when = super::LOOP + HELD;
    drawn_along(player, *user, *sequence, at);
}
unsafe fn order(units: &[u32], ability: &str, index: u8, target: Target, queued: bool) -> Result<(), String> {
    if ability == super::aim::PING {
        let whose = r8(there(*units.first().ok_or("a sign of nobody")?)? + 0x44);
        let (at, unit) = match target { Target::Unit(tag) => { there(tag)?; (place_of(tag), tag) } Target::Point(at) | Target::Place([at @ .., _]) => (at, 0), _ => return Err("a sign has a place".into()) };
        return super::aim::ping(whose, at, unit, index, queued)
    }
    if ability == super::groups::CHOOSE { return super::groups::choose(units, index) }
    let named = if ability.contains(',') { Some(command(ability).ok_or_else(|| format!("there is no command {ability}"))?) } else { None };
    let (ability, index) = named.as_ref().map_or((ability, index), |(a, k)| (a.as_str(), *k));
    // the right click has no ability; `move` only lends its target
    let command = passing(native(ABILITY, &[text(if ability.is_empty() { "move" } else { ability }), index as u64]) as u64);
    if command == 0 { return Err(format!("there is no ability {ability}")) }
    let order = match target {
        Target::None => native(ORDER, &[command]),
        Target::Point(at) | Target::Place([at @ .., _]) => native(ORDER_POINT, &[command, point(at)]),
        Target::Vector(a, b) | Target::VectorPlace([a @ .., _], [b @ .., _]) => { let order = native(ORDER_POINT, &[command, point(a)]); native(ORDER_VECTOR, &[order as u64, point(b)]); order }
        Target::Unit(tag) => { there(tag)?; native(ORDER_UNIT, &[command, &(tag as u64) as *const u64 as u64]) }
    } as u64;
    passing(order); // its message takes a copy
    // none on a unit that is out of play (look.rs, `in_play`)
    if thing(order) == 0 { return Err("the game makes no order on this target now".into()) }
    let mut by: BTreeMap<u8, Vec<u32>> = BTreeMap::new();
    let mut why = None;
    for tag in units {
        let u = match there(*tag) { Ok(u) => u, Err(e) => { why = Some(e); continue } };
        let v = if ability.is_empty() { 0 } else { verdict(u, order) };
        if v == 0 { by.entry(r8(u + 0x44)).or_default().push(*tag) } else { why = Some(RESULTS.get((v + 1) as usize).map_or(format!("result {v}"), |s| s.to_string())) }
    }
    if by.is_empty() { return Err(why.unwrap_or("an order for nobody".into())) }
    for (player, tags) in by {
        let Some(user) = user_of(player) else {
            for tag in tags { if native(UNIT_ISSUE, &[&(tag as u64) as *const u64 as u64, order, queued as u64]) as u8 == 0 { why = Some("Error".into()) } }
            continue
        };
        let group = native(GROUP, &[]) as u64;
        for tag in tags { native(GROUP_ADD, &[group, &(tag as u64) as *const u64 as u64]); }
        w16(r64(img(HANDLES)) + 16 * (group & 0xffff) + 4, r16(r64(img(HANDLES)) + 16 * (group & 0xffff) + 4) + 1); // held by the message until the step is over
        let m = call(Place::Rva(0x136f010), &[0x80]);
        if !message(m, order, user, player, ability.is_empty(), queued, target, group as u32) { return Err("the engine does not take the order's message".into()) }
        SENT[user as usize] += 1;
        let list = img(super::FRAME_OBJECT) + 0xbfdd8;
        let last = r64(list);
        call(Place::Rva(0x20e8f00), &[list, m]);
        // the check with LIVE_MUTE: the number and the place in the list of the player's message that was taken out
        let taken: &mut Vec<(u32, u32)> = &mut *std::ptr::addr_of_mut!(TAKEN);
        let muted = taken.iter().position(|t| t.0 == super::LOOP);
        if ability.is_empty() && !queued && muted.is_none() { LATER.push((super::LOOP + 1, Step::LetGo { player, user, sequence: SENT[user as usize] })) }
        if let Some(k) = muted {
            w32(m + 0x6c, taken.remove(k).1);
            // to the front, and one more of the same loop behind the one before
            static mut PUT: (u32, u64) = (u32::MAX, 0);
            let before = std::mem::replace(&mut *std::ptr::addr_of_mut!(PUT), (super::LOOP, m + 8));
            let first = r64(m + 8);
            if last == 0 {
            } else if before.0 != super::LOOP { w64(m + 8, first & !1); w64(last, (m + 8) | 1); w64(list, last)
            } else if before.1 != last { w64(m + 8, r64(before.1)); w64(before.1, m + 8); w64(last, first); w64(list, last) }
        }
    }
    why.map_or(Ok(()), Err)
}

/// Goes up with every command: what is told of the units is old then, also while the match stands.
pub static mut ACTED: u32 = 0;
/// The height of the ground at these places of the world.
pub unsafe fn heights(places: &[[f32; 2]]) -> Vec<f32> {
    const GROUND: u64 = 2; // c_heightMapGround
    quietly(|| places.iter().map(|at| native(WORLD_HEIGHT, &[GROUND, point(*at)]) as i32 as f32 / 4096.0).collect())
}
/// For trials alone: functions of the game's scripts called one after another, "0x209d0d0 r:90,70,100,90 i:1 b:1 ; 0x209d570". One by its
/// place in the program or by its name in the script's libraries. What it takes: s: a text, p: a point, r: a region from its left and bottom
/// to its right and top, c: a round one (x, y, radius), f: a fixed number, i: a whole one, b: 0 or 1, = what the one before gave,
/// =3 what the third one gave, &3 the same where a unit is asked for.
/// `>` stands before one whose result is a text. "@3 28 4": four whole numbers in memory, 0x28 after what the third one gave.
pub unsafe fn probe(line: &str) -> Vec<String> {
    let mut all: Vec<u64> = Vec::new();
    line.split(';').map(str::trim).filter(|one| !one.is_empty()).map(|one| {
        let mut words = one.split_whitespace();
        let (mut name, mut is_text) = (words.next().unwrap_or(""), false);
        if let Some(which) = name.strip_prefix('@') {
            let from = which.parse::<usize>().ok().and_then(|k| all.get(k.wrapping_sub(1))).copied().unwrap_or(0);
            let far = words.next().and_then(|w| u64::from_str_radix(w, 16).ok()).unwrap_or(0);
            let many = words.next().and_then(|w| w.parse::<u64>().ok()).unwrap_or(1);
            all.push(0);
            return if from == 0 { "no: nothing there".into() } else { (0..many).map(|k| (r32(from + far + 4 * k) as i32).to_string()).collect::<Vec<_>>().join(",") };
        }
        if name == ">" { (name, is_text) = (words.next().unwrap_or(""), true) }
        let taken: Result<Vec<u64>, String> = words.map(|word| {
            if let Some(which) = word.strip_prefix(['=', '&']) {
                let which = which.parse().unwrap_or(all.len());
                let gave = *all.get(which.wrapping_sub(1)).ok_or_else(|| format!("{word}?"))?;
                return Ok(if word.starts_with('&') { Box::leak(Box::new(gave)) as *const u64 as u64 } else { gave as u32 as u64 })
            }
            let (kind, value) = word.split_once(':').ok_or_else(|| format!("{word}?"))?;
            let n: Vec<f32> = value.split(',').filter_map(|x| x.parse().ok()).collect();
            Ok(match (kind, n.as_slice()) {
                ("s", _) => text(&value.replace('~', " ")),
                ("p", [x, y]) => point([*x, *y]),
                ("r", [left, bottom, right, top]) => native(0x20d1d50, &[fixed(*left), fixed(*bottom), fixed(*right), fixed(*top)]) as u64,
                ("c", [x, y, radius]) => native(0x20cfdf0, &[point([*x, *y]), fixed(*radius)]) as u64,
                ("f", [x]) => fixed(*x),
                ("i" | "b", _) => value.parse::<i64>().map_err(|e| e.to_string())? as u32 as u64,
                _ => return Err(format!("{word}?")),
            })
        }).collect();
        let gave = taken.and_then(|args| match name.strip_prefix("0x") {
            Some(place) => u32::from_str_radix(place, 16).map(|rva| call(Place::Rva(rva), &args)).map_err(|e| e.to_string()),
            None => script(name, &args).map(|x| x as u64),
        });
        all.push(*gave.as_ref().unwrap_or(&0));
        match gave {
            Ok(x) => { if is_text { string(x as u32) } else { format!("{}", x as i32) } }
            Err(e) => format!("no: {e}"),
        }
    }).collect()
}
/// The strings and points a command makes are given back with it: a training sends hundreds of commands a round, and after half an hour the table was full.
pub unsafe fn act(c: Command) -> Result<(), String> { given_back(|| acts(c)) }
unsafe fn acts(c: Command) -> Result<(), String> {
    ACTED = ACTED.wrapping_add(1);
    use Command::*;
    let cell = |tag: &u64| tag as *const u64 as u64;
    match c {
        Hero { player, hero, at, level, talents } => {
            if !(1..=10).contains(&player) { return Err(format!("a hero belongs to a player from 1 to 10, not to {player}")) }
            let kind = passing(native(FIELD, &[HEROES, text(&hero), text("Unit"), ANY]) as u64);
            if native(ENTRY, &[UNITS, kind]) as u8 == 0 { return Err(format!("the game's data has no hero {hero}")) } // the script would keep the old one
            spawn(player, hero, at, level, talents)?;
        }
        Unit { kind, player, at } => {
            let kind_text = text(&kind);
            if native(ENTRY, &[UNITS, kind_text]) as u8 == 0 { return Err(format!("the game's data has no unit {kind}")) }
            native(UNIT_CREATE, &[1, kind_text, 2, player as u64, point(at), fixed(270.0), cell(&0)]); // 2: wherever it is
            let tag = native(UNIT_LAST, &[]);
            there(tag).map_err(|_| format!("{kind} was not made"))?;
            live::placed(tag);
            enlist(tag, &kind, player, at)?;
        }
        Look { player, skin, mount } => {
            if !(1..=10).contains(&player) { return Err(format!("a hero belongs to a player from 1 to 10, not to {player}")) }
            (*std::ptr::addr_of_mut!(WORN))[player as usize] = Some((skin, mount));
        }
        Decor { id, kind, variation, at, facing, scale, height } => given_back(|| decor(id, &kind, variation, at, facing, scale, height))?,
        Asks { what, with } => {
            if !what.starts_with("TankField_") { return Err(format!("{what} is not the map's own")) }
            let mut words = Vec::new();
            for word in &with { words.push(match word { live::Word::Whole(x) => *x as u32 as u64, live::Word::Part(x) => fixed(*x), live::Word::Name(x) => text(x), live::Word::Unit(tag) => { there(*tag)?; *tag as u64 } }) }
            script(&what, &words)?;
        }
        Undecor(id) => given_back(|| undecor(id)),
        Light(light) => {
            const LIGHTS: u64 = 45; // c_gameCatalogLight
            if !light.is_empty() && native(ENTRY, &[LIGHTS, text(&light)]) as u8 == 0 { return Err(format!("the game's data has no light {light}")) }
            script("TankField_Light", &[text(&light)])?;
        }
        Camp { number, kinds, at, facing, first, again, capture, radius, leash, flag, posts } => {
            let ([number, guards, mercs], facing) = ([number, kinds[0], kinds[1]].map(u64::from), fixed(facing));
            script("TankField_CampFlag", &[fixed(flag[0]), fixed(flag[1]), facing])?;
            for (k, post) in posts.iter().enumerate() {
                script("TankField_CampPost", &[number, k as u64 + 1, fixed(post[0]), fixed(post[1]), facing])?;
            }
            script("TankField_Camp", &[number, guards, mercs, fixed(at[0]), fixed(at[1]), facing, fixed(leash), fixed(first), fixed(again), fixed(radius), fixed(capture)])?;
        }
        Remove(tag) => { there(tag)?; native(UNIT_REMOVE, &[cell(&(tag as u64))]); }
        Lead { units, to } => {
            // one that has fallen meanwhile is no reason to leave the others
            let gone: Vec<String> = units.iter().filter_map(|tag| given_back(|| lead(*tag, to)).err()).collect();
            if !units.is_empty() && gone.len() == units.len() { return Err(gone.join("; ")) }
        }
        Unhook(tag) => { there(tag)?; script("libAIAI_gf_MinionAIUnhookUnitFromMinionAI", &[tag as u64])?; }
        Clear => {
            given_back(|| (*std::ptr::addr_of!(DECOR)).iter().for_each(|id| undecor(*id)));
            for tag in tags() { if there(tag).is_ok() { native(UNIT_REMOVE, &[cell(&(tag as u64))]); } }
        }
        Move { unit, at, facing } => {
            there(unit)?;
            native(UNIT_POSITION, &[cell(&(unit as u64)), point(at), 0]);
            native(UNIT_FACING, &[cell(&(unit as u64)), fixed(facing), 0]);
        }
        Owner { unit, player } => { there(unit)?; native(UNIT_OWNER, &[cell(&(unit as u64)), player as u64, 1]); }
        Vitals { unit, life, energy } => {
            there(unit)?;
            native(UNIT_PROPERTY, &[cell(&(unit as u64)), LIFE, fixed(life)]);
            native(UNIT_PROPERTY, &[cell(&(unit as u64)), ENERGY, fixed(energy)]);
        }
        Level { player, level } => {
            let hero = hero_of(player)? as u64;
            if !(1..=30).contains(&level) { return Err(format!("levels go from 1 to 30, not {level}")) } // libCore_gv_bALMaxLevel
            let (now, then) = (native(UNIT_PROPERTY_IS, &[cell(&hero), XP, 1]) as i32, script("libCore_gf_GetTotalXPForLevel", &[level as u64])? as i32);
            if then > now { script("libGame_gf_GrantXPToPlayer", &[(then - now) as u64, player as u64, 0])?; }
            else if then < now { // the script only knows how to go up: the hero is made again, with the talents this level has
                let name = hero_name(player)?;
                let place = passing(native(UNIT_PLACE, &[cell(&hero)]) as u64);
                let at = [native(POINT_X, &[place]) as i32 as f32 / 4096.0, native(POINT_Y, &[place]) as i32 as f32 / 4096.0];
                let talents = tree(&name).into_iter().filter(|(t, tier, _)| native(HAS_TALENT, &[player as u64, text(t)]) as u8 != 0
                    && field(HEROES, &name, &format!("TalentTierArray[{}].Level", tier - 1)).parse::<u8>().is_ok_and(|l| l <= level)).map(|(_, tier, button)| format!("{tier}:{button}")).collect();
                spawn(player, name, at, level, talents)?;
            }
        }
        Talent { player, talent, on } => {
            hero_of(player)?;
            let (tier, button) = tier_and_button(&talent)?;
            script("libSprt_gf_DEBUGTalentsRespec", &[player as u64, tier])?; // one of a tier at most: the other goes first
            if on { script("libGame_gf_TalentsChooseTalentForPlayer", &[tier, button, player as u64])?; }
        }
        Stacks { player, quest, count } => {
            let hero = hero_of(player)? as u64;
            if quest.is_empty() {
                // The game's function takes the player's selected units. For the length of the call these are the hero alone; then the selection is as it was.
                let (u, selected) = (there(hero as u32)?, selection(player));
                let was = std::ptr::read_unaligned(selected as *const [u8; 0x1a4]);
                std::ptr::write_bytes(selected as *mut u8, 0, 0x1a4);
                select(selected, u);
                let done = script("libSprt_gf_DEBUGIncrementAllQuests", &[player as u64, count as u32 as u64]);
                std::ptr::write_unaligned(selected as *mut [u8; 0x1a4], was);
                done?;
            } else {
                let token = field(BEHAVIORS, &quest, "TokenId");
                if token.is_empty() { return Err(format!("{quest} counts nothing")) }
                native(UNIT_SET_TOKENS, &[cell(&hero), text(&token), fixed(count as f32), cell(&hero)]);
            }
        }
        Ai { player, on, difficulty } => {
            if on { hero_of(player)?; } // off: also for the hero to come
            LATER.retain(|s| !matches!(s.1, Step::NoAi { player: p } if p == player));
            // as Try Mode 2.0 does it (GetSetAIDiffiiculty): the difficulty counts from the moment the AI is switched on
            script("libAIAI_gf_HeroAIDisableAIForPlayer", &[player as u64])?;
            script("libAIAI_gf_HeroAISetAIDifficultyLevel", &[player as u64, difficulty.min(ELITE) as u64])?;
            if on || (*std::ptr::addr_of!(MARKS)).iter().any(|(p, n)| *p == player && n == MASTERS) { set_mark(player, MASTERS, on && difficulty >= MASTER)?; }
            if on { no_person(player); script("libAIAI_gf_HeroAIEnableAIForPlayer", &[player as u64])?; } else { LATER.push((super::LOOP + 1, Step::NoAi { player })) }
        }
        Mark { player, name, on } => set_mark(player, &name, on)?,
        Behave { player, how } => given_back(|| hands::drill::behave(player, &how))?,
        Buff { unit, name, by, count, lasts } => conditions::buff(unit, &name, by, count, lasts)?,
        Strike { unit, effect, by } => conditions::strike(unit, &effect, by)?,
        Cooldown { unit, link, left } => conditions::cooldown(unit, &link, left)?,
        Charge { unit, link, used, left } => conditions::charge(unit, &link, used, left)?,
        Slot { player, slot, left, charges } => given_back(|| hands::drill::set_slot(player, &slot, left, charges))?,
        LifePercent { player, percent } => {
            if !(1..=10).contains(&player) || !(0.0..=100.0).contains(&percent) {
                return Err("lifepercent expects player 1..10 and percent 0..100".into());
            }
            let hero = hero_of(player)? as u64;
            native(UNIT_PROPERTY, &[cell(&hero), LIFE_PART, fixed(percent)]);
        }
        Refresh { player } => {
            let hero = hero_of(player)? as u64;
            script("libGame_gf_HeroRefreshCooldowns", &[player as u64, 1])?;
            for part in [LIFE_PART, ENERGY_PART] { native(UNIT_PROPERTY, &[cell(&hero), part, fixed(100.0)]); }
        }
        // the game's own switch only starts the cycle once more: it is stopped first
        Waves(on) => for go in [false, true] { if !go || on { script("libGame_gf_MinionStartStopMinionSpawnCycle", &[go as u64])?; } },
        Seed(seed) => { native(GAME_SET_SEED, &[seed as u64]); }
        Experience(player) => {
            let hero = hero_of(player)? as u64;
            let is = |what: u64| native(UNIT_PROPERTY_IS, &[cell(&hero), what, 1]) as i32 / 4096;
            live::say(live::Event::Experience { player, level: is(LEVEL), xp: is(XP), at: super::LOOP });
        }
        Press { player, slot, at } => return Err(press(player, &slot, &at).map_or_else(|e| format!("{slot}: {e}"), |_| format!("{slot}: not pressed"))),
        Held { player, at } => held(player, at),
        Jump(unit) => {
            there(unit)?;
            let is = |what: u64| native(UNIT_PROPERTY_IS, &[cell(&(unit as u64)), what, 1]) as i32;
            let leaps = LATER.iter().any(|s| matches!(s.1, Step::Leaps { unit: u, .. } if u == unit));
            if !leaps && native(UNIT_ALIVE, &[cell(&(unit as u64))]) as u8 != 0 && is(SPEED_NOW) > 0 { go_on(Step::Leaps { unit, from: is(HEIGHT), gone: 1 })? }
        }
        Run { unit, on } => {
            let runs = LATER.iter().position(|s| matches!(s.1, Step::Runs { unit: u, .. } if u == unit));
            match (on, runs) {
                (true, None) => {
                    // 0x996fe0 keeps the speed at +0x108 and says in bit 2 of +0x40 that it is the unit's own
                    let own = r8(there(unit)? + 0x40) & 4 != 0;
                    let base = native(UNIT_PROPERTY_IS, &[cell(&(unit as u64)), BASE_SPEED, 1]) as i32;
                    native(UNIT_PROPERTY, &[cell(&(unit as u64)), BASE_SPEED, (base as f32 * RUNS_FASTER) as i32 as u32 as u64]);
                    LATER.push((super::LOOP + 1, Step::Runs { unit, base, own }));
                }
                (false, Some(k)) => if let (_, Step::Runs { base, own, .. }) = LATER.remove(k) {
                    let u = there(unit)?;
                    native(UNIT_PROPERTY, &[cell(&(unit as u64)), BASE_SPEED, base as u32 as u64]);
                    if !own { w8(u + 0x40, r8(u + 0x40) & !4) } // its type's again: another shape has another speed
                }
                _ => {}
            }
        }
        Animate { unit, name } => {
            there(unit)?;
            // nobody dances in the saddle; who does not ride has no such order to give
            if super::anim::needs_the_ground(&name) { let _ = order(&[unit], "Dismount", 0, Target::None, false); }
            super::anim::animate(unit, &name)?
        }
        Order { units, ability, index, target, queued } => { units.iter().for_each(|u| super::anim::ordered(*u)); return order(&units, &ability, index, target, queued) }
        c => return Err(format!("not written yet: {c:?}")),
    }
    Ok(())
}

/// A command as far as it is this player's: with the units that are his. None: nothing is left of it.
pub unsafe fn his(by: u8, c: Command) -> Option<Command> {
    use Command::*;
    let is = |tag: u32| there(tag).is_ok_and(|u| r8(u + 0x44) == by);
    match c {
        Order { mut units, ability, index, target, queued } => { units.retain(|u| is(*u)); (!units.is_empty()).then_some(Order { units, ability, index, target, queued }) }
        Jump(unit) | Run { unit, .. } | Animate { unit, .. } => is(unit).then_some(c),
        Held { player, .. } | Talent { player, .. } => (player == by).then_some(c),
        _ => None,
    }
}

/// The units as they stand, as the commands that make them; in `Move` and `Vitals` 0 is the one made last. Heroes with level, talents and what
/// their quests have counted, their cooldowns, spent charges and behaviors with an end (conditions.rs). Not there: missiles, orders, the behaviors of
/// the others (a camp's sleep, a gate's state), the AI.
pub unsafe fn arena() -> Vec<Command> {
    use Command::*;
    let mut all = Vec::new();
    let heroes: Vec<(u8, u32)> = (1..=10).filter_map(|p| Some((p, hero_of(p).ok()?))).collect();
    let mut units = tags();
    units.reverse(); // the game's list has the newest first
    units.sort_by_key(|t| !heroes.iter().any(|h| h.1 == *t)); // the heroes first: their making takes the player's old units away
    for tag in units {
        let Ok(u) = there(tag) else { continue };
        let own = tag as u64;
        let c = &own as *const u64 as u64;
        if native(UNIT_ALIVE, &[c]) as u8 == 0 { continue }
        let kind = string(passing(native(UNIT_TYPE, &[c]) as u64) as u32);
        let is = |flag: u64| native(TYPE_FLAG, &[text(&kind), flag]) as u8 != 0;
        let real = |property: u64| native(UNIT_PROPERTY_IS, &[c, property, 1]) as i32 as f32 / 4096.0;
        let place = passing(native(UNIT_PLACE, &[c]) as u64);
        let at = [POINT_X, POINT_Y].map(|f| native(f, &[place]) as i32 as f32 / 4096.0);
        let player = r8(u + 0x44);
        if let Some((player, _)) = heroes.iter().find(|h| h.1 == tag) {
            let Ok(hero) = hero_name(*player) else { continue };
            let talents = tree(&hero).into_iter().filter(|(t, ..)| native(HAS_TALENT, &[*player as u64, text(t)]) as u8 != 0).map(|(_, tier, button)| format!("{tier}:{button}")).collect();
            if let Ok((skin, mount)) = worn(*player) { all.push(Look { player: *player, skin, mount }) }
            all.push(Hero { player: *player, hero, at, level: real(LEVEL) as u8, talents });
            for k in 1..=native(BEHAVIORS_OF, &[c]) as u64 {
                let quest = string(native(BEHAVIOR_OF, &[c, k]));
                let token = field(BEHAVIORS, &quest, "TokenId");
                let count = if token.is_empty() { 0 } else { native(UNIT_TOKENS, &[c, text(&token)]) as i32 / 4096 };
                if count > 0 { all.push(Stacks { player: *player, quest, count }) }
            }
        } else if is(MISSILE) || is(HERO) { continue } else { all.push(Unit { kind, player, at }) } // the other units of a hero come with it
        all.push(Move { unit: 0, at, facing: native(UNIT_FACING_IS, &[c]) as i32 as f32 / 4096.0 });
        all.push(Vitals { unit: 0, life: real(LIFE), energy: real(ENERGY) });
        if heroes.iter().any(|h| h.1 == tag) { all.extend(conditions::of(tag)) }
    }
    all
}

/// A client numbers its orders one after another (+0x6c). Who takes a player of the recording over goes on from his last number: an order with a
/// smaller one does nothing as long as the hero has an attack that was ordered with a greater.
unsafe fn numbers(list: u64) {
    let mut node = r64(r64(list)) & !1;
    while node & 1 == 0 && node != 0 {
        let m = node - 8;
        if r32(m + 0x10) == 0x3001b { let sent = &mut SENT[(r8(m + 0x29) & 15) as usize]; *sent = r32(m + 0x6c).max(*sent) }
        node = r64(node);
    }
}
static mut TAKEN: Vec<(u32, u32)> = Vec::new();
/// To check orders against the game's own: LIVE_HEAR=PLAYER:FILE writes a player's (0: everybody's) orders of the replay as lines of a journal,
/// LIVE_MUTE=PLAYER takes them out of the replay (number 0 makes the message void), so that the journal can give them instead.
pub unsafe fn heard(list: u64) {
    let of = |name: &str| std::env::var(name).ok();
    static mut SET: Option<(Option<(u8, String)>, Option<u8>)> = None;
    let set: &mut Option<(Option<(u8, String)>, Option<u8>)> = &mut *std::ptr::addr_of_mut!(SET);
    let (hear, mute) = set.get_or_insert_with(|| (of("LIVE_HEAR").and_then(|v| v.split_once(':').and_then(|(p, f)| Some((p.parse().ok()?, f.into())))), of("LIVE_MUTE").and_then(|v| v.parse().ok())));
    if r64(list) == 0 { return }
    numbers(list);
    if hear.is_none() && mute.is_none() { return }
    let client = img(super::FRAME_OBJECT);
    let mut node = r64(r64(list)) & !1;
    loop {
        let m = node - 8;
        if r32(m + 0x10) == 0x3001b {
            let player = call(Place::Address(r64(r64(client) + 0x110)), &[client, r8(m + 0x29) as u64]) as u8;
            if let Some((p, file)) = hear { if *p == player || *p == 0 {
                let ability = if r8(m + 0x34) == 0 { String::new() } else { name_of(0, r16(m + 0x36)) };
                let target = match r32(m + 0x3c) { 1 if r8(m + 0x5c) != 0 => Target::VectorPlace([0x40, 0x44, 0x48].map(|k| r32(m + k) as i32 as f32 / 4096.0), [0x60, 0x64, 0x68].map(|k| r32(m + k) as i32 as f32 / 4096.0)), 1 => Target::Point([r32(m + 0x40) as f32 / 4096.0, r32(m + 0x44) as f32 / 4096.0]), 2 => Target::Unit(r32(m + 0x44)), _ => Target::None };
                let c = Command::Order { units: vec![hero_cell(player).map_or(0, |c| r32(c))], ability, index: r8(m + 0x38), target, queued: r32(m + 0x30) & 2 != 0 };
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) { let _ = writeln!(f, "@{} {}", r32(m + 0x2c), live::line(&c)); }
                if r8(m + 0x39) != 0 || r8(m + 0x70) != 0 { println!("the order of loop {} has more than an Order says: {:x} {:x}", r32(m + 0x2c), r8(m + 0x39), r8(m + 0x70)) }
            } }
            if *mute == Some(player) { TAKEN.push((r32(m + 0x2c), r32(m + 0x6c))); w32(m + 0x6c, 0) }
        }
        let next = r64(node);
        if next & 1 != 0 || next == 0 { break }
        node = next;
    }
}
unsafe fn names(catalog: u64) -> Vec<String> {
    let catalog = r64(r64(img(0x3388b18)) + 8 * (catalog + 1));
    (0..r32(catalog + 0x90) as u64).map(|k| r64(r64(catalog + 0xa0) + 8 * k)).filter(|l| *l != 0)
        .map(|l| String::from_utf8_lossy(std::slice::from_raw_parts(r64(l + 8) as *const u8, r32(l + 0x10) as usize)).into_owned()).collect()
}
/// The entry of a catalog of the game's data (galaxy: c_gameCatalog...) with this link.
unsafe fn name_of(catalog: u64, link: u16) -> String {
    let catalog = r64(r64(img(0x3388b18)) + 8 * (catalog + 1));
    (0..r32(catalog + 0x90) as u64).map(|k| r64(r64(catalog + 0xa0) + 8 * k)).find(|l| r16(l + 0x40) == link)
        .map_or(String::new(), |l| String::from_utf8_lossy(std::slice::from_raw_parts(r64(l + 8) as *const u8, r32(l + 0x10) as usize)).into_owned())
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
