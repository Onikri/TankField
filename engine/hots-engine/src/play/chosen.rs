//! Whom a player has selected when the script says so: Abathur's symbiote, a vehicle, a Viking, and the hero again afterwards. For a player with
//! a person behind him UnitSelect, UnitGroupSelect and UnitClearSelection (0x20555c0, 0x2052db0, 0x204d100) only tell the interface of that
//! person's computer (0x75ceb0: these too, 0x75f370: these no more); his client reports the new selection, and the record has the report
//! (0x3001c). Who is led from here has no such client, so what the interface is told goes into his selection at once.
use super::{live, tactics};
use crate::rt::*;

const FOR_THE_INTERFACE: [u32; 5] = [0x75ceb0, 0x75f370, 0x20555c0, 0x2052db0, 0x204d100];
static mut MADE: [Option<&'static Port>; 5] = [None; 5];
static mut BY_THE_SCRIPT: bool = false;

pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let k = FOR_THE_INTERFACE.iter().position(|rva| *rva == p.rva)?;
    MADE[k] = Some(p);
    let run = [told::<0>, told::<1>, says::<2>, says::<3>, says::<4>][k] as unsafe fn(&[u64]) -> u64;
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
unsafe fn says<const K: usize>(args: &[u64]) -> u64 {
    let before = std::mem::replace(&mut BY_THE_SCRIPT, true);
    let r = (MADE[K].unwrap().run)(args);
    BY_THE_SCRIPT = before;
    r
}
/// &tags, how many, &flags, player
unsafe fn told<const K: usize>(args: &[u64]) -> u64 {
    let player = args[3] as u8;
    if BY_THE_SCRIPT && !live::is_heard(player) {
        for k in 0..args[1] as u32 as u64 { tactics::choose(player, r32(args[0] + 4 * k), K == 0) }
    }
    (MADE[K].unwrap().run)(args)
}
