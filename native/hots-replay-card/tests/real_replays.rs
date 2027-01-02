//! The cards of real replays. They are not in the repository (they hold people's nicks), the test is given their folder:
//!
//! `HOTS_REPLAYS=<folder> cargo test --release -p hots-replay-card --test real_replays -- --nocapture`
//!
//! `HOTS_REPLAYS_MAX=N`: not more than so many files, spread over the folder (60; 0: all). Without `HOTS_REPLAYS` there is nothing to
//! read and the test passes. No nick, account or path is ever written: files are told by their number.

use hots_replay_card::{card, card_from_bytes, Card};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Instant,
};

fn replays(folder: &Path, found: &mut Vec<PathBuf>) {
    for path in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            replays(&path, found);
        } else if path.extension().is_some_and(|end| end.eq_ignore_ascii_case("StormReplay")) {
            found.push(path);
        }
    }
}

fn check(number: usize, card: &Card) {
    assert!(!card.players.is_empty() && card.players.len() <= 10, "file {number}: {} players", card.players.len());
    assert!(!card.map.is_empty(), "file {number}: no map");
    assert!(card.loops > 0 && card.seconds == card.loops / 16, "file {number}: length");
    assert!(card.time_utc.is_some_and(|time| time > 1_400_000_000), "file {number}: date");
    for player in &card.players {
        let slot = player.slot;
        assert!(player.side < 2 && (1..=16).contains(&slot), "file {number}: player {slot}: place");
        assert!(card.player(slot).is_some_and(|other| std::ptr::eq(other, player)), "file {number}: two players with number {slot}");
        assert!(!player.hero.is_empty(), "file {number}: player {slot}: no hero");
        assert!(player.ai || !player.nick.is_empty(), "file {number}: player {slot}: no nick");
        assert!(player.handle.as_ref().is_none_or(|handle| handle.split('-').count() == 4), "file {number}: player {slot}: handle");
        if let Some(tag) = &player.battle_tag {
            let digits = tag.strip_prefix(player.nick.as_str()).and_then(|rest| rest.strip_prefix('#'));
            assert!(digits.is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())), "file {number}: player {slot}: BattleTag");
        }
        assert!(player.won.is_none() || card.winner.is_none_or(|winner| player.won == Some(player.side == winner)), "file {number}: player {slot}: result");
    }
}

#[test]
fn cards_of_real_replays() {
    let Some(folder) = std::env::var_os("HOTS_REPLAYS") else {
        println!("HOTS_REPLAYS is not set: no replays to read");
        return;
    };
    let mut files = Vec::new();
    replays(Path::new(&folder), &mut files);
    files.sort();
    if files.is_empty() {
        println!("no replays in HOTS_REPLAYS");
        return;
    }
    let most = std::env::var("HOTS_REPLAYS_MAX").ok().and_then(|most| most.parse().ok()).unwrap_or(60);
    let step = if most == 0 { 1 } else { files.len().div_ceil(most) };
    let mut matches: BTreeMap<String, Vec<(usize, Card)>> = BTreeMap::new();
    let (mut took, mut failed, mut humans, mut tagged) = (Vec::new(), 0, 0, 0);
    for (number, file) in files.iter().enumerate().step_by(step) {
        let start = Instant::now();
        let read = card(file);
        took.push(start.elapsed().as_secs_f64() * 1000.0);
        let Ok(read) = read else {
            println!("file {number}: not read");
            failed += 1;
            continue;
        };
        check(number, &read);
        humans += read.players.iter().filter(|player| !player.ai).count();
        tagged += read.players.iter().filter(|player| player.battle_tag.is_some()).count();
        // the same from memory, and through serde and back
        if matches.len() < 3 {
            let again = card_from_bytes(std::fs::read(file).expect("the file again")).expect("the card from memory");
            assert!(again == read, "file {number}: another card from memory");
            let kept: Card = serde_json::from_str(&serde_json::to_string(&read).expect("to text")).expect("from text");
            assert!(kept == read && kept.key() == read.key(), "file {number}: serde");
        }
        matches.entry(read.key()).or_default().push((number, read));
    }
    // files of one match: the same map and the same people on the same sides
    let mut twice = 0;
    for group in matches.values().filter(|group| group.len() > 1) {
        twice += 1;
        let first = &group[0].1;
        for (number, other) in &group[1..] {
            let people = |card: &Card| card.players.iter().map(|player| (player.side, player.handle.clone())).collect::<Vec<_>>();
            assert!(people(other) == people(first) && other.build == first.build, "files {} and {number}: one key, two matches", group[0].0);
        }
    }
    took.sort_by(f64::total_cmp);
    println!(
        "{} files of {} read, {failed} not; {} matches, {twice} of them in more than one file; BattleTags for {tagged} of {humans} players",
        took.len() - failed,
        files.len(),
        matches.len()
    );
    println!("one card: median {:.0} ms, 9 of 10 under {:.0} ms, longest {:.0} ms", took[took.len() / 2], took[took.len() * 9 / 10], took[took.len() - 1]);
    assert!(failed == 0, "{failed} replays were not read");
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
