//! Writes our own test arena (`hots_formats::arena`) as a `.stormmap`.
use hots_formats::{arena, mpq_write::archive};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().ok_or("stormmap-arena OUT [--samples] [--numbers A,B] [--without MEMBER]...")?;
    let mut arena = arena::Arena { samples: args.iter().any(|a| a == "--samples"), ..Default::default() };
    if let Some(k) = args.iter().position(|a| a == "--numbers") {
        let (a, b) = args[k + 1].split_once(',').ok_or("two numbers")?;
        arena.numbers = [a.parse()?, b.parse()?];
    }
    let without: Vec<&String> = args.iter().enumerate().filter(|(k, _)| *k > 0 && args[k - 1] == "--without").map(|(_, a)| a).collect();
    let mut members = arena::members(&arena);
    members.retain(|m| !without.iter().any(|w| w.eq_ignore_ascii_case(&m.name)));
    std::fs::write(out, archive(&[], &members))?;
    println!("{} members, {} bytes", members.len(), std::fs::metadata(out)?.len());
    Ok(())
}
