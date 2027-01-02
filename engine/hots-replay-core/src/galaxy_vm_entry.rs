//! [сессия sim-host, 2026-12-04] The entries into the Galaxy interpreter (Base98785): a script function called with
//! arguments (`0x1ff4ab0` → `0x1ff22e0` → `0x1ff90f0`) and a waiting thread resumed (`0x1ff4860` → `0x1ff9020`),
//! both around [`crate::galaxy_vm::interpret`] (`0x1ff94e0`).
//!
//! A thread (`rcx` of the interpreter: its state) keeps its id at `+0x10` and the interpreter's registers at
//! `+0x18`..`+0x30` (see [`crate::galaxy_vm`]); `[0x4120b3c]` is the id of the thread running, `[0x4020970]` the
//! id of the thread whose script runs (switched by `0x1ff4ab0` / `0x1ff4860` through references `0x1ff8f80`).
//! A call puts its arguments on the VM stack from offset 4 (the handles among them counted, their slots kept), the
//! return offset 0 and caller word 0 above them, the frame there, the callee's locals zeroed; the result, when the
//! caller asked for one (`out`) and the run ended with status 0, is popped into `out`.
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`); checked against the call lists of ticks 1000..1019
//! (`full_trace_tree.py --fixtures .. --watch 1ff9020,1ff90f0,1ff22e0,1ff4ab0,1ff4860`).

use crate::galaxy_vm::{FUNCTIONS, HANDLES, RUNNING, SLOTS, STACK};

/// The status of a run left waiting (a native suspended it).
pub const WAITING: u32 = 0x2008006d;
/// `0x1ff90f0`: the arguments do not match the function's signature (record `+0x40`).
pub const BAD_SIGNATURE: u32 = 0x20080083;
/// The id of the thread running (`[0x4120b3c]`).
pub const RUNNING_THREAD: u64 = 0x4120b3c;
/// The id of the thread whose script runs (`[0x4020970]`).
pub const SCRIPT_THREAD: u64 = 0x4020970;

/// The engine around the entries. Addresses of the image are RVAs; `site` is a call's return address.
pub trait VmEntryHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u16(&mut self, at: u64) -> u16;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, value: u8);
    fn write_u16(&mut self, at: u64, value: u16);
    fn write_u32(&mut self, at: u64, value: u32);
    fn write_u64(&mut self, at: u64, value: u64);
    /// A local of the entry (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `0x1ef33c0(n)` / `0x1ef3420(n)`: the engine's nesting counter `n` (0x28) up / down around a run.
    fn f1ef33c0(&mut self, site: u32, n: u32);
    fn f1ef3420(&mut self, site: u32, n: u32);
    /// `0x1ff94e0(thread)`: the interpreter ([`crate::galaxy_vm::interpret`]).
    fn f1ff94e0(&mut self, site: u32, thread: u64) -> u32;
    /// `0x200d830(thread, status)`: a run's error reported.
    fn f200d830(&mut self, site: u32, thread: u64, status: u32);
    /// `0x7c61d0(&id)`: the thread `id` ran.
    fn f7c61d0(&mut self, site: u32, id: u64);
    /// `0x200de40(thread)`: a called thread that ended in error or waits (when asked) let go.
    fn f200de40(&mut self, site: u32, thread: u64);
    /// `0x1fed3b0()`: the number of script functions.
    fn f1fed3b0(&mut self, site: u32) -> u32;
    /// `0x1ff22e0(thread, function, out, va..)` ([`call_variadic`]).
    fn f1ff22e0(&mut self, site: u32, thread: u64, function: u32, out: u64, va: &[u64]) -> u32;
    /// `0x1ff90f0(thread, function, flag, out, va)` ([`call`]).
    fn f1ff90f0(&mut self, site: u32, thread: u64, function: u32, flag: bool, out: u64, va: &[u64]) -> u32;
    /// `0x1ff9020(thread, out)` ([`resume`]).
    fn f1ff9020(&mut self, site: u32, thread: u64, out: u64) -> u32;
    /// `0x1ff8f80(&reference, &id)`: a counted reference to the thread `[id]` into `[reference]` (0: none).
    fn f1ff8f80(&mut self, site: u32, reference: u64, id: u64);
    /// `0x200d510(thread, 0)`, `0x200e030(thread)`, `0x200dfd0(thread)`, `0x1ff8d00(thread, status)`: the thread's
    /// bookkeeping around a switch and a resume.
    fn f200d510(&mut self, site: u32, thread: u64, value: u32);
    fn f200e030(&mut self, site: u32, thread: u64);
    fn f200dfd0(&mut self, site: u32, thread: u64);
    fn f1ff8d00(&mut self, site: u32, thread: u64, status: u32);
    /// `0x1ff5d40(&id, &previous, waiting)`: the switch back to the previous script thread.
    fn f1ff5d40(&mut self, site: u32, id: u64, previous: u64, waiting: bool);
    /// `[[object] + 0x18](object)`: a counted reference let go.
    fn release(&mut self, site: u32, object: u64);
    /// The profiler scope of `0x1ff4ab0` (the thread-local list `gs:[0x58][[0x3b59358]] + 0x18`): a frame named by
    /// the function's name (record `+0x28`, `length` bytes) pushed, popped; `0x2f18b0()` (true: the list head is
    /// noted in `[0x3365d38]`).
    fn profile_push(&mut self, name: u64, length: u64);
    fn profile_pop(&mut self);
    fn f2f18b0(&mut self, site: u32) -> bool;
    fn profile_note(&mut self);
}

/// `0x1ff9020(thread, out)`: the thread's run resumed; its status (`+0x18`) returned, the result popped into `out`
/// (when not 0) after a run that ended with status 0, else `out` 0.
pub fn resume<H: VmEntryHost>(h: &mut H, thread: u64, out: u64) -> u32 {
    h.f1ef33c0(0x1ff903f, 0x28);
    run(h, thread, out, 0x1ff905d, 0x1ff9075, 0x1ff908c);
    let status = h.read_u32(thread + 0x18);
    h.f1ef3420(0x1ff90dd, 0x28);
    status
}

/// The run of `0x1ff9020` / `0x1ff90f0`: status [`RUNNING`], the running thread's id switched around the
/// interpreter, an error reported, `0x7c61d0`, the result popped into `out`.
fn run<H: VmEntryHost>(h: &mut H, thread: u64, out: u64, at_run: u32, at_error: u32, at_ran: u32) {
    let id = h.read_u32(thread + 0x10);
    h.write_u32(thread + 0x18, RUNNING);
    let previous = h.read_u32(RUNNING_THREAD);
    h.write_u32(RUNNING_THREAD, id);
    let status = h.f1ff94e0(at_run, thread);
    h.write_u32(thread + 0x18, status);
    if status != 0 && status != WAITING {
        h.f200d830(at_error, thread, status);
    }
    h.write_u32(RUNNING_THREAD, previous);
    let local = h.local(4);
    let id = h.read_u32(thread + 0x10);
    h.write_u32(local, id);
    h.f7c61d0(at_ran, local);
    if out != 0 {
        if h.read_u32(thread + 0x18) == 0 {
            let sp = h.read_u32(thread + 0x24) as i32;
            h.write_u32(thread + 0x24, sp.wrapping_sub(4) as u32);
            let value = h.read_u32((STACK as i64 + sp as i64 - 4) as u64);
            h.write_u32(out, value);
            let slots = h.read_u32(thread + 0x28) as i32;
            let top = h.read_u16((SLOTS as i64 + slots as i64 - 2) as u64) as u32;
            if h.read_u32(thread + 0x24) == top {
                h.write_u32(thread + 0x28, slots.wrapping_sub(2) as u32);
            }
        } else {
            h.write_u32(out, 0);
        }
    }
}

/// `0x1ff22e0(thread, function, out, va..)`: [`call`] without the flag.
pub fn call_variadic<H: VmEntryHost>(h: &mut H, thread: u64, function: u32, out: u64, va: &[u64]) -> u32 {
    h.f1ff90f0(0x1ff2303, thread, function, false, out, va)
}

/// `0x1ff90f0(thread, function, flag, out, va)`: script function `function` called on `thread` with the arguments
/// of `va` (8-byte slots: the result's type, then per argument its type and, unless the type is `-`, its value,
/// up to 16; `)` ends), checked against the function's signature (`BAD_SIGNATURE` when it differs); a lower-case
/// type is a handle (counted, its slot kept). `0x200de40` lets the thread go after an error, and after a wait when
/// `flag`.
pub fn call<H: VmEntryHost>(h: &mut H, thread: u64, function: u32, flag: bool, out: u64, va: &[u64]) -> u32 {
    let signature = h.local(0x40);
    let mut values = [0u32; 16];
    let mut kinds = [0u8; 16];
    let mut count = 0usize;
    let mut slot = 0usize;
    h.write_u8(signature, va[0] as u8);
    h.write_u8(signature + 1, b'(');
    let mut kind = va[1] as u8;
    slot += 1;
    h.write_u8(signature + 2, kind);
    let mut length = 3u64;
    if kind != b')' {
        loop {
            if kind != b'-' {
                if count >= 16 {
                    break;
                }
                values[count] = va[slot + 1] as u32;
                slot += 1;
                kinds[count] = kind;
                count += 1;
            }
            kind = va[slot + 1] as u8;
            slot += 1;
            h.write_u8(signature + length, kind);
            length += 1;
            if kind == b')' {
                break;
            }
        }
    }
    h.write_u8(signature + length, 0);
    let table = h.read_u64(FUNCTIONS);
    let record = h.read_u64(table + 8 * function as i32 as i64 as u64);
    let expected = h.read_u64(record + 0x40);
    let mut i = 0;
    loop {
        let (a, b) = (h.read_u8(signature + i), h.read_u8(expected + i));
        if a != b {
            return BAD_SIGNATURE;
        }
        if b == 0 {
            break;
        }
        i += 1;
    }
    h.write_u32(thread + 0x28, 2);
    let mut cell = STACK + 4;
    for k in (0..count).rev() {
        let value = values[k];
        h.write_u32(cell, value);
        cell += 4;
        if kinds[k].wrapping_sub(0x61) <= 0x19 {
            let slots = h.read_u32(thread + 0x28) as i32;
            h.write_u16((SLOTS as i64 + slots as i64) as u64, (cell - STACK - 4) as u16);
            h.write_u32(thread + 0x28, slots.wrapping_add(2) as u32);
            let handles = h.read_u64(HANDLES);
            let at = handles + 16 * (value & 0xffff) as u64 + 4;
            let n = h.read_u16(at).wrapping_add(1);
            h.write_u16(at, n);
        }
    }
    h.write_u64(cell, 0);
    let frame = count as u32 * 4 + 0xc;
    h.write_u32(thread + 0x24, frame);
    h.write_u32(thread + 0x20, frame);
    h.write_u16(thread + 0x2c, function as u16);
    let table = h.read_u64(FUNCTIONS);
    let record = h.read_u64(table + 8 * function as i32 as i64 as u64);
    let pc = h.read_u32(record + 8);
    h.write_u32(thread + 0x1c, pc);
    h.write_u32(thread + 0x30, if out != 0 { 0x10000 } else { 0 });
    let locals = h.read_u32(record);
    let base = STACK + frame as u64;
    for q in 0..(locals >> 1) as u64 {
        h.write_u64(base + 8 * q, 0);
    }
    if locals & 1 != 0 {
        h.write_u32(base + 4 * (locals - 1) as u64, 0);
    }
    let sp = h.read_u32(thread + 0x24).wrapping_add(locals.wrapping_mul(4));
    h.write_u32(thread + 0x24, sp);
    h.f1ef33c0(0x1ff92bb, 0x28);
    run(h, thread, out, 0x1ff92d9, 0x1ff92f1, 0x1ff930e);
    let status = h.read_u32(thread + 0x18);
    h.f1ef3420(0x1ff9351, 0x28);
    if (flag && status == WAITING) || (status != 0 && status != WAITING) {
        h.f200de40(0x1ff937a, thread);
    }
    status
}

/// The sites of the switch of the script thread inlined in `0x1ff4ab0` and `0x1ff4860`.
struct SwitchSites {
    current: u32,
    leave: u32,
    left: u32,
    target: u32,
    enter: u32,
    entered: u32,
}

/// `[0x4020970]` switched to the thread id at `id` when it differs: the current thread left (`0x200e030`), the
/// new one entered (`0x200dfd0`), the references let go; the id it held before returned (the switch back's).
fn switch_thread<H: VmEntryHost>(h: &mut H, id: u64, first: u64, second: u64, s: &SwitchSites) -> u32 {
    let wanted = h.read_u32(id);
    let current = h.read_u32(SCRIPT_THREAD);
    if current == wanted {
        return current;
    }
    h.f1ff8f80(s.current, first, SCRIPT_THREAD);
    let thread = h.read_u64(first);
    if thread != 0 {
        h.f200e030(s.leave, thread);
        let thread = h.read_u64(first);
        if thread != 0 {
            h.release(s.left, thread);
        }
    }
    h.f1ff8f80(s.target, second, id);
    let thread = h.read_u64(second);
    if thread != 0 {
        h.f200dfd0(s.enter, thread);
    }
    let previous = h.read_u32(SCRIPT_THREAD);
    let wanted = h.read_u32(id);
    h.write_u32(SCRIPT_THREAD, wanted);
    let thread = h.read_u64(second);
    if thread != 0 {
        h.release(s.entered, thread);
    }
    previous
}

/// `0x1ff4ab0(id, function, flag, a, b)`: script function `function` (signature `?(??)`, arguments `a`, `b`)
/// called on the thread `[id]` (switched to as the script thread, then back) in the function's profiler scope;
/// `[flag]` = the result is not 0; the status returned.
pub fn call_with_two<H: VmEntryHost>(h: &mut H, id: u64, function: u32, flag: u64, a: u8, b: u8) -> u32 {
    let count = h.f1fed3b0(0x1ff4ad6);
    let name = if function < count {
        let table = h.read_u64(FUNCTIONS);
        let record = h.read_u64(table + 8 * function as u64);
        h.read_u64(record + 0x28)
    } else {
        0
    };
    let mut length = 0u64;
    while h.read_u8(name + length) != 0 {
        length += 1;
    }
    h.profile_push(name, length);
    if h.f2f18b0(0x1ff4b7a) {
        h.profile_note();
    }
    let wanted = h.local(4);
    let value = h.read_u32(id);
    h.write_u32(wanted, value);
    let (first, second) = (h.local(8), h.local(8));
    let sites = SwitchSites {
        current: 0x1ff4ba7,
        leave: 0x1ff4bb5,
        left: 0x1ff4bc4,
        target: 0x1ff4bd1,
        enter: 0x1ff4bdf,
        entered: 0x1ff4bfd,
    };
    let previous = switch_thread(h, wanted, first, second, &sites);
    let reference = h.local(8);
    h.f1ff8f80(0x1ff4c0d, reference, SCRIPT_THREAD);
    let out = h.local(4);
    h.write_u32(out, 0);
    let thread = h.read_u64(reference);
    let va = [0x3f, 0x3f, a as u64, 0x3f, b as u64, 0x29];
    let status = h.f1ff22e0(0x1ff4c51, thread, function, out, &va);
    let result = h.read_u32(out);
    h.write_u8(flag, (result != 0) as u8);
    let back = h.local(4);
    h.write_u32(back, previous);
    h.f1ff5d40(0x1ff4c76, wanted, back, status == WAITING);
    let thread = h.read_u64(reference);
    if thread != 0 {
        h.release(0x1ff4c85, thread);
        h.write_u64(reference, 0);
    }
    h.profile_pop();
    if h.f2f18b0(0x1ff4c99) {
        h.profile_note();
    }
    status
}

/// `0x1ff4860(id)`: the waiting thread `[id]` resumed as the script thread (`0x200d510` first), `0x1ff8d00` with
/// its status, the script thread switched back; the status returned.
pub fn resume_thread<H: VmEntryHost>(h: &mut H, id: u64) -> u32 {
    let own = h.local(8);
    h.f1ff8f80(0x1ff4877, own, id);
    let thread = h.read_u64(own);
    h.f200d510(0x1ff4883, thread, 0);
    let wanted = h.local(4);
    let value = h.read_u32(id);
    h.write_u32(wanted, value);
    let (first, second) = (h.local(8), h.local(8));
    let sites = SwitchSites {
        current: 0x1ff48a4,
        leave: 0x1ff48b3,
        left: 0x1ff48c3,
        target: 0x1ff48d2,
        enter: 0x1ff48e1,
        entered: 0x1ff4901,
    };
    let previous = switch_thread(h, wanted, first, second, &sites);
    let reference = h.local(8);
    h.f1ff8f80(0x1ff4912, reference, SCRIPT_THREAD);
    let thread = h.read_u64(reference);
    let status = h.f1ff9020(0x1ff491e, thread, 0);
    let thread = h.read_u64(reference);
    h.f1ff8d00(0x1ff492c, thread, status);
    h.write_u32(wanted, previous);
    h.f1ff5d40(0x1ff4949, first, wanted, status == WAITING);
    let thread = h.read_u64(reference);
    if thread != 0 {
        h.release(0x1ff4959, thread);
        h.write_u64(reference, 0);
    }
    let thread = h.read_u64(own);
    if thread != 0 {
        h.release(0x1ff4972, thread);
    }
    status
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::trace_fixture::{assert_same_calls, Call, Run};
    use std::collections::HashMap;

    /// The entries' calls against a traced call list. Decisions come from the trace: an error status when the
    /// error report follows, a reference to a thread when a call on it follows, a signature that matches when the
    /// run follows. The interpreter is entered inside its caller's page: the trace shows it as `0:1ff94e0`.
    struct Recorder {
        traced: Vec<Call>,
        calls: Vec<Call>,
        memory: HashMap<u64, u8>,
        locals: u64,
        signature: u64,
        /// The reference `0x1ff8f80` wrote last at the sites of the switch's first reference.
        first: u64,
    }

    const SIGNATURE: u64 = 0x7000_0000;
    const ID: u64 = 0x6000_0000;

    impl Recorder {
        fn new(traced: Vec<Call>) -> Self {
            let mut r = Recorder { traced, calls: Vec::new(), memory: HashMap::new(), locals: 0x5000_0000, signature: 0,
                                   first: 0 };
            r.write_u32(ID, 5);
            r.write_u32(SCRIPT_THREAD, 5);
            r
        }
        fn has_site(&self, site: u32) -> bool {
            self.traced.iter().any(|c| c.0 == site)
        }
        fn call(&mut self, site: u32, target: u32) {
            self.calls.push((site, target));
        }
        fn byte(&self, at: u64) -> u8 {
            *self.memory.get(&at).unwrap_or(&0)
        }
        fn check(&self) {
            assert_same_calls(&self.calls, &self.traced);
        }
    }

    impl VmEntryHost for Recorder {
        fn read_u8(&mut self, at: u64) -> u8 {
            if (SIGNATURE..SIGNATURE + 0x40).contains(&at) {
                // the function's signature: the one built when the run follows
                let i = at - SIGNATURE;
                return if self.has_site(0x1ff92bb) { self.byte(self.signature + i) } else { 0xff };
            }
            self.byte(at)
        }
        fn read_u16(&mut self, at: u64) -> u16 {
            u16::from_le_bytes([self.byte(at), self.byte(at + 1)])
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            (0..4).fold(0, |v, i| v | (self.byte(at + i) as u32) << (8 * i))
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            if at == 0x40 {
                return SIGNATURE; // record 0 + 0x40 (the table pointer reads 0)
            }
            (0..8).fold(0, |v, i| v | (self.byte(at + i) as u64) << (8 * i))
        }
        fn write_u8(&mut self, at: u64, value: u8) {
            self.memory.insert(at, value);
        }
        fn write_u16(&mut self, at: u64, value: u16) {
            for (i, b) in value.to_le_bytes().into_iter().enumerate() {
                self.memory.insert(at + i as u64, b);
            }
        }
        fn write_u32(&mut self, at: u64, value: u32) {
            for (i, b) in value.to_le_bytes().into_iter().enumerate() {
                self.memory.insert(at + i as u64, b);
            }
        }
        fn write_u64(&mut self, at: u64, value: u64) {
            for (i, b) in value.to_le_bytes().into_iter().enumerate() {
                self.memory.insert(at + i as u64, b);
            }
        }
        fn local(&mut self, bytes: u32) -> u64 {
            let at = self.locals;
            self.locals += (bytes as u64 + 15) & !15;
            if bytes == 0x40 {
                self.signature = at;
            }
            at
        }
        fn f1ef33c0(&mut self, site: u32, _n: u32) {
            self.call(site, 0x1ef33c0);
        }
        fn f1ef3420(&mut self, site: u32, _n: u32) {
            self.call(site, 0x1ef3420);
        }
        fn f1ff94e0(&mut self, _site: u32, _thread: u64) -> u32 {
            self.call(0, 0x1ff94e0);
            if self.has_site(0x1ff9075) || self.has_site(0x1ff92f1) {
                0x20080080
            } else {
                0
            }
        }
        fn f200d830(&mut self, site: u32, _thread: u64, _status: u32) {
            self.call(site, 0x200d830);
        }
        fn f7c61d0(&mut self, site: u32, _id: u64) {
            self.call(site, 0x7c61d0);
        }
        fn f200de40(&mut self, site: u32, _thread: u64) {
            self.call(site, 0x200de40);
        }
        fn f1fed3b0(&mut self, site: u32) -> u32 {
            self.call(site, 0x1fed3b0);
            0
        }
        fn f1ff22e0(&mut self, site: u32, _thread: u64, _function: u32, _out: u64, _va: &[u64]) -> u32 {
            self.call(site, 0x1ff22e0);
            0
        }
        fn f1ff90f0(&mut self, site: u32, _t: u64, _f: u32, _flag: bool, _out: u64, _va: &[u64]) -> u32 {
            self.call(site, 0x1ff90f0);
            0
        }
        fn f1ff9020(&mut self, site: u32, _thread: u64, _out: u64) -> u32 {
            self.call(site, 0x1ff9020);
            0
        }
        fn f1ff8f80(&mut self, site: u32, reference: u64, _id: u64) {
            self.call(site, 0x1ff8f80);
            // a thread when a call on it follows
            let user = match site {
                0x1ff4ba7 => 0x1ff4bb5,
                0x1ff4bd1 => 0x1ff4bdf,
                0x1ff4c0d => 0x1ff4c85,
                0x1ff4877 => 0x1ff4972,
                0x1ff48a4 => 0x1ff48b3,
                0x1ff48d2 => 0x1ff48e1,
                0x1ff4912 => 0x1ff4959,
                other => panic!("0x1ff8f80 at {other:x}"),
            };
            let thread = if self.has_site(user) { 0x8000_0000 } else { 0 };
            self.write_u64(reference, thread);
            if matches!(site, 0x1ff4ba7 | 0x1ff48a4) {
                self.first = reference;
            }
        }
        fn f200d510(&mut self, site: u32, _thread: u64, _value: u32) {
            self.call(site, 0x200d510);
        }
        fn f200e030(&mut self, site: u32, _thread: u64) {
            self.call(site, 0x200e030);
            let left = if site == 0x1ff4bb5 { 0x1ff4bc4 } else { 0x1ff48c3 };
            let thread = if self.has_site(left) { 0x8000_0000 } else { 0 };
            self.write_u64(self.first, thread);
        }
        fn f200dfd0(&mut self, site: u32, _thread: u64) {
            self.call(site, 0x200dfd0);
        }
        fn f1ff8d00(&mut self, site: u32, _thread: u64, _status: u32) {
            self.call(site, 0x1ff8d00);
        }
        fn f1ff5d40(&mut self, site: u32, _id: u64, _previous: u64, _waiting: bool) {
            self.call(site, 0x1ff5d40);
        }
        fn release(&mut self, site: u32, _object: u64) {
            // a virtual call: the trace's target
            let target = self.traced.get(self.calls.len()).filter(|c| c.0 == site).map_or(0, |c| c.1);
            self.call(site, target);
        }
        fn profile_push(&mut self, _name: u64, _length: u64) {}
        fn profile_pop(&mut self) {}
        fn f2f18b0(&mut self, site: u32) -> bool {
            self.call(site, 0x2f18b0);
            false
        }
        fn profile_note(&mut self) {}
    }

    fn own(run: &Run, range: std::ops::Range<u32>) -> Vec<Call> {
        run.own_calls(range).into_iter().map(|c| c.call).collect()
    }

    /// The switch of the script thread runs when the trace shows its first reference.
    fn switching(r: &mut Recorder, site: u32) {
        if r.has_site(site) {
            r.write_u32(SCRIPT_THREAD, 6);
        }
    }

    pub fn check_resume(run: &Run) {
        let mut r = Recorder::new(own(run, 0x1ff9020..0x1ff90ef));
        resume(&mut r, 0x9000_0000, 0);
        r.check();
    }

    pub fn check_call(run: &Run) {
        let mut r = Recorder::new(own(run, 0x1ff90f0..0x1ff9398));
        call(&mut r, 0x9000_0000, 0, false, 0, &[b'v' as u64, b')' as u64]);
        r.check();
    }

    pub fn check_call_variadic(run: &Run) {
        let mut r = Recorder::new(own(run, 0x1ff22e0..0x1ff2308));
        call_variadic(&mut r, 0x9000_0000, 0, 0, &[b'v' as u64, b')' as u64]);
        r.check();
    }

    pub fn check_call_with_two(run: &Run) {
        let mut r = Recorder::new(own(run, 0x1ff4ab0..0x1ff4cb9));
        switching(&mut r, 0x1ff4ba7);
        call_with_two(&mut r, ID, 0, 0x6000_0100, 0, 0);
        r.check();
    }

    pub fn check_resume_thread(run: &Run) {
        let mut r = Recorder::new(own(run, 0x1ff4860..0x1ff497b));
        switching(&mut r, 0x1ff48a4);
        resume_thread(&mut r, ID);
        r.check();
    }

    #[test]
    fn entries_against_their_call_lists() {
        let Ok(folder) = std::env::var("GALAXY_VM_ENTRY_FIXTURES") else {
            eprintln!("GALAXY_VM_ENTRY_FIXTURES not set: skipped");
            return;
        };
        let checks: [(u32, fn(&Run)); 5] = [
            (0x1ff9020, check_resume),
            (0x1ff90f0, check_call),
            (0x1ff22e0, check_call_variadic),
            (0x1ff4ab0, check_call_with_two),
            (0x1ff4860, check_resume_thread),
        ];
        for (rva, check) in checks {
            let text = std::fs::read_to_string(format!("{folder}/{rva:x}.txt")).unwrap();
            let runs = crate::trace_fixture::parse(&text, None);
            for run in &runs {
                check(run);
            }
            eprintln!("{rva:x}: {} invocations match", runs.len());
        }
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
