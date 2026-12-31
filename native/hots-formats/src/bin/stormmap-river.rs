//! Writes the river map (`hots_formats::arena_river`): `stormmap-river OUT [--zoo LIST] [--numbers A,B]`. With LIST, rows of the models it names on flat
//! ground instead: a line each, the name, how many files it has, the size.
use hots_formats::arena_river::{members, River};
use hots_formats::mpq_write::archive;
use std::{error::Error, fs};

fn main() -> Result<(), Box<dyn Error>> {
    const USAGE: &str = "stormmap-river OUT [--zoo LIST] [--numbers A,B]";
    let mut args = std::env::args().skip(1);
    let output = args.next().filter(|a| !a.starts_with('-')).ok_or(USAGE)?;
    let mut river = River::default();
    while let Some(arg) = args.next() {
        let value = args.next().ok_or(USAGE)?;
        match arg.as_str() {
            "--zoo" => {
                for line in fs::read_to_string(value)?.lines().filter(|l| !l.trim().is_empty()) {
                    let mut words = line.split_whitespace();
                    let mut word = || words.next().ok_or(USAGE);
                    river.zoo.push((word()?.to_owned(), word()?.parse()?, word()?.parse()?));
                }
            }
            "--numbers" => {
                let (a, b) = value.split_once(',').ok_or(USAGE)?;
                river.numbers = [a.parse()?, b.parse()?];
            }
            _ => return Err(USAGE.into()),
        }
    }
    let all = members(&river);
    let count = all.len();
    let bytes = archive(&[], &all);
    fs::write(&output, &bytes)?;
    println!("{count} members, {} bytes", bytes.len());
    Ok(())
}
