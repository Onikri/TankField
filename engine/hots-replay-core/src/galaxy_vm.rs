//! The Galaxy script interpreter (Base98785): `0x1ff94e0(state)` ([`interpret`]), a byte-code stack machine.
//!
//! Memory: one region from `0x3d0c930` ([`MEMORY`]): the script's globals (`0x300000` bytes), then the VM stack
//! ([`STACK`] `= MEMORY + 0x300000`, `0x10000` bytes, 32-bit cells); the slot stack [`SLOTS`] (u16 stack offsets of
//! the cells that hold handles, so a pop past them releases the handles); the code below at [`CODE`]. A "unified"
//! address (opcodes `0x6a` / `0x6b`) is an offset from [`MEMORY`]: a local is `0x300000 + frame + offset`.
//! Handles (strings and other engine objects) live in the table `[0x4020980]` (16 bytes each: count u16 at `+4`,
//! kind at `+6`, object at `+8`); the count is kept by the interpreter, `0x1ff71f0` frees a handle at 0.
//!
//! The state (`thread + 0xc`): `+0x18` the status ([`RUNNING`] while running), `+0x1c` the code offset, `+0x20`
//! the frame, `+0x24` the stack offset, `+0x28` the slot offset, `+0x2c` (u16) the function, `+0x30` `0x10000`
//! when the caller takes the result.
//!
//! A script call pushes the return code offset and `function << 17 | flag | frame`, zeroes the callee's locals
//! (record `+0`) above them; a return releases the record's handle locals (`+0x10` / `+0x18`), drops the arguments
//! (`+0xc`) and the slots above, pushes the result when asked and ends the run at the return offset 0. Natives
//! (index below `0x200e770()`, `0x7e0`) go through the stubs of [`crate::galaxy_vm_natives`].
//!
//! Source: the machine code (`decomp/scripts/dis_func.py`, `0x1ff94e0..0x200cc8c`; opcode table `0x200aad0`, 143
//! entries; native stub table `0x200ad0c`).

use crate::galaxy_vm_natives::NATIVE_STUBS;

/// The code (`0x180000` bytes, offsets from here).
pub const CODE: u64 = 0x3b8c930;
/// The globals and, `0x300000` above, the stack: the base of unified addresses.
pub const MEMORY: u64 = 0x3d0c930;
/// The VM stack (offsets from here).
pub const STACK: u64 = 0x400c930;
/// The slot stack (u16 entries).
pub const SLOTS: u64 = 0x401c930;
/// `[FUNCTIONS] + 8 n`: the record of script function `n`.
pub const FUNCTIONS: u64 = 0x3b8c5d8;
/// The handle table pointer.
pub const HANDLES: u64 = 0x4020980;
/// `+0x18` while the run goes on.
pub const RUNNING: u32 = 0x2008006e;
/// The steps a run may take in loops (`0x61`, `0x62`, `0x6c`) before [`TOO_LONG`].
pub const STEPS: u32 = 0x1000_0000;
pub const TOO_LONG: u32 = 0x20080070;
pub const DIVIDE_BY_ZERO: u32 = 0x20080073;
pub const OVERFLOW: u32 = 0x2008003e;
pub const NO_FUNCTION: u32 = 0x2008008a;
pub const STACK_FULL: u32 = 0x2008007c;
pub const BAD_OPCODE: u32 = 0x2008007e;
/// An index out of bounds; `- 1` when negative.
pub const OUT_OF_BOUNDS: u32 = 0x20080080;
/// The empty text the concatenation `0x29` starts its parts with.
pub const EMPTY_TEXT: u64 = 0x263ff08;
/// The empty text object of a string handle without one.
pub const EMPTY_STRING: u64 = 0x2f2f7d0;

/// An argument of a native stub: the stack cell `n` from the top (1: `[sp - 4]`), by value, as a byte, or by
/// reference (a copy in a local of the interpreter, its address passed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeArg {
    Value(u8),
    Byte(u8),
    Ref(u8),
}

/// What a stub keeps of the native's result (`ebx`): nothing (0), `eax`, `al`, or a handle (`eax`, counted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeResult {
    None,
    Value,
    Byte,
    Handle,
}

/// A native stub of the interpreter (see `decomp/scripts/galaxy_vm_natives.py`).
#[derive(Debug)]
pub struct NativeStub {
    /// The implementation the stub calls, and the call's return address.
    pub target: u32,
    pub site: u32,
    pub args: &'static [NativeArg],
    pub result: NativeResult,
    /// The stack cells the call takes off.
    pub pops: u8,
    /// For a handle result not pushed: the return address of its release `0x1ff71f0` (count 0).
    pub release_site: u32,
}

/// Why a handle's count is read: to add one, to take one off (released at `site` when it reaches 0), or to see
/// whether it is 0 (a native's handle result nobody takes: released at `site`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountUse {
    Add,
    Drop(u32),
    Unused(u32),
}

/// The engine under the interpreter. Addresses of the image are RVAs; `site` is a call's return address.
pub trait VmHost {
    /// Abort a run whose standalone host has encountered an unavailable operation.
    fn interrupt(&self) -> Option<u32> { None }
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u16(&mut self, at: u64) -> u16;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, value: u8);
    fn write_u16(&mut self, at: u64, value: u16);
    fn write_u32(&mut self, at: u64, value: u32);
    fn write_u64(&mut self, at: u64, value: u64);
    /// A local of the interpreter (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// The count of a handle: `[[0x4020980] + 16 (handle & 0xffff) + 4]`.
    fn handle_count(&mut self, handle: u32, use_: CountUse) -> u16;
    fn set_handle_count(&mut self, handle: u32, count: u16);
    /// Handle comparisons inspect the object's key at +0x10.
    fn same_object(&mut self, a: u32, b: u32) -> bool {
        let table = self.read_u64(HANDLES);
        let object_b = self.read_u64(table + 16 * (b & 0xffff) as u64 + 8);
        let object_a = self.read_u64(table + 16 * (a & 0xffff) as u64 + 8);
        let key = self.read_u64(object_b + 0x10);
        self.read_u64(object_a + 0x10) == key
    }
    /// `0x1a21ef0`: the stack probe of the interpreter's frame (`eax = 0x1908`).
    fn f1a21ef0(&mut self, bytes: u32);
    /// `0x200e770()`: the number of natives (the first script function's reference).
    fn f200e770(&mut self) -> u32;
    /// `0x1ff65e0()`: the error the last engine call left (0: none).
    fn f1ff65e0(&mut self, site: u32) -> u32;
    /// `0x1ff71f0(handle)`: frees a handle whose count reached 0.
    fn f1ff71f0(&mut self, handle: u32, site: u32);
    /// `0x1ff6b90(text)`: a new string handle.
    fn f1ff6b90(&mut self, text: u64, site: u32) -> u32;
    /// The string operations on two handles: `0x1ff64c0`, `0x1ff69e0`, `0x1ff6cf0` (a new handle) and `0x1ff6570`
    /// (equal: `al`).
    fn string_op(&mut self, target: u32, site: u32, a: u32, b: u32) -> u64;
    /// `0x1ff6540(handle)`: the handle's object (0: none).
    fn f1ff6540(&mut self, handle: u32, site: u32) -> u64;
    /// `[[object] + offset](object)`.
    fn virtual_call(&mut self, object: u64, offset: u32, site: u32) -> u64;
    /// The text builder of `0x29`: `0x280b70`, `0x283f10`, `0x282620`, `0x2819e0`, `0x280220`.
    fn text_call(&mut self, target: u32, site: u32, args: [u64; 4]);
    /// `0x29` at the object level: the texts of the string handles among `cells` (bottom first; handles below 2
    /// and other kinds skipped) joined into a new string by `0x1ff6b90`. `None` (the default) runs the engine's
    /// memory-level sequence instead (object `0x1ff6540`, kind `[[object] + 0x20]`, builder `text_call`).
    fn join_strings(&mut self, _cells: &[u32]) -> Option<u32> {
        None
    }
    /// A native: `stub.target(args..)` called at `stub.site` (stub `index`); `rax`.
    fn native(&mut self, index: u32, stub: &NativeStub, args: &[u64]) -> u64;
}

/// The state's fields.
pub const STATUS: u64 = 0x18;
pub const PC: u64 = 0x1c;
pub const FRAME: u64 = 0x20;
pub const SP: u64 = 0x24;
pub const SLOT: u64 = 0x28;
pub const FUNCTION: u64 = 0x2c;
pub const TAKES_RESULT: u64 = 0x30;

/// A local: the stack cell `frame + offset` (32-bit).
fn local_at(frame: u32, offset: u32) -> u64 {
    STACK + frame.wrapping_add(offset) as u64
}

/// A unified address (a global below `0x300000`).
fn global_at(offset: u32) -> u64 {
    MEMORY + offset as u64
}

enum Flow {
    Next,
    Exit,
}

/// The interpreter's registers: `r13` (code), `rdi` (stack), `r15` (slots) as offsets, `r9d` (frame), the steps
/// left (`[rbp + 0x1868]`), the native count (`[rbp + 0x6a8]`).
struct Vm<'a, H: VmHost> {
    h: &'a mut H,
    state: u64,
    pc: u32,
    sp: u32,
    slots: u32,
    frame: u32,
    steps: u32,
    natives: u32,
}

/// `0x1ff94e0(state)`: runs from `state + 0x1c` until a return to offset 0 (status 0), a native leaving the status
/// other than [`RUNNING`], or an error; writes back `+0x1c`, `+0x24`, `+0x28` and returns `+0x18`.
pub fn interpret<H: VmHost>(h: &mut H, state: u64) -> u32 {
    h.f1a21ef0(0x1908);
    let natives = h.f200e770();
    let pc = h.read_u32(state + PC);
    let sp = h.read_u32(state + SP);
    let slots = h.read_u32(state + SLOT);
    let frame = h.read_u32(state + FRAME);
    let mut vm = Vm { h, state, pc, sp, slots, frame, steps: STEPS, natives };
    loop {
        let op = vm.code_u8(0);
        if op > 0x8e {
            vm.fail(BAD_OPCODE);
            break;
        }
        let flow = vm.step(op);
        if let Some(status) = vm.h.interrupt() {
            vm.fail(status);
            break;
        }
        if let Flow::Exit = flow {
            break;
        }
    }
    vm.h.write_u32(state + SP, vm.sp & 0xffff);
    vm.h.write_u32(state + PC, vm.pc);
    vm.h.write_u32(state + SLOT, vm.slots);
    vm.h.read_u32(state + STATUS)
}

impl<H: VmHost> Vm<'_, H> {
    fn code_u8(&mut self, k: u32) -> u8 {
        self.h.read_u8(CODE + self.pc.wrapping_add(k) as u64)
    }
    fn code_i8(&mut self, k: u32) -> u32 {
        self.code_u8(k) as i8 as i32 as u32
    }
    fn code_u16(&mut self, k: u32) -> u32 {
        self.h.read_u16(CODE + self.pc.wrapping_add(k) as u64) as u32
    }
    fn code_i16(&mut self, k: u32) -> u32 {
        self.code_u16(k) as i16 as i32 as u32
    }
    fn code_u32(&mut self, k: u32) -> u32 {
        self.h.read_u32(CODE + self.pc.wrapping_add(k) as u64)
    }
    /// The 24-bit operand of the dword at `pc + k` (its upper three bytes): a global's offset.
    fn word24(&mut self, k: u32) -> u32 {
        self.code_u32(k) >> 8
    }
    fn jump(&mut self, taken: bool, size: u32) {
        let by = if taken { self.code_i16(1) } else { size };
        self.pc = self.pc.wrapping_add(by);
    }

    fn cell(&self, offset: u32) -> u64 {
        STACK + offset as u64
    }
    fn top_at(&self, k: u32) -> u64 {
        (STACK + self.sp as u64).wrapping_sub(4 * k as u64)
    }
    fn top(&mut self, k: u32) -> u32 {
        let at = self.top_at(k);
        self.h.read_u32(at)
    }
    fn set_top(&mut self, k: u32, value: u32) {
        let at = self.top_at(k);
        self.h.write_u32(at, value);
    }
    fn push(&mut self, value: u32) {
        self.sp = self.sp.wrapping_add(4);
        self.set_top(1, value);
    }
    fn pop(&mut self) -> u32 {
        self.sp = self.sp.wrapping_sub(4);
        let at = self.top_at(0);
        self.h.read_u32(at)
    }
    /// The slot of the top cell: `(sp - 4) as u16` pushed.
    fn slot_push(&mut self) {
        let at = SLOTS + self.slots as u64;
        self.h.write_u16(at, (self.sp.wrapping_sub(4) & 0xffff) as u16);
        self.slots = self.slots.wrapping_add(2);
    }
    fn slot_drop(&mut self, n: u32) {
        self.slots = self.slots.wrapping_sub(2 * n);
    }

    fn acquire(&mut self, handle: u32) {
        let count = self.h.handle_count(handle, CountUse::Add).wrapping_add(1);
        self.h.set_handle_count(handle, count);
    }
    fn drop_handle(&mut self, handle: u32, site: u32) {
        let count = self.h.handle_count(handle, CountUse::Drop(site)).wrapping_sub(1);
        self.h.set_handle_count(handle, count);
        if count == 0 {
            self.h.f1ff71f0(handle, site);
        }
    }
    /// Two handles' objects are the same (`[object + 0x10]`): the handle compares `0x37`, `0x3a`, `0x4c`..`0x4f`.
    fn same_object(&mut self, a: u32, b: u32) -> bool {
        self.h.same_object(a, b)
    }
    /// Handles equal: both null (below 2), or both not and the same object.
    fn handles_equal(&mut self, a: u32, b: u32) -> bool {
        if a < 2 {
            b < 2
        } else if b < 2 {
            false
        } else {
            self.same_object(a, b)
        }
    }

    fn fail(&mut self, status: u32) {
        self.h.write_u32(self.state + STATUS, status);
    }
    /// Out of bounds: `OUT_OF_BOUNDS - 1` for a negative index.
    fn bounds(&mut self, index: u32) -> Flow {
        self.fail(OUT_OF_BOUNDS.wrapping_add((index as i32 >> 31) as u32));
        Flow::Exit
    }
    fn step_limit(&mut self) -> Flow {
        self.steps = self.steps.wrapping_sub(1);
        if self.steps == 0 {
            self.fail(TOO_LONG);
            Flow::Exit
        } else {
            Flow::Next
        }
    }

    /// The string literal whose handle is cached in the global before `offset` (`[MEMORY + offset - 4]`): made by
    /// `0x1ff6b90(MEMORY + offset)` when 0 (kept counted there); `Err` the error of `0x1ff65e0`.
    fn literal(&mut self, offset: u32, made: u32, checked: u32) -> Result<u32, u32> {
        let cell = global_at(offset);
        let mut handle = self.h.read_u32(cell - 4);
        if handle == 0 {
            handle = self.h.f1ff6b90(cell, made);
            let error = self.h.f1ff65e0(checked);
            if error != 0 {
                self.fail(error);
                return Err(error);
            }
            self.acquire(handle);
            self.h.write_u32(cell - 4, handle);
        }
        Ok(handle)
    }

    /// The slots at or above the stack top: their handles released (`site`), the slots taken off.
    fn release_slots(&mut self, site: u32) {
        let limit = self.sp & 0xffff;
        let mut entry = self.h.read_u16((SLOTS + self.slots as u64).wrapping_sub(2)) as u32;
        while entry >= limit {
            let handle = self.h.read_u32(self.cell(entry));
            self.drop_handle(handle, site);
            entry = self.h.read_u16((SLOTS + self.slots as u64).wrapping_sub(4)) as u32;
            self.slot_drop(1);
        }
    }

    /// The registers into the state before a call (`0x1ffa99c`, `0x1ffa5b0`).
    fn save(&mut self) {
        self.h.write_u32(self.state + PC, self.pc);
        self.h.write_u32(self.state + SP, self.sp & 0xffff);
        self.h.write_u32(self.state + SLOT, self.slots);
    }

    /// Native `index` (`0x1ffa99c`, the stub, the tail `0x200997a`): the result pushed when `push`; the code goes
    /// on `advance` bytes on; the run ends when `0x1ff65e0` reports an error or the status is not [`RUNNING`].
    fn call_native(&mut self, index: u32, push: bool, advance: u32) -> Flow {
        self.save();
        let mut pops = 0u32;
        let mut result = 0u32;
        let mut handle = false;
        if index <= 0x7df {
            let stub = &NATIVE_STUBS[index as usize];
            let mut args = Vec::with_capacity(stub.args.len());
            for arg in stub.args {
                args.push(match *arg {
                    NativeArg::Value(k) => self.top(k as u32) as u64,
                    NativeArg::Byte(k) => self.top(k as u32) as u8 as u64,
                    NativeArg::Ref(k) => {
                        let value = self.top(k as u32);
                        let at = self.h.local(4);
                        self.h.write_u32(at, value);
                        at
                    }
                });
            }
            let rax = self.h.native(index, stub, &args);
            match stub.result {
                NativeResult::None => {}
                NativeResult::Value => result = rax as u32,
                NativeResult::Byte => result = rax as u8 as u32,
                NativeResult::Handle => {
                    result = rax as u32;
                    if push {
                        self.acquire(result);
                    } else if self.h.handle_count(result, CountUse::Unused(stub.release_site)) == 0 {
                        self.h.f1ff71f0(result, stub.release_site);
                    }
                    handle = true;
                }
            }
            pops = stub.pops as u32;
        }
        self.sp = self.sp.wrapping_sub(4 * pops);
        self.release_slots(0x20099e2);
        if push {
            self.push(result);
            if handle {
                self.slot_push();
            }
        }
        self.pc = self.pc.wrapping_add(advance);
        let error = self.h.f1ff65e0(0x2009a51);
        let status = if error != 0 {
            self.fail(error);
            error
        } else {
            self.h.read_u32(self.state + STATUS)
        };
        if status != RUNNING {
            Flow::Exit
        } else {
            Flow::Next
        }
    }

    fn record(&mut self, function: u32) -> u64 {
        let table = self.h.read_u64(FUNCTIONS);
        self.h.read_u64(table + 8 * function as u64)
    }

    /// Script function `function` (`0x1ffa5b0`): the return offset (`pc + advance`) and `function << 17 | flag |
    /// frame` pushed; the new frame above them with the callee's locals zeroed; `+0x2c` / `+0x30` set.
    fn call_function(&mut self, function: u32, push: bool, advance: u32) -> Flow {
        let record = self.record(function);
        self.save();
        let need = self.h.read_u32(record + 4);
        if self.h.read_u32(self.state + SP).wrapping_add(need) >= 0xfff0
            || (need.wrapping_add(self.slots) as i32) >= 0x4000
        {
            self.fail(STACK_FULL);
            return Flow::Exit;
        }
        let back = self.h.read_u32(self.state + PC).wrapping_add(advance);
        let at = self.cell(self.sp);
        self.h.write_u32(at, back);
        self.pc = self.h.read_u32(record + 8);
        let caller = (self.h.read_u16(self.state + FUNCTION) as u32) << 17;
        let caller = caller.wrapping_add(self.h.read_u32(self.state + TAKES_RESULT)).wrapping_add(self.frame);
        self.h.write_u32(at + 4, caller);
        self.frame = self.sp.wrapping_add(8) & 0xffff;
        self.h.write_u32(self.state + FRAME, self.frame);
        let locals = self.h.read_u32(record);
        let base = (STACK + self.sp as u64) + 8;
        for i in 0..(locals >> 1) as u64 {
            self.h.write_u64(base + 8 * i, 0);
        }
        if locals & 1 != 0 {
            self.h.write_u32(base + 4 * (locals - 1) as u64, 0);
        }
        self.sp = self.sp.wrapping_add(8).wrapping_add(4 * locals);
        self.h.write_u16(self.state + FUNCTION, function as u16);
        self.h.write_u32(self.state + TAKES_RESULT, (push as u32) << 16);
        Flow::Next
    }

    /// A return with `value` (`0x2009ad7`; `handle`: it held a slot): the record's handle locals released, the
    /// frame and arguments dropped, the slots above released, the value pushed when the caller takes it; at the
    /// return offset 0 the run ends with status 0.
    fn ret(&mut self, value: u32, handle: bool) -> Flow {
        let function = self.h.read_u16(self.state + FUNCTION) as u32;
        let record = self.record(function);
        let count = self.h.read_u64(record + 0x18);
        let offsets = self.h.read_u64(record + 0x10);
        for i in 0..count {
            let offset = self.h.read_u16(offsets + 2 * i) as u32;
            let cell = self.cell(offset.wrapping_add(self.frame));
            let held = self.h.read_u32(cell);
            self.drop_handle(held, 0x2009b36);
        }
        self.sp = self.frame.wrapping_sub(8);
        let caller = self.h.read_u32((STACK + self.frame as u64).wrapping_sub(4));
        self.pc = self.h.read_u32((STACK + self.frame as u64).wrapping_sub(8));
        let arguments = (self.h.read_u32(record + 0xc) as i32 as i64 & !3) as u32;
        self.sp = self.sp.wrapping_sub(arguments);
        self.release_slots(0x2009bd2);
        if self.h.read_u32(self.state + TAKES_RESULT) != 0 {
            self.push(value);
            if handle {
                self.slot_push();
            }
        }
        self.h.write_u16(self.state + FUNCTION, (caller >> 17) as u16);
        self.frame = caller & 0xffff;
        self.h.write_u32(self.state + TAKES_RESULT, caller & 0x10000);
        self.h.write_u32(self.state + FRAME, self.frame);
        if self.pc == 0 {
            self.h.write_u32(self.state + STATUS, 0);
            Flow::Exit
        } else {
            Flow::Next
        }
    }

    /// A string operation `0x27` / `0x28` / `0x2b` on the two top handles (a new handle in their place).
    fn string_pair(&mut self, target: u32, site: u32) -> Flow {
        let (a, b) = (self.top(2), self.top(1));
        let made = self.h.string_op(target, site, a, b) as u32;
        let error = self.h.f1ff65e0(0x1ff9e01);
        if error != 0 {
            self.fail(error);
            return Flow::Exit;
        }
        self.acquire(made);
        let a = self.top(2);
        self.drop_handle(a, 0x1ff9e3f);
        let b = self.top(1);
        self.drop_handle(b, 0x1ff9e63);
        self.set_top(2, made);
        self.slot_drop(1);
        self.sp = self.sp.wrapping_sub(4);
        self.pc = self.pc.wrapping_add(1);
        Flow::Next
    }

    /// `0x38` / `0x3b`: the two top handles compared by `0x1ff6570` (its `al`, or `al == 0`), both released.
    fn string_compare(&mut self, site: u32, equal: bool) -> Flow {
        let (a, b) = (self.top(2), self.top(1));
        let same = self.h.string_op(0x1ff6570, site, a, b) as u8;
        let result = if equal { same as u32 } else { (same == 0) as u32 };
        let a = self.top(2);
        self.drop_handle(a, 0x1ffa3ca);
        let b = self.top(1);
        self.drop_handle(b, 0x1ffa3ee);
        self.set_top(2, result);
        self.slot_drop(2);
        self.sp = self.sp.wrapping_sub(4);
        self.pc = self.pc.wrapping_add(1);
        Flow::Next
    }

    /// `0x37` / `0x3a`: the two top handles compared ([`Self::handles_equal`]), both released.
    fn handle_compare(&mut self, equal: bool, second: u32) -> Flow {
        let (a, b) = (self.top(2), self.top(1));
        let result = (self.handles_equal(a, b) == equal) as u32;
        self.drop_handle(a, if equal { 0x1ffa34f } else { 0x1ffa499 });
        let b = self.top(1);
        self.drop_handle(b, second);
        self.set_top(2, result);
        self.slot_drop(2);
        self.sp = self.sp.wrapping_sub(4);
        self.pc = self.pc.wrapping_add(1);
        Flow::Next
    }

    /// `0x4c` / `0x4d`: jump when the two popped handles are (not) equal; both released.
    fn handle_jump(&mut self, equal: bool) -> Flow {
        let (a, b) = (self.top(2), self.top(1));
        self.sp = self.sp.wrapping_sub(8);
        let taken = self.handles_equal(a, b) == equal;
        self.drop_handle(a, 0x2009db5);
        let b = self.h.read_u32(self.top_at(0) + 4);
        self.drop_handle(b, 0x2009dd6);
        self.slot_drop(2);
        self.jump(taken, 3);
        Flow::Next
    }

    /// `0x4e` / `0x4f`: jump when the popped handle is (not) equal to the literal at `pc + 3`; it is released.
    fn literal_jump(&mut self, equal: bool, made: u32, checked: u32) -> Flow {
        let offset = self.word24(2);
        let literal = match self.literal(offset, made, checked) {
            Ok(handle) => handle,
            Err(_) => return Flow::Exit,
        };
        let a = self.pop();
        let taken = self.handles_equal(a, literal) == equal;
        self.drop_handle(a, 0x2009f04);
        self.slot_drop(1);
        self.jump(taken, 6);
        Flow::Next
    }

    /// The bound check of an index from a local (`i8` at `pc + 1`, bound `u8` at `pc + 2` plus 1).
    fn local_index(&mut self) -> Result<u32, u32> {
        let at = local_at(self.frame, self.code_i8(1));
        let index = self.h.read_u32(at);
        let bound = self.code_u8(2) as u32 + 1;
        if (index as i32) < 0 || index as i32 >= bound as i32 {
            Err(index)
        } else {
            Ok(index)
        }
    }
    /// A global array cell: `u16 [pc + 3] * index + word24(4)`.
    fn array_cell(&mut self, index: u32) -> u32 {
        let stride = self.code_u16(3);
        stride.wrapping_mul(index).wrapping_add(self.word24(4))
    }

    /// `0x29`: the `n + 3` top cells (`n` = `u8 [pc + 1]`) joined as texts (the string handles among them) into a
    /// new string handle, which takes the first one's cell; all of them released.
    fn concatenate(&mut self) -> Flow {
        let n = self.code_u8(1) as u32;
        let items = n + 3;
        let cells: Vec<u32> = (0..items).map(|k| self.top(items - k)).collect();
        if let Some(made) = self.h.join_strings(&cells) {
            let error = self.h.f1ff65e0(0x1ffa05e);
            if error != 0 {
                self.fail(error);
                return Flow::Exit;
            }
            self.acquire(made);
            for k in 1..=items {
                let handle = self.top(k);
                self.drop_handle(handle, 0x1ffa0b4);
            }
            self.pc = self.pc.wrapping_add(2);
            let keep = n + 2;
            self.set_top(keep + 1, made);
            self.sp = self.sp.wrapping_sub(4 * keep);
            self.slot_drop(keep);
            return Flow::Next;
        }
        let parts = self.h.local(0x1020);
        for i in 0..0x102u64 {
            self.h.write_u64(parts + 16 * i, EMPTY_TEXT);
            self.h.write_u64(parts + 16 * i + 8, 0);
        }
        let items = n + 3;
        let mut count = 0u64;
        let mut total = 0u32;
        for k in 0..items {
            let handle = self.top(items - k);
            if handle < 2 {
                continue;
            }
            let object = self.h.f1ff6540(handle, 0x1ff9f12);
            if object == 0 || self.h.virtual_call(object, 0x20, 0x1ff9f23) as u32 != 0x11 {
                continue;
            }
            let data = self.h.read_u64(object + 0x10);
            let text = if data != 0 { data + 0x18 } else { EMPTY_STRING };
            let length = self.h.read_u32(text) >> 2;
            let chars = if (self.h.read_u32(text + 4) >> 1) & 1 != 0 { self.h.read_u64(text + 8) } else { text + 8 };
            self.h.write_u64(parts + 16 * count, chars);
            self.h.write_u64(parts + 16 * count + 8, length as u64);
            count += 1;
            total = total.wrapping_add(length);
        }
        let buffer = self.h.local(0x10);
        self.h.text_call(0x280b70, 0x1ff9fbe, [buffer, 0x100, 1, 0]);
        let size = total.wrapping_add(1).max(1);
        self.h.text_call(0x283f10, 0x1ff9fef, [buffer, size as u64, 1, 0]);
        if count != 0 {
            self.h.text_call(0x282620, 0x1ffa007, [buffer, parts, 0, 0]);
            for i in 1..count {
                self.h.text_call(0x2819e0, 0x1ffa02f, [buffer, parts + 16 * i, 0, 0]);
            }
        }
        let flags = self.h.read_u32(buffer + 4);
        let chars = if (flags >> 1) & 1 != 0 { self.h.read_u64(buffer + 8) } else { buffer + 8 };
        let made = self.h.f1ff6b90(chars, 0x1ffa057);
        let error = self.h.f1ff65e0(0x1ffa05e);
        if error != 0 {
            self.fail(error);
            self.free_text(buffer, 0x200a9e6);
            return Flow::Exit;
        }
        self.acquire(made);
        for k in 1..=items {
            let handle = self.top(k);
            self.drop_handle(handle, 0x1ffa0b4);
        }
        self.pc = self.pc.wrapping_add(2);
        let keep = n + 2;
        self.set_top(keep + 1, made);
        self.sp = self.sp.wrapping_sub(4 * keep);
        self.slot_drop(keep);
        self.free_text(buffer, 0x1ffa113);
        Flow::Next
    }
    /// The builder's own memory freed (`0x280220`) when its flags have bits 0 and 1.
    fn free_text(&mut self, buffer: u64, site: u32) {
        let flags = self.h.read_u32(buffer + 4);
        if flags & 2 != 0 && flags & 1 != 0 {
            let memory = self.h.read_u64(buffer + 8);
            self.h.text_call(0x280220, site, [memory, 0, 0, 0]);
        }
        self.h.write_u32(buffer + 4, 0xa);
        self.h.write_u32(buffer, 4);
        self.h.write_u64(buffer + 8, 0xbad);
    }

    /// One opcode (the handlers of the table `0x200aad0`).
    fn step(&mut self, op: u8) -> Flow {
        macro_rules! try_literal {
            ($offset:expr, $made:expr, $checked:expr) => {
                match self.literal($offset, $made, $checked) {
                    Ok(handle) => handle,
                    Err(_) => return Flow::Exit,
                }
            };
        }
        match op {
            // push 0 / 1 as a handle
            0x00 | 0x01 => {
                self.push(op as u32);
                self.slot_push();
                self.pc += 1;
            }
            0x02 => {
                let value = self.code_u32(1);
                self.push(value);
                self.pc += 5;
            }
            0x03 => {
                let offset = self.word24(0);
                let handle = try_literal!(offset, 0x1ff96b0, 0x1ff96b7);
                self.acquire(handle);
                self.push(handle);
                self.slot_push();
                self.pc += 4;
            }
            0x04 | 0x05 | 0x06 => {
                let at = local_at(self.frame, self.code_i16(1));
                match op {
                    0x04 => {
                        let v = self.h.read_u32(at);
                        self.push(v);
                    }
                    0x05 => {
                        let v = self.h.read_u8(at) as u32;
                        self.push(v);
                    }
                    _ => {
                        let v = self.h.read_u32(at);
                        self.acquire(v);
                        self.push(v);
                        self.slot_push();
                    }
                }
                self.pc += 3;
            }
            0x07 | 0x08 | 0x09 => {
                let at = global_at(self.word24(0));
                match op {
                    0x07 => {
                        let v = self.h.read_u32(at);
                        self.push(v);
                    }
                    0x08 => {
                        let v = self.h.read_u8(at) as u32;
                        self.push(v);
                    }
                    _ => {
                        let v = self.h.read_u32(at);
                        self.acquire(v);
                        self.push(v);
                        self.slot_push();
                    }
                }
                self.pc += 4;
            }
            0x0a | 0x0b => {
                let at = local_at(self.frame, self.code_i16(1));
                let v = self.pop();
                if op == 0x0a {
                    self.h.write_u32(at, v);
                } else {
                    self.h.write_u8(at, v as u8);
                }
                self.pc += 3;
            }
            0x0c => {
                let at = local_at(self.frame, self.code_i16(1));
                let old = self.h.read_u32(at);
                self.drop_handle(old, 0x1ff99fc);
                let v = self.pop();
                self.slot_drop(1);
                self.h.write_u32(at, v);
                self.pc += 3;
            }
            0x0d | 0x0e => {
                let at = global_at(self.word24(0));
                let v = self.pop();
                if op == 0x0d {
                    self.h.write_u32(at, v);
                } else {
                    self.h.write_u8(at, v as u8);
                }
                self.pc += 4;
            }
            0x0f => {
                let at = global_at(self.word24(0));
                let old = self.h.read_u32(at);
                self.drop_handle(old, 0x1ff9a84);
                let v = self.pop();
                self.slot_drop(1);
                self.pc += 4;
                self.h.write_u32(at, v);
            }
            0x10 => {
                let v = self.top(1).wrapping_neg();
                self.set_top(1, v);
                self.pc += 1;
            }
            0x11 => {
                let v = !self.top(1);
                self.set_top(1, v);
                self.pc += 1;
            }
            0x12 => {
                let v = (self.top(1) == 0) as u32;
                self.set_top(1, v);
                self.pc += 1;
            }
            // an indexed local: frame + i16 + top
            0x13 | 0x14 | 0x15 => {
                let at = local_at(self.frame, self.code_i16(1).wrapping_add(self.top(1)));
                match op {
                    0x13 => {
                        let v = self.h.read_u32(at);
                        self.set_top(1, v);
                    }
                    0x14 => {
                        let v = self.h.read_u8(at) as u32;
                        self.set_top(1, v);
                    }
                    _ => {
                        let v = self.h.read_u32(at);
                        self.acquire(v);
                        self.set_top(1, v);
                        self.slot_push();
                    }
                }
                self.pc += 3;
            }
            // an indexed global: word24 + top
            0x16 | 0x17 | 0x18 => {
                let at = global_at(self.word24(0).wrapping_add(self.top(1)));
                match op {
                    0x16 => {
                        let v = self.h.read_u32(at);
                        self.set_top(1, v);
                    }
                    0x17 => {
                        let v = self.h.read_u8(at) as u32;
                        self.set_top(1, v);
                    }
                    _ => {
                        let v = self.h.read_u32(at);
                        self.acquire(v);
                        self.set_top(1, v);
                        self.slot_push();
                    }
                }
                self.pc += 4;
            }
            // a unified address: u8 + top (a global below 0x300000, the stack above: both from MEMORY)
            0x19 | 0x1a | 0x1b => {
                let at = global_at((self.code_u8(1) as u32).wrapping_add(self.top(1)));
                match op {
                    0x19 => {
                        let v = self.h.read_u32(at);
                        self.set_top(1, v);
                    }
                    0x1a => {
                        let v = self.h.read_u8(at) as u32;
                        self.set_top(1, v);
                    }
                    _ => {
                        let v = self.h.read_u32(at);
                        self.acquire(v);
                        self.set_top(1, v);
                        self.slot_push();
                    }
                }
                self.pc += 2;
            }
            0x1c | 0x1d => {
                let at = local_at(self.frame, self.code_i16(1).wrapping_add(self.top(1)));
                let v = self.top(2);
                self.sp = self.sp.wrapping_sub(8);
                if op == 0x1c {
                    self.h.write_u32(at, v);
                } else {
                    self.h.write_u8(at, v as u8);
                }
                self.pc += 3;
            }
            0x1e => {
                let at = local_at(self.frame, self.code_i16(1).wrapping_add(self.top(1)));
                let old = self.h.read_u32(at);
                self.drop_handle(old, 0x1ff9c62);
                let v = self.top(2);
                self.sp = self.sp.wrapping_sub(8);
                self.slot_drop(1);
                self.h.write_u32(at, v);
                self.pc += 3;
            }
            0x1f | 0x20 => {
                let at = global_at(self.word24(0).wrapping_add(self.top(1)));
                let v = self.top(2);
                self.sp = self.sp.wrapping_sub(8);
                if op == 0x1f {
                    self.h.write_u32(at, v);
                } else {
                    self.h.write_u8(at, v as u8);
                }
                self.pc += 4;
            }
            0x21 => {
                let at = global_at(self.word24(0).wrapping_add(self.top(1)));
                let old = self.h.read_u32(at);
                self.drop_handle(old, 0x1ff9cf6);
                self.sp = self.sp.wrapping_sub(8);
                self.slot_drop(1);
                self.pc += 4;
                let v = self.top(0);
                self.h.write_u32(at, v);
            }
            0x22 | 0x23 => {
                let at = global_at((self.code_u8(1) as u32).wrapping_add(self.top(1)));
                self.sp = self.sp.wrapping_sub(8);
                if op == 0x22 {
                    let v = self.top(0);
                    self.h.write_u32(at, v);
                } else {
                    let v = self.h.read_u8(self.top_at(0));
                    self.h.write_u8(at, v);
                }
                self.pc += 2;
            }
            0x24 => {
                let at = global_at((self.code_u8(1) as u32).wrapping_add(self.top(1)));
                let old = self.h.read_u32(at);
                self.drop_handle(old, 0x1ff9da9);
                self.sp = self.sp.wrapping_sub(8);
                self.slot_drop(1);
                self.pc += 2;
                let v = self.top(0);
                self.h.write_u32(at, v);
            }
            0x25 | 0x2a | 0x2c | 0x31 | 0x32 | 0x33 | 0x34 | 0x35 | 0x36 | 0x39 | 0x3c | 0x3d => {
                let (a, b) = (self.top(2), self.top(1));
                let v = match op {
                    0x25 => a.wrapping_add(b),
                    0x2a => a.wrapping_sub(b),
                    0x2c => a.wrapping_mul(b),
                    0x31 => a << (b & 31),
                    0x32 => ((a as i32) >> (b & 31)) as u32,
                    0x33 => a & b,
                    0x34 => a | b,
                    0x35 => a ^ b,
                    0x36 => (a == b) as u32,
                    0x39 => (a != b) as u32,
                    0x3c => ((a as i32) > (b as i32)) as u32,
                    _ => ((a as i32) >= (b as i32)) as u32,
                };
                self.set_top(2, v);
                self.sp = self.sp.wrapping_sub(4);
                self.pc += 1;
            }
            0x26 => {
                let by = (self.code_u32(0) as i32 >> 8) as u32;
                let v = self.top(1).wrapping_add(by);
                self.set_top(1, v);
                self.pc += 4;
            }
            0x27 => return self.string_pair(0x1ff64c0, 0x1ff9dfa),
            0x28 => return self.string_pair(0x1ff69e0, 0x1ff9e93),
            0x29 => return self.concatenate(),
            0x2b => return self.string_pair(0x1ff6cf0, 0x1ffa17b),
            // fixed point (12 bits): product and quotient
            0x2d => {
                let (a, b) = (self.top(2) as i32 as i64, self.top(1) as i32 as i64);
                self.set_top(2, ((a * b) >> 12) as u32);
                self.sp = self.sp.wrapping_sub(4);
                self.pc += 1;
            }
            0x2e => {
                let (divisor, dividend) = (self.top(1) as i32, self.top(2) as i32);
                if divisor == 0 {
                    self.fail(DIVIDE_BY_ZERO);
                    return Flow::Exit;
                }
                if divisor == -1 && dividend == i32::MIN {
                    self.fail(OVERFLOW);
                    return Flow::Exit;
                }
                self.set_top(2, (dividend / divisor) as u32);
                self.sp = self.sp.wrapping_sub(4);
                self.pc += 1;
            }
            0x2f => {
                let divisor = self.top(1) as i32 as i64;
                if divisor == 0 {
                    self.fail(DIVIDE_BY_ZERO);
                    return Flow::Exit;
                }
                let quotient = ((self.top(2) as i32 as i64) << 12) / divisor;
                self.set_top(2, quotient as u32);
                if quotient as i32 as i64 != quotient {
                    self.fail(OVERFLOW);
                    return Flow::Exit;
                }
                self.sp = self.sp.wrapping_sub(4);
                self.pc += 1;
            }
            0x30 => {
                let divisor = self.top(1) as i32;
                let v = if divisor.wrapping_abs() <= 1 { 0 } else { ((self.top(2) as i32) % divisor) as u32 };
                self.set_top(2, v);
                self.sp = self.sp.wrapping_sub(4);
                self.pc += 1;
            }
            0x37 => return self.handle_compare(true, 0x1ffa373),
            0x38 => return self.string_compare(0x1ffa3a3, true),
            0x3a => {
                // the second release: 0x1ffa4c1, or (count left) the tail shared with 0x37
                return self.handle_compare(false, 0x1ffa4c1);
            }
            0x3b => return self.string_compare(0x1ffa4f1, false),
            0x3e | 0x3f => {
                let reference = self.pop();
                let push = op == 0x3f;
                if reference >= self.natives {
                    return self.call_function(reference - self.natives, push, 1);
                }
                if reference == 0 {
                    self.fail(NO_FUNCTION);
                    return Flow::Exit;
                }
                return self.call_native(reference, push, 1);
            }
            0x40 | 0x41 => {
                let function = self.code_u16(1);
                return self.call_function(function, op == 0x41, 3);
            }
            0x42 | 0x43 => {
                let index = self.code_u16(1);
                return self.call_native(index, op == 0x43, 3);
            }
            0x44 => return self.ret(0, false),
            0x45 => {
                let mut value = 0;
                let mut handle = false;
                if self.h.read_u32(self.state + TAKES_RESULT) != 0 {
                    value = self.top(1);
                    let top_slot = self.h.read_u16((SLOTS + self.slots as u64).wrapping_sub(2)) as u32;
                    if top_slot == self.sp.wrapping_sub(4) & 0xffff {
                        self.slot_drop(1);
                        handle = true;
                    }
                }
                return self.ret(value, handle);
            }
            0x46 => self.pc += 1,
            0x47 => self.jump(true, 3),
            0x48 | 0x49 => {
                let v = self.pop();
                self.jump((v == 0) == (op == 0x48), 3);
            }
            0x4a | 0x4b => {
                let handle = self.pop();
                self.drop_handle(handle, if op == 0x4a { 0x2009cd2 } else { 0x2009d1f });
                self.slot_drop(1);
                self.jump((handle < 2) == (op == 0x4a), 3);
            }
            0x4c => return self.handle_jump(true),
            0x4d => return self.handle_jump(false),
            0x4e => return self.literal_jump(true, 0x2009e79, 0x2009e80),
            0x4f => return self.literal_jump(false, 0x2009f33, 0x2009f3a),
            0x50..=0x55 => {
                let (a, b) = (self.top(2) as i32, self.top(1) as i32);
                self.sp = self.sp.wrapping_sub(8);
                let taken = match op {
                    0x50 => a < b,
                    0x51 => a >= b,
                    0x52 => a != b,
                    0x53 => a == b,
                    0x54 => a > b,
                    _ => a <= b,
                };
                self.jump(taken, 3);
            }
            0x56..=0x5b => {
                let at = local_at(self.frame, self.code_i16(3));
                let x = self.h.read_u32(at) as i32;
                let k = self.code_i16(5) as i32;
                let taken = match op {
                    0x56 => x < k,
                    0x57 => x >= k,
                    0x58 => x > k,
                    0x59 => x <= k,
                    0x5a => x != k,
                    _ => x == k,
                };
                self.jump(taken, 7);
            }
            0x5c | 0x5d => {
                let at = local_at(self.frame, self.code_i16(3));
                let set = self.h.read_u8(at) != 0;
                self.jump(set == (op == 0x5c), 5);
            }
            0x5e => {
                let at = local_at(self.frame, self.code_i16(3));
                let v = self.pop();
                self.h.write_u32(at, v);
                self.jump(true, 0);
            }
            0x5f => {
                let at = local_at(self.frame, self.code_i16(3));
                let v = self.h.read_u32(at).wrapping_add(self.code_i16(5));
                self.h.write_u32(at, v);
                self.jump(true, 0);
            }
            0x60 => {
                let at = local_at(self.frame, self.code_i16(3));
                let from = local_at(self.frame, self.code_i16(5));
                let v = self.h.read_u32(from);
                let sum = self.h.read_u32(at).wrapping_add(v);
                self.h.write_u32(at, sum);
                self.jump(true, 0);
            }
            0x61 => return self.next_bit(),
            0x62 => return self.next_item(),
            // and / or with the value kept when it decides
            0x63 => {
                let v = self.top(1);
                if v != 0 {
                    self.sp = self.sp.wrapping_sub(4);
                }
                self.jump(v == 0, 3);
            }
            0x64 => {
                let v = self.top(1);
                if v == 0 {
                    self.sp = self.sp.wrapping_sub(4);
                }
                self.jump(v != 0, 3);
            }
            0x65 | 0x66 | 0x67 => {
                let index = self.top(1);
                if (index as i32) < 0 || index as i32 >= self.code_u16(1) as i32 {
                    return self.bounds(index);
                }
                match op {
                    0x65 => self.pc += 3,
                    0x66 => {
                        self.pc += 3;
                        self.set_top(1, index.wrapping_mul(4));
                    }
                    _ => {
                        let v = self.code_u16(3).wrapping_mul(index);
                        self.pc += 5;
                        self.set_top(1, v);
                    }
                }
            }
            0x68 => {
                let at = local_at(self.frame, self.code_i8(1));
                let index = self.h.read_u32(at);
                self.push(index);
                let bound = self.code_u8(2) as u32 + 1;
                if (index as i32) < 0 || index as i32 >= bound as i32 {
                    return self.bounds(index);
                }
                let v = self.code_u16(3).wrapping_mul(index);
                self.pc += 5;
                self.set_top(1, v);
            }
            0x69 => {
                let index = match self.local_index() {
                    Ok(index) => index,
                    Err(index) => return self.bounds(index),
                };
                let v = self.top(1).wrapping_add(self.code_u16(3).wrapping_mul(index));
                self.set_top(1, v);
                self.pc += 5;
            }
            0x6a => {
                let v = self.top(1).wrapping_add(self.frame.wrapping_add(0x300000));
                self.set_top(1, v);
                self.pc += 1;
            }
            0x6b => {
                let v = self.frame.wrapping_add(0x300000).wrapping_add(self.code_i16(1));
                self.push(v);
                self.pc += 3;
            }
            0x6c => {
                if let Flow::Exit = self.step_limit() {
                    return Flow::Exit;
                }
                self.pc += 1;
            }
            0x6d => {
                let value = self.code_i8(1);
                return self.ret(value, false);
            }
            // a push, then a native
            0x6e => {
                let at = local_at(self.frame, self.code_i16(3));
                let v = self.h.read_u32(at);
                self.push(v);
                let index = self.code_u16(1);
                return self.call_native(index, false, 5);
            }
            0x6f => {
                let at = global_at(self.word24(2));
                let v = self.h.read_u32(at);
                self.push(v);
                let index = self.code_u16(1);
                return self.call_native(index, false, 6);
            }
            0x70 => {
                let first = self.code_i8(6);
                self.push(first);
                let at = global_at(self.word24(2));
                let v = self.h.read_u32(at);
                self.push(v);
                let index = self.code_u16(1);
                return self.call_native(index, false, 7);
            }
            0x71 => {
                self.sp = self.sp.wrapping_add(8);
                self.set_top(2, 0);
                let at = global_at(self.word24(2));
                let v = self.h.read_u32(at);
                self.set_top(1, v);
                let entry = (self.sp.wrapping_sub(8) & 0xffff) as u16;
                self.h.write_u16(SLOTS + self.slots as u64, entry);
                self.slots = self.slots.wrapping_add(2);
                let index = self.code_u16(1);
                return self.call_native(index, false, 6);
            }
            0x72 => {
                let index = self.code_u16(1);
                let offset = self.word24(2);
                let handle = try_literal!(offset, 0x1ffa7bc, 0x1ffa7c3);
                self.acquire(handle);
                self.push(handle);
                self.slot_push();
                return self.call_native(index, true, 6);
            }
            0x73 => {
                let at = local_at(self.frame, self.code_i16(3));
                let v = self.h.read_u32(at);
                self.push(v);
                let index = self.code_u16(1);
                return self.call_native(index, true, 5);
            }
            0x74 => {
                let at = local_at(self.frame, self.code_i16(3));
                let index = self.code_u16(1);
                let v = self.h.read_u32(at);
                self.acquire(v);
                self.push(v);
                self.slot_push();
                return self.call_native(index, true, 5);
            }
            0x75 => {
                let v = self.code_i16(3);
                self.push(v);
                let index = self.code_u16(1);
                return self.call_native(index, true, 5);
            }
            0x76 => {
                let index = self.code_u16(1);
                let offset = self.word24(4);
                let handle = try_literal!(offset, 0x1ffa903, 0x1ffa90a);
                self.acquire(handle);
                let first = self.code_i16(3);
                self.push(first);
                self.push(handle);
                self.slot_push();
                return self.call_native(index, true, 8);
            }
            0x77 => {
                let at = local_at(self.frame, self.code_i16(3));
                let function = self.code_u16(1);
                let v = self.h.read_u32(at);
                self.push(v);
                return self.call_function(function, true, 5);
            }
            // pushes of constants and locals
            0x78 => {
                let (a, b) = (self.code_i16(1), self.code_i16(3));
                self.push(a);
                self.push(b);
                self.pc += 5;
            }
            0x79 => {
                let (a, b, c) = (self.code_i16(1), self.code_i16(3), self.code_i16(5));
                self.push(a);
                self.push(b);
                self.push(c);
                self.pc += 7;
            }
            0x7a | 0x7b | 0x7c => {
                let a = if op == 0x7c {
                    self.code_i16(1)
                } else {
                    let at = local_at(self.frame, self.code_i16(1));
                    self.h.read_u32(at)
                };
                self.push(a);
                let b = if op == 0x7b {
                    self.code_i16(3)
                } else {
                    let at = local_at(self.frame, self.code_i16(3));
                    self.h.read_u32(at)
                };
                self.push(b);
                self.pc += 5;
            }
            0x7d => {
                let offset = self.word24(2);
                let handle = try_literal!(offset, 0x1ff973b, 0x1ff9742);
                self.acquire(handle);
                let first = self.code_i16(1);
                self.push(first);
                self.push(handle);
                self.slot_push();
                self.pc += 6;
            }
            0x7e => {
                let first = self.word24(0);
                let a = try_literal!(first, 0x1ff97d0, 0x1ff97d8);
                let second = self.word24(3);
                let b = try_literal!(second, 0x1ff9812, 0x1ff9819);
                self.acquire(a);
                self.acquire(b);
                self.sp = self.sp.wrapping_add(8);
                self.set_top(2, a);
                self.set_top(1, b);
                let entry = (self.sp.wrapping_sub(8) & 0xffff) as u16;
                self.h.write_u16(SLOTS + self.slots as u64, entry);
                let entry = (self.sp.wrapping_sub(4) & 0xffff) as u16;
                self.h.write_u16(SLOTS + self.slots as u64 + 2, entry);
                self.slots = self.slots.wrapping_add(4);
                self.pc += 7;
            }
            0x7f => {
                let at = local_at(self.frame, self.code_i16(1));
                let v = self.top(1);
                self.pc += 3;
                self.h.write_u32(at, v);
            }
            0x80 => {
                let at = local_at(self.frame, self.code_i16(1));
                let old = self.h.read_u32(at);
                self.drop_handle(old, 0x200a55f);
                let v = self.top(1);
                self.h.write_u32(at, v);
                self.acquire(v);
                self.pc += 3;
            }
            0x81 => {
                let at = local_at(self.frame, self.code_i16(1));
                let v = self.code_i16(3);
                self.pc += 5;
                self.h.write_u32(at, v);
            }
            0x82 => {
                let at = global_at(self.word24(0));
                let v = self.code_i16(4);
                self.pc += 6;
                self.h.write_u32(at, v);
            }
            0x83 => {
                let at = global_at(self.word24(0));
                let v = self.code_u8(4);
                self.pc += 5;
                self.h.write_u8(at, v);
            }
            0x84 => {
                let offset = self.word24(3);
                let handle = try_literal!(offset, 0x200a602, 0x200a609);
                let at = global_at(self.word24(0));
                let old = self.h.read_u32(at);
                self.drop_handle(old, 0x200a65b);
                self.h.write_u32(at, handle);
                self.acquire(handle);
                self.pc += 7;
            }
            0x85 => {
                let at = local_at(self.frame, self.code_i16(1));
                let v = self.h.read_u32(at).wrapping_add(self.code_i16(3));
                self.h.write_u32(at, v);
                self.pc += 5;
            }
            0x86 => {
                let at = local_at(self.frame, self.code_i16(1));
                let from = local_at(self.frame, self.code_i16(3));
                let v = self.h.read_u32(from);
                let sum = self.h.read_u32(at).wrapping_add(v);
                self.h.write_u32(at, sum);
                self.pc += 5;
            }
            // global arrays indexed by a checked local: u16 [pc + 3] * index + word24(4)
            0x87 | 0x88 | 0x89 | 0x8a | 0x8b | 0x8c => {
                let index = match self.local_index() {
                    Ok(index) => index,
                    Err(index) => return self.bounds(index),
                };
                let offset = self.array_cell(index);
                match op {
                    0x87 => {
                        self.sp = self.sp.wrapping_add(4);
                        self.pc += 8;
                        let v = self.h.read_u32(global_at(offset));
                        self.set_top(1, v);
                    }
                    0x88 => {
                        self.sp = self.sp.wrapping_add(4);
                        self.push_global_handle(offset);
                    }
                    0x89 => {
                        let v = self.pop();
                        self.pc += 8;
                        self.h.write_u32(global_at(offset), v);
                    }
                    0x8a => {
                        let at = global_at(offset);
                        let old = self.h.read_u32(at);
                        self.drop_handle(old, 0x200a820);
                        self.sp = self.sp.wrapping_sub(4);
                        self.slot_drop(1);
                        self.pc += 8;
                        let v = self.top(0);
                        self.h.write_u32(at, v);
                    }
                    0x8b => {
                        let at = global_at(offset.wrapping_add(self.top(1)));
                        self.pc += 8;
                        let v = self.h.read_u32(at);
                        self.set_top(1, v);
                    }
                    _ => {
                        let offset = offset.wrapping_add(self.top(1));
                        self.push_global_handle(offset);
                    }
                }
            }
            0x8d => {
                let index = match self.local_index() {
                    Ok(index) => index,
                    Err(index) => return self.bounds(index),
                };
                let offset = self.array_cell(index).wrapping_add(self.top(1));
                let v = self.top(2);
                self.sp = self.sp.wrapping_sub(8);
                self.pc += 8;
                self.h.write_u32(global_at(offset), v);
            }
            0x8e => {
                let index = match self.local_index() {
                    Ok(index) => index,
                    Err(index) => return self.bounds(index),
                };
                let at = global_at(self.array_cell(index).wrapping_add(self.top(1)));
                let old = self.h.read_u32(at);
                self.drop_handle(old, 0x200a96a);
                self.sp = self.sp.wrapping_sub(8);
                self.slot_drop(1);
                self.pc += 8;
                let v = self.top(0);
                self.h.write_u32(at, v);
            }
            _ => unreachable!("opcode {op:#x}"),
        }
        Flow::Next
    }

    /// `0x200a74c`: the handle of a global into the top cell (counted, its slot pushed); 8 bytes on.
    fn push_global_handle(&mut self, offset: u32) {
        let v = self.h.read_u32(global_at(offset));
        self.acquire(v);
        self.set_top(1, v);
        self.slot_push();
        self.pc += 8;
    }

    /// `0x61`: the next set bit of a bit set handle (kind `0xb`, the bits at `object + 0x10`) after the local at
    /// `i16 [pc + 3]` (the handle in the local at `i16 [pc + 5]`): the local gets it, or -1 and a jump when none.
    fn next_bit(&mut self) -> Flow {
        let at = local_at(self.frame, self.code_i16(3));
        let at_handle = local_at(self.frame, self.code_i16(5));
        let handle = self.h.read_u16(at_handle) as u64;
        let table = self.h.read_u64(HANDLES);
        let entry = table + 16 * handle;
        let object = if self.h.read_u8(entry + 6) == 0xb { self.h.read_u64(entry + 8) } else { 0 };
        if object == 0 {
            self.h.write_u32(at, u32::MAX);
        } else {
            let from = self.h.read_u32(at).wrapping_add(1);
            self.h.write_u32(at, u32::MAX);
            if (from as i32) >= 0 {
                let bits = (u32::MAX << (from & 31)) & self.h.read_u32(object + 0x10);
                if bits != 0 {
                    self.h.write_u32(at, bits.trailing_zeros());
                    if let Flow::Exit = self.step_limit() {
                        return Flow::Exit;
                    }
                }
            }
        }
        let done = (self.h.read_u32(at) as i32) < 0;
        self.jump(done, 7);
        Flow::Next
    }

    /// `0x62`: the item of a list handle (kind `0x16`: count `+0x18`, items `[+0x28]`) at `count - index` (the
    /// index in the local `i8 [pc + 5]`) into the local `i8 [pc + 3]` (0 out of range or without a list); a jump
    /// when it is 0.
    fn next_item(&mut self) -> Flow {
        let at_index = local_at(self.frame, self.code_i8(5));
        let index = self.h.read_u32(at_index);
        let dest = local_at(self.frame, self.code_i8(3));
        let at_handle = local_at(self.frame, self.code_i8(4));
        let handle = self.h.read_u16(at_handle) as u64;
        let table = self.h.read_u64(HANDLES);
        let entry = table + 16 * handle;
        let list = if self.h.read_u8(entry + 6) == 0x16 { self.h.read_u64(entry + 8) } else { 0 };
        let item = if list == 0 {
            self.h.write_u32(dest, 0);
            0
        } else {
            let count = self.h.read_u32(list + 0x18);
            let at = count.wrapping_sub(index);
            let item = if (at as i32) < 0 || at as i32 >= count as i32 {
                0
            } else {
                let items = self.h.read_u64(list + 0x28);
                self.h.read_u32(items + 4 * at as u64)
            };
            self.steps = self.steps.wrapping_sub(1);
            self.h.write_u32(dest, item);
            if self.steps == 0 {
                self.fail(TOO_LONG);
                return Flow::Exit;
            }
            item
        };
        self.jump(item == 0, 6);
        Flow::Next
    }
}

/// The check against the interpreter's runs in a page trace of ticks 1000..1019 (`snapshot_host.py --trace-all
/// --trace-vm`, `decomp/scripts/galaxy_vm_fixture.py`): every run from its state, VM stack and slot stack, on the
/// script's code and function records (`decomp/scripts/galaxy_vm_image.py`) and the globals of the first run
/// (carried from run to run and compared with each run's crc); every call out of the interpreter must be the traced
/// one (site, target, arguments), in order, answered with the traced `rax`; the runs inside a call are run inside
/// it; the result must be the traced status. A handle's count is not in the trace: a release that the trace shows
/// next means the count reaches 0. A native that leaves the run waiting (the run's status, set by the native) is the
/// one right before the run's last `0x1ff65e0`.
#[cfg(test)]
mod trace_check {
    use super::*;
    use std::collections::HashMap;

    struct Call {
        site: u32,
        target: u32,
        rcx: u64,
        rdx: u64,
        r8: u64,
        rax: u64,
        runs: Vec<Run>,
    }

    struct Run {
        loop_: u32,
        state_at: u64,
        state: Vec<u8>,
        stack: Vec<u8>,
        slots: Vec<u8>,
        crc: u32,
        /// The 64-byte blocks of the globals changed since the last run: (offset, bytes).
        changed: Vec<(u64, Vec<u8>)>,
        calls: Vec<Call>,
        /// The handle objects the opcodes `0x61` / `0x62` read, in order.
        handles: Vec<HandleObject>,
        /// The keys of the handles its handle compares read (`[object + 0x10]`).
        keys: HashMap<u32, Vec<u64>>,
        status: u32,
    }

    /// A handle object read by `0x61` (bit set: kind `0xb`, the bits) or `0x62` (list: kind `0x16`, the items).
    struct HandleObject {
        handle: u16,
        kind: u8,
        object: bool,
        count: u32,
        data: Vec<u8>,
    }

    fn bytes(text: &str) -> Vec<u8> {
        if text == "-" {
            return Vec::new();
        }
        (0..text.len() / 2).map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap()).collect()
    }

    fn hex(text: &str) -> u64 {
        u64::from_str_radix(text, 16).unwrap()
    }

    fn parse_run<'t>(head: &str, lines: &mut std::iter::Peekable<impl Iterator<Item = &'t str>>) -> Run {
        let f: Vec<&str> = head.split(' ').collect();
        let mut run = Run {
            loop_: f[2].parse().unwrap(),
            state_at: hex(f[3]),
            state: bytes(f[4]),
            stack: bytes(f[5]),
            slots: bytes(f[6]),
            crc: hex(f[7]) as u32,
            changed: f
                .get(8)
                .filter(|c| **c != "-")
                .map(|c| {
                    c.split(';')
                        .map(|part| {
                            let (at, data) = part.split_once(':').unwrap();
                            (hex(at), bytes(data))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            calls: Vec::new(),
            handles: Vec::new(),
            keys: HashMap::new(),
            status: 0,
        };
        while let Some(line) = lines.next() {
            let f: Vec<&str> = line.split(' ').collect();
            match f[0] {
                "call" => {
                    let mut call = Call {
                        site: hex(f[1]) as u32,
                        target: hex(f[2]) as u32,
                        rcx: hex(f[3]),
                        rdx: hex(f[4]),
                        r8: hex(f[5]),
                        rax: hex(f[6]),
                        runs: Vec::new(),
                    };
                    while lines.peek().is_some_and(|l| l.starts_with("run ")) {
                        let head = lines.next().unwrap();
                        call.runs.push(parse_run(head, lines));
                    }
                    run.calls.push(call);
                }
                "handle" => run.handles.push(HandleObject {
                    handle: hex(f[1]) as u16,
                    kind: hex(f[2]) as u8,
                    object: f[4] != "0",
                    count: hex(f[3]) as u32,
                    data: if f[4] == "0" { Vec::new() } else { bytes(f[4]) },
                }),
                "key" => {
                    let keys = run.keys.entry(hex(f[1]) as u32).or_default();
                    let key = hex(f[2]);
                    if !keys.contains(&key) {
                        keys.push(key);
                    }
                }
                "end" => {
                    run.status = hex(f[2]) as u32;
                    return run;
                }
                other => panic!("fixture line {other}"),
            }
        }
        panic!("a run without its end")
    }

    fn parse(text: &str) -> Vec<Run> {
        let mut lines = text.lines().peekable();
        let mut out = Vec::new();
        while let Some(head) = lines.next() {
            out.push(parse_run(head, &mut lines));
        }
        out
    }

    const PAGE: u64 = 0x1000;
    /// Stand-ins for the engine's pointers: the function table and records, their handle offsets, the handle
    /// table, the handles' objects (`OBJECTS + 0x100 handle`, its key `+0x10` the handle) and the interpreter's
    /// locals.
    const FUNCTION_TABLE: u64 = 0x10_0000_0000;
    const RECORDS: u64 = 0x20_0000_0000;
    const RECORD: u64 = 0x50;
    const HANDLE_OFFSETS: u64 = 0x30_0000_0000;
    const HANDLE_TABLE: u64 = 0x40_0000_0000;
    const OBJECTS: u64 = 0x48_0000_0000;
    const LOCALS: u64 = 0x50_0000_0000;
    /// The items of the list read by `0x62`.
    const ITEMS: u64 = 0x58_0000_0000;

    #[derive(Default)]
    struct Memory {
        pages: HashMap<u64, Box<[u8; PAGE as usize]>>,
    }

    impl Memory {
        fn byte(&self, at: u64) -> Option<u8> {
            self.pages.get(&(at / PAGE)).map(|p| p[(at % PAGE) as usize])
        }
        fn set(&mut self, at: u64, value: u8) {
            self.pages.entry(at / PAGE).or_insert_with(|| Box::new([0; PAGE as usize]))[(at % PAGE) as usize] = value;
        }
        fn load(&mut self, at: u64, data: &[u8]) {
            for (i, b) in data.iter().enumerate() {
                self.set(at + i as u64, *b);
            }
        }
        fn copy(&self, at: u64, size: u64) -> Vec<u8> {
            let mut out = Vec::with_capacity(size as usize);
            let mut next = at;
            while next < at + size {
                let in_page = (next % PAGE) as usize;
                let take = ((PAGE as usize - in_page) as u64).min(at + size - next) as usize;
                match self.pages.get(&(next / PAGE)) {
                    Some(page) => out.extend_from_slice(&page[in_page..in_page + take]),
                    None => out.resize(out.len() + take, 0),
                }
                next += take as u64;
            }
            out
        }
    }

    #[derive(Default)]
    struct Counts {
        unmapped: u64,
        kinds: u64,
        objects: u64,
        waits: u64,
        globals_differ: u64,
        /// Where the globals differed from the traced ones at a run's start (then set to them).
        globals_report: Vec<String>,
    }

    struct Host<'a> {
        memory: Memory,
        /// The runs being checked: the run, its next call, its next handle object.
        cursor: Vec<(&'a Run, usize, usize)>,
        /// The handle object the last `0x61` / `0x62` read (its kind), and whether its object was read yet.
        handle_object: Option<(&'a HandleObject, bool)>,
        locals: u64,
        code_reads: u64,
        counts: Counts,
        /// The traced globals (the first run's, then each run's changes).
        globals: Vec<u8>,
        /// The outermost run being checked.
        outer: usize,
        /// `GALAXY_VM_DEBUG`: the outermost run whose code reads and calls are printed.
        debug: Option<usize>,
    }

    fn mismatch(text: String) -> ! {
        std::panic::panic_any(text)
    }

    const ERRORS: [u32; 8] = [
        TOO_LONG,
        DIVIDE_BY_ZERO,
        OVERFLOW,
        NO_FUNCTION,
        STACK_FULL,
        BAD_OPCODE,
        OUT_OF_BOUNDS,
        OUT_OF_BOUNDS - 1,
    ];

    impl<'a> Host<'a> {
        fn read(&mut self, at: u64, size: u64) -> u64 {
            if (CODE..CODE + 0x180000).contains(&at) {
                if self.debug == Some(self.outer) && size == 1 {
                    let v = self.memory.byte(at).unwrap_or(0);
                    eprintln!("  code {:x}: {v:02x}", at - CODE);
                }
                self.code_reads += 1;
                if self.code_reads > 200_000_000 {
                    mismatch("runaway: 200M code reads".into());
                }
            }
            if (HANDLE_TABLE..OBJECTS).contains(&at) {
                let handle = (at - HANDLE_TABLE) / 16;
                return match ((at - HANDLE_TABLE) % 16, size) {
                    (8, 8) => match self.handle_object {
                        Some((h, false)) if h.handle as u64 == handle => {
                            self.handle_object = Some((h, true));
                            if h.object {
                                OBJECTS + 0x100 * handle
                            } else {
                                0
                            }
                        }
                        _ => {
                            self.counts.objects += 1;
                            OBJECTS + 0x100 * handle
                        }
                    },
                    (6, 1) => {
                        self.counts.kinds += 1;
                        let (run, _, k) = *self.cursor.last().unwrap();
                        let Some(h) = run.handles.get(k) else {
                            mismatch(format!("a handle object read of {handle:x} past the traced ones"))
                        };
                        if h.handle as u64 != handle {
                            mismatch(format!("handle object {handle:x}, traced {:x}", h.handle));
                        }
                        self.cursor.last_mut().unwrap().2 += 1;
                        self.handle_object = Some((h, false));
                        h.kind as u64
                    }
                    other => mismatch(format!("handle table read {other:?}")),
                };
            }
            if (OBJECTS..LOCALS).contains(&at) {
                let handle = (at - OBJECTS) / 0x100;
                let field = (at - OBJECTS) % 0x100;
                if field == 0x10 && size == 8 {
                    // the key same_object compares
                    let (run, _, _) = *self.cursor.last().unwrap();
                    return match run.keys.iter().find(|(h, _)| **h as u64 & 0xffff == handle).map(|(_, k)| k) {
                        Some(keys) if keys.len() == 1 => keys[0],
                        Some(keys) => mismatch(format!("handle {handle:x} traced with the keys {keys:x?}")),
                        None => mismatch(format!("no key traced for handle {handle:x}")),
                    };
                }
                let Some((h, true)) = self.handle_object.filter(|(h, _)| h.handle as u64 == handle) else {
                    mismatch(format!("object read {field:x} of {handle:x} without its handle"))
                };
                return match (field, size) {
                    (0x10, 4) => u32::from_le_bytes(h.data[..4].try_into().unwrap()) as u64,
                    (0x18, 4) => h.count as u64,
                    (0x28, 8) => ITEMS,
                    other => mismatch(format!("object read {other:?}")),
                };
            }
            if (ITEMS..ITEMS + 0x10_0000).contains(&at) && size == 4 {
                let Some((h, true)) = self.handle_object else { mismatch("items without a list".into()) };
                let i = (at - ITEMS) as usize;
                let Some(item) = h.data.get(i..i + 4) else {
                    mismatch(format!("item {} of {} traced", i / 4, h.data.len() / 4))
                };
                return u32::from_le_bytes(item.try_into().unwrap()) as u64;
            }
            let mut value = 0u64;
            let mut mapped = true;
            for i in 0..size {
                match self.memory.byte(at + i) {
                    Some(b) => value |= (b as u64) << (8 * i),
                    None => mapped = false,
                }
            }
            if !mapped {
                self.counts.unmapped += 1;
            }
            value
        }
        fn write(&mut self, at: u64, value: u64, size: u64) {
            for i in 0..size {
                self.memory.set(at + i, (value >> (8 * i)) as u8);
            }
        }

        /// The next traced call of the current run: it must be `(site, target)` (`target` 0: any); the runs inside
        /// it are run.
        fn take(&mut self, site: u32, target: u32) -> &'a Call {
            let (run, i, _) = *self.cursor.last().unwrap();
            let Some(call) = run.calls.get(i) else {
                mismatch(format!("call {site:x} -> {target:x} past the traced calls ({})", run.calls.len()))
            };
            if call.site != site || (target != 0 && call.target != target) {
                mismatch(format!(
                    "call {i}: {site:x} -> {target:x}, traced {:x} -> {:x}",
                    call.site, call.target
                ));
            }
            self.cursor.last_mut().unwrap().1 += 1;
            if self.debug == Some(self.outer) {
                eprintln!("call {i}: {site:x} -> {:x} rcx {:x} rdx {:x} r8 {:x} rax {:x}", call.target, call.rcx,
                          call.rdx, call.r8, call.rax);
            }
            if !call.runs.is_empty() {
                // a run inside starts its stack at 0 (0x1ff90f0): the engine keeps the caller's stack, slots and
                // state aside around it
                let kept = (self.memory.copy(STACK, 0x10000), self.memory.copy(SLOTS, 0x4050));
                let state = self.memory.copy(run.state_at, 0x40);
                for inner in &call.runs {
                    self.run(inner);
                }
                self.memory.load(STACK, &kept.0);
                self.memory.load(SLOTS, &kept.1);
                self.memory.load(run.state_at, &state);
            }
            call
        }
        fn next_call(&self) -> Option<&'a Call> {
            let (run, i, _) = *self.cursor.last().unwrap();
            run.calls.get(i)
        }

        /// The globals against the traced ones at a run's start (differences reported, then the traced ones
        /// taken).
        fn check_globals(&mut self, run: &Run) {
            for (at, data) in &run.changed {
                self.globals[*at as usize..*at as usize + data.len()].copy_from_slice(data);
            }
            assert_eq!(crate::sync_checksum::crc32(&self.globals), run.crc, "the traced globals' crc");
            let ours = self.memory.copy(MEMORY, 0x300000);
            if ours != self.globals {
                self.counts.globals_differ += 1;
                let cells: Vec<usize> = (0..0x300000 / 4)
                    .map(|i| 4 * i)
                    .filter(|&i| ours[i..i + 4] != self.globals[i..i + 4])
                    .collect();
                let word = |b: &[u8], i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
                let shown: Vec<String> = cells
                    .iter()
                    .take(6)
                    .map(|&i| format!("{i:x}: {:x} traced {:x}", word(&ours, i), word(&self.globals, i)))
                    .collect();
                self.counts.globals_report.push(format!(
                    "before a run in outermost run {} (depth {}): {} cells differ: {}",
                    self.outer,
                    self.cursor.len(),
                    cells.len(),
                    shown.join(", ")
                ));
                let traced = self.globals.clone();
                self.memory.load(MEMORY, &traced);
            }
        }

        fn run(&mut self, run: &'a Run) {
            self.memory.load(run.state_at, &run.state);
            self.memory.load(STACK, &run.stack);
            self.memory.load(SLOTS, &run.slots);
            self.check_globals(run);
            self.cursor.push((run, 0, 0));
            let status = interpret(self, run.state_at);
            let (_, used, read) = *self.cursor.last().unwrap();
            if used != run.calls.len() {
                mismatch(format!("{used} of {} traced calls made", run.calls.len()));
            }
            if read != run.handles.len() {
                mismatch(format!("{read} of {} traced handle objects read", run.handles.len()));
            }
            if status != run.status {
                mismatch(format!("status {status:x}, traced {:x}", run.status));
            }
            self.cursor.pop();
        }
    }

    impl VmHost for Host<'_> {
        fn read_u8(&mut self, at: u64) -> u8 {
            self.read(at, 1) as u8
        }
        fn read_u16(&mut self, at: u64) -> u16 {
            self.read(at, 2) as u16
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            self.read(at, 4) as u32
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            self.read(at, 8)
        }
        fn write_u8(&mut self, at: u64, value: u8) {
            self.write(at, value as u64, 1)
        }
        fn write_u16(&mut self, at: u64, value: u16) {
            self.write(at, value as u64, 2)
        }
        fn write_u32(&mut self, at: u64, value: u32) {
            self.write(at, value as u64, 4)
        }
        fn write_u64(&mut self, at: u64, value: u64) {
            self.write(at, value, 8)
        }
        fn local(&mut self, bytes: u32) -> u64 {
            let at = self.locals;
            self.locals += (bytes as u64 + 15) & !15;
            at
        }
        fn handle_count(&mut self, handle: u32, use_: CountUse) -> u16 {
            let released = |site: u32| {
                self.next_call().is_some_and(|c| (c.site, c.target, c.rcx as u32) == (site, 0x1ff71f0, handle))
            };
            match use_ {
                CountUse::Add => 1,
                CountUse::Drop(site) => {
                    if released(site) {
                        1
                    } else {
                        2
                    }
                }
                CountUse::Unused(site) => !released(site) as u16,
            }
        }
        fn set_handle_count(&mut self, _handle: u32, _count: u16) {}
        fn f1a21ef0(&mut self, bytes: u32) {
            let call = self.take(0x1ff9503, 0x1a21ef0);
            assert_eq!(call.rax as u32, bytes);
        }
        fn f200e770(&mut self) -> u32 {
            self.take(0x1ff950e, 0x200e770).rax as u32
        }
        fn f1ff65e0(&mut self, site: u32) -> u32 {
            self.take(site, 0x1ff65e0).rax as u32
        }
        fn f1ff71f0(&mut self, handle: u32, site: u32) {
            let call = self.take(site, 0x1ff71f0);
            if call.rcx as u32 != handle {
                mismatch(format!("release at {site:x} of {handle:x}, traced {:x}", call.rcx));
            }
        }
        fn f1ff6b90(&mut self, _text: u64, site: u32) -> u32 {
            self.take(site, 0x1ff6b90).rax as u32
        }
        fn string_op(&mut self, target: u32, site: u32, a: u32, b: u32) -> u64 {
            let call = self.take(site, target);
            if (call.rcx as u32, call.rdx as u32) != (a, b) {
                mismatch(format!("{target:x} at {site:x} on {a:x} {b:x}, traced {:x} {:x}", call.rcx, call.rdx));
            }
            call.rax
        }
        fn f1ff6540(&mut self, handle: u32, site: u32) -> u64 {
            let call = self.take(site, 0x1ff6540);
            if call.rcx as u32 != handle {
                mismatch(format!("1ff6540 at {site:x} on {handle:x}, traced {:x}", call.rcx));
            }
            call.rax
        }
        fn virtual_call(&mut self, _object: u64, _offset: u32, site: u32) -> u64 {
            self.take(site, 0).rax
        }
        fn text_call(&mut self, target: u32, site: u32, _args: [u64; 4]) {
            self.take(site, target);
        }
        fn native(&mut self, index: u32, stub: &NativeStub, args: &[u64]) -> u64 {
            let call = self.take(stub.site, stub.target);
            let traced = [call.rcx, call.rdx, call.r8];
            for (k, (arg, value)) in stub.args.iter().zip(args).take(3).enumerate() {
                if !matches!(arg, NativeArg::Ref(_)) && *value != traced[k] {
                    mismatch(format!("native {index:x} argument {k}: {value:x}, traced {:x}", traced[k]));
                }
            }
            // the native that left the run waiting
            let (run, i, _) = *self.cursor.last().unwrap();
            let rest = &run.calls[i..];
            if run.status != 0
                && run.status != RUNNING
                && !ERRORS.contains(&run.status)
                && rest.len() == 1
                && (rest[0].site, rest[0].target, rest[0].rax) == (0x2009a51, 0x1ff65e0, 0)
            {
                self.counts.waits += 1;
                self.write_u32(self.cursor.last().unwrap().0.state_at + STATUS, run.status);
            }
            call.rax
        }
    }

    fn u32_at(data: &[u8], at: &mut usize) -> u32 {
        let v = u32::from_le_bytes(data[*at..*at + 4].try_into().unwrap());
        *at += 4;
        v
    }

    /// The code and the function records of `galaxy_vm_image.py` into memory (records at [`RECORDS`]).
    fn load_image(memory: &mut Memory, data: &[u8]) {
        assert_eq!(&data[..4], b"GVM1");
        let mut at = 4;
        let size = u32_at(data, &mut at) as usize;
        memory.load(CODE, &data[at..at + size]);
        at += size;
        let count = u32_at(data, &mut at) as u64;
        memory.load(FUNCTIONS, &FUNCTION_TABLE.to_le_bytes());
        let mut offsets = HANDLE_OFFSETS;
        for n in 0..count {
            let record = RECORDS + RECORD * n;
            memory.load(FUNCTION_TABLE + 8 * n, &record.to_le_bytes());
            memory.load(record, &data[at..at + 16]);
            at += 16;
            let many = u32_at(data, &mut at) as u64;
            memory.load(record + 0x10, &offsets.to_le_bytes());
            memory.load(record + 0x18, &many.to_le_bytes());
            memory.load(offsets, &data[at..at + 2 * many as usize]);
            at += 2 * many as usize;
            offsets += 2 * many + 8;
        }
        memory.load(HANDLES, &HANDLE_TABLE.to_le_bytes());
    }

    #[test]
    fn compiled_galaxy_source_runs_through_the_vm() {
        use crate::galaxy_compile::{Abi, NativeBinding};
        use crate::galaxy_scheduler::ThreadScheduler;
        use crate::galaxy_vm_entry::WAITING;
        let abi = Abi {
            natives: std::collections::BTreeMap::from([("Wait".into(), NativeBinding {
                index: 1358,
                types: b"-34".to_vec(),
            })]),
            integer_constants: std::collections::BTreeMap::from([("GameClock".into(), 0)]),
            string_constants: std::collections::BTreeMap::new(),
            string_constant_order: Vec::new(),
        };
        let program = crate::galaxy_compile::compile(
            "MapScript.galaxy",
            "include \"Library\"\nint Entry() { Setup(); return -(2 + 3) * Result(Count, Four(), Clock) + 64 + Marks[1][2]; }",
            |name| match name {
                "Library.galaxy" => Ok(
                    "const int Clock = (1 << 2) ^ 4 | GameClock; int Count = 2; int[2][3] Marks; \
                     void Setup() { int index; Count = Count + 1; for (index = 0; index < 3; index += 1) { Marks[1][index] = 3; } } \
                     int Four() { return 4; } \
                     int Result(int first, int second, int clock) { \
                         int answer = first + 2 * second; Wait(0.5, clock); \
                         if (((first == 3) || (false && (Marks[2][0] > 0)))) { answer = answer + 2; } return answer; }".into()
                ),
                _ => Err("unexpected include".into()),
            },
            &abi,
        )
        .unwrap();
        let mut memory = Memory::default();
        memory.load(CODE, &program.code);
        memory.load(MEMORY, &program.initial_globals);
        memory.load(FUNCTIONS, &FUNCTION_TABLE.to_le_bytes());
        let mut offsets = HANDLE_OFFSETS;
        for (index, function) in program.functions.iter().enumerate() {
            let record = RECORDS + RECORD * index as u64;
            memory.load(FUNCTION_TABLE + 8 * index as u64, &record.to_le_bytes());
            memory.load(record, &function.record(offsets));
            for offset in &function.handle_locals {
                memory.load(offsets, &offset.to_le_bytes());
                offsets += 2;
            }
        }
        let (index, function) = program.functions.iter().enumerate().find(|(_, f)| f.name == "Entry").unwrap();
        let first = 0x60_0000_0000;
        let second = first + 0x1000;
        let waiting = |state| parse(&format!(
            "run 0 0 {state:x} - - - 0 -\n\
             call 1ff9503 1a21ef0 0 0 0 1908\n\
             call 1ff950e 200e770 0 0 0 7e0\n\
             call 20042cd c2ab80 800 0 0 0\n\
             call 2009a51 1ff65e0 0 0 0 0\n\
             end 0 {WAITING:x}"
        ));
        let first_wait = waiting(first);
        let second_wait = waiting(second);
        let resume = |state| parse(&format!(
            "run 0 0 {state:x} - - - 0 -\n\
             call 1ff9503 1a21ef0 0 0 0 1908\n\
             call 1ff950e 200e770 0 0 0 7e0\n\
             end 0 0"
        ));
        let mut host = Host {
            memory,
            cursor: Vec::new(),
            handle_object: None,
            locals: LOCALS,
            code_reads: 0,
            counts: Counts::default(),
            globals: Vec::new(),
            outer: 0,
            debug: None,
        };
        let mut scheduler = ThreadScheduler::default();
        for (state, run) in [(first, &first_wait[0]), (second, &second_wait[0])] {
            host.write_u32(state + STATUS, RUNNING);
            host.write_u32(state + PC, function.code_offset);
            host.write_u16(state + FUNCTION, index as u16);
            host.write_u32(state + FRAME, 12);
            host.write_u32(state + SP, 12);
            host.write_u32(state + TAKES_RESULT, 0x10000);
            host.write_u64(STACK + 4, 0);
            host.cursor = vec![(run, 0, 0)];
            assert_eq!(interpret(&mut host, state), WAITING);
            scheduler.suspend(&mut host, state, 8).unwrap();
        }
        assert_eq!(scheduler.resume_due(&mut host, 7), None);
        // 0xa8ed90 walks the thread list from its head, the newest thread (0xa8d4b0).
        let (first_resume, second_resume) = (resume(first), resume(second));
        for (state, run, result) in [(second, &second_resume[0], 7), (first, &first_resume[0], 2)] {
            host.memory.load(STACK, &[0; 64]);
            host.cursor = vec![(run, 0, 0)];
            assert_eq!(scheduler.resume_due(&mut host, 8), Some((state, 0)));
            assert_eq!(host.read_u32(STACK + 4), result);
        }
        assert_eq!(scheduler.resume_due(&mut host, 8), None);
    }

    /// `GALAXY_VM_RUNS` (the `.txt` of `galaxy_vm_fixture.py`), `GALAXY_VM_IMAGE`, `GALAXY_VM_GLOBALS` (the
    /// `.vmglobals.bin` of the capture).
    #[test]
    fn galaxy_vm_trace_check() {
        let Ok(runs_path) = std::env::var("GALAXY_VM_RUNS") else {
            eprintln!("GALAXY_VM_RUNS not set: skipped");
            return;
        };
        let runs = parse(&std::fs::read_to_string(runs_path).unwrap());
        let mut memory = Memory::default();
        load_image(&mut memory, &std::fs::read(std::env::var("GALAXY_VM_IMAGE").unwrap()).unwrap());
        let globals = std::fs::read(std::env::var("GALAXY_VM_GLOBALS").unwrap()).unwrap();
        memory.load(MEMORY, &globals);
        let mut host = Host {
            memory,
            cursor: Vec::new(),
            handle_object: None,
            locals: LOCALS,
            code_reads: 0,
            counts: Counts::default(),
            globals,
            outer: 0,
            debug: std::env::var("GALAXY_VM_DEBUG").ok().and_then(|v| v.parse().ok()),
        };
        let quiet = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let mut failures = Vec::new();
        let total = |r: &Run| -> usize {
            fn count(r: &Run) -> usize {
                1 + r.calls.iter().flat_map(|c| &c.runs).map(count).sum::<usize>()
            }
            count(r)
        };
        let mut all = 0;
        for (n, run) in runs.iter().enumerate() {
            all += total(run);
            host.cursor.clear();
            host.code_reads = 0;
            host.outer = n;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| host.run(run)));
            if let Err(error) = result {
                let text = error
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| error.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                let depth = host.cursor.len();
                failures.push(format!("run {n} (loop {}, depth {depth}): {text}", run.loop_));
            }
        }
        std::panic::set_hook(quiet);
        for f in failures.iter().take(40) {
            eprintln!("{f}");
        }
        let c = &host.counts;
        for g in c.globals_report.iter().take(20) {
            eprintln!("globals {g}");
        }
        eprintln!(
            "{} outermost runs ({all} in all): {} match, {} differ; globals differ before {} runs; waits {}, handle \
             kinds read {}, handle objects read {}, unmapped reads {}",
            runs.len(),
            runs.len() - failures.len(),
            failures.len(),
            c.globals_differ,
            c.waits,
            c.kinds,
            c.objects,
            c.unmapped
        );
        assert!(failures.is_empty() && c.globals_report.is_empty());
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
