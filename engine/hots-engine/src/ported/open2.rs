use crate::rt::*;
#[allow(unused_imports)] use crate::{call, callp, port, tail};
/// Length of the string at `text`, at most `limit`. The original looks at 32 or 16 bytes at once where the processor can.
port!(0x1a3ed90, string_length(text: u64, limit: u64) -> u64 {
    let mut n = 0u64;
    while n != limit && rd::<u8>(text.wrapping_add(n)) != 0 { n += 1; }
    return n;
});
