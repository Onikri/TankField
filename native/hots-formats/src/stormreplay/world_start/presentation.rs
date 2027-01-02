//! Script-visible state for presentation calls in a headless replay.
//! The dispatcher has no access to the game world or its random streams.

use hots_replay_core::galaxy_runtime::{Object, Objects};
use serde_json::Value as Json;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Dialog,
    Control,
    TextTag,
    Actor,
    ActorScope,
    Cutscene,
    Help,
    PathLine,
    Ping,
    Portrait,
    TimerWindow,
}

#[derive(Clone, Copy)]
struct Value {
    raw: u32,
    managed: bool,
}

#[derive(Default)]
struct Properties(BTreeMap<(&'static str, u32, u32), Value>);

impl Properties {
    fn get(&self, field: &'static str, slot: u32, player: u32, default: u32) -> u32 {
        self.0
            .get(&(field, slot, player))
            .or_else(|| self.0.get(&(field, slot, 16)))
            .map_or(default, |value| value.raw)
    }

    fn set(
        &mut self,
        key: (&'static str, u32, u32),
        value: Value,
        objects: &mut Objects,
    ) -> Result<(), String> {
        if value.managed {
            objects.retain(value.raw)?;
        }
        if let Some(old) = self.0.insert(key, value) {
            if old.managed {
                objects.release(old.raw);
            }
        }
        Ok(())
    }

    fn release(self, objects: &mut Objects) {
        for value in self.0.into_values().filter(|value| value.managed) {
            objects.release(value.raw);
        }
    }
}

struct Entry {
    kind: Kind,
    parent: u32,
    control_type: u32,
    fields: Properties,
    strings: BTreeMap<(u32, u32), String>,
    items: BTreeMap<u32, u32>,
}

/// A user's camera tuple at +0x78 (0x9d2510). Missing optics require the preset at 0xbf63b0.
#[derive(Clone, Copy, Default)]
struct UserCamera {
    target: Option<[i32; 2]>,
    distance: Option<i32>,
    pitch: Option<i32>,
    yaw: Option<i32>,
}

// Galaxy camera-value indices (0x207b470) and c_playerStateCameraFollow (0x20be8a6).
const CAMERA_DISTANCE: u32 = 4;
const CAMERA_PITCH: u32 = 5;
const CAMERA_YAW: u32 = 6;
const CAMERA_FOLLOW: u32 = 12;

/// The two id spaces of the script's dialogs and controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Space {
    Dialog,
    Control,
}

/// The arguments of a dialog native that name a dialog or a control. A `DialogControl*` native takes the control
/// first, except the creators that take the dialog (`DialogControlCreate` -> `0x297d850(dialog, 0, ..)`) and
/// `DialogControlDestroyAll` (`0x9f3a70` walks the dialog list); `DialogControlCreateInPanel*` and
/// `DialogControlHookup` look their parent up as a control (`0x9f4000`). `DialogControlSetPositionRelative` names
/// the control it is relative to (the dialog state keeps that control's id, `0xabaf20`);
/// `DialogControlSetPropertyAsControl` stores its value as given (`0xabb1a0`), so that stays the script's id.
fn script_id_args(name: &str) -> Vec<(usize, Space)> {
    match name {
        "DialogCreate" | "DialogLastCreated" | "DialogDestroyAll" | "DialogControlLastCreated"
        | "DialogControlHookupStandard" | "DialogControlHookupUnitStatus" | "DialogControlHookupMinimapUnitStatus" => vec![],
        "DialogControlCreate" | "DialogControlCreateFromTemplate" | "DialogControlDestroyAll" => vec![(0, Space::Dialog)],
        "DialogControlSetPositionRelative" => vec![(0, Space::Control), (3, Space::Control)],
        name if name.starts_with("DialogControl") => vec![(0, Space::Control)],
        _ => vec![(0, Space::Dialog)],
    }
}

/// The id space of what a dialog native returns, if it returns a dialog or a control.
fn script_id_result(name: &str) -> Option<Space> {
    match name {
        "DialogCreate" | "DialogLastCreated" | "DialogControlGetDialog" => Some(Space::Dialog),
        "DialogControlCreate" | "DialogControlCreateFromTemplate" | "DialogControlCreateInPanel"
        | "DialogControlCreateInPanelFromTemplate" | "DialogControlHookup" | "DialogControlHookupStandard"
        | "DialogControlHookupUnitStatus" | "DialogControlHookupMinimapUnitStatus" | "DialogControlLastCreated" => {
            Some(Space::Control)
        }
        _ => None,
    }
}

#[derive(Default)]
pub(super) struct Presentation {
    next: u32,
    entries: BTreeMap<u32, Entry>,
    last: BTreeMap<(u64, Kind), u32>,
    pub(super) dialogs: super::dialog_crc::LiveDialogs,
    /// The script's dialog and control ids (the engine's, from [`Self::dialogs`]) to this module's handles.
    script_ids: BTreeMap<(Space, u32), u32>,
    hooks: BTreeMap<(u32, u32, String, u32, u32), u32>,
    ui: Properties,
    camera: Properties,
    user_camera: [UserCamera; 16],
    replay_camera_target: [Option<[i32; 2]>; 16],
    pub(super) camera_follow: [Vec<u32>; 16],
    /// Per player the count and last point of `CameraPan` (`0x207bd60`), which writes `CPlayer+8` (`0x9e0cc0`).
    pub(super) camera_pans: [(u32, [i32; 2]); 16],
    camera_follow_override: [Option<bool>; 16],
    camera_force_follow: [bool; 16],
    /// CPlayer `+0x40` PlayerSetState bits (`0x20c3a00` -> `0x9e15e0`).
    pub(super) player_state_bits: [u32; 16],
    last_sound: BTreeMap<u64, u32>,
    // 0x9d4330 updates the visibility table for the supplied players.
    hidden_pings: u16,
    ping_allocations: u32,
    game_time: u32,
    // Frame-local UI messages (0x209f7d0 -> 0x6bdd80), independent of
    // persistent TextTag IDs and Galaxy object lifetimes.
    fidget_animations: Vec<(u32, Option<String>)>,
    combat_text: Vec<(u16, String, String, [i32; 3], Option<Object>, u32)>,
    // A ping copies the mask, model and location, without retaining VM handles.
    ping_values: BTreeMap<(u32, &'static str), Object>,
    actor_roots: BTreeMap<(&'static str, u32), u32>,
    actor_refs: BTreeMap<(u32, String), u32>,
    /// The script context of the native being run (`0x9fafd0`): the running trigger thread's entry `+0x78`
    /// (`0xa8e600`, the top of the stack `0x2f71528`), or the block at `0x2f6fc50` (context 0) outside any entry.
    pub(super) context: u64,
    /// Per context, the block's actor slots `+0` / `+4` (last created actor, its "send" copy) and `+8` / `+0xc`
    /// (scope): Galaxy handles kept with a reference each (`0x9fd640`), released in this order by `0x9fa360`.
    last_actors: BTreeMap<u64, [u32; 4]>,
    unit_status: BTreeMap<u32, u32>,
    path_serial: u32,
    path_revision: u32,
    path_waypoints: BTreeMap<u32, Vec<[i32; 2]>>,
    text_expressions: BTreeMap<(u64, String), BTreeMap<String, Object>>,
    /// Full fields of `TransmissionSource` objects (`0x20daf70`), keyed by their Galaxy handle.
    transmission_sources: BTreeMap<u32, super::transmissions::SourceObject>,
}

/// `0x2070600` (an actor handle object, vtable `0x2fa4868`) / `0x2070670` (a scope, `0x2fa48f0`): a new Galaxy handle
/// (`0x1ff7280`, no reference yet) naming the presentation actor or scope `id` (0: none).
fn actor_handle(kind: Kind, id: u32, objects: &mut Objects) -> Result<u32, String> {
    objects.create(if kind == Kind::ActorScope { Object::ActorScope(id) } else { Object::Actor(id) })
}

/// The presentation id an actor or scope handle names (0 for anything else).
fn target(objects: &Objects, handle: u32) -> u32 {
    match objects.get(handle) {
        Some(Object::Actor(id) | Object::ActorScope(id)) => *id,
        _ => 0,
    }
}

fn players(objects: &Objects, group: u32) -> Result<impl Iterator<Item = u32>, String> {
    let Some(Object::PlayerGroup(mask)) = objects.get(group) else {
        return Err("presentation operation needs a player group".into());
    };
    let mask = *mask;
    Ok((0..16).filter(move |player| mask & (1 << player) != 0))
}

fn property_type(name: &str) -> Option<(&'static str, bool)> {
    Some(match name {
        "Bool" => ("bool", false),
        "Color" => ("color", false),
        "Control" => ("control", false),
        "Fixed" => ("fixed", false),
        "Int" => ("int", false),
        // [wave 11, 2026-12-08] 0x2095d40 copies the text (0x280ca0 on its +0x10) into the property: the
        // handle is not held.
        "Text" => ("text", false),
        "Timer" => ("timer", true),
        "Unit" => ("unit", false),
        "UnitGroup" => ("unitGroup", true),
        _ => return None,
    })
}

fn ping_field(name: &str, prefix: &str) -> Option<(&'static str, bool)> {
    Some(match name.strip_prefix(prefix)? {
        "Color" => ("Color", false),
        "Depth" => ("Depth", false),
        "Duration" => ("Duration", false),
        "Model" => ("Model", true),
        "Observer" => ("Observer", false),
        "PlayerGroup" => ("PlayerGroup", true),
        "Position" => ("Position", true),
        "Rotation" => ("Rotation", false),
        "Scale" => ("Scale", false),
        "Tooltip" => ("Tooltip", true),
        "Unit" => ("Unit", false),
        "UsePlayerVision" => ("UsePlayerVision", false),
        "UseUnitTeamColor" => ("UseUnitTeamColor", false),
        "UseUnitVisibility" => ("UseUnitVisibility", false),
        "Visible" => ("Visible", false),
        _ => return None,
    })
}

impl Presentation {
    /// Soundtrack playback is client audio: nothing of it reaches the simulation (`SoundtrackWait` waits on the
    /// clients' done reports, `0xa8d710` kind 4). Only the player group is checked.
    pub(super) fn play_soundtrack(&mut self, group: u32, objects: &Objects) -> Result<(), String> {
        players(objects, group)?.for_each(drop);
        Ok(())
    }

    pub(super) fn finish_thread(&mut self, thread: u64, objects: &mut Objects) {
        self.last.retain(|(owner, _), _| *owner != thread);
        if let Some(sound) = self.last_sound.remove(&thread) {
            objects.release(sound);
        }
        self.text_expressions
            .retain(|(owner, _), _| *owner != thread);
    }

    /// The fields of a live transmission source (`0x20daf70` object behind a type 0x14 handle).
    pub(super) fn transmission_source(&self, handle: u32) -> Option<&super::transmissions::SourceObject> {
        self.transmission_sources.get(&handle)
    }

    /// This module's handle of the script's dialog or control id (0 stays 0).
    fn handle(&self, space: Space, id: u32) -> Result<u32, String> {
        if id == 0 {
            return Ok(0);
        }
        self.script_ids.get(&(space, id)).copied().ok_or_else(|| format!("no {space:?} with script id {id}"))
    }

    /// The engine's id of a dialog or control handle, as the script receives it.
    fn script_id(&mut self, space: Space, handle: u32) -> Result<u32, String> {
        if handle == 0 {
            return Ok(0);
        }
        let id = match space {
            Space::Dialog => self.dialogs.dialog_id(handle),
            Space::Control => self.dialogs.relative(handle),
        }
        .ok_or_else(|| format!("{space:?} {handle} has no engine id (0x9f2460 state not ported)"))?;
        self.script_ids.insert((space, id), handle);
        Ok(id)
    }

    fn allocate(
        &mut self,
        thread: u64,
        kind: Kind,
        parent: u32,
        control_type: u32,
    ) -> Result<u32, String> {
        let id = self.register(kind, parent, control_type)?;
        self.last.insert((thread, kind), id);
        Ok(id)
    }

    fn register(&mut self, kind: Kind, parent: u32, control_type: u32) -> Result<u32, String> {
        let id = self.next_id()?;
        self.add_entry(id, kind, parent, control_type);
        Ok(id)
    }

    fn add_entry(&mut self, id: u32, kind: Kind, parent: u32, control_type: u32) {
        self.entries.insert(
            id,
            Entry {
                kind,
                parent,
                control_type,
                fields: Properties::default(),
                strings: BTreeMap::new(),
                items: BTreeMap::new(),
            },
        );
    }

    /// A client actor or scope: a presentation id. The Galaxy handles that name it are separate objects
    /// ([`actor_handle`]).
    fn actor_entry(&mut self, kind: Kind, parent: u32) -> Result<u32, String> {
        let id = self.next_id()?;
        self.add_entry(id, kind, parent, 0);
        Ok(id)
    }

    /// `0x9fd640(0x9fafd0() + 4 * slot, handle)`: the new handle referenced before the old one is released.
    fn set_last_actor(&mut self, slot: usize, handle: u32, objects: &mut Objects) -> Result<(), String> {
        let slots = self.last_actors.entry(self.context).or_default();
        let old = slots[slot];
        if old != handle {
            objects.retain(handle)?;
            slots[slot] = handle;
            objects.release(old);
        }
        Ok(())
    }

    fn last_actor(&self, slot: usize) -> u32 {
        self.last_actors.get(&self.context).map_or(0, |slots| slots[slot])
    }

    /// `0x9fa360(entry + 0x78)` when a trigger thread's entry is freed: its actor slots `+0`..`+0xc` released first.
    pub(super) fn release_last_actors(&mut self, context: u64, objects: &mut Objects) {
        if context == 0 {
            return;
        }
        for handle in self.last_actors.remove(&context).unwrap_or_default() {
            objects.release(handle);
        }
    }

    /// A portrait the engine names by a constant id (`PortraitGetGame` / `PortraitGetPlanetPanel`).
    fn fixed_portrait(&mut self, id: u32) -> u32 {
        if !self.entries.contains_key(&id) {
            self.add_entry(id, Kind::Portrait, 0, 0);
        }
        id
    }

    fn next_id(&mut self) -> Result<u32, String> {
        self.next = self
            .next
            .checked_add(1)
            .filter(|&id| id < 1 << 16)
            .ok_or("presentation ID space exhausted")?;
        Ok(self.next)
    }

    fn destroy(&mut self, id: u32, objects: &mut Objects) {
        if id == 0 {
            return;
        }
        self.dialogs.remove(id);
        if let Some(entry) = self.entries.remove(&id) {
            if entry.kind == Kind::PathLine {
                self.path_revision = self.path_revision.wrapping_add(1);
            }
            entry.fields.release(objects);
        }
        self.last.retain(|_, handle| *handle != id);
        self.ping_values.retain(|(ping, _), _| *ping != id);
        self.path_waypoints.remove(&id);
        self.actor_roots.retain(|_, handle| *handle != id);
        self.actor_refs
            .retain(|(scope, _), handle| *scope != id && *handle != id);
        self.hooks.retain(|_, handle| *handle != id);
        let children: Vec<_> = self
            .entries
            .iter()
            .filter_map(|(&child, item)| (item.parent == id).then_some(child))
            .collect();
        for child in children {
            self.destroy(child, objects);
        }
    }

    fn last(&self, thread: u64, kind: Kind) -> u32 {
        self.last.get(&(thread, kind)).copied().unwrap_or(0)
    }

    fn existing(&self, id: u32, kind: Kind) -> bool {
        self.entries
            .get(&id)
            .is_some_and(|entry| entry.kind == kind)
    }

    fn destroy_kind(&mut self, kind: Kind, objects: &mut Objects) {
        let ids: Vec<_> = self
            .entries
            .iter()
            .filter_map(|(&id, entry)| (entry.kind == kind).then_some(id))
            .collect();
        for id in ids {
            self.destroy(id, objects);
        }
    }

    /// `ActorScopeFromUnit` (`0x206df20`): 0 for the unit value 0 or -1, else a new scope handle (`0x2070670`)
    /// naming the unit's actor scope (`0x1cd46c0`; none when the unit is not live here).
    pub(super) fn actor_unit_scope(&mut self, unit: u32, live: bool, objects: &mut Objects) -> Result<u32, String> {
        if unit.wrapping_add(1) & !1 == 0 {
            return Ok(0);
        }
        let scope = if live { self.actor_root("unit", unit, Kind::ActorScope)? } else { 0 };
        actor_handle(Kind::ActorScope, scope, objects)
    }

    pub(super) fn create_unit_path(
        &mut self,
        thread: u64,
        group: u32,
        unit: Option<(u32, i32)>,
        objects: &mut Objects,
    ) -> Result<u32, String> {
        self.last.remove(&(thread, Kind::PathLine));
        let (Some((unit, facing)), Some(Object::PlayerGroup(audience))) = (unit, objects.get(group)) else {
            return Ok(0);
        };
        let audience = u32::from(*audience);
        let id = self.allocate(thread, Kind::PathLine, 0, 0)?;
        self.path_revision = self.path_revision.wrapping_add(1);
        self.path_serial = self.path_serial.checked_add(1).ok_or("path serial overflow")?;
        // The unit attachment follows XYZ, keeping the facing captured at creation.
        self.set(id, "pathFacing", 0, std::iter::once(16), facing as u32, false, objects)?;
        self.set(id, "pathSerial", 0, std::iter::once(16), self.path_serial, false, objects)?;
        self.set(id, "unit", 0, std::iter::once(16), unit, false, objects)?;
        self.set(
            id,
            "audience",
            0,
            std::iter::once(16),
            audience,
            false,
            objects,
        )?;
        Ok(id)
    }

    fn actor_root(&mut self, source: &'static str, id: u32, kind: Kind) -> Result<u32, String> {
        if id == 0 {
            return Ok(0);
        }
        if let Some(&handle) = self.actor_roots.get(&(source, id)) {
            return Ok(handle);
        }
        let handle = if matches!(kind, Kind::Actor | Kind::ActorScope) {
            self.actor_entry(kind, 0)?
        } else {
            self.register(kind, 0, 0)?
        };
        self.actor_roots.insert((source, id), handle);
        if kind == Kind::ActorScope {
            let main = self.actor_entry(Kind::Actor, handle)?;
            self.actor_refs.insert((handle, "::Main".into()), main);
        }
        Ok(handle)
    }

    fn actor_from(&self, objects: &Objects, scope: u32, token: &str) -> u32 {
        match token {
            "::LastCreated" => target(objects, self.last_actor(0)),
            "::LastCreatedSend" => target(objects, self.last_actor(1)),
            "::Self" if self.existing(scope, Kind::Actor) => scope,
            _ => self
                .actor_refs
                .get(&(scope, token.into()))
                .copied()
                .filter(|&id| self.existing(id, Kind::Actor))
                .unwrap_or(0),
        }
    }

    fn actor_message(&mut self, actor: u32, message: &str, objects: &mut Objects) {
        if !self.existing(actor, Kind::Actor) {
            return;
        }
        let mut words = message.split_ascii_whitespace();
        match (words.next(), words.next()) {
            (Some("AliasAdd"), Some(alias)) => {
                self.actor_refs.insert((0, alias.into()), actor);
            }
            (Some("AliasRemove"), Some(alias)) => {
                if self.actor_refs.get(&(0, alias.into())) == Some(&actor) {
                    self.actor_refs.remove(&(0, alias.into()));
                }
            }
            (Some("Destroy" | "DestroyImmediate"), _) => self.destroy(actor, objects),
            _ => {}
        }
    }

    fn set(
        &mut self,
        id: u32,
        field: &'static str,
        slot: u32,
        scope: impl Iterator<Item = u32>,
        raw: u32,
        managed: bool,
        objects: &mut Objects,
    ) -> Result<u32, String> {
        if let Some(entry) = self.entries.get_mut(&id) {
            for player in scope {
                entry
                    .fields
                    .set((field, slot, player), Value { raw, managed }, objects)?;
            }
        }
        Ok(0)
    }

    fn get(&self, id: u32, field: &'static str, slot: u32, player: u32, default: u32) -> u32 {
        self.entries
            .get(&id)
            .map_or(0, |entry| entry.fields.get(field, slot, player, default))
    }

    pub fn add_combat_text(
        &mut self,
        [group, template, style, text, seed]: [u32; 5],
        position: [i32; 3],
        objects: &Objects,
    ) -> Result<(), String> {
        let Some(Object::PlayerGroup(mask)) = objects.get(group) else {
            return Err("floating combat text needs a player group".into());
        };
        let (template, style) = (objects.string(template)?.to_owned(), objects.string(style)?.to_owned());
        self.combat_text.push((*mask, template, style, position, objects.get(text).cloned(), seed));
        Ok(())
    }

    fn hookup(
        &mut self,
        thread: u64,
        parent: u32,
        control_type: u32,
        path: String,
        unit: u32,
        scope: u32,
    ) -> Result<u32, String> {
        if !(1..=31).contains(&control_type) || path.is_empty() {
            self.last.insert((thread, Kind::Control), 0);
            return Ok(0);
        }
        let key = (parent, control_type, path, unit, scope);
        if let Some(&id) = self.hooks.get(&key) {
            self.last.insert((thread, Kind::Control), id);
            return Ok(id);
        }
        let id = self.allocate(thread, Kind::Control, parent, control_type)?;
        self.hooks.insert(key, id);
        Ok(id)
    }

    // 0x9b4730 sends the unit animation to +0x210. The turret form
    // (0x1b7a310, message 0x81) also carries its turret catalog link.
    pub(super) fn fidget_animation(&mut self, tag: u32, turret: Option<&str>) {
        self.fidget_animations.push((tag, turret.map(str::to_owned)));
    }

    pub(super) fn begin_frame(&mut self) {
        self.fidget_animations.clear();
        self.combat_text.clear();
    }

    pub(super) fn invoke(
        &mut self,
        thread: u64,
        name: &str,
        args: &[u32],
        objects: &mut Objects,
    ) -> Result<u32, String> {
        if !name.starts_with("Dialog") {
            return self.invoke_inner(thread, name, args, objects);
        }
        // The script holds the engine's ids: a dialog's from `0x2f6fbc0` (`0x9f3510`), a control's from
        // `0x2f6fbc4` (`0x9f4480`, `0x9f4610`), two counters apart from every other presentation object.
        let mut handles = args.to_vec();
        for (index, space) in script_id_args(name) {
            if let Some(value) = handles.get_mut(index) {
                *value = self.handle(space, *value).map_err(|error| format!("{name}: {error}"))?;
            }
        }
        let result = self.invoke_inner(thread, name, &handles, objects)?;
        self.dialogs.record(name, &handles, result, objects)?;
        match script_id_result(name) {
            Some(space) => self.script_id(space, result).map_err(|error| format!("{name}: {error}")),
            None => Ok(result),
        }
    }

    fn invoke_inner(
        &mut self,
        thread: u64,
        name: &str,
        args: &[u32],
        objects: &mut Objects,
    ) -> Result<u32, String> {
        // 0x2095990 copies the contents out of the VM string. Keeping a
        // reference here changes the free list observed by later SoundWaits.
        if let ("DialogControlSetPropertyAsString", [id, slot, group, value]) = (name, args) {
            if let Some(entry) = self.entries.get_mut(id).filter(|_| *slot <= 0x52) {
                let text = objects.string(*value)?;
                for player in players(objects, *group)? {
                    entry.strings.insert((*slot, player), text.to_owned());
                }
            }
            return Ok(0);
        }
        if let ("DialogControlGetPropertyAsString", [id, slot, player]) = (name, args) {
            return match self.entries.get(id).and_then(|e| e.strings.get(&(*slot, *player))) {
                Some(text) => objects.create(Object::String(text.clone())),
                None => Ok(0),
            };
        }
        // The property ABI shares the same dispatch for scalar and retained values.
        if let (Some((field, managed)), [id, slot, group, value]) = (
            name.strip_prefix("DialogControlSetPropertyAs")
                .and_then(property_type),
            args,
        ) {
            return self.set(
                *id,
                field,
                *slot,
                players(objects, *group)?,
                *value,
                managed,
                objects,
            );
        }
        if let (Some((field, _)), [id, slot, player]) = (
            name.strip_prefix("DialogControlGetPropertyAs")
                .and_then(property_type),
            args,
        ) {
            if field == "text" {
                return Err("DialogControlGetPropertyAsText: the property holds a copy of the text (0x2095d40); its getter is not ported".into());
            }
            return Ok(self.get(*id, field, *slot, *player, 0));
        }
        let one = |value| std::iter::once(value);
        match (name, args) {
            ("UnitStatusBarOverride", [unit, state]) => {
                self.unit_status.insert(*unit, *state);
                Ok(0)
            }
            ("UnitStatusBarClearOverride", [unit]) => {
                self.unit_status.remove(unit);
                Ok(0)
            }
            ("DialogSetPositionRelativeToUnitWithAnchor", [dialog, unit, attach, anchor, x, y]) => {
                for (field, raw, managed) in [
                    ("unit", *unit, false),
                    ("attach", *attach, true),
                    ("anchor", *anchor, false),
                    ("x", *x, false),
                    ("y", *y, false),
                ] {
                    self.set(*dialog, field, 0, one(16), raw, managed, objects)?;
                }
                Ok(0)
            }
            (
                "DialogControlSetPositionRelative",
                [id, group, anchor, relative, relative_anchor, x, y],
            ) => {
                for (field, raw) in [
                    ("anchor", *anchor),
                    ("relative", *relative),
                    ("relativeAnchor", *relative_anchor),
                    ("x", *x),
                    ("y", *y),
                ] {
                    self.set(
                        *id,
                        field,
                        0,
                        players(objects, *group)?,
                        raw,
                        false,
                        objects,
                    )?;
                }
                Ok(0)
            }
            ("DialogControlSetObservedType", [id, value]) => {
                self.set(*id, "observedType", 0, one(16), *value, false, objects)
            }
            ("DialogControlRemovePlayersFromMask", [id, slot @ 0..=0x52, group]) => {
                if let Some(entry) = self.entries.get_mut(id) {
                    for player in players(objects, *group)? {
                        entry.strings.remove(&(*slot, player));
                        for kind in [
                            "bool",
                            "color",
                            "control",
                            "fixed",
                            "int",
                            "text",
                            "timer",
                            "unit",
                            "unitGroup",
                        ] {
                            if let Some(value) = entry.fields.0.remove(&(kind, *slot, player)) {
                                if value.managed {
                                    objects.release(value.raw);
                                }
                            }
                        }
                    }
                }
                Ok(0)
            }
            ("TextTagSetTime", [id, kind, value]) => {
                self.set(*id, "time", *kind, one(16), *value, false, objects)
            }
            ("UISetWorldVisible" | "UISetMode" | "UISetDragSelectEnabled", [group, value, ..]) => {
                let field = match name {
                    "UISetMode" => "mode",
                    "UISetDragSelectEnabled" => "dragSelect",
                    _ => "worldVisible",
                };
                for player in players(objects, *group)? {
                    self.ui.set(
                        (field, 0, player),
                        Value {
                            raw: *value,
                            managed: false,
                        },
                        objects,
                    )?;
                }
                Ok(0)
            }
            ("UISetHotkeyProfile", [group, profile]) => {
                for player in players(objects, *group)? {
                    self.ui.set(
                        ("hotkeyProfile", 0, player),
                        Value {
                            raw: *profile,
                            managed: true,
                        },
                        objects,
                    )?;
                }
                Ok(0)
            }
            ("UISetTargetingOrder", [group, units, order, enabled]) => {
                for player in players(objects, *group)? {
                    self.ui.set(
                        ("targetingUnits", 0, player),
                        Value {
                            raw: *units,
                            managed: true,
                        },
                        objects,
                    )?;
                    self.ui.set(
                        ("targetingOrder", 0, player),
                        Value {
                            raw: *order,
                            managed: true,
                        },
                        objects,
                    )?;
                    self.ui.set(
                        ("targetingEnabled", 0, player),
                        Value {
                            raw: *enabled,
                            managed: false,
                        },
                        objects,
                    )?;
                }
                Ok(0)
            }
            (
                "UIShowCustomDialog" | "UIShowCustomDialogWithTemplate",
                [group, kind, title, body, modal, template @ ..],
            ) => {
                for player in players(objects, *group)? {
                    for (field, raw) in [
                        ("dialogTitle", *title),
                        ("dialogBody", *body),
                        ("dialogTemplate", template.first().copied().unwrap_or(0)),
                    ] {
                        self.ui.set(
                            (field, *kind, player),
                            Value { raw, managed: true },
                            objects,
                        )?;
                    }
                    self.ui.set(
                        ("dialogModal", *kind, player),
                        Value {
                            raw: *modal,
                            managed: false,
                        },
                        objects,
                    )?;
                }
                Ok(0)
            }
            (
                "UISetSelectionTypeEnabled" | "UISetCommandAllowed" | "UISetHotkeyAllowed",
                [group, index, enabled],
            ) => {
                let field = match name {
                    "UISetSelectionTypeEnabled" => "selectionType",
                    "UISetCommandAllowed" => "commandAllowed",
                    _ => "hotkeyAllowed",
                };
                for player in players(objects, *group)? {
                    self.ui.set(
                        (field, *index, player),
                        Value {
                            raw: *enabled,
                            managed: false,
                        },
                        objects,
                    )?;
                }
                Ok(0)
            }
            ("UIClearCustomMenuItemList", [group]) => {
                let mask: Vec<_> = players(objects, *group)?.collect();
                self.ui.0.retain(|(field, _, player), _| {
                    *field != "customMenu" || !mask.contains(player)
                });
                Ok(0)
            }
            // The actor natives (`0x206cdc0`..`0x206e0b0`): every one that returns an actor or a scope makes a new
            // Galaxy handle naming it (`0x2070600` actor, `0x2070670` scope), except the `*LastCreated*` reads of
            // the context's slots; the client side resolves the names (presentation ids here).
            ("ActorCreate" | "ActorRegionCreate", [scope, _catalog, rest @ ..]) => {
                // 0x206d960: no region (handle kind 13), no actor.
                if name == "ActorRegionCreate"
                    && !matches!(
                        rest.last().and_then(|region| objects.get(*region)),
                        Some(Object::MapRegion(_) | Object::MapBounds(_) | Object::CircleRegion { .. })
                    )
                {
                    return Ok(0);
                }
                // Not a scope handle: a new scope, made the context's last created (+8, +0xc).
                let scope = if matches!(objects.get(*scope), Some(Object::ActorScope(_))) {
                    *scope
                } else {
                    let id = self.actor_entry(Kind::ActorScope, 0)?;
                    let handle = actor_handle(Kind::ActorScope, id, objects)?;
                    self.set_last_actor(2, handle, objects)?;
                    self.set_last_actor(3, handle, objects)?;
                    handle
                };
                let parent = target(objects, scope);
                let id = self.actor_entry(Kind::Actor, parent)?;
                let handle = actor_handle(Kind::Actor, id, objects)?;
                self.set_last_actor(0, handle, objects)?;
                self.set_last_actor(1, handle, objects)?;
                Ok(handle)
            }
            ("ActorLastCreated", []) => Ok(self.last_actor(0)),
            ("ActorLastCreatedSend", []) => Ok(self.last_actor(1)),
            ("ActorScopeLastCreated", []) => Ok(self.last_actor(2)),
            ("ActorScopeLastCreatedSend", []) => Ok(self.last_actor(3)),
            ("ActorFrom", [token]) => {
                if *token == 0 {
                    return Ok(0);
                }
                let id = self.actor_from(objects, 0, objects.string(*token)?);
                actor_handle(Kind::Actor, id, objects)
            }
            ("ActorFromActor" | "ActorFromScope" | "ActorRefGet", [source, token]) => {
                if *source == 0 {
                    return Ok(0);
                }
                let id = self.actor_from(objects, target(objects, *source), objects.string(*token)?);
                actor_handle(Kind::Actor, id, objects)
            }
            ("ActorScopeRefGet", [source, token]) => {
                if *source == 0 || *token == 0 {
                    return Ok(0);
                }
                let id = self.actor_from(objects, target(objects, *source), objects.string(*token)?);
                actor_handle(Kind::Actor, id, objects)
            }
            ("ActorRefSet" | "ActorScopeRefSet", [source, token, actor]) => {
                let key = (target(objects, *source), objects.string(*token)?.to_owned());
                let actor = target(objects, *actor);
                if self.existing(actor, Kind::Actor) {
                    self.actor_refs.insert(key, actor);
                } else {
                    self.actor_refs.remove(&key);
                }
                Ok(0)
            }
            ("ActorFromDoodad", [id]) => {
                let id = self.actor_root("doodad", *id, Kind::Actor)?;
                actor_handle(Kind::Actor, id, objects)
            }
            ("ActorFromPortrait", [id]) if self.existing(*id, Kind::Portrait) => {
                let id = self.actor_root("portrait", *id, Kind::Actor)?;
                actor_handle(Kind::Actor, id, objects)
            }
            ("ActorFromDialogControl", [id]) if self.existing(*id, Kind::Control) => {
                let id = self.actor_root("dialog control", *id, Kind::Actor)?;
                actor_handle(Kind::Actor, id, objects)
            }
            ("ActorFromPortrait" | "ActorFromDialogControl", [_]) => Ok(0),
            ("ActorScopeCreate", [name]) => {
                let name = objects.string(*name)?.to_owned();
                let id = self.actor_entry(Kind::ActorScope, 0)?;
                if !name.is_empty() {
                    self.actor_refs.insert((0, name), id);
                }
                let handle = actor_handle(Kind::ActorScope, id, objects)?;
                self.set_last_actor(2, handle, objects)?;
                self.set_last_actor(3, handle, objects)?;
                Ok(handle)
            }
            ("ActorScopeFrom", [token]) => {
                if *token == 0 {
                    return Ok(0);
                }
                let id = match objects.string(*token)? {
                    "::LastCreated" => target(objects, self.last_actor(2)),
                    "::LastCreatedSend" => target(objects, self.last_actor(3)),
                    name => self
                        .actor_refs
                        .get(&(0, name.into()))
                        .copied()
                        .filter(|&id| self.existing(id, Kind::ActorScope))
                        .unwrap_or(0),
                };
                actor_handle(Kind::ActorScope, id, objects)
            }
            ("ActorScopeFromActor", [actor]) => {
                if *actor == 0 {
                    return Ok(0);
                }
                let id = self
                    .entries
                    .get(&target(objects, *actor))
                    .filter(|entry| entry.kind == Kind::Actor)
                    .map_or(0, |entry| entry.parent);
                actor_handle(Kind::ActorScope, id, objects)
            }
            ("ActorScopeFromPortrait", [id]) if self.existing(*id, Kind::Portrait) => {
                let id = self.actor_root("portrait scope", *id, Kind::ActorScope)?;
                actor_handle(Kind::ActorScope, id, objects)
            }
            ("ActorScopeFromDialogControl", [id]) if self.existing(*id, Kind::Control) => {
                let id = self.actor_root("dialog control scope", *id, Kind::ActorScope)?;
                actor_handle(Kind::ActorScope, id, objects)
            }
            ("ActorScopeFromPortrait" | "ActorScopeFromDialogControl", [_]) => Ok(0),
            ("ActorScopeKill", [scope]) => {
                let id = target(objects, *scope);
                if self.existing(id, Kind::ActorScope) {
                    self.destroy(id, objects);
                }
                Ok(0)
            }
            ("ActorSend", [actor, msg]) => {
                let message = objects.string(*msg)?.to_owned();
                self.actor_message(target(objects, *actor), &message, objects);
                Ok(0)
            }
            ("ActorSendTo" | "ActorScopeSend", [scope, rest @ ..]) => {
                let scope = target(objects, *scope);
                let (actor, msg) = match rest {
                    [token, msg] => (self.actor_from(objects, scope, objects.string(*token)?), *msg),
                    [msg] => (self.actor_from(objects, scope, "::Main"), *msg),
                    _ => return Err(format!("invalid {name} arguments")),
                };
                let message = objects.string(msg)?.to_owned();
                self.actor_message(actor, &message, objects);
                Ok(0)
            }
            ("ActorSendAsText" | "ActorSendToAsText", [_, rest @ ..]) => {
                if !matches!(
                    objects.get(*rest.last().ok_or("missing actor message")?),
                    Some(
                        Object::ExternalText(_)
                            | Object::TextLiteral(_)
                            | Object::TextParts(_)
                            | Object::TextExpression { .. }
                            | Object::FixedText { .. }
                    ) | None
                ) {
                    return Err("invalid actor text message".into());
                }
                Ok(0)
            }
            ("PingSetPlayerPingsShown", [group, enabled]) => {
                if let Some(Object::PlayerGroup(mask)) = objects.get(*group) {
                    if *enabled != 0 { self.hidden_pings &= !mask; } else { self.hidden_pings |= mask; }
                }
                Ok(0)
            }
            (
                "PingCreate"
                | "PingCreateWithPlayerId"
                | "PingCreateFromData"
                | "PingCreateFromDataWithPlayerId",
                [group, model, point, extra @ ..],
            ) => {
                let id = self.allocate(thread, Kind::Ping, 0, 0)?;
                self.ping_allocations = self.ping_allocations.saturating_add(1);
                if matches!(name, "PingCreate" | "PingCreateWithPlayerId") {
                    if let ([_, _, kind, tail @ ..], Some([x, y, 0])) = (extra, objects.point_position(*point)) {
                        let player = tail.first().copied().unwrap_or(u32::MAX);
                        let player = if player == u32::MAX { 16 } else { player };
                        let model = objects.string(*model)?.to_owned();
                        self.entries.get_mut(&id).unwrap().strings.insert((0, 16), model);
                        for (key, value) in [
                            ("Serial", self.ping_allocations), ("Player", player), ("Type", *kind),
                            ("X", x as u32), ("Y", y as u32), ("Created", self.game_time),
                        ] {
                            self.set(id, key, 0, one(16), value, false, objects)?;
                        }
                    }
                }
                for (field, value) in [
                    ("PlayerGroup", *group),
                    ("Model", *model),
                    ("Position", *point),
                ] {
                    if let Some(obj) = objects.get(value) {
                        self.ping_values.insert((id, field), obj.clone());
                    }
                }
                if let [color, duration, ..] = extra {
                    self.set(id, "Color", 0, one(16), *color, false, objects)?;
                    self.set(id, "Duration", 0, one(16), *duration, false, objects)?;
                }
                self.set(id, "Visible", 0, one(16), 1, false, objects)?;
                Ok(id)
            }
            ("PathLastCreated", []) => Ok(self.last(thread, Kind::PathLine)),
            ("PathDestroy", [id]) if self.existing(*id, Kind::PathLine) => {
                self.destroy(*id, objects);
                Ok(0)
            }
            ("PathDestroy", [_]) => Ok(0),
            ("PathAddWayPoint", [id, point]) if self.existing(*id, Kind::PathLine) => {
                if let Some([x, y, _]) = objects.point_position(*point) {
                    self.path_waypoints.entry(*id).or_default().push([x, y]);
                }
                Ok(0)
            }
            ("PathAddWayPoint", [_, _]) => Ok(0),
            ("PathClearWayPoints", [id]) => {
                self.path_waypoints.remove(id);
                Ok(0)
            }
            (name, [id, rest @ ..]) if path_line_field(name, "PathSet").is_some() => {
                let (field, managed) = path_line_field(name, "PathSet").unwrap();
                let (slot, value) = match *rest {
                    [value] => (0, value),
                    [slot, value] => (slot, value),
                    _ => return Err("invalid path display property".into()),
                };
                if self.existing(*id, Kind::PathLine) {
                    if field == "color" && slot == u32::MAX {
                        for index in 0..2 {
                            self.set(*id, field, index, std::iter::once(16), value, false, objects)?;
                        }
                        return Ok(0);
                    }
                    if field == "destinationPoint" {
                        // The path contains a location by value. Holding the VM
                        // point until PathDestroy shifts subsequent sound handles.
                        let xyz = objects.point_position(value).ok_or("missing path destination")?;
                        for (axis, component) in ["destX", "destY", "destZ"].into_iter().zip(xyz) {
                            self.set(*id, axis, 0, std::iter::once(16), component as u32, false, objects)?;
                        }
                        self.set(*id, field, slot, std::iter::once(16), 1, false, objects)?;
                        return Ok(0);
                    }
                    if field == "lineTexture" {
                        let entry = self.entries.get_mut(id).expect("existing path");
                        if value == 0 {
                            entry.strings.remove(&(slot, 16));
                        } else {
                            entry.strings.insert((slot, 16), objects.string(value)?.to_owned());
                        }
                    }
                    self.set(
                        *id,
                        field,
                        slot,
                        std::iter::once(16),
                        value,
                        managed,
                        objects,
                    )?;
                }
                Ok(0)
            }
            (name, [id, rest @ ..]) if path_line_field(name, "PathGet").is_some() => {
                let (field, _) = path_line_field(name, "PathGet").unwrap();
                let slot = rest.first().copied().unwrap_or_default();
                if field == "destinationPoint" && self.get(*id, field, slot, 16, 0) != 0 {
                    let position = ["destX", "destY", "destZ"].map(|axis| self.get(*id, axis, 0, 16, 0) as i32);
                    return objects.create(Object::PointWithFacing { position, facing: 0 });
                }
                Ok(self.get(*id, field, slot, 16, 0))
            }
            ("PingLastCreated", []) => Ok(self.last(thread, Kind::Ping)),
            ("PingDestroy", [id]) if self.existing(*id, Kind::Ping) => {
                self.destroy(*id, objects);
                Ok(0)
            }
            ("PingDestroy", [_]) => Ok(0),
            ("PingDestroyAll", []) => {
                self.destroy_kind(Kind::Ping, objects);
                Ok(0)
            }
            (name, [id, value]) if ping_field(name, "PingSet").is_some() => {
                let (field, managed) = ping_field(name, "PingSet").unwrap();
                if self.existing(*id, Kind::Ping) {
                    if !matches!(field, "Scale" | "Color" | "Duration" | "Visible" | "PlayerGroup") {
                        self.entries.get_mut(id).unwrap().strings.remove(&(0, 16));
                    }
                    if matches!(field, "PlayerGroup" | "Position" | "Model") {
                        self.ping_values.remove(&(*id, field));
                        if let Some(obj) = objects.get(*value) {
                            self.ping_values.insert((*id, field), obj.clone());
                        }
                    } else {
                        self.set(*id, field, 0, one(16), *value, managed, objects)?;
                    }
                }
                Ok(0)
            }
            (name, [id]) if ping_field(name, "PingGet").is_some() => {
                let (field, _) = ping_field(name, "PingGet").unwrap();
                if let Some(value) = self.ping_values.get(&(*id, field)) {
                    return objects.create(value.clone());
                }
                Ok(self.get(*id, field, 0, 16, 0))
            }
            ("PingIsVisible", [id]) => Ok(self.get(*id, "Visible", 0, 16, 0)),
            ("PortraitCreate", _) => self.allocate(thread, Kind::Portrait, 0, 0),
            // 0x20cc200 / 0x20cc210 return the fixed ids 0x10000 / 0x30000 (above every allocated id).
            ("PortraitGetGame", []) => Ok(self.fixed_portrait(0x10000)),
            ("PortraitGetPlanetPanel", []) => Ok(self.fixed_portrait(0x30000)),
            ("PortraitLastCreated", []) => Ok(self.last(thread, Kind::Portrait)),
            ("PortraitDestroy", [id]) if self.existing(*id, Kind::Portrait) => {
                self.destroy(*id, objects);
                Ok(0)
            }
            ("PortraitDestroy", [_]) => Ok(0),
            ("PortraitDestroyAll", []) => {
                self.destroy_kind(Kind::Portrait, objects);
                Ok(0)
            }
            ("PortraitSetVisible", [id, group, flag, _]) => self.set(
                *id,
                "Visible",
                0,
                players(objects, *group)?,
                *flag,
                false,
                objects,
            ),
            ("PortraitVisible", [id, player]) => Ok(self.get(*id, "Visible", 0, *player, 0)),
            ("PortraitGetTriggerControl", [id, ty]) | ("CutsceneGetTriggerControl", [id, ty]) => {
                let kind = if name.starts_with("Portrait") {
                    Kind::Portrait
                } else {
                    Kind::Cutscene
                };
                if !self.existing(*id, kind) {
                    return Ok(0);
                }
                self.hookup(thread, *id, *ty, name.to_owned(), 0, 0)
            }
            ("CutsceneCreate" | "CutsceneCreateNew" | "CutsceneCreateNoPosition", [asset, ..]) => {
                if objects.string(*asset)?.is_empty() {
                    return Ok(0);
                }
                self.allocate(thread, Kind::Cutscene, 0, 0)
            }
            ("CutsceneLastCreated", []) => Ok(self.last(thread, Kind::Cutscene)),
            ("CutsceneStop", [id]) if self.existing(*id, Kind::Cutscene) => {
                self.destroy(*id, objects);
                Ok(0)
            }
            ("CutsceneStop", [_]) => Ok(0),
            ("CutscenePlay" | "CutscenePause", [id]) => self.set(
                *id,
                "Playing",
                0,
                one(16),
                u32::from(name == "CutscenePlay"),
                false,
                objects,
            ),
            (
                "HelpPanelAddTip"
                | "HelpPanelAddHint"
                | "HelpPanelAddTutorial"
                | "HelpPanelAddMessage",
                _,
            ) => {
                self.allocate(thread, Kind::Help, 0, 0)?;
                Ok(0)
            }
            ("HelpPanelLastCreatedHelpItem", []) => Ok(self.last(thread, Kind::Help)),
            ("HelpPanelDestroyHelpItem", [id]) if self.existing(*id, Kind::Help) => {
                self.destroy(*id, objects);
                Ok(0)
            }
            ("HelpPanelDestroyHelpItem", [_]) => Ok(0),
            ("TimerWindowCreate", [timer, title, display, countdown]) => {
                if !matches!(objects.get(*timer), Some(Object::Timer(_))) {
                    return Ok(0);
                }
                let id = self.allocate(thread, Kind::TimerWindow, 0, 0)?;
                for (field, raw, managed) in [
                    ("Timer", *timer, true),
                    ("Title", *title, true),
                    ("Display", *display, false),
                    ("Countdown", *countdown, false),
                ] {
                    self.set(id, field, 0, one(16), raw, managed, objects)?;
                }
                Ok(id)
            }
            ("TimerWindowLastCreated", []) => Ok(self.last(thread, Kind::TimerWindow)),
            ("TimerWindowDestroy", [id]) if self.existing(*id, Kind::TimerWindow) => {
                self.destroy(*id, objects);
                Ok(0)
            }
            ("TimerWindowDestroy", [_]) => Ok(0),
            ("TimerWindowSetTitle" | "TimerWindowSetTimer", [id, value]) => {
                let field = if name == "TimerWindowSetTitle" {
                    "Title"
                } else {
                    "Timer"
                };
                self.set(*id, field, 0, one(16), *value, true, objects)
            }
            ("TimerWindowShow", [id, group, value]) => self.set(
                *id,
                "Visible",
                0,
                players(objects, *group)?,
                *value,
                false,
                objects,
            ),
            ("TimerWindowVisible", [id, player]) => Ok(self.get(*id, "Visible", 0, *player, 0)),
            // 0x20db960 / 0x20dbc70 (a unit of 0 or -1 makes the plain source): 0x20daf70 resets the object
            // (0xae6a60); a unit source sets `+0x14`, the props of its name (0x1a81c90) and flags 1 (flash) / 4
            // (override portrait) of `+0x148`. The complete source fields live beside the Galaxy object.
            ("TransmissionSource", []) | ("TransmissionSourceFromUnit", [0 | u32::MAX, ..]) => {
                let id = objects.create(Object::TransmissionSource {
                    unit: 0,
                    flags: 0,
                    anim_props: Vec::new(),
                    unported: None,
                })?;
                self.transmission_sources.insert(id, super::transmissions::SourceObject::default());
                Ok(id)
            }
            ("TransmissionSourceFromUnit", [unit, flash, override_portrait, anims]) => {
                let flags = u32::from(*flash != 0) | if *override_portrait != 0 { 4 } else { 0 };
                let anim_props = super::transmissions::anim_props(objects.string(*anims)?)?;
                let id = objects.create(Object::TransmissionSource {
                    unit: *unit,
                    flags,
                    anim_props: anim_props.clone(),
                    unported: None,
                })?;
                self.transmission_sources.insert(
                    id,
                    super::transmissions::SourceObject { unit: *unit, flags, anim_props, ..Default::default() },
                );
                Ok(id)
            }
            // 0x20db980: the model name resolves to a CModel record stored at `+0x20` (source link 2).
            ("TransmissionSourceFromModel", [model]) => {
                let model = objects.string(*model)?.to_owned();
                let stored = (!model.is_empty()).then_some(model);
                let id = objects.create(Object::TransmissionSource {
                    unit: 0,
                    flags: 0,
                    anim_props: Vec::new(),
                    unported: None,
                })?;
                self.transmission_sources.insert(
                    id,
                    super::transmissions::SourceObject { model: stored, ..Default::default() },
                );
                Ok(id)
            }
            // 0x20dbdf0: the unit type resolves to a CUnit record stored at `+0x18` (source link 1).
            ("TransmissionSourceFromUnitType", [unit_type, flag]) => {
                let unit_type = objects.string(*unit_type)?.to_owned();
                let flags = if *flag != 0 { 4 } else { 0 };
                let id = objects.create(Object::TransmissionSource {
                    unit: 0,
                    flags,
                    anim_props: Vec::new(),
                    unported: None,
                })?;
                self.transmission_sources.insert(
                    id,
                    super::transmissions::SourceObject {
                        flags,
                        unit_type: Some(unit_type),
                        ..Default::default()
                    },
                );
                Ok(id)
            }
            // 0x20dba10: the movie name is the normalized source name at `+0x28`; the second argument sets
            // flag bit 1 of `+0x148`.
            ("TransmissionSourceFromMovie", [movie, flag]) => {
                let movie = objects.string(*movie)?.to_owned();
                let flags = if *flag != 0 { 2 } else { 0 };
                let id = objects.create(Object::TransmissionSource {
                    unit: 0,
                    flags,
                    anim_props: Vec::new(),
                    unported: None,
                })?;
                self.transmission_sources.insert(
                    id,
                    super::transmissions::SourceObject {
                        flags,
                        movie: Some(movie),
                        ..Default::default()
                    },
                );
                Ok(id)
            }
            // 0x20dbea0 / 0x20dbfb0 / 0x20dc0c0: bits 0x20 / 8 / 0x10 of `+0x148`; another handle only logs.
            (
                "TransmissionSourceSetBypassMessageLog"
                | "TransmissionSourceSetPauseAllowed"
                | "TransmissionSourceSetStreamingAllowed",
                [id, flag],
            ) => {
                let bit = match name {
                    "TransmissionSourceSetBypassMessageLog" => 0x20,
                    "TransmissionSourceSetPauseAllowed" => 8,
                    _ => 0x10,
                };
                if let Some(Object::TransmissionSource { flags, .. }) = objects.get_mut(*id) {
                    *flags = (*flags & !bit) | if *flag != 0 { bit } else { 0 };
                }
                if let Some(source) = self.transmission_sources.get_mut(id) {
                    source.flags = (source.flags & !bit) | if *flag != 0 { bit } else { 0 };
                }
                Ok(0)
            }
            ("PlayerSetLighting", [player @ 0..=15, asset, _]) => {
                objects.string(*asset)?;
                self.ui.set(
                    ("lighting", 0, *player),
                    Value {
                        raw: *asset,
                        managed: true,
                    },
                    objects,
                )?;
                Ok(0)
            }
            ("GameSetLighting", [asset, _]) => {
                objects.string(*asset)?;
                self.ui.set(
                    ("lighting", 0, 16),
                    Value {
                        raw: *asset,
                        managed: true,
                    },
                    objects,
                )?;
                Ok(0)
            }
            ("PlayerSetState", [player @ 0..=15, state, enabled]) => {
                let bit = match *state {
                    0 => Some((0x40, *enabled != 0)),
                    1 => Some((0x80, *enabled == 0)),
                    5 => Some((0x100, *enabled != 0)),
                    6 => Some((0x200, *enabled != 0)),
                    7 => Some((0x400, *enabled != 0)),
                    8 => Some((0x800, *enabled != 0)),
                    9 => Some((0x1000, *enabled != 0)),
                    10 => Some((0x2000, *enabled != 0)),
                    11 => Some((0x4000, *enabled != 0)),
                    _ => None,
                };
                if let Some((mask, set)) = bit {
                    let bits = &mut self.player_state_bits[*player as usize];
                    if set {
                        *bits |= mask;
                    } else {
                        *bits &= !mask;
                    }
                }
                if matches!(*state, 5 | 11) {
                    self.ui.set(
                        ("playerState", *state, *player),
                        Value {
                            raw: *enabled,
                            managed: false,
                        },
                        objects,
                    )?;
                }
                Ok(0)
            }
            ("PlayerGetState", [player @ 0..=15, state @ (5 | 11)]) => {
                Ok(self.ui.get("playerState", *state, *player, 1))
            }
            ("PlayerGetState", [player @ 0..=15, CAMERA_FOLLOW]) => {
                // 0x20be8a6 reads bit 10, cleared by 0x9da969 at player initialization.
                Ok(self.ui.get("playerState", CAMERA_FOLLOW, *player, 0))
            }
            ("HelpPanelDestroyAllTips" | "HelpPanelDestroyAllTutorials", []) => {
                self.destroy_kind(Kind::Help, objects);
                Ok(0)
            }
            ("DialogCreate", [width, height, anchor, x, y, modal]) => {
                let id = self.allocate(thread, Kind::Dialog, 0, 0)?;
                for (field, value) in [
                    ("width", width),
                    ("height", height),
                    ("anchor", anchor),
                    ("x", x),
                    ("y", y),
                    ("modal", modal),
                ] {
                    self.set(id, field, 0, one(16), *value, false, objects)?;
                }
                Ok(id)
            }
            ("DialogControlCreate" | "DialogControlCreateInPanel", [parent, kind])
            | (
                "DialogControlCreateFromTemplate" | "DialogControlCreateInPanelFromTemplate",
                [parent, kind, _],
            ) => self.allocate(thread, Kind::Control, *parent, *kind),
            (
                "DialogControlHookupStandard"
                | "DialogControlHookupUnitStatus"
                | "DialogControlHookupMinimapUnitStatus",
                [kind, path, ..],
            ) => self.hookup(thread, 0, *kind, objects.string(*path)?.to_owned(), args.get(2).copied().unwrap_or(0), u32::from(name.contains("Minimap"))),
            ("DialogControlHookup", [parent, kind, path]) => {
                self.hookup(thread, *parent, *kind, objects.string(*path)?.to_owned(), 0, 0)
            }
            // 0x209f7d0; `WithId` (0x209fc80) is the same with an id string that only its client call
            // (0x8ae050, in place of 0x8add80) takes.
            ("FloatingCombatElementCreateTextAtPoint", [group, template, style, point, text, seed])
            | ("FloatingCombatElementCreateTextAtPointWithId", [group, template, style, point, text, seed, _]) => {
                let position = objects.point_position(*point).ok_or("floating combat text needs a point")?;
                self.add_combat_text([*group, *template, *style, *text, *seed], position, objects)?;
                Ok(0)
            }
            ("TextTagCreate", [_, _, _, _, _, _, _]) => self.allocate(thread, Kind::TextTag, 0, 0),
            ("DialogLastCreated" | "DialogControlLastCreated" | "TextTagLastCreated", []) => {
                let kind = match name {
                    "DialogLastCreated" => Kind::Dialog,
                    "DialogControlLastCreated" => Kind::Control,
                    _ => Kind::TextTag,
                };
                Ok(self.last.get(&(thread, kind)).copied().unwrap_or(0))
            }
            ("DialogDestroy" | "DialogControlDestroy" | "TextTagDestroy", [id]) => {
                self.destroy(*id, objects);
                Ok(0)
            }
            ("DialogDestroyAll", []) => {
                let ids: Vec<_> = self
                    .entries
                    .iter()
                    .filter_map(|(&id, entry)| (entry.kind == Kind::Dialog).then_some(id))
                    .collect();
                for id in ids {
                    self.destroy(id, objects);
                }
                Ok(0)
            }
            ("DialogControlDestroyAll", [id]) => {
                let children: Vec<_> = self
                    .entries
                    .iter()
                    .filter_map(|(&child, entry)| (entry.parent == *id).then_some(child))
                    .collect();
                for child in children {
                    self.destroy(child, objects);
                }
                Ok(0)
            }
            ("DialogControlGetDialog", [id]) => {
                Ok(self.entries.get(id).map_or(0, |item| item.parent))
            }
            ("DialogControlGetType", [id]) => {
                Ok(self.entries.get(id).map_or(0, |item| item.control_type))
            }
            ("DialogSetSize", [id, width, height]) => {
                self.set(*id, "width", 0, one(16), *width, false, objects)?;
                self.set(*id, "height", 0, one(16), *height, false, objects)
            }
            ("DialogControlSetSize", [id, group, width, height]) => {
                self.set(
                    *id,
                    "width",
                    0,
                    players(objects, *group)?,
                    *width,
                    false,
                    objects,
                )?;
                self.set(
                    *id,
                    "height",
                    0,
                    players(objects, *group)?,
                    *height,
                    false,
                    objects,
                )
            }
            ("DialogSetPosition", [id, anchor, x, y])
            | ("DialogControlSetPosition", [id, _, anchor, x, y]) => {
                let scope: Vec<_> = if name.starts_with("DialogControl") {
                    players(objects, args[1])?.collect()
                } else {
                    vec![16]
                };
                for (field, value) in [("anchor", anchor), ("x", x), ("y", y)] {
                    self.set(*id, field, 0, scope.iter().copied(), *value, false, objects)?;
                }
                Ok(0)
            }
            (
                "DialogControlSetEnabled"
                | "DialogControlSetFullDialog"
                | "DialogSetVisible"
                | "DialogControlSetVisible"
                | "TextTagShow",
                [id, group, value],
            ) => {
                let field = match name {
                    "DialogControlSetEnabled" => "enabled",
                    "DialogControlSetFullDialog" => "fullDialog",
                    _ => "visible",
                };
                self.set(
                    *id,
                    field,
                    0,
                    players(objects, *group)?,
                    *value,
                    false,
                    objects,
                )
            }
            (
                "DialogSetChannel"
                | "DialogSetEnabled"
                | "DialogSetFullscreen"
                | "DialogSetImage"
                | "DialogSetImageVisible"
                | "DialogSetOffscreen"
                | "DialogSetRenderPriority"
                | "DialogSetTitle"
                | "DialogSetTransparency",
                [id, value],
            ) => {
                let (field, managed) = match name {
                    "DialogSetChannel" => ("channel", false),
                    "DialogSetEnabled" => ("enabled", false),
                    "DialogSetFullscreen" => ("fullscreen", false),
                    "DialogSetImage" => ("image", true),
                    "DialogSetImageVisible" => ("imageVisible", false),
                    "DialogSetOffscreen" => ("offscreen", false),
                    "DialogSetRenderPriority" => ("priority", false),
                    "DialogSetTitle" => ("title", true),
                    _ => ("transparency", false),
                };
                self.set(*id, field, 0, one(16), *value, managed, objects)
            }
            (
                "DialogControlAddItem" | "DialogControlRemoveItem" | "DialogControlRemoveAllItems",
                [id, group, ..],
            ) => {
                if let Some(entry) = self.entries.get_mut(id) {
                    for player in players(objects, *group)? {
                        let count = entry.items.entry(player).or_default();
                        *count = match name {
                            "DialogControlAddItem" => count.saturating_add(1),
                            "DialogControlRemoveItem" if (1..=*count).contains(&args[2]) => {
                                *count - 1
                            }
                            "DialogControlRemoveItem" => *count,
                            _ => 0,
                        };
                    }
                }
                Ok(0)
            }
            ("DialogControlGetItemCount", [id, player]) => Ok(self
                .entries
                .get(id)
                .and_then(|entry| entry.items.get(player))
                .copied()
                .unwrap_or(0)),
            ("DialogControlSelectItem" | "DialogControlClearSelectedItem", [id, group, ..]) => self
                .set(
                    *id,
                    "selected",
                    0,
                    players(objects, *group)?,
                    args.get(2).copied().unwrap_or(0),
                    false,
                    objects,
                ),
            (
                "UISetCustomMenuItemVisible" | "UISetFrameVisible" | "UISetGameMenuItemVisible",
                [group, index, value],
            ) => {
                let field = match name {
                    "UISetCustomMenuItemVisible" => "custom",
                    "UISetGameMenuItemVisible" => "gameMenu",
                    _ => "frame",
                };
                for player in players(objects, *group)? {
                    self.ui.set(
                        (field, *index, player),
                        Value {
                            raw: *value,
                            managed: false,
                        },
                        objects,
                    )?;
                }
                Ok(0)
            }
            (
                "UICustomMenuItemVisible" | "UIFrameVisible" | "UIGameMenuItemVisible",
                [player, index],
            ) => {
                let field = match name {
                    "UICustomMenuItemVisible" => "custom",
                    "UIGameMenuItemVisible" => "gameMenu",
                    _ => "frame",
                };
                Ok(self.ui.get(field, *index, *player, 1))
            }
            ("CameraInfoDefault", []) => objects.create(Object::CameraInfo {
                target: None,
                values: BTreeMap::new(),
            }),
            ("CameraInfoSetTarget", [info, point]) => {
                let position = objects.point_position(*point);
                let Some(Object::CameraInfo { target, .. }) = objects.get_mut(*info) else {
                    return Err("CameraInfoSetTarget needs camera info".into());
                };
                *target = position;
                Ok(0)
            }
            ("CameraInfoGetTarget", [info]) => {
                let Some(Object::CameraInfo {
                    target: Some(position),
                    ..
                }) = objects.get(*info)
                else {
                    return Err("camera info has no target set by the script".into());
                };
                let position = *position;
                objects.create(Object::PointWithFacing {
                    position,
                    facing: 0,
                })
            }
            ("CameraInfoSetValue", [info, field, value]) => {
                let Some(Object::CameraInfo { values, .. }) = objects.get_mut(*info) else {
                    return Err("CameraInfoSetValue needs camera info".into());
                };
                values.insert(*field, *value);
                Ok(0)
            }
            ("CameraInfoGetValue", [info, field]) => {
                let Some(Object::CameraInfo { values, .. }) = objects.get(*info) else {
                    return Err("CameraInfoGetValue needs camera info".into());
                };
                values
                    .get(field)
                    .copied()
                    .ok_or_else(|| format!("camera info field {field} needs authored defaults"))
            }
            ("CameraApplyInfo", [player, info, ..]) => {
                let Some(Object::CameraInfo { target, values }) = objects.get(*info) else {
                    return Err("CameraApplyInfo needs camera info".into());
                };
                let (target, values) = (*target, values.clone());
                if let Some(position) = target {
                    let handle = objects.create(Object::PointWithFacing {
                        position,
                        facing: 0,
                    })?;
                    self.camera.set(
                        ("target", 0, *player),
                        Value {
                            raw: handle,
                            managed: true,
                        },
                        objects,
                    )?;
                    if let Some(target) = self.replay_camera_target.get_mut(*player as usize) {
                        *target = None;
                    }
                }
                for (field, raw) in values {
                    self.camera.set(
                        ("value", field, *player),
                        Value {
                            raw,
                            managed: false,
                        },
                        objects,
                    )?;
                }
                Ok(0)
            }
            ("CameraSetValue", [player, field, value, ..]) => {
                self.camera.set(
                    ("value", *field, *player),
                    Value {
                        raw: *value,
                        managed: false,
                    },
                    objects,
                )?;
                Ok(0)
            }
            ("CameraSetData", [group, preset]) => {
                for player in players(objects, *group)? {
                    self.camera.set(
                        ("preset", 0, player),
                        Value {
                            raw: *preset,
                            managed: true,
                        },
                        objects,
                    )?;
                }
                Ok(0)
            }
            (name @ ("CameraGetDistance" | "CameraGetPitch" | "CameraGetYaw"), [player @ 0..=15]) => {
                let field = match name {
                    "CameraGetDistance" => CAMERA_DISTANCE,
                    "CameraGetPitch" => CAMERA_PITCH,
                    _ => CAMERA_YAW,
                };
                let value = self.camera.get("value", field, *player, u32::MAX);
                if value == u32::MAX {
                    Err(format!("{name} camera value: needs 0xbf63b0 initial camera preset"))
                } else {
                    Ok(value)
                }
            }
            (name @ ("CameraPan" | "CameraLookAt"), [player, target, ..]) => {
                // The camera copies the target coordinates. Retaining the
                // Galaxy point here keeps the caller's temporary slot alive.
                let xy = objects.point_position(*target).map(|[x, y, _]| [x, y]);
                if let (true, Some(xy), Some(pan)) = (name == "CameraPan", xy, self.camera_pans.get_mut(*player as usize)) {
                    *pan = (pan.0.wrapping_add(1), xy);
                }
                if let Some(position) = self.replay_camera_target.get_mut(*player as usize) {
                    *position = xy;
                }
                Ok(0)
            }
            ("PlayerOptionOverride", [player @ 0..=15, name, value])
                if objects.string(*name)? == "camerafollow" =>
            {
                self.camera_follow_override[*player as usize] = match objects.string(*value)? {
                    "" => None,
                    "0" => Some(false),
                    "1" => Some(true),
                    setting => return Err(format!("invalid camera-follow option {setting:?}")),
                };
                Ok(0)
            }
            ("CameraForceFollowUnitGroup", [player @ 0..=15, force]) => {
                self.camera_force_follow[*player as usize] = *force != 0;
                Ok(0)
            }
            ("CameraFollowUnitGroupGet", [player @ 0..=15]) => {
                let group = self.camera_follow[*player as usize].clone();
                objects.create(Object::UnitGroup(group))
            }
            ("CameraFollowUnitGroup", [player @ 0..=15, group, follow, _]) => {
                let Some(Object::UnitGroup(units)) = objects.get(*group) else {
                    return Err("CameraFollowUnitGroup needs a live unit group".into());
                };
                let current = &mut self.camera_follow[*player as usize];
                // 0x9e2850 appends tags in group order, dropping duplicates.
                if *follow != 0 {
                    for &tag in units {
                        if !current.contains(&tag) {
                            current.push(tag);
                        }
                    }
                } else {
                    current.retain(|tag| !units.contains(tag));
                }
                Ok(0)
            }
            ("SoundLinkId", [link]) => match objects.get(*link) {
                Some(Object::SoundLink { catalog, .. }) => {
                    objects.create(Object::String(catalog.clone()))
                }
                _ => Err("SoundLinkId needs a sound catalog link".into()),
            },
            ("SoundLastPlayed", []) => Ok(self.last_sound.get(&thread).copied().unwrap_or(0)),
            ("TextExpressionSetToken", [expression, token, value]) => {
                let key = objects.string(*expression)?.to_owned();
                let token = objects.string(*token)?.to_owned();
                let value = objects
                    .get(*value)
                    .cloned()
                    .unwrap_or_else(|| Object::TextLiteral(String::new()));
                self.text_expressions
                    .entry((thread, key))
                    .or_default()
                    .insert(token, value);
                Ok(0)
            }
            ("TextExpressionAssemble", [expression]) => {
                let key = objects.string(*expression)?.to_owned();
                let tokens = self
                    .text_expressions
                    .get(&(thread, key.clone()))
                    .cloned()
                    .unwrap_or_default();
                objects.create(Object::TextExpression { key, tokens })
            }
            ("SoundtrackStop" | "SoundtrackStopCurrent", [group, _, _]) => {
                players(objects, *group)?.for_each(drop);
                Ok(0)
            }
            ("SoundtrackDefault", [group, _, catalog, _, _]) => {
                objects.string(*catalog)?;
                self.play_soundtrack(*group, objects)?;
                Ok(0)
            }
            (
                "SoundtrackPause"
                | "SoundtrackSetContinuous"
                | "SoundtrackSetDelay"
                | "SoundtrackSetShuffle",
                [group, category, value, extra @ ..],
            ) => {
                let field = match name {
                    "SoundtrackPause" => "soundtrackPaused",
                    "SoundtrackSetContinuous" => "soundtrackContinuous",
                    "SoundtrackSetDelay" => "soundtrackDelay",
                    _ => "soundtrackShuffle",
                };
                for player in players(objects, *group)? {
                    self.ui.set(
                        (field, *category, player),
                        Value {
                            raw: *value,
                            managed: false,
                        },
                        objects,
                    )?;
                    if let Some(value) = extra.first() {
                        self.ui.set(
                            (field, category + 2, player),
                            Value {
                                raw: *value,
                                managed: false,
                            },
                            objects,
                        )?;
                    }
                }
                Ok(0)
            }
            (name, [id, scope @ ..]) if dialog_read(name).is_some() => {
                let (field, default) = dialog_read(name).expect("known presentation read");
                Ok(self.get(*id, field, 0, scope.first().copied().unwrap_or(16), default))
            }
            ("SoundStop", [sound, _]) => {
                if let Some(Object::SoundPlayback { stopped, .. }) = objects.get_mut(*sound) {
                    // 0xac6710 clears the active voice without freeing its script handle.
                    *stopped = true;
                }
                Ok(0)
            }
            (name, _) if OUTPUT_ONLY.contains(&name) => Ok(0),
            (name, _) if name.starts_with("Sound") => {
                Err("audio native needs verified playback or asset state".into())
            }
            _ => Err("native implementation is unavailable in the replay world".into()),
        }
    }

    /// Apply the 0xb60110 listener for message 0x30031 (serializer 0x6bf800).
    /// 0x9d2510 saves the merged tuple for the sender, and 0x9e0ae0 copies it to the mapped player.
    pub(super) fn apply_camera_update(
        &mut self,
        payload: &Json,
        user: u8,
        player: u8,
        map_size: [u32; 2],
        initial_target: Option<[i32; 2]>,
    ) -> Result<(), String> {
        // 0x9d1cb0 has no user object for indices outside 0..16.
        let Some(camera) = self.user_camera.get_mut(usize::from(user)) else {
            return Ok(());
        };
        let mut next = *camera;
        let fixed = |field, value: &Json| {
            value
                .as_u64()
                .and_then(|value| u16::try_from(value).ok())
                .map(|value| i32::from(value) << 4)
                .ok_or_else(|| {
                    format!("SCameraUpdateEvent {field}: needs 0x6bf800 unsigned 16-bit field")
                })
        };
        if !payload["m_target"].is_null() {
            let target = &payload["m_target"];
            let x = fixed("m_target.x", &target["x"])?;
            let y = fixed("m_target.y", &target["y"])?;
            // 0x980ca0 tests [0, game+0xc8/cc). 0x97bfd6 stores the fixed map dimensions.
            if x as u32 >= map_size[0] << 12 || y as u32 >= map_size[1] << 12 {
                return Ok(());
            }
            next.target = Some([x, y]);
        }
        for (field, stored) in [
            ("m_distance", &mut next.distance),
            ("m_pitch", &mut next.pitch),
            ("m_yaw", &mut next.yaw),
        ] {
            if !payload[field].is_null() {
                let value = fixed(field, &payload[field])?;
                // 0xb602e1/0xb602f8 reject the whole packet for an angle of one turn or more.
                if field != "m_distance" && value >= 0x8000 {
                    return Ok(());
                }
                *stored = Some(value);
            }
        }
        let follow = payload["m_follow"]
            .as_bool()
            .ok_or("SCameraUpdateEvent m_follow: needs 0x6bf800 boolean field")?;
        if !payload["m_reason"].is_null() {
            let reason = payload["m_reason"]
                .as_i64()
                .and_then(|value| i8::try_from(value).ok())
                .ok_or("SCameraUpdateEvent m_reason: needs 0x6bf800 signed 8-bit field")?;
            // 0xb60352 ignores reason codes outside 0..=8. Valid codes can dispatch trigger 0x1b.
            if (0..=8).contains(&reason) {
                return Err(
                    "SCameraUpdateEvent m_reason: needs 0xbf97f0 camera-move trigger dispatch".into(),
                );
            }
        }
        *camera = next;
        // The 0x7535d0 notification updates the local rendered camera. The headless
        // camera still receives the player write and follow bit at 0xb6032e..0xb60346.
        if let Some(target) = self.replay_camera_target.get_mut(usize::from(player)) {
            // 0xbf63b0 starts the user's target at zero. 0x986bf9/0x9d2700 apply the start location.
            *target = Some(next.target.or(initial_target).unwrap_or([0; 2]));
            let player = u32::from(player);
            // CameraGetDistance (0x207a010), CameraGetPitch (0x207a1d0), CameraGetYaw (0x207a810).
            let values = [
                (CAMERA_DISTANCE, next.distance),
                (CAMERA_PITCH, next.pitch.map(|pitch| pitch * 45)),
                (CAMERA_YAW, next.yaw.map(|yaw| (((yaw - 0x2001) << 17 >> 17) + 1) * 45)),
            ];
            for (field, value) in values {
                self.camera.0.insert(
                    ("value", field, player),
                    Value {
                        raw: value.map_or(u32::MAX, |value| value as u32),
                        managed: false,
                    },
                );
            }
            self.ui.0.insert(
                ("playerState", CAMERA_FOLLOW, player),
                Value {
                    raw: u32::from(follow),
                    managed: false,
                },
            );
        }
        Ok(())
    }

    /// CameraGetTarget (0x207a390) reads the target of the mapped player.
    pub(super) fn camera_target(&self, player: u32, objects: &Objects) -> Option<[i32; 2]> {
        if let Some(Some(target)) = self.replay_camera_target.get(player as usize) {
            return Some(*target);
        }
        let [x, y, _] = objects.point_position(self.camera.get("target", 0, player, 0))?;
        Some([x, y])
    }

    pub(super) fn remove_unit(&mut self, tag: u32) {
        for group in &mut self.camera_follow {
            group.retain(|&unit| unit != tag);
        }
    }

    // 0xa688f0 -> 0xa67cb0. Paths have their own serial, independent
    // of script-visible presentation handles. Unit paths may have a point destination.
    pub(super) fn emit_paths(
        &self,
        world: &super::StartupWorld,
        units: &super::unit_pool::UnitPool,
        mut emit: impl FnMut(hots_replay_core::sync_checksum::subsystems::Input<'_>),
    ) -> Option<()> {
        use hots_replay_core::sync_checksum::subsystems::{Input, Field};
        let mut bytes = Vec::new();
        for (&id, entry) in self.entries.iter().filter(|(_, e)| e.kind == Kind::PathLine) {
            let get = |field, slot, default| entry.fields.get(field, slot, 16, default);
            let tag = get("unit", 0, 0);
            let unit = units.get(tag)?;
            let link = u16::try_from(world.script_catalog.link_order.as_ref()?
                .probe_index("Unit", &unit.unit_type)?).ok()?;
            if self.path_waypoints.contains_key(&id) || entry.fields.0.keys().any(|&(field, slot, _)|
                matches!(field, "destinationUnit" | "sourcePoint" | "sourceUnit"
                    | "unitType" | "stepModel" | "stepMidpoint")
                || (slot > 1 && field != "abilClassFilter") || slot >= 24) {
                return None;
            }
            let mut out = Vec::new();
            let point = get("destinationPoint", 0, 0) != 0;
            let mut xyz = ["destX", "destY", "destZ"].map(|axis| get(axis, 0, 0) as i32);
            if point {
                xyz[2] = xyz[2].checked_add(world.navmesh_files.height_at([xyz[0], xyz[1]])?)?;
            }
            super::xray_words::write_location(&mut out, xyz, None, point);
            if point {
                let selector = out.len() - 3;
                out[selector] &= !1;
            }
            let mut visible = 0u8;
            for slot in 0..2 {
                out.extend(get("color", slot, 0).to_le_bytes());
                let texture = entry.strings.get(&(slot, 16));
                out.push(u8::from(texture.is_some()));
                if let Some(texture) = texture {
                    out.extend(super::data_table::key_hash(texture.as_bytes()).to_le_bytes());
                }
                out.extend(get("lineTileLength", slot, 0).to_le_bytes());
                out.extend(get("lineWidth", slot, 0).to_le_bytes());
                out.push(0); // absent step model
                out.extend(get("stepModelScale", slot, 0).to_le_bytes());
                out.extend(0x800u32.to_le_bytes());
                visible |= u8::from(get("visible", slot, 1) != 0) << slot;
            }
            out.extend(get("pathSerial", 0, 0).to_le_bytes());
            out.extend(get("audience", 0, 0).to_le_bytes());
            let [x, y] = unit.position;
            // The unit's own height, as 0x63f3b0 reads it: a flying unit keeps that of its flight.
            let z = unit.flight_height.or_else(|| world.navmesh_files.height_at(unit.position))?;
            super::xray_words::write_location(&mut out, [x, y, z], Some((tag, link, unit.owner, get("pathFacing", 0, 0) as i32)), false);
            // The path attachment uses the unit origin selector (0xe).
            let selector = out.len() - 3;
            out[selector] |= 0xe;
            out.extend(0u32.to_le_bytes()); // no waypoints
            for filter in [u32::MAX, 1] {
                let mut mask = 0u32;
                for class in 0..24 {
                    if get("abilClassFilter", class, 0) == filter {
                        mask |= 1 << class;
                    }
                }
                out.extend(&mask.to_le_bytes()[..3]);
            }
            out.push(visible);
            out.push(get("ownerPlayerId", 0, 16).try_into().ok()?);
            for field in ["minimumLinearDistance", "minimumTravelDistance", "minimumStepCount"] {
                out.extend(get(field, 0, 0).to_le_bytes());
            }
            // 0x20b5c20 limits the start index to the waypoint count.
            out.extend(u32::MAX.to_le_bytes());
            bytes.push(out);
        }
        let count = u32::try_from(bytes.len()).ok()?;
        if std::env::var_os("TANK_DBG_114").is_some() { eprintln!("TMP114 {} {} {:?}", self.path_serial, self.path_revision, bytes.iter().map(|b| b.iter().map(|x| format!("{x:02x}")).collect::<String>()).collect::<Vec<_>>()); }
        let rows: Vec<_> = bytes.iter().map(|b| Field::Bytes(b)).collect();
        emit(Input::List114([self.path_serial.checked_add(1)?, count, self.path_revision], &rows));
        Some(())
    }

    /// 0xa04fb0. The mode and visibility masks are updated independently.
    /// 0xa06ad0 initializes the mask bits via the jump tables at 0xa06c78
    /// and 0xa06d0c, and sizes the alert vector from the Alert catalog.
    pub(super) fn emit_ui(
        &self,
        catalog: &super::ScriptCatalog,
        mut emit: impl FnMut(hots_replay_core::sync_checksum::subsystems::Input<'_>),
    ) -> Option<()> {
        use hots_replay_core::sync_checksum::subsystems::{Input, MapState};
        let count = u32::try_from(catalog.link_order.as_ref()?.links(6).ok()?.len()).ok()?;
        let hidden_alerts = vec![0u8; count.div_ceil(8) as usize];
        let background = catalog.get("GameUI", "Dflt", "MinimapData.BackGroundColor").ok()?;
        let argb: [u8; 4] = background.split(',').map(|s| s.trim().parse().ok())
            .collect::<Option<Vec<_>>>()?.try_into().ok()?;
        let mut pairs = [[2, 0]; 16];
        let mut wide = [0x1b_3ffe_e03du64; 16];
        let mut arrays = [[0; 16], [0x03f3_f800; 16], [0; 16]];
        for (&(field, index, player), value) in &self.ui.0 {
            if player >= 16 { continue; }
            let p = player as usize;
            let enabled = value.raw != 0;
            match field {
                "mode" => pairs[p][0] = value.raw,
                "frame" if index < 37 => {
                    let bit = 1u64 << index;
                    wide[p] = (wide[p] & !bit) | if enabled { bit } else { 0 };
                }
                "gameMenu" | "custom" if index < 27 => {
                    let mask = &mut arrays[if field == "custom" { 2 } else { 1 }][p];
                    let bit = 1u32 << index;
                    *mask = (*mask & !bit) | if enabled { bit } else { 0 };
                }
                "commandAllowed" | "hotkeyAllowed" | "worldVisible" => return None,
                _ => {}
            }
        }
        let empty_key = super::data_table::key_hash(b"");
        emit(Input::Map(&MapState {
            pairs: &pairs,
            rows: &[[0; 4]; 16],
            words: [1; 16],
            wide,
            arrays: &arrays,
            blocks: &[(count, hidden_alerts.as_slice()); 16],
            flags: std::array::from_fn(|i| argb[3 - i % 4]),
            indices: [1; 16],
            keys: &[[[empty_key; 11]; 4]; 16],
        }));
        Some(())
    }

    pub(super) fn advance_pings(&mut self, now: u32, objects: &mut Objects) {
        self.game_time = now;
        let expired: Vec<_> = self.entries.iter().filter_map(|(&id, entry)| {
            if entry.kind != Kind::Ping || !entry.strings.contains_key(&(0, 16)) {
                return None;
            }
            let duration = entry.fields.get("Duration", 0, 16, 0);
            let elapsed = now.wrapping_sub(entry.fields.get("Created", 0, 16, 0));
            ((duration as i32) > 0 && elapsed >= duration).then_some(id)
        }).collect();
        for id in expired {
            self.destroy(id, objects);
        }
    }

    // 0x9d32d0 -> 0x9d2b90. The serial survives destruction. Model-based
    // pings copy their creation time, group and coordinates from the VM.
    pub(super) fn emit_pings(
        &self,
        catalog: &super::ScriptCatalog,
        mut emit: impl FnMut(hots_replay_core::sync_checksum::subsystems::Input<'_>),
    ) -> Option<()> {
        use hots_replay_core::sync_checksum::subsystems::{Field, Input};
        let players = std::array::from_fn(|i| u32::from(self.hidden_pings & (1 << i) == 0));
        let mut rows = Vec::new();
        for (&id, entry) in self.entries.iter().filter(|(_, e)| e.kind == Kind::Ping) {
            let model = entry.strings.get(&(0, 16))?;
            let index = catalog.link_order.as_ref()?.known_index("Model", model)?;
            let Object::PlayerGroup(mask) = self.ping_values.get(&(id, "PlayerGroup"))? else { return None };
            let get = |field| entry.fields.get(field, 0, 16, 0);
            let mut out = Vec::new();
            out.extend(get("Serial").to_le_bytes());
            out.push(u8::try_from(get("Player")).ok()?);
            out.extend(u32::from(*mask).to_le_bytes());
            out.extend(get("Visible").to_le_bytes());
            out.extend(u16::try_from(index).ok()?.to_le_bytes());
            out.extend([0xff; 4]); // no actor sound or sound link
            for value in [get("X"), get("Y"), 0, entry.fields.get("Scale", 0, 16, 4096), 0, get("Color"), get("Duration"),
                          0, get("Type"), get("Created")] {
                out.extend(value.to_le_bytes());
            }
            rows.push(out);
        }
        let header = [self.ping_allocations.checked_add(1)?, rows.len().try_into().ok()?];
        let fields: Vec<_> = rows.iter().map(|b| Field::Bytes(b)).collect();
        emit(Input::ListF4(header, &players, &fields));
        Some(())
    }

    pub(super) fn set_last_sound(
        &mut self,
        thread: u64,
        catalog: Option<(String, u32)>,
        objects: &mut Objects,
    ) -> Result<(), String> {
        // The context slot +0x28 is cleared via 0x9fd640 before
        // 0x20d63ac allocates the next sound. Its slot can be reused
        // immediately if the context held the last reference.
        if let Some(previous) = self.last_sound.remove(&thread) {
            objects.release(previous);
        }
        if let Some((catalog, players)) = catalog {
            let id = self.next_id()?;
            let sound = objects.create_map_object(Object::SoundPlayback {
                id,
                catalog,
                stopped: false,
                players,
            })?;
            self.last_sound.insert(thread, sound);
        }
        Ok(())
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn active_ping_uses_model_order_and_expires_on_the_duration_boundary() {
        use hots_replay_core::sync_checksum::subsystems::{Field, Input};
        let mut world = super::super::StartupWorld::empty_for_test();
        let mut builder = super::super::catalog_link_order::CatalogLinkBuilder::new();
        builder.load_mod(&BTreeMap::from([("gamedata/modeldata.xml".into(),
            r#"<Catalog><CModel id="First"/><CModel id="Marker"/></Catalog>"#)])).unwrap();
        world.set_catalog_link_order(builder.finish());
        let mut p = Presentation::default();
        let mut objects = Objects::default();
        let group = objects.create(Object::PlayerGroup(6)).unwrap();
        let model = objects.create(Object::String("Marker".into())).unwrap();
        let point = objects.create(Object::Point([17, 23])).unwrap();
        p.advance_pings(256, &mut objects);
        let id = p.invoke(1, "PingCreateWithPlayerId",
            &[group, model, point, u32::MAX, 512, u32::MAX, 2], &mut objects).unwrap();
        p.advance_pings(767, &mut objects);
        p.emit_pings(&world.script_catalog, |input| {
            let Input::ListF4([2, 1], _, [Field::Bytes(row)]) = input else { panic!() };
            assert_eq!(row.len(), 59);
            assert_eq!(&row[13..15], &1u16.to_le_bytes());
            assert_eq!(&row[55..], &256u32.to_le_bytes());
        }).unwrap();
        p.advance_pings(768, &mut objects);
        assert!(!p.existing(id, Kind::Ping));
        p.emit_pings(&world.script_catalog, |input| {
            assert!(matches!(input, Input::ListF4([2, 0], _, [])));
        }).unwrap();
    }

    #[test]
    fn camera_and_path_copy_coordinates_without_retaining_the_point() {
        let mut p = Presentation::default();
        let mut objects = Objects::default();
        let players = objects.create(Object::PlayerGroup(2)).unwrap();
        let path = p.create_unit_path(1, players, Some((7, 0)), &mut objects).unwrap();
        let point = objects.create(Object::Point([124, -38])).unwrap();
        objects.retain(point).unwrap(); // caller stack slot
        p.invoke(1, "CameraPan", &[1, point, 0], &mut objects).unwrap();
        p.invoke(1, "PathSetDestinationPoint", &[path, point], &mut objects).unwrap();
        objects.release(point);
        assert!(objects.get(point).is_none());
        assert_eq!(p.camera_target(1, &objects), Some([124, -38]));
        let copied = p.invoke(1, "PathGetDestinationPoint", &[path], &mut objects).unwrap();
        assert_eq!(objects.point_position(copied), Some([124, -38, 0]));
    }

    #[test]
    fn path_serial_is_independent_of_ui_handles_and_survives_destroy() {
        let mut p = Presentation::default();
        let mut objects = Objects::default();
        let players = objects.create(Object::PlayerGroup(2)).unwrap();
        p.allocate(1, Kind::Dialog, 0, 0).unwrap();
        let path = p.create_unit_path(1, players, Some((7, -25)), &mut objects).unwrap();
        assert_eq!(p.get(path, "pathSerial", 0, 16, 0), 1);
        assert_eq!(p.get(path, "pathFacing", 0, 16, 0) as i32, -25);
        p.invoke(1, "PathDestroy", &[path], &mut objects).unwrap();
        let world = super::super::StartupWorld::empty_for_test();
        let units = super::super::unit_pool::UnitPool::new();
        let mut seen = false;
        p.emit_paths(&world, &units, |word| {
            let hots_replay_core::sync_checksum::subsystems::Input::List114(header, rows) = word
                else { panic!("unexpected word") };
            assert_eq!(header, [2, 0, 2]);
            assert!(rows.is_empty());
            seen = true;
        }).unwrap();
        assert!(seen);
    }
}

#[cfg(test)]
mod sound_tests {
    use super::*;

    #[test]
    fn floating_text_copies_frame_values_without_holding_vm_handles() {
        let mut p = Presentation::default();
        let mut objects = Objects::default();
        let args = [
            objects.create(Object::PlayerGroup(8)).unwrap(),
            objects.create_string("Template".into()).unwrap(),
            objects.create_string("Style".into()).unwrap(),
            objects.create(Object::Point([17, 23])).unwrap(),
            objects.create(Object::ExternalText("Message".into())).unwrap(),
            19,
        ];
        for &handle in &args[..5] {
            objects.retain(handle).unwrap();
        }
        p.invoke(1, "FloatingCombatElementCreateTextAtPoint", &args, &mut objects).unwrap();
        for &handle in &args[..5] {
            objects.release(handle);
            assert!(objects.get(handle).is_none());
        }
        let (mask, template, style, point, text, seed) = &p.combat_text[0];
        assert_eq!((*mask, template.as_str(), style.as_str(), *point, *seed), (8, "Template", "Style", [17, 23, 0], 19));
        assert!(matches!(text, Some(Object::ExternalText(key)) if key == "Message"));
        p.begin_frame();
        assert!(p.combat_text.is_empty());
    }

    #[test]
    fn replacement_reuses_the_slot_only_after_the_last_reference_is_released() {
        let mut p = Presentation::default();
        let mut objects = Objects::default();
        let play = |p: &mut Presentation, objects: &mut Objects| {
            p.set_last_sound(7, Some(("Voice".into(), 1)), objects).unwrap();
            p.last_sound[&7]
        };
        let first = play(&mut p, &mut objects);
        let second = play(&mut p, &mut objects);
        assert_eq!(second, first + (1 << 16));
        objects.retain(second).unwrap();
        let third = play(&mut p, &mut objects);
        assert_ne!(third as u16, second as u16);
        assert_eq!(objects.sound_handles(), &[second, third]);
        objects.release(second);
        assert_eq!(objects.sound_handles(), &[third]);
        p.finish_thread(7, &mut objects);
        assert!(objects.sound_handles().is_empty());
    }
}

#[cfg(test)]
mod script_id_tests {
    use super::*;

    /// The script receives the engine's ids: dialogs count from `0x2f6fbc0` after the standard dialog (1), controls
    /// from `0x2f6fbc4`; a text tag (or any other presentation object) takes neither.
    #[test]
    fn dialogs_and_controls_have_their_own_script_ids() {
        let mut presentation = Presentation::default();
        let mut objects = Objects::default();
        let mut call = |name: &str, args: &[u32]| presentation.invoke(0, name, args, &mut objects);
        assert_eq!(call("DialogCreate", &[100, 100, 0, 0, 0, 0]), Ok(2));
        assert_eq!(call("DialogControlCreate", &[2, 3]), Ok(1));
        assert_ne!(call("TextTagCreate", &[0, 0, 0, 0, 0, 0, 0]), Ok(0));
        assert_eq!(call("DialogControlCreate", &[2, 5]), Ok(2));
        assert_eq!(call("DialogControlLastCreated", &[]), Ok(2));
        assert_eq!(call("DialogControlGetType", &[1]), Ok(3));
        assert_eq!(call("DialogLastCreated", &[]), Ok(2));
        assert!(call("DialogControlGetType", &[7]).is_err());
    }
}

#[cfg(test)]
mod camera_tests {
    use super::*;
    use serde_json::json;

    /// 0xb60110 merges the sender's camera tuple before updating the player through 0x9e0ae0.
    #[test]
    fn replay_camera_update_merges_sender_state_and_checks_engine_limits() {
        let mut presentation = Presentation::default();
        let mut objects = Objects::default();
        let map = [128, 128];
        let start = Some([4096, 8192]);
        let full = json!({
            "m_target": {"x": 1025, "y": 2049},
            "m_distance": 8704, "m_pitch": 256, "m_yaw": 512, "m_follow": true,
        });
        presentation.apply_camera_update(&full, 0, 1, map, start).unwrap();
        assert_eq!(presentation.camera_target(1, &objects), Some([16400, 32784]));
        assert_eq!(presentation.camera_target(2, &objects), None);
        for (name, args, expected) in [
            ("CameraGetDistance", &[1][..], 139264),
            ("CameraGetPitch", &[1][..], 184320),
            ("CameraGetYaw", &[1][..], 0),
            ("PlayerGetState", &[1, CAMERA_FOLLOW][..], 1),
        ] {
            assert_eq!(presentation.invoke(0, name, args, &mut objects), Ok(expected));
        }

        let partial = json!({"m_target": null, "m_follow": false, "m_reason": -1});
        presentation.apply_camera_update(&partial, 1, 1, map, start).unwrap();
        assert_eq!(presentation.camera_target(1, &objects), start);
        assert!(presentation.invoke(0, "CameraGetPitch", &[1], &mut objects).is_err());
        presentation.apply_camera_update(&partial, 0, 1, map, start).unwrap();
        assert_eq!(presentation.camera_target(1, &objects), Some([16400, 32784]));
        assert_eq!(presentation.invoke(0, "CameraGetPitch", &[1], &mut objects), Ok(184320));
        assert_eq!(presentation.invoke(0, "PlayerGetState", &[1, CAMERA_FOLLOW], &mut objects), Ok(0));

        for invalid in [
            json!({"m_target": {"x": 32768, "y": 1}, "m_follow": true}),
            json!({"m_target": {"x": 1, "y": 1}, "m_pitch": 2048, "m_follow": true}),
        ] {
            presentation.apply_camera_update(&invalid, 0, 1, map, start).unwrap();
            assert_eq!(presentation.camera_target(1, &objects), Some([16400, 32784]));
        }
        let reason = json!({"m_target": {"x": 1, "y": 1}, "m_follow": true, "m_reason": 8});
        let error = presentation.apply_camera_update(&reason, 0, 1, map, start).unwrap_err();
        assert!(error.contains("m_reason: needs 0xbf97f0"));
    }
}

fn path_line_field(name: &str, prefix: &str) -> Option<(&'static str, bool)> {
    Some(match name.strip_prefix(prefix)? {
        "AbilClassFilter" => ("abilClassFilter", false),
        "Color" => ("color", false),
        "DestinationPoint" => ("destinationPoint", true),
        "DestinationUnit" => ("destinationUnit", false),
        "LineTexture" => ("lineTexture", true),
        "LineTileLength" => ("lineTileLength", false),
        "LineWidth" => ("lineWidth", false),
        "MinimumLinearDistance" => ("minimumLinearDistance", false),
        "MinimumStepCount" => ("minimumStepCount", false),
        "MinimumTravelDistance" => ("minimumTravelDistance", false),
        "OwnerPlayerId" => ("ownerPlayerId", false),
        "SourcePoint" => ("sourcePoint", true),
        "SourceUnit" => ("sourceUnit", false),
        "StepMidpoint" => ("stepMidpoint", false),
        "StepModel" => ("stepModel", true),
        "StepModelScale" => ("stepModelScale", false),
        "Unit" => ("unit", false),
        "UnitType" => ("unitType", true),
        "Visible" => ("visible", false),
        "WayPointIndexStart" => ("wayPointIndexStart", false),
        _ => return None,
    })
}

fn dialog_read(name: &str) -> Option<(&'static str, u32)> {
    Some(match name {
        "DialogGetAnchor" | "DialogControlGetAnchor" => ("anchor", 0),
        "DialogGetWidth" | "DialogControlGetWidth" => ("width", 0),
        "DialogGetHeight" | "DialogControlGetHeight" => ("height", 0),
        "DialogGetOffsetX" | "DialogControlGetOffsetX" => ("x", 0),
        "DialogGetOffsetY" | "DialogControlGetOffsetY" => ("y", 0),
        "DialogIsEnabled" | "DialogControlIsEnabled" => ("enabled", 1),
        "DialogIsVisible" | "DialogControlIsVisible" | "TextTagVisible" => ("visible", 0),
        "DialogIsFullscreen" => ("fullscreen", 0),
        "DialogIsImageVisible" => ("imageVisible", 1),
        "DialogIsModal" => ("modal", 0),
        "DialogIsOffscreen" => ("offscreen", 0),
        "DialogControlIsFullDialog" => ("fullDialog", 0),
        "DialogGetChannel" => ("channel", 0),
        "DialogGetImage" => ("image", 0),
        "DialogGetRenderPriority" => ("priority", 0),
        "DialogGetTitle" => ("title", 0),
        "DialogGetTransparency" => ("transparency", 0),
        "DialogControlGetSelectedItem" => ("selected", 0),
        _ => return None,
    })
}

// Explicit display commands. The audited render RNG is outside the match streams.
// Calls exposing timing, simulation state, or potentially synchronized actions
// keep their own dispatch rather than falling through by prefix.
const OUTPUT_ONLY: &[&str] = &[
    "ActorLookAtStart",
    "ActorLookAtStop",
    "ActorLookAtTypeStart",
    "ActorLookAtTypeStop",
    "ActorRegionSend",
    "ActorScopeOrphan",
    "ActorTextureGroupApplyGlobal",
    "ActorTextureGroupPop",
    "ActorTextureGroupPush",
    "ActorTextureGroupRemoveGlobal",
    "ActorWorldParticleFXDestroy",
    "CinematicFade",
    "CinematicMode",
    "CinematicOverlay",
    "CutsceneAddFilter",
    "CutsceneAddGlobalFilter",
    "CutsceneClearFilters",
    "CutsceneClearGlobalFilters",
    "CutsceneFade",
    "CutsceneRemoveFilter",
    "CutsceneRemoveGlobalFilter",
    "CutsceneSetFilter",
    "CutsceneSetGlobalFilter",
    "CutsceneShow",
    "EnvironmentShow",
    "HelpPanelDisplayPage",
    "HelpPanelSetHelpItemDarkenedWhenViewed",
    "MinimapPing",
    "MinimapPingPossibleEnemyStartLocations",
    "MovieAddSubTitle",
    "MovieAddSubTitleText",
    "MoviePlayAfterGame",
    "PortraitForceTransition",
    "PortraitSetActor",
    "PortraitSetAnim",
    "PortraitSetBackgroundVisible",
    "PortraitSetBorderTexture",
    "PortraitSetBorderVisible",
    "PortraitSetCamera",
    "PortraitSetChannel",
    "PortraitSetFullscreen",
    "PortraitSetLight",
    "PortraitSetModel",
    "PortraitSetModelAnim",
    "PortraitSetMouseTarget",
    "PortraitSetMuted",
    "PortraitSetOffscreen",
    "PortraitSetPaused",
    "PortraitSetPosition",
    "PortraitSetRenderType",
    "PortraitSetSize",
    "PortraitSetTeamColor",
    "PortraitSetTintColor",
    "PortraitSetTransitionModel",
    "PortraitUseTransition",
    "TipAlertPanelClear",
    "TimerWindowResetPosition",
    "TimerWindowSetAnchor",
    "TimerWindowSetColor",
    "TimerWindowSetFixedHeight",
    "TimerWindowSetFormat",
    "TimerWindowSetGapWidth",
    "TimerWindowSetImageType",
    "TimerWindowSetPosition",
    "TimerWindowSetProgressColor",
    "TimerWindowSetStyle",
    "TimerWindowShowBorder",
    "TimerWindowShowProgressBar",
    "TriggerDebugEnableType",
    "TriggerDebugOutput",
    "TriggerDebugOutputEnable",
    "TriggerDebugSetTypeColor",
    "TriggerDebugSetTypeFile",
    "TriggerDebugSetTypeFilter",
    "TriggerDebugSetTypeName",
    "TriggerDebugWindowOpen",
    "CameraClearChannelOnPortrait",
    "CameraForceMouseRelative",
    "CameraLockInput",
    "CameraSetMouseRotates",
    "CameraSetMouseRotationSpeed",
    "CameraShake",
    "CameraShakeStart",
    "CameraShakeStop",
    "CameraSetBounds",
    "CameraSetBoundsForObservers",
    "CameraUseHeightDisplacement",
    "CameraUseHeightSmoothing",
    "DialogControlAdvanceAnimation",
    "DialogControlFadeTransparency",
    "DialogControlForceTransition",
    "DialogControlRequestFocus",
    "DialogControlSendAnimationEvent",
    "DialogControlSetAnimationSpeed",
    "DialogControlSetAnimationState",
    "DialogControlSetAnimationTime",
    "SoundChannelDSPInsert",
    "SoundChannelDSPRemove",
    "SoundChannelMute",
    "SoundChannelPause",
    "SoundChannelSetVolume",
    "SoundChannelStop",
    "TextTagAttachToUnit",
    "TextTagAttachToUnitPoint",
    "TextTagFogofWar",
    "TextTagSetAlignment",
    "TextTagSetBackgroundBorderSize",
    "TextTagSetBackgroundImage",
    "TextTagSetBackgroundOffset",
    "TextTagSetColor",
    "TextTagSetEdgeImage",
    "TextTagSetFadedTransparency",
    "TextTagSetFogVisibility",
    "TextTagSetFontSize",
    "TextTagSetGravity",
    "TextTagSetMaxSize",
    "TextTagSetPosition",
    "TextTagSetText",
    "TextTagSetTextAlignment",
    "TextTagSetTextShadow",
    "TextTagSetVelocity",
    "TextTagShowBackground",
    "UIAlert",
    "UIAlertClear",
    "UIAlertPoint",
    "UIAlertUnit",
    "UIClearBattleNetButtonOffset",
    "UIClearMessages",
    "UIDisplayMessage",
    "UIFlyerHelperClearOverride",
    "UIFlyerHelperOverride",
    "UIHideCinematicText",
    "UIHideTextCrawl",
    "UIMessageLogPanelSetVisible",
    "UISetAlertTypeVisible",
    "UISetBattleNetButtonOffset",
    "UISetButtonFaceHighlighted",
    "UISetButtonHighlighted",
    "UISetCursorAutoHide",
    "UISetCursorVisible",
    "UISetMiniMapBackGroundColor",
    "UISetMiniMapBounds",
    "UISetMiniMapBoundsForObservers",
    "UISetMiniMapCameraFoVVisible",
    "UISetMinimumLetterboxHeight",
    "UIShowCinematicText",
    "UIShowTextCrawl",
];

#[cfg(test)]
mod actor_tests {
    use super::*;

    /// `ActorCreate` (0x206cdc0) without a scope makes a scope handle (0x2070670) then an actor handle (0x2070600),
    /// each kept twice by the context block (0x9fd640); `ActorFrom` (0x206cea0) makes a new handle every call; the
    /// entry's release (0x9fa360) frees the block's handles.
    #[test]
    fn actor_handles_follow_the_engine() {
        let mut presentation = Presentation { context: 64, ..Presentation::default() };
        let mut objects = Objects::default();
        let model = objects.create_string("Model".into()).unwrap();
        objects.retain(model).unwrap();
        let actor = presentation.invoke(64, "ActorCreate", &[0, model, 0, 0, 0], &mut objects).unwrap();
        let scope = presentation.invoke(64, "ActorScopeLastCreated", &[], &mut objects).unwrap();
        assert_eq!(scope & 0xffff, (model & 0xffff) + 1);
        assert_eq!(actor & 0xffff, (model & 0xffff) + 2);
        assert!(matches!(objects.get(scope), Some(Object::ActorScope(_))));
        let Some(&Object::Actor(id)) = objects.get(actor) else { panic!("actor handle") };
        assert_eq!(presentation.invoke(64, "ActorLastCreatedSend", &[], &mut objects), Ok(actor));
        let token = objects.create_string("::LastCreated".into()).unwrap();
        objects.retain(token).unwrap();
        let again = presentation.invoke(64, "ActorFrom", &[token], &mut objects).unwrap();
        assert_ne!(again, actor);
        assert!(matches!(objects.get(again), Some(&Object::Actor(target)) if target == id));
        assert_eq!(presentation.invoke(64, "ActorFrom", &[0], &mut objects), Ok(0));
        presentation.release_last_actors(64, &mut objects);
        assert!(objects.get(actor).is_none() && objects.get(scope).is_none());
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
