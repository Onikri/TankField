//! Actor-local bracket clock. It never infers clip names, lengths or lifetimes.
//! Rendering consumers resolve the returned selector against the actor's M3.
use hots_import::GameplayActorAnimationBracketDefinition;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase { Opening, Content, Closing, AfterClosing }

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sample<'a> {
    pub phase: Phase,
    pub selector: &'a str,
    pub seconds: f32,
    pub blend_in: Option<f32>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct BracketClock {
    started_loop: u32,
    closing_loop: Option<u32>,
}

impl BracketClock {
    pub fn new(started_loop: u32) -> Self {
        Self { started_loop, closing_loop: None }
    }

    /// Repeated stop messages must not restart the closing animation.
    pub fn stop(&mut self, game_loop: u32) {
        self.closing_loop.get_or_insert(game_loop);
    }

    pub fn sample<'a>(
        &self,
        definition: &'a GameplayActorAnimationBracketDefinition,
        game_loop: u32,
        time_scale: f32,
        duration: impl Fn(&str) -> Option<f32>,
    ) -> Option<Sample<'a>> {
        if !time_scale.is_finite() || time_scale <= 0.0 { return None; }
        let seconds_since = |start| game_loop.saturating_sub(start) as f32
            / hots_replay_core::LOOPS_PER_SECOND as f32 * time_scale;
        let duration = |selector: &str| duration(selector)
            .filter(|value| value.is_finite() && *value >= 0.0);
        if let Some(closing_loop) = self.closing_loop {
            let length = duration(&definition.close_properties)?;
            let seconds = seconds_since(closing_loop);
            return Some(Sample {
                phase: if seconds < length { Phase::Closing } else { Phase::AfterClosing },
                selector: &definition.close_properties,
                seconds: seconds.min(length),
                blend_in: definition.close_blend_in_seconds,
            });
        }
        let elapsed = seconds_since(self.started_loop);
        let opening_length = duration(&definition.open_properties)?;
        if elapsed < opening_length {
            return Some(Sample {
                phase: Phase::Opening, selector: &definition.open_properties,
                seconds: elapsed, blend_in: definition.open_blend_in_seconds,
            });
        }
        let content_length = duration(&definition.content_properties)?;
        Some(Sample {
            phase: Phase::Content, selector: &definition.content_properties,
            seconds: if content_length > 0.0 {
                (elapsed - opening_length).rem_euclid(content_length)
            } else { 0.0 },
            blend_in: definition.content_blend_in_seconds,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    fn definition() -> GameplayActorAnimationBracketDefinition {
        GameplayActorAnimationBracketDefinition {
            open_properties: Arc::from("Birth"), content_properties: Arc::from("Stand"),
            close_properties: Arc::from("Death"), open_blend_in_seconds: Some(0.125),
            content_blend_in_seconds: Some(0.25), close_blend_in_seconds: Some(0.5),
            close_blend_out_seconds: None,
        }
    }
    fn length(selector: &str) -> Option<f32> {
        match selector { "Birth" => Some(1.0), "Stand" => Some(2.0), "Death" => Some(0.5), _ => None }
    }
    #[test]
    fn opening_then_looping_content_then_authored_closing() {
        let definition = definition();
        let mut clock = BracketClock::new(32);
        let sample = |clock: BracketClock, now| clock.sample(&definition, now, 1.0, length).unwrap();
        assert_eq!(sample(clock, 40).phase, Phase::Opening);
        assert_eq!(sample(clock, 48).phase, Phase::Content);
        assert_eq!(sample(clock, 88).seconds, 0.5);
        clock.stop(88);
        assert_eq!(sample(clock, 92).phase, Phase::Closing);
        assert_eq!(sample(clock, 92).seconds, 0.25);
        clock.stop(94);
        assert_eq!(sample(clock, 96).phase, Phase::AfterClosing);
        assert_eq!(sample(clock, 96).seconds, 0.5);
        // AfterClosing is an event, not an implicit Destroy instruction.
        assert_eq!(sample(clock, 100).phase, Phase::AfterClosing);
    }
    #[test]
    fn missing_clip_is_not_replaced_with_idle_or_guessed_duration() {
        let definition = definition();
        assert!(BracketClock::new(0).sample(&definition, 0, 1.0, |_| None).is_none());
        assert!(BracketClock::new(0).sample(&definition, 0, f32::NAN, length).is_none());
    }
    #[test]
    fn separate_instances_and_restarts_have_separate_clocks() {
        let definition = definition();
        let mut first = BracketClock::new(0);
        let second = BracketClock::new(48);
        first.stop(48);
        assert_eq!(first.sample(&definition, 52, 1.0, length).unwrap().phase, Phase::Closing);
        assert_eq!(second.sample(&definition, 52, 1.0, length).unwrap().phase, Phase::Opening);
        assert_eq!(BracketClock::new(48).sample(&definition, 52, 2.0, length).unwrap().seconds, 0.5);
    }
}
