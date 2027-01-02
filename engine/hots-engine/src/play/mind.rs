//! Changes to the game's own think trees (AI/*.aitree) without a change to its files: a change is a piece of a tree in the engine's own words
//! (`<mod id>`, `<node>`, `<insertChild before=…>`, `<removeChild>`, `<property>`), which it reads as if it stood at the end of the hero's file, after
//! everything that file takes in. It is given for a side, and a side's heroes then think by a tree of their own name: so a changed tree plays against the
//! game's in one match, and the recorded matches keep the game's. Tools: tools/aitrain.
//!
//! PLAY_TREES="BLUE.aitree;RED.aitree", between two matches the line `trees BLUE.aitree;RED.aitree`; `-` or nothing: the game's own.
//!
//! Or whole files in place of the game's: a folder of copies (tools/aitrain/copies.py) instead of BLUE.aitree, or what copies.py packs (NAME.trees). Every file of it, a hero's or one that is
//! taken in (herobase.aitree), is read in place of the game's file of that name, for that side alone; what is not in it is the game's. `mods.aitree` in it
//! goes to the end of the hero's file, as a change does. The copies «Мастер» plays by in the client are `master.trees`: no text of the game is in it,
//! only what is to be done to the installed files (at, how much goes, what comes), and a file that is not the one it was made for stays the game's.
use crate::rt::*;
use crate::call;

/// Reads a file of a tree (path, builder), and for every `include` of it again. In it: the reader of XML (parser, text, size, last piece), and what is
/// told of a mistake (builder, text).
const FILE: u32 = 0x1d31e50;
const XML: u32 = 0x164c9c0;
const WRONG: u32 = 0x24739f0;
/// Puts the tree together of what was read; 0: it did not, and says why (compiler + 0x30).
const MADE: u32 = 0x2470e90;
/// Gives a unit a tree by its path (manager, path, unit, period); the tree of a path (all trees, path); where all trees are.
const TREE_OF: u32 = 0x1cf0320;
const BY_PATH: u32 = 0x1ce09f0;
const TREES: u64 = 0x338d728;
/// What «Мастер» thinks by besides his own rules, where nothing else is said: proven and put here by tools/aitrain.
const MASTERS: &str = include_str!("master.aitree");
/// The same for whole files: `TFTREES1`, count u32, then of each its name (length u8), the number of the game's file (`long`), how many steps u32, and
/// each step: from u32, gone u32, length u32, the bytes that come instead. One name may be there for several versions of the game.
const COPIES: &[u8] = include_bytes!("master.trees");
/// The players on that level, one bit each (hands.rs, before every loop).
pub static mut ON_IT: u32 = 0;
static mut WRITTEN: [Option<&'static Port>; 4] = [None; 4];
pub fn takes(p: &'static Port) -> Option<&'static Port> {
    let k = [FILE, XML, WRONG, MADE].iter().position(|r| *r == p.rva)?;
    unsafe { WRITTEN[k] = Some(p) }
    let run = [file as unsafe fn(&[u64]) -> u64, xml, wrong, made][k];
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}

/// A change by the number in the names of its trees: what goes to the end of a hero's file, and the files that stand in place of the game's.
struct Change { number: u32, more: String, files: Vec<(String, Copied)> }
enum Copied { Whole(Vec<u8>), Steps { of: u64, steps: Vec<(usize, usize, Vec<u8>)> } }
static mut CHANGES: Vec<Change> = Vec::new();
/// Of each side: the change its heroes think by.
static mut SIDES: Option<[Side; 2]> = None;
#[derive(Clone, Copy, PartialEq)]
enum Side { AsItIs, Games, By(u32) }
/// Names that came to nothing: said once, not tried every fourth loop.
static mut FAILED: Vec<String> = Vec::new();
/// The files being read, one in another: the change its hero thinks by, and what has come of the file so far.
static mut READING: Vec<Option<Reading>> = Vec::new();
struct Reading { number: u32, /// the hero, for the file that is his own
    hero: Option<String>, name: String, so_far: Vec<u8> }

fn number(text: &[u8]) -> u32 { text.iter().fold(0x811c_9dc5u32, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193)) }
fn long(text: &[u8]) -> u64 { text.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)) }
/// `AI/Muradin.aitree` -> `muradin.aitree`
fn plain(path: &str) -> String { path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase() }
/// The elements alone, whether it is a whole document or not.
fn inner(text: &str) -> &str {
    let inner = text.find("<tree").and_then(|a| Some(a + text[a..].find('>')? + 1)).map_or(text, |a| &text[a..]);
    inner.rfind("</tree>").map_or(inner, |b| &inner[..b])
}
/// None: nothing is changed.
unsafe fn change(text: &str, files: Vec<(String, Copied)>) -> Option<u32> {
    let more = if text.contains("<mod") { inner(text) } else { "" };
    if more.is_empty() && files.is_empty() { return None }
    let mut all = more.as_bytes().to_vec();
    for (name, copied) in &files {
        all.extend_from_slice(name.as_bytes());
        match copied { Copied::Whole(bytes) => all.extend_from_slice(bytes), Copied::Steps { of, steps } => { all.extend_from_slice(&of.to_le_bytes()); for s in steps { all.extend_from_slice(&s.0.to_le_bytes()); all.extend_from_slice(&s.2) } } }
    }
    let n = number(&all);
    let known = &mut *std::ptr::addr_of_mut!(CHANGES);
    if !known.iter().any(|c| c.number == n) { known.push(Change { number: n, more: more.to_owned(), files }) }
    Some(n)
}
fn packed(all: &[u8]) -> Option<Vec<(String, Copied)>> {
    let mut rest = all.strip_prefix(b"TFTREES1")?;
    fn some<'a>(rest: &mut &'a [u8], n: usize) -> Option<&'a [u8]> { let (a, b) = rest.split_at_checked(n)?; *rest = b; Some(a) }
    fn word(rest: &mut &[u8]) -> Option<usize> { Some(u32::from_le_bytes(some(rest, 4)?.try_into().ok()?) as usize) }
    let mut files = Vec::new();
    for _ in 0..word(&mut rest)? {
        let n = some(&mut rest, 1)?[0] as usize;
        let name = String::from_utf8(some(&mut rest, n)?.to_vec()).ok()?;
        let of = u64::from_le_bytes(some(&mut rest, 8)?.try_into().ok()?);
        let mut steps = Vec::new();
        for _ in 0..word(&mut rest)? {
            let (at, gone, n) = (word(&mut rest)?, word(&mut rest)?, word(&mut rest)?);
            steps.push((at, gone, some(&mut rest, n)?.to_vec()));
        }
        files.push((name, Copied::Steps { of, steps }));
    }
    Some(files)
}
/// The file of this name as the change has it; None: the game's.
fn copy_of(change: &Change, name: &str, games: &[u8]) -> Option<Vec<u8>> {
    let mut other = false;
    for (_, copied) in change.files.iter().filter(|f| f.0 == name) {
        match copied {
            Copied::Whole(bytes) => return Some(bytes.clone()),
            Copied::Steps { of, steps } if *of == long(games) => {
                let mut all = games.to_vec();
                for (at, gone, come) in steps.iter().rev() { all.splice(*at..*at + *gone, come.iter().copied()); }
                return Some(all)
            }
            _ => other = true,
        }
    }
    if other { eprintln!("TREES {name}: the installed game has another one than the copy was made for, it stays the game's") }
    None
}
/// Between two matches, by the engine's thread or before it starts. `-`: the game's own trees, nothing: those and what is «Мастер»'s for who is on that
/// level.
pub fn go_by(text: &str) {
    let mut sides = [Side::AsItIs; 2];
    for (side, path) in text.split(';').enumerate().take(2) {
        let path = path.trim();
        if path.is_empty() { continue }
        sides[side] = Side::Games;
        if path == "-" { continue }
        let taken = if std::path::Path::new(path).is_dir() { folder(path) } else if path.ends_with(".trees") { std::fs::read(path).map(|b| (String::new(), packed(&b).unwrap_or_default())) } else { std::fs::read_to_string(path).map(|text| (text, Vec::new())) };
        match taken {
            Ok((text, files)) => { let n = files.len(); if let Some(n8) = unsafe { change(&text, files) } { println!("TREES side {side} {n8:08x} {path}, {n} whole files"); sides[side] = Side::By(n8) } },
            Err(e) => eprintln!("TREES {path}: {e}"),
        }
    }
    unsafe { SIDES = Some(sides) }
}
fn folder(path: &str) -> std::io::Result<(String, Vec<(String, Copied)>)> {
    let (mut more, mut files) = (String::new(), Vec::new());
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name == "mods.aitree" { more = std::fs::read_to_string(entry.path())? } else if name.ends_with(".aitree") { files.push((name, Copied::Whole(std::fs::read(entry.path())?))) }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok((more, files))
}
unsafe fn change_of(player: u8) -> Option<u32> {
    if SIDES.is_none() { go_by(&std::env::var("PLAY_TREES").unwrap_or_default()) }
    match SIDES?[match player { 1..=5 => 0, 6..=10 => 1, _ => return None }] {
        Side::By(n) => Some(n),
        Side::Games => None,
        Side::AsItIs => {
            static mut OURS: Option<Option<u32>> = None;
            if OURS.is_none() { OURS = Some(change(MASTERS, packed(COPIES).unwrap_or_default())) }
            if ON_IT >> player & 1 == 1 { OURS.unwrap() } else { None }
        }
    }
}
unsafe fn text_at(at: u64) -> String { if at == 0 { String::new() } else { std::ffi::CStr::from_ptr(at as *const _).to_string_lossy().into_owned() } }

/// The entry of a unit among the instances of the trees (tree, locals, unit, period, how much of the locals runs): what 0x1cf1690 is given is a copy.
pub unsafe fn entry_of(manager: u64, tag: u32) -> Option<u64> {
    let first = r64(manager + 0x1e8);
    (0..r64(manager + 0x1f0)).map(|k| first + k * 32).find(|e| r32(e + 0x10) == tag)
}
/// Before a hero thinks (0x1cf1690: manager, unit, a copy of its entry): the tree is the one of its side.
pub unsafe fn settle(args: &[u64], independent: bool) {
    let (unit, entry) = (args[1], args[2]);
    let player = r8(unit + 0x44);
    let wanted = change_of(player);
    let name = text_at(r64(r64(entry)));
    let (plain, has) = name.split_once('~').map_or((name.as_str(), None), |(p, n)| (p, u32::from_str_radix(n, 16).ok()));
    let tag = r32(unit + 0x10);
    if has == wanted || (!independent && super::tactics::fighter(player) != Some(tag)) { return }
    let name = wanted.map_or(format!("{plain}\0"), |n| format!("{plain}~{n:08x}\0"));
    let failed = &mut *std::ptr::addr_of_mut!(FAILED);
    if failed.contains(&name) { return }
    let path = [name.as_ptr() as u64, name.len() as u64 - 1, 0x8000_0000_0000_0000 | name.len() as u64];
    let tree = call!(BY_PATH, r64(img(TREES)), path.as_ptr() as u64);
    // one that could not be put together stays among them without its code (+0x28)
    if tree == 0 || r64(tree + 0x28) == 0 || call!(TREE_OF, args[0], path.as_ptr() as u64, &tag as *const u32 as u64, r32(entry + 0x14)) as u8 == 0 {
        eprintln!("TREES {}: not taken, stays with {plain}", name.trim_end_matches('\0'));
        return failed.push(name)
    }
    let Some(own) = entry_of(args[0], tag) else { return };
    // the engine says yes and leaves the old one where both need as much room for their locals
    w64(own, tree);
    if independent { eprintln!("VIKING attached {player} {tag} {plain}") }
    w32(own + 0x18, 0);
    for k in 0..4 { w64(entry + 8 * k, r64(own + 8 * k)) }
}

unsafe fn file(args: &[u64]) -> u64 {
    let run = WRITTEN[0].unwrap().run;
    let path = text_at(args[0]);
    let reading = &mut *std::ptr::addr_of_mut!(READING);
    let Some((own, n)) = path.rsplit_once('~').and_then(|(p, n)| Some((format!("{p}\0"), u32::from_str_radix(n, 16).ok()?))) else {
        if reading.is_empty() { return run(args) }
        // taken in by a hero's file: the same change's
        let by = reading.last().unwrap().as_ref().map(|r| Reading { number: r.number, hero: None, name: plain(&path), so_far: Vec::new() });
        reading.push(by);
        let done = run(args);
        (*std::ptr::addr_of_mut!(READING)).pop();
        return done
    };
    let name = plain(own.trim_end_matches('\0'));
    reading.push(Some(Reading { number: n, hero: Some(name.trim_end_matches(".aitree").to_owned()), name, so_far: Vec::new() }));
    let mut args = args.to_vec();
    args[0] = own.as_ptr() as u64;
    let done = run(&args);
    if std::env::var_os("PLAY_WHO").is_some() { eprintln!("TREES read {path}: {}", done as u8) }
    (*std::ptr::addr_of_mut!(READING)).pop();
    done
}
/// What of a change is for this hero (the name of his file): `<hero name="muradin,thrall">…</hero>` is for them alone, and with `alone="1"` in place of all
/// that is said for everybody. tools/aitrain/trees.py does the same.
fn for_hero(change: &str, hero: &str) -> String {
    let (mut all, mut own, mut alone, mut rest) = (String::new(), String::new(), false, change);
    while let Some(at) = rest.find("<hero name=\"") {
        all.push_str(&rest[..at]);
        let block = &rest[at + 12..];
        let (Some(names), Some(open), Some(end)) = (block.find('"'), block.find('>'), block.find("</hero>")) else { break };
        if block[..names].split(',').any(|n| n.trim().eq_ignore_ascii_case(hero)) {
            own.push_str(&block[open + 1..end]);
            alone |= block[names..open].contains("alone=\"1\"");
        }
        rest = &block[end + 7..];
    }
    all.push_str(rest);
    if alone { own } else { all + &own }
}
unsafe fn xml(args: &[u64]) -> u64 {
    let run = WRITTEN[1].unwrap().run;
    let Some(Some(reading)) = (*std::ptr::addr_of_mut!(READING)).last_mut() else { return run(args) };
    reading.so_far.extend_from_slice(std::slice::from_raw_parts(args[1] as *const u8, args[2] as u32 as usize));
    // the engine gives it in pieces of 16 KB; here it is read when the last has come
    if args[3] as u32 == 0 { return 1 }
    let mut whole = std::mem::take(&mut reading.so_far);
    let change = (*std::ptr::addr_of!(CHANGES)).iter().find(|c| c.number == reading.number).unwrap();
    if let Some(copy) = copy_of(change, &reading.name, &whole) { whole = copy }
    if let Some(hero) = &reading.hero {
        let more = for_hero(&change.more, hero);
        if let Some(at) = whole.windows(7).rposition(|w| w == b"</tree>") { whole.splice(at..at, more.bytes()); }
    }
    run(&[args[0], whole.as_ptr() as u64, whole.len() as u64, 1])
}
unsafe fn wrong(args: &[u64]) -> u64 {
    if !(*std::ptr::addr_of!(READING)).is_empty() { eprintln!("TREES mistake: {}", text_at(r64(args[1]))) }
    (WRITTEN[2].unwrap().run)(args)
}
unsafe fn made(args: &[u64]) -> u64 {
    let size = (WRITTEN[3].unwrap().run)(args);
    if size as u32 == 0 { eprintln!("TREES mistake: {}", text_at(r64(args[0] + 0x30))) }
    size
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
