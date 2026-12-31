//! Takes a `.stormmap` apart and writes it again with our archive writer; single members may be put in their places from files, or taken out to
//! files. A trial of the writer on a map of the installed game: what comes out is for this computer only.
use hots_formats::mpq_write::{archive, Member};
use hots_game_data::StormMapStorage;
use std::{error::Error, fs};

const USAGE: &str = "stormmap-rewrite MAP OUT|- [--put MEMBER FILE]... [--add MEMBER FILE]... [--take MEMBER FILE]... [--drop MEMBER]...";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, rest @ ..] = &args[..] else { return Err(USAGE.into()) };
    let read = StormMapStorage::open(input)?;
    let (mut put, mut add, mut drop, mut rest) = (Vec::new(), Vec::new(), Vec::new(), rest.iter());
    while let Some(what) = rest.next() {
        let name = rest.next().ok_or(USAGE)?;
        match what.as_str() {
            "--put" => put.push((name, fs::read(rest.next().ok_or(USAGE)?)?)),
            "--add" => add.push(Member { name: name.clone(), bytes: fs::read(rest.next().ok_or(USAGE)?)? }),
            "--take" => fs::write(rest.next().ok_or(USAGE)?, read.read_member(name)?.bytes())?,
            "--drop" => drop.push(name),
            _ => return Err(USAGE.into()),
        }
    }
    if output == "-" { return Ok(()) }

    let list = read.read_member("(listfile)")?;
    let mut members = Vec::new();
    for name in std::str::from_utf8(list.bytes())?.lines().filter(|n| !n.is_empty()) {
        if drop.iter().any(|d| d.eq_ignore_ascii_case(name)) { continue }
        let bytes = match put.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
            Some((_, bytes)) => bytes.clone(),
            None => read.read_member(name)?.bytes().to_vec(),
        };
        members.push(Member { name: name.into(), bytes });
    }
    if let Some((name, _)) = put.iter().find(|(n, _)| !members.iter().any(|m| m.name.eq_ignore_ascii_case(n))) {
        return Err(format!("the map has no {name}").into());
    }
    members.retain(|m| !add.iter().any(|new| new.name.eq_ignore_ascii_case(&m.name)));
    members.extend(add);
    fs::write(output, archive(&[], &members))?;

    let written = StormMapStorage::open(output)?;
    for m in &members {
        if written.read_member(&m.name)?.bytes() != &m.bytes[..] { return Err(format!("{} does not read as it was written", m.name).into()) }
    }
    println!("{} members, {} put in, {} dropped, {} bytes of {}", members.len(), put.len(), drop.len(), fs::metadata(output)?.len(), fs::metadata(input)?.len());
    Ok(())
}
