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
