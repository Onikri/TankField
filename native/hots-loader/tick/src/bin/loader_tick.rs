use hots_loader_tick::hsim::{build_hsim, PendingLoopZero, TypeMap};
use hots_loader_tick::*;
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut replay = default_replay_path("join");
    let mut through = 2u32;
    let mut ticks_out: Option<PathBuf> = None;
    let mut hsim_out: Option<PathBuf> = None;
    let mut hsim_pure_out: Option<PathBuf> = None;
    let mut type_map: Option<PathBuf> = None;
    let mut words_out: Option<PathBuf> = None;
    let mut listened: Vec<(String, u32)> = Vec::new();
    let mut seed_previous: Option<u32> = None;
    let mut pending_loop_zero = PendingLoopZero::Empty;
    let mut debug_checksums = false;
    let mut show_types = false;
    let mut show_frames = 0usize;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--replay" => replay = PathBuf::from(args.next().ok_or("--replay needs path")?),
            "--stem" => {
                let stem = args.next().ok_or("--stem needs name")?;
                replay = default_replay_path(&stem);
            }
            "--through" => through = args.next().ok_or("--through needs N")?.parse()?,
            "--ticks-out" => ticks_out = Some(PathBuf::from(args.next().ok_or("--ticks-out needs path")?)),
            "--out-hsim" => hsim_out = Some(PathBuf::from(args.next().ok_or("--out-hsim needs path")?)),
            "--out-hsim-pure" => hsim_pure_out = Some(PathBuf::from(args.next().ok_or("--out-hsim-pure needs path")?)),
            "--words" => words_out = Some(PathBuf::from(args.next().ok_or("--words needs path")?)),
            "--listen" => {
                for item in args.next().ok_or("--listen needs WORD@LOOP,...")?.split(',') {
                    let (word, at) = item.split_once('@').ok_or("--listen WORD@LOOP")?;
                    listened.push((word.to_string(), at.parse()?));
                }
            }
            "--type-map" => type_map = Some(PathBuf::from(args.next().ok_or("--type-map needs path")?)),
            "--pending-loop0" => pending_loop_zero = PendingLoopZero::LoopZero,
            "--seed-previous" => {
                let text = args.next().ok_or("--seed-previous needs hex value")?;
                let text = text.trim_start_matches("0x");
                seed_previous = Some(u32::from_str_radix(text, 16)?);
            }
            "--debug-checksums" => debug_checksums = true,
            "--types" => show_types = true,
            "--show-frames" => show_frames = args.next().ok_or("--show-frames needs N")?.parse()?,
            other => replay = PathBuf::from(other),
        }
    }
    let loops: Vec<u32> = listened.iter().map(|l| l.1).collect();
    let probe = run_bootstrap_probe(&replay, through, &loops)?;
    let run = &probe.run;
    if let Some(path) = &words_out {
        let mut text = String::new();
        for tick in run.start.iter().chain(&run.ticks) {
            let words: Vec<String> = (0..72)
                .map(|k| match tick["words"].get(format!("{:x}", 8 + 4 * k)).and_then(|w| w.as_u64()) {
                    Some(word) => format!("\"{word:08x}\""),
                    None => "null".into(),
                })
                .collect();
            text += &format!("{{\"loop\": {}, \"kind\": \"full\", \"words\": [{}]}}\n", tick["loop"], words.join(", "));
        }
        std::fs::write(path, text)?;
        for (word, at) in &listened {
            let tick = run.start.iter().chain(&run.ticks).find(|t| t["loop"].as_u64() == Some(u64::from(*at)));
            match tick.and_then(|t| t["heard"][word].as_str()) {
                Some(text) => std::fs::write(format!("{}.{word}.{at}.txt", path.display()), text)?,
                None => println!("loop {at}: no word {word}, {}", tick.map_or("no such loop".into(), |t| t["state"]["missingCrcChildren"][word].to_string())),
            }
        }
    }
    println!(
        "compiled={} bytecode={} libs={} map_init={} leaves={:?} ticks={} blocker={:?}",
        run.compiled_functions,
        run.bytecode_bytes,
        run.script_libraries.len(),
        run.map_init_dispatched,
        run.loop_zero_leaves,
        run.ticks.len(),
        run.blocker
    );
    if show_types {
        let total: usize = probe.placed_types.values().sum();
        println!("placed unit types ({total}):");
        for (kind, count) in &probe.placed_types {
            println!("  {count:4} {kind}");
        }
        for unit in &probe.placed_units {
            if unit.unit_type.contains("GiantDemon") {
                println!(
                    "  placed {} pos={:?} facing={}",
                    unit.unit_type, unit.position, unit.facing
                );
            }
        }
    }
    let types = match &type_map {
        Some(path) => Some(TypeMap::load(path)?),
        None => None,
    };
    let hsim = match build_hsim(&probe, types.as_ref(), pending_loop_zero, seed_previous, debug_checksums) {
        Ok(hsim) => Some(hsim),
        Err(error) => {
            eprintln!("hsim build error: {error}");
            None
        }
    };
    if let Some(hsim) = &hsim {
        println!("hsim frames={} bytes={}", hsim.frames.len(), hsim.bytes.len());
        let errors = hsim.frames.iter().filter(|frame| frame.checksum_error.is_some()).count();
        if errors > 0 {
            let first = hsim.frames.iter().find(|frame| frame.checksum_error.is_some()).unwrap();
            println!(
                "hsim checksum errors={errors} first loop={} error={:?}",
                first.loop_, first.checksum_error
            );
        }
        for frame in hsim.frames.iter().take(show_frames) {
            println!(
                "frame loop={} time={:#x} checksum={:08x} units={} err={:?}",
                frame.loop_,
                frame.loop_ << 8,
                frame.checksum,
                frame.units,
                frame.checksum_error
            );
        }
    }
    if let Some(path) = ticks_out {
        std::fs::write(path, serde_json::to_vec(&run.ticks)?)?;
    }
    if let (Some(path), Some(hsim)) = (hsim_out, &hsim) {
        std::fs::write(path, &hsim.bytes)?;
    }
    if let (Some(path), Some(seed)) = (hsim_pure_out, seed_previous) {
        if let Ok(pure) = build_hsim(&probe, types.as_ref(), pending_loop_zero, None, false) {
            let mut pure = pure;
            // Report the canonical stream (seed = ClientSync constructor 0xFFFFFFFF).
            let _ = seed;
            eprintln!(
                "pure hsim frame1 checksum={:08x} (seeded frame1 {:08x})",
                pure.frames.first().map_or(0, |frame| frame.checksum),
                hsim.as_ref().and_then(|h| h.frames.first()).map_or(0, |frame| frame.checksum)
            );
            pure.frames.clear();
            std::fs::write(path, &pure.bytes)?;
        }
    }
    Ok(())
}

fn main() {
    // Galaxy compilation / runtime recursion needs more than the default
    // Windows main-thread stack in a dev build.
    let child = std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            if let Err(error) = run() {
                eprintln!("Error: {error}");
                std::process::exit(1);
            }
        })
        .expect("spawn");
    if child.join().is_err() {
        std::process::exit(1);
    }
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
