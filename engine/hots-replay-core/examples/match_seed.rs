//! Match seed of the engine for a lobby random seed and a number of drawing slots, and the state every
//! synchronized stream gets from it (`acc packed`), to compare with the streams in a dumped image.
//!
//!   cargo run -p hots-replay-core --example match_seed -- <HeroesOfTheStorm_x64.exe> <lobby m_randomSeed> <drawing slots>
use hots_replay_core::random::{match_seed, EngineRandom, LobbySlotRace, RandomTable, TABLE_RVA_98785};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&args[0]).expect("executable");
    let table = RandomTable::from_executable(&bytes, TABLE_RVA_98785).expect("table");
    let seed: u32 = args[1].parse().expect("seed");
    let drawing: usize = args[2].parse().expect("slots");
    let slots = vec![LobbySlotRace { control: 2, race_pref: None }; drawing];
    let match_seed = match_seed(&table, seed, &slots);
    let stream = EngineRandom::seeded(match_seed);
    println!("{} {:08x} {:08x}", match_seed, stream.acc, stream.packed);
}
