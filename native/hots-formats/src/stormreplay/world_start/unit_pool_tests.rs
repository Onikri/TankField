use super::{EngineRandom, RandomTable, TurretTimer, WeightedTimer};

/// `0xc227d0` / `0xc22b0a` / `0xc22d60`: a pending turret fidget target (`+0x44`, flag `+0x48 & 8`) survives
/// intermediate ticks while the signed shortest arc clamps to `rate.abs()` (`0xc22d60`), and clears to
/// `None` only on the tick where `offset` equals `target` (`0xc22b0a`).
#[test]
fn fidget_target_persists_across_partial_turns_and_clears_on_arrival() {
    let table = RandomTable::from_words([0; hots_replay_core::random::TABLE_LEN]);
    let mut stream = EngineRandom::seeded(1);
    let mut turret = TurretTimer::new("Test".into(), WeightedTimer::default(), Some((0x1000, 100)));
    turret.left = 1 << 20;
    turret.target = Some(250);

    // Tick 1: 0 -> 100 (target 250 not yet reached, remains pending).
    assert!(!turret.advance(4, &mut stream, &table).unwrap());
    assert_eq!(turret.offset, 100);
    assert_eq!(turret.target, Some(250));

    // Tick 2: 100 -> 200 (still short of 250, remains pending).
    assert!(!turret.advance(4, &mut stream, &table).unwrap());
    assert_eq!(turret.offset, 200);
    assert_eq!(turret.target, Some(250));

    // Tick 3: 200 -> 250 (reaches target; 0xc22b0a clears pending target).
    assert!(!turret.advance(4, &mut stream, &table).unwrap());
    assert_eq!(turret.offset, 250);
    assert_eq!(turret.target, None);

    // Tick 4: no pending target, offset stays at 250.
    assert!(!turret.advance(4, &mut stream, &table).unwrap());
    assert_eq!(turret.offset, 250);
    assert_eq!(turret.target, None);
}

/// `0xc21cc0` + `0xc22b0a`: while returning toward `YawStart` (`0`) during movement, an unrelated
/// pending fidget target survives (`returning_to_idle`), whereas a pending target equal to `0` is cleared
/// by `0xc22b0a` as soon as `offset` reaches `0`.
#[test]
fn returning_to_idle_clears_target_only_when_yaw_equals_target() {
    let mut turret = TurretTimer::new("Test".into(), WeightedTimer::default(), Some((0x1000, 100)));
    turret.reset = Some((true, 150));
    turret.offset = -100;
    turret.target = Some(0);

    // Returning toward 0 moves offset -100 -> 0 and clears target == Some(0).
    assert!(turret.returning_to_idle(true));
    assert_eq!(turret.offset, 0);
    assert_eq!(turret.target, None);

    // Now start at +100 with target = Some(-200): returning_to_idle reaches 0 without clearing -200.
    turret.offset = 100;
    turret.target = Some(-200);
    assert!(turret.returning_to_idle(true));
    assert_eq!(turret.offset, 0);
    assert_eq!(turret.target, Some(-200));
}

/// `0xc227d0` + `0xc22d60`: negative-arc target wrapping across `-0x3fff..=0x4000` (`((a - 1) << 17 >> 17) + 1`)
/// clamps per tick and clears `target` on the exact wrap arrival tick.
#[test]
fn fidget_target_clear_across_signed_half_circle_wrap() {
    let table = RandomTable::from_words([0; hots_replay_core::random::TABLE_LEN]);
    let mut stream = EngineRandom::seeded(1);
    let mut turret = TurretTimer::new("Test".into(), WeightedTimer::default(), Some((0x1000, 500)));
    turret.left = 1 << 20;
    turret.offset = -16200;
    // Shortest arc from -16200 to +16300 in 15-bit signed angle space (32768 = 2pi) is -268.
    turret.target = Some(16300);
    assert!(!turret.advance(1, &mut stream, &table).unwrap());
    assert_eq!(turret.offset, 16300);
    assert_eq!(turret.target, None);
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
