//! The long steps of the client's start, done once: what a step made of the client's state is kept beside the image (`IMAGE.ready`), and where
//! the client comes to the same step in the same state, it is put there instead of being worked out again. Everything is compared first: all
//! memory of the engine, what the player keeps for it (the kernel's threads and objects, the machine, the arenas), the files the step had looked
//! at. If anything else is found, the step runs as written.
//!
//! Every start runs the same way and at the same addresses (kernel.rs `STARTS`, state.rs `room`), so the states are equal but for some words:
//! addresses in the system's libraries, this process's folder, the time of day. A record is therefore used only after a second start has
//! confirmed it: the step ran as written there too, and every word that came out otherwise than in the first start was one that differed before the
//! step already and stayed as it was, or a copy of such a word (`Rule`). A word nobody can account for makes the record worthless.
//!
//! PLAY_MEMO=0: every step as written. PLAY_MEMO=prove: also where a record fits the step runs as written, and what it does is held against the record.
use super::{system::machine, *};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

/// The archives' tables; the tables of the interface's texts and pictures; the hot keys and their texts; the catalogs of the game's data.
const STEPS: [u32; 4] = [0x273150, 0x1429500, 0x13868e0, 0xdda8b0];
static mut WRITTEN: [Option<&'static Port>; STEPS.len()] = [None; STEPS.len()];
macro_rules! entries { ($($n:ident $k:literal),*) => {
    $( unsafe fn $n(args: &[u64]) -> u64 { step($k, args) } )*
    const ENTRIES: [unsafe fn(&[u64]) -> u64; STEPS.len()] = [$($n),*];
} }
entries!(s0 0, s1 1, s2 2, s3 3);
pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let k = STEPS.iter().position(|s| *s == p.rva)?;
    WRITTEN[k] = Some(p);
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run: ENTRIES[k] })))
}
/// A step shorter than this is not kept.
const WORTH_IT: f32 = 0.4;
/// What a step may ask of the system: answers that are the engine's own state, or files that are looked at again. Anything else, and it is not kept.
const MAY_ASK: [&str; 49] = ["TlsGetValue", "TlsSetValue", "FlsGetValue", "FlsSetValue", "GetLastError", "SetLastError", "RtlGetLastWin32Error", "RtlSetLastWin32Error", "GetCurrentThreadId", "RtlEnterCriticalSection", "RtlLeaveCriticalSection",
    "RtlTryEnterCriticalSection", "RtlInitializeCriticalSection", "RtlDeleteCriticalSection", "EnterCriticalSection", "LeaveCriticalSection", "TryEnterCriticalSection", "InitializeCriticalSection", "DeleteCriticalSection",
    "RtlAllocateHeap", "HeapAlloc", "RtlFreeHeap", "HeapFree", "MultiByteToWideChar", "WideCharToMultiByte", "QueryPerformanceCounter", "QueryPerformanceFrequency", "GetTickCount", "timeGetTime",
    "GetSystemTimeAsFileTime", "GetSystemTimePreciseAsFileTime", "ReadFile", "SetFilePointerEx", "GetFileSizeEx", "CreateFileW", "CloseHandle", "GetFileAttributesW", "VirtualAlloc", "VirtualFree", "VirtualQuery", "Sleep",
    "WaitForSingleObject", "ReleaseMutex", "SetEvent", "ResetEvent", "RtlWakeConditionVariable", "RtlWakeAllConditionVariable", "RtlInterlockedPushEntrySList", "waveOutGetPosition"];

// ---- the engine's memory, a page at a time ----
const PAGE: usize = 0x1000;
/// So many pages are packed together.
const PACK: usize = 64;
/// Work spread over the processors; the results in order.
fn each<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let (next, n) = (AtomicUsize::new(0), std::thread::available_parallelism().map_or(4, |n| n.get()).min(12).min(items.len().max(1)));
    let mut all: Vec<(usize, R)> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..n).map(|_| s.spawn(|| { let mut mine = Vec::new(); loop { let k = next.fetch_add(1, Relaxed); if k >= items.len() { break mine } mine.push((k, work(&items[k]))) } })).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}
/// Two independent sums of 64 bits over a page; a page of zeros has zeros.
type Sum = [u64; 2];
#[inline(always)] fn mix(a: u64, b: u64) -> u64 { let m = a as u128 * b as u128; m as u64 ^ (m >> 64) as u64 }
unsafe fn sum(at: *const u8, size: usize) -> Sum {
    let (mut one, mut two, mut any) = (0x243F_6A88_85A3_08D3u64, 0x1319_8A2E_0370_7344u64, 0);
    for k in (0..size).step_by(16) {
        let (a, b) = (std::ptr::read_unaligned(at.add(k) as *const u64), std::ptr::read_unaligned(at.add(k + 8) as *const u64));
        any |= a | b;
        one = mix(one ^ a, 0xA409_3822_299F_31D1 ^ b);
        two = mix(two.rotate_left(29) ^ b, 0x082E_FA98_EC4E_6C89 ^ a).wrapping_add(a);
    }
    if any == 0 { [0, 0] } else { [one | 1, two] }
}
fn sum_of(words: &[u64]) -> Sum { let mut w = words.to_vec(); w.push(w.len() as u64); if w.len() % 2 == 1 { w.push(1) } unsafe { sum(w.as_ptr() as *const u8, w.len() * 8) } }
/// The same with some of its words of 32 bits taken for zeros.
unsafe fn sum_without(at: *const u8, words: &[u64]) -> Sum {
    let mut p = [0u64; PAGE / 8];
    std::ptr::copy_nonoverlapping(at, p.as_mut_ptr() as *mut u8, PAGE);
    for w in words { *(p.as_mut_ptr() as *mut u32).add((*w as usize & (PAGE - 1)) / 4) = 0 }
    sum(p.as_ptr() as *const u8, PAGE)
}
/// Every piece of memory the engine can reach that is there, by address: all from state::room, then the image's data: from, size, protection.
unsafe fn pieces() -> Vec<[u64; 3]> {
    let mut found: Vec<[u64; 3]> = Vec::new();
    for (from, to) in [(0x5000_0000_0000, state::NEXT), (BASE, BASE + 0x45a_e000)] {
        let mut at = from;
        while at < to {
            let mut i = [0u64; 6]; // base, allocation, its protection, size, state | protection, kind
            if state::VirtualQuery(at, i.as_mut_ptr(), 48) == 0 { break }
            let end = (i[0] + i[3]).min(to);
            if i[4] as u32 == 0x1000 && (i[4] >> 32) & 0x101 == 0 {
                let protection = i[4] >> 32;
                match found.last_mut() { Some(p) if p[0] + p[1] == at && p[2] == protection => p[1] += end - at, _ => found.push([at, end - at, protection]) }
            }
            at = end;
        }
    }
    found
}
/// The memory of this process that is not the engine's (the system's libraries, what they and the driver keep for themselves): from, to, whether a
/// library lies there. An address in it is another one at every start, or at least after every start of the computer.
struct Host(Vec<(u64, u64, bool)>);
impl Host {
    unsafe fn now() -> Host {
        let (mut found, mut at): (Vec<(u64, u64, bool)>, u64) = (Vec::new(), 0x1_0000);
        while at < 0x7fff_ffff_0000 {
            if (0x5000_0000_0000..state::NEXT).contains(&at) { at = state::NEXT } else if (BASE..BASE + 0x45a_e000).contains(&at) { at = BASE + 0x45a_e000 }
            let mut i = [0u64; 6];
            if state::VirtualQuery(at, i.as_mut_ptr(), 48) == 0 { break }
            let mut end = i[0] + i[3];
            for from in [0x5000_0000_0000, BASE] { if at < from { end = end.min(from) } }
            // MEM_IMAGE, above what 32 bits hold. Below it numbers that only look like an address there are met often; the libraries there and this
            // program are held to their places instead (`low`), as are the game's own libraries (settled.rs)
            let library = i[5] as u32 == 0x100_0000 && at >> 32 != 0 && !(own().0..own().1).contains(&at) && !settled::has(at);
            if i[4] as u32 == 0x1000 { match found.last_mut() { Some(f) if f.1 == at && f.2 == library => f.1 = end, _ => found.push((at, end, library)) } }
            at = end;
        }
        Host(found)
    }
    /// The libraries below 4 GB, the game's own and this program: moved, and no record fits.
    unsafe fn low() -> String {
        let (mut found, mut at) = (vec![own()], 0x1_0000);
        found.extend(settled::places());
        while at >> 32 == 0 {
            let mut i = [0u64; 6];
            if state::VirtualQuery(at, i.as_mut_ptr(), 48) == 0 { break }
            at = i[0] + i[3];
            if i[5] as u32 == 0x100_0000 { found.push((i[1], at)) }
        }
        format!("{found:x?}")
    }
    fn has(&self, a: u64) -> Option<bool> { if a < 0x1_0000 { return None } let k = self.0.partition_point(|f| f.1 <= a); self.0.get(k).filter(|f| f.0 <= a).map(|f| f.2) }
    /// An address that may be another one in the next start, also where these two starts happen to agree: in a library, or of an object of a
    /// library's (Direct3D's, ICU's), which begins with the address of its methods. Anything else that looks like an address may be a number.
    fn moves(&self, a: u64) -> bool {
        #[link(name = "kernel32")] extern "system" { fn ReadProcessMemory(process: isize, at: u64, to: *mut u64, size: usize, took: *mut usize) -> i32; }
        match self.has(a) { // below 4 GB too: ICU's objects are in the heap of the game's C runtime
            Some(false) if a % 8 == 0 && !(own().0..own().1).contains(&a) && unsafe { !settled::has(a) } => {
                // not read as it stands: what the driver's threads keep may go at any moment
                let (mut methods, mut took) = (0, 0);
                unsafe { ReadProcessMemory(-1, a, &mut methods, 8, &mut took) != 0 && (settled::has(methods) || self.has(methods) == Some(true)) }
            }
            library => library == Some(true),
        }
    }
}
/// The pages of these pieces, without what the arenas have not handed out yet: nobody has written there.
unsafe fn pages(pieces: &[[u64; 3]]) -> Vec<u64> {
    let unused = system::unused();
    pieces.iter().flat_map(|p| (p[0]..p[0] + p[1]).step_by(PAGE)).filter(|at| !unused.iter().any(|u| u.0 <= *at && *at < u.1)).collect()
}
unsafe fn sums(pages: &[u64]) -> Vec<(u64, Sum)> {
    let parts: Vec<&[u64]> = pages.chunks(PACK).collect();
    each(&parts, |part| part.iter().map(|at| (*at, sum(*at as *const u8, PAGE))).filter(|x| x.1 != [0, 0]).collect::<Vec<_>>()).concat()
}

#[link(name = "ntdll")]
extern "system" {
    fn RtlGetCompressionWorkSpaceSize(kind: u16, room: *mut u32, other: *mut u32) -> i32;
    fn RtlCompressBuffer(kind: u16, from: *const u8, size: u32, to: *mut u8, room: u32, chunk: u32, took: *mut u32, work: *mut u8) -> i32;
    fn RtlDecompressBuffer(kind: u16, to: *mut u8, room: u32, from: *const u8, size: u32, took: *mut u32) -> i32;
}
const XPRESS: u16 = 3;
fn packed(bytes: &[u8]) -> Vec<u8> {
    let (mut room, mut other, mut took) = (0, 0, 0);
    let mut to = vec![0u8; bytes.len()];
    let done = unsafe {
        RtlGetCompressionWorkSpaceSize(XPRESS, &mut room, &mut other);
        let mut work = vec![0u64; room as usize / 8 + 1];
        RtlCompressBuffer(XPRESS, bytes.as_ptr(), bytes.len() as u32, to.as_mut_ptr(), to.len() as u32 - 1, 4096, &mut took, work.as_mut_ptr() as *mut u8)
    };
    if done < 0 { return bytes.to_vec() } // it does not get smaller
    to.truncate(took as usize);
    to
}
fn unpacked(bytes: &[u8], size: usize) -> Vec<u8> {
    if bytes.len() == size { return bytes.to_vec() }
    let (mut to, mut took) = (vec![0u8; size], 0);
    let done = unsafe { RtlDecompressBuffer(XPRESS, to.as_mut_ptr(), size as u32, bytes.as_ptr(), bytes.len() as u32, &mut took) };
    if done < 0 || took as usize != size { panic!("a kept page cannot be unpacked") }
    to
}
/// Pages with what stood in them.
#[derive(Default, Clone)]
struct Pages { at: Vec<u64>, packs: Vec<Vec<u8>> }
impl Pages {
    unsafe fn copy(at: Vec<u64>) -> Pages {
        let parts: Vec<&[u64]> = at.chunks(PACK).collect();
        let packs = each(&parts, |part| {
            let mut bytes = Vec::with_capacity(part.len() * PAGE);
            for at in *part { bytes.extend_from_slice(std::slice::from_raw_parts(*at as *const u8, PAGE)) }
            packed(&bytes)
        });
        Pages { packs, at }
    }
    /// Goes through the packs that have a page of these: page, bytes.
    fn go<R: Send>(&self, wanted: impl Fn(u64) -> bool + Sync, work: impl Fn(u64, &mut [u8]) -> R + Sync) -> Vec<R> {
        let parts: Vec<(&[u64], &Vec<u8>)> = self.at.chunks(PACK).zip(&self.packs).filter(|(at, _)| at.iter().any(|a| wanted(*a))).collect();
        each(&parts, |(at, pack)| { let mut bytes = unpacked(pack, at.len() * PAGE); at.iter().zip(bytes.chunks_mut(PAGE)).filter(|(a, _)| wanted(**a)).map(|(a, b)| work(*a, b)).collect::<Vec<_>>() }).into_iter().flatten().collect()
    }
}

// ---- a state, and a step out of it ----
/// What is compared before a step, beside the bytes of the pages.
type Book = Vec<(String, String)>;
unsafe fn book() -> Book {
    let mut all: Vec<(&str, String)> = system::told();
    all.extend(kernel::described()); all.extend(boot::told()); all.extend(disk::told()); all.extend(net::told());
    let m = machine();
    all.push(("heap", format!("{:x?}", sum_of(&m.heap.told())))); all.push(("crt", format!("{:x?}", sum_of(&m.crt.told()))));
    all.push(("registers", format!("{SP:x} {TAIL} {THREAD:x} {FILL} {DEPTH} {:x?}", &CHAIN[..DEPTH])));
    all.push(("room", format!("{:x}", state::NEXT)));
    all.push(("low libraries", Host::low()));
    all.push(("met", format!("{}", sooner::known())));
    all.push(("native stacks", format!("{:?}", kernel::native_stacks().iter().map(|s| (s.0, s.2.len())).collect::<Vec<_>>())));
    all.into_iter().map(|(n, t)| (n.to_string(), t)).collect()
}
/// What of the book a step may change: `restored` brings it back. Anything else, and the step is not kept.
const RESTORED: [&str; 15] = ["thread", "clock", "opened", "files", "names", "contexts", "threads", "objects", "numbers", "polls", "seed", "heap", "crt", "room", "met"];
struct Before { args: Vec<u64>, book: Book, pieces: Vec<[u64; 3]>, sums: Vec<(u64, Sum)> }
unsafe fn before(args: &[u64]) -> Before { let pieces = pieces(); Before { args: args.to_vec(), book: book(), sums: sums(&pages(&pieces)), pieces } }

/// How a word of 32 bits that differs from start to start comes to its place behind the step: `from` is the word of the state before it, or one of
/// the objects the step had Direct3D make (`MADE` + 8 for each).
#[derive(Clone, Copy)]
struct Rule { at: u64, from: u64 }
const MADE: u64 = 1 << 63;
#[derive(Default, Clone)]
struct After {
    book: Book, pieces: Vec<[u64; 3]>, changed: Pages, result: u64, registers: Vec<u64>,
    /// memory asked for and given back, in order (state.rs)
    memory: Vec<[u64; 5]>,
    heap: Vec<u64>, crt: Vec<u64>, machine: Vec<u64>, kernel: Vec<u64>, seed: u64, names: Vec<(u64, String)>, files: Vec<disk::Stands>,
    /// words of the native stacks of the other threads: which stack, where in it, before, behind; then whether it is an address in this program
    native: Vec<[u64; 5]>,
    /// the calls of Direct3D's methods
    called: Vec<boot::Called>,
    /// blocks whose checksum is known from now on (sooner.rs)
    met: Vec<[u64; 5]>,
}
#[derive(Default, Clone)]
struct Record {
    givens: String, took: f32,
    /// not worth keeping, or not to be kept: why
    left: String,
    /// a second start has confirmed it; how often records of this step had to be begun anew since one was last used
    proven: bool, anew: u32,
    args: Vec<u64>, book: Book, pieces: Vec<[u64; 3]>, sums: Vec<(u64, Sum)>,
    /// the words that differ from start to start, and the sums of their pages without them
    vary: Vec<u64>, without: Vec<(u64, Sum)>,
    rules: Vec<Rule>, objects: Vec<Object>, paths: Vec<(String, [u64; 3])>, after: After,
}

/// Where an object a call of Direct3D's is for comes from: the device 0, its context 1, made by the step's call 2 + n, or the address of a word of
/// the state before the step that leads to it.
type Object = u64;
/// The words of a call that are objects.
fn objects(method: u64) -> &'static [usize] { if matches!(method, 7 | 48) { &[0, 1] } else { &[0] } }
unsafe fn object(from: Object, made: &[u64], word: impl Fn(u64) -> u64) -> u64 { match from { 0 | 1 => screen::device()[from as usize], n if n < 0x10000 => made.get(n as usize - 2).copied().unwrap_or(0), at => word(at) } }
/// Finds it for every object of these calls. `before`: the pages before the step.
unsafe fn sources(called: &[boot::Called], before: &Pages) -> Result<Vec<Object>, String> {
    let [device, context, _] = screen::device();
    let mut all = Vec::new();
    for (n, c) in called.iter().enumerate() { for k in objects(c.method) {
        let it = c.words[*k];
        all.push(if it == device { 0 } else if it == context { 1 } else if let Some(m) = (0..n).rev().find(|m| called[*m].made == it) { 2 + m as u64 } else {
            before.go(|_| true, |at, bytes| bytes.chunks_exact(8).position(|x| x == it.to_le_bytes()).map(|p| at + 8 * p as u64)).into_iter().flatten().min().ok_or("it uses an object of Direct3D's nobody has")?
        });
    } }
    Ok(all)
}

/// What the state differs in from the record's.
enum Fits { All, Pages(Vec<u64>), Not(String) }
impl Record {
    unsafe fn fits(&self, now: &Before) -> Fits {
        if self.args != now.args { return Fits::Not(format!("other arguments: {:x?}, {:x?}", self.args, now.args)) }
        for (a, b) in self.book.iter().zip(&now.book) { if a != b { return Fits::Not(format!("{}: {}", a.0, differ(&a.1, &b.1))) } }
        if self.pieces != now.pieces { return Fits::Not("other pieces of memory".into()) }
        let others = each(&self.paths, |(path, had)| (disk::stands(path) != *had).then(|| path.clone()));
        if let Some(p) = others.into_iter().flatten().next() { return Fits::Not(format!("another file {p}")) }
        let mut vary: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for w in &self.vary { vary.entry(w & !(PAGE as u64 - 1)).or_default().push(*w) }
        let (mut a, mut b, mut other) = (self.sums.iter().peekable(), now.sums.iter().peekable(), Vec::new());
        loop {
            let at = match (a.peek(), b.peek()) { (None, None) => break, (Some(x), None) => x.0, (None, Some(y)) => y.0, (Some(x), Some(y)) => x.0.min(y.0) };
            let x = a.next_if(|x| x.0 == at).map_or([0, 0], |x| x.1);
            let y = b.next_if(|y| y.0 == at).map_or([0, 0], |y| y.1);
            if x != y && !vary.contains_key(&at) { other.push(at) }
        }
        let without: Vec<(&u64, &Vec<u64>, Sum)> = vary.iter().map(|(at, words)| (at, words, self.without.iter().find(|s| s.0 == *at).map_or([0, 0], |s| s.1))).collect();
        other.extend(each(&without, |(at, words, had)| (sum_without(**at as *const u8, words) != *had).then_some(**at)).into_iter().flatten());
        other.sort();
        if other.is_empty() { Fits::All } else { Fits::Pages(other) }
    }
}
/// Where two texts part.
fn differ(a: &str, b: &str) -> String {
    let k = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count().saturating_sub(40);
    let part = |s: &str| String::from_utf8_lossy(&s.as_bytes()[k.min(s.len())..(k + 160).min(s.len())]).replace('\n', "|");
    format!("{} / {}", part(a), part(b))
}

/// Runs the step as written and says what it did, or why nobody may keep it.
unsafe fn runs(k: usize, args: &[u64], now: &Before) -> (u64, f32, Vec<(String, [u64; 3])>, Result<After, String>) {
    let (stacks, asked) = (kernel::native_stacks(), system::asked());
    (disk::TOUCHED, disk::LOOKED_AT, state::TOLD, boot::CALLED, sooner::NEW) = (0, Some(Default::default()), Some(Vec::new()), Some(Vec::new()), Some(Vec::new()));
    let began = Instant::now();
    let result = (WRITTEN[k].unwrap().run)(args);
    let took = began.elapsed().as_secs_f32();
    let (memory, mut looked, called) = (state::TOLD.take().unwrap(), disk::LOOKED_AT.take().unwrap(), boot::CALLED.take().unwrap());
    let met = sooner::NEW.take().unwrap();
    let done = || -> Result<After, String> {
        if called.iter().any(|c| c.method == 0) { return Err("it calls the system's libraries".into()) }
        if disk::TOUCHED != 0 { return Err("it writes files".into()) }
        for (name, n) in system::asked() {
            let short = name.split_once('!').map_or(&name[..], |x| x.1);
            if !MAY_ASK.contains(&short) && !of_direct3d(short) && asked.get(&name) != Some(&n) { return Err(format!("it asks for {name}")) }
        }
        let book = book();
        for (a, b) in now.book.iter().zip(&book) { if a != b && !RESTORED.contains(&&a.0[..]) { return Err(format!("it changes {}: {}", a.0, differ(&a.1, &b.1))) } }
        let pieces = pieces();
        let sums = sums(&pages(&pieces));
        // what was given back and taken again is empty at first, whatever stands there now
        let emptied: Vec<(u64, u64)> = memory.iter().filter(|m| m[0] == 2).map(|m| (m[1], m[1] + m[2])).collect();
        let had: HashMap<u64, Sum> = now.sums.iter().copied().collect();
        let mut changed: BTreeSet<u64> = sums.iter().filter(|(at, s)| had.get(at) != Some(s) || emptied.iter().any(|e| e.0 <= *at && *at < e.1)).map(|x| x.0).collect();
        let still: std::collections::HashSet<u64> = sums.iter().map(|x| x.0).collect();
        changed.extend(now.sums.iter().map(|x| x.0).filter(|at| !still.contains(at) && pieces.iter().any(|p| p[0] <= *at && *at < p[0] + p[1])));
        if let Some(p) = pieces.iter().find(|p| p[2] & 0xcc == 0 && changed.range(p[0]..p[0] + p[1]).next().is_some()) { return Err(format!("it writes to {:x}, which is not to be written", p[0])) }
        let mut words = Vec::new();
        for (i, (a, b)) in stacks.iter().zip(&kernel::native_stacks()).enumerate() {
            for (n, (x, y)) in a.2.chunks_exact(8).zip(b.2.chunks_exact(8)).enumerate().filter(|(_, (x, y))| x != y) {
                let (x, y) = (u64::from_le_bytes(x.try_into().unwrap()), u64::from_le_bytes(y.try_into().unwrap()));
                let (y, own) = if (own().0..own().1).contains(&y) { (y - own().0, 1) } else { (y, 0) };
                words.push([i as u64, n as u64 * 8, x, y, own]);
            }
        }
        let m = machine();
        let (machine, kernel, registers, host) = (system::kept(), kernel::kept()?, registers(), Host::now());
                if let Some(a) = machine.iter().chain(&kernel).chain(&registers).copied().chain(words.iter().filter(|w| w[4] == 0).map(|w| w[3])).find(|a| host.has(*a) == Some(true)) { return Err(format!("the player keeps {a:x}, an address in a library")) }
        let names = m.names.iter().filter(|n| *n.0 >> 40 == 0x6f).map(|(a, n)| (*a, n.clone())).collect();
        Ok(After { book, pieces, changed: Pages::copy(changed.into_iter().collect()), result, registers, memory, heap: m.heap.told(), crt: m.crt.told(), machine, kernel, seed: boot::SEED, names, files: disk::kept(m)?, native: words, called, met })
    }();
    looked.extend(machine().files.values().filter(|f| !f.ours).map(|f| f.path.clone()));
    let list: Vec<String> = looked.into_iter().collect();
    let stand = each(&list, |p| disk::stands(p));
    (result, took, list.into_iter().zip(stand).collect(), done)
}
/// Names of Direct3D's own methods: what they are is looked at in `boot::Called`.
fn of_direct3d(name: &str) -> bool { screen_on() && (name == "?" || name.starts_with("chain method")) }
fn screen_on() -> bool { unsafe { screen::ON } }
unsafe fn registers() -> Vec<u64> { let mut r = vec![RAX, PASSED as u64]; for x in XMM { r.extend([x as u64, (x >> 64) as u64]) } r }
/// Where this program lies.
fn own() -> (u64, u64) {
    #[link(name = "kernel32")] extern "system" { fn GetModuleHandleW(name: *const u16) -> u64; }
    static AT: std::sync::OnceLock<(u64, u64)> = std::sync::OnceLock::new();
    *AT.get_or_init(|| unsafe { let at = GetModuleHandleW(std::ptr::null()); (at, at + r32(at + r32(at + 0x3c) as u64 + 0x50) as u64) })
}

impl Record {
    /// Puts what the step did in its place; None: Direct3D does not make its objects now.
    unsafe fn put(&self) -> Option<u64> {
        let after = &self.after;
        let (mut made, mut from) = (Vec::new(), self.objects.iter());
        for c in &after.called {
            let mut c = c.clone();
            for k in objects(c.method) { c.words[*k] = object(*from.next()?, &made, |at| r64(at)); if c.words[*k] == 0 { return None } }
            let (result, it) = boot::calls(&c);
            if matches!(c.method, 5 | 7) && (result as u32 != 0 || it == 0) { return None }
            made.push(it);
        }
        // from here on there is no way back
        let copied: HashMap<u64, u32> = self.rules.iter().filter(|r| r.from != r.at).map(|r| (r.at, if r.from >= MADE { (made[(r.from - MADE) as usize / 8] >> (r.from % 8 * 8)) as u32 } else { r32(r.from) })).collect();
        let mut rules: HashMap<u64, Vec<Rule>> = HashMap::new();
        for r in &self.rules { rules.entry(r.at & !(PAGE as u64 - 1)).or_default().push(*r) }
        for m in &after.memory { if !state::does(m) { self.useless("the memory it needs is taken") } }
        if let Some(next) = after.book.iter().find(|b| b.0 == "room").and_then(|b| u64::from_str_radix(&b.1, 16).ok()) { state::NEXT = next }
        after.changed.go(|_| true, |at, bytes| {
            for r in rules.get(&at).into_iter().flatten() {
                let word = if r.from == r.at { r32(r.at) } else { copied[&r.at] };
                bytes[(r.at & (PAGE as u64 - 1)) as usize..][..4].copy_from_slice(&word.to_le_bytes());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, PAGE);
        });
        let m = machine();
        m.heap.becomes(&after.heap); m.crt.becomes(&after.crt);
        system::becomes(&after.machine); kernel::becomes(&after.kernel);
        boot::SEED = after.seed;
        for (at, name) in &after.names { m.names.insert(*at, name.clone()); }
        disk::becomes(m, &after.files);
        let stacks = kernel::native_stacks();
        for [stack, at, _, word, ours] in &after.native { w64(stacks[*stack as usize].1 + at, word + if *ours != 0 { own().0 } else { 0 }) }
        (RAX, PASSED) = (after.registers[0], after.registers[1] as u32);
        for k in 0..6 { XMM[k] = after.registers[2 + 2 * k] as u128 | (after.registers[3 + 2 * k] as u128) << 64 }
        sooner::forgets();
        sooner::met(&after.met);
        for (a, b) in after.book.iter().zip(&book()) { if a != b { self.useless(&format!("{} came out otherwise: {}", a.0, differ(&a.1, &b.1))) } }
        Some(after.result)
    }
    /// It cannot go on and must not happen again.
    unsafe fn useless(&self, why: &str) -> ! { if let Some(f) = &*std::ptr::addr_of!(FOLDER) { let _ = std::fs::remove_dir_all(f); } stop(&format!("a kept step of the start is not right: {why}")) }

    /// Holds what the step did in this start against the record: the rules for the words that differ, or the first one nobody can account for.
    /// `vary`: the words that differed before the step: address, theirs, ours.
    unsafe fn explains(&self, now: &After, vary: &HashMap<u64, (u32, u32)>, old: &Pages, host: &Host) -> Result<Vec<Rule>, String> {
        let had = &self.after;
        if had.result != now.result { return Err(format!("the result is {:x}, was {:x}", now.result, had.result)) }
        for (a, b) in had.book.iter().zip(&now.book) { if a != b { return Err(format!("{}: {}", a.0, differ(&a.1, &b.1))) } }
        if had.pieces != now.pieces || had.memory != now.memory { return Err("other pieces of memory".into()) }
        for (what, a, b) in [("the heap", &had.heap, &now.heap), ("the library's heap", &had.crt, &now.crt), ("the machine", &had.machine, &now.machine), ("the kernel", &had.kernel, &now.kernel), ("the registers", &had.registers, &now.registers)] {
            if a != b { let k = a.iter().zip(b).take_while(|(x, y)| x == y).count(); return Err(format!("another state of {what}: from word {k} of {} {:x?}, was {:x?} of {}", b.len(), &b[k..b.len().min(k + 6)], &a[k..a.len().min(k + 6)], a.len())) }
        }
        if had.met != now.met { return Err("other blocks met".into()) }
        if had.seed != now.seed || had.files != now.files { return Err("another state of the files".into()) }
        let words = |a: &After| a.native.iter().map(|n| [n[0], n[1], n[3], n[4]]).collect::<Vec<_>>();
        if words(had) != words(now) { let (a, b) = (words(had), words(now)); return Err(format!("other native stacks: {:x?}", a.iter().filter(|x| !b.contains(x)).zip(b.iter().filter(|x| !a.contains(x))).take(8).collect::<Vec<_>>())) }
        // the same calls of Direct3D's, for the same objects
        let word = |at: u64| Some(vary.get(&at)?.1 as u64 | (vary.get(&(at + 4))?.1 as u64) << 32);
        if had.called.len() != now.called.len() { return Err(format!("{} calls of Direct3D's, were {}", now.called.len(), had.called.len())) }
        let made: Vec<u64> = now.called.iter().map(|c| c.made).collect();
        let mut from = self.objects.iter();
        for (n, (a, b)) in had.called.iter().zip(&now.called).enumerate() {
            let (mut x, mut y) = (a.clone(), b.clone());
            for k in objects(a.method) {
                let (of, it) = (*from.next().ok_or("an object is missing")?, b.words[*k]);
                if object(of, &made[..n], |at| word(at).unwrap_or(a.words[*k])) != it { return Err(format!("call {n} of Direct3D's is for another object")) }
                (x.words[*k], y.words[*k]) = (0, 0);
            }
            (x.made, y.made) = (0, 0);
            if x != y { return Err(format!("another call {n} of Direct3D's: method {} {:x?}, was {} {:x?}", y.method, y.words, x.method, x.words)) }
        }
        // whole addresses, then halves
        let mut whole: HashMap<(u64, u64), u64> = HashMap::new();
        for (at, low) in vary.iter().filter(|v| v.0 % 8 == 0) { if let Some(high) = vary.get(&(at + 4)) {
            let pair = (low.0 as u64 | (high.0 as u64) << 32, low.1 as u64 | (high.1 as u64) << 32);
            if pair.0 != pair.1 && pair.0 >= 0x1_0000 && pair.1 >= 0x1_0000 || host.moves(pair.1) { let e = whole.entry(pair).or_insert(*at); *e = (*e).min(*at) }
        } }
        for (n, (a, b)) in had.called.iter().zip(&now.called).enumerate() { if a.made != 0 { whole.insert((a.made, b.made), MADE + 8 * n as u64); } }
        let expects = |from: u64| if from >= MADE { made.get((from - MADE) as usize / 8).map(|m| (m >> (from % 8 * 8)) as u32) } else { vary.get(&from).map(|p| p.1) };
        let mut copies: HashMap<(u32, u32), u64> = HashMap::new();
        for (at, pair) in vary { if pair.0 != pair.1 && pair.0 >= 0x10000 && pair.1 >= 0x10000 { let e = copies.entry(*pair).or_insert(*at); *e = (*e).min(*at) } }
        let (theirs, ours): (std::collections::HashSet<u64>, std::collections::HashSet<u64>) = (had.changed.at.iter().copied().collect(), now.changed.at.iter().copied().collect());
        let known: HashMap<u64, u64> = self.rules.iter().map(|r| (r.at, r.from)).collect();
        let page = |at: u64, bytes: &mut [u8]| -> Result<Vec<Rule>, String> {
            let mut rules = Vec::new();
            let mut done = [false; PAGE / 4];
            for (k, x) in bytes.chunks_exact(8).enumerate() {
                let (a, b, at) = (u64::from_le_bytes(x.try_into().unwrap()), r64(at + 8 * k as u64), at + 8 * k as u64);
                let of_the_host = if a == b && host.moves(b) { host.has(b) } else { None };
                if a == b && of_the_host.is_none() || known.contains_key(&at) || known.contains_key(&(at + 4)) { continue }
                let stays = |at: u64, a: u32, b: u32| a == b || vary.get(&at) == Some(&(a, b));
                if of_the_host.is_some() && vary.get(&at) == Some(&(a as u32, b as u32)) && vary.contains_key(&(at + 4)) { rules.extend([Rule { at, from: at }, Rule { at: at + 4, from: at + 4 }]); (done[2 * k], done[2 * k + 1]) = (true, true); continue }
                if of_the_host.is_none() && stays(at, a as u32, b as u32) && stays(at + 4, (a >> 32) as u32, (b >> 32) as u32) {
                    // left as it was, both halves, also the one that is the same in these two starts
                    for (h, at) in [at, at + 4].into_iter().enumerate() { if vary.contains_key(&at) { rules.push(Rule { at, from: at }); done[2 * k + h] = true } }
                    continue
                }
                if let Some(from) = whole.get(&(a, b)) { rules.extend([Rule { at, from: *from }, Rule { at: at + 4, from: from + 4 }]); (done[2 * k], done[2 * k + 1]) = (true, true) }
                // it is the same in both only because the computer has not been started anew (elsewhere it may be a number that looks like an address)
                else if of_the_host == Some(true) { return Err(format!("{at:x} is {b:x}, an address in a library, from nowhere")) }
            }
            // no library's address may stand across two words: nobody would see it
            for k in (4..PAGE - 4).step_by(8) { let (a, b) = (u64::from_le_bytes(bytes[k..k + 8].try_into().unwrap()), r64(at + k as u64)); if a == b && host.has(b) == Some(true) { return Err(format!("{:x} is {b:x}, an address in a library", at + k as u64)) } }
            for (k, x) in bytes.chunks_exact(4).enumerate().filter(|(k, _)| !done[*k]) {
                let (a, b, at) = (u32::from_le_bytes(x.try_into().unwrap()), r32(at + 4 * k as u64), at + 4 * k as u64);
                if let Some(from) = known.get(&at) { // it says what this word is to be
                    let expected = expects(*from);
                    if expected != Some(b) { return Err(format!("{at:x} is {b:x}, not {expected:x?}")) }
                    continue
                }
                let from = if a == b { continue } else if vary.get(&at) == Some(&(a, b)) { at } else if let Some(from) = copies.get(&(a, b)) { *from } else { return Err(format!("{at:x} is {b:x}, was {a:x}, before {:x?}", vary.get(&at))) };
                rules.push(Rule { at, from });
            }
            Ok(rules)
        };
        let mut found = had.changed.go(|_| true, &page);
        // changed here alone: they kept the bytes from before the step
        let alone: BTreeSet<u64> = ours.difference(&theirs).copied().collect();
        found.extend(old.go(|at| alone.contains(&at), &page));
        let zeros: Vec<u64> = alone.iter().filter(|at| old.at.binary_search(at).is_err()).copied().collect();
        found.extend(each(&zeros, |at| page(*at, &mut [0; PAGE])));
        let mut all = Vec::new();
        for f in found { all.extend(f?) }
        Ok(all)
    }
}

// ---- the files ----
/// Little by little into bytes and back.
trait Kept: Sized { fn put(&self, o: &mut Vec<u8>); fn get(i: &mut &[u8]) -> Option<Self>; }
impl Kept for u64 { fn put(&self, o: &mut Vec<u8>) { o.extend(self.to_le_bytes()) } fn get(i: &mut &[u8]) -> Option<u64> { let (a, b) = i.split_at_checked(8)?; *i = b; Some(u64::from_le_bytes(a.try_into().ok()?)) } }
impl Kept for u32 { fn put(&self, o: &mut Vec<u8>) { (*self as u64).put(o) } fn get(i: &mut &[u8]) -> Option<u32> { Some(u64::get(i)? as u32) } }
impl Kept for bool { fn put(&self, o: &mut Vec<u8>) { (*self as u64).put(o) } fn get(i: &mut &[u8]) -> Option<bool> { Some(u64::get(i)? != 0) } }
impl Kept for f32 { fn put(&self, o: &mut Vec<u8>) { self.to_bits().put(o) } fn get(i: &mut &[u8]) -> Option<f32> { Some(f32::from_bits(u32::get(i)?)) } }
impl Kept for Vec<u8> { fn put(&self, o: &mut Vec<u8>) { (self.len() as u64).put(o); o.extend(self) } fn get(i: &mut &[u8]) -> Option<Vec<u8>> { let n = u64::get(i)? as usize; let (a, b) = i.split_at_checked(n)?; *i = b; Some(a.to_vec()) } }
impl Kept for String { fn put(&self, o: &mut Vec<u8>) { self.as_bytes().to_vec().put(o) } fn get(i: &mut &[u8]) -> Option<String> { String::from_utf8(Vec::<u8>::get(i)?).ok() } }
impl<A: Kept, B: Kept> Kept for (A, B) { fn put(&self, o: &mut Vec<u8>) { self.0.put(o); self.1.put(o) } fn get(i: &mut &[u8]) -> Option<(A, B)> { Some((A::get(i)?, B::get(i)?)) } }
impl<const N: usize> Kept for [u64; N] { fn put(&self, o: &mut Vec<u8>) { for x in self { x.put(o) } } fn get(i: &mut &[u8]) -> Option<[u64; N]> { let mut a = [0; N]; for x in &mut a { *x = u64::get(i)? } Some(a) } }
/// A list of anything but bytes.
fn put_all<T: Kept>(all: &[T], o: &mut Vec<u8>) { (all.len() as u64).put(o); for x in all { x.put(o) } }
fn get_all<T: Kept>(i: &mut &[u8]) -> Option<Vec<T>> { let n = u64::get(i)? as usize; if n > i.len() { return None } (0..n).map(|_| T::get(i)).collect() }
impl Kept for Rule { fn put(&self, o: &mut Vec<u8>) { [self.at, self.from].put(o) } fn get(i: &mut &[u8]) -> Option<Rule> { let [at, from] = <[u64; 2]>::get(i)?; Some(Rule { at, from }) } }
impl Kept for Pages { fn put(&self, o: &mut Vec<u8>) { put_all(&self.at, o); put_all(&self.packs, o) } fn get(i: &mut &[u8]) -> Option<Pages> { Some(Pages { at: get_all(i)?, packs: get_all(i)? }) } }
impl Kept for disk::Stands {
    fn put(&self, o: &mut Vec<u8>) { self.handle.put(o); self.at.put(o); self.size.put(o); self.path.put(o); self.over.put(o) }
    fn get(i: &mut &[u8]) -> Option<disk::Stands> { Some(disk::Stands { handle: u64::get(i)?, at: u64::get(i)?, size: u64::get(i)?, path: String::get(i)?, over: String::get(i)? }) }
}
impl Kept for boot::Called {
    fn put(&self, o: &mut Vec<u8>) { self.method.put(o); self.words.put(o); self.data.put(o); self.made.put(o); self.result.put(o) }
    fn get(i: &mut &[u8]) -> Option<boot::Called> { Some(boot::Called { method: u64::get(i)?, words: <[u64; 7]>::get(i)?, data: Vec::<u8>::get(i)?, made: u64::get(i)?, result: u64::get(i)? }) }
}
impl Kept for After {
    fn put(&self, o: &mut Vec<u8>) {
        put_all(&self.book, o); put_all(&self.pieces, o); self.changed.put(o); self.result.put(o); put_all(&self.registers, o); put_all(&self.memory, o); put_all(&self.heap, o); put_all(&self.crt, o);
        put_all(&self.machine, o); put_all(&self.kernel, o); self.seed.put(o); put_all(&self.names, o); put_all(&self.files, o); put_all(&self.native, o); put_all(&self.called, o); put_all(&self.met, o)
    }
    fn get(i: &mut &[u8]) -> Option<After> {
        Some(After { book: get_all(i)?, pieces: get_all(i)?, changed: Pages::get(i)?, result: u64::get(i)?, registers: get_all(i)?, memory: get_all(i)?, heap: get_all(i)?, crt: get_all(i)?,
            machine: get_all(i)?, kernel: get_all(i)?, seed: u64::get(i)?, names: get_all(i)?, files: get_all(i)?, native: get_all(i)?, called: get_all(i)?, met: get_all(i)? })
    }
}
impl Kept for Record {
    fn put(&self, o: &mut Vec<u8>) {
        self.givens.put(o); self.took.put(o); self.left.put(o); self.proven.put(o); self.anew.put(o); put_all(&self.args, o); put_all(&self.book, o); put_all(&self.pieces, o); put_all(&self.sums, o); put_all(&self.vary, o);
        put_all(&self.without, o); put_all(&self.rules, o); put_all(&self.objects, o); put_all(&self.paths, o); self.after.put(o)
    }
    fn get(i: &mut &[u8]) -> Option<Record> {
        Some(Record { givens: String::get(i)?, took: f32::get(i)?, left: String::get(i)?, proven: bool::get(i)?, anew: u32::get(i)?, args: get_all(i)?, book: get_all(i)?, pieces: get_all(i)?, sums: get_all(i)?, vary: get_all(i)?,
            without: get_all(i)?, rules: get_all(i)?, objects: get_all(i)?, paths: get_all(i)?, after: After::get(i)? })
    }
}
const FIRST: &[u8; 8] = b"TFMEMO09";
/// Whole or not at all: a file is written beside and then takes its place. The last eight bytes are the sum of the others.
fn write(path: &std::path::Path, what: &impl Kept) -> std::io::Result<()> {
    let mut bytes = FIRST.to_vec();
    what.put(&mut bytes);
    let end = bytes.len();
    bytes.resize(end.next_multiple_of(16), 0);
    let s = unsafe { sum(bytes.as_ptr(), bytes.len()) };
    bytes.extend(s[0].to_le_bytes());
    let beside = path.with_extension(format!("new{}", std::process::id()));
    std::fs::write(&beside, &bytes)?;
    std::fs::rename(&beside, path).inspect_err(|_| { let _ = std::fs::remove_file(&beside); })
}
fn read<T: Kept>(path: &std::path::Path) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    let (all, s) = bytes.split_at_checked(bytes.len().checked_sub(8)?)?;
    if !all.starts_with(FIRST) || all.len() % 16 != 0 || unsafe { sum(all.as_ptr(), all.len()) }[0].to_le_bytes() != *s { return None }
    T::get(&mut &all[8..])
}

/// Where the records lie; none: nothing is kept.
static mut FOLDER: Option<std::path::PathBuf> = None;
/// What the start is given: the program, the game's data, the options. Records of anything else are of no use.
static mut GIVENS: String = String::new();
/// Another client that was started beside the first has another folder: it uses the records and does not write any.
static mut KEEPS: bool = false;
static mut PROVES: bool = false;
type Read = std::thread::JoinHandle<Option<Record>>;
static mut READ: BTreeMap<String, Read> = BTreeMap::new();
/// Before the client starts: reads the records meanwhile.
pub unsafe fn begins(image: &str, folder: &str, options: &str, data: &str) {
    let how = std::env::var("PLAY_MEMO").unwrap_or_default();
    if how == "0" { return }
    (PROVES, KEEPS) = (how == "prove", folder.trim_end_matches(".temp").ends_with("_0"));
    let Ok(program) = std::env::current_exe() else { return };
    let mut own: Vec<String> = std::env::vars().filter(|(n, _)| n.starts_with("PLAY_") && !["PLAY_MEMO", "PLAY_MEMO_WORDS", "PLAY_CHAINS", "PLAY_PLACES", "PLAY_PROFILE", "PLAY_LIMIT", "PLAY_EXE", "PLAY_TRIED", "PLAY_MET"].contains(&&n[..])).map(|(n, v)| format!("{n}={v}")).collect();
    own.sort();
    let name = |p: &std::path::Path| p.file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    GIVENS = format!("{} {:?}\n{image} {:?}\n{data} {:?}\n{:?} {:?}\n{:?} {:?} {}\n{}\n{options}", program.display(), disk::stands(&program.display().to_string()), disk::stands(&format!("{image}.bin")),
        disk::stands(&format!("{data}\\.build.info")), disk::OLDER, disk::MAPS, screen::ON, live::ON, live::DRAWS, own.join("\n"));
    let place = std::path::PathBuf::from(format!("{image}.ready")).join(format!("{}{}", name(&program), if screen::ON { "" } else { " without pictures" }));
    if KEEPS {
        let _ = std::fs::create_dir_all(&place);
        let _ = std::fs::write(place.join("used"), program.display().to_string());
        forgotten(&place);
    }
    for file in std::fs::read_dir(&place).into_iter().flatten().flatten().map(|f| f.path()) {
        match file.extension().and_then(|e| e.to_str()) {
            Some("step") => { READ.insert(name(&file), std::thread::spawn(move || read(&file))); }
            Some(e) if e.starts_with("new") && KEEPS => { let _ = std::fs::remove_file(&file); } // of a client that ended while it wrote
            _ => {}
        }
    }
    FOLDER = Some(place);
}
/// What programs that are gone, or have not run for a week, have kept beside this one's: half a gigabyte each.
unsafe fn forgotten(place: &std::path::Path) {
    for other in std::fs::read_dir(place.parent().unwrap()).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p != place && p.is_dir()) {
        let used = other.join("used");
        let old = |p: &std::path::Path| std::fs::metadata(p).and_then(|d| d.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 7 * 24 * 3600);
        let gone = match std::fs::read_to_string(&used) { Ok(program) => old(&used) || !std::path::Path::new(&program).exists(), Err(_) => old(&other) };
        // only a folder with nothing else in it
        let ours = |f: &std::path::Path| f.file_name().is_some_and(|n| n == "used") || f.extension().and_then(|e| e.to_str()).is_some_and(|e| e == "step" || e == "before" || e.starts_with("new"));
        let files: Vec<_> = std::fs::read_dir(&other).into_iter().flatten().flatten().map(|f| f.path()).collect();
        if gone && files.iter().all(|f| ours(f)) { for f in files { let _ = std::fs::remove_file(f); } let _ = std::fs::remove_dir(&other); }
    }
}
/// What is being written to the disk.
static mut WRITING: Vec<std::thread::JoinHandle<()>> = Vec::new();
unsafe fn writes(what: impl FnOnce() + Send + 'static) { (*std::ptr::addr_of_mut!(WRITING)).push(std::thread::spawn(what)) }
/// Before the program ends: what is being written is written to its end.
pub unsafe fn written() { for w in std::mem::take(&mut *std::ptr::addr_of_mut!(WRITING)) { let _ = w.join(); } }
/// The client has started, nothing more is kept.
pub unsafe fn ends() { FOLDER = None; READ.clear() }

unsafe fn step(k: usize, args: &[u64]) -> u64 {
    static mut MET: [u32; STEPS.len()] = [0; STEPS.len()];
    static mut INSIDE: bool = false;
    let written = WRITTEN[k].unwrap().run;
    if INSIDE || !kernel::STARTS { return written(args) }
    let Some(folder) = (*std::ptr::addr_of!(FOLDER)).as_ref() else { return written(args) };
    let name = format!("{:x}.{}", STEPS[k], MET[k]);
    MET[k] += 1;
    INSIDE = true;
    let result = done(k, args, &name, folder);
    INSIDE = false;
    result
}
/// So often in a row a record may be of no use; then the step is left alone as long as the givens are the same.
const TRIES: u32 = 4;
/// How many words to each side `done` counts as beside one that differs: as far as the two ends of the greatest report the engine asks the system
/// for are apart (PERFORMANCE_INFORMATION, 104 bytes). In MEMORYSTATUSEX how full the memory is, a number of percent that is often the same in two
/// starts and another in the third, is kept by the engine 40 bytes from the nearest word that always differs, what is free.
const BESIDE: usize = 26;
unsafe fn done(k: usize, args: &[u64], name: &str, folder: &std::path::Path) -> u64 {
    let began = Instant::now();
    let (file, old) = (folder.join(format!("{name}.step")), folder.join(format!("{name}.before")));
    let kept = READ.remove(name).and_then(|r| r.join().ok().flatten()).filter(|r| r.givens == GIVENS);
    if kept.as_ref().is_some_and(|r| !r.left.is_empty()) || kept.is_none() && !KEEPS { return (WRITTEN[k].unwrap().run)(args) }
    let now = before(args);
    let mut anew = 0;
    if let Some(mut record) = kept {
        let mut fits = record.fits(&now);
        if record.after.memory.iter().any(|m| m[0] == 0 && !state::is_free(m[1], m[2])) { fits = Fits::Not("something of this process lies where its memory was".into()) }
        if let (Fits::All, true, false) = (&fits, record.proven, PROVES) {
            let Some(result) = record.put() else { return (WRITTEN[k].unwrap().run)(args) };
            println!("step {name}: put in place in {:.2} s, worked out it takes {:.1} s", began.elapsed().as_secs_f32(), record.took);
            if record.anew > 0 && KEEPS { record.anew = 0; writes(move || { let _ = write(&file, &record); }); }
            return result
        }
        if !KEEPS { return (WRITTEN[k].unwrap().run)(args) }
        anew = record.anew + 1;
        let other = match fits { Fits::All => Ok(Vec::new()), Fits::Pages(p) => Ok(p), Fits::Not(why) => Err(why) };
        match other.and_then(|pages| read::<Pages>(&old).map(|old| (pages, old)).ok_or("what stood there before is gone".into())) {
            Err(why) => println!("step {name}: another state, kept anew: {why}"),
            Ok((other, old)) => {
                // the words that differ before the step: theirs, ours
                let wanted: std::collections::HashSet<u64> = other.iter().copied().chain(record.vary.iter().map(|w| w & !(PAGE as u64 - 1))).collect();
                let known: std::collections::HashSet<u64> = record.vary.iter().copied().collect();
                let host = Host::now();
                let find = |at: u64, bytes: &mut [u8]| {
                    let word = |w: u64| (u32::from_le_bytes(bytes[(w - at) as usize..][..4].try_into().unwrap()), r32(w));
                    // both halves of what may be an address: the upper one is 0 in one start and 7 in another
                    let address = |w: u64| { let ((a, b), (c, d)) = (word(w & !7), word(w & !7 | 4)); a != b && c < 0x8000 && d < 0x8000 };
                    let sure = |w: u64| { let (a, b) = word(w); a != b || known.contains(&w) || address(w) || host.moves(r64(w & !7)) };
                    // what lies beside a word that differs: the rest of a report about the computer, of a text with such a number in it. It happened
                    // to be the same in these two starts, and nothing but the computer can make it another one, as all the rest is the same
                    let end = at + PAGE as u64;
                    let some: Vec<bool> = (at..end).step_by(4).map(|w| { let (a, b) = word(w); a != b }).collect();
                    if !some.contains(&true) && !(at..end).step_by(4).any(sure) { return Vec::new() }
                    let beside = |w: u64| { let k = (w - at) as usize / 4; some[k.saturating_sub(BESIDE)..(k + BESIDE + 1).min(some.len())].contains(&true) };
                    (at..end).step_by(4).filter_map(|w| { let s = sure(w); (s || beside(w)).then(|| (w, word(w), s)) }).collect::<Vec<_>>()
                };
                let mut all: Vec<(u64, (u32, u32), bool)> = old.go(|_| true, &find).into_iter().flatten().collect();
                for at in &wanted { if old.at.binary_search(at).is_err() { all.extend(find(*at, &mut [0; PAGE])) } }
                let (result, took, paths, did) = runs(k, args, &now);
                // where the step writes, only what is known to differ: whether such a word was left alone or written again nobody can tell
                let written: std::collections::HashSet<u64> = did.iter().flat_map(|d| &d.changed.at).chain(&record.after.changed.at).copied().collect();
                let vary: HashMap<u64, (u32, u32)> = all.into_iter().filter(|w| w.2 || !written.contains(&(w.0 & !(PAGE as u64 - 1)))).map(|w| (w.0, w.1)).collect();
                match did.and_then(|did| record.explains(&did, &vary, &old, &Host::now())) {
                    Ok(rules) => {
                        println!("step {name}: confirmed, {} words differ from start to start ({} new), {} of them behind it ({} new), {took:.1} s", vary.len(), vary.len() - record.vary.len(), record.rules.len() + rules.len(), rules.len());
                        if std::env::var_os("PLAY_MEMO_WORDS").is_some() { let mut v: Vec<_> = vary.iter().map(|(at, (a, b))| (*at, *a, *b, !known.contains(at))).collect(); v.sort_by_key(|x| (!(x.3 && x.1 != x.2), x.0)); for x in v.iter().take(1500) { println!("word {name} {:x} {:08x} {:08x}{}", x.0, x.1, x.2, if x.3 { " new" } else { "" }) } }
                        if PROVES && vary.len() == record.vary.len() && rules.is_empty() && record.proven { return result }
                        record.rules.extend(rules);
                        record.vary = vary.into_keys().collect();
                        record.vary.sort();
                        let mut by: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
                        for w in &record.vary { by.entry(w & !(PAGE as u64 - 1)).or_default().push(*w) }
                        record.without = old.go(|at| by.contains_key(&at), |at, bytes| (at, sum_without(bytes.as_ptr(), &by[&at])));
                        (record.proven, record.paths, record.anew) = (true, paths, anew);
                        writes(move || { let _ = write(&file, &record); });
                    }
                    Err(why) => {
                        println!("step {name}: not confirmed, {} words differ before it: {why}", vary.len());
                        let (left, givens) = (if anew >= TRIES { why } else { String::new() }, GIVENS.clone());
                        // begun anew at the next start
                        writes(move || { let _ = std::fs::remove_file(&old_of(&file)); let _ = write(&file, &Record { givens, left, anew, book: vec![("none".into(), String::new())], ..Default::default() }); });
                    }
                }
                return result
            }
        }
    }
    let had = Pages::copy(now.sums.iter().map(|x| x.0).collect());
    let looked = began.elapsed().as_secs_f32();
    let (result, took, paths, did) = runs(k, args, &now);
    let mut record = Record { givens: GIVENS.clone(), took, anew, ..Default::default() };
    match did {
        _ if took < WORTH_IT => record.left = "short".into(),
        _ if anew >= TRIES => record.left = "every start is another".into(),
        Err(why) => record.left = why,
        Ok(after) => match sources(&after.called, &had) { Err(why) => record.left = why, Ok(objects) => { record.objects = objects; Before { args: record.args, book: record.book, pieces: record.pieces, sums: record.sums } = { record.paths = paths; record.after = after; now } } },
    }
    println!("step {name}: {took:.1} s, {}", if record.left.is_empty() { format!("kept: {} pages before it, {} changed, {} files ({looked:.2} s to look)", had.at.len(), record.after.changed.at.len(), record.paths.len()) } else { format!("not kept: {}", record.left) });
    writes(move || { let _ = if record.left.is_empty() { write(&old, &had) } else { std::fs::remove_file(&old) }; let _ = write(&file, &record); });
    result
}
fn old_of(step: &std::path::Path) -> std::path::PathBuf { step.with_extension("before") }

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
