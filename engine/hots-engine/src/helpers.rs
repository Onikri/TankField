//! Meanings of the integer and float helpers the decompiler writes into its pseudocode (`__x86_*`, `__rotate_*` ...),
//! each as the machine instruction defines it. Used by the converted functions in `auto/`.
#![allow(non_snake_case, clippy::all)]
use core::arch::asm;
use core::arch::x86_64::*;
use core::mem::transmute;

// ---- flags: the EFLAGS bits the conditions read ----
pub const CF: u32 = 1;
pub const PF: u32 = 4;
pub const ZF: u32 = 0x40;
pub const SF: u32 = 0x80;
pub const OF: u32 = 0x800;

#[inline(always)] pub fn cond_o(f: u32) -> bool { f & OF != 0 }
#[inline(always)] pub fn cond_no(f: u32) -> bool { f & OF == 0 }
#[inline(always)] pub fn cond_b(f: u32) -> bool { f & CF != 0 }
#[inline(always)] pub fn cond_ae(f: u32) -> bool { f & CF == 0 }
#[inline(always)] pub fn cond_e(f: u32) -> bool { f & ZF != 0 }
#[inline(always)] pub fn cond_ne(f: u32) -> bool { f & ZF == 0 }
#[inline(always)] pub fn cond_be(f: u32) -> bool { f & (CF | ZF) != 0 }
#[inline(always)] pub fn cond_a(f: u32) -> bool { f & (CF | ZF) == 0 }
#[inline(always)] pub fn cond_s(f: u32) -> bool { f & SF != 0 }
#[inline(always)] pub fn cond_ns(f: u32) -> bool { f & SF == 0 }
#[inline(always)] pub fn cond_p(f: u32) -> bool { f & PF != 0 }
#[inline(always)] pub fn cond_np(f: u32) -> bool { f & PF == 0 }
#[inline(always)] pub fn cond_l(f: u32) -> bool { (f & SF != 0) != (f & OF != 0) }
#[inline(always)] pub fn cond_ge(f: u32) -> bool { !cond_l(f) }
#[inline(always)] pub fn cond_le(f: u32) -> bool { f & ZF != 0 || cond_l(f) }
#[inline(always)] pub fn cond_g(f: u32) -> bool { !cond_le(f) }

#[inline(always)] fn result_flags(r: u64, bits: u32) -> u32 {
    let r = r & (u64::MAX >> (64 - bits));
    (if r == 0 { ZF } else { 0 }) | (if (r >> (bits - 1)) & 1 != 0 { SF } else { 0 }) | (if (r as u8).count_ones() % 2 == 0 { PF } else { 0 })
}
macro_rules! flag_ops { ($($bits:literal $t:ty, $and:ident $or:ident $xor:ident $sub:ident $add:ident $sbb:ident);*) => { $(
    #[inline(always)] pub fn $and(a: $t, b: $t) -> u32 { result_flags((a & b) as u64, $bits) }
    #[inline(always)] pub fn $or(a: $t, b: $t) -> u32 { result_flags((a | b) as u64, $bits) }
    #[inline(always)] pub fn $xor(a: $t, b: $t) -> u32 { result_flags((a ^ b) as u64, $bits) }
    #[inline(always)] pub fn $sub(a: $t, b: $t) -> u32 {
        let r = a.wrapping_sub(b);
        result_flags(r as u64, $bits) | (if a < b { CF } else { 0 }) | (if ((a ^ b) & (a ^ r)) >> ($bits - 1) != 0 { OF } else { 0 })
    }
    #[inline(always)] pub fn $add(a: $t, b: $t) -> u32 {
        let r = a.wrapping_add(b);
        result_flags(r as u64, $bits) | (if r < a { CF } else { 0 }) | (if (!(a ^ b) & (a ^ r)) >> ($bits - 1) != 0 { OF } else { 0 })
    }
    #[inline(always)] pub fn $sbb(a: $t, b: $t, flags: u32) -> u32 {
        let c = (flags & CF) as $t;
        let r = a.wrapping_sub(b).wrapping_sub(c);
        let borrow = (a as u128) < (b as u128) + (c as u128);
        result_flags(r as u64, $bits) | (if borrow { CF } else { 0 }) | (if ((a ^ b) & (a ^ r)) >> ($bits - 1) != 0 { OF } else { 0 })
    }
)* } }
flag_ops!(8 u8, and8 or8 xor8 sub8 add8 sbb8; 16 u16, and16 or16 xor16 sub16 add16 sbb16;
          32 u32, and32 or32 xor32 sub32 add32 sbb32; 64 u64, and64 or64 xor64 sub64 add64 sbb64);
#[inline(always)] pub fn carry_set(f: u32) -> u32 { f | CF }
#[inline(always)] pub fn carry_reset(f: u32) -> u32 { f & !CF }

// ---- shifts, rotates, scans (the count is masked as the instruction masks it) ----
#[inline(always)] pub fn shl8(v: u8, n: u8) -> u8 { ((v as u32) << (n & 31)) as u8 }
#[inline(always)] pub fn shl16(v: u16, n: u16) -> u16 { ((v as u32) << (n & 31)) as u16 }
#[inline(always)] pub fn shr8(v: u8, n: u8) -> u8 { ((v as u32) >> (n & 31)) as u8 }
#[inline(always)] pub fn shr16(v: u16, n: u16) -> u16 { ((v as u32) >> (n & 31)) as u16 }
#[inline(always)] pub fn sar32(v: u32, n: u32) -> u32 { ((v as i32) >> (n & 31)) as u32 }
/// `bsf`/`bsr`. For a zero source the instruction leaves its destination as it was, which the pseudocode does not say;
/// 0 is returned (the engine's code tests the source before it uses the index).
#[inline(always)] pub fn bsf32(v: u32) -> u32 { if v == 0 { 0 } else { v.trailing_zeros() } }
#[inline(always)] pub fn bsr32(v: u32) -> u32 { if v == 0 { 0 } else { 31 - v.leading_zeros() } }
#[inline(always)] pub fn bsf64(v: u64) -> u64 { if v == 0 { 0 } else { v.trailing_zeros() as u64 } }
#[inline(always)] pub fn bsr64(v: u64) -> u64 { if v == 0 { 0 } else { 63 - v.leading_zeros() as u64 } }

// ---- multiply and divide ----
/// `mul r64`: (low, high, flags). CF and OF say whether the high half is not zero; the other flags are undefined.
#[inline(always)] pub fn mul64(a: u64, b: u64) -> (u64, u64, u32) {
    let r = (a as u128) * (b as u128);
    let h = (r >> 64) as u64;
    (r as u64, h, if h != 0 { CF | OF } else { 0 })
}
#[inline(always)] pub fn mul32(a: u32, b: u32) -> (u32, u32, u32) {
    let r = (a as u64) * (b as u64);
    let h = (r >> 32) as u32;
    (r as u32, h, if h != 0 { CF | OF } else { 0 })
}
/// `div`/`idiv`: (quotient, remainder) of hi:lo; where the processor raises #DE this panics.
#[inline(always)] pub fn div32(hi: u32, lo: u32, d: u32) -> (u32, u32) {
    let n = ((hi as u64) << 32) | lo as u64;
    let q = n / d as u64;
    assert!(q <= u32::MAX as u64, "divide error");
    (q as u32, (n % d as u64) as u32)
}
#[inline(always)] pub fn div64(hi: u64, lo: u64, d: u64) -> (u64, u64) {
    let n = ((hi as u128) << 64) | lo as u128;
    let q = n / d as u128;
    assert!(q <= u64::MAX as u128, "divide error");
    (q as u64, (n % d as u128) as u64)
}
#[inline(always)] pub fn idiv32(hi: u32, lo: u32, d: u32) -> (u32, u32) {
    let n = (((hi as u64) << 32) | lo as u64) as i64;
    let d = d as i32 as i64;
    let q = n.checked_div(d).expect("divide error");
    assert!(q >= i32::MIN as i64 && q <= i32::MAX as i64, "divide error");
    (q as u32, n.wrapping_rem(d) as u32)
}
#[inline(always)] pub fn idiv64(hi: u64, lo: u64, d: u64) -> (u64, u64) {
    let n = (((hi as u128) << 64) | lo as u128) as i128;
    let d = d as i64 as i128;
    let q = n.checked_div(d).expect("divide error");
    assert!(q >= i64::MIN as i128 && q <= i64::MAX as i128, "divide error");
    (q as u64, n.wrapping_rem(d) as u64)
}

// ---- string instructions; the direction flag is clear by the calling convention ----
#[inline(always)] pub unsafe fn stos<T: Copy>(dst: u64, value: T, count: u64) {
    let s = core::mem::size_of::<T>() as u64;
    let mut k = 0;
    while k < count { (dst.wrapping_add(k.wrapping_mul(s)) as *mut T).write_unaligned(value); k += 1; }
}
#[inline(always)] pub unsafe fn movs<T: Copy>(dst: u64, src: u64, count: u64) {
    let s = core::mem::size_of::<T>() as u64;
    let mut k = 0;
    while k < count {
        let v = (src.wrapping_add(k.wrapping_mul(s)) as *const T).read_unaligned();
        (dst.wrapping_add(k.wrapping_mul(s)) as *mut T).write_unaligned(v);
        k += 1;
    }
}

// ---- 128-bit integer lanes ----
#[inline(always)] pub fn insert32_at0(a: u128, v: u32) -> u128 { (a & !0xffff_ffffu128) | v as u128 }
#[inline(always)] pub fn insert64_at0(a: u128, v: u64) -> u128 { (a & !0xffff_ffff_ffff_ffffu128) | v as u128 }
#[inline(always)] pub fn insert64_at64(a: u128, v: u64) -> u128 { (a & 0xffff_ffff_ffff_ffffu128) | ((v as u128) << 64) }
#[inline(always)] pub fn add64x2(a: u128, b: u128) -> u128 {
    ((a as u64).wrapping_add(b as u64) as u128) | ((((a >> 64) as u64).wrapping_add((b >> 64) as u64) as u128) << 64)
}
#[inline(always)] pub fn sub64x2(a: u128, b: u128) -> u128 {
    ((a as u64).wrapping_sub(b as u64) as u128) | ((((a >> 64) as u64).wrapping_sub((b >> 64) as u64) as u128) << 64)
}
#[inline(always)] pub fn add32x4(a: u128, b: u128) -> u128 {
    let mut r = 0u128; let mut k = 0;
    while k < 128 { r |= (((a >> k) as u32).wrapping_add((b >> k) as u32) as u128) << k; k += 32; }
    r
}
#[inline(always)] pub fn sub32x4(a: u128, b: u128) -> u128 {
    let mut r = 0u128; let mut k = 0;
    while k < 128 { r |= (((a >> k) as u32).wrapping_sub((b >> k) as u32) as u128) << k; k += 32; }
    r
}

// ---- SSE: the instruction itself, so NaN payloads, the default NaN and MXCSR behave as in the original ----
#[inline(always)] fn x(v: u128) -> __m128 { unsafe { transmute(v) } }
#[inline(always)] fn u(v: __m128) -> u128 { unsafe { transmute(v) } }
macro_rules! sse { ($($name:ident $ins:literal $src:ty),*) => { $(
    /// dest (upper lanes kept), source
    #[inline(always)] pub fn $name(a: u128, b: $src) -> u128 {
        let mut d = x(a);
        unsafe { asm!(concat!($ins, " {d}, {s}"), d = inout(xmm_reg) d, s = in(xmm_reg) x(b as u128), options(pure, nomem, nostack)) }
        u(d)
    }
)* } }
sse!(addss "addss" u32, subss "subss" u32, mulss "mulss" u32, divss "divss" u32, minss "minss" u32, maxss "maxss" u32,
     sqrtss "sqrtss" u32, addsd "addsd" u64, subsd "subsd" u64, mulsd "mulsd" u64, divsd "divsd" u64, minsd "minsd" u64,
     maxsd "maxsd" u64, sqrtsd "sqrtsd" u64, cvtss2sd "cvtss2sd" u32, cvtsd2ss "cvtsd2ss" u64);

macro_rules! compare { ($name:ident $ins:literal $src:ty) => {
    #[inline(always)] pub fn $name(a: u128, b: $src) -> u32 {
        let (z, p, c): (u8, u8, u8);
        unsafe { asm!(concat!($ins, " {a}, {b}"), "sete {z}", "setp {p}", "setb {c}", a = in(xmm_reg) x(a), b = in(xmm_reg) x(b as u128),
            z = out(reg_byte) z, p = out(reg_byte) p, c = out(reg_byte) c, options(nomem, nostack)) }
        (if z != 0 { ZF } else { 0 }) | (if p != 0 { PF } else { 0 }) | (if c != 0 { CF } else { 0 })
    }
} }
compare!(comiss "comiss" u32);
compare!(ucomiss "ucomiss" u32);
compare!(comisd "comisd" u64);
compare!(ucomisd "ucomisd" u64);

/// cvtsi2ss/sd: dest (upper lanes kept), signed source
#[inline(always)] pub fn cvtsi32ss(a: u128, v: u32) -> u128 { unsafe { u(_mm_cvtsi32_ss(x(a), v as i32)) } }
#[inline(always)] pub fn cvtsi64ss(a: u128, v: u64) -> u128 { unsafe { u(_mm_cvtsi64_ss(x(a), v as i64)) } }
#[inline(always)] pub fn cvtsi32sd(a: u128, v: u32) -> u128 { unsafe { transmute(_mm_cvtsi32_sd(transmute::<u128, __m128d>(a), v as i32)) } }
#[inline(always)] pub fn cvtsi64sd(a: u128, v: u64) -> u128 { unsafe { transmute(_mm_cvtsi64_sd(transmute::<u128, __m128d>(a), v as i64)) } }
/// cvtt*2si / cvt*2si: the "integer indefinite" value for NaN and overflow
#[inline(always)] pub fn cvttss2si32(v: u32) -> u32 { unsafe { _mm_cvttss_si32(x(v as u128)) as u32 } }
#[inline(always)] pub fn cvttss2si64(v: u32) -> u64 { unsafe { _mm_cvttss_si64(x(v as u128)) as u64 } }
#[inline(always)] pub fn cvtss2si32(v: u32) -> u32 { unsafe { _mm_cvtss_si32(x(v as u128)) as u32 } }
#[inline(always)] pub fn cvtss2si64(v: u32) -> u64 { unsafe { _mm_cvtss_si64(x(v as u128)) as u64 } }
#[inline(always)] pub fn cvttsd2si32(v: u64) -> u32 { unsafe { _mm_cvttsd_si32(transmute::<u128, __m128d>(v as u128)) as u32 } }
#[inline(always)] pub fn cvttsd2si64(v: u64) -> u64 { unsafe { _mm_cvttsd_si64(transmute::<u128, __m128d>(v as u128)) as u64 } }
/// packed conversions
#[inline(always)] pub fn cvtdq2ps(v: u128) -> u128 { unsafe { u(_mm_cvtepi32_ps(transmute::<u128, __m128i>(v))) } }
#[inline(always)] pub fn cvttps2dq(v: u128) -> u128 { unsafe { transmute(_mm_cvttps_epi32(x(v))) } }
#[inline(always)] pub fn cvtps2dq(v: u128) -> u128 { unsafe { transmute(_mm_cvtps_epi32(x(v))) } }
#[inline(always)] pub fn cvtps2pd(v: u64) -> u128 { unsafe { transmute(_mm_cvtps_pd(x(v as u128))) } }
#[inline(always)] pub fn cvtpd2ps(v: u128) -> u128 { unsafe { u(_mm_cvtpd_ps(transmute::<u128, __m128d>(v))) } }
#[inline(always)] pub fn cvtdq2pd(v: u64) -> u128 { unsafe { transmute(_mm_cvtepi32_pd(transmute::<u128, __m128i>(v as u128))) } }
#[inline(always)] pub fn cvttpd2dq(v: u128) -> u128 { unsafe { transmute(_mm_cvttpd_epi32(transmute::<u128, __m128d>(v))) } }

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
