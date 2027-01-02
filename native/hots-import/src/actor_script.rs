//! Typed, lossless view of retail ActorData event scripts.
//!
//! Every retail actor is an event-driven state machine authored as ordered
//! `<On Terms="Event; Condition; ..." Send="Message args" Target="..."/>`
//! entries (plus `CActorEventMacro` inclusion through `<Macros>` and
//! `CActorEventMacroRunnable` `<Do>` lists run by `EventMacroRun`).
//!
//! This module only *parses*: it never decides retail semantics.  Message
//! arguments stay positional and optional.  A missing argument is `None`, not a
//! guessed engine default, so the runtime can tell "authored" from "engine
//! default still to be confirmed against Base98785".

use std::sync::Arc;

/// `Kind[.Source[.Name]]` head of an `On` entry, e.g. `Signal.*.GameWon`,
/// `Abil.attack.ReadyStop`, `AnimDone`, `StatusOn.*.Stunned`.
/// `*` and an absent part are both wildcards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorEventPattern {
    pub kind: Arc<str>,
    pub source: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
}

impl ActorEventPattern {
    pub fn parse(term: &str) -> Option<Self> {
        let term = term.trim();
        if term.is_empty() || term.contains(char::is_whitespace) {
            return None;
        }
        let (kind, tail) = match term.split_once('.') {
            Some((kind, tail)) => (kind, Some(tail)),
            None => (term, None),
        };
        if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        // Only `*` is a wildcard. An empty part comes from an empty actor
        // parameter (`Effect.##effectLaunch##.Start` with effectLaunch="")
        // and names no effect, so it must never match.
        let wildcard = |value: &str| -> Option<Arc<str>> { (value != "*").then(|| Arc::from(value)) };
        let (source, name) = match tail {
            None => (None, None),
            Some(tail) => match tail.rsplit_once('.') {
                Some((source, name)) => (wildcard(source), wildcard(name)),
                None => (wildcard(tail), None),
            },
        };
        Some(Self {
            kind: Arc::from(kind),
            source,
            name,
        })
    }

    pub fn matches(&self, kind: &str, source: Option<&str>, name: Option<&str>) -> bool {
        fn part(pattern: &Option<Arc<str>>, value: Option<&str>) -> bool {
            match pattern {
                None => true,
                Some(pattern) => value.is_some_and(|value| pattern.eq_ignore_ascii_case(value)),
            }
        }
        self.kind.eq_ignore_ascii_case(kind) && part(&self.source, source) && part(&self.name, name)
    }
}

/// One `; `-separated condition after the event head, e.g.
/// `!HasStatus Precast`, `IsStatus AttackOrder 1`, `AnimName Death`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorTermCondition {
    pub negated: bool,
    pub head: Arc<str>,
    pub args: Arc<[Arc<str>]>,
}

impl ActorTermCondition {
    pub fn arg(&self, index: usize) -> Option<&str> {
        self.args.get(index).map(|value| value.as_ref())
    }
}

/// Parsed `Terms`. `event` is `None` for `<Do>` entries of a runnable macro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorTerms {
    pub event: Option<ActorEventPattern>,
    pub conditions: Arc<[ActorTermCondition]>,
}

impl ActorTerms {
    pub fn parse(terms: &str) -> Self {
        let mut parts = terms.split(';').map(str::trim).filter(|part| !part.is_empty());
        let mut conditions = Vec::new();
        let mut event = None;
        if let Some(first) = parts.next() {
            match ActorEventPattern::parse(first) {
                Some(pattern) => event = Some(pattern),
                None => conditions.extend(parse_condition(first)),
            }
        }
        conditions.extend(parts.filter_map(parse_condition));
        Self {
            event,
            conditions: conditions.into(),
        }
    }

    /// `At Caster|Target|Effect|...` is a creation anchor, not a predicate.
    pub fn anchor(&self) -> Option<&str> {
        self.conditions
            .iter()
            .find(|condition| !condition.negated && condition.head.eq_ignore_ascii_case("At"))
            .and_then(|condition| condition.arg(0))
    }
}

fn parse_condition(part: &str) -> Option<ActorTermCondition> {
    let (negated, body) = match part.strip_prefix('!') {
        Some(body) => (true, body.trim_start()),
        None => (false, part),
    };
    let mut words = tokenize(body).into_iter();
    let head = words.next()?;
    Some(ActorTermCondition {
        negated,
        head,
        args: words.collect::<Vec<_>>().into(),
    })
}

/// Split on whitespace, keeping `{...}` groups (HostSiteOpsSet, AnimBracket
/// `{}` placeholders, SetOpacity `{}` key) as single tokens.
pub fn tokenize(value: &str) -> Vec<Arc<str>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    for ch in value.chars() {
        match ch {
            '{' => {
                depth += 1;
                current.push(ch);
            }
            '}' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            c if c.is_whitespace() && depth == 0 => {
                if !current.is_empty() {
                    tokens.push(Arc::from(current.as_str()));
                    current.clear();
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(Arc::from(current.as_str()));
    }
    tokens
}

/// Raw message: verb plus positional arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorMessage {
    pub verb: Arc<str>,
    pub args: Arc<[Arc<str>]>,
}

impl ActorMessage {
    pub fn parse(send: &str) -> Option<Self> {
        let mut tokens = tokenize(send).into_iter();
        let verb = tokens.next()?;
        Some(Self {
            verb,
            args: tokens.collect::<Vec<_>>().into(),
        })
    }

    pub fn arg(&self, index: usize) -> Option<&str> {
        self.args
            .get(index)
            .map(|value| value.as_ref())
            .filter(|value| !value.is_empty() && *value != "{}")
    }

    fn number(&self, index: usize) -> Option<f32> {
        self.arg(index)?.parse::<f32>().ok().filter(|v| v.is_finite())
    }

    fn flag(&self, index: usize) -> Option<bool> {
        self.number(index).map(|value| value != 0.0)
    }

    fn rest(&self, from: usize) -> Arc<[Arc<str>]> {
        self.args.iter().skip(from).cloned().collect::<Vec<_>>().into()
    }

    /// Typed decoding of the verbs the native actor machine executes.
    /// Positions follow the retail authored grammar observed in ActorData;
    /// absent positions stay `None`.
    pub fn command(&self) -> ActorCommand {
        let verb = self.verb.as_ref();
        let eq = |name: &str| verb.eq_ignore_ascii_case(name);
        let text = |index: usize| self.arg(index).map(Arc::from);
        if eq("Create") {
            ActorCommand::Create {
                actor: text(0),
                options: self.rest(1),
            }
        } else if eq("Destroy") {
            ActorCommand::Destroy {
                immediate: self
                    .arg(0)
                    .is_some_and(|value| value.eq_ignore_ascii_case("Immediate")),
            }
        } else if eq("Signal") {
            match text(0) {
                Some(name) => ActorCommand::Signal { name },
                None => ActorCommand::Malformed,
            }
        } else if eq("TimerSet") {
            // `seconds` or a `min,max` range; names may be `{Two Words}`.
            let range = self.arg(0).and_then(|value| {
                let mut parts = value.split(',').map(|part| part.trim().parse::<f32>().ok());
                let min = parts.next()??;
                let max = parts.next().flatten();
                (min.is_finite() && max.is_none_or(f32::is_finite)).then_some((min, max))
            });
            let name = self
                .arg(1)
                .map(|name| name.trim_start_matches('{').trim_end_matches('}').trim())
                .filter(|name| !name.is_empty())
                .map(Arc::from);
            match (range, name) {
                (Some((seconds, seconds_max)), Some(name)) => ActorCommand::TimerSet {
                    seconds,
                    seconds_max,
                    name,
                    options: self.rest(2),
                },
                _ => ActorCommand::Malformed,
            }
        } else if eq("TimerKill") {
            match self
                .arg(0)
                .map(|name| name.trim_start_matches('{').trim_end_matches('}').trim())
                .filter(|name| !name.is_empty())
                .map(Arc::from)
            {
                Some(name) => ActorCommand::TimerKill { name },
                None => ActorCommand::Malformed,
            }
        } else if eq("StatusSet") {
            match text(0) {
                Some(name) => ActorCommand::StatusSet {
                    name,
                    value: self.number(1).map(|value| value as i32),
                    options: self.rest(2),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("StatusIncrement") || eq("StatusDecrement") {
            match text(0) {
                Some(name) => ActorCommand::StatusStep {
                    name,
                    delta: if eq("StatusIncrement") { 1 } else { -1 },
                    options: self.rest(1),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("AnimPlay") {
            match text(0) {
                Some(name) => ActorCommand::AnimPlay {
                    name,
                    properties: text(1),
                    flags: text(2),
                    blend_in: self.number(3),
                    blend_out: self.number(4),
                    time_variant: self.number(5),
                    time_type: text(6),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("AnimBracketStart") {
            match text(0) {
                Some(name) => ActorCommand::AnimBracketStart {
                    name,
                    open: text(1),
                    content: text(2),
                    close: text(3),
                    options: self.rest(4),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("AnimBracketStop") {
            match text(0) {
                Some(name) => ActorCommand::AnimBracketStop {
                    name,
                    options: self.rest(1),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("ClearOpacity") {
            ActorCommand::ClearOpacity {
                blend_seconds: self.number(0),
                key: text(1),
            }
        } else if eq("RefSetFromMsg") {
            match (text(0), text(1)) {
                (Some(name), Some(value)) => ActorCommand::RefSetFromMsg { name, value },
                _ => ActorCommand::Malformed,
            }
        } else if eq("AliasAdd") || eq("AliasRemove") {
            match text(0) {
                Some(alias) => ActorCommand::Alias {
                    alias,
                    add: eq("AliasAdd"),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("AnimClear") {
            match text(0) {
                Some(name) => ActorCommand::AnimClear {
                    name,
                    blend_out: self.number(1),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("AnimGroupApply") {
            match text(0) {
                Some(group) => ActorCommand::AnimGroupApply {
                    group,
                    options: self.rest(1),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("AnimGroupRemove") {
            ActorCommand::AnimGroupRemove { group: text(0) }
        } else if eq("AnimSetPausedAll") {
            // Authored pairs `AnimSetPausedAll` / `AnimSetPausedAll 0`:
            // the bare form pauses.
            ActorCommand::AnimSetPausedAll {
                paused: Some(self.flag(0).unwrap_or(true)),
            }
        } else if eq("SetOpacity") {
            // Authored pairs `SetOpacity` / `SetOpacity 1.0`: bare = 0.
            ActorCommand::SetOpacity {
                opacity: Some(self.number(0).unwrap_or(0.0)),
                blend_seconds: self.number(1),
                key: text(2),
            }
        } else if eq("SetVisibility") {
            // Authored pairs `SetVisibility` / `SetVisibility 1`: bare hides.
            ActorCommand::SetVisibility {
                visible: Some(self.flag(0).unwrap_or(false)),
            }
        } else if eq("SetTintColor") {
            ActorCommand::SetTintColor {
                rgb: self.arg(0).and_then(parse_rgb),
                blend_seconds: self.number(1),
                options: self.rest(2),
            }
        } else if eq("ClearTintColor") {
            ActorCommand::ClearTintColor {
                blend_seconds: self.number(0),
                key: text(1),
            }
        } else if eq("TextureSelectById") {
            match text(0) {
                Some(texture) => ActorCommand::TextureSelectById { texture },
                None => ActorCommand::Malformed,
            }
        } else if eq("ModelSwap") {
            match text(0) {
                Some(model) => ActorCommand::ModelSwap {
                    model,
                    variation: self.number(1).map(|value| value as i32),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("ModelMaterialApply") {
            match text(0) {
                Some(material) => ActorCommand::ModelMaterialApply { material },
                None => ActorCommand::Malformed,
            }
        } else if eq("ModelMaterialRemove") {
            ActorCommand::ModelMaterialRemove { material: text(0) }
        } else if eq("EventMacroRun") {
            match text(0) {
                Some(macro_id) => ActorCommand::EventMacroRun { macro_id },
                None => ActorCommand::Malformed,
            }
        } else if eq("RefSet") {
            match (text(0), text(1)) {
                (Some(name), Some(value)) => ActorCommand::RefSet { name, value },
                _ => ActorCommand::Malformed,
            }
        } else if eq("RefClear") {
            match text(0) {
                Some(name) => ActorCommand::RefClear { name },
                None => ActorCommand::Malformed,
            }
        } else if eq("SetScale") {
            ActorCommand::SetScale {
                scale: self.arg(0).and_then(parse_vector),
                blend_seconds: self.number(1),
            }
        } else if eq("ClearScale") {
            ActorCommand::ClearScale {
                blend_seconds: self.number(0),
            }
        } else if eq("AnimSetTimeScale") || eq("AnimSetTimeScaleAbsolute") {
            // `AnimSetTimeScale[Absolute] <anim|bracket> <scale>`
            match (text(0), self.number(1)) {
                (Some(name), Some(scale)) => ActorCommand::AnimSetTimeScale { name: Some(name), scale },
                _ => ActorCommand::Malformed,
            }
        } else if eq("AnimSetTimeScaleGlobal") {
            // `AnimSetTimeScaleGlobal <scale> [anim|bracket]`
            match self.number(0) {
                Some(scale) => ActorCommand::AnimSetTimeScale { name: text(1), scale },
                None => ActorCommand::Malformed,
            }
        } else if eq("AnimNotifyLoopDone") {
            // `AnimNotifyLoopDone <anim|::Baseline> Always|Never [Persistent]`
            match text(0) {
                Some(name) => ActorCommand::AnimNotifyLoopDone {
                    name,
                    always: self.arg(1).is_some_and(|mode| mode.eq_ignore_ascii_case("Always")),
                    persistent: self.args.iter().any(|arg| arg.eq_ignore_ascii_case("Persistent")),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("MessageForward") {
            ActorCommand::MessageForward
        } else if eq("CreateCopy") {
            ActorCommand::Create {
                actor: text(0),
                options: self.rest(1),
            }
        } else if eq("HostSiteOpsSet") {
            ActorCommand::HostSiteOpsSet {
                host: text(0),
                site_ops: self.rest(1),
            }
        } else if eq("AnimBracketClear") {
            match text(0) {
                Some(name) => ActorCommand::AnimBracketClear { name },
                None => ActorCommand::Malformed,
            }
        } else if eq("AnimBracketStartCustomBlend") || eq("AnimBracketStopCustomBlend") {
            match text(0) {
                Some(name) => ActorCommand::AnimBracketCustomBlend {
                    name,
                    start: eq("AnimBracketStartCustomBlend"),
                    options: self.rest(1),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("AnimClearAllBut") {
            ActorCommand::AnimClearAllBut { keep: text(0) }
        } else if eq("AnimGroupRemoveAll") {
            ActorCommand::AnimGroupRemove { group: None }
        } else if eq("AnimGroupApplyCustomBlend") {
            match text(0) {
                Some(group) => ActorCommand::AnimGroupApply {
                    group,
                    options: self.rest(1),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("AnimSetPaused") {
            match text(0) {
                // `AnimSetPaused BSD` / `AnimSetPaused BSD 0`: bare pauses.
                Some(name) => ActorCommand::AnimSetPaused {
                    name,
                    paused: self.flag(1).unwrap_or(true),
                },
                None => ActorCommand::Malformed,
            }
        } else if eq("ModelMaterialRemoveAll") {
            ActorCommand::ModelMaterialRemove { material: None }
        } else if eq("ModelMaterialRemoveFrom") {
            ActorCommand::ModelMaterialRemove { material: text(0) }
        } else if eq("SetTintColorBlendPair") {
            match (self.arg(0).and_then(parse_rgb), self.arg(1).and_then(parse_rgb)) {
                (Some(from), Some(to)) => ActorCommand::SetTintColorBlendPair {
                    from,
                    to,
                    seconds: self.number(2),
                    options: self.rest(3),
                },
                _ => ActorCommand::Malformed,
            }
        } else if let Some(verb) = PRESENTATION_VERBS
            .iter()
            .find(|candidate| candidate.verb.eq_ignore_ascii_case(verb))
        {
            let channel = match (verb.keyed, self.arg(0)) {
                (true, Some(key)) => Arc::from(format!("{}.{}", verb.channel, key.to_ascii_lowercase())),
                _ => Arc::from(verb.channel),
            };
            ActorCommand::Record {
                domain: verb.domain,
                channel,
                op: verb.op,
                args: self.args.clone(),
            }
        } else if HOST_QUERY_VERBS
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(verb))
        {
            ActorCommand::HostQuery
        } else {
            ActorCommand::Other
        }
    }
}

/// Where a recorded presentation message belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ActorStateDomain {
    Animation,
    Model,
    Halo,
    TeamColor,
    Sound,
    Physics,
    Action,
    Ui,
    LookAt,
    Mover,
    Death,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorStateOp {
    Set,
    Clear,
}

pub struct PresentationVerb {
    pub verb: &'static str,
    pub domain: ActorStateDomain,
    pub channel: &'static str,
    /// The first argument names a sub-channel (flag, hook, animation, ...).
    pub keyed: bool,
    pub op: ActorStateOp,
}

const fn pv(
    verb: &'static str,
    domain: ActorStateDomain,
    channel: &'static str,
    keyed: bool,
    op: ActorStateOp,
) -> PresentationVerb {
    PresentationVerb { verb, domain, channel, keyed, op }
}

use ActorStateDomain as D;
use ActorStateOp::{Clear as C, Set as S};

/// Messages whose effect is presentation state (render, audio, physics, UI)
/// that the actor machine records per instance for the presentation layer.
/// Pairs share a channel so a Stop/Clear verb removes what its Start/Set put.
pub const PRESENTATION_VERBS: &[PresentationVerb] = &[
    pv("AnimBaselineStart", D::Animation, "baseline", false, S),
    pv("AnimBaselineStop", D::Animation, "baseline", false, C),
    pv("AnimBaselineSuppressNextStandIntro", D::Animation, "baseline.suppress_stand_intro", false, S),
    pv("AnimBaselineSuppressWalk", D::Animation, "baseline.suppress_walk", false, S),
    pv("AnimHookSet", D::Animation, "hook", true, S),
    pv("AnimHookClear", D::Animation, "hook", true, C),
    pv("AnimContinue", D::Animation, "continue", true, S),
    pv("AnimBlendTimeApply", D::Animation, "blend_time", false, S),
    pv("AnimTurnOverlaysEnable", D::Animation, "turn_overlays", false, S),
    pv("AnimGlobalLoopsStart", D::Animation, "global_loops", false, S),
    pv("AnimGlobalLoopsStop", D::Animation, "global_loops", false, C),
    pv("AnimSetTime", D::Animation, "time", true, S),
    pv("AnimSetTimeScaleFromInverseBeamLength", D::Animation, "time_scale_beam", true, S),
    pv("SourceWalkAnimMoveSpeedFrom", D::Animation, "walk_speed_source", false, S),
    pv("SetWalkAnimMoveSpeed", D::Animation, "walk_speed", false, S),
    pv("SetTransferOverrideAnim", D::Animation, "transfer_override", false, S),
    pv("ModelAspectConfirm", D::Model, "aspect_confirmed", false, S),
    pv("ModelFlagsSet", D::Model, "flag", true, S),
    pv("ModelFlagsClear", D::Model, "flag", true, C),
    pv("ModelSuddenMotionStart", D::Model, "sudden_motion", false, S),
    pv("ModelSuddenMotionStop", D::Model, "sudden_motion", false, C),
    pv("ModelMaterialApplyTo", D::Model, "material_apply_to", true, S),
    pv("ModelMaterialSetVisibility", D::Model, "material_visibility", false, S),
    pv("ModelAnimateInvisible", D::Model, "animate_invisible", false, S),
    pv("ModelLinkCustomize", D::Model, "link", false, S),
    pv("SetCastShadows", D::Model, "cast_shadows", false, S),
    pv("SetRenderToTextureEnabled", D::Model, "render_to_texture", false, S),
    pv("SetRibbonStretchingEnabled", D::Model, "ribbon_stretching", false, S),
    pv("DestroyParticles", D::Model, "destroy_particles", false, S),
    pv("DestroyRibbons", D::Model, "destroy_ribbons", false, S),
    pv("DoodadPreserve", D::Model, "doodad_preserve", false, S),
    pv("SetInherits", D::Model, "inherits", true, S),
    pv("BillboardSetTowardsCameraDistance", D::Model, "billboard_camera_distance", false, S),
    pv("SetHeightRange", D::Model, "height_range", false, S),
    pv("SetHeight", D::Model, "height", false, S),
    pv("SetPosition", D::Model, "position", false, S),
    pv("SetScaleFromDistance", D::Model, "scale_from_distance", false, S),
    pv("PauseScale", D::Model, "scale_paused", false, S),
    pv("ArcSetAngle", D::Model, "arc_angle", false, S),
    pv("SetRingRadius", D::Model, "ring_radius", false, S),
    pv("CreepEngulfmentStartTransition", D::Model, "creep_engulfment", false, S),
    pv("TerrainSetShrubClustersVisible", D::Model, "shrub_clusters_visible", false, S),
    pv("SetPlayerId", D::Model, "player_id", false, S),
    pv("SetTeamColor", D::TeamColor, "team_color", false, S),
    pv("SetTeamColorFrom", D::TeamColor, "team_color", false, S),
    pv("ClearTeamColor", D::TeamColor, "team_color", false, C),
    pv("HaloStart", D::Halo, "halo", false, S),
    pv("HaloStop", D::Halo, "halo", false, C),
    pv("HaloSetColor", D::Halo, "halo.color", false, S),
    pv("HaloSetColorFromAllianceType", D::Halo, "halo.color", false, S),
    pv("SoundSetPaused", D::Sound, "paused", false, S),
    pv("SoundSetMuted", D::Sound, "muted", false, S),
    pv("SoundSetPitch", D::Sound, "pitch", false, S),
    pv("SoundSetVolume", D::Sound, "volume", false, S),
    pv("SoundSetOffset", D::Sound, "offset", false, S),
    pv("SoundAddDSP", D::Sound, "dsp", true, S),
    pv("SetSoundSuffix", D::Sound, "suffix", false, S),
    pv("PhysicsInitialize", D::Physics, "physics", false, S),
    pv("PhysicsTerminate", D::Physics, "physics", false, C),
    pv("PhysicsImpactsEnable", D::Physics, "impacts_enabled", false, S),
    pv("PhysicsImpactCustomize", D::Physics, "impact_customize", false, S),
    pv("DeathCustomsEnablePhysics", D::Physics, "death_customs_physics", false, S),
    pv("ActionImpact", D::Action, "impact", false, S),
    pv("ActionDamage", D::Action, "damage", false, S),
    pv("ActionImpactPhysics", D::Action, "impact_physics", false, S),
    pv("ActionDamagePhysics", D::Action, "damage_physics", false, S),
    pv("DeathCustomize", D::Death, "customize", false, S),
    pv("DeathSequencePrepare", D::Death, "sequence_prepare", false, S),
    pv("SetShowStatusBar", D::Ui, "status_bar", false, S),
    pv("SetStatusBarOn", D::Ui, "status_bar_on", false, S),
    pv("SetMinimapVisibility", D::Ui, "minimap_visibility", false, S),
    pv("MinimapIcon", D::Ui, "minimap_icon", false, S),
    pv("MinimapIconTintColor", D::Ui, "minimap_icon_tint", false, S),
    pv("SetGroupIcon", D::Ui, "group_icon", false, S),
    pv("PreTargetingUpdate", D::Ui, "pre_targeting", false, S),
    pv("SetFilter", D::Ui, "filter", false, S),
    pv("SetFilterPlayers", D::Ui, "filter_players", true, S),
    pv("SetVisibleTo", D::Ui, "visible_to", false, S),
    pv("FilterUpdate", D::Ui, "filter_update", false, S),
    pv("Print", D::Ui, "print", false, S),
    pv("CameraSetActive", D::Ui, "camera_active", false, S),
    pv("CutscenePlay", D::Ui, "cutscene", false, S),
    pv("MessageUpdateActivate", D::Ui, "update_active", false, S),
    pv("MessageThinkActivate", D::Ui, "think_active", false, S),
    pv("CombatRevealClearTimers", D::Ui, "combat_reveal_clear", false, S),
    pv("LookAtStart", D::LookAt, "look_at", false, S),
    pv("LookAtEngage", D::LookAt, "look_at.engaged", false, S),
    pv("LookAtDisengage", D::LookAt, "look_at.engaged", false, C),
    pv("LookAtStop", D::LookAt, "look_at", false, C),
    pv("MoverMove", D::Mover, "move", false, S),
    pv("MoverSetDestinationH", D::Mover, "destination_h", false, S),
    pv("MoverSetDestination2D", D::Mover, "destination_2d", false, S),
    pv("MoverSetSpeed", D::Mover, "speed", false, S),
    pv("MoverSetSpeedMax", D::Mover, "speed_max", false, S),
    pv("MissileTentacleReturn", D::Mover, "tentacle_return", false, S),
    pv("ForceSetMagnitude", D::Mover, "force_magnitude", false, S),
    pv("MovementTrackingStart", D::Mover, "movement_tracking", false, S),
];

/// Spatial/scene queries the host (scene) must answer.
pub const HOST_QUERY_VERBS: &[&str] = &[
    "QueryRegion",
    "QueryPersistent",
    "QueryRadius",
    "SceneEffectSearchResponse",
    "RefSetFromRequest",
    "ListAdd",
    "SetRegionFilterEffect",
];

/// Messages executed by the native actor machine. `Other` verbs are carried
/// through untouched and reported by the coverage audit.
#[derive(Debug, Clone, PartialEq)]
pub enum ActorCommand {
    Create {
        actor: Option<Arc<str>>,
        options: Arc<[Arc<str>]>,
    },
    Destroy {
        immediate: bool,
    },
    Signal {
        name: Arc<str>,
    },
    TimerSet {
        seconds: f32,
        /// Upper bound of an authored `min,max` random duration.
        seconds_max: Option<f32>,
        name: Arc<str>,
        options: Arc<[Arc<str>]>,
    },
    TimerKill {
        name: Arc<str>,
    },
    StatusSet {
        name: Arc<str>,
        value: Option<i32>,
        options: Arc<[Arc<str>]>,
    },
    StatusStep {
        name: Arc<str>,
        delta: i32,
        options: Arc<[Arc<str>]>,
    },
    AnimPlay {
        name: Arc<str>,
        properties: Option<Arc<str>>,
        flags: Option<Arc<str>>,
        blend_in: Option<f32>,
        blend_out: Option<f32>,
        time_variant: Option<f32>,
        time_type: Option<Arc<str>>,
    },
    AnimClear {
        name: Arc<str>,
        blend_out: Option<f32>,
    },
    /// `AnimBracketStart Name Open Content Close [options]`; `{}` phases are
    /// `None` (no such phase).
    AnimBracketStart {
        name: Arc<str>,
        open: Option<Arc<str>>,
        content: Option<Arc<str>>,
        close: Option<Arc<str>>,
        options: Arc<[Arc<str>]>,
    },
    AnimBracketStop {
        name: Arc<str>,
        options: Arc<[Arc<str>]>,
    },
    ClearOpacity {
        blend_seconds: Option<f32>,
        key: Option<Arc<str>>,
    },
    RefSetFromMsg {
        name: Arc<str>,
        value: Arc<str>,
    },
    Alias {
        alias: Arc<str>,
        add: bool,
    },
    AnimGroupApply {
        group: Arc<str>,
        options: Arc<[Arc<str>]>,
    },
    AnimGroupRemove {
        group: Option<Arc<str>>,
    },
    AnimSetPausedAll {
        paused: Option<bool>,
    },
    AnimSetTime {
        name: Option<Arc<str>>,
        time: Option<f32>,
    },
    SetOpacity {
        opacity: Option<f32>,
        blend_seconds: Option<f32>,
        key: Option<Arc<str>>,
    },
    SetVisibility {
        visible: Option<bool>,
    },
    SetTintColor {
        rgb: Option<[f32; 3]>,
        blend_seconds: Option<f32>,
        options: Arc<[Arc<str>]>,
    },
    ClearTintColor {
        blend_seconds: Option<f32>,
        key: Option<Arc<str>>,
    },
    TextureSelectById {
        texture: Arc<str>,
    },
    ModelSwap {
        model: Arc<str>,
        variation: Option<i32>,
    },
    ModelMaterialApply {
        material: Arc<str>,
    },
    ModelMaterialRemove {
        material: Option<Arc<str>>,
    },
    EventMacroRun {
        macro_id: Arc<str>,
    },
    RefSet {
        name: Arc<str>,
        value: Arc<str>,
    },
    RefClear {
        name: Arc<str>,
    },
    SetScale {
        scale: Option<[f32; 3]>,
        blend_seconds: Option<f32>,
    },
    ClearScale {
        blend_seconds: Option<f32>,
    },
    /// Playback rate of a named animation/bracket (or every animation when
    /// `name` is `None`), also applied to later plays of that name.
    AnimSetTimeScale {
        name: Option<Arc<str>>,
        scale: f32,
    },
    /// Ask for `AnimLoopDone` whenever the named animation (or the
    /// baseline) completes a loop.
    AnimNotifyLoopDone {
        name: Arc<str>,
        always: bool,
        persistent: bool,
    },
    /// Re-deliver the triggering event to the entry's `Target`.
    MessageForward,
    HostSiteOpsSet {
        host: Option<Arc<str>>,
        site_ops: Arc<[Arc<str>]>,
    },
    AnimBracketClear {
        name: Arc<str>,
    },
    /// Start/stop a bracket whose phases are authored by an
    /// `AnimBracketStart <name> ...` entry of the same actor.
    AnimBracketCustomBlend {
        name: Arc<str>,
        start: bool,
        options: Arc<[Arc<str>]>,
    },
    AnimClearAllBut {
        keep: Option<Arc<str>>,
    },
    AnimSetPaused {
        name: Arc<str>,
        paused: bool,
    },
    SetTintColorBlendPair {
        from: [f32; 3],
        to: [f32; 3],
        seconds: Option<f32>,
        options: Arc<[Arc<str>]>,
    },
    /// Presentation state recorded for render/audio/UI consumers.
    Record {
        domain: ActorStateDomain,
        channel: Arc<str>,
        op: ActorStateOp,
        args: Arc<[Arc<str>]>,
    },
    /// Scene query answered by the host.
    HostQuery,
    /// A required argument is missing; never executed.
    Malformed,
    Other,
}

/// `225,160,25` (0..255 per channel) → linear 0..1 channels as authored.
pub fn parse_rgb(value: &str) -> Option<[f32; 3]> {
    let mut channels = value.split(',').map(|part| part.trim().parse::<f32>().ok());
    let rgb = [channels.next()??, channels.next()??, channels.next()??];
    rgb.iter()
        .all(|channel| channel.is_finite())
        .then(|| rgb.map(|channel| channel / 255.0))
}

/// `1.5` or `1,2,1.5` → per-axis scale.
pub fn parse_vector(value: &str) -> Option<[f32; 3]> {
    let parts = value
        .split(',')
        .map(|part| part.trim().parse::<f32>().ok())
        .collect::<Option<Vec<_>>>()?;
    match parts.as_slice() {
        [uniform] if uniform.is_finite() => Some([*uniform; 3]),
        [x, y, z] if x.is_finite() && y.is_finite() && z.is_finite() => Some([*x, *y, *z]),
        _ => None,
    }
}

/// One fully parsed, inheritance-resolved and token-expanded script entry.
#[derive(Debug, Clone, PartialEq)]
pub struct ActorScriptEntry {
    pub terms: ActorTerms,
    pub message: ActorMessage,
    pub command: ActorCommand,
    pub target: Option<Arc<str>>,
    /// Raw `Terms`/`Send` after token expansion, for diagnostics.
    pub raw_terms: Arc<str>,
    pub raw_send: Arc<str>,
}

impl ActorScriptEntry {
    pub fn new(terms: &str, send: &str, target: Option<Arc<str>>) -> Option<Self> {
        let message = ActorMessage::parse(send)?;
        let command = message.command();
        Some(Self {
            terms: ActorTerms::parse(terms),
            message,
            command,
            target: target.filter(|target| !target.trim().is_empty()),
            raw_terms: Arc::from(terms),
            raw_send: Arc::from(send),
        })
    }
}

/// Complete ordered event script of one actor.
#[derive(Debug, Clone, PartialEq)]
pub struct ActorScript {
    pub actor_id: Arc<str>,
    pub class: Arc<str>,
    /// Inherited `<Aliases value=.../>` names (`_GuideVisual`, ...).
    pub aliases: Arc<[Arc<str>]>,
    pub entries: Arc<[ActorScriptEntry]>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_pattern_wildcards_and_parts() {
        let signal = ActorEventPattern::parse("Signal.*.GameWon").unwrap();
        assert!(signal.matches("signal", Some("AnyActor"), Some("GameWon")));
        assert!(!signal.matches("Signal", Some("AnyActor"), Some("GameLost")));
        let abil = ActorEventPattern::parse("Abil.attack.ReadyStop").unwrap();
        assert!(abil.matches("Abil", Some("attack"), Some("ReadyStop")));
        assert!(!abil.matches("Abil", Some("move"), Some("ReadyStop")));
        let empty = ActorEventPattern::parse("Effect..Start").unwrap();
        assert!(!empty.matches("Effect", Some("AnyEffect"), Some("Start")), "empty id is not a wildcard");
        let birth = ActorEventPattern::parse("UnitBirth.HeroKelThuzad").unwrap();
        assert_eq!(birth.source.as_deref(), Some("HeroKelThuzad"));
        assert_eq!(birth.name, None);
        let any = ActorEventPattern::parse("AnimDone").unwrap();
        assert!(any.matches("AnimDone", Some("x"), Some("Complete")));
        assert!(ActorEventPattern::parse("At Caster").is_none());
    }

    #[test]
    fn terms_split_event_conditions_and_anchor() {
        let terms = ActorTerms::parse(
            "Behavior.TyraelArchangelsWrathDeathActiveBuff.On; !IsKnownAs _SuppressWingSwap; At Caster",
        );
        assert_eq!(terms.event.as_ref().unwrap().kind.as_ref(), "Behavior");
        assert_eq!(terms.conditions.len(), 2);
        assert!(terms.conditions[0].negated);
        assert_eq!(terms.conditions[0].head.as_ref(), "IsKnownAs");
        assert_eq!(terms.conditions[0].arg(0), Some("_SuppressWingSwap"));
        assert_eq!(terms.anchor(), Some("Caster"));
        let none = ActorTerms::parse("");
        assert!(none.event.is_none() && none.conditions.is_empty());
    }

    #[test]
    fn messages_keep_authored_positions_and_leave_defaults_open() {
        let play = ActorMessage::parse("AnimPlay Spell Spell,A 0 -1.000000 -1.000000 0.250000 AsTimeScale")
            .unwrap()
            .command();
        assert_eq!(
            play,
            ActorCommand::AnimPlay {
                name: "Spell".into(),
                properties: Some("Spell,A".into()),
                flags: Some("0".into()),
                blend_in: Some(-1.0),
                blend_out: Some(-1.0),
                time_variant: Some(0.25),
                time_type: Some("AsTimeScale".into()),
            }
        );
        assert_eq!(
            ActorMessage::parse("SetOpacity").unwrap().command(),
            ActorCommand::SetOpacity {
                opacity: Some(0.0),
                blend_seconds: None,
                key: None
            }
        );
        assert_eq!(
            ActorMessage::parse("SetOpacity 0.000000 0.125000 {} RealTime")
                .unwrap()
                .command(),
            ActorCommand::SetOpacity {
                opacity: Some(0.0),
                blend_seconds: Some(0.125),
                key: None
            }
        );
        assert_eq!(
            ActorMessage::parse("HostSiteOpsSet ::Host {SOpBasicScopeFollow SOpTipability}")
                .unwrap()
                .args
                .len(),
            2
        );
        assert_eq!(
            ActorMessage::parse("TimerSet 0.062500 Die").unwrap().command(),
            ActorCommand::TimerSet {
                seconds: 0.0625,
                seconds_max: None,
                name: "Die".into(),
                options: Arc::from([])
            }
        );
        assert!(matches!(
            ActorMessage::parse("TimerSet 0.000000,1.500000 {Bribe Timer}").unwrap().command(),
            ActorCommand::TimerSet { seconds, seconds_max: Some(m), name, .. }
                if seconds == 0.0 && m == 1.5 && name.as_ref() == "Bribe Timer"
        ));
        assert_eq!(
            ActorMessage::parse("TimerSet $GazloweDethLazorCastTime Destroy").unwrap().command(),
            ActorCommand::Malformed
        );
        assert_eq!(
            ActorMessage::parse("AnimBracketStart BSD {} Stand,Work Death").unwrap().command(),
            ActorCommand::AnimBracketStart {
                name: "BSD".into(),
                open: None,
                content: Some("Stand,Work".into()),
                close: Some("Death".into()),
                options: Arc::from([])
            }
        );
        assert_eq!(
            ActorMessage::parse("StatusDecrement RangeAbilVis").unwrap().command(),
            ActorCommand::StatusStep {
                name: "RangeAbilVis".into(),
                delta: -1,
                options: Arc::from([])
            }
        );
        assert!(matches!(
            ActorMessage::parse("SetTintColor 225,160,25 0.000000 OneShot BaseTint")
                .unwrap()
                .command(),
            ActorCommand::SetTintColor { rgb: Some(rgb), blend_seconds: Some(b), .. }
                if (rgb[0] - 225.0 / 255.0).abs() < 1e-6 && b == 0.0
        ));
        assert_eq!(ActorMessage::parse("TimerSet Die").unwrap().command(), ActorCommand::Malformed);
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
