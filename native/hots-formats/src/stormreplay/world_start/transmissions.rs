//! The transmission list `[0x2f6fb80]` (CRC word `0xec`, hasher `0x9f0090`).
//!
//! Ported from Heroes of the Storm build 98785:
//! - Globals: `+0` the next id (`0x9f13e0` / `0x9f1410` set it to 1 and `+0x18` to 0), `+4` the node count,
//!   `+8` / `+0x10` the tail and head of the node list, `+0x18` the option bits of `TransmissionSetOption`
//!   (`0x20db870` -> `0x9f13c0`, options 0 and 1).
//! - `TransmissionSendForPlayer` (`0x20db2d0` -> `0x20db340`) -> `0x9f11b0`: the audience keeps a player only when
//!   its record (`0x9d4d50`) is playing (`+0` bit 0) and a user (`+0x1d == 1`) (`[0x35c8cd9]` is set in a game);
//!   when it drops one, the node's `+0x1e4` keeps the group's mask. A new 0x4f0-byte node (`0x9f04a0`) takes the
//!   next id and goes to the tail.
//! - Node fields (`0x9f04a0`) in hash order (`0x9ef210`): `+0x10` id, `+0x14` audience, `+0x18..+0x170` the
//!   source copy (`0x9ef5c0`), `+0x178` target, `+0x180` portrait actor link, `+0x188` portrait animation props,
//!   `+0x1a8` sound link, `+0x1b0` 0xffff, `+0x1d8` duration, `+0x1dc` duration type, `+0x1e0` 0 (2 for the
//!   `Select` form), `+0x1e2` source player, `+0x1e3` 0xff, `+0x1e4`, `+0x1e8` -1, `+0x1ec` the players that
//!   reported completion, `+0x1f0` the players that reported an offset. Links hash their `+0x40` index (0xffff
//!   for none, `0x5ebff0` / `0x5ed190` / `0x5ed790` / `0x5ecb90`); the speaker and subtitle texts (`+0x1b8`,
//!   `+0x1c8`) and the audio state `+0x1f8` (`0x809300`) are not hashed.
//! - `STriggerTransmissionCompleteEvent` (case 8 of `0xc27af0`) -> `0x9f0c90`: the player's bit in `+0x1ec`;
//!   once every audience player reported, `0x9f0ab0` deletes the node. `TransmissionClear` (`0x9f0a40`),
//!   `TransmissionClearGroup` (`0x9f0b30` with `0x9f11a0`: audience meets the group) and `TransmissionClearAll`
//!   (`0x9f0d30`) delete; `TransmissionIsComplete` (`0x20db190`), `TransmissionPlayerHasActiveTransmission`
//!   (`0x9f1120`) read `+0x1ec` against the audience.

use hots_replay_core::sync_checksum::subsystems::{Field, Input};

/// `EAnimProp` registry ids of a space-separated list (`0x1a81c90` with the separator `[0x2f32810]` = " ",
/// each token through `0x5f5ef0` -> `0x1608900`: the static table value minus one). The tokenizer skips runs of
/// the separator. Names outside the table still fail closed because the registry compare `0x1601d00` is not ported.
pub(super) fn anim_props(text: &str) -> Result<Vec<u16>, String> {
    use super::anim_props_generated::ANIM_PROPS;
    let mut out = Vec::new();
    for token in text.split(' ').filter(|token| !token.is_empty()) {
        match ANIM_PROPS.iter().position(|name| *name == token) {
            Some(value) => out.push((value as u32).wrapping_sub(1) as u16),
            None => return Err(format!("animation prop {token:?}: the registry 0x1601d00 compare is not ported for names outside the table")),
        }
    }
    Ok(out)
}

/// A transmission source (`0x20daf70`, handle type 0x14) as `0x9f04a0` copies it from the object's `+0x10`.
#[derive(Clone, Debug)]
pub(super) struct Source {
    /// `+0x14`: the unit tag (`TransmissionSourceFromUnit`).
    pub unit: u32,
    /// `+0x148`: bit 0 flash, bit 2 override portrait (`0x20dbc70`), 8 pause allowed (`0x20dbfb0`), 0x10
    /// streaming allowed (`0x20dc0c0`), 0x20 bypass message log (`0x20dbea0`); bit 1 from a movie source.
    pub flags: u32,
    /// `+0x158` / `+0x160`: the animation props.
    pub anim_props: Vec<u16>,
    /// `+0x18` / `+0x20` link objects, hashed by `0x5ed790` / `0x5ecb90` as their `+0x40` link index
    /// (`0xffff` for null). Unit sources leave both null; model and unit-type sources fill one of them.
    pub links: [u16; 2],
    /// `+0x28` normalized name (hashed by `0x2830a0`), non-empty for a movie source.
    pub name: String,
}

impl Source {
    pub(super) fn unit(unit: u32, flags: u32, anim_props: Vec<u16>) -> Self {
        Self { unit, flags, anim_props, links: [u16::MAX; 2], name: String::new() }
    }
}

/// Source fields kept while the Galaxy source handle is alive (`0x20daf70`: `+0x14` unit, `+0x148` flags,
/// `+0x158` props; the other constructors fill `+0x18`/`+0x20` links or the `+0x28` movie name). The catalog
/// links of model/unit-type sources are resolved when a transmission is sent, because Presentation has no
/// ScriptCatalog.
#[derive(Clone, Debug, Default)]
pub(super) struct SourceObject {
    pub unit: u32,
    pub flags: u32,
    pub anim_props: Vec<u16>,
    pub model: Option<String>,
    pub unit_type: Option<String>,
    pub movie: Option<String>,
}

/// The fields `TransmissionSendForPlayer` resolved.
pub(super) struct Send {
    pub audience: u32,
    pub playing_users: u32,
    pub source: Source,
    pub target: u32,
    pub portrait_actor: u16,
    pub portrait_anim_props: Vec<u16>,
    /// The sound link's index, 0xffff for none; `None` while the index is not derived (the word is then not
    /// computed: the index reaches nothing but the hash).
    pub sound: Option<u16>,
    pub duration: u32,
    pub duration_type: u32,
    pub source_player: u8,
    /// `+0x1e0`: 0 for `TransmissionSendForPlayer`, 2 when the Select form's flag is set.
    pub at_1e0: u16,
}

struct Node {
    id: u32,
    audience: u32,
    /// `+0x18..+0x1e8` as `0x9ef210` hashes them.
    fixed: Vec<u8>,
    sound_known: bool,
    completed: u32,
    offsets: u32,
}

pub(super) struct Transmissions {
    next_id: u32,
    options: u32,
    nodes: Vec<Node>,
}

impl Default for Transmissions {
    fn default() -> Self {
        Self { next_id: 1, options: 0, nodes: Vec::new() }
    }
}

impl Transmissions {
    /// `0x9f11b0` -> `0x9f04a0`: the new node's id.
    pub(super) fn send(&mut self, send: Send) -> u32 {
        let audience = send.audience & send.playing_users;
        let mut fixed = Vec::new();
        // 0x9ef5c0: the source copy. A unit source keeps the type, both links and the name empty (0x20daf70 /
        // 0xae6a60), the name hashed by 0x2830a0 -> 0x2d1270.
        fixed.extend(0u32.to_le_bytes());
        fixed.extend(send.source.unit.to_le_bytes());
        for link in send.source.links {
            fixed.extend(link.to_le_bytes());
        }
        fixed.extend(super::data_table::key_hash(send.source.name.as_bytes()).to_le_bytes());
        fixed.extend(send.source.flags.to_le_bytes());
        // 0x1a81a10 on the source's `+0x150`: the count's low byte, then the ids.
        fixed.push(send.source.anim_props.len() as u8);
        fixed.extend(send.source.anim_props.iter().flat_map(|prop| prop.to_le_bytes()));
        fixed.extend(send.target.to_le_bytes());
        // +0x180: an empty portrait actor name links nothing, else a 0x5ecb90 actor link index.
        fixed.extend(send.portrait_actor.to_le_bytes());
        // +0x188 (0x1a81a10): the count's low byte, then the props.
        fixed.push(send.portrait_anim_props.len() as u8);
        fixed.extend(send.portrait_anim_props.iter().flat_map(|prop| prop.to_le_bytes()));
        fixed.extend(send.sound.unwrap_or(u16::MAX).to_le_bytes());
        fixed.extend(u16::MAX.to_le_bytes());
        fixed.extend(send.duration.to_le_bytes());
        fixed.extend(send.duration_type.to_le_bytes());
        fixed.extend(send.at_1e0.to_le_bytes());
        fixed.push(send.source_player);
        fixed.push(0xff);
        fixed.extend((if audience == send.audience { 0 } else { send.audience }).to_le_bytes());
        fixed.extend(u32::MAX.to_le_bytes());
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.nodes.push(Node { id, audience, fixed, sound_known: send.sound.is_some(), completed: 0, offsets: 0 });
        id
    }

    fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// `0x9f0c90`.
    pub(super) fn complete(&mut self, id: u32, player: u8) {
        let Some(index) = self.nodes.iter().position(|node| node.id == id) else { return };
        let node = &mut self.nodes[index];
        node.completed |= 1 << (player & 31);
        if node.audience & node.completed == node.audience {
            self.nodes.remove(index);
        }
    }

    /// `0x9f0a40`.
    pub(super) fn clear(&mut self, id: u32) {
        self.nodes.retain(|node| node.id != id);
    }

    /// `0x9f0b30` with `0x9f11a0`.
    pub(super) fn clear_group(&mut self, mask: u32) {
        self.nodes.retain(|node| node.audience & mask == 0);
    }

    /// `0x9f0d30`.
    pub(super) fn clear_all(&mut self) {
        self.nodes.clear();
    }

    /// `0x20db190`: a missing node is complete.
    pub(super) fn is_complete(&self, id: u32) -> bool {
        self.node(id).is_none_or(|node| node.completed & node.audience == node.audience)
    }

    /// `0x9f1120`.
    pub(super) fn player_has_active(&self, player: u32) -> bool {
        self.nodes.iter().any(|node| node.audience >> player & 1 != 0 && node.completed & node.audience != node.audience)
    }

    /// `0x9f13c0`.
    pub(super) fn set_option(&mut self, option: u32, value: bool) {
        if value {
            self.options |= 1 << option;
        } else {
            self.options &= !(1 << option);
        }
    }

    /// `0x9f0090`: `+0`, `+4`, `+0x18`, then the nodes head first (`0x9ef210`).
    pub(super) fn emit(&self, mut emit: impl FnMut(Input<'_>)) {
        if self.nodes.iter().any(|node| !node.sound_known) {
            return;
        }
        let bytes: Vec<Vec<u8>> = self
            .nodes
            .iter()
            .map(|node| {
                let mut out = Vec::with_capacity(node.fixed.len() + 16);
                out.extend(node.id.to_le_bytes());
                out.extend(node.audience.to_le_bytes());
                out.extend(&node.fixed);
                out.extend(node.completed.to_le_bytes());
                out.extend(node.offsets.to_le_bytes());
                out
            })
            .collect();
        let items: Vec<Field<'_>> = bytes.iter().map(|bytes| Field::Bytes(bytes)).collect();
        emit(Input::ListEc([self.next_id, self.nodes.len() as u32, self.options], &items));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eternal 765 (`w31longe` word `0xec` = `02d66ae7`): Rexxar's `TransmissionSendForPlayer` with
    /// `TransmissionSourceFromUnit(hero, false, true, "")`, `PortraitGetGame()` (0x10000), "Talk" and
    /// `RexxarBase_Misha_FocusPoint` (Sound link 26741 in snapshot_06).
    #[test]
    fn eternal_765_node_matches_the_reference_word() {
        let mut list = Transmissions::default();
        list.send(Send {
            audience: 8,
            playing_users: 0x3ff << 1,
            source: Source::unit(0x4600_0001, 4, vec![]),
            target: 0x10000,
            portrait_actor: u16::MAX,
            portrait_anim_props: vec![138],
            sound: Some(26741),
            duration: 0,
            duration_type: 1,
            source_player: 3,
            at_1e0: 0,
        });
        let mut words = Vec::new();
        list.emit(|input| words.push(input.checksum().unwrap()));
        assert_eq!(words, [(0xec, 0x02d6_6ae7)]);
    }

    /// Eternal 773 (`w31longe` word `0xec` = `201dc31f`): next id 3 with one node rebuilt after the Rexxar
    /// transmission completes; the completed player's bit at `+0x1ec` changes the node hash.
    #[test]
    fn select_form_sets_1e0_and_talk_work_lists_both_props() {
        assert_eq!(anim_props("Talk"), Ok(vec![138]));
        assert_eq!(anim_props("Talk Work"), Ok(vec![138, 150]));
        assert_eq!(anim_props("  Talk   Work "), Ok(vec![138, 150]));
        assert_eq!(anim_props(""), Ok(vec![]));
        assert!(anim_props("talk").is_err());
        assert!(anim_props("Talk Bogus").is_err());
        let mut send = || Send {
            audience: 1,
            playing_users: 0xffff,
            source: Source::unit(7, 0, vec![138, 150]),
            target: 0,
            portrait_actor: u16::MAX,
            portrait_anim_props: vec![],
            sound: Some(5),
            duration: 1,
            duration_type: 2,
            source_player: 0,
            at_1e0: 0,
        };
        let mut normal = Transmissions::default();
        normal.send(send());
        let mut select = Transmissions::default();
        let mut s = send();
        s.at_1e0 = 2;
        select.send(s);
        let mut n = Vec::new();
        normal.emit(|input| n.push(input.checksum().unwrap().1));
        let mut q = Vec::new();
        select.emit(|input| q.push(input.checksum().unwrap().1));
        assert_ne!(n, q);
    }

    /// Source links and normalized name enter the node hash through 0x9ef5c0 (5ed790 / 5ecb90 / 2830a0).
    #[test]
    fn source_links_name_and_flags_change_the_node_word() {
        let base = |source: Source| {
            let mut list = Transmissions::default();
            list.send(Send {
                audience: 8,
                playing_users: 0xffff,
                source,
                target: 0x10000,
                portrait_actor: u16::MAX,
                portrait_anim_props: vec![],
                sound: Some(26741),
                duration: 0,
                duration_type: 1,
                source_player: 3,
                at_1e0: 0,
            });
            let mut words = Vec::new();
            list.emit(|input| words.push(input.checksum().unwrap().1));
            words[0]
        };
        let unit = base(Source::unit(0x4600_0001, 4, vec![]));
        let mut model = Source::unit(0, 0, vec![]);
        model.links = [u16::MAX, 123];
        let mut type_source = Source::unit(0, 4, vec![]);
        type_source.links = [77, u16::MAX];
        let mut movie = Source::unit(0, 2, vec![]);
        movie.name = "TradeShow".into();
        let words = [unit, base(model), base(type_source), base(movie)];
        for i in 0..words.len() {
            for j in i + 1..words.len() {
                assert_ne!(words[i], words[j], "sources {i} and {j} must hash differently");
            }
        }
    }

    fn send(audience: u32) -> Send {
        Send {
            audience,
            playing_users: 0b1110,
            source: Source::unit(0x4600_0001, 0, vec![]),
            target: 1785,
            portrait_actor: u16::MAX,
            portrait_anim_props: vec![138],
            sound: Some(7),
            duration: 0,
            duration_type: 1,
            source_player: 3,
            at_1e0: 0,
        }
    }

    #[test]
    fn completion_by_every_audience_player_deletes_the_node() {
        let mut list = Transmissions::default();
        let id = list.send(send(0b1100));
        assert_eq!(id, 1);
        assert!(!list.is_complete(id));
        assert!(list.player_has_active(2));
        list.complete(id, 2);
        assert_eq!(list.nodes.len(), 1);
        list.complete(id, 3);
        assert!(list.nodes.is_empty());
        assert!(list.is_complete(id));
        assert_eq!(list.next_id, 2);
    }

    #[test]
    fn a_dropped_player_keeps_the_group_mask_at_1e4() {
        let mut list = Transmissions::default();
        list.send(send(0b1_0001_1000));
        let node = &list.nodes[0];
        assert_eq!(node.audience, 0b1000);
        let at = node.fixed.len() - 8;
        assert_eq!(&node.fixed[at..at + 4], &0b1_0001_1000u32.to_le_bytes());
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
