//! Checks ports against recorded calls of the original (engine/port-fixtures writes them). The memory a call read is put at
//! its original addresses, the port runs, its callees are answered from the record. Compared: every call with its arguments
//! and what it was handed in memory, every byte written outside the function's own stack, the result as wide as declared.
//!
//!     check::main(&[&PORT, ...])      arguments: [--all-cases] [--verbose] [RVA...]   FIXTURES = folder of the .fix files
//!
//! One line per function: `ok 3f1a20 name cases 12` or `FAIL 3f1a20 name case 3 of 12: what differs`.
#![allow(static_mut_refs)]
use crate::rt::*;
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, Write};

const IMAGE: u64 = 0x45AE000;
const PROBE: u32 = 0x1a21ef0;
#[link(name = "kernel32")] extern "system" {
    fn VirtualAlloc(at: u64, size: usize, kind: u32, protect: u32) -> u64;
    fn AddVectoredExceptionHandler(first: u32, handler: unsafe extern "system" fn(*const *const u64) -> i32) -> u64;
    fn SetErrorMode(mode: u32) -> u32;
}
type Bytes = Vec<(u64, Vec<u8>)>;
struct Call { target: u32, rsp: u64, regs: [u64; 4], xmm: [u64; 4], stack: [u64; 12], known: [u8; 12], rax: u64, xmm0: u64, effects: Bytes, inputs: Bytes }
struct Case { source: u32, regs: [u64; 20], rax: u64, xmm0: u64, first: Bytes, last: Bytes, calls: Vec<Call> }
struct Reader<'a>(&'a [u8], usize);
impl Reader<'_> {
    fn u32(&mut self) -> u32 { self.1 += 4; u32::from_le_bytes(self.0[self.1 - 4..self.1].try_into().unwrap()) }
    fn u64(&mut self) -> u64 { self.1 += 8; u64::from_le_bytes(self.0[self.1 - 8..self.1].try_into().unwrap()) }
    fn bytes(&mut self) -> Bytes {
        (0..self.u32()).map(|_| { let (a, n) = (self.u64(), self.u32() as usize); self.1 += n; (a, self.0[self.1 - n..self.1].to_vec()) }).collect()
    }
}
fn load(path: &str) -> Vec<Case> {
    let Ok(raw) = std::fs::read(path) else { return Vec::new() };
    let mut r = Reader(&raw, 8);
    (0..r.u32()).map(|_| {
        r.u32();
        let source = r.u32(); r.u32();
        let regs = std::array::from_fn(|_| r.u64());
        let (rax, xmm0) = (r.u64(), r.u64());
        let (first, last) = (r.bytes(), r.bytes());
        let calls = (0..r.u32()).map(|_| {
            let target = r.u32(); r.u32(); let rsp = r.u64();
            let (regs, xmm, stack) = (std::array::from_fn(|_| r.u64()), std::array::from_fn(|_| r.u64()), std::array::from_fn(|_| r.u64()));
            r.1 += 12;
            let known = r.0[r.1 - 12..r.1].try_into().unwrap();
            Call { target, rsp, regs, xmm, stack, known, rax: r.u64(), xmm0: r.u64(), effects: r.bytes(), inputs: r.bytes() }
        }).collect();
        Case { source, regs, rax, xmm0, first, last, calls }
    }).collect()
}

static mut CASE: *const Case = std::ptr::null();
static mut NEXT: usize = 0;
static mut WHERE: String = String::new();
/// Every port by its RVA, and the functions the recorder can name.
static mut TABLE: Option<HashMap<u32, &'static Port>> = None;
static mut SURE: BTreeMap<u32, [u8; 4]> = BTreeMap::new();
/// By caller and callee (0: through a pointer): the argument registers that were given a value at the call.
static mut GIVEN: BTreeMap<u32, BTreeMap<u32, u8>> = BTreeMap::new();
/// By caller and callee: how many low bits of each argument the caller sets (after `mov dl, 1` the rest is left to chance).
static mut PARTIAL: BTreeMap<u32, BTreeMap<u32, Vec<u32>>> = BTreeMap::new();
static mut ROOT: u32 = 0;
static mut KNOWN: BTreeMap<u32, ()> = BTreeMap::new();
static mut WIDTHS: Option<HashMap<u32, Vec<u32>>> = None;
static mut BLOCKS: BTreeMap<u64, bool> = BTreeMap::new();
fn say(text: String) -> ! { println!("{text}"); let _ = std::io::stdout().flush(); std::process::exit(3) }
unsafe fn fail(what: String) -> ! { say(format!("FAIL {WHERE}: {what}")) }
/// An address in words of the call's arguments: `rcx+0x230`.
unsafe fn place(a: u64) -> String {
    let c = &*CASE;
    if (BASE..BASE + IMAGE).contains(&a) { return format!("img(0x{:x})", a - BASE) }
    if a.abs_diff(c.regs[4]) < 1 << 20 { let d = a.wrapping_sub(c.regs[4]) as i64; return format!("frame{}0x{:x}", if d < 0 { "-" } else { "+" }, d.unsigned_abs()) }
    let near = ["rcx", "rdx", "r8", "r9"].iter().zip(&c.regs[..4]).filter(|(_, r)| **r > 0xFFFF && a >= **r && a - **r < 0x4000).min_by_key(|(_, r)| a - **r);
    near.map_or(format!("0x{a:x}"), |(n, r)| format!("{n}+0x{:x}", a - r))
}
unsafe extern "system" fn fault(p: *const *const u64) -> i32 {
    let (record, context) = (*p, *p.add(1));
    let code = *(record as *const u32);
    if code < 0xC000_0000 || code == 0xE06D_7363 { return 0 }
    let at = *record.add(5);
    let mut t = format!("exception {code:x}");
    if code == 0xC000_0005 { t = format!("{} memory the original did not touch: {} (0x{at:x})", if *record.add(4) == 0 { "reads" } else { "writes" }, place(at)) }
    let _ = context;
    fail(format!("{t}; after {} of {} calls", NEXT, (*CASE).calls.len()))
}
unsafe fn page(a: u64) -> bool {
    let p = a & !0xFFF;
    if BLOCKS.contains_key(&p) { return true }
    let block = a & !0xFFFF;
    if !BLOCKS.range(block..block + 0x10000).any(|_| true) && VirtualAlloc(block, 0x10000, 0x2000, 4) != block { return false }
    if VirtualAlloc(p, 0x1000, 0x1000, 4) != p { return false }
    BLOCKS.insert(p, true);
    true
}
unsafe fn answer(target: Target, args: &[u64]) -> u64 {
    let c = &*CASE;
    let rva = match target { Target::Rva(r) => r, Target::Address(a) if (BASE..BASE + IMAGE).contains(&a) => (a - BASE) as u32, Target::Address(_) => 0 };
    // the stack probe of a large frame has no effect a port could need: a port may leave it out
    while rva != PROBE && c.calls.get(NEXT).is_some_and(|n| n.target == PROBE) { NEXT += 1 }
    // a jump: the record shows it as a call only when both sides are functions of the translation
    if std::mem::replace(&mut TAIL, false) && c.calls.get(NEXT).map_or(true, |n| n.target != rva && n.target != 0) {
        if let Some(port) = TABLE.as_ref().unwrap().get(&rva) { // the record goes on inside the target: so does the check
            let mut all = args.to_vec();
            for k in all.len()..16 { all.push(if k < 4 { 0 } else { rd(SP + 0x28 + 8 * (k as u64 - 4)) }) }
            ROOT = rva;
            return (port.run)(&all)
        }
        if NEXT == c.calls.len() && matches!(target, Target::Address(_)) && !KNOWN.contains_key(&rva) { XMM[0] = c.xmm0 as u128; return c.rax } // a system function: its result is the function's
    }
    let Some(call) = c.calls.get(NEXT) else { fail(format!("call of 0x{rva:x} after the original's last one ({})", c.calls.len())) };
    let n = NEXT + 1;
    // the recorder names a callee it has no translation of 0
    if call.target != rva && !(call.target == 0 && !KNOWN.contains_key(&rva)) { fail(format!("call {n} of {}: 0x{rva:x}, the original calls 0x{:x}", c.calls.len(), call.target)) }
    let widths = WIDTHS.as_ref().unwrap().get(&rva);
    let partial = PARTIAL.get(&ROOT).and_then(|p| p.get(&if matches!(target, Target::Address(_)) { 0 } else { rva }));
    for (k, a) in args.iter().enumerate() {
        if PASSED >> k & 1 != 0 {
            // the width of a float argument is not in the record: 32 bits when the value handed over has no more
            let mask = if *a >> 32 == 0 { 0xFFFF_FFFF } else { !0 };
            if (a ^ call.xmm[k]) & mask != 0 { fail(format!("call {n} (0x{rva:x}): xmm{k} is 0x{:x}, the original's 0x{:x}", a & mask, call.xmm[k] & mask)) }
            continue;
        }
        let bits = match widths { Some(w) => match w.get(k) { Some(b) => *b, None => continue }, None => 32 };
        let bits = partial.and_then(|p| p.get(k)).map_or(bits, |b| bits.min(*b));
        let mask = if bits >= 64 { !0 } else { (1 << bits) - 1 };
        let (want, mask) = if k < 4 { (call.regs[k], mask) } else {
            let known = (0..8).filter(|b| call.known[k - 4] >> b & 1 != 0).fold(0u64, |m, b| m | 0xFF << (8 * b));
            (call.stack[k - 4], mask & known)
        };
        if (a ^ want) & mask != 0 { fail(format!("call {n} (0x{rva:x}): argument {} is 0x{:x} ({}), the original's 0x{:x} ({})", k + 1, a & mask, place(*a), want & mask, place(want))) }
    }
    // a register the callee reads has to be handed over
    if let Some(sure) = SURE.get(&call.target) {
        for k in args.len()..4 {
            let pointer = matches!(target, Target::Address(_));
            let given = GIVEN.get(&ROOT).map_or(15, |g| *g.get(&if pointer { 0 } else { rva }).unwrap_or(&0)); // a pair the code does not show is a jump into a part of the function
            if sure[k] != 0 && given >> k & 1 != 0 { fail(format!("call {n} (0x{:x}): argument {} is left out, the original's is 0x{:x} ({})", call.target, k + 1, call.regs[k], place(call.regs[k]))) }
        }
    }
    for (a, b) in &call.inputs {
        for (k, want) in b.iter().enumerate() {
            let at = a + k as u64;
            // the arguments on the stack were compared above
            if (call.rsp + 0x28..call.rsp + 0x28 + 8 * args.len().saturating_sub(4) as u64).contains(&at) || !page(at) { continue }
            let have: u8 = rd(at);
            if have != *want { fail(format!("call {n} (0x{rva:x}) reads {}: byte 0x{have:02x}, the original left 0x{want:02x} (whole run {:02x?} at {})", place(at), &b[..b.len().min(16)], place(*a))) }
        }
    }
    for (a, b) in &call.effects { for (k, v) in b.iter().enumerate() { if page(a + k as u64) { wr(a + k as u64, *v) } } }
    NEXT += 1;
    XMM = [call.xmm0 as u128, UNSET, UNSET, UNSET, UNSET, UNSET];
    call.rax
}
/// The recorded threads' tables of thread-local blocks (tls.txt beside the fixtures).
static mut TABLES: Vec<u64> = Vec::new();
const HOLE: u8 = 0xDD;
/// What an xmm register holds that the record does not know; upper halves are not recorded either.
const UNSET: u128 = 0xDDDD_DDDD_DDDD_DDDD_DDDD_DDDD_DDDD_DDDD;
unsafe fn run(port: &Port, case: &Case) {
    CASE = case;
    NEXT = 0;
    ROOT = port.rva;
    let entry = case.regs[4];
    let mut touched: BTreeMap<u64, ()> = BTreeMap::new();
    let mut need = |a: u64, n: u64| for p in (a >> 12)..=(a + n.max(1) - 1 >> 12) { touched.insert(p << 12, ()); };
    for (a, b) in case.first.iter().chain(&case.last).chain(case.calls.iter().flat_map(|c| c.effects.iter())) { need(*a, b.len() as u64) }
    need(entry - 0x18000, 0x18200);
    for p in touched.keys() {
        if !page(*p) { say(format!("ENV {WHERE}: address 0x{p:x} is taken in this process")) }
        std::ptr::write_bytes(*p as *mut u8, HOLE, 0x1000);
    }
    for (a, b) in &case.first { std::ptr::copy_nonoverlapping(b.as_ptr(), *a as *mut u8, b.len()) }
    // which recording the case is from shows in the slot it read
    let slot = 8 * if BLOCKS.contains_key(&(img(0x3b59358) & !0xFFF)) { r32(img(0x3b59358)) as u64 } else { 0 };
    TLS = TABLES.iter().copied().find(|t| case.first.iter().any(|(a, b)| (*a..*a + b.len() as u64).contains(&(t + slot)))).unwrap_or(1);
    let mut args: Vec<u64> = case.regs[..4].to_vec();
    for k in 0..12 { args.push(rd(entry + 0x28 + 8 * k)) }
    SP = entry;
    XMM = [case.regs[16] as u128, case.regs[17] as u128, case.regs[18] as u128, case.regs[19] as u128, UNSET, UNSET];
    CALLER = answer;
    let got = (port.run)(&args);
    while case.calls.get(NEXT).is_some_and(|n| n.target == PROBE) { NEXT += 1 }
    if NEXT != case.calls.len() { fail(format!("ends after {NEXT} of {} calls; the next is 0x{:x}", case.calls.len(), case.calls[NEXT].target)) }
    let mask = if port.result >= 64 { !0 } else { (1u64 << port.result) - 1 };
    if port.float_result { if (got ^ case.xmm0) & mask != 0 { fail(format!("xmm0 0x{:x}, the original's 0x{:x}", got & mask, case.xmm0 & mask)) } }
    else if port.result > 0 && (got ^ case.rax) & mask != 0 {
        if port.result != 8 || (got as u8 != 0) != (case.rax as u8 != 0) || got & 0xFF > 1 { fail(format!("result 0x{:x}, the original's 0x{:x}", got & mask, case.rax & mask)) }
    }
    // the pages as they have to be: what was there, what callees changed, what the function wrote
    let mut want: HashMap<u64, Vec<u8>> = HashMap::new();
    let mut put = |a: u64, b: &[u8]| for (k, v) in b.iter().enumerate() {
        let at = a + k as u64;
        want.entry(at & !0xFFF).or_insert_with(|| vec![HOLE; 0x1000])[(at & 0xFFF) as usize] = *v;
    };
    for (a, b) in &case.first { put(*a, b) }
    for c in &case.calls { for (a, b) in &c.effects { put(*a, b) } }
    for (a, b) in &case.last { put(*a, b) }
    for p in touched.keys() {
        let have = std::slice::from_raw_parts(*p as *const u8, 0x1000);
        for k in 0..0x1000usize {
            let at = p + k as u64;
            if at >= entry - (1 << 20) && at < entry + 0x88 { continue }
            let w = want.get(p).map_or(HOLE, |w| w[k]);
            if have[k] != w {
                let known = case.last.iter().any(|(a, b)| (*a..a + b.len() as u64).contains(&at));
                fail(format!("after the call {} holds 0x{:02x}, the original {} (dword 0x{:x})", place(at), have[k],
                    if known { format!("wrote 0x{w:02x}") } else if w == HOLE { "did not write there".into() } else { format!("left 0x{w:02x}") }, rd::<u32>(at & !3)));
            }
        }
    }
}

unsafe fn worker(ports: &[&Port], folder: &str) {
    BASE = 0x7FF6_D69A_0000; // where the recorded process has the image (snapshot_06)
    SetErrorMode(3);
    AddVectoredExceptionHandler(1, fault);
    std::panic::set_hook(Box::new(|i| { let t = i.to_string(); if CASE.is_null() { say(format!("FAIL {WHERE}: {t}")) } fail(t.replace('\n', " ")) }));
    let widths = std::fs::read_to_string(format!("{folder}/../widths.tsv")).unwrap_or_default();
    WIDTHS = Some(widths.lines().filter_map(|l| { let mut f = l.split('\t'); Some((u32::from_str_radix(f.next()?, 16).ok()?, f.next()?.split_whitespace().filter_map(|x| x.parse().ok()).collect())) }).collect());
    // what the machine code of the callee reads of each register: the narrower of both views
    let code = std::fs::read_to_string(format!("{folder}/../widths_code.tsv")).unwrap_or_default();
    for l in code.lines() {
        let (Some((rva, bits)), Some(table)) = (l.split_once('\t'), WIDTHS.as_mut()) else { continue };
        let Some(old) = u32::from_str_radix(rva, 16).ok().and_then(|r| table.get_mut(&r)) else { continue };
        for (o, n) in old.iter_mut().zip(bits.split(' ')) { *o = (*o).min(n.parse().unwrap()) }
    }
    for l in std::fs::read_to_string(format!("{folder}/../widths_sure.tsv")).unwrap_or_default().lines() {
        let Some((rva, bits)) = l.split_once('\t') else { continue };
        let mut row = [0u8; 4];
        for (o, n) in row.iter_mut().zip(bits.split(' ')) { *o = n.parse().unwrap() }
        SURE.insert(u32::from_str_radix(rva, 16).unwrap(), row);
    }
    for l in std::fs::read_to_string(format!("{folder}/../given.tsv")).unwrap_or_default().lines() {
        let Some((rva, all)) = l.split_once('\t') else { continue };
        let row = all.split_whitespace().filter_map(|x| x.split_once(':')).map(|(f, m)| (u32::from_str_radix(f, 16).unwrap(), m.parse().unwrap())).collect();
        GIVEN.insert(u32::from_str_radix(rva, 16).unwrap(), row);
    }
    for l in std::fs::read_to_string(format!("{folder}/../partial.tsv")).unwrap_or_default().lines() {
        let Some((rva, all)) = l.split_once('\t') else { continue };
        let row = all.split_whitespace().filter_map(|x| x.split_once(':')).map(|(f, m)| (u32::from_str_radix(f, 16).unwrap(), m.split(',').map(|b| b.parse().unwrap()).collect())).collect();
        PARTIAL.insert(u32::from_str_radix(rva, 16).unwrap(), row);
    }
    KNOWN = std::fs::read_to_string(format!("{folder}/../recorded.txt")).unwrap_or_default().split_whitespace().filter_map(|t| u32::from_str_radix(t, 16).ok()).map(|r| (r, ())).collect();
    TABLE = Some(ports.iter().map(|p| (p.rva, std::mem::transmute::<&Port, &'static Port>(*p))).collect());
    let verbose = std::env::var_os("PORT_VERBOSE").is_some();
    TABLES = std::fs::read_to_string(format!("{folder}/tls.txt")).unwrap_or_default().split_whitespace().filter_map(|t| u64::from_str_radix(t, 16).ok()).collect();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let (k, skip) = line.split_once(' ').unwrap();
        let (port, skip): (&Port, usize) = (ports[k.parse::<usize>().unwrap()], skip.parse().unwrap());
        WHERE = format!("{:x} {}", port.rva, port.name);
        let cases = load(&format!("{folder}/{:x}.fix", port.rva));
        if cases.is_empty() { println!("none {WHERE}"); continue }
        for (k, case) in cases.iter().enumerate().skip(skip) {
            WHERE = format!("{:x} {} case {} of {}", port.rva, port.name, k, cases.len());
            println!("at {WHERE}");
            run(port, case);
            if verbose { println!("  case {k}: tick {} calls {} written {} ok", case.source, case.calls.len(), case.last.iter().map(|r| r.1.len()).sum::<usize>()) }
        }
        println!("ok {:x} {} cases {}", port.rva, port.name, cases.len());
        let _ = std::io::stdout().flush();
    }
}

/// Runs the ports in worker processes (a wrong port may crash its process); true when all agree.
pub fn main(ports: &[&Port]) -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = std::env::var("FIXTURES").unwrap_or_else(|_| ".codex-local/port/fix3".into());
    if args.first().is_some_and(|a| a == "--worker") { unsafe { worker(ports, &folder) } return true }
    let every = args.iter().any(|a| a == "--all-cases");
    let chosen: Vec<u32> = args.iter().filter_map(|a| u32::from_str_radix(a.trim_start_matches("0x"), 16).ok()).collect();
    let mut work: Vec<(usize, usize, u32)> = (0..ports.len()).filter(|k| chosen.is_empty() || chosen.contains(&ports[*k].rva)).map(|k| (k, 0, 0)).collect();
    work.reverse();
    let queue = std::sync::Mutex::new(work);
    let results = std::sync::Mutex::new(BTreeMap::<u32, Vec<String>>::new());
    let threads = std::env::var("PORT_THREADS").ok().and_then(|t| t.parse().ok()).unwrap_or(8).min(ports.len().max(1));
    std::thread::scope(|s| for _ in 0..threads { s.spawn(|| loop {
        let batch: Vec<_> = { let mut q = queue.lock().unwrap(); let n = q.len().saturating_sub(40); q.split_off(n) };
        if batch.is_empty() { break }
        let mut batch: std::collections::VecDeque<_> = batch.into_iter().rev().collect();
        while !batch.is_empty() {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap()).arg("--worker").env("FIXTURES", &folder)
                .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().unwrap();
            let mut to = child.stdin.take().unwrap();
            for (k, skip, _) in &batch { let _ = writeln!(to, "{k} {skip}"); }
            drop(to);
            let (send, receive) = std::sync::mpsc::channel();
            let out = child.stdout.take().unwrap();
            std::thread::spawn(move || for l in std::io::BufReader::new(out).lines().map_while(Result::ok) { if send.send(l).is_err() { break } });
            let (mut last, mut settled) = (String::new(), false);
            loop {
                match receive.recv_timeout(std::time::Duration::from_secs(10)) {
                    Ok(l) => {
                        let front = batch.front().map(|b| ports[b.0].rva);
                        let mut add = |t: String| { if let Some(r) = front { results.lock().unwrap().entry(r).or_default().push(t) } };
                        if let Some(l) = l.strip_prefix("at ") { last = l.into() }
                        else if l.starts_with("ok ") || l.starts_with("none ") { add(l); batch.pop_front(); }
                        else if l.starts_with("ENV ") {
                            let b = batch.front_mut().unwrap(); b.2 += 1;
                            if b.2 > 12 { add(l); batch.pop_front(); }
                            settled = true;
                        } else if l.starts_with("FAIL ") {
                            add(l);
                            let at = last.split(" case ").nth(1).and_then(|t| t.split(' ').next()).and_then(|t| t.parse::<usize>().ok()).unwrap_or(0);
                            if every { batch.front_mut().unwrap().1 = at + 1 } else { batch.pop_front(); }
                            settled = true;
                        } else { add(l) }
                    }
                    Err(e) => {
                        if !settled && !batch.is_empty() {
                            let r = ports[batch.front().unwrap().0].rva;
                            let why = if matches!(e, std::sync::mpsc::RecvTimeoutError::Timeout) { "no end within 10 s" } else { "the test process died (endless recursion?)" };
                            results.lock().unwrap().entry(r).or_default().push(format!("FAIL {last}: {why}"));
                            batch.pop_front();
                        }
                        break;
                    }
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }); });
    let results = results.into_inner().unwrap();
    let (mut ok, mut bad, mut none, mut env) = (0, 0, 0, 0);
    for lines in results.values() {
        for l in lines { println!("{l}") }
        let has = |p: &str| lines.iter().any(|l| l.starts_with(p));
        if has("FAIL ") { bad += 1 } else if has("ENV ") { env += 1 } else if has("none ") { none += 1 } else { ok += 1 }
    }
    println!("{ok} agree, {bad} differ, {none} without recorded calls, {env} not placed in memory");
    bad == 0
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
