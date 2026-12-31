//! Calls by RVA without a look into the table (`--cfg direct`, rt.rs `numbered!`): every number a port calls is a symbol, `hots_0x1611e10`.
//!
//! The start makes 770 million calls, 98 of 100 to a thousand functions (PLAY_COUNTS). The functions of hot.txt have an entry of their own here
//! with what the call needs of the port in a place known when the program is linked; all others are eleven bytes that hand their number to `call`
//! (shards.py writes both lists). Which port stands behind a number is still decided when the player starts (`mod.rs`, `put`): what is replaced
//! there is replaced here too.
use super::*;

/// How many entries of their own there may be.
pub const PLACES: usize = 8192;
static mut OWN: [Ready; PLACES] = [Ready { rva: 0, args: 0, answers: false, run: None }; PLACES];

/// Every entry gets the port the table has for its number; with PLAY_WATCH and the like none does, and every call goes the way that looks at it.
pub unsafe fn fill(numbers: &[u32]) {
    for (k, rva) in numbers.iter().enumerate() {
        let mut i = slot(*rva);
        while READY[i].rva != *rva && READY[i].rva != 0 { i = (i + 1) & (SLOTS - 1) }
        OWN[k] = if LOOKED_AT || READY[i].rva == 0 || *rva == 0x1a21ef0 { Ready { rva: *rva, args: 0, answers: false, run: None } } else { READY[i] };
    }
}
#[inline(always)]
pub unsafe fn own<const K: usize>(rva: u32, args: *const u64, n: usize) -> u64 {
    let port = *std::ptr::addr_of!(OWN[K]);
    let args = std::slice::from_raw_parts(args, n);
    match port.run { Some(run) => straight(rva, port, run, args), None => call(Target::Rva(rva), args) }
}
/// The eleven bytes of all the others lead here.
#[no_mangle]
unsafe extern "C" fn hots_by_number(args: *const u64, n: usize, rva: u32) -> u64 { call(Target::Rva(rva), std::slice::from_raw_parts(args, n)) }

/// The list of hot.txt as shards.py writes it out: place and number.
#[macro_export]
macro_rules! hots_own { ($($k:literal $rva:literal)*) => {
    pub static HOTS_OWN: &[u32] = &[$($rva),*];
    $( const _: () = { #[export_name = concat!("hots_", stringify!($rva))] unsafe extern "C" fn own(args: *const u64, n: usize) -> u64 { play::direct::own::<$k>($rva, args, n) } }; )*
} }
