use hots_replay_core::{Fixed, SustainedAttackTiming};
use std::{
    error::Error,
    io::{self, Write},
};

const USAGE: &str = "Usage: weapon-timing FIRST_WINDUP SHOTS PERIOD_Q12 DAMAGE_POINT_Q12 \
    BACKSWING_Q12 PRESWING_BETWEEN_Q12";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [first, count, period, damage, backswing, preswing] = args.as_slice() else {
        return Err(USAGE.into());
    };
    let first = first.parse::<u32>()?;
    let count = count.parse::<u32>()?;
    let duration = |value: &str| value.parse::<i32>().map(Fixed::from_raw);
    let timing = SustainedAttackTiming::new(
        duration(period)?,
        duration(damage)?,
        duration(backswing)?,
        duration(preswing)?,
    )
    .ok_or("Phase durations must fit within a positive period")?;
    if count > 0 {
        timing
            .cycle(first, count - 1)
            .ok_or("Timeline exceeds the u32 tick range")?;
    }

    let mut output = io::BufWriter::new(io::stdout().lock());
    writeln!(
        output,
        "attack,windup,impact,backswing_end,next_preswing,next_windup,windup_timer_raw,backswing_timer_raw"
    )?;
    for ordinal in 0..count {
        let cycle = timing
            .cycle(first, ordinal)
            .expect("last cycle fits in the timeline");
        writeln!(
            output,
            "{},{},{},{},{},{},{},{}",
            ordinal + 1,
            cycle.windup_started,
            cycle.impact,
            cycle.backswing_ended,
            cycle.next_preswing_started,
            cycle.next_windup_started,
            cycle.windup_timer_at_start.raw(),
            cycle.backswing_timer_at_impact.raw(),
        )?;
    }
    output.flush()?;
    Ok(())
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
