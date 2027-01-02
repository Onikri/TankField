//! The effect run `0xb2f150` (Base98785): what every effect goes through before its class's own execute function -
//! the effect for the caster's player, the nesting guard, the validators, `Chance`, the caster's effect history and
//! the execute call between the actor hooks. The engine below stays behind [`EffectRunHost`].
//!
//! [сессия sim-host, 2026-12-03] Sources:
//! - machine code of `0xb2f150`, `0xb2e8a0` (guard), `0x201f7b0` (effect of a player), `0x201f580` / `0x5e54b0`
//!   (class id of an effect: record `+0x60` -> `+0x24`), `0xb2e880` / `0xb26ec0` (per-class functions)
//!   (`decomp/scripts/dis_func.py`);
//! - the per-class table `0x36de930` (72 bytes per class: `+0` validate, `+8` execute; filled by `0xb2bf50`) and the
//!   class names: the catalog's class objects in the memory of snapshot_07 (name at `+8`, class id `+0x24`,
//!   registration index `+0x28`), [`EFFECT_CLASSES`];
//! - `Chance` is the field at `+0` of the per-player block (`decomp/scripts/catalog_schema.py`, class `CEffect`);
//!   the text ids `GameDebug/InvalidEffect` (`0x26e8cc0`), `GameDebug/DataOverflow` (`0x26aaee8`), `CasterUnit`
//!   (`0x26ca218`) are the ones the code passes;
//! - checked call by call on all 569 runs of loops 8016-8025 of snapshot_07 (`snapshot_host.py --trace-step
//!   8016:8025 --trace-region b2f000:b30000`, `decomp/scripts/effect_fixture.py`, sample
//!   `testdata/effect_runs_98785_snapshot07.txt`).
//!
//! What the trace shows: no run rolled `Chance` (every effect run had 1.0), so the RNG drawn by effects comes from
//! the classes' execute functions: `CEffectApplyBehavior` 51 of 51 runs, `CEffectCreatePersistent` 15 of 15,
//! `CEffectLaunchMissile` 5 of 5 (and the unit grid), `CEffectCreateUnit` 2 of 2 (and the grid), and the children of
//! `CEffectSet` / `CEffectEnumArea` / `CEffectSwitch` (runs nested through this function, up to depth 4 in the window).

use crate::random::{EngineRandom, RandomTable};

/// A call as the trace sees it: (return address, target), image RVAs.
pub type Call = (u32, u32);

/// Effect catalog classes by class id (`record + 0x60` -> `+0x24`), read from the class objects in memory.
/// Ids 1 and 2 are the abstract bases; the per-class table has functions for 3..=42.
pub const EFFECT_CLASSES: [(u32, &str); 42] = [
    (1, "CEffectResponse"),
    (2, "CEffectModifiable"),
    (3, "CEffectAbortMissile"),
    (4, "CEffectAbortChannelOrders"),
    (5, "CEffectAddTrackedUnit"),
    (6, "CEffectClearTrackedUnits"),
    (7, "CEffectRemoveTrackedUnit"),
    (8, "CEffectApplyBehavior"),
    (9, "CEffectApplyForce"),
    (10, "CEffectApplyKinetic"),
    (11, "CEffectCancelOrder"),
    (12, "CEffectCreateHealer"),
    (13, "CEffectCreatePersistent"),
    (14, "CEffectCreateUnit"),
    (15, "CEffectDamage"),
    (16, "CEffectDestroyHealer"),
    (17, "CEffectDestroyPersistent"),
    (18, "CEffectEnumArea"),
    (19, "CEffectEnumTrackedUnits"),
    (20, "CEffectEnumMagazine"),
    (21, "CEffectEnumTransport"),
    (22, "CEffectIssueOrder"),
    (23, "CEffectLaunchMissile"),
    (24, "CEffectLaunchMissileAdvanced"),
    (25, "CEffectModifyBehaviorBuffDuration"),
    (26, "CEffectModifyPlayer"),
    (27, "CEffectModifyCatalogNumeric"),
    (28, "CEffectModifyUnit"),
    (29, "CEffectRedirectMissile"),
    (30, "CEffectReleaseMagazine"),
    (31, "CEffectRemoveBehavior"),
    (32, "CEffectRemoveKinetic"),
    (33, "CEffectReturnMagazine"),
    (34, "CEffectSet"),
    (35, "CEffectSwitch"),
    (36, "CEffectTeleport"),
    (37, "CEffectTransferBehavior"),
    (38, "CEffectUseCalldown"),
    (39, "CEffectUseMagazine"),
    (40, "CEffectModifyTokenCount"),
    (41, "CEffectApplyOffset"),
    (42, "CEffectCancelTargeting"),
];

pub fn effect_class_name(id: u32) -> Option<&'static str> {
    EFFECT_CLASSES.iter().find(|c| c.0 == id).map(|c| c.1)
}

/// `CEffectCreatePersistent`: its runs skip the actor hooks (`0x5e54b0(effect) == 0xd` at `0xb2f95c`).
pub const CLASS_CREATE_PERSISTENT: u32 = 13;

/// `Chance` 1.0 (CFixed): no roll.
pub const CHANCE_ALWAYS: i32 = 0x1000;
/// Engine stream of the `Chance` roll (`0xb61e60(7)` at `0xb2f5f3`).
pub const CHANCE_STREAM: usize = 7;

/// `Chance` (`[[record + 0x70] + player * 8] + 0`): `<= 0` never runs; [`CHANCE_ALWAYS`] always runs; otherwise
/// one draw `r` of [`CHANCE_STREAM`] and the run goes on when `(r & 0xfff) < chance`.
pub fn chance_passes(chance: i32, roll: impl FnOnce() -> u32) -> bool {
    match chance {
        c if c <= 0 => false,
        CHANCE_ALWAYS => true,
        c => ((roll() & 0xfff) as i32) < c,
    }
}

/// One draw of the `Chance` stream, for a host on the engine's streams (`0x1f1cf40`).
pub fn chance_roll(streams: &mut [EngineRandom], table: &RandomTable) -> u32 {
    streams[CHANCE_STREAM].next(table)
}

/// Numeric Compare operators used by Galaxy catalog validators.
pub fn compare_validator<T: PartialOrd>(actual: T, expected: T, operation: &str) -> Option<bool> {
    Some(match operation.to_ascii_uppercase().as_str() {
        "EQ" => actual == expected,
        "NE" => actual != expected,
        "LT" => actual < expected,
        "LE" => actual <= expected,
        "GT" => actual > expected,
        "GE" => actual >= expected,
        _ => return None,
    })
}

/// The nesting guard `0x36df5a0` (set up at the first run: bit 0 of `[0x36df668]`), updated by `0xb2e8a0` and by
/// `0xb2f150` itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectGuard {
    /// `+0`: runs allowed in one outermost run (1000), `+4`: nesting allowed (20).
    pub total_limit: u32,
    pub depth_limit: u32,
    /// `+8`: runs since the outermost run started, `+0xc`: current nesting.
    pub total: u32,
    pub depth: u32,
    /// `+0x10`: cleared when a limit is crossed (until the outermost run ends).
    pub open: bool,
    /// `+0x18` count, `+0x20` slots: the effects being run (pushed while fewer than [`GUARD_SLOTS`]).
    pub stack: Vec<u64>,
}

pub const GUARD_SLOTS: usize = 0x15;

impl Default for EffectGuard {
    fn default() -> Self {
        Self { total_limit: 1000, depth_limit: 20, total: 0, depth: 0, open: true, stack: Vec::new() }
    }
}

impl EffectGuard {
    fn within(&self) -> bool {
        self.open && self.total <= self.total_limit && self.depth <= self.depth_limit
    }

    /// `0xb2e8a0` + the push at `0xb2f46d`: counts the run; returns (the run may go on, this run crossed a limit:
    /// `GameDebug/DataOverflow` is shown once, `0x2f7bf0`.. with the effect's id).
    pub fn enter(&mut self, effect: u64) -> (bool, bool) {
        let was = self.within();
        self.total = self.total.wrapping_add(1);
        self.depth = self.depth.wrapping_add(1);
        let crossed = was && !self.within();
        if crossed {
            self.open = false;
        }
        if self.stack.len() < GUARD_SLOTS {
            self.stack.push(effect);
        }
        (self.within(), crossed)
    }

    /// End of a run (`0xb2f5ac` / `0xb2fa0b`): pop, nesting - 1; the outermost run's end resets the count and
    /// reopens.
    pub fn leave(&mut self) {
        self.stack.pop();
        self.depth = self.depth.wrapping_sub(1);
        if self.depth == 0 {
            self.total = 0;
            self.open = true;
        }
    }
}

/// The caster's effect history (map at `[instance + 0x50] + 8`, nodes of `0x634690`: key `+0`, time `+0x10`,
/// count `+0x18`): how many times the caster ran an effect at the current time `[0x2f35c30]`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffectHistory {
    pub entries: std::collections::BTreeMap<u32, (u32, u32)>,
}

impl EffectHistory {
    /// `0xb2f6d3..0xb2f849`: the node of `key` at time `now` gives the count so far (none or another time: 0);
    /// the node is replaced by (now, count + 1). An empty key (`0x634720`) counts 1 and stores nothing.
    pub fn record(&mut self, key: Option<u32>, now: u32) -> u32 {
        let Some(key) = key else { return 1 };
        let before = match self.entries.get(&key) {
            Some(&(time, count)) if time == now => count,
            _ => 0,
        };
        let count = before.wrapping_add(1);
        self.entries.insert(key, (now, count));
        count
    }
}

/// The result `0xb2f150` writes to `rcx`: code `+0`, and `+8`, `+0x10`, `+0x18` (`0`, `[0x3364ad0]`, `0` unless a
/// validator gave its own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectResult {
    pub code: u32,
    pub detail: Option<[u64; 3]>,
}

impl EffectResult {
    pub const fn plain(code: u32) -> Self {
        Self { code, detail: None }
    }
}

/// How a run went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunPath {
    /// `[effect] == 0`: code 0.
    NoEffect,
    /// `[instance] & ~1 == 0`: code 1.
    NoInstance,
    /// `0x201f7b0` gave no effect for the player: `GameDebug/InvalidEffect`, code 1.
    InvalidEffect,
    /// The guard refused (a limit crossed in this outermost run): code 1.
    Overflow,
    /// `Chance <= 0`, or the class has no validate function: code 1.
    NotAllowed,
    /// A validator refused: its result.
    Rejected,
    /// `Chance` rolled and missed: code 0.
    ChanceMissed,
    /// The class has no execute function (after `0xb2ecd0`): code 1 (`jmp 0xb2f60f` writes the other words only).
    NoExecute,
    /// The class's execute function ran: code 0.
    Executed,
}

/// What the run asks of the engine. Calls are named by the address of the code they stand for.
pub trait EffectRunHost {
    /// The effect for the caster's player (`0x201f7b0`, a counted reference with the player in its low 5 bits).
    type Record;
    /// The copy of the instance the run works on (`0xa24540`).
    type Context;
    /// `0x63f900([instance + 0x50] + 0x238)`: the caster's player.
    fn player(&mut self) -> u8;
    /// `0x201f7b0(&record, effect, &player, 0)`.
    fn record(&mut self, player: u8) -> Option<Self::Record>;
    /// `GameDebug/InvalidEffect` (`0x280b70`, `0x2f7bf0`, `0x2f8330`, ..., `0xa85740(text, effect)`, `0x2f7c20`).
    fn report_invalid_effect(&mut self);
    /// The guard `0x36df5a0` (`0xb2e8a0`), and the effect's id to push.
    fn guard(&mut self) -> (&mut EffectGuard, u64);
    /// `GameDebug/DataOverflow` (inside `0xb2e8a0`).
    fn report_overflow(&mut self);
    /// `0xa24540(&context, instance)`, `+0x10 |= 6`; when `+0x1a0` is unset: `0x201f680` + `0xa22b40`.
    fn context(&mut self, record: &Self::Record) -> Self::Context;
    /// The block of the player: `[[record & ~0x1f] + 0x70] + (record & 0x1f) * 8`, field `Chance` (`+0`); `None`
    /// when the record is empty.
    fn chance(&mut self, record: &Self::Record) -> Option<i32>;
    /// `0x201f580` + `0xb2e880(class)`: the class's validate function, called as `fn(&out, &context, &record)`;
    /// `None` when the class has none, else its result.
    fn validate(&mut self, context: &mut Self::Context, record: &Self::Record) -> Option<EffectResult>;
    /// One draw of [`CHANCE_STREAM`] (`0xb61e60(7)` + `0x1f1cf40`, see [`chance_roll`]).
    fn chance_roll(&mut self) -> u32;
    /// `0xb2ecd0(&record, instance)`.
    fn prepare(&mut self, record: &Self::Record);
    /// `0x201f580` + `0xb26ec0(class)`: the class has an execute function.
    fn has_execute(&mut self, record: &Self::Record) -> bool;
    /// `0xb6e690([caster] + 0x288, record + 0xb8)`; when it gives something or `record + 0xca` is set:
    /// `0xbf93b0` / `0xa22ce0(instance, ..)` / `0xbf93b0`.
    fn caster_modifiers(&mut self, record: &Self::Record);
    /// The history key of the effect (`0x6344a0`; `None` = empty, `0x634720`) and the current time `[0x2f35c30]`.
    fn history_key(&mut self) -> (Option<u32>, u32);
    /// The caster's history (map operations `0x8417e0` / `0x841870` find, `0xb30d90` remove, `0x634690` +
    /// `0xa1f820` insert; the key holders released through `vt + 0x18`).
    fn history(&mut self) -> &mut EffectHistory;
    /// `0xb30e60(instance, record + 0xf0)` and, when found, `0xa22850(instance, it, 1)`.
    fn instance_marker(&mut self, record: &Self::Record);
    /// `0x9646c0(instance, 0x1000)`, `0xb9e5b0`, `0xb9e640`, `0x5f8540`, `0x828fd0(instance, "CasterUnit")` (+
    /// `0x8298c0` / `0xa23e80` when found), `0xb50690(&scope, instance, unit, record + 0x100, "CasterUnit")`.
    fn open_scope(&mut self, record: &Self::Record);
    /// `[[instance] + 0x50] + 0x148`: the caster's actor; `0x5e54b0(effect)`: the effect's class.
    fn caster_actor(&mut self) -> bool;
    fn effect_class(&mut self) -> u32;
    /// `0x1ab8840(actor, instance, 0x36df568 | 0x36df540, 0)`: before / after the execute function.
    fn actor_hook(&mut self, after: bool);
    /// The class's execute function `fn(instance, &record)` (`call [rbp - 0x78]` at `0xb2f986`).
    fn execute(&mut self, record: &Self::Record);
    /// `0xb4fbe0(&scope)` and `0x336220([0x3388b18] + 0x8d8, ..)` when the scope holds something.
    fn close_scope(&mut self);
    /// `0x646570` + `0x1a21c20` (when `+8` is set), `0x9b30b0(&context, 0)`, `0x9b2ea0(&context)`.
    fn release_context(&mut self, context: Self::Context);
    /// The record's count released (`0x16046d0` when it drops to 0).
    fn release_record(&mut self, record: Self::Record);
}

/// `0xb2f150(&result, &effect, &instance)`. `effect` / `instance`: whether `[effect]` / `[instance] & ~1` are set.
pub fn run_effect<H: EffectRunHost>(host: &mut H, effect: bool, instance: bool) -> (EffectResult, RunPath) {
    if !effect {
        return (EffectResult::plain(0), RunPath::NoEffect);
    }
    if !instance {
        return (EffectResult::plain(1), RunPath::NoInstance);
    }
    let player = host.player();
    let Some(record) = host.record(player) else {
        host.report_invalid_effect();
        return (EffectResult::plain(1), RunPath::InvalidEffect);
    };
    let (guard, id) = host.guard();
    let (go_on, crossed) = guard.enter(id);
    if crossed {
        host.report_overflow();
    }
    let (result, path) = if !go_on {
        (EffectResult::plain(1), RunPath::Overflow)
    } else {
        let mut context = host.context(&record);
        let outcome = run_checked(host, &mut context, &record);
        host.release_context(context);
        outcome
    };
    host.guard().0.leave();
    host.release_record(record);
    (result, path)
}

fn run_checked<H: EffectRunHost>(host: &mut H, context: &mut H::Context, record: &H::Record) -> (EffectResult, RunPath) {
    let chance = match host.chance(record) {
        Some(c) if c > 0 => c,
        _ => return (EffectResult::plain(1), RunPath::NotAllowed),
    };
    match host.validate(context, record) {
        None => return (EffectResult::plain(1), RunPath::NotAllowed),
        Some(r) if r.code != 0 => return (r, RunPath::Rejected),
        Some(_) => {}
    }
    if !chance_passes(chance, || host.chance_roll()) {
        return (EffectResult::plain(0), RunPath::ChanceMissed);
    }
    host.prepare(record);
    if !host.has_execute(record) {
        return (EffectResult::plain(1), RunPath::NoExecute);
    }
    host.caster_modifiers(record);
    let (key, now) = host.history_key();
    host.history().record(key, now);
    host.instance_marker(record);
    host.open_scope(record);
    let hooks = host.caster_actor() && host.effect_class() != CLASS_CREATE_PERSISTENT;
    if hooks {
        host.actor_hook(false);
    }
    host.execute(record);
    if hooks {
        host.actor_hook(true);
    }
    host.close_scope();
    (EffectResult::plain(0), RunPath::Executed)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn class_names_and_chance() {
        assert_eq!(effect_class_name(8), Some("CEffectApplyBehavior"));
        assert_eq!(effect_class_name(34), Some("CEffectSet"));
        assert_eq!(effect_class_name(43), None);
        assert!(EFFECT_CLASSES.iter().enumerate().all(|(i, c)| c.0 == i as u32 + 1));
        let never = || -> u32 { panic!("no roll") };
        assert!(!chance_passes(0, never) && !chance_passes(-5, never) && chance_passes(0x1000, never));
        assert!(chance_passes(0x800, || 0x7ff) && !chance_passes(0x800, || 0x800) && chance_passes(0x800, || 0xffff_f001));
        assert!(chance_passes(0x2000, || 0xfff)); // above 1.0: rolls, always passes
    }

    #[test]
    fn guard_limits() {
        let mut g = EffectGuard::default();
        for depth in 1..=20 {
            assert_eq!(g.enter(depth), (true, false));
        }
        assert_eq!(g.enter(21), (false, true)); // depth 21 > 20: crossed, closed
        assert_eq!(g.enter(22), (false, false)); // already closed: no second message
        assert_eq!((g.stack.len(), g.depth), (GUARD_SLOTS, 22)); // the 22nd was not pushed
        for _ in 0..22 {
            g.leave();
        }
        assert_eq!(g, EffectGuard::default());
        // 1000 runs in one outermost run: the 1001st crosses the total limit
        g.enter(0);
        for _ in 0..999 {
            assert_eq!(g.enter(1), (true, false));
            g.leave();
        }
        assert_eq!(g.enter(1), (false, true));
        g.leave();
        g.leave();
        assert!(g.open && g.total == 0);
    }

    #[test]
    fn history_counts_per_time() {
        let mut h = EffectHistory::default();
        assert_eq!(h.record(Some(5), 100), 1);
        assert_eq!(h.record(Some(5), 100), 2);
        assert_eq!(h.record(Some(5), 101), 1);
        assert_eq!(h.record(None, 101), 1);
        assert_eq!(h.entries.len(), 1);
    }

    // ---------------------------------------------------------------------------------------------------------------
    // Call-by-call check against the trace: the recorder writes down the calls the machine code makes for each host
    // step and answers from the traced call list of the same run.

    use crate::trace_fixture::{parse, Run};

    struct Recorder {
        traced: Vec<Call>,
        calls: Vec<Call>,
        guard: EffectGuard,
        history: EffectHistory,
    }

    impl Recorder {
        fn has(&self, call: Call) -> bool {
            self.traced.contains(&call)
        }
        fn site(&self, site: u32) -> Option<u32> {
            self.traced.iter().find(|c| c.0 == site).map(|c| c.1)
        }
        fn push_if(&mut self, call: Call) {
            if self.has(call) {
                self.calls.push(call);
            }
        }
    }

    const HOLDER_RELEASE: u32 = 0x25d5a0; // vt + 0x18 of the key holders in the trace (indirect)

    impl EffectRunHost for Recorder {
        type Record = ();
        type Context = ();
        fn player(&mut self) -> u8 {
            self.calls.push((0xb2f1ea, 0x63f900));
            0
        }
        fn record(&mut self, _: u8) -> Option<()> {
            self.calls.push((0xb2f207, 0x201f7b0));
            self.has((0xb2f469, 0xb2e8a0)).then_some(())
        }
        fn report_invalid_effect(&mut self) {
            unreachable!("not in the trace")
        }
        fn guard(&mut self) -> (&mut EffectGuard, u64) {
            if !self.calls.contains(&(0xb2f469, 0xb2e8a0)) {
                self.calls.push((0xb2f469, 0xb2e8a0));
            }
            (&mut self.guard, 1)
        }
        fn report_overflow(&mut self) {
            unreachable!("not in the trace")
        }
        fn context(&mut self, _: &()) {
            self.calls.push((0xb2f4c4, 0xa24540));
            self.push_if((0xb2f4e9, 0x201f680));
            self.push_if((0xb2f4f4, 0xa22b40));
        }
        fn chance(&mut self, _: &()) -> Option<i32> {
            // no validator asked: the record's block had Chance <= 0 (no roll in the window: else 1.0)
            Some(if self.has((0xb2f533, 0x201f580)) { CHANCE_ALWAYS } else { 0 })
        }
        fn validate(&mut self, _: &mut (), _: &()) -> Option<EffectResult> {
            self.calls.extend([(0xb2f533, 0x201f580), (0xb2f53a, 0xb2e880)]);
            let target = self.site(0xb2f552).expect("a validate function");
            self.calls.push((0xb2f552, target));
            // refused when the run ends right after it
            let refused = !self.has((0xb2f637, 0xb2ecd0));
            Some(EffectResult::plain(refused as u32))
        }
        fn chance_roll(&mut self) -> u32 {
            unreachable!("no roll in the trace")
        }
        fn prepare(&mut self, _: &()) {
            self.calls.push((0xb2f637, 0xb2ecd0));
        }
        fn has_execute(&mut self, _: &()) -> bool {
            self.calls.extend([(0xb2f641, 0x201f580), (0xb2f648, 0xb26ec0)]);
            self.has((0xb2f68c, 0xb6e690))
        }
        fn caster_modifiers(&mut self, _: &()) {
            self.calls.push((0xb2f68c, 0xb6e690));
            for call in [(0xb2f6b7, 0xbf93b0), (0xb2f6c8, 0xa22ce0), (0xb2f6d3, 0xbf93b0)] {
                self.push_if(call);
            }
        }
        fn history_key(&mut self) -> (Option<u32>, u32) {
            self.calls.extend([(0xb2f6e5, 0x6344a0), (0xb2f70a, 0x634460), (0xb2f719, 0x634720)]);
            let key = self.has((0xb2f75e, 0x8417e0)).then_some(7);
            // the find, then the copy's holder released
            self.push_if((0xb2f75e, 0x8417e0));
            self.calls.push((0xb2f79a, HOLDER_RELEASE));
            (key, 1)
        }
        fn history(&mut self) -> &mut EffectHistory {
            // remove: 0x634720, 0xb30d90 (+ the old node's holder and 0x6346d0 when one existed); insert: 0x634720,
            // 0x634690, 0x634460, 0xa1f820; the key's holder released
            self.calls.extend([(0xb2f7b3, 0x634720), (0xb2f7d6, 0xb30d90)]);
            let existed = self.has((0xb2f7f7, 0x6346d0));
            if existed {
                self.calls.extend([(0xb2f7ec, HOLDER_RELEASE), (0xb2f7f7, 0x6346d0)]);
                self.history.entries.insert(7, (0, 1)); // another time: counts from 0 (the trace does not tell)
            } else {
                self.history.entries.clear();
            }
            self.calls.extend([(0xb2f801, 0x634720), (0xb2f80d, 0x634690), (0xb2f826, 0x634460), (0xb2f849, 0xa1f820),
                               (0xb2f861, HOLDER_RELEASE)]);
            &mut self.history
        }
        fn instance_marker(&mut self, _: &()) {
            self.calls.push((0xb2f87e, 0xb30e60));
            self.push_if((0xb2f896, 0xa22850));
        }
        fn open_scope(&mut self, _: &()) {
            self.calls.extend([(0xb2f8a8, 0x9646c0), (0xb2f8b0, 0xb9e5b0), (0xb2f8b8, 0xb9e640), (0xb2f8c2, 0x5f8540),
                               (0xb2f8fd, 0x828fd0)]);
            self.push_if((0xb2f90d, 0x8298c0));
            self.push_if((0xb2f917, 0xa23e80));
            self.calls.push((0xb2f938, 0xb50690));
        }
        fn caster_actor(&mut self) -> bool {
            self.has((0xb2f95c, 0x5e54b0))
        }
        fn effect_class(&mut self) -> u32 {
            self.calls.push((0xb2f95c, 0x5e54b0));
            if self.has((0xb2f979, 0x1ab8840)) { 0 } else { CLASS_CREATE_PERSISTENT }
        }
        fn actor_hook(&mut self, after: bool) {
            self.calls.push((if after { 0xb2f9a3 } else { 0xb2f979 }, 0x1ab8840));
        }
        fn execute(&mut self, _: &()) {
            let target = self.site(0xb2f989).expect("an execute function");
            self.calls.push((0xb2f989, target));
        }
        fn close_scope(&mut self) {
            self.calls.push((0xb2f9c6, 0xb4fbe0));
            self.push_if((0xb2f9e7, 0x336220));
        }
        fn release_context(&mut self, _: ()) {
            self.push_if((0xb2f589, 0x646570));
            self.push_if((0xb2f596, 0x1a21c20));
            self.calls.extend([(0xb2f5a2, 0x9b30b0), (0xb2f5ac, 0x9b2ea0)]);
        }
        fn release_record(&mut self, _: ()) {
            self.push_if((0xb2fa42, 0x16046d0));
        }
    }

    /// One traced invocation replayed (panics on a mismatch); the path it took.
    pub(crate) fn check_one(run: &Run) -> &'static str {
        let traced = run.call_list();
        let mut r = Recorder { traced: traced.clone(), calls: Vec::new(), guard: EffectGuard::default(),
                               history: EffectHistory::default() };
        // the traced runs never exceed the guard: the nesting is the depth
        for _ in 0..run.depth {
            r.guard.enter(0);
        }
        if traced.is_empty() {
            // no calls: `[effect] == 0` (code 0) or no instance (code 1); the trace does not tell which
            for (effect, instance) in [(false, true), (true, false)] {
                run_effect(&mut r, effect, instance);
                assert!(r.calls.is_empty());
            }
            return "no calls";
        }
        let (result, path) = run_effect(&mut r, true, true);
        crate::trace_fixture::assert_same_calls(&r.calls, &traced);
        assert_eq!(r.guard.depth, run.depth);
        let name = match path {
            RunPath::Executed => "executed",
            RunPath::Rejected => "rejected by a validator",
            RunPath::NotAllowed => "chance <= 0",
            other => panic!("{other:?} is not in the trace"),
        };
        assert_eq!(result.code, (path != RunPath::Executed) as u32);
        name
    }

    fn check(runs: &[Run]) -> std::collections::BTreeMap<&'static str, usize> {
        let mut paths = std::collections::BTreeMap::new();
        for run in runs {
            *paths.entry(check_one(run)).or_insert(0) += 1;
        }
        paths
    }

    #[test]
    fn effect_runs_match_the_traced_loops() {
        let runs = parse(include_str!("../testdata/effect_runs_98785_snapshot07.txt"), Some("effect"));
        assert_eq!(runs.len(), 569);
        let paths = check(&runs);
        assert_eq!(paths.get("executed"), Some(&475));
        assert_eq!(paths.get("rejected by a validator"), Some(&75));
        assert_eq!(paths.get("chance <= 0"), Some(&18));
        assert_eq!(paths.get("no calls"), Some(&1));
        assert_eq!(runs.iter().map(|r| r.depth).max(), Some(4));
    }

    /// Branches the trace does not take, from the machine code.
    #[test]
    fn rare_paths() {
        struct Plain(EffectGuard, Vec<&'static str>, i32, u32, bool);
        impl EffectRunHost for Plain {
            type Record = ();
            type Context = ();
            fn player(&mut self) -> u8 { 0 }
            fn record(&mut self, _: u8) -> Option<()> { Some(()) }
            fn report_invalid_effect(&mut self) { self.1.push("invalid") }
            fn guard(&mut self) -> (&mut EffectGuard, u64) { (&mut self.0, 9) }
            fn report_overflow(&mut self) { self.1.push("overflow") }
            fn context(&mut self, _: &()) {}
            fn chance(&mut self, _: &()) -> Option<i32> { Some(self.2) }
            fn validate(&mut self, _: &mut (), _: &()) -> Option<EffectResult> { Some(EffectResult::plain(0)) }
            fn chance_roll(&mut self) -> u32 { self.1.push("roll"); self.3 }
            fn prepare(&mut self, _: &()) {}
            fn has_execute(&mut self, _: &()) -> bool { self.4 }
            fn caster_modifiers(&mut self, _: &()) {}
            fn history_key(&mut self) -> (Option<u32>, u32) { (Some(1), 1) }
            fn history(&mut self) -> &mut EffectHistory { unreachable!() }
            fn instance_marker(&mut self, _: &()) {}
            fn open_scope(&mut self, _: &()) {}
            fn caster_actor(&mut self) -> bool { false }
            fn effect_class(&mut self) -> u32 { 0 }
            fn actor_hook(&mut self, _: bool) {}
            fn execute(&mut self, _: &()) { self.1.push("execute") }
            fn close_scope(&mut self) {}
            fn release_context(&mut self, _: ()) {}
            fn release_record(&mut self, _: ()) {}
        }
        // Chance 0.5 missed: code 0, nothing executed; the guard is left balanced
        let mut h = Plain(EffectGuard::default(), vec![], 0x800, 0x800, true);
        assert_eq!(run_effect(&mut h, true, true), (EffectResult::plain(0), RunPath::ChanceMissed));
        assert_eq!((h.1.as_slice(), h.0.depth), (&["roll"][..], 0));
        // no execute function: code 1
        let mut h = Plain(EffectGuard::default(), vec![], 0x1000, 0, false);
        assert_eq!(run_effect(&mut h, true, true), (EffectResult::plain(1), RunPath::NoExecute));
        // at nesting 20 a run is refused with code 1 and the message once
        let mut h = Plain(EffectGuard::default(), vec![], 0x1000, 0, false);
        for _ in 0..20 {
            h.0.enter(0);
        }
        assert_eq!(run_effect(&mut h, true, true), (EffectResult::plain(1), RunPath::Overflow));
        assert_eq!(h.1, vec!["overflow"]);
        assert_eq!(run_effect(&mut h, false, true), (EffectResult::plain(0), RunPath::NoEffect));
        assert_eq!(run_effect(&mut h, true, false), (EffectResult::plain(1), RunPath::NoInstance));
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
