//! Ordered dialog state for 0x9f2460. The game caches one CRC per dialog
//! and one per control. Always recompute them from their decoded fields.
use super::data_table::key_hash;
use hots_replay_core::sync_checksum::{crc_bytes, crc_words};

pub enum PropertyValue {
    Pair(u32, u32),
    Text(Vec<u8>, u32),
    Reference(u32),
}

pub struct Property {
    pub key: u32,
    pub mask: u32,
    pub values: Vec<PropertyValue>,
}

pub struct Control {
    pub flags: u32,
    pub id: u32,
    pub parent: u32,
    pub dialog: u32,
    pub kind: u32,
    pub state: u32,
    pub template: Vec<u8>,
    pub path: Vec<u8>,
    pub tail: [u32; 4],
    pub properties: Vec<Property>,
}

impl Control {
    /// 0xab4d40 -> 0xab4f50. The valid-cache bit and cached CRC are
    /// cleared before walking properties in intrusive list order.
    pub fn checksum(&self) -> u32 {
        let mut crc = crc_words(
            !0,
            &[
                self.flags & !2,
                self.id,
                self.parent,
                self.dialog,
                self.kind,
                self.state,
                key_hash(&self.template),
                key_hash(&self.path),
            ],
        );
        crc = crc_words(crc, &self.tail);
        crc = crc_words(crc, &[0]);
        for prop in &self.properties {
            // Dispatch byte, then the common property header (0xc239b0).
            crc = crc_bytes(crc, &[prop.key as u8]);
            crc = crc_words(crc, &[prop.key, prop.mask, prop.values.len() as u32]);
            for value in &prop.values {
                crc = match value {
                    PropertyValue::Pair(a, b) => crc_words(crc, &[*a, *b]),
                    PropertyValue::Text(text, index) => crc_words(crc, &[key_hash(text), *index]),
                    PropertyValue::Reference(index) => crc_words(crc, &[*index]),
                };
            }
        }
        !crc
    }
}

pub struct Dialog {
    pub flags: u32,
    pub id: u32,
    pub owner: u32,
    pub layout: [u32; 10],
    pub name: Vec<u8>,
    pub tail: [u32; 4],
    pub controls: Vec<Control>,
}

impl Dialog {
    /// 0x9f14c0 -> 0x9f16d0. Control IDs need not be consecutive.
    pub fn checksum(&self) -> u32 {
        self.checksum_with(self.controls.iter(), self.tail)
    }

    fn checksum_with<'a>(
        &self,
        controls: impl Iterator<Item = &'a Control>,
        tail: [u32; 4],
    ) -> u32 {
        let crc = crc_words(!0, &[self.flags & !0x40, self.id, self.owner]);
        let crc = crc_words(crc, &self.layout);
        let crc = crc_words(crc, &[key_hash(&self.name)]);
        let crc = crc_words(crc, &tail);
        let mut crc = crc_words(crc, &[0]);
        for control in controls {
            crc = crc_words(crc, &[control.checksum()]);
        }
        !crc
    }
}

/// 0x9f14c0 reuses the parent until its valid bit is cleared. A dirty
/// control can therefore coexist with a clean parent. Never initialize
/// such a parent from a partially updated tree.
#[derive(Default)]
pub struct DialogCache(std::collections::BTreeMap<u32, u32>);

impl DialogCache {
    pub fn update(&mut self, dialogs: &[Dialog]) -> Option<Vec<u32>> {
        let mut next = std::collections::BTreeMap::new();
        let mut ordered = Vec::with_capacity(dialogs.len());
        for dialog in dialogs {
            let hash =
                if dialog.flags & 0x40 != 0 && dialog.controls.iter().any(|c| c.flags & 2 == 0) {
                    *self.0.get(&dialog.id)?
                } else {
                    dialog.checksum()
                };
            if next.insert(dialog.id, hash).is_some() {
                return None;
            }
            ordered.push(hash);
        }
        self.0 = next;
        Some(ordered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_control_keeps_player_order_and_parent_cache() {
        let mut ui = LiveDialogs::default();
        ui.control(17, 0, 12, "", "panel", 0, 0);
        ui.set(17, 12, 4, |i| PropertyValue::Pair(1, i));
        ui.set(17, 12, 1, |i| PropertyValue::Pair(0, i));
        let hash = |dialogs: &LiveDialogs| {
            let mut word = None;
            dialogs.emit(|input| word = Some(input.checksum().unwrap()));
            word.unwrap()
        };
        let before = hash(&ui);
        ui.set(17, 12, 4, |i| PropertyValue::Pair(0, i));
        assert_eq!(before, hash(&ui));
        let prop = &ui.controls[&17].properties[0];
        assert_eq!(prop.mask, 5);
        assert!(matches!(
            prop.values.as_slice(),
            [PropertyValue::Pair(0, 2), PropertyValue::Pair(0, 0)]
        ));
        ui.control(31, 17, 1, "Label", "", 0, 0);
        assert_eq!(ui.controls[&31].parent, 1);
        assert_ne!(before, hash(&ui));
    }

    #[test]
    fn dirty_child_needs_parent_history_until_invalidated() {
        let control = Control {
            flags: 2,
            id: 12,
            parent: 0,
            dialog: 1,
            kind: 7,
            state: 1,
            template: vec![],
            path: b"Panel".to_vec(),
            tail: [0; 4],
            properties: vec![Property {
                key: 3,
                mask: 1,
                values: vec![PropertyValue::Pair(7, 0)],
            }],
        };
        let mut dialogs = [Dialog {
            flags: 0x40,
            id: 1,
            owner: 0,
            layout: [0; 10],
            name: vec![],
            tail: [0; 4],
            controls: vec![control],
        }];
        let mut cache = DialogCache::default();
        let initial = cache.update(&dialogs).unwrap();
        dialogs[0].controls[0].flags = 0;
        dialogs[0].controls[0].properties[0].values[0] = PropertyValue::Pair(8, 0);
        assert!(DialogCache::default().update(&dialogs).is_none());
        assert_eq!(cache.update(&dialogs).unwrap(), initial);
        dialogs[0].flags = 0;
        let updated = cache.update(&dialogs).unwrap();
        assert_ne!(updated, initial);
        dialogs[0].flags = 0x40;
        dialogs[0].controls[0].flags = 2;
        assert_eq!(cache.update(&dialogs).unwrap(), updated);
        cache.update(&[]).unwrap();
        dialogs[0].controls[0].flags = 0;
        assert!(cache.update(&dialogs).is_none());
    }
}

// Native dialog and control IDs live in separate namespaces. Presentation
// handles are only keys into these maps, never part of the checksum.
use hots_replay_core::sync_checksum::subsystems::{Field, Input};
use std::cell::Cell;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct LiveDialogs {
    dialogs: BTreeMap<u32, Dialog>,
    controls: BTreeMap<u32, Control>,
    dialog_count: u32,
    control_count: u32,
    cached: Cell<Option<u32>>,
    unsupported: bool,
}

impl LiveDialogs {
    pub(super) fn record(
        &mut self,
        name: &str,
        args: &[u32],
        result: u32,
        objects: &hots_replay_core::galaxy_runtime::Objects,
    ) -> Result<(), String> {
        use hots_replay_core::galaxy_runtime::Object;
        use PropertyValue::{Pair, Reference, Text};
        let ui = self;
        let mask = |group: u32| match objects.get(group) {
            Some(Object::PlayerGroup(mask)) => u32::from(*mask),
            _ => 0,
        };
        match (name, args) {
            ("DialogCreate", [w, h, a, x, y, m]) => ui.create(result, *w, *h, *a, *x, *y, *m),
            ("DialogSetPositionRelativeToUnitWithAnchor", [d, u, t, a, x, y]) => {
                ui.attach(*d, *u, objects.string(*t)?, *a, *x, *y)
            }
            ("DialogControlHookupStandard", [k, p]) => {
                ui.control(result, 0, *k, "", objects.string(*p)?, 0, 0)
            }
            (
                "DialogControlHookupUnitStatus" | "DialogControlHookupMinimapUnitStatus",
                [k, p, u],
            ) => ui.control(
                result,
                0,
                *k,
                "",
                objects.string(*p)?,
                *u,
                if name.contains("Minimap") { 2 } else { 1 },
            ),
            ("DialogControlHookup", [parent, k, p]) => {
                ui.control(result, *parent, *k, "", objects.string(*p)?, 0, 0)
            }
            ("DialogControlCreate" | "DialogControlCreateInPanel", [p, k]) => {
                ui.control(result, *p, *k, "", "", 0, 0)
            }
            (
                "DialogControlCreateFromTemplate" | "DialogControlCreateInPanelFromTemplate",
                [p, k, t],
            ) => ui.control(result, *p, *k, objects.string(*t)?, "", 0, 0),
            ("DialogControlSetObservedType", [id, state]) => ui.observed(*id, *state),
            ("DialogControlSetPositionRelative", [id, g, a, relative, b, x, y]) => {
                let other = ui.relative(*relative).unwrap_or(0);
                for (key, value) in [(16, *a), (17, other), (18, *b), (19, *x), (20, *y)] {
                    ui.set(*id, key, mask(*g), |i| Pair(value, i));
                }
            }
            ("DialogControlSetSize", [id, g, w, h]) => {
                ui.set(*id, 14, mask(*g), |i| Pair(*w, i));
                ui.set(*id, 15, mask(*g), |i| Pair(*h, i));
            }
            ("DialogControlSetVisible" | "DialogControlSetEnabled", [id, g, v]) => {
                ui.set(
                    *id,
                    if name.ends_with("Visible") { 12 } else { 13 },
                    mask(*g),
                    |i| Pair(*v, i),
                );
            }
            ("DialogControlFadeTransparency", [id, g, v, _]) => {
                ui.set(*id, 59, mask(*g), |i| Pair(*v, i))
            }
            ("DialogControlSetAnimationState", [id, g, key, value]) => {
                let text = format!("{}<{}", objects.string(*key)?, objects.string(*value)?);
                ui.set(*id, 80, mask(*g), |i| Text(text.as_bytes().to_vec(), i));
            }
            ("DialogControlSetPropertyAsString", [id, key, g, v]) => {
                let text = objects.string(*v)?;
                ui.set(*id, *key, mask(*g), |i| Text(text.as_bytes().to_vec(), i));
            }
            ("DialogControlSetPropertyAsText", [id, key, g, _]) => {
                ui.set(*id, *key, mask(*g), Reference)
            }
            (n, [id, key, g, v]) if n.starts_with("DialogControlSetPropertyAs") => {
                ui.set(*id, *key, mask(*g), |i| Pair(*v, i))
            }
            ("DialogControlSendAnimationEvent", _) => {}
            (n, _)
                if n.starts_with("DialogSet")
                    || n.starts_with("DialogControlSet")
                    || n == "DialogControlRemovePlayersFromMask" =>
            {
                ui.unsupported = true
            }
            _ => {}
        }

        Ok(())
    }

    pub fn create(
        &mut self,
        handle: u32,
        width: u32,
        height: u32,
        anchor: u32,
        x: u32,
        y: u32,
        modal: u32,
    ) {
        self.dialog_count += 1;
        self.dialogs.insert(
            handle,
            Dialog {
                flags: 0x32 | modal,
                id: self.dialog_count + 1,
                owner: 0,
                layout: [
                    (width as i32 as f32).to_bits(),
                    (height as i32 as f32).to_bits(),
                    anchor,
                    0,
                    9,
                    x,
                    y,
                    0,
                    u32::MAX,
                    u32::MAX,
                ],
                name: Vec::new(),
                tail: [u32::MAX, 512, 1, 0],
                controls: Vec::new(),
            },
        );
        self.cached.set(None);
    }

    pub fn attach(
        &mut self,
        handle: u32,
        unit: u32,
        attachment: &str,
        anchor: u32,
        x: u32,
        y: u32,
    ) {
        if let Some(dialog) = self.dialogs.get_mut(&handle) {
            let Some(index) = super::catalog_enum_int("EAttachmentID", attachment) else {
                self.unsupported = true;
                return;
            };
            dialog.layout[2] = anchor;
            dialog.layout[5..9].copy_from_slice(&[x, y, unit, index as u32]);
            self.cached.set(None);
        }
    }

    pub fn control(
        &mut self,
        handle: u32,
        parent: u32,
        kind: u32,
        template: &str,
        path: &str,
        unit: u32,
        scope: u32,
    ) {
        if handle == 0 || self.controls.contains_key(&handle) {
            return;
        }
        let (dialog, parent) = if parent == 0 {
            (1, 0)
        } else if let Some(d) = self.dialogs.get(&parent) {
            (d.id, 0)
        } else if let Some(c) = self.controls.get(&parent) {
            (c.dialog, c.id)
        } else {
            self.unsupported = true;
            return;
        };
        self.control_count += 1;
        self.controls.insert(
            handle,
            Control {
                flags: 0,
                id: self.control_count,
                parent,
                dialog,
                kind,
                state: 1,
                template: template.as_bytes().to_vec(),
                path: path.as_bytes().to_vec(),
                tail: [0, 0, unit, scope],
                properties: Vec::new(),
            },
        );
        self.cached.set(None);
    }

    pub fn remove(&mut self, handle: u32) {
        if self.controls.remove(&handle).is_some() || self.dialogs.remove(&handle).is_some() {
            self.cached.set(None);
        }
    }

    pub fn observed(&mut self, handle: u32, state: u32) {
        if let Some(c) = self.controls.get_mut(&handle) {
            c.state = state;
        }
    }

    pub fn relative(&self, handle: u32) -> Option<u32> {
        self.controls.get(&handle).map(|c| c.id)
    }

    /// The engine's id of the dialog `handle` (`0x9f3510`: counter `0x2f6fbc0`), what the script receives.
    pub fn dialog_id(&self, handle: u32) -> Option<u32> {
        self.dialogs.get(&handle).map(|d| d.id)
    }

    // A property edit invalidates the control only. Keep the parent CRC
    // until a structural change forces the next traversal of its children.
    pub fn set(&mut self, handle: u32, key: u32, mask: u32, value: impl Fn(u32) -> PropertyValue) {
        let Some(c) = self.controls.get_mut(&handle) else {
            return;
        };
        if mask == 0 {
            return;
        }
        let at = c
            .properties
            .iter()
            .position(|p| p.key == key)
            .unwrap_or_else(|| {
                c.properties.push(Property {
                    key,
                    mask: 0,
                    values: Vec::new(),
                });
                c.tail[0] += 1;
                c.properties.len() - 1
            });
        let p = &mut c.properties[at];
        for player in 0..16 {
            if mask & (1 << player) == 0 {
                continue;
            }
            let new = value(player);
            if let Some(old) = p.values.iter_mut().find(|v| match v {
                PropertyValue::Pair(_, i)
                | PropertyValue::Text(_, i)
                | PropertyValue::Reference(i) => *i == player,
            }) {
                *old = new
            } else {
                p.values.push(new)
            }
        }
        p.mask |= mask;
    }

    pub fn emit(&self, mut emit: impl FnMut(Input<'_>)) {
        if self.unsupported {
            return;
        }
        let mut words = Vec::new();
        let root = Dialog {
            flags: 0x18,
            id: 1,
            owner: u32::MAX,
            layout: [0, 0, 0, 0, 9, 0, 0, 0, u32::MAX, u32::MAX],
            name: Vec::new(),
            tail: [u32::MAX, 512, 1, 0],
            controls: Vec::new(),
        };
        for d in std::iter::once(&root).chain(self.dialogs.values()) {
            let checksum = if d.id == 1 && self.cached.get().is_some() {
                self.cached.get().unwrap()
            } else {
                let controls = self.controls.values().filter(|c| c.dialog == d.id);
                let mut tail = d.tail;
                tail[3] = controls.clone().count() as u32;
                let crc = d.checksum_with(controls, tail);
                if d.id == 1 {
                    self.cached.set(Some(crc))
                }
                crc
            };
            words.push(Field::Word(checksum));
        }
        emit(Input::ListF0(
            [
                self.dialog_count + 2,
                self.control_count + 1,
                words.len() as u32,
                1,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            &words,
        ));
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
