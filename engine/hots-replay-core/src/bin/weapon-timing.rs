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
