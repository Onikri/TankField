//! `CEffectApplyBehavior` (effect class 8): its execute function `0xc3c510` and the unit's behavior list it works
//! on - the search `0xa582c0` and the add `0xa57760` (Base98785). The engine below stays behind
//! [`ApplyBehaviorHost`] / [`BehaviorListHost`].
//!
//! [сессия sim-host, 2026-12-03] Sources:
//! - machine code of `0xc3c510`, `0xa57760`, `0xa582c0` (via `0xa963d0`: list at unit `+0x148`), `0xb2f0c0`,
//!   `0x5f2290` (link id past the catalog's record count: invalid), `0x5e5800` (class id of a behavior record)
//!   (`decomp/scripts/dis_func.py`);
//! - the record layout: `catalog_schema.py` (`.codex-local/reports/catalog-schema-98785.json`), class
//!   `CEffectApplyBehavior`: per-player block `Behavior` +0x10 (CBehaviorLink), `Count` +0x18, `Duration` +0x1c
//!   (CGameTime), `ResponseFlags` +8 (CEffectResponse); record `WhichUnit` +0xa0 and `Flags` +0xb0 of the schema,
//!   read by the code at record `+0x130` / `+0x140` (the schema's record fields start at `+0x90`);
//! - behavior class ids: the catalog's class objects in the memory of snapshot_07 (name `+8`, id `+0x24`,
//!   registration `+0x28`), [`BEHAVIOR_CLASSES`];
//! - checked call by call on the runs of loops 8016-8025 of snapshot_07 (`snapshot_host.py --trace-region
//!   c3c000:c3d000` / `a57000:a58000`, `decomp/scripts/call_fixture.py`).

/// A call as the trace sees it: (return address, target), image RVAs.
pub type Call = (u32, u32);

/// Behavior catalog classes by class id (`vt + 0x140` of a behavior, `record + 0x60` -> `+0x24`).
pub const BEHAVIOR_CLASSES: [(u32, &str); 17] = [
    (1, "CBehaviorTokenCounter"),
    (2, "CBehaviorUnitTracker"),
    (3, "CBehaviorBuff"),
    (4, "CBehaviorClickResponse"),
    (5, "CBehaviorConjoined"),
    (6, "CBehaviorCreepSource"),
    (7, "CBehaviorReveal"),
    (8, "CBehaviorTimestamp"),
    (9, "CBehaviorHeroPlaystyle"),
    (10, "CBehaviorThreat"),
    (11, "CBehaviorTrail"),
    (12, "CBehaviorVeterancy"),
    (13, "CBehaviorWander"),
    (14, "CBehaviorPathingTypeProbes"),
    (15, "CBehaviorAbility"),
    (16, "CBehaviorCursorOverride"),
    (17, "CBehaviorMousePointUpdater"),
];

pub fn behavior_class_name(id: u32) -> Option<&'static str> {
    BEHAVIOR_CLASSES.iter().find(|c| c.0 == id).map(|c| c.1)
}

/// `CBehaviorBuff`: the class `Flags` bit 0 of the effect looks for (`0xa963d0(unit, 3, ..)`, `vt + 0x140 == 3`).
pub const CLASS_BUFF: u32 = 3;

/// A link's id: word `+0x40` of the link object; no object reads as `0xffff`.
pub const NO_LINK: u16 = 0xffff;

/// One behavior of a unit's list as the search reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BehaviorEntry {
    /// `vt + 0x140`.
    pub class: u32,
    /// Id of its record's link (`0x201d800(behavior + 0x70)` -> `+0x40`).
    pub link: u16,
    /// `+0x78` bit 0: passed over by the searches.
    pub skipped: bool,
}

/// The link the search / add is given (`[&link]`): `None` = no link object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub id: Option<u16>,
}

impl Link {
    pub fn id_or_none(self) -> u16 {
        self.id.unwrap_or(NO_LINK)
    }
}

/// `0x5f2290`: the link's id is not below the behavior catalog's record count (`[[0x3388b18] + 0x70] + 0x38`).
pub fn link_invalid(link: Link, records: u32) -> bool {
    u32::from(link.id_or_none()) >= records
}

/// A walk over a unit's behavior list (`0xb9c050` first, `0xb9c140` next: nodes of 8 behaviors, count `+0x48`,
/// next node `+0`), read one field at a time the way the searches read it.
pub trait BehaviorCursor {
    /// `0xb9c050` / `0xb9c140`: moved to the first / next behavior; false at the end of the list.
    fn first(&mut self) -> bool;
    fn next(&mut self) -> bool;
    /// The current behavior's `vt + 0x140` (class id).
    fn class(&mut self) -> u32;
    /// `0x201d800(behavior + 0x70)` -> `+0x40`: its record's link id.
    fn link(&mut self) -> u16;
    /// `+0x78` bit 0.
    fn skipped(&mut self) -> bool;
}

/// A list held in memory, for tests and hosts that keep the list themselves.
pub struct SliceCursor<'a> {
    pub list: &'a [BehaviorEntry],
    pub at: usize,
}

impl BehaviorCursor for SliceCursor<'_> {
    fn first(&mut self) -> bool {
        self.at = 0;
        !self.list.is_empty()
    }
    fn next(&mut self) -> bool {
        self.at += 1;
        self.at < self.list.len()
    }
    fn class(&mut self) -> u32 {
        self.list[self.at].class
    }
    fn link(&mut self) -> u16 {
        self.list[self.at].link
    }
    fn skipped(&mut self) -> bool {
        self.list[self.at].skipped
    }
}

/// `0xa582c0(list, class, &link, index)`: the `index`-th behavior (list order, counted from 0) of class `class`
/// (`None` = any: then a missing or invalid link finds nothing; `records`: `0x5f2290`) whose link has the id of
/// `link` (no link object: any link) and that is not skipped; the cursor is left on it. `0xa57760` runs the same
/// search inline with any class and index 0. Returns the position in the list.
pub fn find_behavior<C: BehaviorCursor>(
    cursor: &mut C,
    class: Option<u32>,
    link: Link,
    records: impl FnOnce() -> u32,
    index: u32,
) -> Option<usize> {
    if class.is_none() && (link.id.is_none() || link_invalid(link, records())) {
        return None;
    }
    let mut left = index;
    let mut at = 0;
    let mut more = cursor.first();
    while more {
        let matches = class.is_none_or(|c| cursor.class() == c)
            && (link.id.is_none() || cursor.link() == link.id_or_none())
            && !cursor.skipped();
        if matches {
            if left == 0 {
                return Some(at);
            }
            left -= 1;
        }
        more = cursor.next();
        at += 1;
    }
    None
}

/// How an add went (`0xa57760`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddPath {
    /// `[list] & 1`: the list is locked, nothing done.
    Locked,
    /// `0x201d930` resolved no record for the link.
    NoRecord,
    /// A behavior with the link was on the unit: its `vt + 0x70(instance)`.
    Refreshed(usize),
    /// No link (or an invalid one): `0xa9ac10` made nothing.
    NotCreated,
    /// A new behavior: `0xa9ac10(link)`, `0xa57060(list, it, unit)`, `vt + 0x68(instance)`.
    Created,
}

/// What the add asks of the engine.
pub trait BehaviorListHost: BehaviorCursor {
    /// `[list] & 1`.
    fn locked(&mut self) -> bool;
    /// `0x201d930(&ref, link, &0x10, 0)`: the link resolved to a record (a counted reference, released at the end:
    /// `0x16046d0` when its count drops to 0).
    fn resolve(&mut self) -> bool;
    fn release_resolved(&mut self);
    /// The behavior catalog's record count (`0x5f2290`).
    fn records(&mut self) -> u32;
    /// `vt + 0x70(behavior, instance)` of the behavior the cursor is on (position `at`).
    fn refresh(&mut self, at: usize);
    /// `0xa9ac10(link)`: the new behavior made from the link's class (`0x5e5800` -> `0xb1d190`), when one is made.
    fn create(&mut self) -> bool;
    /// `0xa57060(list, behavior, unit)`, see [`attach`]: the count (`+0x48`) of the list's last node (`[list + 0x18]`,
    /// `None` = no node), a new node (`0x136f010(0xf0)` + `0xa569c0`, linked after the last one: the nodes form a
    /// ring, the first one's link tagged with bit 0), the behavior put in the last node, `0xa9bc80(behavior, unit)`.
    fn last_node_count(&mut self) -> Option<u8>;
    fn new_node(&mut self);
    fn append(&mut self);
    fn attached(&mut self);
    /// `vt + 0x68(behavior, instance)` of the new behavior.
    fn start(&mut self);
}

/// `0xa57760(list, &link, instance, unit)`.
pub fn add_behavior<H: BehaviorListHost>(host: &mut H, link: Link) -> AddPath {
    if host.locked() {
        return AddPath::Locked;
    }
    if !host.resolve() {
        return AddPath::NoRecord;
    }
    // no link or an invalid one: straight to 0xa9ac10 (which makes nothing of it); else the inline search (the
    // check of the search itself is the same and passes)
    let searchable = link.id.is_some() && !link_invalid(link, host.records());
    let found = if searchable { find_behavior(host, None, link, || u32::MAX, 0) } else { None };
    let path = match found {
        Some(at) => {
            host.refresh(at);
            AddPath::Refreshed(at)
        }
        None => create(host),
    };
    host.release_resolved();
    path
}

fn create<H: BehaviorListHost>(host: &mut H) -> AddPath {
    if !host.create() {
        return AddPath::NotCreated;
    }
    attach(host);
    host.start();
    AddPath::Created
}

/// Behaviors per node of a unit's behavior list (`cmp byte [node + 0x48], 8` at `0xa57080`).
pub const NODE_SLOTS: u8 = 8;

/// `0xa57060(list, behavior, unit)`. After `0xa9bc80` the function runs code of the protector woven into it (opaque
/// `jge`/`jl` pairs over junk bytes from `0xa57100`): a check that its return address lies in the image after a real
/// `call` instruction; it changes no game state and calls nothing outside its page (no passage in the trace).
pub fn attach<H: BehaviorListHost>(host: &mut H) {
    if host.last_node_count().is_none_or(|count| count >= NODE_SLOTS) {
        host.new_node();
    }
    host.append();
    host.attached();
}

/// The per-player block of a `CEffectApplyBehavior` record as the execute function reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplyBehaviorBlock {
    /// `ResponseFlags` (`+8`): bit 0 / bit 1 are passed to `0x9b8fc0` (`0xb2f0c0`).
    pub response_flags: u32,
    /// `Count` (`+0x18`): adds made.
    pub count: u32,
    /// `Duration` (`+0x1c`, CGameTime): given to the buff when `Flags` bit 0 is set.
    pub duration: i32,
}

/// How the execute function went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyPath {
    /// `WhichUnit` gave no unit (`0x828fd0` / `0xa23e80`).
    NoUnit,
    /// The adds were made; `Some(found)` when `Flags` bit 0 was set: the buff was found and given `Duration`.
    Applied(Option<bool>),
}

/// What the execute function asks of the engine.
pub trait ApplyBehaviorHost {
    /// `0xb50600(&scope, instance, record + 0x130, &"")`; closed by `0xb4fbe0(&scope)`.
    fn open_scope(&mut self);
    fn close_scope(&mut self);
    /// `0xa22520(instance, 0x3762dc8, record + 0x130)`.
    fn note_which_unit(&mut self);
    /// `0x828fd0(instance, record + 0x130)`, then `0x8298c0([record + 0x138])` + `0xa23e80(it, ..)`: the unit.
    fn which_unit(&mut self) -> bool;
    /// `0x9b8fc0(unit, [caster] + 0x288, 2, bit 0, bit 1, 0x2f72b60)` when `ResponseFlags` has bit 0 or 1
    /// (`0xb2f0c0`, called always).
    fn response(&mut self, flags: u32);
    /// `0xa0fcf0([caster] + 0x238, unit, instance)`.
    fn caster_player_note(&mut self);
    /// `0x5f3950(block + 0x10, &link, byte [caster] + 0x13c)`: the behavior link.
    fn behavior_link(&mut self) -> Link;
    /// The block, the record's `Flags` (`+0x140`).
    fn block(&mut self) -> ApplyBehaviorBlock;
    fn flags(&mut self) -> u32;
    /// `0xa57760(unit + 0x148, &link, instance, unit)`.
    fn add(&mut self, link: Link) -> AddPath;
    /// `0xa963d0(unit, 3, &link, 0)` (= `0xa582c0(unit + 0x148, ..)`): the first buff with the link; then its
    /// `vt + 0x140` (class, again) and `0xc1a830(buff, duration)`.
    fn find_buff(&mut self, link: Link) -> Option<u32>;
    fn set_duration(&mut self, duration: i32);
}

/// `0xc3c510(instance, &record)`.
pub fn execute_apply_behavior<H: ApplyBehaviorHost>(host: &mut H) -> ApplyPath {
    host.open_scope();
    host.note_which_unit();
    if !host.which_unit() {
        host.close_scope();
        return ApplyPath::NoUnit;
    }
    let block = host.block();
    host.response(block.response_flags);
    host.caster_player_note();
    let link = host.behavior_link();
    for _ in 0..block.count {
        host.add(link);
    }
    let mut duration = None;
    if host.flags() & 1 != 0 {
        let class = host.find_buff(link);
        let found = class == Some(CLASS_BUFF);
        if found {
            host.set_duration(block.duration);
        }
        duration = Some(found);
    }
    host.close_scope();
    ApplyPath::Applied(duration)
}

/// `0xc1a830`: a negative duration is given as 0.
pub fn buff_duration(duration: i32) -> i32 {
    duration.max(0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn entry(class: u32, link: u16, skipped: bool) -> BehaviorEntry {
        BehaviorEntry { class, link, skipped }
    }

    #[test]
    fn search_like_0xa582c0() {
        let list = [entry(3, 7, false), entry(1, 7, true), entry(1, 7, false), entry(3, 9, false), entry(3, 7, false)];
        let find = |class, link, records, index| {
            find_behavior(&mut SliceCursor { list: &list, at: 0 }, class, link, || records, index)
        };
        let l7 = Link { id: Some(7) };
        assert_eq!(find(None, l7, 100, 0), Some(0));
        assert_eq!(find(None, l7, 100, 1), Some(2)); // the skipped one is passed over
        assert_eq!(find(Some(3), l7, 100, 1), Some(4));
        assert_eq!(find(Some(3), Link { id: None }, 100, 1), Some(3)); // no link: any link
        assert_eq!(find(None, Link { id: None }, 100, 0), None); // any class needs a link
        assert_eq!(find(None, l7, 7, 0), None); // id 7 of 7 records: invalid
        assert_eq!(find(Some(1), l7, 7, 0), Some(2)); // a class given: not checked
        assert_eq!(find(Some(2), l7, 100, 0), None);
        assert_eq!(behavior_class_name(CLASS_BUFF), Some("CBehaviorBuff"));
        assert!(BEHAVIOR_CLASSES.iter().enumerate().all(|(i, c)| c.0 == i as u32 + 1));
        assert_eq!((buff_duration(-5), buff_duration(0x800)), (0, 0x800));
    }

    // ---------------------------------------------------------------------------------------------------------------
    // Call-by-call check against the trace: the recorder writes down the calls the machine code makes for each host
    // step and answers from the traced call list of the same run.

    use crate::trace_fixture::{parse, Run};

    struct Apply {
        traced: Vec<Call>,
        calls: Vec<Call>,
    }

    impl Apply {
        fn has(&self, call: Call) -> bool {
            self.traced.contains(&call)
        }
    }

    impl ApplyBehaviorHost for Apply {
        fn open_scope(&mut self) {
            self.calls.push((0xc3c558, 0xb50600));
        }
        fn close_scope(&mut self) {
            self.calls.push((0xc3c6d9, 0xb4fbe0));
        }
        fn note_which_unit(&mut self) {
            self.calls.push((0xc3c579, 0xa22520));
        }
        fn which_unit(&mut self) -> bool {
            self.calls.push((0xc3c593, 0x828fd0));
            if !self.has((0xc3c5aa, 0x8298c0)) {
                return false;
            }
            self.calls.extend([(0xc3c5aa, 0x8298c0), (0xc3c5b4, 0xa23e80)]);
            self.has((0xc3c5ce, 0xb2f0c0))
        }
        fn response(&mut self, _: u32) {
            self.calls.push((0xc3c5ce, 0xb2f0c0));
        }
        fn caster_player_note(&mut self) {
            self.calls.push((0xc3c5eb, 0xa0fcf0));
        }
        fn behavior_link(&mut self) -> Link {
            self.calls.push((0xc3c622, 0x5f3950));
            Link { id: Some(1) }
        }
        fn block(&mut self) -> ApplyBehaviorBlock {
            let count = self.traced.iter().filter(|c| **c == (0xc3c667, 0xa57760)).count() as u32;
            ApplyBehaviorBlock { response_flags: 0, count, duration: 0 }
        }
        fn flags(&mut self) -> u32 {
            self.has((0xc3c695, 0xa963d0)) as u32
        }
        fn add(&mut self, _: Link) -> AddPath {
            self.calls.push((0xc3c667, 0xa57760));
            AddPath::Created
        }
        fn find_buff(&mut self, _: Link) -> Option<u32> {
            unreachable!("Flags bit 0 is not in the trace")
        }
        fn set_duration(&mut self, _: i32) {
            unreachable!()
        }
    }

    /// One traced `0xc3c510` replayed (panics on a mismatch); the RNG may move only inside the adds.
    pub(crate) fn check_apply(run: &Run) {
        let traced = run.call_list();
        let mut host = Apply { traced: traced.clone(), calls: Vec::new() };
        assert_eq!(execute_apply_behavior(&mut host), ApplyPath::Applied(None), "loop {}", run.loop_);
        crate::trace_fixture::assert_same_calls(&host.calls, &traced);
        assert!(run.calls.iter().all(|c| !c.rng || c.call.0 == 0xc3c667), "RNG outside the adds, loop {}", run.loop_);
    }

    #[test]
    fn apply_behavior_matches_the_traced_loops() {
        let runs = parse(include_str!("../testdata/apply_behavior_98785_snapshot07.txt"), Some("apply"));
        assert_eq!(runs.len(), 51);
        for run in &runs {
            check_apply(run);
            // in this window every add moves the RNG
            assert!(run.calls.iter().all(|c| c.rng == (c.call.0 == 0xc3c667)));
        }
    }

    /// The add `0xa57760` answered from the trace of its page: the list holds as many behaviors as the search read
    /// (`0x201d800` calls); the last one read has the link when the trace refreshes (`vt + 0x70`).
    struct Add {
        traced: Vec<Call>,
        calls: Vec<Call>,
        reads: usize,
        read: usize,
        found: bool,
    }

    /// A virtual call of the behavior (`vt + 0x70` refresh at `0xa5789e`, `vt + 0x68` start at `0xa578cf`): its
    /// target is the behavior class's method, taken from the trace (`0xc19650` / `0xc157f0` for CBehaviorBuff).
    fn virtual_call(traced: &[Call], site: u32) -> Call {
        traced.iter().copied().find(|c| c.0 == site).unwrap_or((site, 0))
    }

    impl BehaviorCursor for Add {
        fn first(&mut self) -> bool {
            self.calls.push((0xa57816, 0xb9c050));
            self.read = 0;
            self.reads > 0
        }
        fn next(&mut self) -> bool {
            self.calls.push((0xa57881, 0xb9c140));
            self.read < self.reads
        }
        fn class(&mut self) -> u32 {
            unreachable!("the add searches any class")
        }
        fn link(&mut self) -> u16 {
            self.calls.push((0xa5783e, 0x201d800));
            self.read += 1;
            if self.found && self.read == self.reads { 1 } else { 2 }
        }
        fn skipped(&mut self) -> bool {
            false
        }
    }

    impl BehaviorListHost for Add {
        fn locked(&mut self) -> bool {
            !self.traced.contains(&(0xa577c0, 0x201d930))
        }
        fn resolve(&mut self) -> bool {
            self.calls.push((0xa577c0, 0x201d930));
            true
        }
        fn release_resolved(&mut self) {
            if self.traced.contains(&(0xa578fe, 0x16046d0)) {
                self.calls.push((0xa578fe, 0x16046d0));
            }
        }
        fn records(&mut self) -> u32 {
            self.calls.push((0xa577e5, 0x5f2290));
            u32::MAX
        }
        fn refresh(&mut self, _: usize) {
            self.calls.push(virtual_call(&self.traced, 0xa5789e));
        }
        fn create(&mut self) -> bool {
            self.calls.push((0xa578ad, 0xa9ac10));
            true
        }
        fn last_node_count(&mut self) -> Option<u8> {
            (!self.traced.contains(&(0xa57091, 0x136f010))).then_some(1)
        }
        fn new_node(&mut self) {
            self.calls.extend([(0xa57091, 0x136f010), (0xa5709e, 0xa569c0)]);
        }
        fn append(&mut self) {}
        fn attached(&mut self) {
            self.calls.push((0xa570f2, 0xa9bc80));
        }
        fn start(&mut self) {
            self.calls.push(virtual_call(&self.traced, 0xa578cf));
        }
    }

    /// One traced `0xa57760` replayed (panics on a mismatch); the path it took. The RNG may move only in the
    /// behavior's own methods: vt + 0x70 (at 0xa5789e) / vt + 0x68 (at 0xa578cf).
    pub(crate) fn check_add(run: &Run) -> AddPath {
        let traced = run.call_list();
        let found = traced.iter().any(|c| c.0 == 0xa5789e);
        let reads = traced.iter().filter(|c| **c == (0xa5783e, 0x201d800)).count();
        let mut host = Add { traced: traced.clone(), calls: Vec::new(), reads, read: 0, found };
        let path = add_behavior(&mut host, Link { id: Some(1) });
        match path {
            AddPath::Refreshed(at) => assert_eq!(at + 1, reads),
            AddPath::Created => {}
            other => panic!("{other:?} is not in the trace"),
        }
        crate::trace_fixture::assert_same_calls(&host.calls, &traced);
        assert!(run.calls.iter().all(|c| !c.rng || matches!(c.call.0, 0xa5789e | 0xa578cf)),
                "RNG outside the behavior's methods, loop {}", run.loop_);
        path
    }

    #[test]
    fn behavior_adds_match_the_traced_loops() {
        let runs = parse(include_str!("../testdata/behavior_add_98785_snapshot07.txt"), Some("add"));
        assert_eq!(runs.len(), 51);
        let (mut refreshed, mut created, mut nodes) = (0, 0, 0);
        for run in &runs {
            match check_add(run) {
                AddPath::Refreshed(_) => refreshed += 1,
                _ => created += 1,
            }
            nodes += run.calls.iter().any(|c| c.call == (0xa57091, 0x136f010)) as u32;
            assert!(run.calls.iter().all(|c| c.rng == matches!(c.call.1, 0xc19650 | 0xc157f0)));
        }
        assert_eq!((refreshed, created, nodes), (42, 9, 1));
    }

    #[test]
    fn attach_opens_a_node_when_the_last_is_full() {
        #[derive(Default)]
        struct Nodes(Vec<u8>, Vec<&'static str>);
        impl BehaviorCursor for Nodes {
            fn first(&mut self) -> bool { false }
            fn next(&mut self) -> bool { false }
            fn class(&mut self) -> u32 { 0 }
            fn link(&mut self) -> u16 { 0 }
            fn skipped(&mut self) -> bool { false }
        }
        impl BehaviorListHost for Nodes {
            fn locked(&mut self) -> bool { false }
            fn resolve(&mut self) -> bool { true }
            fn release_resolved(&mut self) {}
            fn records(&mut self) -> u32 { 100 }
            fn refresh(&mut self, _: usize) {}
            fn create(&mut self) -> bool { true }
            fn last_node_count(&mut self) -> Option<u8> { self.0.last().copied() }
            fn new_node(&mut self) { self.0.push(0); self.1.push("node") }
            fn append(&mut self) { *self.0.last_mut().unwrap() += 1 }
            fn attached(&mut self) {}
            fn start(&mut self) { self.1.push("start") }
        }
        let mut h = Nodes::default();
        for _ in 0..17 {
            assert_eq!(add_behavior(&mut h, Link { id: Some(3) }), AddPath::Created);
        }
        assert_eq!(h.0, [8, 8, 1]);
        assert_eq!(h.1.iter().filter(|s| **s == "node").count(), 3);
        // no link: straight to 0xa9ac10 (no search, no 0x5f2290)
        let mut h = Nodes::default();
        assert_eq!(add_behavior(&mut h, Link { id: None }), AddPath::Created);
    }

    /// Branches the trace does not take, from the machine code.
    #[test]
    fn rare_paths() {
        #[derive(Default)]
        struct Plain(Vec<&'static str>, bool, u32, u32, Option<u32>);
        impl ApplyBehaviorHost for Plain {
            fn open_scope(&mut self) { self.0.push("open") }
            fn close_scope(&mut self) { self.0.push("close") }
            fn note_which_unit(&mut self) {}
            fn which_unit(&mut self) -> bool { self.1 }
            fn response(&mut self, _: u32) { self.0.push("response") }
            fn caster_player_note(&mut self) {}
            fn behavior_link(&mut self) -> Link { Link { id: Some(4) } }
            fn block(&mut self) -> ApplyBehaviorBlock {
                ApplyBehaviorBlock { response_flags: 0, count: self.2, duration: 0x2000 }
            }
            fn flags(&mut self) -> u32 { self.3 }
            fn add(&mut self, _: Link) -> AddPath { self.0.push("add"); AddPath::Created }
            fn find_buff(&mut self, _: Link) -> Option<u32> { self.0.push("find"); self.4 }
            fn set_duration(&mut self, _: i32) { self.0.push("duration") }
        }
        let mut h = Plain::default();
        assert_eq!(execute_apply_behavior(&mut h), ApplyPath::NoUnit);
        assert_eq!(h.0, ["open", "close"]);
        let mut h = Plain(vec![], true, 3, 1, Some(CLASS_BUFF));
        assert_eq!(execute_apply_behavior(&mut h), ApplyPath::Applied(Some(true)));
        assert_eq!(h.0, ["open", "response", "add", "add", "add", "find", "duration", "close"]);
        let mut h = Plain(vec![], true, 0, 1, None);
        assert_eq!(execute_apply_behavior(&mut h), ApplyPath::Applied(Some(false)));
        assert_eq!(h.0, ["open", "response", "find", "close"]);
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
