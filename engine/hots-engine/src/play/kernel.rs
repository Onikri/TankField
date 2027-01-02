//! Threads, fibers and what they wait for, for a client that is started from its program (boot.rs) and makes them itself.
//! One thread of the engine runs at a time, on a fiber of the player's, and gives way only where it waits; the clock moves when
//! nobody can go on. So every start runs the same way.
use super::{call, state, stop, system::{machine, Machine, Map}, CHAIN, DEPTH};
use crate::rt::*;
use std::collections::HashMap;

#[link(name = "kernel32")]
extern "system" {
    fn ConvertThreadToFiberEx(data: u64, flags: u32) -> u64;
    fn CreateFiberEx(commit: usize, reserve: usize, flags: u32, start: unsafe extern "system" fn(u64), data: u64) -> u64;
    fn SwitchToFiber(fiber: u64);
    fn DeleteFiber(fiber: u64);
}
/// The client was started by the player: its threads exist.
pub static mut ON: bool = false;

/// A stack with what the ports keep beside it: a thread's own, or a fiber the engine made.
#[derive(Default)]
struct Context { fiber: u64, sp: u64, rax: u64, xmm: [u128; 6], tail: bool, chain: Vec<u32>, start: u64, data: u64, stack: u64, thread: usize, borrowed: Option<super::borrowed::Kept> }
#[derive(Debug)]
enum Object { Event { stays: bool, set: bool }, Semaphore { count: i64, most: i64 }, Mutex { owner: u32, depth: u32 }, Thread(usize), Mapping { file: u64, size: u64, at: u64 }, Other(&'static str) }
#[derive(Debug, Clone)]
enum Wait { Handles(Vec<u64>, bool), Section(u64), Condition(u64, bool), Exclusive(u64), Shared(u64), Time }
struct Thread { id: u32, context: usize, slots: Map<u32, u64>, fiber_slots: Map<u32, u64>, blocks: Vec<u64>, block: u64, error: u32, wait: Option<(Wait, Option<u64>)>, result: u32, held: u32, done: Option<u32>, start: u64,
    /// Sleeps by the real clock: the engine's stands between the loops of the match (sound.rs).
    real: bool }
#[derive(Default)]
pub struct Kernel { contexts: Vec<Context>, threads: Vec<Thread>, now: usize, objects: Map<u64, Object>, named: HashMap<String, u64>, handles: u64, slots: u32, polls: u32 }
static mut KERNEL: Option<Kernel> = None;
fn kernel() -> &'static mut Kernel { unsafe { KERNEL.get_or_insert_with(Default::default) } }

impl Kernel {
    fn add(&mut self, o: Object) -> u64 { self.handles += 4; let h = 0x1000_0000 + self.handles; self.objects.insert(h, o); h }
    /// Takes what is waited for, when it is there.
    fn take(&mut self, wait: &Wait, thread: usize) -> Option<u32> {
        match wait {
            Wait::Time => None,
            Wait::Section(at) => unsafe { (r64(at + 0x10) == 0).then_some(0) },
            Wait::Condition(_, woken) => woken.then_some(0),
            // a slim lock: 0 free, 1 held by one, 16 for each that shares it
            Wait::Exclusive(at) => unsafe { (r64(*at) == 0).then(|| { w64(*at, 1); 0 }) },
            Wait::Shared(at) => unsafe { (r64(*at) != 1).then(|| { w64(*at, r64(*at) + 16); 0 }) },
            Wait::Handles(list, all) => {
                let id = self.threads[thread].id;
                let there = |k: &Kernel, h: &u64| match k.objects.get(h) {
                    Some(Object::Event { set, .. }) => *set,
                    Some(Object::Semaphore { count, .. }) => *count > 0,
                    Some(Object::Mutex { owner, .. }) => *owner == 0 || *owner == id,
                    Some(Object::Thread(t)) => k.threads[*t].done.is_some(),
                    _ => false,
                };
                let k = if *all { list.iter().all(|h| there(self, h)).then_some(0) } else { list.iter().position(|h| there(self, h)) }?;
                for h in if *all { &list[..] } else { &list[k..=k] } {
                    match self.objects.get_mut(h) {
                        Some(Object::Event { stays: false, set }) => *set = false,
                        Some(Object::Semaphore { count, .. }) => *count -= 1,
                        Some(Object::Mutex { owner, depth }) => { *owner = id; *depth += 1 }
                        _ => {}
                    }
                }
                Some(k as u32)
            }
        }
    }
    pub fn standing(&self) -> String {
        self.threads.iter().enumerate().filter(|(_, t)| t.done.is_none()).map(|(k, t)| {
            let chain: Vec<String> = self.contexts[t.context].chain.iter().rev().take(6).map(|r| format!("{r:x}")).collect();
            format!("\n  thread {k} (start {:x}){}{}: {:?} at {}", t.start.wrapping_sub(unsafe { BASE }), if k == self.now { ", runs" } else { "" }, if t.held > 0 { ", held" } else { "" }, t.wait, chain.join(" < "))
        }).collect()
    }
}
/// Everything the kernel is, in pieces that can be compared (memo.rs): name, words.
pub unsafe fn described() -> Vec<(&'static str, String)> {
    let k = kernel();
    let slots = |m: &Map<u32, u64>| super::system::sorted(m);
    let contexts = k.contexts.iter().enumerate().filter(|(i, _)| *i != k.threads[k.now].context).map(|(i, c)| format!("{i}: {:x} {:x?} {} {:x?} {:x} {:x} {:x} {}\n", c.sp, c.xmm, c.tail, c.chain, c.start, c.data, c.stack, c.thread)).collect();
    let threads = k.threads.iter().enumerate().map(|(i, t)| {
        let wait = match &t.wait { Some((w, u)) => format!("{w:x?} {u:x?}"), None => "-".into() };
        format!("{i}{}: {:x} {} {:x?} {:x?} {:x?} {} {wait} {} {} {:?} {:x} {}\n", if i == k.now { " runs" } else { "" }, t.id, t.context, slots(&t.slots), slots(&t.fiber_slots), t.blocks.iter().filter(|b| **b != 0).collect::<Vec<_>>(), t.error, t.result, t.held, t.done, t.start, t.real)
    }).collect();
    let mut objects: Vec<_> = k.objects.iter().collect();
    objects.sort_by_key(|o| *o.0);
    let mut named: Vec<_> = k.named.iter().collect();
    named.sort();
    vec![("contexts", contexts), ("threads", threads), ("objects", objects.iter().map(|o| format!("{o:x?}\n")).collect()), ("named", format!("{named:x?}")), ("numbers", format!("{} {} {} {}", k.now, k.handles, k.slots, k.contexts.len())), ("polls", k.polls.to_string()), ("shared", format!("{SHARED:x?}"))]
}
/// The native stacks of all who do not run, from where each was left, and the registers it kept: context, address, bytes (a fiber's block: +0x10
/// its stack's upper end, +0x30 the registers, a CONTEXT, among them rsp at +0x98).
pub unsafe fn native_stacks() -> Vec<(usize, u64, Vec<u8>)> {
    let k = kernel();
    k.contexts.iter().enumerate().filter(|(i, c)| *i != k.threads[k.now].context && c.fiber != 0).flat_map(|(i, c)| {
        let (top, sp) = (r64(c.fiber + 0x10), r64(c.fiber + 0x30 + 0x98));
        [(sp, top - sp), (c.fiber + 0x30, 0x4d0)].map(|(at, n)| (i, at, std::slice::from_raw_parts(at as *const u8, n as usize).to_vec()))
    }).collect()
}
/// What a step of the start may change of the kernel (memo.rs): all but who there is. Err: it cannot be kept.
pub unsafe fn kept() -> Result<Vec<u64>, String> {
    let k = kernel();
    let (mut w, here) = (vec![k.now as u64, k.handles, k.slots as u64, k.polls as u64], k.threads[k.now].context);
    for (i, c) in k.contexts.iter().enumerate().filter(|(i, _)| *i != here) {
        if c.borrowed.is_some() && std::env::var_os("PLAY_TRANSLATION").is_some() { return Err("the translation runs".into()) }
        w.extend([i as u64, c.sp, c.tail as u64, c.chain.len() as u64]); // not rax: who waits gets it from what he waits for
        w.extend(c.xmm.iter().flat_map(|x| [*x as u64, (*x >> 64) as u64]));
        w.extend(c.chain.iter().map(|r| *r as u64));
    }
    for t in &k.threads {
        w.extend([t.context as u64, t.error as u64, t.result as u64, t.held as u64, t.done.is_some() as u64, t.done.unwrap_or(0) as u64]);
        for of in [&t.slots, &t.fiber_slots] { let all = super::system::sorted(of); w.push(all.len() as u64); for (a, b) in all { w.extend([a as u64, b]) } }
        let Some((wait, until)) = &t.wait else { w.push(0); continue };
        w.extend([1, until.is_some() as u64, until.unwrap_or(0)]);
        match wait {
            Wait::Handles(list, all) => { w.extend([0, *all as u64, list.len() as u64]); w.extend(list) }
            Wait::Section(at) => w.extend([1, *at]), Wait::Condition(at, woken) => w.extend([2, *at, *woken as u64]), Wait::Exclusive(at) => w.extend([3, *at]), Wait::Shared(at) => w.extend([4, *at]), Wait::Time => w.push(5),
        }
    }
    let mut objects: Vec<_> = k.objects.iter().collect();
    objects.sort_by_key(|o| *o.0);
    w.push(objects.len() as u64);
    for (h, o) in objects {
        w.push(*h);
        w.extend(match o {
            Object::Event { stays, set } => [0, *stays as u64, *set as u64, 0], Object::Semaphore { count, most } => [1, *count as u64, *most as u64, 0], Object::Mutex { owner, depth } => [2, *owner as u64, *depth as u64, 0],
            Object::Thread(t) => [3, *t as u64, 0, 0], Object::Mapping { file, size, at } => [4, *file, *size, *at], Object::Other("timer") => [5, 0, 0, 0], Object::Other(what) => return Err(format!("an object {what}")),
        });
    }
    Ok(w)
}
pub unsafe fn becomes(words: &[u64]) {
    let (k, mut w) = (kernel(), words.iter().copied());
    let mut n = || w.next().expect("a kernel");
    (k.now, k.handles, k.slots, k.polls) = (n() as usize, n(), n() as u32, n() as u32);
    let here = k.threads[k.now].context;
    for i in (0..k.contexts.len()).filter(|i| *i != here) {
        let c = &mut k.contexts[i];
        if n() != i as u64 { stop("a kept kernel has other stacks") }
        (c.sp, c.tail) = (n(), n() != 0);
        let depth = n();
        for x in &mut c.xmm { *x = n() as u128 | (n() as u128) << 64 }
        c.chain = (0..depth).map(|_| n() as u32).collect();
    }
    for t in &mut k.threads {
        (t.context, t.error, t.result, t.held) = (n() as usize, n() as u32, n() as u32, n() as u32);
        let done = (n(), n() as u32);
        t.done = (done.0 != 0).then_some(done.1);
        t.slots = (0..n()).map(|_| (n() as u32, n())).collect();
        t.fiber_slots = (0..n()).map(|_| (n() as u32, n())).collect();
        t.wait = if n() == 0 { None } else {
            let until = (n(), n());
            let wait = match n() { 0 => { let (all, count) = (n() != 0, n()); Wait::Handles((0..count).map(|_| n()).collect(), all) } 1 => Wait::Section(n()), 2 => Wait::Condition(n(), n() != 0), 3 => Wait::Exclusive(n()), 4 => Wait::Shared(n()), _ => Wait::Time };
            Some((wait, (until.0 != 0).then_some(until.1)))
        };
    }
    k.objects = (0..n()).map(|_| (n(), match [n(), n(), n(), n()] {
        [0, stays, set, _] => Object::Event { stays: stays != 0, set: set != 0 }, [1, count, most, _] => Object::Semaphore { count: count as i64, most: most as i64 }, [2, owner, depth, _] => Object::Mutex { owner: owner as u32, depth: depth as u32 },
        [3, t, ..] => Object::Thread(t as usize), [4, file, size, at] => Object::Mapping { file, size, at }, _ => Object::Other("timer"),
    })).collect();
}
pub fn standing() -> String { if unsafe { ON } { kernel().standing() } else { String::new() } }

static NOT_YET: super::borrowed::Kept = super::borrowed::NONE;
unsafe fn leave(context: usize) {
    let c = &mut kernel().contexts[context];
    (c.sp, c.rax, c.xmm, c.tail) = (SP, RAX, XMM, TAIL);
    c.chain.clear();
    c.chain.extend_from_slice(&CHAIN[..DEPTH]);
    c.borrowed = Some(super::borrowed::leave());
}
unsafe fn come(context: usize) {
    let c = &kernel().contexts[context];
    (SP, RAX, XMM, TAIL, DEPTH) = (c.sp, c.rax, c.xmm, c.tail, c.chain.len());
    CHAIN[..DEPTH].copy_from_slice(&c.chain);
    super::borrowed::come(c.borrowed.as_ref().unwrap_or(&NOT_YET));
}
/// The other stack goes on; this returns when somebody comes back to the one that runs now.
unsafe fn change(from: usize, to: usize) {
    leave(from);
    come(to);
    SwitchToFiber(kernel().contexts[to].fiber);
}
unsafe fn enter_thread(to: usize) {
    let (k, m) = (kernel(), machine());
    let from = k.now;
    if from == to { return }
    let t = &mut k.threads[from];
    std::mem::swap(&mut t.slots, &mut m.slots);
    std::mem::swap(&mut t.fiber_slots, &mut m.fiber_slots);
    t.error = m.error;
    let left = t.context;
    k.now = to;
    let t = &mut k.threads[to];
    std::mem::swap(&mut t.slots, &mut m.slots);
    std::mem::swap(&mut t.fiber_slots, &mut m.fiber_slots);
    (m.error, m.thread, TLS, THREAD) = (t.error, t.id, t.blocks.as_ptr() as u64, t.block);
    let entered = t.context;
    change(left, entered);
}
// When a script yields for sound, only the real-time threads may run
// before it resumes. In particular no other game script can re-enter it.
static mut AUDIO_RETURN: Option<usize> = None;
/// Finds who can go on, this thread the last.
unsafe fn schedule() {
    loop {
        let (k, m) = (kernel(), machine());
        let n = k.threads.len();
        for i in 1..=n {
            let t = (k.now + i) % n;
            if AUDIO_RETURN.is_some_and(|owner| owner != t && !k.threads[t].real) { continue }
            if k.threads[t].done.is_some() || k.threads[t].held > 0 { continue }
            let result = match k.threads[t].wait.clone() {
                None => Some(k.threads[t].result),
                Some((w, until)) => k.take(&w, t).or_else(|| until.filter(|u| *u <= if k.threads[t].real { real_time() } else { m.filetime }).map(|_| 0x102)),
            };
            if let Some(r) = result {
                k.threads[t].wait = None;
                k.threads[t].result = r;
                return enter_thread(t);
            }
        }
        match k.threads.iter().filter(|t| t.done.is_none() && t.held == 0 && !t.real).filter_map(|t| t.wait.as_ref().and_then(|w| w.1)).min() {
            Some(u) => super::system::advance(((u - m.filetime + 9_999) / 10_000) as u32),
            None if k.threads.iter().any(|t| t.done.is_none() && t.held == 0 && t.real && t.wait.as_ref().is_some_and(|w| w.1.is_some())) => std::thread::sleep(std::time::Duration::from_millis(1)),
            None => stop("every thread waits for another"),
        }
    }
}
unsafe fn wait(w: Wait, ms: u32) -> u32 {
    let (k, m) = (kernel(), machine());
    if let Some(r) = k.take(&w, k.now) { return r }
    let now = k.now;
    let until = if ms == u32::MAX { None } else { Some(if k.threads[now].real { real_time() } else { m.filetime } + ms as u64 * 10_000) };
    k.threads[now].wait = Some((w, until));
    schedule();
    let k = kernel();
    k.threads[k.now].result
}
/// The real clock, in 100 ns.
fn real_time() -> u64 {
    static SINCE: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    SINCE.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64 / 100
}
/// The client is being started: nobody hears or sees anything yet, so all threads sleep by the engine's clock and every start runs the same
/// way (memo.rs relies on it). `has_started`: from here on the real clock counts for those that asked for it.
pub static mut STARTS: bool = true;
static mut REAL: Vec<usize> = Vec::new();
/// The running thread is one that sleeps by the real clock.
pub unsafe fn is_real() { let k = kernel(); let now = k.now; if STARTS { REAL.push(now) } else { k.threads[now].real = true } }
pub unsafe fn has_started() {
    if !std::mem::replace(&mut STARTS, false) { return }
    let (k, now) = (kernel(), machine().filetime);
    for t in REAL.drain(..) {
        k.threads[t].real = true;
        if let Some((_, Some(until))) = &mut k.threads[t].wait { *until = real_time() + until.saturating_sub(now) }
    }
    super::memo::ends();
    super::sound::has_started();
}
/// Those have slept long enough: they get their turn.
pub unsafe fn real_ones_go_on() {
    let (k, now) = (kernel(), real_time());
    if ON && k.threads.iter().any(|t| t.real && t.done.is_none() && t.held == 0 && t.wait.as_ref().is_some_and(|w| w.1.is_some_and(|u| u <= now))) { give_way() }
}
/// A long script or load can run for much longer than the output buffer.
/// Give the mixer a turn, preserving the game's clock and scheduling order.
pub unsafe fn audio_slice() {
    if !ON || STARTS || AUDIO_RETURN.is_some() { return }
    let k = kernel();
    let owner = k.now;
    if k.threads.get(owner).is_none_or(|t| t.real || t.held != 0) { return }
    AUDIO_RETURN = Some(owner);
    real_ones_go_on();
    AUDIO_RETURN = None;
}
/// When the mixer had its last turn, by the processor's counter, and the longest wait since `longest` was asked, with who kept it waiting.
static mut TURN: u64 = 0;
static mut KEPT: (u64, [u32; 8]) = (0, [0; 8]);
/// Whatever the engine works on, it asks the system for something again and again: there the mixer gets its turn when the last one is some
/// milliseconds ago. A picture that takes long (models that are seen for the first time, a unit's birth) is no reason for a hole in the sound.
#[inline]
pub unsafe fn breath() {
    const SOME: u64 = 10_000_000; // 3 to 5 ms
    let now = core::arch::x86_64::_rdtsc();
    if now.wrapping_sub(TURN) < SOME { return }
    turn(now)
}
#[cold]
unsafe fn turn(now: u64) {
    if !ON || STARTS || AUDIO_RETURN.is_some() { return }
    let k = kernel();
    if k.threads.get(k.now).is_none_or(|t| t.real || t.held != 0) { return }
    let waited = now.wrapping_sub(TURN);
    if TURN != 0 && waited > KEPT.0 { KEPT = (waited, std::array::from_fn(|n| if super::DEPTH > n { super::CHAIN[(super::DEPTH - 1 - n).min(4095)] } else { 0 })) }
    audio_slice();
    TURN = core::arch::x86_64::_rdtsc();
}
/// The longest time without a turn since the last question, in the processor's counts, and the functions that ran then, the innermost first.
pub unsafe fn longest() -> (u64, [u32; 8]) { std::mem::replace(&mut *std::ptr::addr_of_mut!(KEPT), (0, [0; 8])) }
/// The others may run once.
pub unsafe fn give_way() { let k = kernel(); let now = k.now; k.threads[now].wait = Some((Wait::Time, Some(if k.threads[now].real { 0 } else { machine().filetime }))); schedule() }
pub unsafe fn sleep(ms: u32) { if ms == 0 { give_way() } else { wait(Wait::Time, ms); } }
/// Asking the clock again and again is a way of waiting too.
pub unsafe fn polled() {
    machine().filetime += 1;
    let k = kernel();
    k.polls += 1;
    if k.polls % 4096 == 0 { super::system::advance(1); give_way() }
    else if k.polls % 128 == 0 { audio_slice() }
}
/// A loop that waits for what another thread writes.
unsafe fn paused() {
    let k = kernel();
    k.polls += 1;
    if k.polls % 256 == 0 { super::system::advance(1) }
    give_way()
}

unsafe fn stack(size: u64) -> u64 {
    let at = state::room(size as usize, 0x3000, 4);
    if at == 0 { stop("no memory for a thread's stack") }
    at + size - 0x1000
}
unsafe extern "system" fn begin(context: u64) {
    let c = &kernel().contexts[context as usize];
    let (start, data, thread) = (c.start, c.data, c.thread);
    let k = kernel();
    if thread == usize::MAX { // a fiber of the engine
        super::live::caught(|| call(Target::Address(start), &[data]));
        stop("a fiber of the engine returned from its function");
    }
    super::boot::thread_callbacks(2);
    let r = super::live::caught(|| call(Target::Address(start), &[data])) as u32;
    end_thread(k.now, r)
}
unsafe fn end_thread(t: usize, result: u32) -> ! {
    super::boot::thread_callbacks(3);
    kernel().threads[t].done = Some(result);
    schedule();
    stop("a thread that has ended runs")
}
unsafe fn new_context(start: u64, data: u64, size: u64, thread: usize) -> usize {
    let k = kernel();
    let index = k.contexts.len();
    let fiber = CreateFiberEx(0x10000, if size > 0x40_0000 { 1 << 30 } else { 128 << 20 }, 0, begin, index as u64);
    if fiber == 0 { stop("no memory for a thread") }
    let top = stack(size);
    k.contexts.push(Context { fiber, sp: top, start, data, stack: top + 0x1000 - size, thread, ..Default::default() });
    index
}
/// The running thread becomes the client's first one.
pub unsafe fn start(stack_size: u64) {
    ON = true;
    PAUSE = paused;
    let (k, m) = (kernel(), machine());
    k.handles = 0x100;
    let fiber = ConvertThreadToFiberEx(0, 0);
    let top = stack(stack_size);
    k.contexts.push(Context { fiber, sp: top, stack: top + 0x1000 - stack_size, ..Default::default() });
    m.thread = 0x1000;
    let blocks = super::boot::thread_blocks();
    TLS = blocks.as_ptr() as u64;
    THREAD = super::boot::thread_block(m.thread, top - stack_size, top);
    k.threads.push(Thread { id: m.thread, block: THREAD, context: 0, slots: Map::default(), fiber_slots: Map::default(), blocks, error: 0, wait: None, result: 0, held: 0, done: None, start: BASE, real: false });
    SP = top;
}

unsafe fn told(overlapped: u64) {
    if overlapped != 0 { if let Some(Object::Event { set, .. }) = kernel().objects.get_mut(&(r64(overlapped + 0x18) & !1)) { *set = true } }
}
unsafe fn name_of(at: u64, wide: bool) -> Option<String> {
    if at == 0 { return None }
    Some(if wide { super::disk::wide_text(at) } else { std::ffi::CStr::from_ptr(at as *const i8).to_string_lossy().into_owned() })
}
unsafe fn named(m: &mut Machine, name: Option<String>, make: impl FnOnce() -> Object) -> u64 {
    let k = kernel();
    m.error = 0;
    if let Some(n) = &name { if let Some(h) = k.named.get(n) { m.error = 183; return *h } }
    let h = k.add(make());
    if let Some(n) = name { k.named.insert(n, h); }
    h
}
type Answer = unsafe fn(&mut Machine, &[u64; 16]) -> u64;
/// These go before the answers of system.rs while the client's own threads exist.
pub fn answer(name: &str) -> Option<Answer> {
    #[allow(unused_unsafe)]
    Some(unsafe { match name {
        "CreateEventA" => |m, a| { let n = name_of(a[3], false); named(m, n, || Object::Event { stays: a[1] as u32 != 0, set: a[2] as u32 != 0 }) },
        "CreateEventW" => |m, a| { let n = name_of(a[3], true); named(m, n, || Object::Event { stays: a[1] as u32 != 0, set: a[2] as u32 != 0 }) },
        "CreateSemaphoreW" | "CreateSemaphoreExW" => |m, a| { let n = name_of(a[3], true); named(m, n, || Object::Semaphore { count: a[1] as i32 as i64, most: a[2] as i32 as i64 }) },
        "CreateMutexA" => |m, a| { let (n, id) = (name_of(a[2], false), m.thread); named(m, n, || Object::Mutex { owner: if a[1] as u32 != 0 { id } else { 0 }, depth: (a[1] as u32 != 0) as u32 }) },
        "CreateMutexW" => |m, a| { let (n, id) = (name_of(a[2], true), m.thread); named(m, n, || Object::Mutex { owner: if a[1] as u32 != 0 { id } else { 0 }, depth: (a[1] as u32 != 0) as u32 }) },
        "OpenMutexW" | "OpenEventW" => |m, a| match kernel().named.get(&name_of(a[2], true).unwrap_or_default()) { Some(h) => *h, None => { m.error = 2; 0 } },
        "OpenEventA" => |m, a| match kernel().named.get(&name_of(a[2], false).unwrap_or_default()) { Some(h) => *h, None => { m.error = 2; 0 } },
        "CreateWaitableTimerA" => |_, _| kernel().add(Object::Other("timer")),
        // a read that would go on beside the thread is done at once; who waits for its event is told
        "ReadFile" => |m, a| { let r = super::disk::read(m, a); told(a[4]); r },
        "WriteFile" => |m, a| { let r = super::disk::write(m, a); told(a[4]); r },
        "GetOverlappedResult" => |_, a| { w32(a[2], r64(a[1] + 8) as u32); 1 },
        "SetEvent" => |m, a| match kernel().objects.get_mut(&a[0]) { Some(Object::Event { set, .. }) => { *set = true; 1 } _ => { m.error = 6; 0 } },
        "ResetEvent" => |m, a| match kernel().objects.get_mut(&a[0]) { Some(Object::Event { set, .. }) => { *set = false; 1 } _ => { m.error = 6; 0 } },
        "ReleaseSemaphore" => |m, a| match kernel().objects.get_mut(&a[0]) {
            Some(Object::Semaphore { count, most }) => {
                if *count + a[1] as i32 as i64 > *most { m.error = 298; return 0 }
                if a[2] != 0 { w32(a[2], *count as u32) }
                *count += a[1] as i32 as i64; 1
            }
            _ => { m.error = 6; 0 }
        },
        "ReleaseMutex" => |m, a| match kernel().objects.get_mut(&a[0]) {
            Some(Object::Mutex { owner, depth }) if *owner == m.thread => { *depth -= 1; if *depth == 0 { *owner = 0 } 1 }
            _ => { m.error = 288; 0 }
        },
        "WaitForSingleObject" | "WaitForSingleObjectEx" => |m, a| {
            if !kernel().objects.contains_key(&a[0]) { m.error = 6; return u32::MAX as u64 }
            wait(Wait::Handles(vec![a[0]], false), a[1] as u32) as u64
        },
        "WaitForMultipleObjects" => |m, a| {
            let list: Vec<u64> = (0..a[0] as u32 as u64).map(|k| r64(a[1] + 8 * k)).collect();
            if list.iter().any(|h| !kernel().objects.contains_key(h)) { m.error = 6; return u32::MAX as u64 }
            wait(Wait::Handles(list, a[2] as u32 != 0), a[3] as u32) as u64
        },
        "RtlEnterCriticalSection" | "EnterCriticalSection" => |_, a| { // LockCount +8, RecursionCount +0xc, OwningThread +0x10
            let id = machine().thread as u64;
            if r64(a[0] + 0x10) != 0 && r64(a[0] + 0x10) != id { wait(Wait::Section(a[0]), u32::MAX); }
            let again = if r64(a[0] + 0x10) == id { r32(a[0] + 0xc) } else { 0 };
            w32(a[0] + 8, -2i32 as u32); w32(a[0] + 0xc, again + 1); w64(a[0] + 0x10, id); 0
        },
        "RtlInitializeSRWLock" | "InitializeSRWLock" => |_, a| { w64(a[0], 0); 0 },
        "RtlAcquireSRWLockExclusive" | "AcquireSRWLockExclusive" => |_, a| { wait(Wait::Exclusive(a[0]), u32::MAX); 0 },
        "RtlAcquireSRWLockShared" | "AcquireSRWLockShared" => |_, a| { wait(Wait::Shared(a[0]), u32::MAX); 0 },
        "RtlTryAcquireSRWLockExclusive" | "TryAcquireSRWLockExclusive" => |_, a| { let k = kernel(); k.take(&Wait::Exclusive(a[0]), k.now).is_some() as u64 },
        "RtlReleaseSRWLockExclusive" | "ReleaseSRWLockExclusive" => |_, a| { w64(a[0], 0); 0 },
        "RtlReleaseSRWLockShared" | "ReleaseSRWLockShared" => |_, a| { w64(a[0], r64(a[0]) - 16); 0 },
        "RtlInitializeConditionVariable" | "InitializeConditionVariable" => |_, a| { w64(a[0], 0); 0 },
        "RtlWakeConditionVariable" | "WakeConditionVariable" => |_, a| {
            for t in &mut kernel().threads { if let Some((Wait::Condition(at, woken), _)) = &mut t.wait { if *at == a[0] && !*woken { *woken = true; break } } } 0
        },
        "RtlWakeAllConditionVariable" | "WakeAllConditionVariable" => |_, a| {
            for t in &mut kernel().threads { if let Some((Wait::Condition(at, woken), _)) = &mut t.wait { if *at == a[0] { *woken = true } } } 0
        },
        "SleepConditionVariableCS" => |_, a| {
            let (id, depth) = (machine().thread as u64, r32(a[1] + 0xc));
            w32(a[1] + 0xc, 0); w64(a[1] + 0x10, 0); w32(a[1] + 8, u32::MAX);
            let r = wait(Wait::Condition(a[0], false), a[2] as u32);
            if r64(a[1] + 0x10) != 0 { wait(Wait::Section(a[1]), u32::MAX); }
            w32(a[1] + 8, -2i32 as u32); w32(a[1] + 0xc, depth); w64(a[1] + 0x10, id);
            if r == 0x102 { machine().error = 1460; 0 } else { 1 }
        },
        "Sleep" | "SleepEx" => |_, a| { let k = kernel(); if !k.threads[k.now].real { super::open::nap(a[0] as u32) } sleep(a[0] as u32); 0 },
        "SwitchToThread" => |_, _| { give_way(); 1 },
        "CreateThread" => |m, a| {
            let k = kernel();
            let t = k.threads.len();
            let context = new_context(a[2], a[3], (a[1] as u64).clamp(0x20_0000, 0x100_0000), t);
            let id = 0x1000 + 4 * t as u32;
            let (low, top) = (k.contexts[context].stack, k.contexts[context].sp);
            k.threads.push(Thread { id, block: super::boot::thread_block(id, low, top), context, slots: Map::default(), fiber_slots: Map::default(), blocks: super::boot::thread_blocks(), error: 0, wait: None, result: 0, held: (a[4] as u32 >> 2) & 1, done: None, start: a[2], real: false });
            if a[5] != 0 { w32(a[5], id) }
            m.error = 0;
            k.add(Object::Thread(t))
        },
        "ResumeThread" => |m, a| match kernel().objects.get(&a[0]) { Some(Object::Thread(t)) => { let t = &mut kernel().threads[*t]; let before = t.held; t.held = before.saturating_sub(1); before as u64 } _ => { m.error = 6; u32::MAX as u64 } },
        "RtlExitUserThread" | "ExitThread" => |_, a| end_thread(kernel().now, a[0] as u32),
        "FreeLibraryAndExitThread" => |_, a| end_thread(kernel().now, a[1] as u32),
        "GetExitCodeThread" => |m, a| match kernel().objects.get(&a[0]) { Some(Object::Thread(t)) => { w32(a[1], kernel().threads[*t].done.unwrap_or(259)); 1 } _ => { m.error = 6; 0 } },
        "GetThreadId" => |m, a| match kernel().objects.get(&a[0]) { Some(Object::Thread(t)) => kernel().threads[*t].id as u64, _ => { m.error = 6; 0 } },
        "SetThreadPriority" => |_, _| 1,
        "GetThreadPriority" => |_, _| 0,
        "SetThreadAffinityMask" => |_, _| 0xf,
        "GetCurrentThread" => |_, _| -2i64 as u64,
        "GetCurrentProcess" => |_, _| u64::MAX,
        "GetCurrentProcessId" => |_, _| 0x2000,
        // the watch over the other threads' stacks: refused
        "OpenThread" | "SuspendThread" | "GetThreadContext" | "CreateToolhelp32Snapshot" | "OpenProcess" => |m, _| { m.error = 5; if m.short(m.target).starts_with('C') || m.short(m.target).starts_with('S') { u64::MAX } else { 0 } },
        "ConvertThreadToFiber" => |_, a| { let k = kernel(); let c = k.threads[k.now].context; k.contexts[c].data = a[0]; k.contexts[c].thread = k.now; FIBERS + c as u64 },
        "CreateFiber" => |_, a| FIBERS + new_context(a[1], a[2], (a[0] as u64).max(0x10_0000), usize::MAX) as u64,
        "CreateFiberEx" => |_, a| FIBERS + new_context(a[3], a[4], (a[0] as u64).max(a[1]).max(0x10_0000), usize::MAX) as u64,
        "SwitchToFiber" => |_, a| {
            let k = kernel();
            let (from, to) = (k.threads[k.now].context, (a[0] - FIBERS) as usize);
            k.threads[k.now].context = to;
            change(from, to); 0
        },
        "DeleteFiber" => |_, a| {
            let c = &mut kernel().contexts[(a[0] - FIBERS) as usize];
            DeleteFiber(c.fiber); state::free(c.stack); c.fiber = 0; 0
        },
        "TlsAlloc" | "FlsAlloc" => |_, _| { let k = kernel(); k.slots += 1; k.slots as u64 },
        "TlsFree" | "FlsFree" => |_, _| 1,
        "DuplicateHandle" => |_, a| { w64(a[3], a[1]); 1 },
        "CloseHandle" => |m, a| { if a[0] >= 0x4000_0000 { m.files.remove(&a[0]); } 1 },
        "GetTickCount" | "GetTickCount64" | "timeGetTime" => |m, _| { polled(); m.tick as u64 },
        "GetSystemTimePreciseAsFileTime" | "GetSystemTimeAsFileTime" => |m, a| { polled(); w64(a[0], m.filetime); 0 },
        "QueryPerformanceCounter" | "RtlQueryPerformanceCounter" => |m, a| { polled(); w64(a[0], m.filetime & 0xff_ffff_ffff); 1 },
        "CreateFileMappingA" | "CreateFileMappingW" => |m, a| {
            let size = if a[3] | a[4] & 0xffff_ffff != 0 { (a[3] & 0xffff_ffff) << 32 | a[4] & 0xffff_ffff } else { m.files.get(&a[0]).map_or(0, |f| f.size) };
            let n = name_of(a[5], m.short(m.target).ends_with('W'));
            // the program that starts the client made this one: it says there how the client was started
            if n.as_deref() == Some(super::boot::STARTER.0) && !kernel().named.contains_key(super::boot::STARTER.0) { named(m, n.clone(), || Object::Mapping { file: u64::MAX, size, at: 0 }); }
            named(m, n, || Object::Mapping { file: a[0], size, at: 0 })
        },
        "MapViewOfFile" => |m, a| {
            let Some(Object::Mapping { file, size, at: shared }) = kernel().objects.get_mut(&a[0]) else { m.error = 6; return 0 };
            let from = (a[2] & 0xffff_ffff) << 32 | a[3] & 0xffff_ffff;
            // what may be written is one memory for all who look at it
            let writes = a[1] as u32 & 2 != 0;
            if writes && *shared != 0 { return *shared + from }
            let (view, from) = (from, if writes { 0 } else { from });
            let n = if a[4] != 0 && !writes { a[4] } else { *size - from };
            let at = state::room(n.max(1) as usize, 0x3000, 4);
            if at == 0 { m.error = 8; return 0 }
            if *file == u64::MAX && kernel().named.get(super::boot::STARTER.0) == Some(&a[0]) { for (k, v) in super::boot::STARTER.1 { w32(at + k, v) } }
            if let Some(f) = m.files.get(file) { super::disk::seen(f, from, std::slice::from_raw_parts_mut(at as *mut u8, n as usize)); }
            if writes { *shared = at; SHARED.push((at, n)); return at + view }
            at
        },
        "UnmapViewOfFile" => |_, a| { if !SHARED.iter().any(|s| (s.0..s.0 + s.1).contains(&a[0])) { state::free(a[0]) } 1 },
        "FlushViewOfFile" => |_, _| 1,
        _ => return None,
    } })
}
static mut SHARED: Vec<(u64, u64)> = Vec::new();
const FIBERS: u64 = 0x7ffb_0000_0000;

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
