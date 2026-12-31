//! The match alone, for the analysis (native/replay-analytics): PLAY_BARE=1. Two thirds of what a loop takes is the picture of the match, and
//! there nobody looks at it: the actors (models, their clips, effects), moved along after every loop for OUT.hsim.show, and the messages by which
//! the simulation tells them what happened. Here neither is done and no .show is written.
//!
//! Nothing of the simulation reads what these functions answer (the lists below name only those); that it goes on the same is seen by the streams
//! being the same to the byte, and at every run by the checksums the replay itself has (0x132cc20 compares the parts of
//! the simulation with them, a word that differs sets the frame object's +0x79): a match that comes apart ends with `APART`, and who asked for it
//! lets it be played whole.
use super::*;

pub const APART: i32 = 5;
/// The ways into the actors.
const LEFT_ALONE: [u32; 12] = [
    0x1a81160, // from the loop 0x983100: the actors go on
    0x1a80f60, 0x1ac1ca0, // the same loop: those that are over go
    0x1aba6d0, // a message to all of a scope (141 places)
    0x1ab8840, 0x1ab8800, 0x1ab8430, 0x1abbad0, 0x1abe6d0, 0x1abe8c0, 0x1abd490, // of an effect, a behavior, a unit
    0x1ab6ae0, // the scope an effect gets for its actors (0x9b2bb0): nobody clears them away here, and after 12 to 14 minutes of a match no place was left
];
pub fn on() -> bool { static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *ON.get_or_init(|| std::env::var_os("PLAY_BARE").is_some_and(|v| !v.is_empty())) }
/// For the table of ports; PLAY_BARE=RVA,...: these in place of the list.
pub fn left_alone() -> Vec<u32> {
    let named = std::env::var("PLAY_BARE").unwrap_or_default();
    if named == "1" { LEFT_ALONE.to_vec() } else { named.split(',').filter_map(|x| u32::from_str_radix(x, 16).ok()).filter(|r| *r > 1).collect() }
}
