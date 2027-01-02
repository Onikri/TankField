//! Base98785 0x9d0590 client banks in user order.
use super::super::data_table::key_hash;
use super::{ClientSync, StartupWorld};
use hots_replay_core::sync_checksum::subsystems::{
    Child, ClientBank, EffectLocation, Field, Input,
};
use serde_json::Value;

#[derive(Debug, Default)]
struct User {
    camera: [i32; 5],
    follow: bool,
    disconnects: u32,
    reset: u32,
    keys: [u32; 2],
    sequence: u32,
    manager: Option<Manager>,
}

#[derive(Debug)]
struct Manager {
    sequence: u32,
    serial: u32,
    flags: u32,
    player: u8,
    /// The command's ability link and index (`cmd+0`, `cmd+2`); none for a smart command.
    abil: Option<(u16, u8)>,
    point: Option<[i32; 3]>,
}

pub(super) struct Clients {
    users: [User; 16],
    bounds: [u32; 2],
    command: u32,
    order: u32,
    script_command: bool,
}

/// 0x9d1d20 -> 0xbf63b0, camera link at 0x9780f0. Convert the
/// catalog float to fixed before dividing the angles by 45.
fn preset(start: &StartupWorld) -> Result<[i32; 3], String> {
    let catalog = &start.script_catalog;
    let id = catalog.get("terrain", &start.map.tile_set, "Camera")?;
    let fixed = |field| -> Result<i32, String> {
        let v = catalog.get("camera", id, &format!("ParamInitial[{field}]"))?;
        Ok((v
            .parse::<f32>()
            .map_err(|_| format!("CCamera needs 0xbf63b0 {field}"))?
            * 4096.) as i32)
    };
    Ok([fixed("Distance")?, fixed("Pitch")? / 45, fixed("Yaw")? / 45])
}

/// 0xb60110 rejects the complete 0x9d2510 tuple on any out-of-range component.
fn camera_update(camera: &mut [i32; 5], bounds: [u32; 2], p: &Value) -> Option<()> {
    let mut next = *camera;
    let fixed = |n: &Value| Some(i32::from(u16::try_from(n.as_u64()?).ok()?) << 4);
    if !p["m_target"].is_null() {
        for (i, key) in ["x", "y"].into_iter().enumerate() {
            next[i] = fixed(&p["m_target"][key])?;
            if next[i] as u32 >= bounds[i] {
                return Some(());
            }
        }
    }
    for (i, key) in ["m_distance", "m_pitch", "m_yaw"].into_iter().enumerate() {
        if !p[key].is_null() {
            next[2 + i] = fixed(&p[key])?;
            if i != 0 && next[2 + i] >= 0x8000 {
                return Some(());
            }
        }
    }
    *camera = next;
    Some(())
}

/// 0x202aff0 / 0x2032100 point messages carry three fixed coordinates.
fn point(p: &Value) -> Option<[i32; 3]> {
    let get = |key: &str| i32::try_from(p[key].as_i64()?).ok();
    Some([get("x")?, get("y")?, get("z")?])
}

impl Clients {
    /// 0x9d1910, 0x9d2420, 0x986b49 -> 0x9dde40 -> 0x9d2700.
    /// The start point uses the user mapping even for a disconnected slot.
    pub(super) fn new(start: &StartupWorld) -> Option<Self> {
        let [distance, pitch, yaw] = preset(start).ok()?;
        let mut users: [User; 16] = Default::default();
        for (i, user) in users.iter_mut().enumerate() {
            let player = start.replay.client.user_player(i as u8) as usize;
            user.camera = [0, 0, distance, pitch, yaw];
            user.follow = start.user_camera_follow[i];
            let handle = if player < 16 {
                let id = start.player_start_ids[player]?;
                user.camera[..2].copy_from_slice(&start.points.get(&u64::from(id))?.position[..2]);
                start.player_handles[player].as_deref()?
            } else {
                ""
            };
            // 0x9d2a90 / 0x9d2ab0 -> 0x2e3e50 -> 0x2830a0.
            user.keys = [key_hash(handle.as_bytes()); 2];
            // 0xb60c10 -> 0x9d24f0 -> 0x2032030, also for startup leaves.
            user.disconnects = start.client_disconnects[i];
        }
        Some(Self {
            users,
            command: 0,
            order: 0,
            script_command: false,
            bounds: [start.map.width << 12, start.map.height << 12],
        })
    }

    /// 0x2053940 -> 0x205d4a0 -> 0x205d790 assigns a command ID before
    /// validation, even when the script order is rejected or merged.
    pub(super) fn native(
        &mut self,
        name: &str,
        args: &[u32],
        objects: &super::Objects,
        units: &super::UnitPool,
        order: u32,
    ) {
        if let ("UnitIssueOrder", [tag, handle, _]) = (name, args) {
            if units.get(*tag).is_some()
                && matches!(objects.get(*handle), Some(super::Object::Order { .. }))
            {
                self.orders(order, order);
                self.command = self.command.wrapping_add(1).max(1);
                self.script_command = true;
            }
        }
    }

    /// The game object's +0x60: the last command ID (0x97aa60).
    pub(super) fn command(&self) -> u32 {
        self.command
    }

    /// The camera tuple `[target_x, target_y, distance, pitch, yaw]` of user `user`.
    pub(super) fn user_camera(&self, user: usize) -> Option<[i32; 5]> {
        self.users.get(user).map(|user| user.camera)
    }

    /// The user's last `SCameraUpdateEvent.m_follow` value (initialized from its user options).
    pub(super) fn user_follow(&self, user: usize) -> Option<bool> {
        self.users.get(user).map(|user| user.follow)
    }

    /// 0x202ac90 does not allocate again in 0xb18b60 for a scripted command.
    pub(super) fn after_native(&mut self, order: u32) {
        if std::mem::take(&mut self.script_command) {
            self.orders_done(order);
        }
    }

    /// 0x97a6a0 -> 0x202ac90 -> 0x97aa60 assigns game+60 once per
    /// command. Count standalone order allocations outside the observed
    /// dispatches. 0xbf5560 reuses +68 on repeats and target updates.
    pub(super) fn orders(&mut self, before: u32, after: u32) {
        let count = if before < self.order {
            before.wrapping_sub(self.order) - 1
        } else {
            before - self.order
        };
        let next = self.command.wrapping_add(count);
        self.command = if next < self.command { next + 1 } else { next };
        self.order = after;
    }

    /// 0xbf5560: the user dispatch already supplied the command ID.
    pub(super) fn orders_done(&mut self, after: u32) {
        self.order = after;
    }

    /// 0x202aff0 validates the command before 0xb603c0 looks up its manager
    /// at 0x2031680. 0xbf5560 dispatches with a new 0x97aa60 ID and uses
    /// 0x2031e10 to decide whether the manager survives the dispatch.
    pub(super) fn observe(
        &mut self,
        kind: &str,
        p: &Value,
        user: u8,
        player: u8,
        order: u32,
    ) -> Option<()> {
        self.orders(order, order);
        let Some(u) = self.users.get_mut(user as usize) else {
            return Some(());
        };
        let sequence = || u32::try_from(p["m_sequence"].as_u64()?).ok();
        match kind {
            "SCameraUpdateEvent" => {
                camera_update(&mut u.camera, self.bounds, p)?;
                if let Some(follow) = p["m_follow"].as_bool() {
                    u.follow = follow;
                }
            }
            "SCmdEvent" => {
                let seq = sequence()?;
                let flags = u32::try_from(p["m_cmdFlags"].as_u64()?).ok()?;
                // 0x202aff0: the sequence and bit 8 are required. These
                // other bits are rejected before the manager lookup.
                const REJECTED: u32 = (1 << 4) | (0xf << 11) | (1 << 21);
                if seq == 0 || flags & (1 << 8) == 0 || flags & REJECTED != 0 {
                    return Some(());
                }
                if flags & 6 == 6 || flags & 0x80002 == 0x80002 {
                    return Some(());
                }
                let xyz = if let Some(target) = p["m_data"].get("TargetPoint") {
                    let xyz = point(target)?;
                    if xyz[0] as u32 >= self.bounds[0] || xyz[1] as u32 >= self.bounds[1] {
                        return Some(());
                    }
                    Some(xyz)
                } else if p["m_data"].get("None").is_some() {
                    None
                } else {
                    return None;
                };
                let smart = flags & (1 << 3) != 0;
                let persistent = flags & (1 << 19) != 0;
                let explicit = !p["m_abil"].is_null();
                if smart == explicit || flags & (1 << 15) != 0 && xyz.is_none() {
                    return Some(());
                }
                // 0x202aff0 and 0xbf5fe0 also handle alternate target forms,
                // vectors, other-unit links and saved selection groups.
                if flags & (0xc0 | 0x600 | (1 << 17) | (1 << 18) | (1 << 23)) != 0
                    || !p["m_otherUnit"].is_null()
                    || !p["m_unitGroup"].is_null()
                    || !p["m_vector"].is_null()
                    || u.manager.as_ref().is_some_and(|m| persistent || m.sequence == seq)
                {
                    return None;
                }
                if smart && xyz.is_none() {
                    return None;
                }
                let abil = match explicit {
                    false => None,
                    true => Some((
                        u16::try_from(p["m_abil"]["m_abilLink"].as_u64()?).ok()?,
                        u8::try_from(p["m_abil"]["m_abilCmdIndex"].as_u64()?).ok()?,
                    )),
                };
                u.sequence = u.sequence.max(seq);
                self.command = self.command.wrapping_add(1).max(1);
                // 0x2031e10 keeps bit-19 commands, smart or of an ability. One-shot
                // commands deactivate in 0xbf5380 and are pruned by 0xbf53d0.
                if persistent {
                    u.manager = Some(Manager {
                        sequence: seq,
                        serial: self.command,
                        flags,
                        player,
                        abil,
                        point: xyz,
                    });
                }
            }
            "SCmdUpdateTargetPointEvent" => {
                let seq = sequence()?;
                if let Some(m) = u.manager.as_mut().filter(|m| m.sequence == seq) {
                    let xyz = point(&p["m_target"])?;
                    let old = m.point?;
                    let dx = i64::from(xyz[0]) - i64::from(old[0]);
                    let dy = i64::from(xyz[1]) - i64::from(old[1]);
                    if dx.abs() > 0x100 || dy.abs() > 0x100 || dx * dx + dy * dy > 0x100 * 0x100 {
                        m.point = Some(xyz)
                    }
                }
            }
            // 0xb5f583 -> 0xbf59b0
            "SCommandManagerResetEvent" => u.reset = u.reset.max(sequence()?),
            "SCommandManagerStateEvent" => {
                let seq = sequence()?;
                if p["m_state"].as_u64() != Some(0) {
                    return None;
                }
                if u.manager.as_ref().is_some_and(|m| m.sequence == seq) {
                    u.manager = None
                }
            }
            _ => {}
        }
        Some(())
    }

    /// 0xbf6130 -> 0x2031070 -> 0x202a150, smart point form.
    pub(super) fn emit(&self, client: &ClientSync, mut emit: impl FnMut(Input<'_>)) {
        use Field::{Byte, Record, Short, Word, Words};
        let locations = self.users.each_ref().map(|u| {
            // 0x202a150's target: bit 4 of the flags marks a point.
            u.manager.as_ref().map(|m| EffectLocation {
                tag: 0,
                unit_link: None,
                link_player: 16,
                xyz: m.point.unwrap_or_default(),
                packed_facing: 0x40000000,
                flags: if m.point.is_some() { 0x1f } else { 0x0f },
                at_22: 0,
            })
        });
        let children = locations
            .each_ref()
            .map(|l| l.as_ref().map(Child::Location));
        let records: [_; 16] = std::array::from_fn(|i| {
            self.users[i]
                .manager
                .as_ref()
                .zip(children[i].as_ref())
                .map(|(m, l)| {
                    let (link, index) = m.abil.unwrap_or((u16::MAX, 0xff));
                    [
                        Short(link),
                        Byte(index),
                        Byte(0),
                        Byte(m.player),
                        Byte(i as u8),
                        Word(m.flags),
                        Field::Child(l),
                        Words(&[0; 3]),
                        Word(0),
                        Word(m.sequence),
                        Word(0),
                        Word(1),
                        Byte(i as u8),
                        Byte(0),
                        Word(0),
                        Word(m.serial),
                    ]
                })
        });
        let members = records
            .each_ref()
            .map(|r| r.as_ref().map(|fields| Record(fields)));
        let states: [_; 16] = std::array::from_fn(|i| Child::Client {
            members: members[i].as_slice(),
            at_20: [self.users[i].sequence, self.users[i].disconnects],
            at_28: i as u8,
            at_2c: self.users[i].reset,
        });
        let targets = self
            .users
            .each_ref()
            .map(|u| [u.camera[0] as u32, u.camera[1] as u32]);
        let banks = std::array::from_fn(|i| ClientBank {
            virtual_state: Field::Child(&states[i]),
            id: u16::from(client.user_active(i as u8)),
            flags: [0, 0x10, 0],
            words: [0; 16],
            at_78: Words(&targets[i]),
            at_80: std::array::from_fn(|j| self.users[i].camera[j + 2] as u32),
            indexed: self.users[i].keys.map(Word),
            index: i as u32,
        });
        emit(Input::Clients(&banks));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 0x9d0590 feeds each 0x20310f0 state into the same client chain.
    #[test]
    fn crc_clients_session_fields() {
        let client = ClientSync::from_raw(&[0; 0x48], Vec::new()).unwrap();
        let mut c = Clients {
            users: Default::default(),
            bounds: [4096; 2],
            command: 0,
            order: 0,
            script_command: false,
        };
        let checksum = |clients: &Clients| {
            let mut word = None;
            clients.emit(&client, |input| word = Some(input.checksum().unwrap()));
            let (offset, hash) = word.unwrap();
            assert_eq!(offset, 0x58);
            hash
        };
        let initial = checksum(&c);
        c.users[4].disconnects = 1;
        let disconnected = checksum(&c);
        assert_ne!(initial, disconnected);
        for sequence in [3, 1] {
            c.observe(
                "SCommandManagerResetEvent",
                &json!({"m_sequence":sequence}),
                4,
                5,
                0,
            )
            .unwrap();
        }
        assert_eq!(c.users[4].reset, 3);
        assert_ne!(disconnected, checksum(&c));
    }

    /// 0xb60110 commits valid partial updates atomically.
    #[test]
    fn crc_clients_camera() {
        let mut camera = [1, 2, 3, 4, 5];
        camera_update(
            &mut camera,
            [4096; 2],
            &json!({"m_target":{"x":2,"y":3},"m_pitch":2048}),
        )
        .unwrap();
        assert_eq!(camera, [1, 2, 3, 4, 5]);
        camera_update(
            &mut camera,
            [4096; 2],
            &json!({"m_target":{"x":256,"y":1},"m_distance":20}),
        )
        .unwrap();
        assert_eq!(camera, [1, 2, 3, 4, 5]);
        camera_update(
            &mut camera,
            [4096; 2],
            &json!({"m_distance":20,"m_yaw":2047}),
        )
        .unwrap();
        assert_eq!(camera, [1, 2, 320, 4, 32752]);
    }

    /// 0x2031680, 0x97aa60 and 0xbf5560 distinguish a merged command
    /// from a new order issued by an existing manager.
    #[test]
    fn crc_clients_manager() {
        let mut c = Clients {
            users: Default::default(),
            bounds: [4096; 2],
            command: 0,
            order: 0,
            script_command: false,
        };
        let mut cmd = json!({"m_sequence":2,"m_cmdFlags":0x80108,"m_data":{"TargetPoint":{"x":4,"y":5,"z":6}}});
        c.observe("SCmdEvent", &cmd, 3, 4, 1).unwrap();
        c.orders_done(1);
        assert_eq!(c.users[3].manager.as_ref().unwrap().serial, 2);
        c.orders(1, 2);
        c.observe(
            "SCmdUpdateTargetPointEvent",
            &json!({"m_sequence":2,"m_target":{"x":260,"y":5,"z":7}}),
            3,
            4,
            2,
        )
        .unwrap();
        assert_eq!(c.users[3].manager.as_ref().unwrap().point, Some([4, 5, 6]));
        c.observe(
            "SCommandManagerStateEvent",
            &json!({"m_sequence":2,"m_state":0}),
            3,
            4,
            2,
        )
        .unwrap();
        assert!(c.users[3].manager.is_none());
        assert_eq!(c.users[3].sequence, 2);
        cmd["m_sequence"] = json!(3);
        c.observe("SCmdEvent", &cmd, 3, 4, 2).unwrap();
        assert_eq!(c.users[3].manager.as_ref().unwrap().serial, 3);
        assert!(c.observe("SCmdEvent", &cmd, 3, 4, 2).is_none());
    }

    /// 0x2031680 advances the sequence for a one-shot command and 0xbf5560
    /// consumes an ID even though 0xbf5380 deactivates the manager.
    #[test]
    fn crc_clients_one_shot_commands() {
        let mut c = Clients {
            users: Default::default(),
            bounds: [4096; 2],
            command: 0,
            order: 0,
            script_command: false,
        };
        let mut cast = json!({
            "m_sequence": 2,
            "m_cmdFlags": 0x2000100,
            "m_abil": {"m_abilLink": 10, "m_abilCmdIndex": 0},
            "m_data": {"TargetPoint": {"x": 4, "y": 5, "z": 6}}
        });
        c.observe("SCmdEvent", &cast, 3, 4, 0).unwrap();
        c.orders_done(1);
        assert_eq!(c.users[3].sequence, 2);
        assert!(c.users[3].manager.is_none());
        assert_eq!(c.command, 1);

        cast["m_cmdFlags"] = json!(0x2100100);
        cast["m_sequence"] = json!(3);
        c.observe("SCmdEvent", &cast, 3, 4, 1).unwrap();
        c.orders_done(2);
        assert_eq!(c.users[3].sequence, 3);
        assert!(c.users[3].manager.is_none());
        assert_eq!(c.command, 2);

        cast["m_sequence"] = json!(4);
        cast["m_data"]["TargetPoint"]["x"] = json!(4096);
        c.observe("SCmdEvent", &cast, 3, 4, 2).unwrap();
        assert_eq!(c.users[3].sequence, 3);
        assert_eq!(c.command, 2);

        let stop = json!({
            "m_sequence": 4,
            "m_cmdFlags": 0x100,
            "m_abil": {"m_abilLink": 11, "m_abilCmdIndex": 0},
            "m_data": {"None": null}
        });
        c.observe("SCmdEvent", &stop, 3, 4, 2).unwrap();
        assert_eq!(c.users[3].sequence, 4);
        assert!(c.users[3].manager.is_none());
        assert_eq!(c.command, 3);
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
