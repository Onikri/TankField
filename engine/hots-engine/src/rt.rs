//! What every ported function stands on: memory in the engine's own layout, the engine's stack for locals whose address is
//! taken, and calls of other engine functions by their RVA. Who answers a call (the port's table, the recorded calls of a
//! test, the original inside the lab) is decided by CALLER, so a function is ported and checked without its callees.
//!
//! A port is registered with `port!`:
//!
//!     port!(0xaa8640, vital_change(unit: u64, out: u64, kind: u32, delta: u64, a5: u64, a6: u64) -> u64 { ... });
//!
//! Arguments are the Win64 ones in order (rcx, rdx, r8, r9, then the stack). Integers narrower than 64 bits may be declared
//! as such; `bool`, i8..i64, u8..u64 are allowed, results also `()`. Declare the result as narrow as callers use it.
//! Floats: `f32`, `f64` and `u128` (a whole xmm register) parameters stand at the place they have in the argument list (the
//! third argument in xmm2 is the third parameter), a result of these types is xmm0. In a call an argument of such a type goes
//! to the xmm register of its place and `call!(f32; 0x..., a, 1.5f32)` takes the result from xmm0. An odd convention (a value
//! handed over in another xmm register, both rax and xmm0 as results) is written with `XMM[n]` itself: it holds xmm0-xmm5 at
//! the function's entry (copy what you need before the first call), after a call what the callee left, and is handed to
//! callees and to the caller.
#![allow(static_mut_refs)]

/// Where the engine's image (code, constants, globals) lies.
extern "C" { #[link_name = "hots_rt_base"] pub static mut BASE: u64; }
/// The engine's stack pointer at the entry of the function being called; it points at the return address as after `call`.
extern "C" { #[link_name = "hots_rt_sp"] pub static mut SP: u64; }
/// rax as it passes between functions: at a call the caller's, at the return the result. A function without a result leaves it
/// as it was (the check of the stack 0x1a22cd0 stands between `mov rax, result` and `ret`).
extern "C" { #[link_name = "hots_rt_rax"] pub static mut RAX: u64; }

/// xmm0-xmm5 as they pass between functions.
extern "C" { #[link_name = "hots_rt_xmm"] pub static mut XMM: [u128; 6]; }
/// Which arguments of the call being made are in xmm registers (bit per place), for the checker.
extern "C" { #[link_name = "hots_rt_passed"] pub static mut PASSED: u32; }

pub type Caller = unsafe fn(target: Target, args: &[u64]) -> u64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target { Rva(u32), Address(u64) }
unsafe fn nobody(target: Target, _: &[u64]) -> u64 { panic!("nobody answers the call of {target:x?}") }
extern "C" { #[link_name = "hots_rt_caller"] pub static mut CALLER: Caller; }

/// The table of the thread's own blocks when it is not the running thread's (a recorded call), else 0.
extern "C" { #[link_name = "hots_rt_tls"] pub static mut TLS: u64; }
/// `*u64(gs_base + 0x58)`: the thread's table of thread-local blocks; the engine's own is `r64(tls() + 8 * r32(img(0x3b59358)) as u64)`.
#[inline(always)] pub unsafe fn tls() -> u64 { if TLS != 0 { return TLS } let v; core::arch::asm!("mov {}, gs:[0x58]", out(reg) v, options(nostack, readonly, preserves_flags)); v }

/// The thread's block (gs:[0x30]) and the process's (gs:[0x60]) as the C runtime reads them; a player that is its own process sets one.
extern "C" { #[link_name = "hots_rt_thread"] pub static mut THREAD: u64; }
/// The `pause` of a loop that waits for another thread: whoever runs the engine lets the others go on.
extern "C" { #[link_name = "hots_rt_pause"] pub static mut PAUSE: unsafe fn(); }
unsafe fn goes_on() {}
pub unsafe fn thread_field(at: u64) -> u64 {
    if THREAD != 0 { return r64(THREAD + at) }
    let v;
    core::arch::asm!("mov {}, gs:[{}]", out(reg) v, in(reg) at, options(nostack, readonly, preserves_flags));
    v
}

/// The address of an image offset: globals, constants, tables, function pointers.
#[cfg(not(typed))] #[inline(always)] pub fn img(rva: u64) -> u64 { unsafe { BASE + rva } }
/// The player has it at one place, known to the compiler (play/typed.rs looks that it is so).
#[cfg(typed)] #[inline(always)] pub const fn img(rva: u64) -> u64 { FIXED + rva }
pub const FIXED: u64 = 0x7FF6_D69A_0000;
#[inline(always)] pub unsafe fn rd<T: Copy>(a: u64) -> T { (a as *const T).read_unaligned() }
#[inline(always)] pub unsafe fn wr<T: Copy>(a: u64, v: T) { (a as *mut T).write_unaligned(v) }
macro_rules! access { ($($r:ident $w:ident $t:ty),*) => { $(
    #[inline(always)] pub unsafe fn $r(a: u64) -> $t { rd(a) }
    #[inline(always)] pub unsafe fn $w(a: u64, v: $t) { wr(a, v) }
)* } }
access!(r8 w8 u8, r16 w16 u16, r32 w32 u32, r64 w64 u64, i8r i8w i8, i16r i16w i16, i32r i32w i32, i64r i64w i64, r128 w128 u128);

/// What fresh frames hold (0: what was there), to tell bytes a function never set from its results.
extern "C" { #[link_name = "hots_rt_fill"] pub static mut FILL: u8; }
/// The function's own piece of the engine's stack. `f.at(-0x558)` is the address of the local the pseudocode calls
/// `local_558` or `rsp - 0x558`, `f.at(8)` is `local_res8`. While it lives, callees start below it.
pub struct Frame { entry: u64 }
impl Frame {
    /// `size`: at least the deepest local (0x558 above); the engine's own frame size where it is known.
    #[inline(always)] pub unsafe fn new(size: u64) -> Frame { let entry = SP; SP = (entry - size - 0x48) & !15; SP -= 8; if !cfg!(typed) && FILL != 0 { std::ptr::write_bytes(SP as *mut u8, FILL, (entry - SP) as usize) } Frame { entry } }
    /// A frame of the engine's own depth (8 per push of the prologue plus its `sub rsp`): callees find the outgoing stack
    /// arguments exactly where the original has them, `at(-depth + 0x20)` being the fifth.
    #[inline(always)] pub unsafe fn exact(depth: u64) -> Frame { let entry = SP; SP = entry - depth; if !cfg!(typed) && FILL != 0 { std::ptr::write_bytes(SP as *mut u8, FILL, depth as usize) } Frame { entry } }
    /// Room taken from the stack at run time (after a call of 0x1a21ef0): `to` is the new rsp, callees start below it.
    #[inline(always)] pub unsafe fn lower(&self, to: u64) -> u64 { SP = SP.min((to & !15) - 8); to }
    #[inline(always)] pub fn at(&self, offset: i64) -> u64 { self.entry.wrapping_add(offset as u64) }
}
impl Drop for Frame { #[inline(always)] fn drop(&mut self) { unsafe { SP = self.entry } } }

/// setjmp and longjmp. A function that marks a place (setjmp) runs the rest of itself inside `under`; `jump` (longjmp) drops
/// everything called since and gives `Jumped`: the function restores the registers it kept and goes on behind the mark. The marks
/// are found by the address of the engine's buffer; what lies in the buffer is not written, only setjmp and longjmp read it.
/// The frames dropped are not told of it (the exe's longjmp would run their exception handlers; frames without any are the case).
pub enum Ended<R> { Returned(R), Marked, Jumped(u64) }
struct Mark { buffer: u64, sp: u64, native: Box<u64> }
static mut MARKS: Vec<Mark> = Vec::new();
pub unsafe fn under<R, F: FnMut() -> Option<R>>(buffer: u64, body: &mut F) -> Ended<R> {
    unsafe extern "C" fn run<R, F: FnMut() -> Option<R>>(both: *mut (&mut F, Option<R>)) { (*both).1 = ((*both).0)() }
    let mut both = (body, None);
    if buffer != 0 {
        let (sp, before) = (SP, MARKS.len());
        let mut native = Box::new(0);
        let slot: *mut u64 = &mut *native;
        MARKS.push(Mark { buffer, sp, native });
        let value = port_mark(run::<R, F> as usize, &mut both as *mut _ as u64, slot);
        MARKS.truncate(before);
        if value != 0 { SP = sp; return Ended::Jumped(value) }
    } else { run::<R, F>(&mut both) }
    match both.1 { Some(result) => Ended::Returned(result), None => Ended::Marked }
}
pub unsafe fn jump(buffer: u64, value: u32) -> ! {
    match MARKS.iter().rev().find(|m| m.buffer == buffer) {
        Some(m) => port_jump(*m.native, value.max(1) as u64),
        None => panic!("a jump to {buffer:x}, a place no running function has marked"),
    }
}
extern "C" { fn port_mark(run: usize, both: u64, native: *mut u64) -> u64; fn port_jump(native: u64, value: u64) -> !; }
core::arch::global_asm!(r#"
.globl port_mark
port_mark:
    push rbx
    push rbp
    push rsi
    push rdi
    push r12
    push r13
    push r14
    push r15
    sub rsp, 0xd8
    movaps [rsp+0x20], xmm6
    movaps [rsp+0x30], xmm7
    movaps [rsp+0x40], xmm8
    movaps [rsp+0x50], xmm9
    movaps [rsp+0x60], xmm10
    movaps [rsp+0x70], xmm11
    movaps [rsp+0x80], xmm12
    movaps [rsp+0x90], xmm13
    movaps [rsp+0xa0], xmm14
    movaps [rsp+0xb0], xmm15
    stmxcsr [rsp+0xc0]
    fnstcw [rsp+0xc4]
    mov [r8], rsp
    mov rax, rcx
    mov rcx, rdx
    call rax
    xor eax, eax
2:
    movaps xmm6, [rsp+0x20]
    movaps xmm7, [rsp+0x30]
    movaps xmm8, [rsp+0x40]
    movaps xmm9, [rsp+0x50]
    movaps xmm10, [rsp+0x60]
    movaps xmm11, [rsp+0x70]
    movaps xmm12, [rsp+0x80]
    movaps xmm13, [rsp+0x90]
    movaps xmm14, [rsp+0xa0]
    movaps xmm15, [rsp+0xb0]
    add rsp, 0xd8
    pop r15
    pop r14
    pop r13
    pop r12
    pop rdi
    pop rsi
    pop rbp
    pop rbx
    ret
.globl port_jump
port_jump:
    mov rsp, rcx
    mov rax, rdx
    ldmxcsr [rsp+0xc0]
    fnclex
    fldcw [rsp+0xc4]
    jmp 2b
"#);

/// The variables above as they are kept. Every crate names them to the linker (`extern`): a plain `pub static` of another crate is
/// reached through the import table under Windows, one more load at every use, and the ports use them at every step.
mod kept {
    use super::*;
    #[export_name = "hots_rt_base"] static mut BASE: u64 = 0x7FF6_F08F_0000;
    #[export_name = "hots_rt_sp"] static mut SP: u64 = 0;
    #[export_name = "hots_rt_rax"] static mut RAX: u64 = 0;
    #[export_name = "hots_rt_xmm"] static mut XMM: [u128; 6] = [0; 6];
    #[export_name = "hots_rt_passed"] static mut PASSED: u32 = 0;
    #[export_name = "hots_rt_caller"] static mut CALLER: Caller = nobody;
    #[export_name = "hots_rt_tls"] static mut TLS: u64 = 0;
    #[export_name = "hots_rt_thread"] static mut THREAD: u64 = 0;
    #[export_name = "hots_rt_pause"] static mut PAUSE: unsafe fn() = goes_on;
    #[export_name = "hots_rt_fill"] static mut FILL: u8 = 0;
    #[export_name = "hots_rt_tail"] static mut TAIL: bool = false;
}

/// What may stand in an argument list or be a result.
pub trait Word: Copy {
    fn word(self) -> u64;
    fn of(v: u64) -> Self;
    const BITS: u32;
    const FLOAT: bool = false;
    #[inline(always)] fn wide(self) -> u128 { self.word() as u128 }
    #[inline(always)] fn of_wide(v: u128) -> Self { Self::of(v as u64) }
    /// The k-th parameter / the result of a call that returned `rax`.
    #[inline(always)] unsafe fn parameter(args: &[u64], k: usize) -> Self { if Self::FLOAT && k < 4 { Self::of_wide(XMM[k]) } else { Self::of(args.get(k).copied().unwrap_or(0)) } }
    /// The same for a call by registers: what the caller did not give is what `with_more` (play/mod.rs) says.
    #[inline(always)] unsafe fn given<const N: usize>(args: &[u64; N], k: usize, entry: u64) -> Self {
        if Self::FLOAT && k < 4 { Self::of_wide(XMM[k]) } else { Self::of(if k < N { args[k] } else if k < 4 { 0xbad0_bad0_bad0_bad0 + k as u64 } else { r64(entry + 0x28 + 8 * (k as u64 - 4)) }) }
    }
    #[inline(always)] unsafe fn result(rax: u64) -> Self { if Self::FLOAT { Self::of_wide(XMM[0]) } else { Self::of(rax) } }
}
impl Word for f32 { fn word(self) -> u64 { self.to_bits() as u64 } fn of(v: u64) -> f32 { f32::from_bits(v as u32) } const BITS: u32 = 32; const FLOAT: bool = true; }
impl Word for f64 { fn word(self) -> u64 { self.to_bits() } fn of(v: u64) -> f64 { f64::from_bits(v) } const BITS: u32 = 64; const FLOAT: bool = true; }
impl Word for u128 {
    fn word(self) -> u64 { self as u64 }
    fn of(v: u64) -> u128 { v as u128 }
    const BITS: u32 = 64;
    const FLOAT: bool = true;
    #[inline(always)] fn wide(self) -> u128 { self }
    #[inline(always)] fn of_wide(v: u128) -> u128 { v }
}
/// An evaluated argument: its bits and whether it goes into an xmm register.
pub type Passed = (u128, bool);
#[inline(always)] pub fn pass<T: Word>(v: T) -> Passed { (v.wide(), T::FLOAT) }
#[inline(always)] pub unsafe fn enter<const N: usize>(target: Target, args: [Passed; N]) -> u64 {
    PASSED = 0;
    let mut words = [0u64; N];
    for k in 0..N { words[k] = args[k].0 as u64; if args[k].1 && k < 4 { XMM[k] = args[k].0; PASSED |= 1 << k } }
    CALLER(target, &words)
}
/// The call being made is a jump: the callee stands on the caller's own entry stack.
extern "C" { #[link_name = "hots_rt_tail"] pub static mut TAIL: bool; }
#[inline(always)] pub unsafe fn enter_tail<const N: usize>(entry: u64, target: Target, args: [Passed; N]) -> u64 {
    let sp = SP;
    SP = entry;
    TAIL = true;
    let result = enter(target, args);
    SP = sp;
    result
}
/// With `--cfg direct` (the player and the client, shards.py) a call by RVA goes to a symbol of that number, `hots_0x1611e10`, and not through
/// CALLER with a look into the table: play/direct.rs has them all.
pub type Entered = unsafe extern "C" fn(*const u64, usize) -> u64;
#[inline(always)] pub unsafe fn enter_at<const N: usize>(to: Entered, args: [Passed; N]) -> u64 {
    PASSED = 0;
    let mut words = [0u64; N];
    for k in 0..N { words[k] = args[k].0 as u64; if args[k].1 && k < 4 { XMM[k] = args[k].0; PASSED |= 1 << k } }
    to(words.as_ptr(), N)
}
#[inline(always)] pub unsafe fn enter_tail_at<const N: usize>(entry: u64, to: Entered, args: [Passed; N]) -> u64 {
    let sp = SP;
    SP = entry;
    TAIL = true;
    let result = enter_at(to, args);
    SP = sp;
    result
}
/// With `--cfg typed` besides (PLAY_TYPED=1, shards.py) such a call hands its arguments over in registers, to a symbol of the number and of how many
/// there are, `hots3_0x1611e10`; for the ports called most that one goes straight into the port (play/typed.rs), without a list in memory and a pointer.
macro_rules! by_registers { ($($enter:ident $n:literal ($($k:tt)*);)*) => { $(
    #[inline(always)] pub unsafe fn $enter(to: unsafe extern "C" fn($(by_registers!(@ $k u64)),*) -> u64, args: [Passed; $n]) -> u64 {
        PASSED = 0;
        for k in 0..$n { if args[k].1 && k < 4 { XMM[k] = args[k].0; PASSED |= 1 << k } }
        to($(args[$k].0 as u64),*)
    }
)* }; (@ $k:tt $t:ty) => { $t } }
by_registers! { enter_0 0 (); enter_1 1 (0); enter_2 2 (0 1); enter_3 3 (0 1 2); enter_4 4 (0 1 2 3); enter_5 5 (0 1 2 3 4); enter_6 6 (0 1 2 3 4 5); enter_7 7 (0 1 2 3 4 5 6); enter_8 8 (0 1 2 3 4 5 6 7); }
#[macro_export] macro_rules! typed {
    ($r:literal;) => { $crate::rt::enter_0($crate::typed!(@ "hots0_" $r ()), []) };
    ($r:literal; $a:expr) => { $crate::rt::enter_1($crate::typed!(@ "hots1_" $r (u64)), [$crate::rt::pass($a)]) };
    ($r:literal; $a:expr, $b:expr) => { $crate::rt::enter_2($crate::typed!(@ "hots2_" $r (u64, u64)), [$crate::rt::pass($a), $crate::rt::pass($b)]) };
    ($r:literal; $a:expr, $b:expr, $c:expr) => { $crate::rt::enter_3($crate::typed!(@ "hots3_" $r (u64, u64, u64)), [$crate::rt::pass($a), $crate::rt::pass($b), $crate::rt::pass($c)]) };
    ($r:literal; $a:expr, $b:expr, $c:expr, $d:expr) => { $crate::rt::enter_4($crate::typed!(@ "hots4_" $r (u64, u64, u64, u64)), [$crate::rt::pass($a), $crate::rt::pass($b), $crate::rt::pass($c), $crate::rt::pass($d)]) };
    ($r:literal; $a:expr, $b:expr, $c:expr, $d:expr, $e:expr) => { $crate::rt::enter_5($crate::typed!(@ "hots5_" $r (u64, u64, u64, u64, u64)), [$crate::rt::pass($a), $crate::rt::pass($b), $crate::rt::pass($c), $crate::rt::pass($d), $crate::rt::pass($e)]) };
    ($r:literal; $a:expr, $b:expr, $c:expr, $d:expr, $e:expr, $f:expr) => { $crate::rt::enter_6($crate::typed!(@ "hots6_" $r (u64, u64, u64, u64, u64, u64)), [$crate::rt::pass($a), $crate::rt::pass($b), $crate::rt::pass($c), $crate::rt::pass($d), $crate::rt::pass($e), $crate::rt::pass($f)]) };
    ($r:literal; $a:expr, $b:expr, $c:expr, $d:expr, $e:expr, $f:expr, $g:expr) => { $crate::rt::enter_7($crate::typed!(@ "hots7_" $r (u64, u64, u64, u64, u64, u64, u64)), [$crate::rt::pass($a), $crate::rt::pass($b), $crate::rt::pass($c), $crate::rt::pass($d), $crate::rt::pass($e), $crate::rt::pass($f), $crate::rt::pass($g)]) };
    ($r:literal; $a:expr, $b:expr, $c:expr, $d:expr, $e:expr, $f:expr, $g:expr, $h:expr) => { $crate::rt::enter_8($crate::typed!(@ "hots8_" $r (u64, u64, u64, u64, u64, u64, u64, u64)), [$crate::rt::pass($a), $crate::rt::pass($b), $crate::rt::pass($c), $crate::rt::pass($d), $crate::rt::pass($e), $crate::rt::pass($f), $crate::rt::pass($g), $crate::rt::pass($h)]) };
    ($r:literal; $($a:expr),*) => { $crate::rt::enter_at($crate::numbered!($r), [$($crate::rt::pass($a)),*]) };
    (@ $n:literal $r:literal ($($t:ty),*)) => {{ extern "C" { #[link_name = concat!($n, stringify!($r))] fn to($(_: $t),*) -> u64; } to }};
}
macro_rules! words { ($($t:ty)*) => { $( impl Word for $t {
    #[inline(always)] fn word(self) -> u64 { self as u64 }
    #[inline(always)] fn of(v: u64) -> $t { v as $t }
    const BITS: u32 = <$t>::BITS;
} )* } }
words!(u8 u16 u32 u64 i8 i16 i32 i64);
impl Word for bool { fn word(self) -> u64 { self as u64 } fn of(v: u64) -> bool { v as u8 != 0 } const BITS: u32 = 8; }
impl Word for () { fn word(self) -> u64 { 0 } fn of(_: u64) {} const BITS: u32 = 0; }

/// (The arm with a type comes second: what fails to parse as a type would end the build, not go on to the next arm.)
/// `call!(0xaab460, unit, out, sum, 0u32)`: a direct call by RVA; `-> i32` in front of the list is written `call!(i32; 0x..., ...)`.
#[cfg(typed)] #[macro_export] macro_rules! call {
    ($rva:literal $(, $a:expr)* $(,)?) => { $crate::typed!($rva; $($a),*) };
    ($rva:expr $(, $a:expr)* $(,)?) => { $crate::rt::enter($crate::rt::Target::Rva($rva), [$($crate::rt::pass($a)),*]) };
    ($t:ty; $rva:literal $(, $a:expr)* $(,)?) => { <$t as $crate::rt::Word>::result($crate::typed!($rva; $($a),*)) };
    ($t:ty; $rva:expr $(, $a:expr)* $(,)?) => { <$t as $crate::rt::Word>::result($crate::rt::enter($crate::rt::Target::Rva($rva), [$($crate::rt::pass($a)),*])) };
}
#[cfg(all(direct, not(typed)))] #[macro_export] macro_rules! call {
    ($rva:literal $(, $a:expr)* $(,)?) => { $crate::rt::enter_at($crate::numbered!($rva), [$($crate::rt::pass($a)),*]) };
    ($rva:expr $(, $a:expr)* $(,)?) => { $crate::rt::enter($crate::rt::Target::Rva($rva), [$($crate::rt::pass($a)),*]) };
    ($t:ty; $rva:literal $(, $a:expr)* $(,)?) => { <$t as $crate::rt::Word>::result($crate::rt::enter_at($crate::numbered!($rva), [$($crate::rt::pass($a)),*])) };
    ($t:ty; $rva:expr $(, $a:expr)* $(,)?) => { <$t as $crate::rt::Word>::result($crate::rt::enter($crate::rt::Target::Rva($rva), [$($crate::rt::pass($a)),*])) };
}
/// The symbol a call by this RVA goes to.
#[macro_export] macro_rules! numbered { ($rva:literal) => {{ extern "C" { #[link_name = concat!("hots_", stringify!($rva))] fn to(args: *const u64, n: usize) -> u64; } to }} }
#[cfg(not(direct))] #[macro_export] macro_rules! call {
    ($rva:expr $(, $a:expr)* $(,)?) => { $crate::rt::enter($crate::rt::Target::Rva($rva), [$($crate::rt::pass($a)),*]) };
    ($t:ty; $rva:expr $(, $a:expr)* $(,)?) => { <$t as $crate::rt::Word>::result($crate::rt::enter($crate::rt::Target::Rva($rva), [$($crate::rt::pass($a)),*])) };
}
/// A call through a pointer: `callp!(r64(r64(object) + 0x48), object, x)`.
#[macro_export] macro_rules! callp {
    ($p:expr $(, $a:expr)* $(,)?) => { $crate::rt::enter($crate::rt::Target::Address($p), [$($crate::rt::pass($a)),*]) };
    ($t:ty; $p:expr $(, $a:expr)* $(,)?) => { <$t as $crate::rt::Word>::result($crate::rt::enter($crate::rt::Target::Address($p), [$($crate::rt::pass($a)),*])) };
}

/// `tail!(fr.at(0); 0x18d08f0, a, b, c, d)`, `tail!(fr.at(0); *pointer, a)`: the original's `jmp` to another function. The callee
/// gets the caller's entry stack as it is, so stack arguments (known or not) and the shadow space stay where they are; no
/// frame lies between. Without a frame the first operand is `SP`.
#[cfg(direct)] #[macro_export] macro_rules! tail {
    ($entry:expr; * $p:expr $(, $a:expr)* $(,)?) => { $crate::rt::enter_tail($entry, $crate::rt::Target::Address($p), [$($crate::rt::pass($a)),*]) };
    ($entry:expr; $rva:literal $(, $a:expr)* $(,)?) => { $crate::rt::enter_tail_at($entry, $crate::numbered!($rva), [$($crate::rt::pass($a)),*]) };
    ($entry:expr; $rva:expr $(, $a:expr)* $(,)?) => { $crate::rt::enter_tail($entry, $crate::rt::Target::Rva($rva), [$($crate::rt::pass($a)),*]) };
}
#[cfg(not(direct))] #[macro_export] macro_rules! tail {
    ($entry:expr; * $p:expr $(, $a:expr)* $(,)?) => { $crate::rt::enter_tail($entry, $crate::rt::Target::Address($p), [$($crate::rt::pass($a)),*]) };
    ($entry:expr; $rva:expr $(, $a:expr)* $(,)?) => { $crate::rt::enter_tail($entry, $crate::rt::Target::Rva($rva), [$($crate::rt::pass($a)),*]) };
}

/// One ported function: its RVA, name, argument widths in bits, result width, and the body behind a uniform entry.
pub struct Port { pub rva: u32, pub name: &'static str, pub args: &'static [u32], pub result: u32, pub floats: u32, pub float_result: bool, pub run: unsafe fn(&[u64]) -> u64 }

#[macro_export] macro_rules! port {
    ($rva:expr, $name:ident ( $($a:ident : $t:ty),* $(,)? ) $body:block) => { $crate::port!($rva, $name($($a: $t),*) -> () $body); };
    ($rva:expr, $name:ident ( $($a:ident : $t:ty),* $(,)? ) -> $r:ty $body:block) => {
        #[allow(unused, non_snake_case, clippy::all)] pub unsafe fn $name($($a: $t),*) -> $r $body
        #[allow(non_upper_case_globals)] pub mod $name {
            // no `use super::*`: rustc would list all names of the file once more for each port; signatures are of primitive types
            #[allow(unused)] unsafe fn run(args: &[u64]) -> u64 {
                let mut k = 0; $( let $a = <$t as $crate::rt::Word>::parameter(args, k); k += 1; )*
                let result = super::$name($($a),*);
                if <$r as $crate::rt::Word>::FLOAT { $crate::rt::XMM[0] = $crate::rt::Word::wide(result) }
                $crate::rt::Word::word(result)
            }
            /// Whether it has an answer in rax, and the function itself for a call by registers.
            pub const ANSWERS: bool = <$r as $crate::rt::Word>::BITS > 0 && !<$r as $crate::rt::Word>::FLOAT;
            #[allow(unused)] #[inline(always)] pub unsafe fn go<const N: usize>(args: &[u64; N], entry: u64) -> u64 {
                let mut k = 0; $( let $a = <$t as $crate::rt::Word>::given(args, k, entry); k += 1; )*
                let result = super::$name($($a),*);
                if <$r as $crate::rt::Word>::FLOAT { $crate::rt::XMM[0] = $crate::rt::Word::wide(result) }
                $crate::rt::Word::word(result)
            }
            pub static PORT: $crate::rt::Port = $crate::rt::Port { rva: $rva, name: stringify!($name), args: &[$(<$t as $crate::rt::Word>::BITS),*],
                result: <$r as $crate::rt::Word>::BITS, float_result: <$r as $crate::rt::Word>::FLOAT,
                floats: { let (mut m, mut k) = (0, 0); $( if <$t as $crate::rt::Word>::FLOAT { m |= 1u32 << k } k += 1; )* let _ = k; m }, run };
        }
    };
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
