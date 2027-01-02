//! `CTrigger::Logic` (`0xac0c90`, Base98785): the trigger system's part of the game step - skeleton.
//!
//! [сессия sim-host, 2026-12-03] Sources:
//! - the machine code of `0xac0c90` and of the per-event dispatch `0xac0160` (`decomp/scripts/dis_func.py`);
//! - the names are the engine's own profiler zones referenced by that code: `CTrigger::Logic[ThreadLogic]`,
//!   `CTrigger::Logic[EventQueue]`, `CTrigger::Logic[Update]` (strings at `0x26b36e0`, `0x26b3700`,
//!   `0x26b3720`) and `CTrigger::ExecuteWrapper` (`0x26b3760`, in `0xac0160`);
//! - the trigger run `0xac0540` is the path of the Galaxy natives `TriggerEvaluate` / `TriggerExecute`
//!   (`0x20dcc70` / `0x20dcf80` -> `0xac0700` -> `0xac0540`; direct calls, `galaxy-natives-98785.json`);
//! - checked on a call trace of 32 consecutive loops (8000-8031) of snapshot_07: `snapshot_host.py --trace-step
//!   8000:8031 --trace-region ac0000:ac2000` (execute permission swapped between these pages and the rest of the
//!   image), `decomp/scripts/region_trace_tree.py`, sample `testdata/trigger_98785_snapshot07.txt`
//!   (`decomp/scripts/trigger_fixture.py`).
//!
//! The step calls it twice (see `tick.rs`): phase 0 at `0x985857` (`cl = 0`, before the unit pass) and phase 1 at
//! `0x98594d` (`cl = 1`, after it). Three profiler zones, in order:
//! 1. `[ThreadLogic]`: `0xa8ed90` (draws from the RNG in phase 0 on almost every loop: 32 of 32 in the trace);
//!    phase 1 only: `0xaee4e0`, `0xac5fb0`, `0xb4a270(value)` (value decoded from `[0x36e00f8]`/`[0x36e00fc]`
//!    through the table `0x32c1c90` and the mask `0x55555555`).
//! 2. `[EventQueue]`, only when the event queue `[0x3674970]` is not empty: the whole queue is detached (the globals
//!    `[0x3674970]`/`[0x3674978]` cleared, so events raised meanwhile wait for the next pass) and `[0x3674988]` marks
//!    the dispatch as running; every event goes to [`dispatch`] (`0xac0160`) with the trigger list `0x36749b8`;
//!    then every event is unlinked and released (`0xa3a860`), in queue order.
//! 3. `[Update]`: `0x7c7ba0`; phase 1 only: `0xb17c40(0xb17cf0())`.
//!
//! [`dispatch`] (`0xac0160(event, list)`): `0xb17cf0`, `0xb17cc0` (a counter `+= 1`), `0xa3a9a0`, then
//! `0xa3ac00(.., event, list)`; when that allows it, every trigger handle of the list (`handle >> 20` indexes the
//! trigger table `0x3673d40`: blocks of 12 triggers of 0x140 bytes; the slot must hold the same handle, `+8` set) is
//! tried: each of the trigger's events (`+0x128` count, `+0x138` array) is asked `vt+0x48(trigger event, event)`;
//! the first that matches runs the trigger in the `CTrigger::ExecuteWrapper` zone through `0xac0540` (conditions and
//! actions: the Galaxy script). Units created or removed outside the unit pass come from these runs: in the trace
//! the unit grid changed only inside event dispatch of phase 1 (action call `0xa8e190`).

/// A call as the trace sees it: (return address, target), image RVAs.
pub type Call = (u32, u32);

/// Profiler zone calls framing each section.
pub const ZONE_BEGIN: u32 = 0x274b60;
pub const ZONE_ENTER: u32 = 0x274e80;
pub const ZONE_END: u32 = 0x274c90;
/// `[ThreadLogic]`.
pub const THREAD_LOGIC: u32 = 0xa8ed90;
/// Releases one event after the dispatch pass.
pub const RELEASE_EVENT: u32 = 0xa3a860;
/// Runs one trigger (the `TriggerExecute` path); called from [`dispatch`] inside the traced pages.
pub const RUN_TRIGGER: u32 = 0xac0540;
/// The trigger action call that created / removed units in the trace.
pub const TRIGGER_ACTIONS: u32 = 0xa8e190;

/// The fixed head of [`dispatch`] for every event.
pub const DISPATCH_HEAD: [Call; 4] =
    [(0xac017c, 0xb17cf0), (0xac0184, 0xb17cc0), (0xac018e, 0xa3a9a0), (0xac019c, 0xa3ac00)];

/// Direct calls of one `0xac0c90` invocation. `events`: `None` when the queue was empty; otherwise, per queued event,
/// the calls its dispatch made (starting with [`DISPATCH_HEAD`]; the trigger runs inside are not modelled here).
pub fn logic_calls(phase: bool, events: Option<&[Vec<Call>]>) -> Vec<Call> {
    let mut out = vec![(0xac0ced, ZONE_BEGIN), (0xac0d0b, ZONE_ENTER), (0xac0d10, THREAD_LOGIC)];
    if phase {
        out.extend([(0xac0d1a, 0xaee4e0), (0xac0d1f, 0xac5fb0), (0xac0d83, 0xb4a270)]);
    }
    out.push((0xac0d8c, ZONE_END));
    if let Some(events) = events {
        out.extend([(0xac0ddf, ZONE_BEGIN), (0xac0dfa, ZONE_ENTER)]);
        for event in events {
            out.extend_from_slice(event);
        }
        out.extend(std::iter::repeat((0xac0fa7, RELEASE_EVENT)).take(events.len()));
        out.push((0xac102d, ZONE_END));
    }
    out.extend([(0xac1073, ZONE_BEGIN), (0xac108e, ZONE_ENTER), (0xac1093, 0x7c7ba0)]);
    if phase {
        out.extend([(0xac10af, 0xb17cf0), (0xac10b7, 0xb17c40)]);
    }
    out.push((0xac10c0, ZONE_END));
    out
}

/// Splits the dispatch part of a traced invocation into its events: each starts with [`DISPATCH_HEAD`].
pub fn split_events(dispatch: &[Call]) -> Option<Vec<Vec<Call>>> {
    let mut events: Vec<Vec<Call>> = Vec::new();
    let mut i = 0;
    while i < dispatch.len() {
        if dispatch[i..].starts_with(&DISPATCH_HEAD) {
            events.push(DISPATCH_HEAD.to_vec());
            i += DISPATCH_HEAD.len();
        } else {
            events.last_mut()?.push(dispatch[i]);
            i += 1;
        }
    }
    Some(events)
}

// ---------------------------------------------------------------------------------------------------------------
// [сессия sim-host, 2026-12-03] Event dispatch `0xac0160` and the trigger run `0xac0540`, ported from their machine
// code (`dis_func.py`); checked call by call on the 6697 events / 1038 runs of loops 8000-8031 (tests below).

/// The trigger table: `[0x3673d44]` triggers, in blocks of [`TRIGGERS_PER_BLOCK`] records of [`TRIGGER_SIZE`] bytes
/// (block pointers at `0x3673d48 + block * 8`).
pub const TRIGGER_TABLE: u32 = 0x3673d40;
pub const TRIGGERS_PER_BLOCK: u32 = 12;
pub const TRIGGER_SIZE: u32 = 0x140;

/// Index of a trigger handle in the table: `handle >> 20`; handles `0` and `u32::MAX` are skipped
/// (`lea eax, [r9 - 1]; cmp eax, -3; ja skip`). The dispatch also skips an index not below the table's count.
pub fn trigger_index(handle: u32) -> Option<u32> {
    (handle.wrapping_sub(1) <= 0xffff_fffd).then_some(handle >> 20)
}

/// (block, record in the block) of a trigger index.
pub fn trigger_slot(index: u32) -> (u32, u32) {
    (index / TRIGGERS_PER_BLOCK, index % TRIGGERS_PER_BLOCK)
}

/// The fields of a trigger record the dispatch and the run use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trigger {
    /// `+0`: the handle the record holds (a stale handle in an event's list does not match it).
    pub handle: u32,
    /// `+8`: non-zero while the trigger is live.
    pub live: bool,
    /// `+0x120`: the script function run as conditions and actions; `-1` = none.
    pub function: i32,
    /// `+0x128` / `+0x138`: the trigger's events (asked in order by `vt + 0x48`).
    pub events: u32,
    /// `+0xc`: runs counted (flags bit 0).
    pub runs: u32,
    /// `+0x10`: counted runs whose actions returned false.
    pub failures: u32,
    /// `+0x14`: successful runs with flags bit 1; also stored into the thread (`+0x144`).
    pub successes: u32,
}

/// Run flags (`[rdx]` of `0xac0540`): the dispatch passes 3.
pub const RUN_COUNT: u32 = 1;
pub const RUN_COUNT_SUCCESS: u32 = 2;
pub const DISPATCH_RUN_FLAGS: u32 = RUN_COUNT | RUN_COUNT_SUCCESS;

/// Limits checked before a thread is made: depth of the stack of running threads `[0x2f71528]` (`0xa8e7d0`)
/// and the number of threads `[0x364f210]` (`0xa8dee0`).
pub const MAX_RUN_DEPTH: u32 = 0x80;
pub const MAX_THREADS: u32 = 0x400;
/// Error codes reported (`0xac1e10`) when a trigger cannot run.
pub const ERROR_TOO_DEEP: u32 = 0x2008007c;
pub const ERROR_NO_THREAD: u32 = 0x20080084;

/// How one run of `0xac0540` went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunPath {
    /// `function == -1`: nothing called, false.
    NoFunction,
    /// depth >= [`MAX_RUN_DEPTH`]: [`ERROR_TOO_DEEP`] reported, the running thread (`0xa8e600`) gets `+0x20 |= 8`.
    TooDeep,
    /// threads >= [`MAX_THREADS`]: [`ERROR_NO_THREAD`].
    TooManyThreads,
    /// `0xa8ee80` gave no thread: [`ERROR_NO_THREAD`].
    NoThread,
    /// `0xa8ebc0(thread, handle)` failed: [`ERROR_NO_THREAD`], the thread released (`0xa8def0`).
    SetupFailed,
    /// `0xa910b0(thread, context)`, then `0xa8e190(thread, flags, function)` returned this.
    Ran(bool),
}

/// The engine services a trigger run needs (`0xac0540`): the Galaxy threads and the error report.
pub trait TriggerVm {
    type Thread;
    /// `0xa8e7d0`: `[0x2f71528]`.
    fn run_depth(&mut self) -> u32;
    /// `0xa8dee0`: `[0x364f210]`.
    fn thread_count(&mut self) -> u32;
    /// `0xa8ee80`.
    fn new_thread(&mut self) -> Option<Self::Thread>;
    /// `0xa8ebc0(thread, &handle)`.
    fn setup_thread(&mut self, thread: &mut Self::Thread, handle: u32) -> bool;
    /// `0xa8def0`.
    fn release_thread(&mut self, thread: Self::Thread);
    /// `0xa910b0(thread, context)`.
    fn set_context(&mut self, thread: &mut Self::Thread);
    /// `0xa8e190(thread, &flags, function)`: conditions and actions; true when they ran through.
    fn execute(&mut self, thread: &mut Self::Thread, flags: u32, function: i32) -> bool;
    /// `+0x144` of the thread.
    fn set_thread_successes(&mut self, thread: &mut Self::Thread, successes: u32);
    /// `0x280b70` (text buffer of 0x100) + `0xac1e10(trigger, &{code, text})` + `0x280220` when the text was
    /// moved to the heap.
    fn report(&mut self, trigger: &Trigger, code: u32);
    /// `0xa8e600()`: the running thread, if any, gets `+0x20 |= 8`.
    fn mark_running_thread(&mut self);
}

/// `0xac0540(trigger, &flags, context, out)`: run a trigger's conditions and actions on a new thread. The
/// context (`0xa910b0`) and the thread id written to `out` are the caller's business ([`TriggerVm::set_context`]).
pub fn run_trigger<V: TriggerVm>(trigger: &mut Trigger, flags: u32, vm: &mut V) -> RunPath {
    if trigger.function == -1 {
        return RunPath::NoFunction;
    }
    if vm.run_depth() >= MAX_RUN_DEPTH {
        vm.report(trigger, ERROR_TOO_DEEP);
        vm.mark_running_thread();
        return RunPath::TooDeep;
    }
    if vm.thread_count() >= MAX_THREADS {
        vm.report(trigger, ERROR_NO_THREAD);
        return RunPath::TooManyThreads;
    }
    let Some(mut thread) = vm.new_thread() else {
        vm.report(trigger, ERROR_NO_THREAD);
        return RunPath::NoThread;
    };
    if !vm.setup_thread(&mut thread, trigger.handle) {
        vm.report(trigger, ERROR_NO_THREAD);
        vm.release_thread(thread);
        return RunPath::SetupFailed;
    }
    vm.set_context(&mut thread);
    let ok = vm.execute(&mut thread, flags, trigger.function);
    if flags & RUN_COUNT != 0 {
        trigger.runs = trigger.runs.wrapping_add(1);
        if !ok {
            trigger.failures = trigger.failures.wrapping_add(1);
        }
    }
    if flags & RUN_COUNT_SUCCESS != 0 && ok {
        trigger.successes = trigger.successes.wrapping_add(1);
        vm.set_thread_successes(&mut thread, trigger.successes);
    }
    RunPath::Ran(ok)
}

/// Per-loop dispatch statistics (`0xb17cc0(0xb17cf0())`: a record of 3 u32 in a ring at `0x367c420`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DispatchStats {
    /// `+0`: events dispatched.
    pub events: u32,
    /// `+4`: trigger runs.
    pub runs: u32,
    /// `+8`: runs that returned true.
    pub successes: u32,
}

/// What the dispatch asks of the game besides the trigger table.
pub trait DispatchHost: TriggerVm {
    /// `0xa3ac00(0xa3a9a0(), event, list)`: false = the event is not dispatched at all.
    fn accepts(&mut self) -> bool;
    /// `vt + 0x48` of the trigger's event `index`: does it match the dispatched event?
    fn matches(&mut self, trigger: &Trigger, index: u32) -> bool;
    /// `0x7c13e0`: `[[0x34eb420] + 0x948]` when `[0x34eb428]` is set: the trigger debugger is on (it then logs the
    /// event before the run and the run after it, `0xac1c30`); the dispatch then sets up its text buffer of 0x100
    /// (`0x280b70`, released by `0x280220` after the run when it moved to the heap).
    fn debugger(&mut self) -> bool;
    /// `0xac1c30(trigger, text, after)` with the event's text (`vt + 0x50` of the event or `0x7c19e0`).
    fn debug_log(&mut self, trigger: &Trigger, after: bool);
    /// `0x274e80`: profiler zone `CTrigger::ExecuteWrapper`, entered while `[0x3674988]` is set.
    fn enter_execute_zone(&mut self);
}

/// `0xac0160(event, list)`: offers one event to the triggers of `handles` (the list's `+0x10` array, `[list]`
/// entries) in order. A trigger runs at most once per event: on its first matching event.
pub fn dispatch<H: DispatchHost>(
    handles: &[u32],
    triggers: &mut [Trigger],
    stats: &mut DispatchStats,
    host: &mut H,
) {
    stats.events = stats.events.wrapping_add(1);
    if !host.accepts() {
        return;
    }
    for &handle in handles {
        let Some(index) = trigger_index(handle) else { continue };
        let Some(trigger) = triggers.get_mut(index as usize) else { continue };
        if trigger.handle != handle || !trigger.live || trigger.events == 0 {
            continue;
        }
        let Some(_) = (0..trigger.events).find(|&i| host.matches(trigger, i)) else { continue };
        host.enter_execute_zone();
        let debug = host.debugger();
        if debug {
            host.debug_log(trigger, false);
        }
        let path = run_trigger(trigger, DISPATCH_RUN_FLAGS, host);
        let ok = path == RunPath::Ran(true);
        if ok && debug {
            host.debug_log(trigger, true);
        }
        stats.runs = stats.runs.wrapping_add(1);
        if ok {
            stats.successes = stats.successes.wrapping_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Invocation {
        loop_: u32,
        phase: bool,
        calls: Vec<Call>,
        rng: Vec<bool>,
        grid: Vec<bool>,
    }

    fn parse(text: &str) -> Vec<Invocation> {
        let mut out = Vec::new();
        for line in text.lines().filter(|l| l.starts_with("trigger ")) {
            let mut parts = line.split_whitespace().skip(1);
            let loop_ = parts.next().unwrap().parse().unwrap();
            let phase = parts.next().unwrap() == "1";
            let (mut calls, mut rng, mut grid) = (Vec::new(), Vec::new(), Vec::new());
            for item in parts {
                let mut fields = item.split(':');
                let site = u32::from_str_radix(fields.next().unwrap(), 16).unwrap();
                let target = u32::from_str_radix(fields.next().unwrap(), 16).unwrap();
                let flags: Vec<&str> = fields.collect();
                calls.push((site, target));
                rng.push(flags.contains(&"R"));
                grid.push(flags.contains(&"G"));
            }
            out.push(Invocation { loop_, phase, calls, rng, grid });
        }
        out
    }

    /// Plays [`dispatch`] / [`run_trigger`] and writes down the calls the machine code makes for each step, with
    /// the return addresses of `0xac0160` / `0xac0540`. Matcher answers come from the trace.
    struct Recorder {
        calls: Vec<Call>,
        /// (matcher target, matched) in the order the trace asked them.
        answers: std::collections::VecDeque<(u32, bool)>,
    }

    impl TriggerVm for Recorder {
        type Thread = ();
        fn run_depth(&mut self) -> u32 {
            self.calls.push((0xac056f, 0xa8e7d0));
            0
        }
        fn thread_count(&mut self) -> u32 {
            self.calls.push((0xac05e1, 0xa8dee0));
            0
        }
        fn new_thread(&mut self) -> Option<()> {
            self.calls.push((0xac062d, 0xa8ee80));
            Some(())
        }
        fn setup_thread(&mut self, _: &mut (), _: u32) -> bool {
            self.calls.push((0xac064e, 0xa8ebc0));
            true
        }
        fn release_thread(&mut self, _: ()) {
            self.calls.push((0xac0698, 0xa8def0));
        }
        fn set_context(&mut self, _: &mut ()) {
            self.calls.push((0xac06b1, 0xa910b0));
        }
        fn execute(&mut self, _: &mut (), flags: u32, _: i32) -> bool {
            assert_eq!(flags, DISPATCH_RUN_FLAGS);
            self.calls.push((0xac06c3, TRIGGER_ACTIONS));
            true
        }
        fn set_thread_successes(&mut self, _: &mut (), _: u32) {}
        fn report(&mut self, _: &Trigger, _: u32) {
            let sites = match self.calls.last().map(|c| c.1) {
                Some(0xa8e7d0) => (0xac0590, 0xac059d),
                Some(0xa8ebc0) => (0xac066c, 0xac0679),
                _ => (0xac0602, 0xac060f),
            };
            self.calls.extend([(sites.0, 0x280b70), (sites.1, 0xac1e10)]);
        }
        fn mark_running_thread(&mut self) {
            self.calls.push((0xac05b9, 0xa8e600));
        }
    }

    impl DispatchHost for Recorder {
        fn accepts(&mut self) -> bool {
            self.calls.extend([(0xac018e, 0xa3a9a0), (0xac019c, 0xa3ac00)]);
            true
        }
        fn matches(&mut self, _: &Trigger, _: u32) -> bool {
            let (target, matched) = self.answers.pop_front().expect("the trace asked no more");
            self.calls.push((0xac02a4, target));
            matched
        }
        fn debugger(&mut self) -> bool {
            self.calls.extend([(0xac032f, 0x7c13e0), (0xac0349, 0x280b70)]);
            false
        }
        fn debug_log(&mut self, _: &Trigger, _: bool) {
            unreachable!("the debugger is off in the replay")
        }
        fn enter_execute_zone(&mut self) {
            self.calls.push((0xac0328, ZONE_ENTER));
        }
    }

    /// One traced event rebuilt by [`dispatch`]: the matcher calls (`0xac02a4`) are its questions, a match being
    /// the one followed by the `ExecuteWrapper` zone. Triggers that never matched cannot be told apart in the trace
    /// (each is given one event of its own: the calls are the same); a matched trigger gets the matchers since the
    /// previous run.
    fn rebuild_event(event: &[Call]) -> Vec<Call> {
        let mut answers = std::collections::VecDeque::new();
        let mut triggers = vec![Trigger::default()]; // index 0: handle 0 is never looked up
        let mut asked = 0;
        for (i, &(site, target)) in event.iter().enumerate() {
            if site != 0xac02a4 {
                continue;
            }
            let matched = event.get(i + 1) == Some(&(0xac0328, ZONE_ENTER));
            answers.push_back((target, matched));
            asked += 1;
            if matched {
                let index = triggers.len() as u32;
                triggers.push(Trigger { handle: index << 20, live: true, function: 1, events: asked, ..Default::default() });
                asked = 0;
            }
        }
        for _ in 0..asked {
            let index = triggers.len() as u32;
            triggers.push(Trigger { handle: index << 20, live: true, function: 1, events: 1, ..Default::default() });
        }
        let handles: Vec<u32> = triggers[1..].iter().map(|t| t.handle).collect();
        let mut recorder = Recorder { calls: vec![(0xac017c, 0xb17cf0), (0xac0184, 0xb17cc0)], answers };
        let mut stats = DispatchStats::default();
        dispatch(&handles, &mut triggers, &mut stats, &mut recorder);
        assert!(recorder.answers.is_empty());
        let runs = event.iter().filter(|c| c.1 == TRIGGER_ACTIONS).count() as u32;
        assert_eq!((stats.events, stats.runs, stats.successes), (1, runs, runs));
        assert!(triggers.iter().all(|t| t.runs == t.successes && t.failures == 0));
        recorder.calls
    }

    /// The error paths of [`run_trigger`], from the machine code of `0xac0540` (the traces show only `Ran`).
    #[test]
    fn trigger_run_paths() {
        struct Limits(u32, u32, bool, bool, Recorder);
        impl TriggerVm for Limits {
            type Thread = ();
            fn run_depth(&mut self) -> u32 {
                self.4.run_depth();
                self.0
            }
            fn thread_count(&mut self) -> u32 {
                self.4.thread_count();
                self.1
            }
            fn new_thread(&mut self) -> Option<()> {
                self.4.new_thread();
                self.2.then_some(())
            }
            fn setup_thread(&mut self, t: &mut (), h: u32) -> bool {
                self.4.setup_thread(t, h);
                self.3
            }
            fn release_thread(&mut self, t: ()) {
                self.4.release_thread(t)
            }
            fn set_context(&mut self, t: &mut ()) {
                self.4.set_context(t)
            }
            fn execute(&mut self, t: &mut (), f: u32, n: i32) -> bool {
                self.4.execute(t, f, n);
                false
            }
            fn set_thread_successes(&mut self, _: &mut (), _: u32) {}
            fn report(&mut self, t: &Trigger, c: u32) {
                self.4.report(t, c)
            }
            fn mark_running_thread(&mut self) {
                self.4.mark_running_thread()
            }
        }
        let run = |depth, threads, thread, setup, function| {
            let mut vm = Limits(depth, threads, thread, setup, Recorder { calls: Vec::new(), answers: Default::default() });
            let mut trigger = Trigger { function, ..Default::default() };
            let path = run_trigger(&mut trigger, DISPATCH_RUN_FLAGS, &mut vm);
            (path, vm.4.calls, (trigger.runs, trigger.failures, trigger.successes))
        };
        assert_eq!(run(0, 0, true, true, -1), (RunPath::NoFunction, vec![], (0, 0, 0)));
        assert_eq!(run(0x80, 0, true, true, 1), (RunPath::TooDeep,
            vec![(0xac056f, 0xa8e7d0), (0xac0590, 0x280b70), (0xac059d, 0xac1e10), (0xac05b9, 0xa8e600)], (0, 0, 0)));
        assert_eq!(run(0x7f, 0x400, true, true, 1).0, RunPath::TooManyThreads);
        assert_eq!(run(0, 0, false, true, 1).1.last(), Some(&(0xac060f, 0xac1e10)));
        assert_eq!(run(0, 0, true, false, 1), (RunPath::SetupFailed, vec![(0xac056f, 0xa8e7d0), (0xac05e1, 0xa8dee0),
            (0xac062d, 0xa8ee80), (0xac064e, 0xa8ebc0), (0xac066c, 0x280b70), (0xac0679, 0xac1e10),
            (0xac0698, 0xa8def0)], (0, 0, 0)));
        assert_eq!(run(0, 0, true, true, 1).2, (1, 1, 0)); // actions returned false: counted as a failure
        assert_eq!(trigger_index(0), None);
        assert_eq!(trigger_index(u32::MAX), None);
        assert_eq!(trigger_index(0x0050_0003), Some(5));
        assert_eq!(trigger_slot(25), (2, 1));
    }

    /// Rebuilds every invocation from its phase and its events and compares call by call; checks where the RNG
    /// and the unit grid changed.
    fn check(invocations: &[Invocation]) -> (usize, usize) {
        let (mut events_total, mut grid_runs) = (0, 0);
        for inv in invocations {
            let head = 3 + if inv.phase { 3 } else { 0 } + 1;
            let queue_open = inv.calls.get(head) == Some(&(0xac0ddf, ZONE_BEGIN));
            let events = if queue_open {
                let end = inv.calls.iter().position(|&c| c == (0xac0fa7, RELEASE_EVENT)).expect("releases");
                Some(split_events(&inv.calls[head + 2..end]).expect("dispatch starts with an event"))
            } else {
                None
            };
            let rebuilt = logic_calls(inv.phase, events.as_deref());
            assert_eq!(rebuilt, inv.calls, "loop {} phase {}", inv.loop_, inv.phase);
            for event in events.iter().flatten() {
                assert_eq!(&rebuild_event(event), event, "loop {} phase {}", inv.loop_, inv.phase);
            }
            events_total += events.as_ref().map_or(0, Vec::len);
            // RNG: only [ThreadLogic] 0xa8ed90 or calls inside event dispatch; unit grid: only inside dispatch
            let dispatch = |i: usize| queue_open && i >= head + 2 && inv.calls[i].1 != RELEASE_EVENT
                && inv.calls[i].0 < 0xac0c90;
            for (i, &call) in inv.calls.iter().enumerate() {
                if inv.rng[i] {
                    assert!(call == (0xac0d10, THREAD_LOGIC) || dispatch(i), "loop {} RNG at {:x?}", inv.loop_, call);
                }
                if inv.grid[i] {
                    assert!(dispatch(i) && call.1 == TRIGGER_ACTIONS, "loop {} grid at {:x?}", inv.loop_, call);
                    grid_runs += 1;
                }
            }
        }
        (events_total, grid_runs)
    }

    const SAMPLE: &str = include_str!("../testdata/trigger_98785_snapshot07.txt");

    #[test]
    fn trigger_logic_matches_the_traced_loops() {
        let invocations = parse(SAMPLE);
        assert_eq!(invocations.len(), 6);
        let (events, grid_runs) = check(&invocations);
        assert!(events > 300, "{events}");
        assert_eq!(grid_runs, 2); // loops 8016 and 8024: units created / removed by trigger actions
    }

    /// The whole window: `TRIGGER_FIXTURE=<trigger_fixture.py output without --loops>`.
    #[test]
    fn trigger_logic_matches_a_full_fixture() {
        let Ok(path) = std::env::var("TRIGGER_FIXTURE") else { return };
        let invocations = parse(&std::fs::read_to_string(path).unwrap());
        let (events, grid_runs) = check(&invocations);
        eprintln!("{} invocations, {events} events, grid changed in {grid_runs} trigger action calls", invocations.len());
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
