//! Deterministic native actor machine driven by retail ActorData scripts.
//!
//! Retail actors are event-driven state machines: gameplay (Abil/Effect/
//! Behavior/Weapon/Unit*) and actor-internal events (ActorCreation, Signal,
//! TimerExpired, AnimDone, StatusOn/Off, ActorDestruction, ActorOrphan) are
//! matched against each actor's ordered `On` entries, and the matching
//! entries send messages (Create, AnimPlay, StatusSet, SetOpacity, ...) to the
//! owning actor or to an authored `Target`.
//!
//! The machine is renderer-free and advances on game loops, so it can be
//! tested and hashed like the simulation. Anything whose retail semantics are
//! not yet confirmed from Base98785 is *not* guessed: an entry whose condition
//! cannot be evaluated is skipped and counted in [`ActorMachineStats`], so the
//! coverage gap stays visible instead of turning into plausible-looking
//! motion. Open semantic questions are listed in `OPEN_SEMANTICS`.

use hots_import::actor_script::{
    ActorCommand, ActorScript, ActorScriptEntry, ActorStateDomain, ActorStateOp, ActorTermCondition,
};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

pub const LOOPS_PER_SECOND: f32 = 16.0;
const MAX_DISPATCH_DEPTH: u32 = 48;

/// Retail behaviours this machine currently implements by an explicit
/// choice that still needs confirmation from the Base98785 decompilation.
#[allow(dead_code)]
pub const OPEN_SEMANTICS: &[&str] = &[
    "Entry conditions are evaluated live in authored order (earlier entries of the same event can change later conditions).",
    "Nested messages are processed depth-first and synchronously.",
    "Create <Actor> from an instance uses the sender as creator and host.",
    "Destroy (non-Immediate) sends ActorDestruction and removes the instance; death fades are left to the bracket/visual layer.",
    "ActorOrphan is sent to instances whose host was destroyed.",
    "SetOpacity / SetVisibility / AnimSetPausedAll with no value keep their authored None; the engine default is unresolved.",
    "Timers and AnimDone are quantised to 16 game loops per second.",
    "TimerSet min,max picks a deterministic value in the range (retail picks a client-side random one).",
    "AnimBracketStop fires BeforeClosing at once and AfterClosing after the authored close clip; a `{}` phase is skipped.",
    "ContentPlayOnce closes the bracket after one content pass; Destroy does not wait for an open bracket to close.",
    "AnimBracketExitReason is `Stop` for AnimBracketStop and `ContentPlayOnce` for an automatic close.",
    "`_Unit` resolves to the actor created with `create_unit_actor` for the sender's unit.",
    "Every applied message also raises a message-received event of the same name on the recipient (AnimPlay; AnimName X), except Signal/Create/Destroy/MessageForward.",
    "ModelSwap raises ModelSwap and then ModelSwapped immediately (no asynchronous model load).",
    "Bare SetOpacity = 0, SetVisibility = hidden, AnimSetPausedAll / AnimSetPaused = paused: derived from authored on/off pairs, not from the executable.",
    "PassChance uses a deterministic roll (retail rolls client-side).",
    "Unit-scoped gameplay events reach live actors of the involved units only: Abil/Weapon → caster, Behavior/Unit* → owner, Effect → caster and target; self-creation stays global.",
    "Ability phases: TargetingEntered → TargetOn, TargetingExited → TargetOff, PrepStarted → SourcePrepStart, Started → SourceCastStart, Ended(Finished) → SourceCastStop (+ SourceChannelStop for channel abilities), Ended(Cancelled|Interrupted) → SourceInterruptStart.",
    "A unit's main actor is the CActorUnit named like the unit (else its first CActorUnit). It is the instance its own `UnitBirth.<unit>` self-creation makes; only without such an entry is it created directly. It is destroyed after UnitDeath and its hosted actors are orphaned.",
    "UnitDeathCustomize is raised immediately before UnitDeath; a unit id that comes back after death raises UnitRevive instead of UnitBirth.",
    "UnitMovementUpdate Walk/Stand is raised on the tick a unit's velocity becomes non-zero/zero.",
    "AnimPlay length = the model clip whose tokenised name equals the properties; no exact clip but one containing the first token = unknown length (no AnimDone); none at all = AnimDone.Missing.",
    "Several tint layers multiply; each blends from white by its fade weight.",
    "A unit model shows its newest AnimPlay/bracket layer whose clip the model has; applied AnimGroups are preferred extra properties (exact `props+groups` clip first, then `props`); with no layer, groups select `Stand`/`Walk`+groups, else the baseline idle/move clip.",
    "A non-looping AnimPlay holds its last frame until AnimDone removes it; AnimSetPausedAll freezes the displayed layer at its start pose.",
    "A clip animating fewer than a quarter of the skeleton's bones (faces, hands) is an overlay: it replaces only the bones it has tracks for on top of the body layer; newer overlays win.",
    "AnimPlay rate = time variant for AsTimeScale/AsTimeScaleAbsolute, clip length / time variant for AsDuration, 1 otherwise; AnimSetTimeScale[Absolute|Global] multiplies it per name (no unit-speed coupling, Absolute = same as relative), re-basing running clocks and stretching AnimDone/bracket events.",
    "KilledByEffect tests the effect of the last damage the unit took before UnitDeath/UnitDeathCustomize.",
    "Actor placement: `At Caster` follows the caster, `At Target`/`At Effect` the target unit or point; without `At`, effect actors go to the target, other actors to the event unit; created children inherit their creator's placement.",
    "Behavior.<id>.On/Off for actors follows the behavior's enabled state (DisableValidatorArray): On when applied enabled or re-enabled, Off when disabled or removed while On.",
    "`::User` is the viewer: alliance is measured against the selected fog-of-war team, and `Self`/IsActorLocalPlayer means the selected hero's player.",
    "AnimNotifyLoopDone raises AnimLoopDone one clip length after the request and then every loop while Persistent; `::Baseline` is Walk while the unit moves, else Stand (+groups when that clip exists); its loop phase is not aligned to the rendered clip.",
];

/// Clip length lookup with the codebase's exact token rule.
pub fn clip_lookup(clips: &[(Vec<String>, f32)], properties: &str) -> AnimationLookup {
    let tokens = properties
        .split(|c: char| c == ',' || c.is_whitespace() || c == '{' || c == '}')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>();
    if clips.is_empty() || tokens.is_empty() {
        return AnimationLookup::Unknown;
    }
    if let Some((_, seconds)) = clips.iter().find(|(clip, _)| *clip == tokens) {
        return AnimationLookup::Seconds(*seconds);
    }
    if clips.iter().any(|(clip, _)| clip.first() == tokens.first()) {
        AnimationLookup::Unknown
    } else {
        AnimationLookup::Missing
    }
}

/// The layer a unit model displays, newest first: an `AnimPlay` layer or an
/// animation bracket. The renderer resolves properties against the M3.
#[derive(Debug, Clone, PartialEq)]
pub enum DisplayedAnimation {
    Play {
        properties: Arc<str>,
        started_loop: u32,
        clock_seconds: f32,
        clock_loop: u32,
        rate: f32,
        looping: bool,
        blend_in: Option<f32>,
        sequence: u64,
    },
    Bracket {
        open: Option<Arc<str>>,
        content: Option<Arc<str>>,
        close: Option<Arc<str>>,
        started_loop: u32,
        closing_loop: Option<u32>,
        clock_seconds: f32,
        clock_loop: u32,
        rate: f32,
        closing_clock: Option<f32>,
        sequence: u64,
    },
}

/// Everything the renderer needs to pose one actor's model.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimationView {
    /// Layers newest first; the renderer shows the first one its model has.
    pub layers: Vec<DisplayedAnimation>,
    /// Applied `AnimGroupApply` groups, added as preferred clip properties.
    pub groups: Vec<Arc<str>>,
    pub paused: bool,
}

impl ActorInstance {
    pub fn animation_view(&self) -> AnimationView {
        let mut layers = self
            .animations
            .iter()
            .filter(|animation| !animation.paused)
            .map(|animation| DisplayedAnimation::Play {
                properties: animation.properties.clone().unwrap_or_else(|| animation.name.clone()),
                started_loop: animation.started_loop,
                clock_seconds: animation.clock_seconds,
                clock_loop: animation.clock_loop,
                rate: animation.rate,
                looping: animation.done_loop.is_none()
                    && !animation
                        .flags
                        .as_deref()
                        .is_some_and(|flags| flags.to_ascii_lowercase().contains("nonlooping")),
                // `-1` is the authored "use the model default".
                blend_in: animation.blend_in.filter(|seconds| *seconds >= 0.0),
                sequence: animation.sequence,
            })
            .chain(self.brackets.iter().map(|bracket| DisplayedAnimation::Bracket {
                open: bracket.open.clone(),
                content: bracket.content.clone(),
                close: bracket.close.clone(),
                started_loop: bracket.started_loop,
                closing_loop: bracket.closing_loop,
                clock_seconds: bracket.clock_seconds,
                clock_loop: bracket.clock_loop,
                rate: bracket.rate,
                closing_clock: bracket.closing_clock,
                sequence: bracket.sequence,
            }))
            .collect::<Vec<_>>();
        layers.sort_by_key(|layer| std::cmp::Reverse(match layer {
            DisplayedAnimation::Play { sequence, .. } | DisplayedAnimation::Bracket { sequence, .. } => *sequence,
        }));
        AnimationView {
            layers,
            groups: self.anim_groups.clone(),
            paused: self.animations_paused == Some(true),
        }
    }
}

/// What the renderer applies from one actor instance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorRenderState {
    pub opacity: f32,
    pub visible: bool,
    pub tint: [f32; 3],
}

impl ActorInstance {
    pub fn render_state(&self, game_loop: u32) -> ActorRenderState {
        let mut tint = [1.0_f32; 3];
        for layer in &self.tints {
            let weight = layer.fade_in.value_at(game_loop).clamp(0.0, 1.0)
                * layer.clearing.map_or(1.0, |fade| fade.value_at(game_loop).clamp(0.0, 1.0));
            for (channel, value) in tint.iter_mut().zip(layer.rgb) {
                *channel *= 1.0 + (value - 1.0) * weight;
            }
        }
        ActorRenderState {
            opacity: self.opacity_at(game_loop).unwrap_or(1.0),
            visible: self.visible.unwrap_or(true),
            tint,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActorHandle(pub u32);

/// A gameplay or actor-internal event.
#[derive(Debug, Clone, PartialEq)]
pub struct ActorEvent {
    pub kind: Arc<str>,
    pub source: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    /// Subject tested by `AnimName` / `TimerName` conditions.
    pub subject: Option<Arc<str>>,
    /// Gameplay context for creation anchoring and unit-scoped conditions.
    pub caster_unit: Option<u32>,
    pub target_unit: Option<u32>,
    /// Actor that sent the message raising this event (`::Sender`).
    pub sender: Option<ActorHandle>,
    /// Units whose live actors receive this gameplay event; empty = all.
    pub scope_units: Vec<u32>,
    /// Gameplay payload tested by conditions (BehaviorCategory, ...).
    pub tags: Vec<Arc<str>>,
    /// Map point of the gameplay event (effect/cast target point).
    pub point: Option<[f32; 2]>,
}

impl ActorEvent {
    pub fn new(kind: &str, source: Option<&str>, name: Option<&str>) -> Self {
        Self {
            kind: Arc::from(kind),
            source: source.map(Arc::from),
            name: name.map(Arc::from),
            subject: None,
            caster_unit: None,
            target_unit: None,
            sender: None,
            scope_units: Vec::new(),
            tags: Vec::new(),
            point: None,
        }
    }

    pub fn with_point(mut self, point: Option<[f32; 2]>) -> Self {
        self.point = point;
        self
    }

    pub fn with_tags(mut self, tags: impl IntoIterator<Item = Arc<str>>) -> Self {
        self.tags = tags.into_iter().collect();
        self
    }

    pub fn scoped_to(mut self, units: impl IntoIterator<Item = u32>) -> Self {
        self.scope_units = units.into_iter().collect();
        self.scope_units.sort_unstable();
        self.scope_units.dedup();
        self
    }

    pub fn from_sender(mut self, sender: ActorHandle) -> Self {
        self.sender = Some(sender);
        self
    }

    pub fn with_subject(mut self, subject: &str) -> Self {
        self.subject = Some(Arc::from(subject));
        self
    }

    pub fn with_units(mut self, caster: Option<u32>, target: Option<u32>) -> Self {
        self.caster_unit = caster;
        self.target_unit = target;
        self
    }
}

/// Animation length lookup supplied by the model layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnimationLookup {
    Seconds(f32),
    Looping,
    Missing,
    Unknown,
}

/// Host services the machine cannot answer by itself.
pub trait ActorHost {
    fn script(&self, actor_id: &str) -> Option<Arc<ActorScript>>;
    /// Gameplay-side conditions (`ValidateUnit`, `ValidatePlayer`,
    /// `UnitWalking`, ...). `None` means "not supported yet".
    fn condition(&self, _instance: &ActorInstance, _condition: &ActorTermCondition) -> Option<bool> {
        None
    }
    fn animation(&self, _instance: &ActorInstance, _properties: &str) -> AnimationLookup {
        AnimationLookup::Unknown
    }
    /// Whether the actor's unit is walking (baseline Walk vs Stand).
    fn is_moving(&self, _instance: &ActorInstance) -> Option<bool> {
        None
    }
    /// Scene queries (`QueryRegion`, `QueryPersistent`, ...). Returns `true`
    /// when the host answered the query.
    fn query(&self, _instance: &ActorInstance, _entry: &ActorScriptEntry) -> bool {
        false
    }
}

/// Presentation state recorded for render/audio/UI consumers.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedState {
    pub domain: ActorStateDomain,
    pub verb: Arc<str>,
    pub args: Arc<[Arc<str>]>,
    pub game_loop: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveAnimation {
    /// Machine-wide start order; the newest layer is displayed.
    pub sequence: u64,
    /// Playback clock: clip seconds reached at `clock_loop`, advancing at
    /// `rate` clip seconds per game second.
    pub clock_seconds: f32,
    pub clock_loop: u32,
    pub rate: f32,
    /// Rate authored by the AnimPlay itself (time variant), before
    /// AnimSetTimeScale.
    pub play_rate: f32,
    pub paused: bool,
    pub name: Arc<str>,
    pub properties: Option<Arc<str>>,
    pub flags: Option<Arc<str>>,
    pub started_loop: u32,
    pub done_loop: Option<u32>,
    pub blend_in: Option<f32>,
    pub time_variant: Option<f32>,
    pub time_type: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveBracket {
    pub sequence: u64,
    /// Bracket clock in clip seconds since the bracket started.
    pub clock_seconds: f32,
    pub clock_loop: u32,
    pub rate: f32,
    /// Bracket clock value when closing began.
    pub closing_clock: Option<f32>,
    pub name: Arc<str>,
    pub open: Option<Arc<str>>,
    pub content: Option<Arc<str>>,
    pub close: Option<Arc<str>>,
    pub options: Arc<[Arc<str>]>,
    pub started_loop: u32,
    pub closing_loop: Option<u32>,
    pub exit_reason: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledEvent {
    pub due: u32,
    pub sequence: u64,
    pub event: ActorEvent,
}

const BRACKET_AUTO_CLOSE: &str = "__BracketAutoClose";
const LOOP_NOTIFY: &str = "__AnimLoopNotify";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fade {
    pub from: f32,
    pub to: f32,
    pub start_loop: u32,
    pub loops: u32,
}

impl Fade {
    pub fn value_at(&self, game_loop: u32) -> f32 {
        if self.loops == 0 || game_loop >= self.start_loop + self.loops {
            return self.to;
        }
        let t = game_loop.saturating_sub(self.start_loop) as f32 / self.loops as f32;
        self.from + (self.to - self.from) * t
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TintLayer {
    pub key: Option<Arc<str>>,
    pub rgb: [f32; 3],
    pub fade_in: Fade,
    pub clearing: Option<Fade>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActorInstance {
    pub handle: ActorHandle,
    pub actor_id: Arc<str>,
    pub script: Arc<ActorScript>,
    pub creator: Option<ActorHandle>,
    pub host: Option<ActorHandle>,
    pub unit: Option<u32>,
    pub anchor: Option<Arc<str>>,
    /// Unit the actor is placed on (its site follows that unit).
    pub follow_unit: Option<u32>,
    /// Map point of an actor placed on the ground (no followed unit).
    pub point: Option<[f32; 2]>,
    pub created_loop: u32,
    pub statuses: BTreeMap<String, (Arc<str>, i32)>,
    pub timers: BTreeMap<String, (Arc<str>, u32)>,
    pub animations: Vec<ActiveAnimation>,
    pub anim_groups: Vec<Arc<str>>,
    pub animations_paused: Option<bool>,
    pub opacity: BTreeMap<String, Fade>,
    pub visible: Option<bool>,
    pub tints: Vec<TintLayer>,
    pub textures: Vec<Arc<str>>,
    pub model_swap: Option<(Arc<str>, Option<i32>)>,
    pub materials: Vec<Arc<str>>,
    pub scale: Option<([f32; 3], Fade)>,
    pub refs: BTreeMap<String, ActorHandle>,
    pub brackets: Vec<ActiveBracket>,
    pub scheduled: Vec<ScheduledEvent>,
    pub aliases: Vec<Arc<str>>,
    pub is_unit_actor: bool,
    /// AnimSetTimeScale per animation/bracket name (lowercase); `*` = all.
    pub time_scales: BTreeMap<String, f32>,
    /// Animations (lowercase name, `::baseline` included) whose loop ends
    /// raise `AnimLoopDone`; value = persistent.
    pub loop_notify: BTreeMap<String, bool>,
    pub orphaned: bool,
    pub site_ops: Arc<[Arc<str>]>,
    pub presentation: BTreeMap<String, RecordedState>,
}

fn clock_at(clock_seconds: f32, clock_loop: u32, rate: f32, game_loop: u32) -> f32 {
    clock_seconds + game_loop.saturating_sub(clock_loop) as f32 / LOOPS_PER_SECOND * rate
}

impl ActiveAnimation {
    pub fn clip_seconds_at(&self, game_loop: u32) -> f32 {
        clock_at(self.clock_seconds, self.clock_loop, self.rate, game_loop)
    }
}

impl ActiveBracket {
    pub fn clip_seconds_at(&self, game_loop: u32) -> f32 {
        clock_at(self.clock_seconds, self.clock_loop, self.rate, game_loop)
    }
}

/// Loops needed to play `clip_seconds` at `rate` (clamped for tiny rates).
fn loops_at_rate(clip_seconds: f32, rate: f32) -> u32 {
    seconds_to_loops(clip_seconds / rate.max(0.000_1)).min(u32::MAX / 2)
}

impl ActorInstance {
    pub fn time_scale(&self, name: &str) -> f32 {
        let named = self.time_scales.get(&name.to_ascii_lowercase()).copied().unwrap_or(1.0);
        let all = self.time_scales.get("*").copied().unwrap_or(1.0);
        (named * all).max(0.0)
    }

    pub fn status(&self, name: &str) -> i32 {
        self.statuses
            .get(&name.to_ascii_lowercase())
            .map_or(0, |(_, value)| *value)
    }

    pub fn has_alias(&self, alias: &str) -> bool {
        self.aliases.iter().any(|candidate| candidate.eq_ignore_ascii_case(alias))
    }

    pub fn bracket(&self, name: &str) -> Option<&ActiveBracket> {
        self.brackets.iter().find(|bracket| bracket.name.eq_ignore_ascii_case(name))
    }

    pub fn is_playing(&self, name: &str) -> bool {
        self.animations
            .iter()
            .any(|animation| animation.name.eq_ignore_ascii_case(name))
    }

    /// Product of all keyed opacity channels, `None` when never authored.
    pub fn opacity_at(&self, game_loop: u32) -> Option<f32> {
        (!self.opacity.is_empty()).then(|| {
            self.opacity
                .values()
                .map(|fade| fade.value_at(game_loop).clamp(0.0, 1.0))
                .product()
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActorMachineStats {
    pub dispatched_events: u64,
    pub executed_messages: u64,
    pub unresolved_conditions: BTreeMap<String, u64>,
    pub unresolved_targets: BTreeMap<String, u64>,
    pub unhandled_verbs: BTreeMap<String, u64>,
    pub malformed_messages: u64,
    pub depth_limit_hits: u64,
    pub recorded_messages: u64,
    pub unanswered_host_queries: u64,
}

fn bump(map: &mut BTreeMap<String, u64>, key: &str) {
    *map.entry(key.to_string()).or_default() += 1;
}

fn seconds_to_loops(seconds: f32) -> u32 {
    (seconds.max(0.0) * LOOPS_PER_SECOND)
        .round()
        .clamp(0.0, u32::MAX as f32) as u32
}

/// Actor types that create themselves in response to an event head.
#[derive(Debug, Clone, Default)]
pub struct ActorCreationIndex {
    by_kind: HashMap<String, Vec<Arc<str>>>,
}

impl ActorCreationIndex {
    pub fn build<'a>(scripts: impl IntoIterator<Item = &'a ActorScript>) -> Self {
        let mut by_kind = HashMap::<String, Vec<Arc<str>>>::new();
        for script in scripts {
            let mut kinds = script
                .entries
                .iter()
                .filter(|entry| is_self_creation(script, entry))
                .filter_map(|entry| entry.terms.event.as_ref())
                .map(|event| event.kind.to_ascii_lowercase())
                .collect::<Vec<_>>();
            kinds.sort_unstable();
            kinds.dedup();
            for kind in kinds {
                by_kind.entry(kind).or_default().push(script.actor_id.clone());
            }
        }
        for ids in by_kind.values_mut() {
            ids.sort_unstable();
        }
        Self { by_kind }
    }

    fn candidates(&self, kind: &str) -> &[Arc<str>] {
        self.by_kind
            .get(&kind.to_ascii_lowercase())
            .map_or(&[], Vec::as_slice)
    }
}

fn is_self_creation(script: &ActorScript, entry: &ActorScriptEntry) -> bool {
    entry.target.is_none()
        && matches!(&entry.command, ActorCommand::Create { actor, .. }
            if actor.as_deref().is_none_or(|actor| actor.eq_ignore_ascii_case(&script.actor_id)))
}

/// All retail actor scripts of a catalog plus the self-creation index; the
/// shared, immutable input of every [`ActorMachine`] in a session.
pub struct ActorScriptLibrary {
    scripts: HashMap<String, Arc<ActorScript>>,
    pub creation_index: ActorCreationIndex,
}

impl ActorScriptLibrary {
    pub fn from_resolver(resolver: &hots_import::CatalogResolver) -> Self {
        // Resolving ~30k actor scripts is independent per id and read-only on
        // the resolver, so it is split over scoped threads. Chunks are joined
        // in id order before collecting, which keeps the sequential
        // last-insert-wins result for ids sharing a lowercase actor id.
        let ids = resolver.actor_script_ids();
        // Same budget as the scene loader's other CPU workers.
        let workers = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(1)
            .saturating_sub(2)
            .clamp(1, 4);
        let chunk_len = ids.len().div_ceil(workers).max(1);
        let resolved = std::thread::scope(|scope| {
            let handles = ids
                .chunks(chunk_len)
                .map(|chunk| {
                    scope.spawn(move || {
                        crate::scene::lower_current_thread_priority();
                        chunk
                            .iter()
                            .filter_map(|id| resolver.actor_script(id))
                            .collect::<Vec<_>>()
                    })
                })
                .collect::<Vec<_>>();
            handles
                .into_iter()
                .flat_map(|handle| handle.join().expect("actor script worker panicked"))
                .collect::<Vec<_>>()
        });
        let scripts = resolved
            .into_iter()
            .map(|script| (script.actor_id.to_ascii_lowercase(), Arc::new(script)))
            .collect::<HashMap<_, _>>();
        let creation_index = ActorCreationIndex::build(scripts.values().map(|script| script.as_ref()));
        Self { scripts, creation_index }
    }

    pub fn script(&self, actor_id: &str) -> Option<Arc<ActorScript>> {
        self.scripts.get(&actor_id.to_ascii_lowercase()).cloned()
    }

    pub fn len(&self) -> usize {
        self.scripts.len()
    }

    /// Actors the machine can create for a session: unit main actors, actors
    /// whose self-creation names one of `event_ids` (abilities, effects,
    /// behaviors, unit types), and everything they `Create` (also through
    /// `EventMacroRun`). Returns (actor, number of distinct seeds reaching
    /// it) in breadth-first order, parents before the actors they create.
    pub fn reachable_actors(
        &self,
        unit_actors: &[Arc<str>],
        event_ids: &std::collections::HashSet<String>,
    ) -> Vec<(Arc<str>, usize)> {
        let mut seeds = unit_actors.to_vec();
        let mut ids = self.scripts.keys().collect::<Vec<_>>();
        ids.sort_unstable();
        for id in ids {
            let script = &self.scripts[id];
            let seeded = script.entries.iter().any(|entry| {
                is_self_creation(script, entry)
                    && entry.terms.event.as_ref().is_some_and(|event| {
                        event.source.as_deref().is_some_and(|source| event_ids.contains(&source.to_ascii_lowercase()))
                    })
            });
            if seeded {
                seeds.push(script.actor_id.clone());
            }
        }
        let mut reach = HashMap::<String, (Arc<str>, std::collections::HashSet<usize>)>::new();
        let mut order = Vec::<String>::new();
        for (seed_index, seed) in seeds.iter().enumerate() {
            let mut queue = std::collections::VecDeque::from([seed.clone()]);
            let mut seen = std::collections::HashSet::<String>::new();
            while let Some(actor) = queue.pop_front() {
                let key = actor.to_ascii_lowercase();
                if !seen.insert(key.clone()) {
                    continue;
                }
                let Some(script) = self.scripts.get(&key) else {
                    continue;
                };
                let entry = reach.entry(key.clone()).or_insert_with(|| {
                    order.push(key.clone());
                    (script.actor_id.clone(), Default::default())
                });
                entry.1.insert(seed_index);
                let mut created = Vec::new();
                for message in script.entries.iter() {
                    match &message.command {
                        ActorCommand::Create { actor: Some(child), .. } => created.push(child.clone()),
                        ActorCommand::EventMacroRun { macro_id } => {
                            if let Some(runnable) = self.scripts.get(&macro_id.to_ascii_lowercase()) {
                                for inner in runnable.entries.iter() {
                                    if let ActorCommand::Create { actor: Some(child), .. } = &inner.command {
                                        created.push(child.clone());
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                queue.extend(created);
            }
        }
        order
            .into_iter()
            .filter_map(|key| reach.remove(&key))
            .map(|(actor, seeds)| (actor, seeds.len()))
            .collect()
    }

    /// Main actor of a unit: the CActorUnit named like the unit, else the
    /// first CActorUnit among `candidates` (the unit's declared actors).
    pub fn unit_main_actor(&self, unit_id: &str, candidates: &[Arc<str>]) -> Option<Arc<str>> {
        let is_unit_actor = |id: &str| {
            self.script(id)
                .is_some_and(|script| {
                    script.class.eq_ignore_ascii_case("CActorUnit")
                        || script.class.eq_ignore_ascii_case("CActorMissile")
                })
        };
        if is_unit_actor(unit_id) {
            return self.script(unit_id).map(|script| script.actor_id.clone());
        }
        candidates.iter().find(|id| is_unit_actor(id)).cloned()
    }
}

/// Everything the gameplay runtime keeps for the actor layer.
pub struct ActorMachineRuntime {
    pub library: Arc<ActorScriptLibrary>,
    pub machine: ActorMachine,
    /// Stable CAbil link → ability id (actor events name abilities by id).
    pub ability_ids: HashMap<u32, Arc<str>>,
    /// Unit catalog id (lowercase) → main CActorUnit id.
    pub unit_actor_ids: HashMap<String, Arc<str>>,
    /// Units the machine has seen alive (birth/death diffing).
    pub known_units: std::collections::BTreeSet<u32>,
    /// Units that died and may come back (UnitRevive instead of UnitBirth).
    pub dead_units: std::collections::BTreeSet<u32>,
    /// Units currently moving (UnitMovementUpdate Walk/Stand transitions).
    pub moving_units: std::collections::BTreeSet<u32>,
    /// Behavior id (lowercase) → authored BehaviorCategories.
    pub behavior_categories: HashMap<String, Arc<[Arc<str>]>>,
    /// Actor id (lowercase) → its model's clips (tokenised name, seconds),
    /// installed after the scene upload resolved the actor models.
    pub clip_lengths: Arc<HashMap<String, Arc<[(Vec<String>, f32)]>>>,
    /// Last logged (visible, opacity percent) per unit actor, for diagnostics.
    pub logged_unit_render: HashMap<u32, (bool, u8)>,
    /// Last logged displayed animation layer per unit actor.
    pub logged_unit_layer: HashMap<u32, String>,
    /// Viewer perspective (`::User`): the team whose eyes the scene uses and
    /// the hero treated as the local player's unit.
    pub viewer_team: Option<u8>,
    pub local_unit: Option<u32>,
    /// Effect of the last damage each unit took (KilledByEffect at death).
    pub last_damage_effect: HashMap<u32, Arc<str>>,
    /// (unit, behavior id lowercase) whose `Behavior.<id>.On` the actors
    /// received: a behavior disabled by its DisableValidatorArray is not On
    /// for actors until it becomes enabled.
    pub behavior_on: std::collections::HashSet<(u32, String)>,
}

impl ActorMachineRuntime {
    pub fn new(
        library: Arc<ActorScriptLibrary>,
        ability_ids: HashMap<u32, Arc<str>>,
        unit_actor_ids: HashMap<String, Arc<str>>,
    ) -> Self {
        let machine = ActorMachine::new(library.creation_index.clone());
        Self {
            library,
            machine,
            ability_ids,
            unit_actor_ids,
            known_units: Default::default(),
            dead_units: Default::default(),
            moving_units: Default::default(),
            behavior_categories: HashMap::new(),
            clip_lengths: Arc::new(HashMap::new()),
            logged_unit_render: HashMap::new(),
            logged_unit_layer: HashMap::new(),
            viewer_team: None,
            local_unit: None,
            last_damage_effect: HashMap::new(),
            behavior_on: Default::default(),
        }
    }
}

pub struct ActorMachine {
    instances: BTreeMap<ActorHandle, ActorInstance>,
    next_handle: u32,
    next_sequence: u64,
    /// Placement for the next top-level creation (set by `dispatch`).
    pending_placement: Option<(Option<u32>, Option<[f32; 2]>)>,
    game_loop: u32,
    creation_index: ActorCreationIndex,
    pub stats: ActorMachineStats,
}

/// Where a message from an entry goes.
enum Recipients {
    Handles(Vec<ActorHandle>),
    Unresolved,
}

impl ActorMachine {
    pub fn new(creation_index: ActorCreationIndex) -> Self {
        Self {
            instances: BTreeMap::new(),
            next_handle: 1,
            next_sequence: 1,
            pending_placement: None,
            game_loop: 0,
            creation_index,
            stats: ActorMachineStats::default(),
        }
    }

    pub fn game_loop(&self) -> u32 {
        self.game_loop
    }

    pub fn instances(&self) -> impl Iterator<Item = &ActorInstance> {
        self.instances.values()
    }

    pub fn instance(&self, handle: ActorHandle) -> Option<&ActorInstance> {
        self.instances.get(&handle)
    }

    pub fn find(&self, actor_id: &str) -> impl Iterator<Item = &ActorInstance> + '_ {
        let actor_id = actor_id.to_ascii_lowercase();
        self.instances
            .values()
            .filter(move |instance| instance.actor_id.to_ascii_lowercase() == actor_id)
    }

    /// Explicitly create an actor (e.g. a unit's main actor at unit birth).
    pub fn create(
        &mut self,
        host: &dyn ActorHost,
        actor_id: &str,
        unit: Option<u32>,
        creator: Option<ActorHandle>,
    ) -> Option<ActorHandle> {
        self.create_inner(host, actor_id, unit, creator, None, 0)
    }

    /// Create a unit's main actor; it answers `_Unit` for that unit.
    pub fn create_unit_actor(&mut self, host: &dyn ActorHost, actor_id: &str, unit: u32) -> Option<ActorHandle> {
        let script = host.script(actor_id)?;
        let handle = ActorHandle(self.next_handle);
        self.next_handle = self.next_handle.wrapping_add(1).max(1);
        let mut instance = self.probe_instance(&script, &ActorEvent::new("ActorCreation", None, None));
        instance.handle = handle;
        instance.unit = Some(unit);
        instance.follow_unit = Some(unit);
        instance.is_unit_actor = true;
        self.instances.insert(handle, instance);
        let event = ActorEvent::new("ActorCreation", Some(&script.actor_id), None);
        self.deliver(host, handle, &event, 1);
        Some(handle)
    }

    /// Broadcast a gameplay event: live instances react, and actor types
    /// whose script self-creates on it are instantiated first.
    pub fn dispatch(&mut self, host: &dyn ActorHost, event: &ActorEvent) {
        self.stats.dispatched_events += 1;
        let live = self.instances.keys().copied().collect::<Vec<_>>();
        let candidates = self.creation_index.candidates(&event.kind).to_vec();
        for actor_id in candidates {
            let Some(script) = host.script(&actor_id) else {
                continue;
            };
            let creating_entry = script.entries.iter().find(|entry| {
                is_self_creation(&script, entry)
                    && entry.terms.event.as_ref().is_some_and(|pattern| {
                        pattern.matches(&event.kind, event.source.as_deref(), event.name.as_deref())
                    })
            });
            let Some(entry) = creating_entry else {
                continue;
            };
            let probe = self.probe_instance(&script, event);
            if !self.conditions_pass(host, &probe, entry, event) {
                continue;
            }
            let anchor_name = entry.terms.anchor().map(str::to_ascii_lowercase);
            let effect_event = event.kind.eq_ignore_ascii_case("Effect");
            // Placement: `At Caster` follows the caster; `At Target` follows
            // the target unit, else sits on the target point; without `At`,
            // effect actors go to the target (unit or point) and ability,
            // behavior and unit actors to the event's unit.
            let (unit, follow, point) = match anchor_name.as_deref() {
                Some("caster") | Some("source") => (event.caster_unit, event.caster_unit, None),
                Some("target") | Some("effect") => (
                    event.target_unit.or(event.caster_unit),
                    event.target_unit,
                    event.target_unit.is_none().then_some(event.point).flatten(),
                ),
                _ if effect_event => (
                    event.target_unit.or(event.caster_unit),
                    event.target_unit,
                    event.target_unit.is_none().then_some(event.point).flatten(),
                ),
                _ => {
                    let unit = event.target_unit.or(event.caster_unit);
                    (unit, unit, unit.is_none().then_some(event.point).flatten())
                }
            };
            let anchor = entry.terms.anchor().map(Arc::from);
            // Placed before ActorCreation runs so created children inherit it.
            self.pending_placement = Some((follow, point.or(follow.is_none().then_some(event.point).flatten())));
            self.create_inner(host, &actor_id, unit, None, anchor, 0);
            self.pending_placement = None;
        }
        for handle in live {
            let in_scope = event.scope_units.is_empty()
                || self
                    .instances
                    .get(&handle)
                    .and_then(|instance| instance.unit)
                    .is_some_and(|unit| event.scope_units.contains(&unit));
            if in_scope {
                self.deliver(host, handle, event, 0);
            }
        }
    }

    /// Destroy every live actor bound to `unit` (after its UnitDeath).
    pub fn destroy_unit_actors(&mut self, host: &dyn ActorHost, unit: u32) {
        let handles = self
            .instances
            .values()
            .filter(|instance| instance.is_unit_actor && instance.unit == Some(unit))
            .map(|instance| instance.handle)
            .collect::<Vec<_>>();
        for handle in handles {
            self.remove_instance(host, handle, 0);
        }
    }

    /// ActorDestruction to the instance, removal, ActorOrphan to its hosted
    /// children.
    fn remove_instance(&mut self, host: &dyn ActorHost, handle: ActorHandle, depth: u32) {
        let Some(actor_id) = self.instances.get(&handle).map(|i| i.actor_id.clone()) else {
            return;
        };
        let destruction = ActorEvent::new("ActorDestruction", Some(&actor_id), None);
        self.deliver(host, handle, &destruction, depth + 1);
        self.instances.remove(&handle);
        let orphans = self
            .instances
            .values()
            .filter(|instance| instance.host == Some(handle))
            .map(|instance| instance.handle)
            .collect::<Vec<_>>();
        for orphan in orphans {
            if let Some(instance) = self.instances.get_mut(&orphan) {
                instance.host = None;
                instance.orphaned = true;
            }
            let event = ActorEvent::new("ActorOrphan", Some(&actor_id), None);
            self.deliver(host, orphan, &event, depth + 1);
        }
    }

    /// Mark the instance of `actor_id` that UnitBirth just created for `unit`
    /// as that unit's main actor. Returns false when there is none.
    pub fn adopt_unit_actor(&mut self, actor_id: &str, unit: u32) -> bool {
        let game_loop = self.game_loop;
        let Some(handle) = self
            .instances
            .values()
            .filter(|instance| {
                instance.unit == Some(unit)
                    && instance.created_loop == game_loop
                    && instance.actor_id.eq_ignore_ascii_case(actor_id)
            })
            .map(|instance| instance.handle)
            .min()
        else {
            return false;
        };
        if let Some(instance) = self.instances.get_mut(&handle) {
            instance.is_unit_actor = true;
            instance.follow_unit = Some(unit);
        }
        true
    }

    /// Newest live instance of `actor_id` created on `game_loop`, preferring
    /// one bound to any of `units`.
    pub fn newest_instance(&self, actor_id: &str, game_loop: u32, units: &[Option<u32>]) -> Option<ActorHandle> {
        let candidates = self
            .instances
            .values()
            .filter(|instance| instance.created_loop == game_loop && instance.actor_id.eq_ignore_ascii_case(actor_id))
            .collect::<Vec<_>>();
        candidates
            .iter()
            .filter(|instance| instance.unit.is_some() && units.contains(&instance.unit))
            .map(|instance| instance.handle)
            .max()
            .or_else(|| candidates.iter().map(|instance| instance.handle).max())
    }

    /// Main actor of a unit.
    pub fn unit_actor(&self, unit: u32) -> Option<&ActorInstance> {
        self.instances
            .values()
            .find(|instance| instance.is_unit_actor && instance.unit == Some(unit))
    }

    pub fn has_unit_actor(&self, unit: u32) -> bool {
        self.instances
            .values()
            .any(|instance| instance.is_unit_actor && instance.unit == Some(unit))
    }

    /// Advance to `game_loop`, firing expired timers and finished animations
    /// in deterministic (loop, handle, name) order.
    pub fn advance_to(&mut self, host: &dyn ActorHost, game_loop: u32) {
        loop {
            let next = self
                .instances
                .values()
                .flat_map(|instance| {
                    let timers = instance.timers.values().map(move |(name, due)| {
                        (*due, instance.handle, 0u8, name.clone())
                    });
                    let anims = instance.animations.iter().filter_map(move |animation| {
                        animation
                            .done_loop
                            .map(|due| (due, instance.handle, 1u8, animation.name.clone()))
                    });
                    let scheduled = instance.scheduled.iter().map(move |scheduled| {
                        (
                            scheduled.due,
                            instance.handle,
                            2u8,
                            Arc::<str>::from(format!("{:020}", scheduled.sequence)),
                        )
                    });
                    timers.chain(anims).chain(scheduled)
                })
                .filter(|(due, ..)| *due <= game_loop)
                .min_by(|a, b| (a.0, a.1, a.2, a.3.as_ref()).cmp(&(b.0, b.1, b.2, b.3.as_ref())));
            let Some((due, handle, kind, name)) = next else {
                break;
            };
            self.game_loop = self.game_loop.max(due);
            let Some(instance) = self.instances.get_mut(&handle) else {
                continue;
            };
            if kind == 2 {
                let sequence = name.parse::<u64>().unwrap_or_default();
                let Some(index) = instance.scheduled.iter().position(|s| s.sequence == sequence) else {
                    continue;
                };
                let scheduled = instance.scheduled.remove(index);
                if scheduled.event.kind.as_ref() == LOOP_NOTIFY {
                    let Some(name) = scheduled.event.subject.clone() else {
                        continue;
                    };
                    let key = name.to_ascii_lowercase();
                    let Some(instance) = self.instances.get(&handle) else {
                        continue;
                    };
                    let Some(persistent) = instance.loop_notify.get(&key).copied() else {
                        continue;
                    };
                    let actor_id = instance.actor_id.clone();
                    if !persistent {
                        if let Some(instance) = self.instances.get_mut(&handle) {
                            instance.loop_notify.remove(&key);
                        }
                    }
                    let done = ActorEvent::new("AnimLoopDone", Some(&actor_id), None).with_subject(&name);
                    self.deliver(host, handle, &done, 0);
                    let still = self
                        .instances
                        .get(&handle)
                        .is_some_and(|instance| instance.loop_notify.contains_key(&key));
                    if still {
                        self.schedule_loop_notify(host, handle, &name);
                    }
                } else if scheduled.event.kind.as_ref() == BRACKET_AUTO_CLOSE {
                    if let Some(bracket) = scheduled.event.subject.as_deref() {
                        self.close_bracket(host, handle, bracket, "ContentPlayOnce", 0);
                    }
                } else {
                    let after_closing = scheduled.event.kind.eq_ignore_ascii_case("AnimBracketState")
                        && scheduled.event.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("AfterClosing"));
                    self.deliver(host, handle, &scheduled.event, 0);
                    if after_closing {
                        if let (Some(instance), Some(bracket)) =
                            (self.instances.get_mut(&handle), scheduled.event.subject.as_deref())
                        {
                            instance.brackets.retain(|b| !b.name.eq_ignore_ascii_case(bracket));
                        }
                    }
                }
                continue;
            }
            let event = if kind == 0 {
                instance.timers.remove(&name.to_ascii_lowercase());
                ActorEvent::new("TimerExpired", Some(&instance.actor_id), None).with_subject(&name)
            } else {
                instance
                    .animations
                    .retain(|animation| !animation.name.eq_ignore_ascii_case(&name));
                ActorEvent::new("AnimDone", Some(&instance.actor_id), Some("Complete"))
                    .with_subject(&name)
            };
            self.deliver(host, handle, &event, 0);
        }
        self.game_loop = self.game_loop.max(game_loop);
    }

    fn probe_instance(&self, script: &Arc<ActorScript>, event: &ActorEvent) -> ActorInstance {
        ActorInstance {
            handle: ActorHandle(0),
            actor_id: script.actor_id.clone(),
            script: script.clone(),
            creator: None,
            host: None,
            unit: event.target_unit.or(event.caster_unit),
            anchor: None,
            follow_unit: None,
            point: event.point,
            created_loop: self.game_loop,
            statuses: BTreeMap::new(),
            timers: BTreeMap::new(),
            animations: Vec::new(),
            anim_groups: Vec::new(),
            animations_paused: None,
            opacity: BTreeMap::new(),
            visible: None,
            tints: Vec::new(),
            textures: Vec::new(),
            model_swap: None,
            materials: Vec::new(),
            scale: None,
            refs: BTreeMap::new(),
            brackets: Vec::new(),
            scheduled: Vec::new(),
            aliases: script.aliases.to_vec(),
            is_unit_actor: false,
            time_scales: BTreeMap::new(),
            loop_notify: BTreeMap::new(),
            orphaned: false,
            site_ops: Arc::from([]),
            presentation: BTreeMap::new(),
        }
    }

    fn create_inner(
        &mut self,
        host: &dyn ActorHost,
        actor_id: &str,
        unit: Option<u32>,
        creator: Option<ActorHandle>,
        anchor: Option<Arc<str>>,
        depth: u32,
    ) -> Option<ActorHandle> {
        let script = host.script(actor_id)?;
        let handle = ActorHandle(self.next_handle);
        self.next_handle = self.next_handle.wrapping_add(1).max(1);
        let unit = unit.or_else(|| creator.and_then(|c| self.instances.get(&c)).and_then(|c| c.unit));
        let mut instance = self.probe_instance(&script, &ActorEvent::new("ActorCreation", None, None));
        instance.handle = handle;
        instance.creator = creator;
        instance.host = creator;
        instance.unit = unit;
        instance.anchor = anchor;
        if let Some(creator) = creator.and_then(|creator| self.instances.get(&creator)) {
            instance.follow_unit = creator.follow_unit;
            instance.point = creator.point;
        } else if let Some((follow, point)) = self.pending_placement.take() {
            instance.follow_unit = follow;
            instance.point = point;
        }
        self.instances.insert(handle, instance);
        let event = ActorEvent::new("ActorCreation", Some(&script.actor_id), None);
        self.deliver(host, handle, &event, depth + 1);
        Some(handle)
    }

    fn conditions_pass(
        &mut self,
        host: &dyn ActorHost,
        instance: &ActorInstance,
        entry: &ActorScriptEntry,
        event: &ActorEvent,
    ) -> bool {
        for condition in entry.terms.conditions.iter() {
            let value = match self.local_condition(instance, condition, event) {
                LocalCondition::Value(value) => Some(value),
                LocalCondition::Ignore => continue,
                LocalCondition::Host => host.condition(instance, condition),
            };
            match value {
                Some(value) if value != condition.negated => {}
                Some(_) => return false,
                None => {
                    let key = format!("{}{}", if condition.negated { "!" } else { "" }, condition.head);
                    bump(&mut self.stats.unresolved_conditions, &key);
                    return false;
                }
            }
        }
        true
    }

    fn local_condition(
        &self,
        instance: &ActorInstance,
        condition: &ActorTermCondition,
        event: &ActorEvent,
    ) -> LocalCondition {
        let head = condition.head.to_ascii_lowercase();
        let subject_is = |value: Option<&str>| {
            LocalCondition::Value(match (value, event.subject.as_deref()) {
                (Some(value), Some(subject)) => value.eq_ignore_ascii_case(subject),
                _ => false,
            })
        };
        match head.as_str() {
            "at" => LocalCondition::Ignore,
            "timername" | "animname" => subject_is(condition.arg(0)),
            "hasstatus" => match condition.arg(0) {
                Some(name) => LocalCondition::Value(instance.status(name) != 0),
                None => LocalCondition::Host,
            },
            "isstatus" if condition.args.len() == 2 => {
                match (condition.arg(0), condition.arg(1).and_then(|v| v.parse::<f32>().ok())) {
                    (Some(name), Some(value)) => {
                        LocalCondition::Value(instance.status(name) == value as i32)
                    }
                    _ => LocalCondition::Host,
                }
            }
            "animplaying" | "animplayingname" if condition.args.len() == 1 => match condition.arg(0) {
                Some(name) => LocalCondition::Value(instance.is_playing(name)),
                None => LocalCondition::Host,
            },
            "animplaying" | "animis" if condition.args.len() == 2 => {
                match (condition.arg(0), condition.arg(1)) {
                    (Some(name), Some(properties)) => LocalCondition::Value(instance.animations.iter().any(|a| {
                        a.name.eq_ignore_ascii_case(name)
                            && a.properties.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(properties))
                    })),
                    _ => LocalCondition::Host,
                }
            }
            "animplayingprops" => match condition.arg(0) {
                Some(property) => LocalCondition::Value(instance.animations.iter().any(|a| {
                    a.properties
                        .as_deref()
                        .is_some_and(|p| p.split(',').any(|part| part.trim().eq_ignore_ascii_case(property)))
                })),
                None => LocalCondition::Host,
            },
            "isknownas" => match condition.arg(0) {
                Some(name) => LocalCondition::Value(instance.has_alias(name) || instance.actor_id.eq_ignore_ascii_case(name)),
                None => LocalCondition::Host,
            },
            "scopecontains" => match condition.arg(0) {
                Some(alias) => LocalCondition::Value(self.instances.values().any(|other| {
                    instance.unit.is_some() && other.unit == instance.unit && other.has_alias(alias)
                })),
                None => LocalCondition::Host,
            },
            "orphaned" => LocalCondition::Value(instance.orphaned),
            // `KilledByEffect {EffectA EffectB}`: the UnitDeath payload carries
            // the effect of the killing damage.
            "killedbyeffect" => {
                let listed = condition
                    .args
                    .iter()
                    .flat_map(|arg| arg.trim_start_matches('{').trim_end_matches('}').split_whitespace())
                    .collect::<Vec<_>>();
                if listed.is_empty() {
                    LocalCondition::Host
                } else {
                    LocalCondition::Value(
                        event.tags.iter().any(|tag| listed.iter().any(|effect| tag.eq_ignore_ascii_case(effect))),
                    )
                }
            }
            "behaviorcategory" => match condition.arg(0) {
                Some(category) => LocalCondition::Value(event.tags.iter().any(|tag| tag.eq_ignore_ascii_case(category))),
                None => LocalCondition::Host,
            },
            "gametime" => match (condition.arg(0), condition.arg(1).and_then(|v| v.parse::<f32>().ok())) {
                (Some(op), Some(value)) => {
                    let now = self.game_loop as f32 / LOOPS_PER_SECOND;
                    match op.to_ascii_uppercase().as_str() {
                        "EQ" => LocalCondition::Value(now == value),
                        "NE" => LocalCondition::Value(now != value),
                        "LT" => LocalCondition::Value(now < value),
                        "LE" => LocalCondition::Value(now <= value),
                        "GT" => LocalCondition::Value(now > value),
                        "GE" => LocalCondition::Value(now >= value),
                        _ => LocalCondition::Host,
                    }
                }
                _ => LocalCondition::Host,
            },
            "passchance" => match condition.arg(0).and_then(|v| v.parse::<f32>().ok()) {
                Some(percent) => LocalCondition::Value(
                    deterministic_fraction(instance.handle.0, &event.kind, self.game_loop) * 100.0 < percent,
                ),
                None => LocalCondition::Host,
            },
            "refequals" => match (condition.arg(0), condition.arg(1)) {
                (Some(left), Some(right)) => {
                    let resolve = |target: &str| match self.recipients(instance.handle, Some(target), event) {
                        Recipients::Handles(handles) if handles.len() == 1 => Some(handles[0]),
                        _ => None,
                    };
                    match (resolve(left), resolve(right)) {
                        (Some(a), Some(b)) => LocalCondition::Value(a == b),
                        _ => LocalCondition::Value(false),
                    }
                }
                _ => LocalCondition::Host,
            },
            "modelvariation" => match (
                condition.arg(0).and_then(|v| v.parse::<i32>().ok()),
                instance.model_swap.as_ref().and_then(|(_, variation)| *variation),
            ) {
                (Some(expected), Some(actual)) => LocalCondition::Value(expected == actual),
                _ => LocalCondition::Host,
            },
            "animbracketexitreason" => match (condition.arg(0), event.subject.as_deref()) {
                (Some(reason), Some(bracket)) => LocalCondition::Value(
                    instance
                        .bracket(bracket)
                        .and_then(|bracket| bracket.exit_reason.as_deref())
                        .is_some_and(|exit| exit.eq_ignore_ascii_case(reason)),
                ),
                _ => LocalCondition::Host,
            },
            "modelname" => match condition.arg(0) {
                Some(name) => LocalCondition::Value(
                    instance
                        .model_swap
                        .as_ref()
                        .is_some_and(|(model, _)| model.eq_ignore_ascii_case(name)),
                ),
                None => LocalCondition::Host,
            },
            _ => LocalCondition::Host,
        }
    }

    fn deliver(&mut self, host: &dyn ActorHost, handle: ActorHandle, event: &ActorEvent, depth: u32) {
        if depth > MAX_DISPATCH_DEPTH {
            self.stats.depth_limit_hits += 1;
            return;
        }
        let Some(script) = self.instances.get(&handle).map(|instance| instance.script.clone()) else {
            return;
        };
        for entry in script.entries.iter() {
            let Some(pattern) = entry.terms.event.as_ref() else {
                continue;
            };
            if !pattern.matches(&event.kind, event.source.as_deref(), event.name.as_deref()) {
                continue;
            }
            // Self-creation entries are consumed by `dispatch`; on a live
            // instance they would duplicate it.
            if is_self_creation(&script, entry) {
                continue;
            }
            let Some(instance) = self.instances.get(&handle).cloned() else {
                return;
            };
            if !self.conditions_pass(host, &instance, entry, event) {
                continue;
            }
            self.send(host, handle, entry, event, depth);
        }
    }

    /// Run a `CActorEventMacroRunnable` (`Do` list) on `handle`.
    fn run_macro(&mut self, host: &dyn ActorHost, handle: ActorHandle, macro_id: &str, event: &ActorEvent, depth: u32) {
        let Some(script) = host.script(macro_id) else {
            bump(&mut self.stats.unresolved_targets, &format!("macro:{macro_id}"));
            return;
        };
        for entry in script.entries.iter() {
            let Some(instance) = self.instances.get(&handle).cloned() else {
                return;
            };
            if !self.conditions_pass(host, &instance, entry, event) {
                continue;
            }
            self.send(host, handle, entry, event, depth);
        }
    }

    fn recipients(&self, sender: ActorHandle, target: Option<&str>, event: &ActorEvent) -> Recipients {
        let Some(sender_instance) = self.instances.get(&sender) else {
            return Recipients::Handles(Vec::new());
        };
        let Some(target) = target else {
            return Recipients::Handles(vec![sender]);
        };
        let lowered = target.to_ascii_lowercase();
        let one = |handle: Option<ActorHandle>| match handle.filter(|h| self.instances.contains_key(h)) {
            Some(handle) => Recipients::Handles(vec![handle]),
            None => Recipients::Unresolved,
        };
        match lowered.as_str() {
            "::self" => Recipients::Handles(vec![sender]),
            "::creator" => one(sender_instance.creator),
            "::sender" => one(event.sender),
            "_unit" => one(
                self.instances
                    .values()
                    .find(|instance| instance.is_unit_actor && instance.unit.is_some() && instance.unit == sender_instance.unit)
                    .map(|instance| instance.handle),
            ),
            "::host" => one(sender_instance.host),
            _ => {
                if let Some(reference) = lowered.strip_prefix("::").and_then(|name| {
                    sender_instance.refs.get(name).copied()
                }) {
                    return one(Some(reference));
                }
                if lowered.starts_with("::") {
                    return Recipients::Unresolved;
                }
                if lowered.starts_with('_') {
                    let all = self
                        .instances
                        .values()
                        .filter(|instance| instance.has_alias(target))
                        .collect::<Vec<_>>();
                    let scoped = all
                        .iter()
                        .filter(|instance| sender_instance.unit.is_some() && instance.unit == sender_instance.unit)
                        .map(|instance| instance.handle)
                        .collect::<Vec<_>>();
                    return if !scoped.is_empty() {
                        Recipients::Handles(scoped)
                    } else if !all.is_empty() {
                        Recipients::Handles(all.iter().map(|instance| instance.handle).collect())
                    } else {
                        Recipients::Unresolved
                    };
                }
                // Concrete actor id: instances of that actor in the sender's
                // unit scope, else all live instances of it.
                let all = self
                    .instances
                    .values()
                    .filter(|instance| instance.actor_id.eq_ignore_ascii_case(target))
                    .collect::<Vec<_>>();
                let scoped = all
                    .iter()
                    .filter(|instance| sender_instance.unit.is_some() && instance.unit == sender_instance.unit)
                    .map(|instance| instance.handle)
                    .collect::<Vec<_>>();
                if !scoped.is_empty() {
                    Recipients::Handles(scoped)
                } else if !all.is_empty() {
                    Recipients::Handles(all.iter().map(|instance| instance.handle).collect())
                } else {
                    Recipients::Unresolved
                }
            }
        }
    }

    fn send(&mut self, host: &dyn ActorHost, sender: ActorHandle, entry: &ActorScriptEntry, event: &ActorEvent, depth: u32) {
        let recipients = match self.recipients(sender, entry.target.as_deref(), event) {
            Recipients::Handles(handles) => handles,
            Recipients::Unresolved => {
                bump(
                    &mut self.stats.unresolved_targets,
                    entry.target.as_deref().unwrap_or("<self>"),
                );
                return;
            }
        };
        for recipient in recipients {
            self.apply(host, sender, recipient, entry, event, depth);
        }
    }

    fn apply(
        &mut self,
        host: &dyn ActorHost,
        sender: ActorHandle,
        recipient: ActorHandle,
        entry: &ActorScriptEntry,
        event: &ActorEvent,
        depth: u32,
    ) {
        self.apply_message(host, sender, recipient, entry, event, depth);
        if !raises_received_event(&entry.command) || depth > MAX_DISPATCH_DEPTH {
            return;
        }
        let Some(recipient_id) = self.instances.get(&recipient).map(|i| i.actor_id.clone()) else {
            return;
        };
        let sender_id = self.instances.get(&sender).map(|i| i.actor_id.clone());
        let mut received = ActorEvent::new(&entry.message.verb, sender_id.as_deref().or(Some(&recipient_id)), None)
            .from_sender(sender);
        received.subject = message_subject(&entry.command, &entry.message);
        self.deliver(host, recipient, &received, depth + 1);
    }

    fn apply_message(
        &mut self,
        host: &dyn ActorHost,
        sender: ActorHandle,
        recipient: ActorHandle,
        entry: &ActorScriptEntry,
        event: &ActorEvent,
        depth: u32,
    ) {
        let now = self.game_loop;
        let sender_id = self.instances.get(&sender).map(|i| i.actor_id.clone());
        let recipient_id = match self.instances.get(&recipient) {
            Some(instance) => instance.actor_id.clone(),
            None => return,
        };
        self.stats.executed_messages += 1;
        match &entry.command {
            ActorCommand::Create { actor, .. } => {
                let actor = actor.clone().unwrap_or_else(|| recipient_id.clone());
                self.create_inner(host, &actor, None, Some(recipient), None, depth);
            }
            ActorCommand::Destroy { .. } => {
                self.remove_instance(host, recipient, depth);
            }
            ActorCommand::Signal { name } => {
                let signal = ActorEvent::new("Signal", sender_id.as_deref(), Some(name)).from_sender(sender);
                self.deliver(host, recipient, &signal, depth + 1);
            }
            ActorCommand::TimerSet { seconds, seconds_max, name, .. } => {
                let seconds = match seconds_max {
                    Some(max) if *max > *seconds => {
                        seconds + (max - seconds) * deterministic_fraction(recipient.0, name, now)
                    }
                    _ => *seconds,
                };
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance
                        .timers
                        .insert(name.to_ascii_lowercase(), (name.clone(), now + seconds_to_loops(seconds)));
                }
            }
            ActorCommand::TimerKill { name } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.timers.remove(&name.to_ascii_lowercase());
                }
            }
            ActorCommand::StatusSet { name, value, .. } => match value {
                Some(value) => self.set_status(host, recipient, name, |_| *value, depth),
                None => self.stats.malformed_messages += 1,
            },
            ActorCommand::StatusStep { name, delta, .. } => {
                let delta = *delta;
                self.set_status(host, recipient, name, |old| old + delta, depth);
            }
            ActorCommand::AnimPlay { name, properties, flags, blend_in, time_variant, time_type, .. } => {
                let Some(instance) = self.instances.get(&recipient) else {
                    return;
                };
                let lookup = host.animation(instance, properties.as_deref().unwrap_or(name));
                let forever = flags
                    .as_deref()
                    .is_some_and(|flags| flags.to_ascii_lowercase().contains("playforever"));
                // `<time variant> AsTimeScale|AsTimeScaleAbsolute` = rate,
                // `<seconds> AsDuration` = play the clip in that time.
                let variant = time_variant.filter(|value| value.is_finite() && *value > 0.0);
                let play_rate = match time_type.as_deref().map(str::to_ascii_lowercase).as_deref() {
                    Some("astimescale") | Some("astimescaleabsolute") => variant.unwrap_or(1.0),
                    Some("asduration") => match (lookup, variant) {
                        (AnimationLookup::Seconds(length), Some(duration)) if length > 0.0 => length / duration,
                        _ => 1.0,
                    },
                    _ => 1.0,
                };
                let rate = play_rate * instance.time_scale(name);
                let done_loop = match lookup {
                    AnimationLookup::Seconds(seconds) if !forever => Some(now + loops_at_rate(seconds, rate)),
                    AnimationLookup::Missing => Some(now),
                    _ => None,
                };
                let instance = self.instances.get_mut(&recipient).expect("checked above");
                instance
                    .animations
                    .retain(|animation| !animation.name.eq_ignore_ascii_case(name));
                let sequence = self.next_sequence;
                self.next_sequence += 1;
                let instance = self.instances.get_mut(&recipient).expect("checked above");
                instance.animations.push(ActiveAnimation {
                    sequence,
                    clock_seconds: 0.0,
                    clock_loop: now,
                    rate,
                    play_rate,
                    paused: false,
                    name: name.clone(),
                    properties: properties.clone(),
                    flags: flags.clone(),
                    started_loop: now,
                    done_loop,
                    blend_in: *blend_in,
                    time_variant: *time_variant,
                    time_type: time_type.clone(),
                });
                if lookup == AnimationLookup::Missing {
                    instance.animations.retain(|animation| !animation.name.eq_ignore_ascii_case(name));
                    let missing = ActorEvent::new("AnimDone", Some(&recipient_id), Some("Missing")).with_subject(name);
                    self.deliver(host, recipient, &missing, depth + 1);
                }
            }
            ActorCommand::AnimBracketStart { name, open, content, close, options } => {
                let Some(instance) = self.instances.get(&recipient) else {
                    return;
                };
                let open_length = match open {
                    None => Some(0.0),
                    Some(open) => match host.animation(instance, open) {
                        AnimationLookup::Seconds(seconds) => Some(seconds),
                        AnimationLookup::Missing => Some(0.0),
                        _ => None,
                    },
                };
                let content_length = content.as_ref().and_then(|content| match host.animation(instance, content) {
                    AnimationLookup::Seconds(seconds) => Some(seconds),
                    _ => None,
                });
                let play_once = options.iter().any(|o| o.eq_ignore_ascii_case("ContentPlayOnce"));
                let rate = instance.time_scale(name);
                let sequence = self.next_sequence;
                self.next_sequence += 1;
                let instance = self.instances.get_mut(&recipient).expect("checked above");
                instance.brackets.retain(|bracket| !bracket.name.eq_ignore_ascii_case(name));
                instance.scheduled.retain(|scheduled| {
                    !(scheduled.event.subject.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(name))
                        && (scheduled.event.kind.as_ref() == BRACKET_AUTO_CLOSE
                            || scheduled.event.kind.eq_ignore_ascii_case("AnimBracketState")))
                });
                instance.brackets.push(ActiveBracket {
                    sequence,
                    clock_seconds: 0.0,
                    clock_loop: now,
                    rate,
                    closing_clock: None,
                    name: name.clone(),
                    open: open.clone(),
                    content: content.clone(),
                    close: close.clone(),
                    options: options.clone(),
                    started_loop: now,
                    closing_loop: None,
                    exit_reason: None,
                });
                if let Some(open_length) = open_length {
                    let opened = now + loops_at_rate(open_length, rate);
                    let event = ActorEvent::new("AnimBracketState", Some(&recipient_id), Some("AfterOpening")).with_subject(name);
                    self.schedule(recipient, opened, event);
                    if let (true, Some(content_length)) = (play_once, content_length) {
                        let event = ActorEvent::new(BRACKET_AUTO_CLOSE, None, None).with_subject(name);
                        self.schedule(recipient, opened + loops_at_rate(content_length, rate), event);
                    }
                }
            }
            ActorCommand::AnimBracketStop { name, .. } => {
                self.close_bracket(host, recipient, name, "Stop", depth);
            }
            ActorCommand::ClearOpacity { blend_seconds, key } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    let key = key.as_deref().unwrap_or("").to_ascii_lowercase();
                    if let Some(fade) = instance.opacity.get(&key).copied() {
                        let loops = seconds_to_loops(blend_seconds.unwrap_or(0.0));
                        if loops == 0 {
                            instance.opacity.remove(&key);
                        } else {
                            instance.opacity.insert(key, Fade { from: fade.value_at(now), to: 1.0, start_loop: now, loops });
                        }
                    }
                }
            }
            ActorCommand::RefSetFromMsg { name, value } => {
                let resolved = match self.recipients(sender, Some(value), event) {
                    Recipients::Handles(handles) if handles.len() == 1 => Some(handles[0]),
                    _ => None,
                };
                match resolved {
                    Some(handle) => {
                        if let Some(instance) = self.instances.get_mut(&recipient) {
                            instance.refs.insert(name.trim_start_matches("::").to_ascii_lowercase(), handle);
                        }
                    }
                    None => bump(&mut self.stats.unresolved_targets, &format!("RefSetFromMsg:{value}")),
                }
            }
            ActorCommand::Alias { alias, add } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.aliases.retain(|a| !a.eq_ignore_ascii_case(alias));
                    if *add {
                        instance.aliases.push(alias.clone());
                    }
                }
            }
            ActorCommand::AnimSetTimeScale { name, scale } => {
                self.set_time_scale(recipient, name.as_deref(), *scale);
            }
            ActorCommand::AnimNotifyLoopDone { name, always, persistent } => {
                let key = name.to_ascii_lowercase();
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.scheduled.retain(|scheduled| {
                        !(scheduled.event.kind.as_ref() == LOOP_NOTIFY
                            && scheduled.event.subject.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(name)))
                    });
                    if *always {
                        instance.loop_notify.insert(key, *persistent);
                    } else {
                        instance.loop_notify.remove(&key);
                    }
                }
                if *always {
                    self.schedule_loop_notify(host, recipient, name);
                }
            }
            ActorCommand::MessageForward => {
                let forwarded = ActorEvent { sender: Some(sender), ..event.clone() };
                self.deliver(host, recipient, &forwarded, depth + 1);
            }
            ActorCommand::HostSiteOpsSet { host: new_host, site_ops } => {
                let resolved = match new_host.as_deref() {
                    None => None,
                    Some(target) => match self.recipients(sender, Some(target), event) {
                        Recipients::Handles(handles) if handles.len() == 1 => Some(handles[0]),
                        _ => {
                            bump(&mut self.stats.unresolved_targets, &format!("HostSiteOpsSet:{target}"));
                            None
                        }
                    },
                };
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    if resolved.is_some() {
                        instance.host = resolved;
                    }
                    instance.site_ops = site_ops.clone();
                }
            }
            ActorCommand::AnimBracketClear { name } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.brackets.retain(|bracket| !bracket.name.eq_ignore_ascii_case(name));
                    instance.scheduled.retain(|scheduled| {
                        !scheduled.event.subject.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(name))
                    });
                }
            }
            ActorCommand::AnimBracketCustomBlend { name, start, .. } => {
                if *start {
                    let Some(script) = self.instances.get(&recipient).map(|i| i.script.clone()) else {
                        return;
                    };
                    let definition = script.entries.iter().find(|candidate| {
                        matches!(&candidate.command, ActorCommand::AnimBracketStart { name: n, .. } if n.eq_ignore_ascii_case(name))
                    });
                    match definition {
                        Some(definition) => {
                            let definition = definition.clone();
                            self.apply(host, sender, recipient, &definition, event, depth);
                            return;
                        }
                        None => bump(&mut self.stats.unresolved_targets, &format!("AnimBracketCustomBlend:{name}")),
                    }
                } else {
                    self.close_bracket(host, recipient, name, "Stop", depth);
                }
            }
            ActorCommand::AnimClearAllBut { keep } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.animations.retain(|animation| {
                        keep.as_deref().is_some_and(|keep| animation.name.eq_ignore_ascii_case(keep))
                    });
                }
            }
            ActorCommand::AnimSetPaused { name, paused } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    for animation in instance.animations.iter_mut().filter(|a| a.name.eq_ignore_ascii_case(name)) {
                        animation.paused = *paused;
                    }
                }
            }
            ActorCommand::SetTintColorBlendPair { from, to, seconds, options } => {
                let key = options
                    .iter()
                    .rev()
                    .find(|token| token.parse::<f32>().is_err() && !token.eq_ignore_ascii_case("Bounce"))
                    .cloned();
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.tints.retain(|layer| layer.key != key);
                    let loops = seconds_to_loops(seconds.unwrap_or(0.0));
                    instance.tints.push(TintLayer {
                        key: key.clone(),
                        rgb: *from,
                        fade_in: Fade { from: 1.0, to: 1.0, start_loop: now, loops: 0 },
                        clearing: None,
                    });
                    instance.presentation.insert(
                        format!("tint_blend_pair.{}", key.as_deref().unwrap_or("").to_ascii_lowercase()),
                        RecordedState {
                            domain: ActorStateDomain::Model,
                            verb: entry.message.verb.clone(),
                            args: Arc::from([
                                Arc::from(format!("{},{},{}", to[0], to[1], to[2])),
                                Arc::from(loops.to_string()),
                            ]),
                            game_loop: now,
                        },
                    );
                }
            }
            ActorCommand::Record { domain, channel, op, args } => {
                self.stats.recorded_messages += 1;
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    match op {
                        ActorStateOp::Set => {
                            instance.presentation.insert(
                                channel.to_string(),
                                RecordedState { domain: *domain, verb: entry.message.verb.clone(), args: args.clone(), game_loop: now },
                            );
                        }
                        ActorStateOp::Clear => {
                            instance.presentation.remove(channel.as_ref());
                            let prefix = format!("{channel}.");
                            instance.presentation.retain(|key, _| !key.starts_with(&prefix));
                        }
                    }
                }
            }
            ActorCommand::HostQuery => {
                let answered = self
                    .instances
                    .get(&recipient)
                    .is_some_and(|instance| host.query(instance, entry));
                if !answered {
                    self.stats.unanswered_host_queries += 1;
                }
            }
            ActorCommand::AnimClear { name, .. } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.animations.retain(|animation| !animation.name.eq_ignore_ascii_case(name));
                }
            }
            ActorCommand::AnimGroupApply { group, .. } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    if !instance.anim_groups.iter().any(|g| g.eq_ignore_ascii_case(group)) {
                        instance.anim_groups.push(group.clone());
                    }
                }
            }
            ActorCommand::AnimGroupRemove { group } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    match group {
                        Some(group) => instance.anim_groups.retain(|g| !g.eq_ignore_ascii_case(group)),
                        None => instance.anim_groups.clear(),
                    }
                }
            }
            ActorCommand::AnimSetPausedAll { paused } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.animations_paused = *paused;
                }
            }
            ActorCommand::SetOpacity { opacity, blend_seconds, key } => {
                let Some(target) = opacity else {
                    bump(&mut self.stats.unhandled_verbs, "SetOpacity(default)");
                    return;
                };
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    let key = key.as_deref().unwrap_or("").to_ascii_lowercase();
                    let from = instance.opacity.get(&key).map_or(1.0, |fade| fade.value_at(now));
                    instance.opacity.insert(
                        key,
                        Fade { from, to: *target, start_loop: now, loops: seconds_to_loops(blend_seconds.unwrap_or(0.0)) },
                    );
                }
            }
            ActorCommand::SetVisibility { visible } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.visible = *visible;
                }
            }
            ActorCommand::SetTintColor { rgb, blend_seconds, options } => {
                let Some(rgb) = rgb else {
                    self.stats.malformed_messages += 1;
                    return;
                };
                // Retail grammar: `rgb blend [OneShot|...] [Key]`; the key is
                // the trailing token that is not a known option word.
                let key = options
                    .iter()
                    .rev()
                    .find(|token| !token.eq_ignore_ascii_case("OneShot") && token.parse::<f32>().is_err())
                    .cloned();
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.tints.retain(|layer| layer.key != key);
                    instance.tints.push(TintLayer {
                        key,
                        rgb: *rgb,
                        fade_in: Fade { from: 0.0, to: 1.0, start_loop: now, loops: seconds_to_loops(blend_seconds.unwrap_or(0.0)) },
                        clearing: None,
                    });
                }
            }
            ActorCommand::ClearTintColor { blend_seconds, key } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    let loops = seconds_to_loops(blend_seconds.unwrap_or(0.0));
                    for layer in instance.tints.iter_mut().filter(|layer| key.is_none() || layer.key == *key) {
                        layer.clearing = Some(Fade { from: 1.0, to: 0.0, start_loop: now, loops });
                    }
                    if loops == 0 {
                        instance.tints.retain(|layer| layer.clearing.is_none());
                    }
                }
            }
            ActorCommand::TextureSelectById { texture } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.textures.retain(|t| !t.eq_ignore_ascii_case(texture));
                    instance.textures.push(texture.clone());
                }
            }
            ActorCommand::ModelSwap { model, variation } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.model_swap = Some((model.clone(), *variation));
                }
                let swap = ActorEvent::new("ModelSwap", Some(&recipient_id), None).with_subject(model);
                self.deliver(host, recipient, &swap, depth + 1);
                let swapped = ActorEvent::new("ModelSwapped", Some(&recipient_id), None).with_subject(model);
                self.deliver(host, recipient, &swapped, depth + 1);
            }
            ActorCommand::ModelMaterialApply { material } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    if !instance.materials.iter().any(|m| m.eq_ignore_ascii_case(material)) {
                        instance.materials.push(material.clone());
                    }
                }
            }
            ActorCommand::ModelMaterialRemove { material } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    match material {
                        Some(material) => instance.materials.retain(|m| !m.eq_ignore_ascii_case(material)),
                        None => instance.materials.clear(),
                    }
                }
            }
            ActorCommand::EventMacroRun { macro_id } => {
                self.run_macro(host, recipient, macro_id, event, depth + 1);
            }
            ActorCommand::RefSet { name, value } => {
                let resolved = match self.recipients(sender, Some(value), event) {
                    Recipients::Handles(handles) if handles.len() == 1 => Some(handles[0]),
                    _ => None,
                };
                match resolved {
                    Some(handle) => {
                        if let Some(instance) = self.instances.get_mut(&recipient) {
                            let key = name.trim_start_matches("::").to_ascii_lowercase();
                            instance.refs.insert(key, handle);
                        }
                    }
                    None => bump(&mut self.stats.unresolved_targets, &format!("RefSet:{value}")),
                }
            }
            ActorCommand::RefClear { name } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.refs.remove(&name.trim_start_matches("::").to_ascii_lowercase());
                }
            }
            ActorCommand::SetScale { scale, blend_seconds } => match scale {
                Some(scale) => {
                    if let Some(instance) = self.instances.get_mut(&recipient) {
                        instance.scale = Some((
                            *scale,
                            Fade { from: 0.0, to: 1.0, start_loop: now, loops: seconds_to_loops(blend_seconds.unwrap_or(0.0)) },
                        ));
                    }
                }
                None => self.stats.malformed_messages += 1,
            },
            ActorCommand::ClearScale { .. } => {
                if let Some(instance) = self.instances.get_mut(&recipient) {
                    instance.scale = None;
                }
            }
            // Whether the value is seconds or a normalised phase is not yet
            // confirmed from Base98785; keep it visible as unhandled.
            ActorCommand::AnimSetTime { .. } => {
                self.stats.executed_messages -= 1;
                bump(&mut self.stats.unhandled_verbs, "AnimSetTime");
            }
            ActorCommand::Malformed => self.stats.malformed_messages += 1,
            ActorCommand::Other => {
                self.stats.executed_messages -= 1;
                bump(&mut self.stats.unhandled_verbs, &entry.message.verb);
            }
        }
    }

    /// Re-base the clocks of matching animations/brackets at the new rate and
    /// stretch their pending AnimDone / bracket events accordingly.
    fn set_time_scale(&mut self, handle: ActorHandle, name: Option<&str>, scale: f32) {
        let now = self.game_loop;
        let Some(instance) = self.instances.get_mut(&handle) else {
            return;
        };
        let scale = if scale.is_finite() { scale.max(0.0) } else { 1.0 };
        let key = name.map_or_else(|| "*".to_string(), str::to_ascii_lowercase);
        instance.time_scales.insert(key, scale);
        let matches = |candidate: &str| name.is_none_or(|name| candidate.eq_ignore_ascii_case(name));
        let stretch = |due: u32, old: f32, new: f32| -> u32 {
            let remaining = due.saturating_sub(now) as f32;
            now + (remaining * old / new.max(0.000_1)).round().min((u32::MAX / 2) as f32) as u32
        };
        let scales = instance.time_scales.clone();
        let rate_for = |base: f32, candidate: &str| {
            base * scales.get(&candidate.to_ascii_lowercase()).copied().unwrap_or(1.0)
                * scales.get("*").copied().unwrap_or(1.0)
        };
        for animation in instance.animations.iter_mut().filter(|a| matches(&a.name)) {
            let old = animation.rate;
            let new = rate_for(animation.play_rate, &animation.name);
            animation.clock_seconds = animation.clip_seconds_at(now);
            animation.clock_loop = now;
            animation.rate = new;
            if let Some(due) = animation.done_loop {
                animation.done_loop = Some(stretch(due, old, new));
            }
        }
        let mut stretched = Vec::new();
        for bracket in instance.brackets.iter_mut().filter(|b| matches(&b.name)) {
            let old = bracket.rate;
            let new = rate_for(1.0, &bracket.name);
            bracket.clock_seconds = bracket.clip_seconds_at(now);
            bracket.clock_loop = now;
            bracket.rate = new;
            stretched.push((bracket.name.clone(), old, new));
        }
        for scheduled in instance.scheduled.iter_mut() {
            let Some(subject) = scheduled.event.subject.as_deref() else {
                continue;
            };
            let bracket_event = scheduled.event.kind.eq_ignore_ascii_case("AnimBracketState")
                || scheduled.event.kind.as_ref() == BRACKET_AUTO_CLOSE;
            if !bracket_event {
                continue;
            }
            if let Some((_, old, new)) = stretched.iter().find(|(name, ..)| name.eq_ignore_ascii_case(subject)) {
                scheduled.due = stretch(scheduled.due, *old, *new);
            }
        }
    }

    /// Next loop end of `name` (`::Baseline` = Stand with the applied groups).
    fn schedule_loop_notify(&mut self, host: &dyn ActorHost, handle: ActorHandle, name: &str) {
        let Some(instance) = self.instances.get(&handle) else {
            return;
        };
        let length = if name.eq_ignore_ascii_case("::Baseline") {
            let baseline = if host.is_moving(instance) == Some(true) { "Walk" } else { "Stand" };
            let groups = instance.anim_groups.iter().map(|g| g.as_ref()).collect::<Vec<_>>().join(",");
            let grouped = (!groups.is_empty()).then(|| format!("{baseline},{groups}"));
            grouped
                .and_then(|properties| match host.animation(instance, &properties) {
                    AnimationLookup::Seconds(seconds) => Some(seconds),
                    _ => None,
                })
                .or_else(|| match host.animation(instance, baseline) {
                    AnimationLookup::Seconds(seconds) => Some(seconds),
                    _ => None,
                })
        } else {
            instance
                .animations
                .iter()
                .find(|animation| animation.name.eq_ignore_ascii_case(name))
                .and_then(|animation| {
                    match host.animation(instance, animation.properties.as_deref().unwrap_or(&animation.name)) {
                        AnimationLookup::Seconds(seconds) => Some(seconds),
                        _ => None,
                    }
                })
        };
        let Some(length) = length.filter(|seconds| *seconds > 0.0) else {
            return;
        };
        let due = self.game_loop + seconds_to_loops(length).max(1);
        let event = ActorEvent::new(LOOP_NOTIFY, None, None).with_subject(name);
        self.schedule(handle, due, event);
    }

    fn schedule(&mut self, handle: ActorHandle, due: u32, event: ActorEvent) {
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        if let Some(instance) = self.instances.get_mut(&handle) {
            instance.scheduled.push(ScheduledEvent { due, sequence, event });
        }
    }

    fn close_bracket(&mut self, host: &dyn ActorHost, handle: ActorHandle, name: &str, reason: &str, depth: u32) {
        let now = self.game_loop;
        let Some(instance) = self.instances.get_mut(&handle) else {
            return;
        };
        let actor_id = instance.actor_id.clone();
        let Some(bracket) = instance.brackets.iter_mut().find(|b| b.name.eq_ignore_ascii_case(name)) else {
            return;
        };
        if bracket.closing_loop.is_some() {
            return; // repeated stops never restart the close clip
        }
        bracket.closing_loop = Some(now);
        bracket.closing_clock = Some(bracket.clip_seconds_at(now));
        let bracket_rate = bracket.rate;
        bracket.exit_reason = Some(Arc::from(reason));
        let bracket_name = bracket.name.clone();
        let close = bracket.close.clone();
        instance.scheduled.retain(|scheduled| {
            !(scheduled.event.kind.as_ref() == BRACKET_AUTO_CLOSE
                && scheduled.event.subject.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(&bracket_name)))
        });
        let before = ActorEvent::new("AnimBracketState", Some(&actor_id), Some("BeforeClosing")).with_subject(&bracket_name);
        self.deliver(host, handle, &before, depth + 1);
        let Some(instance) = self.instances.get(&handle) else {
            return;
        };
        let close_length = match close {
            None => Some(0.0),
            Some(close) => match host.animation(instance, &close) {
                AnimationLookup::Seconds(seconds) => Some(seconds),
                AnimationLookup::Missing => Some(0.0),
                _ => None,
            },
        };
        if let Some(close_length) = close_length {
            let after = ActorEvent::new("AnimBracketState", Some(&actor_id), Some("AfterClosing")).with_subject(&bracket_name);
            self.schedule(handle, now + loops_at_rate(close_length, bracket_rate), after);
        }
    }

    fn set_status(
        &mut self,
        host: &dyn ActorHost,
        handle: ActorHandle,
        name: &Arc<str>,
        update: impl FnOnce(i32) -> i32,
        depth: u32,
    ) {
        let Some(instance) = self.instances.get_mut(&handle) else {
            return;
        };
        let key = name.to_ascii_lowercase();
        let old = instance.statuses.get(&key).map_or(0, |(_, value)| *value);
        let new = update(old);
        instance.statuses.insert(key, (name.clone(), new));
        let actor_id = instance.actor_id.clone();
        let transition = match (old != 0, new != 0) {
            (false, true) => Some("StatusOn"),
            (true, false) => Some("StatusOff"),
            _ => None,
        };
        if let Some(kind) = transition {
            let event = ActorEvent::new(kind, Some(&actor_id), Some(name));
            self.deliver(host, handle, &event, depth + 1);
        }
    }
}

fn raises_received_event(command: &ActorCommand) -> bool {
    !matches!(
        command,
        ActorCommand::Signal { .. }
            | ActorCommand::Create { .. }
            | ActorCommand::Destroy { .. }
            | ActorCommand::MessageForward
            | ActorCommand::ModelSwap { .. }
            | ActorCommand::Malformed
            | ActorCommand::Other
    )
}

/// The name `AnimName`/`TimerName`-style conditions test on the
/// message-received event.
fn message_subject(command: &ActorCommand, message: &hots_import::actor_script::ActorMessage) -> Option<Arc<str>> {
    match command {
        ActorCommand::AnimPlay { name, .. }
        | ActorCommand::AnimClear { name, .. }
        | ActorCommand::AnimBracketStart { name, .. }
        | ActorCommand::AnimBracketStop { name, .. }
        | ActorCommand::AnimBracketClear { name }
        | ActorCommand::AnimSetPaused { name, .. }
        | ActorCommand::TimerSet { name, .. }
        | ActorCommand::TimerKill { name }
        | ActorCommand::StatusSet { name, .. }
        | ActorCommand::StatusStep { name, .. } => Some(name.clone()),
        ActorCommand::AnimGroupApply { group, .. } => Some(group.clone()),
        ActorCommand::TextureSelectById { texture } => Some(texture.clone()),
        _ => message.arg(0).map(Arc::from),
    }
}

/// Stable value in [0, 1) for client-side random actor choices.
fn deterministic_fraction(handle: u32, name: &str, game_loop: u32) -> f32 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ u64::from(handle) ^ (u64::from(game_loop) << 32);
    for byte in name.to_ascii_lowercase().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash ^= hash >> 33;
    (hash >> 40) as f32 / (1u64 << 24) as f32
}

enum LocalCondition {
    Value(bool),
    Ignore,
    Host,
}

/// Event kinds the machine raises by itself; every other kind must be fed
/// from the gameplay runtime.
const INTERNAL_EVENT_KINDS: &[&str] = &[
    "ActorCreation",
    "ActorDestruction",
    "ActorOrphan",
    "Signal",
    "TimerExpired",
    "AnimDone",
    "StatusOn",
    "StatusOff",
    "ModelSwap",
    "ModelSwapped",
    "AnimBracketState",
    "AnimLoopDone",
];

/// Gameplay events the scene runtime feeds into the machine.
const HOST_EVENT_KINDS: &[&str] = &[
    "Abil",
    "Effect",
    "Behavior",
    "UnitBirth",
    "UnitDeath",
    "UnitDeathCustomize",
    "UnitRevive",
    "UnitMovementUpdate",
];

/// Conditions the scene host evaluates.
const HOST_CONDITION_HEADS: &[&str] = &[
    "ValidateUnit",
    "ValidateUnitType",
    "ValidateEffect",
    "ValidatePlayer",
    "UnitWalking",
    "HasAllianceTypeWith",
    "IsActorLocalPlayer",
];

const LOCAL_CONDITION_HEADS: &[&str] = &[
    "At",
    "TimerName",
    "AnimName",
    "HasStatus",
    "IsStatus",
    "AnimPlaying",
    "AnimPlayingName",
    "AnimPlayingProps",
    "AnimIs",
    "ModelName",
    "ModelVariation",
    "AnimBracketExitReason",
    "IsKnownAs",
    "ScopeContains",
    "Orphaned",
    "GameTime",
    "PassChance",
    "RefEquals",
    "BehaviorCategory",
    "KilledByEffect",
];

/// How the machine handles an entry's message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Handling {
    Executed,
    Recorded,
    Host,
    Malformed,
    Unhandled,
}

fn command_handling(command: &ActorCommand) -> Handling {
    match command {
        ActorCommand::Record { .. } => Handling::Recorded,
        ActorCommand::HostQuery => Handling::Host,
        ActorCommand::Malformed => Handling::Malformed,
        ActorCommand::Other | ActorCommand::AnimSetTime { .. } => Handling::Unhandled,
        _ => Handling::Executed,
    }
}

/// `--dump-actor-script=<id>`: the assembled script of one actor.
pub(crate) fn dump_actor_script(actor_id: &str) -> Result<String, String> {
    use std::fmt::Write as _;
    let (build_key, resolver) = crate::scene::load_all_hero_catalog_resolver()?;
    let script = resolver
        .actor_script(actor_id)
        .ok_or_else(|| format!("actor not found: {actor_id}"))?;
    let mut out = String::new();
    let _ = writeln!(out, "{} ({}) build={build_key} aliases={:?}", script.actor_id, script.class, script.aliases);
    for (index, entry) in script.entries.iter().enumerate() {
        let _ = writeln!(
            out,
            "{index:4} [{}] {} -> {}{}",
            match command_handling(&entry.command) {
                Handling::Executed => "exec",
                Handling::Recorded => "rec ",
                Handling::Host => "host",
                Handling::Malformed => "bad ",
                Handling::Unhandled => "none",
            },
            entry.raw_terms,
            entry.raw_send,
            entry.target.as_deref().map(|t| format!("  @{t}")).unwrap_or_default()
        );
    }
    Ok(out)
}

/// `--audit-actor-scripts`: static coverage of every retail actor script of
/// the active build against what this machine executes.
pub(crate) fn audit_actor_scripts() -> Result<std::path::PathBuf, String> {
    use std::fmt::Write as _;
    let (build_key, resolver) = crate::scene::load_all_hero_catalog_resolver()?;
    let started = std::time::Instant::now();
    let library = ActorScriptLibrary::from_resolver(&resolver);
    let library_seconds = started.elapsed().as_secs_f64();
    let mut verbs = BTreeMap::<String, (u64, u64)>::new();
    let mut events = BTreeMap::<String, u64>::new();
    let mut conditions = BTreeMap::<String, u64>::new();
    let mut targets = BTreeMap::<String, u64>::new();
    let (mut actors, mut entries, mut executed) = (0u64, 0u64, 0u64);
    let mut by_handling = BTreeMap::<Handling, u64>::new();
    // Verbs that raise a message-received event (`AnimPlay; AnimName X`).
    let mut received_kinds = std::collections::HashSet::<String>::new();
    for id in library.scripts.keys() {
        if let Some(script) = library.script(id) {
            for entry in script.entries.iter() {
                if raises_received_event(&entry.command) {
                    received_kinds.insert(entry.message.verb.to_ascii_lowercase());
                }
            }
        }
    }
    let (mut runnable_local, mut needs_gameplay_event, mut needs_host_condition) = (0u64, 0u64, 0u64);
    let mut runnable_with_host = 0u64;
    let mut missing_events = BTreeMap::<String, u64>::new();
    let mut missing_conditions = BTreeMap::<String, u64>::new();
    let mut malformed_samples = BTreeMap::<String, u64>::new();
    let mut ids = library.scripts.keys().cloned().collect::<Vec<_>>();
    ids.sort_unstable();
    for id in ids {
        let Some(script) = library.script(&id) else {
            continue;
        };
        actors += 1;
        for entry in script.entries.iter() {
            entries += 1;
            let handling = command_handling(&entry.command);
            *by_handling.entry(handling).or_default() += 1;
            let ok = handling != Handling::Unhandled && handling != Handling::Malformed;
            executed += u64::from(ok);
            if handling == Handling::Malformed {
                *malformed_samples.entry(entry.raw_send.to_string()).or_default() += 1;
            }
            let verb = verbs.entry(entry.message.verb.to_string()).or_insert((0, 0));
            verb.0 += 1;
            verb.1 += u64::from(ok);
            let kind = entry
                .terms
                .event
                .as_ref()
                .map_or_else(|| "<Do>".to_string(), |event| event.kind.to_string());
            let machine_event = kind == "<Do>"
                || INTERNAL_EVENT_KINDS.iter().any(|k| k.eq_ignore_ascii_case(&kind))
                || received_kinds.contains(&kind.to_ascii_lowercase());
            let local_conditions = entry
                .terms
                .conditions
                .iter()
                .all(|condition| LOCAL_CONDITION_HEADS.iter().any(|h| h.eq_ignore_ascii_case(&condition.head)));
            let host_event = HOST_EVENT_KINDS.iter().any(|k| k.eq_ignore_ascii_case(&kind));
            let missing_condition = entry.terms.conditions.iter().find(|condition| {
                !LOCAL_CONDITION_HEADS.iter().any(|h| h.eq_ignore_ascii_case(&condition.head))
                    && !HOST_CONDITION_HEADS.iter().any(|h| h.eq_ignore_ascii_case(&condition.head))
            });
            if machine_event && local_conditions {
                runnable_local += 1;
            } else if (machine_event || host_event) && missing_condition.is_none() {
                runnable_with_host += 1;
            } else if !(machine_event || host_event) {
                needs_gameplay_event += 1;
                *missing_events.entry(kind.clone()).or_default() += 1;
            } else {
                needs_host_condition += 1;
                if let Some(condition) = missing_condition {
                    *missing_conditions.entry(condition.head.to_string()).or_default() += 1;
                }
            }
            *events.entry(kind).or_default() += 1;
            for condition in entry.terms.conditions.iter() {
                *conditions.entry(condition.head.to_string()).or_default() += 1;
            }
            let target = match entry.target.as_deref() {
                None => "<self>".to_string(),
                Some(t) if t.starts_with("::") || t.starts_with('_') => t.to_string(),
                Some(_) => "<actor id>".to_string(),
            };
            *targets.entry(target).or_default() += 1;
        }
    }
    let sorted = |map: &BTreeMap<String, u64>| {
        let mut rows = map.iter().map(|(k, v)| (k.clone(), *v)).collect::<Vec<_>>();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        rows
    };
    let mut out = String::new();
    let _ = writeln!(out, "# Actor script coverage — {build_key}\n");
    let _ = writeln!(
        out,
        "Generated by `tank-field-native --audit-actor-scripts`. Actors: {actors}. Script entries: {entries}. Entries whose message the native actor machine executes: {executed} ({:.1}%).\n",
        executed as f64 * 100.0 / entries.max(1) as f64
    );
    let _ = writeln!(
        out,
        "Building the script library (all actors + creation index) took {library_seconds:.2} s.\n"
    );
    let total_entries = entries.max(1) as f64;
    let _ = writeln!(out, "## Trigger readiness\n\n| Trigger path | Entries | Share |\n|---|---:|---:|");
    for (label, count) in [
        ("event and conditions inside the actor machine", runnable_local),
        ("needs the wired scene host (gameplay events and Validate*/UnitWalking conditions)", runnable_with_host),
        ("needs a condition the host does not evaluate yet", needs_host_condition),
        ("needs an event the host does not raise yet", needs_gameplay_event),
    ] {
        let _ = writeln!(out, "| {label} | {count} | {:.1}% |", count as f64 * 100.0 / total_entries);
    }
    let _ = writeln!(out, "\nEvents not raised yet:\n");
    for (kind, count) in sorted(&missing_events) {
        let _ = writeln!(out, "- `{kind}` ×{count}");
    }
    let _ = writeln!(out, "\nConditions not evaluated yet (first blocking condition per entry):\n");
    for (head, count) in sorted(&missing_conditions) {
        let _ = writeln!(out, "- `{head}` ×{count}");
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "| Handling | Entries |\n|---|---:|");
    for (handling, count) in &by_handling {
        let label = match handling {
            Handling::Executed => "executed by the actor machine",
            Handling::Recorded => "recorded presentation state (render/audio/UI consumer)",
            Handling::Host => "scene query delegated to the host",
            Handling::Malformed => "malformed in retail data (never executable)",
            Handling::Unhandled => "unhandled",
        };
        let _ = writeln!(out, "| {label} | {count} |");
    }
    if !malformed_samples.is_empty() {
        let _ = writeln!(out, "\nMalformed retail messages:\n");
        for (send, count) in &malformed_samples {
            let _ = writeln!(out, "- `{send}` ×{count}");
        }
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "## Message verbs\n\n| Verb | Entries | Executed |\n|---|---:|---:|");
    let mut verb_rows = verbs.iter().collect::<Vec<_>>();
    verb_rows.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then_with(|| a.0.cmp(b.0)));
    for (verb, (count, ok)) in verb_rows {
        let _ = writeln!(out, "| `{verb}` | {count} | {ok} |");
    }
    let _ = writeln!(out, "\n## Event kinds\n\n| Event | Entries | Source |\n|---|---:|---|");
    for (kind, count) in sorted(&events) {
        let source = if kind == "<Do>" {
            "EventMacroRun"
        } else if INTERNAL_EVENT_KINDS.iter().any(|k| k.eq_ignore_ascii_case(&kind)) {
            "actor machine"
        } else if received_kinds.contains(&kind.to_ascii_lowercase()) {
            "actor machine (message received)"
        } else {
            "gameplay feed (not wired yet)"
        };
        let _ = writeln!(out, "| `{kind}` | {count} | {source} |");
    }
    let _ = writeln!(out, "\n## Conditions\n\n| Head | Uses | Evaluated by |\n|---|---:|---|");
    for (head, count) in sorted(&conditions) {
        let by = if LOCAL_CONDITION_HEADS.iter().any(|h| h.eq_ignore_ascii_case(&head)) {
            "actor machine"
        } else {
            "host (unsupported → entry skipped and counted)"
        };
        let _ = writeln!(out, "| `{head}` | {count} | {by} |");
    }
    let _ = writeln!(out, "\n## Targets\n\n| Target | Entries |\n|---|---:|");
    for (target, count) in sorted(&targets) {
        let _ = writeln!(out, "| `{target}` | {count} |");
    }
    let _ = writeln!(out, "\n## Open semantics\n");
    for item in OPEN_SEMANTICS {
        let _ = writeln!(out, "- {item}");
    }
    // decomp/BUILD.md records which numbered build owns this CASC key.
    let reports = std::path::Path::new("decomp").join("report");
    let numbered = std::fs::read_to_string("decomp/BUILD.md")
        .ok()
        .filter(|text| text.contains(&build_key))
        .and_then(|_| std::fs::read_dir(&reports).ok())
        .and_then(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .find(|path| {
                    path.is_dir()
                        && path.file_name().is_some_and(|name| {
                            name.to_string_lossy()
                                .strip_prefix("BUILD-")
                                .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
                        })
                })
        });
    let dir = numbered.unwrap_or_else(|| reports.join(format!("BUILD-{build_key}")));
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let path = dir.join("actor-script-coverage.md");
    std::fs::write(&path, out).map_err(|error| error.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestHost {
        scripts: HashMap<String, Arc<ActorScript>>,
        animations: HashMap<String, AnimationLookup>,
    }

    impl TestHost {
        fn new(actors: &[(&str, &[(&str, &str, Option<&str>)])]) -> Self {
            let scripts = actors
                .iter()
                .map(|(id, entries)| {
                    let entries = entries
                        .iter()
                        .filter_map(|(terms, send, target)| {
                            ActorScriptEntry::new(terms, send, target.map(Arc::from))
                        })
                        .collect::<Vec<_>>();
                    (
                        id.to_ascii_lowercase(),
                        Arc::new(ActorScript {
                            actor_id: Arc::from(*id),
                            class: Arc::from("CActorModel"),
                            aliases: if id.starts_with("Guide") { Arc::from([Arc::from("_GuideVisual")]) } else { Arc::from([]) },
                            entries: entries.into(),
                        }),
                    )
                })
                .collect();
            Self { scripts, animations: HashMap::new() }
        }

        fn machine(&self) -> ActorMachine {
            ActorMachine::new(ActorCreationIndex::build(self.scripts.values().map(|s| s.as_ref())))
        }
    }

    impl ActorHost for TestHost {
        fn script(&self, actor_id: &str) -> Option<Arc<ActorScript>> {
            self.scripts.get(&actor_id.to_ascii_lowercase()).cloned()
        }
        fn animation(&self, _instance: &ActorInstance, properties: &str) -> AnimationLookup {
            self.animations
                .get(properties)
                .copied()
                .unwrap_or(AnimationLookup::Unknown)
        }
    }

    #[test]
    fn gameplay_event_creates_actor_then_timer_destroys_it() {
        let host = TestHost::new(&[(
            "ImpactFx",
            &[
                ("Effect.MuradinStormBoltDamage.Start", "Create", None),
                ("ActorCreation", "TimerSet 0.500000 Kill", None),
                ("ActorCreation", "SetOpacity 0.000000 0.250000", None),
                ("TimerExpired; TimerName Kill", "Destroy", None),
            ],
        )]);
        let mut machine = host.machine();
        machine.dispatch(
            &host,
            &ActorEvent::new("Effect", Some("MuradinStormBoltDamage"), Some("Start")).with_units(Some(1), Some(2)),
        );
        let fx = machine.find("ImpactFx").next().expect("created");
        assert_eq!(fx.unit, Some(2), "effect actors default to the target");
        assert_eq!(fx.opacity_at(2), Some(0.5));
        assert_eq!(fx.opacity_at(4), Some(0.0));
        machine.advance_to(&host, 7);
        assert_eq!(machine.find("ImpactFx").count(), 1);
        machine.advance_to(&host, 8);
        assert_eq!(machine.find("ImpactFx").count(), 0, "0.5 s = 8 loops");
    }

    #[test]
    fn status_transitions_raise_status_on_and_off_once() {
        let host = TestHost::new(&[(
            "Hero",
            &[
                ("Abil.attack.ReadyStart", "StatusIncrement AttackOrder", None),
                ("Abil.attack.ReadyStop", "StatusDecrement AttackOrder", None),
                ("StatusOn.*.AttackOrder", "AnimGroupApply Ready", None),
                ("StatusOff.*.AttackOrder", "AnimGroupRemove Ready", None),
                ("Signal.*.Probe; IsStatus AttackOrder 2", "TextureSelectById Doubled", None),
            ],
        )]);
        let mut machine = host.machine();
        let hero = machine.create(&host, "Hero", Some(1), None).unwrap();
        let start = ActorEvent::new("Abil", Some("attack"), Some("ReadyStart"));
        machine.dispatch(&host, &start);
        machine.dispatch(&host, &start);
        let instance = machine.instance(hero).unwrap();
        assert_eq!(instance.status("AttackOrder"), 2);
        assert_eq!(instance.anim_groups.len(), 1);
        machine.dispatch(&host, &ActorEvent::new("Abil", Some("attack"), Some("ReadyStop")));
        assert_eq!(machine.instance(hero).unwrap().anim_groups.len(), 1, "still 1 > 0");
        machine.dispatch(&host, &ActorEvent::new("Abil", Some("attack"), Some("ReadyStop")));
        assert!(machine.instance(hero).unwrap().anim_groups.is_empty());
    }

    #[test]
    fn anim_done_follows_model_length_and_drives_next_animation() {
        let mut host = TestHost::new(&[(
            "Doodad",
            &[
                ("ActorCreation", "AnimPlay Birth Birth", None),
                ("AnimDone; AnimName Birth", "AnimPlay Stand Stand PlayForever", None),
                ("Signal.*.Die; AnimPlaying Stand", "AnimPlay Death Death", None),
                ("Signal.*.Die; AnimPlaying Stand", "AnimClear Stand", None),
                ("AnimDone.*.Missing; AnimName Dead", "Destroy", None),
                ("AnimDone; AnimName Death", "AnimPlay Dead Dead", None),
            ],
        )]);
        host.animations.insert("Birth".into(), AnimationLookup::Seconds(1.0));
        host.animations.insert("Stand".into(), AnimationLookup::Looping);
        host.animations.insert("Death".into(), AnimationLookup::Seconds(0.5));
        host.animations.insert("Dead".into(), AnimationLookup::Missing);
        let mut machine = host.machine();
        let doodad = machine.create(&host, "Doodad", None, None).unwrap();
        assert!(machine.instance(doodad).unwrap().is_playing("Birth"));
        machine.advance_to(&host, 16);
        let instance = machine.instance(doodad).unwrap();
        assert!(!instance.is_playing("Birth") && instance.is_playing("Stand"));
        // Signal from the doodad to itself.
        let signal = ActorEvent::new("Signal", Some("Doodad"), Some("Die"));
        machine.dispatch(&host, &signal);
        let instance = machine.instance(doodad).unwrap();
        assert!(instance.is_playing("Death") && !instance.is_playing("Stand"));
        machine.advance_to(&host, 24);
        assert!(machine.instance(doodad).is_none(), "Dead is missing → AnimDone.Missing → Destroy");
    }

    #[test]
    fn bracket_opens_plays_content_once_and_reports_closing_states() {
        let mut host = TestHost::new(&[(
            "Model",
            &[
                ("ActorCreation", "AnimBracketStart BSD Birth Stand Death ContentPlayOnce", None),
                ("AnimBracketState.*.AfterOpening; AnimName BSD", "StatusSet Opened 1", None),
                ("AnimBracketState.*.BeforeClosing; AnimBracketExitReason ContentPlayOnce", "StatusSet AutoClosed 1", None),
                ("AnimBracketState.*.AfterClosing; AnimName BSD", "Destroy", None),
            ],
        )]);
        host.animations.insert("Birth".into(), AnimationLookup::Seconds(0.5));
        host.animations.insert("Stand".into(), AnimationLookup::Seconds(1.0));
        host.animations.insert("Death".into(), AnimationLookup::Seconds(0.25));
        let mut machine = host.machine();
        let model = machine.create(&host, "Model", None, None).unwrap();
        machine.advance_to(&host, 7);
        assert_eq!(machine.instance(model).unwrap().status("Opened"), 0);
        machine.advance_to(&host, 8);
        assert_eq!(machine.instance(model).unwrap().status("Opened"), 1, "Birth = 8 loops");
        machine.advance_to(&host, 24);
        let instance = machine.instance(model).unwrap();
        assert_eq!(instance.status("AutoClosed"), 1, "one Stand pass = 16 loops");
        assert_eq!(instance.bracket("BSD").unwrap().closing_loop, Some(24));
        machine.advance_to(&host, 27);
        assert!(machine.instance(model).is_some());
        machine.advance_to(&host, 28);
        assert!(machine.instance(model).is_none(), "Death = 4 loops, then AfterClosing → Destroy");
    }

    #[test]
    fn sender_refs_and_aliases_route_messages() {
        let host = TestHost::new(&[
            (
                "Hero",
                &[
                    ("ActorCreation", "Create GuideArrow", None),
                    ("Signal.*.Register", "RefSetFromMsg ::actor.Guide ::Sender", None),
                    ("Signal.*.Show", "SetOpacity 0.500000", Some("::actor.Guide")),
                    ("Signal.*.Hide", "SetVisibility 0", Some("_GuideVisual")),
                ],
            ),
            ("GuideArrow", &[("ActorCreation", "Signal Register", Some("::Creator"))]),
        ]);
        let mut machine = host.machine();
        let hero = machine.create_unit_actor(&host, "Hero", 4).unwrap();
        let guide = machine.find("GuideArrow").next().unwrap().handle;
        assert_eq!(machine.instance(hero).unwrap().refs.get("actor.guide"), Some(&guide));
        machine.dispatch(&host, &ActorEvent::new("Signal", Some("x"), Some("Show")));
        assert_eq!(machine.instance(guide).unwrap().opacity_at(0), Some(0.5));
        machine.dispatch(&host, &ActorEvent::new("Signal", Some("x"), Some("Hide")));
        assert_eq!(machine.instance(guide).unwrap().visible, Some(false));
    }

    #[test]
    fn unit_scoped_gameplay_events_reach_only_the_involved_unit() {
        let host = TestHost::new(&[("HeroActor", &[("Behavior.Mounted.On", "StatusSet Mounted 1", None)])]);
        let mut machine = host.machine();
        let first = machine.create_unit_actor(&host, "HeroActor", 1).unwrap();
        let second = machine.create_unit_actor(&host, "HeroActor", 2).unwrap();
        machine.dispatch(
            &host,
            &ActorEvent::new("Behavior", Some("Mounted"), Some("On")).with_units(Some(2), Some(2)).scoped_to([2]),
        );
        assert_eq!(machine.instance(first).unwrap().status("Mounted"), 0);
        assert_eq!(machine.instance(second).unwrap().status("Mounted"), 1);
        machine.destroy_unit_actors(&host, 2);
        assert!(machine.instance(second).is_none() && machine.instance(first).is_some());
    }

    #[test]
    fn message_received_events_and_data_defaults() {
        let host = TestHost::new(&[(
            "Model",
            &[
                ("ActorCreation", "AnimPlay Spell Spell,A", None),
                ("AnimPlay; AnimName Spell", "SetOpacity", None),
                ("AnimPlay; AnimName Spell", "SetVisibility", None),
                ("ActorCreation", "HaloStart", None),
            ],
        )]);
        let mut machine = host.machine();
        let model = machine.create(&host, "Model", None, None).unwrap();
        let instance = machine.instance(model).unwrap();
        assert_eq!(instance.opacity_at(0), Some(0.0), "bare SetOpacity hides");
        assert_eq!(instance.visible, Some(false), "bare SetVisibility hides");
        assert!(instance.presentation.contains_key("halo"));
        assert_eq!(machine.stats.recorded_messages, 1);
    }

    #[test]
    fn clip_lookup_uses_exact_tokens_and_reports_missing_only_without_family() {
        let clips = vec![(vec!["spell".to_string(), "a".to_string()], 1.5), (vec!["stand".to_string()], 2.0)];
        assert_eq!(clip_lookup(&clips, "Spell,A"), AnimationLookup::Seconds(1.5));
        assert_eq!(clip_lookup(&clips, "Spell,B"), AnimationLookup::Unknown);
        assert_eq!(clip_lookup(&clips, "Death"), AnimationLookup::Missing);
        assert_eq!(clip_lookup(&[], "Death"), AnimationLookup::Unknown);
    }

    #[test]
    fn render_state_blends_tint_and_opacity() {
        let host = TestHost::new(&[(
            "Fx",
            &[
                ("ActorCreation", "SetTintColor 255,0,0 1.000000", None),
                ("ActorCreation", "SetOpacity 0.000000 1.000000", None),
            ],
        )]);
        let mut machine = host.machine();
        let fx = machine.create(&host, "Fx", None, None).unwrap();
        let half = machine.instance(fx).unwrap().render_state(8);
        assert!((half.tint[1] - 0.5).abs() < 1e-6 && (half.tint[0] - 1.0).abs() < 1e-6);
        assert!((half.opacity - 0.5).abs() < 1e-6);
        assert!(half.visible);
    }

    #[test]
    fn animation_view_orders_layers_newest_first_and_keeps_groups() {
        let mut host = TestHost::new(&[(
            "Hero",
            &[
                ("ActorCreation", "AnimBracketStart BSD Birth Stand Death", None),
                ("Signal.*.Cast", "AnimPlay Spell Spell,A", None),
                ("Signal.*.Ready", "AnimGroupApply Ready", None),
            ],
        )]);
        host.animations.insert("Spell,A".into(), AnimationLookup::Seconds(0.5));
        let mut machine = host.machine();
        let hero = machine.create_unit_actor(&host, "Hero", 1).unwrap();
        machine.dispatch(&host, &ActorEvent::new("Signal", Some("x"), Some("Ready")));
        machine.dispatch(&host, &ActorEvent::new("Signal", Some("x"), Some("Cast")));
        let view = machine.instance(hero).unwrap().animation_view();
        assert_eq!(view.groups.len(), 1);
        assert!(matches!(&view.layers[0], DisplayedAnimation::Play { properties, looping: false, .. } if properties.as_ref() == "Spell,A"));
        assert!(matches!(&view.layers[1], DisplayedAnimation::Bracket { .. }));
        machine.advance_to(&host, 8);
        let view = machine.instance(hero).unwrap().animation_view();
        assert!(matches!(&view.layers[0], DisplayedAnimation::Bracket { .. }), "Spell ended after 0.5 s");
    }

    #[test]
    fn baseline_loop_notification_removes_ready_like_retail_muradin() {
        let mut host = TestHost::new(&[(
            "Hero",
            &[
                ("Signal.*.ApplyReady", "AnimGroupApply Ready", None),
                ("Signal.*.ApplyReady", "TimerSet 5.000000 StandReadyOutroDuration", None),
                ("TimerExpired; TimerName StandReadyOutroDuration", "AnimNotifyLoopDone ::Baseline Always Persistent", None),
                ("AnimLoopDone; AnimName ::Baseline", "AnimGroupRemove Ready", None),
                ("AnimLoopDone; AnimName ::Baseline", "AnimNotifyLoopDone ::Baseline Never Persistent", None),
            ],
        )]);
        host.animations.insert("Stand,Ready".into(), AnimationLookup::Seconds(2.0));
        let mut machine = host.machine();
        let hero = machine.create_unit_actor(&host, "Hero", 1).unwrap();
        machine.dispatch(&host, &ActorEvent::new("Signal", Some("x"), Some("ApplyReady")));
        machine.advance_to(&host, 80);
        assert_eq!(machine.instance(hero).unwrap().anim_groups.len(), 1, "timer at 80, loop notify pending");
        machine.advance_to(&host, 111);
        assert_eq!(machine.instance(hero).unwrap().anim_groups.len(), 1);
        machine.advance_to(&host, 112);
        assert!(machine.instance(hero).unwrap().anim_groups.is_empty(), "one Stand,Ready loop (32 loops) later");
        assert!(machine.instance(hero).unwrap().loop_notify.is_empty());
    }

    #[test]
    fn time_scale_stretches_clip_clock_and_anim_done() {
        let mut host = TestHost::new(&[(
            "Hero",
            &[
                ("Signal.*.Cast", "AnimPlay Spell Spell,A 0 -1.000000 -1.000000 2.000000 AsTimeScale", None),
                ("Signal.*.Slow", "AnimSetTimeScale Spell 0.500000", None),
                ("Signal.*.Timed", "AnimPlay Channel Channel 0 -1.000000 -1.000000 4.000000 AsDuration", None),
            ],
        )]);
        host.animations.insert("Spell,A".into(), AnimationLookup::Seconds(2.0));
        host.animations.insert("Channel".into(), AnimationLookup::Seconds(1.0));
        let mut machine = host.machine();
        let hero = machine.create_unit_actor(&host, "Hero", 1).unwrap();
        machine.dispatch(&host, &ActorEvent::new("Signal", Some("x"), Some("Cast")));
        let spell = machine.instance(hero).unwrap().animations[0].clone();
        assert_eq!(spell.done_loop, Some(16), "2 s clip at rate 2 = 1 s");
        machine.advance_to(&host, 8);
        machine.dispatch(&host, &ActorEvent::new("Signal", Some("x"), Some("Slow")));
        let spell = machine.instance(hero).unwrap().animations[0].clone();
        assert!((spell.clip_seconds_at(8) - 1.0).abs() < 1e-5, "half the clip after 0.5 s at rate 2");
        assert!((spell.rate - 1.0).abs() < 1e-5, "rate 2 x scale 0.5");
        assert_eq!(spell.done_loop, Some(24), "remaining 8 loops doubled to 16");
        machine.dispatch(&host, &ActorEvent::new("Signal", Some("x"), Some("Timed")));
        let channel = machine.instance(hero).unwrap().animations.iter().find(|a| a.name.as_ref() == "Channel").cloned().unwrap();
        assert!((channel.rate - 0.25).abs() < 1e-5, "1 s clip over 4 s");
        assert_eq!(channel.done_loop, Some(8 + 64));
    }

    #[test]
    fn killed_by_effect_reads_the_death_payload() {
        let host = TestHost::new(&[(
            "Hero",
            &[
                ("UnitDeath; KilledByEffect {StormBoltDamage ThunderclapDamage}", "StatusSet StunDeath 1", None),
                ("UnitDeath; !KilledByEffect {StormBoltDamage}", "StatusSet OtherDeath 1", None),
            ],
        )]);
        let mut machine = host.machine();
        let hero = machine.create_unit_actor(&host, "Hero", 3).unwrap();
        machine.dispatch(
            &host,
            &ActorEvent::new("UnitDeath", Some("HeroX"), None)
                .with_units(Some(3), Some(3))
                .scoped_to([3])
                .with_tags([Arc::from("ThunderclapDamage")]),
        );
        let instance = machine.instance(hero).unwrap();
        assert_eq!(instance.status("StunDeath"), 1);
        assert_eq!(instance.status("OtherDeath"), 1);
    }

    #[test]
    fn placement_follows_anchor_and_children_inherit_it() {
        let host = TestHost::new(&[
            ("GroundFx", &[("Effect.Blizzard.Start", "Create", None), ("ActorCreation", "Create GroundFxChild", None)]),
            ("GroundFxChild", &[]),
            ("CasterFx", &[("Effect.Blizzard.Start; At Caster", "Create", None)]),
            ("TargetFx", &[("Effect.Bolt.Start", "Create", None)]),
        ]);
        let mut machine = host.machine();
        machine.dispatch(
            &host,
            &ActorEvent::new("Effect", Some("Blizzard"), Some("Start")).with_units(Some(2), None).with_point(Some([10.0, 20.0])),
        );
        let ground = machine.find("GroundFx").next().unwrap();
        assert_eq!((ground.follow_unit, ground.point), (None, Some([10.0, 20.0])), "no target unit: ground point");
        let child = machine.find("GroundFxChild").next().unwrap();
        assert_eq!(child.point, Some([10.0, 20.0]), "children inherit placement during ActorCreation");
        let caster = machine.find("CasterFx").next().unwrap();
        assert_eq!(caster.follow_unit, Some(2));
        machine.dispatch(
            &host,
            &ActorEvent::new("Effect", Some("Bolt"), Some("Start")).with_units(Some(2), Some(7)).with_point(Some([1.0, 1.0])),
        );
        let target = machine.find("TargetFx").next().unwrap();
        assert_eq!((target.follow_unit, target.point), (Some(7), None));
    }

    #[test]
    fn targets_macros_and_unresolved_conditions_are_explicit() {
        let host = TestHost::new(&[
            (
                "Caster",
                &[
                    ("ActorCreation", "Create Child", None),
                    ("Signal.*.Swap; ValidateUnit SomeValidator", "TextureSelectById Never", None),
                    ("Signal.*.Swap", "EventMacroRun SwapMacro", None),
                ],
            ),
            ("Child", &[("ActorCreation", "Signal Hello", Some("::Creator"))]),
            ("SwapMacro", &[("", "TextureSelectById Golden_Diff", None), ("", "TextureSelectById Golden_Emis", None)]),
        ]);
        let mut machine = host.machine();
        let caster = machine.create(&host, "Caster", Some(9), None).unwrap();
        let child = machine.find("Child").next().unwrap();
        assert_eq!(child.creator, Some(caster));
        assert_eq!(child.unit, Some(9), "children inherit the creator's unit scope");
        machine.dispatch(&host, &ActorEvent::new("Signal", Some("x"), Some("Swap")));
        let caster_instance = machine.instance(caster).unwrap();
        assert_eq!(caster_instance.textures.len(), 2);
        assert!(!caster_instance.textures.iter().any(|t| t.as_ref() == "Never"));
        assert_eq!(machine.stats.unresolved_conditions.get("ValidateUnit"), Some(&1));
    }
}
