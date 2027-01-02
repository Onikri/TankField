//! A new offline lobby, built from map metadata. The offline loader's interface is an MPQ
//! with versioned metadata, bit-packed SyncLobbyState and initial client notifications.
//! No match, recorded commands, player data or starter archive are inputs.
use super::{
    wire::{Bounds, Rechunk, Type},
    ReplaySchema, WireError,
};
use crate::mpq_write::{archive, Member};
use serde_json::{json, Value};

pub struct LocalLobby<'a> {
    pub build: u32,
    pub map: &'a str,
    pub title: &'a str,
    pub map_checksum: u32,
    pub size: [u32; 2],
    pub seed: u32,
    pub hero: &'a str,
    /// The map's own packages of data, first loaded first (`hots_game_data::map_mod_order`); the two every match has come before them.
    pub mods: &'a [String],
}

impl LocalLobby<'_> {
    pub fn encode(&self, schema: &ReplaySchema) -> Result<Vec<u8>, WireError> {
        let build = self.build;
        // Content IDs of the two supported installations, matching the engine's data mounts.
        let key: [u8; 16] = match build {
            98785 => 0x3df8639047d04a9cdb8b3afdae20a3d8_u128.to_be_bytes(),
            98858 => 0x38e51a5494abb1b49d61d36343cf9ec3_u128.to_be_bytes(),
            _ => return Err(WireError::Field("build")),
        };
        // The sum over the files of the packages is counted by the engine that opens the lobby (hots-engine, open.rs): 0 stands for it.
        let files = 0u32;
        let mut packages = vec!["Mods/Heroes.StormMod".to_owned(), "Mods/HeroesData.StormMod".to_owned()];
        for package in self.mods {
            let known = package.eq_ignore_ascii_case("mods/core.stormmod") || packages.iter().any(|p| p.eq_ignore_ascii_case(package));
            if !known {
                packages.push(package.clone());
            }
        }
        let header = json!({
            "m_signature":"Heroes of the Storm replay\u{1b}11",
            "m_version":{"m_flags":1,"m_major":2,"m_minor":57,"m_revision":1,"m_build":build,"m_baseBuild":build},
            "m_type":2,"m_elapsedGameLoops":128,"m_useScaledTime":false,
            "m_ngdpRootKey":{"m_data":key},"m_dataBuildNum":build,"m_replayCompatibilityHash":{"m_data":vec![0u8;16]}
        });
        let header = Writer::versioned(schema, schema.ids.header, &header)?;
        let mut front = b"MPQ\x1b".to_vec();
        for n in [512u32, 1024, header.len() as u32] {
            front.extend(n.to_le_bytes());
        }
        front.extend(header);
        if front.len() > 1024 {
            return Err(WireError::Bounds);
        }
        front.resize(1024, 0);
        let details = json!({
            "m_playerList":[{"m_name":"Local","m_toon":{"m_region":0,"m_programId":"Hero","m_realm":0,"m_id":1},
                "m_race":"","m_color":{"m_a":255,"m_r":50,"m_g":100,"m_b":240},"m_control":2,"m_teamId":0,
                "m_handicap":100,"m_observe":0,"m_result":0,"m_workingSetSlotId":null,"m_hero":self.hero}],
            "m_title":self.title,"m_difficulty":"","m_thumbnail":{"m_file":""},"m_isBlizzardMap":true,
            "m_timeUTC":0,"m_timeLocalOffset":0,"m_mapFileName":self.map,"m_cacheHandles":[],
            "m_miniSave":false,"m_gameSpeed":2,"m_defaultDifficulty":7,
            "m_modPaths":packages,"m_restartAsTransitionMap":false
        });
        let mut users = vec![json!({}); 16];
        users[0] = json!({"m_name":"Local","m_randomSeed":self.seed});
        let mut slots = Vec::new();
        let mut permissions = Vec::new();
        for i in 0..10 {
            let mut slot = json!({"m_control":0,"m_teamId":i/5,"m_colorPref":{"m_color":i+1},
                "m_racePref":{"m_race":2},"m_difficulty":7,"m_handicap":100});
            if i == 0 {
                slot["m_control"] = json!(2);
                slot["m_userId"] = json!(0);
                slot["m_hero"] = json!(self.hero);
            }
            slots.push(slot);
            permissions.push(json!({"m_allowedColors":format!("{:016b}",1u16<<(i+1)),"m_allowedRaces":"100",
                "m_allowedDifficulty":"11111111111111111111111111111111","m_allowedControls":"1111111111",
                "m_allowedObserveTypes":"001","m_allowedAIBuilds":"0".repeat(96)}));
        }
        let lobby = json!({"m_syncLobbyState":{
            "m_userInitialData":users,
            "m_gameDescription":{"m_randomValue":self.seed,"m_gameCacheName":"Dflt",
                "m_gameOptions":{"m_practice":true,"m_heroDuplicatesAllowed":true},
                "m_gameSpeed":2,"m_maxUsers":10,"m_maxPlayers":10,"m_maxTeams":2,"m_maxColors":16,
                "m_maxRaces":3,"m_maxControls":1,"m_mapSizeX":self.size[0]&255,"m_mapSizeY":self.size[1]&255,
                "m_mapFileSyncChecksum":self.map_checksum,"m_mapFileName":self.map,"m_modFileSyncChecksum":files,
                "m_slotDescriptions":permissions,"m_defaultDifficulty":7,
                // as every match of the game has it. Without it the engine refuses its scripts some fifty of their functions (0x97db70 asks the
                // description at +0xd989), PlayerSetSkin (0x20c3660) among them: all heroes went in their plain skins
                "m_isBlizzardMap":true},
            "m_lobbyState":{"m_maxUsers":10,"m_slots":slots,"m_randomSeed":self.seed,"m_hostUserId":0,
                "m_isSinglePlayer":true,"m_defaultDifficulty":7}
        }});
        let mut init = Writer::new(schema, false);
        init.value(schema.ids.init_data, &lobby)?;
        let mut events = Writer::new(schema, false);
        // Loading completed and local user options. No player orders.
        for (user, id, payload) in [
            (16, 5, json!({})),
            (0, 7, json!({"m_baseBuildNum":build,"m_buildNum":build})),
        ] {
            events.out.write(0, 8);
            events.out.write(user, 5);
            events.out.write(id, 7);
            let ty = schema
                .game_event_types
                .get(&(id as u32))
                .ok_or(WireError::Field("event"))?
                .0;
            events.value(ty, &payload)?;
            events.out.align();
        }
        let member = |key: &str, bytes| Member {
            name: format!("replay.{key}"),
            bytes,
        };
        let mut files = vec![
            member(
                "details",
                Writer::versioned(schema, schema.ids.details, &details)?,
            ),
            member("initData", init.out.bytes),
            member("load.info", vec![0; 52]),
            member("game.events", events.out.bytes),
        ];
        files.push(member("attributes.events", draft()));
        for key in [
            "message.events",
            "sync.events",
            "sync.history",
            "tracker.events",
            "smartcam.events",
            "resumable.events",
        ] {
            files.push(member(key, Vec::new()));
        }
        Ok(archive(&front, &files))
    }
}

/// The lobby's one attribute (`attributes.rs` has the format): the mode of the game, 4010, is a draft. The heroes are chosen in the lobby then. In every
/// other mode the maps of the brawls (ingameheroselection.stormmod, libighs.galaxy) hold the match and black the picture until ten players have chosen
/// theirs; nothing else of the game's scripts asks for the mode. The attributes come from source 1: who is in which team is then a matter of the
/// lobby's places, as without any attributes; from source 0, a match of Battle.net, the teams would have to stand here too (0xacbd10).
fn draft() -> Vec<u8> {
    const CORE: i32 = 999;
    const MODE: i32 = 4010;
    const OF_THE_GAME: u8 = 16;
    const TEAMS_BY_THE_LOBBY: u8 = 1;
    let mut bytes = vec![TEAMS_BY_THE_LOBBY];
    for n in [CORE, 1, CORE, MODE] {
        bytes.extend(n.to_le_bytes());
    }
    bytes.push(OF_THE_GAME);
    bytes.extend(u32::from_be_bytes(*b"drft").to_le_bytes());
    bytes
}

// Only the protocol types used by the local lobby. Omitted packed fields default to zero,
// absent or empty. Tagged metadata omits fields the local session does not provide.
struct Writer<'a> {
    schema: &'a ReplaySchema,
    tagged: bool,
    out: Rechunk,
}
impl<'a> Writer<'a> {
    fn new(schema: &'a ReplaySchema, tagged: bool) -> Self {
        Self {
            schema,
            tagged,
            out: Rechunk::default(),
        }
    }
    fn versioned(schema: &'a ReplaySchema, id: usize, v: &Value) -> Result<Vec<u8>, WireError> {
        let mut w = Self::new(schema, true);
        w.value(id, v)?;
        Ok(w.out.bytes)
    }
    fn tag(&mut self, n: u64) {
        if self.tagged {
            self.out.write(n, 8);
        }
    }
    fn vint(&mut self, n: u64) {
        let mut n = (n as u128) << 1;
        while n >= 128 {
            self.out.write((n as u64 & 127) | 128, 8);
            n >>= 7;
        }
        self.out.write(n as u64, 8);
    }
    fn number(&mut self, n: u64, Bounds(base, bits): Bounds) -> Result<(), WireError> {
        if self.tagged {
            self.vint(n);
            return Ok(());
        }
        let value = n as i128 - base as i128;
        if bits > 64 || value < 0 || value >= (1i128 << bits) {
            return Err(WireError::Bounds);
        }
        self.out.write(value as u64, bits);
        Ok(())
    }
    fn value(&mut self, id: usize, v: &Value) -> Result<(), WireError> {
        match self.schema.typeinfos.get(id).ok_or(WireError::Type(id))? {
            Type::Struct { fields } => {
                self.tag(5);
                if self.tagged {
                    self.vint(fields.iter().filter(|(k, _, _)| v.get(k).is_some()).count() as u64);
                }
                // The engine reads tagged structures in ascending tag order. Packed ones
                // use declaration order (notably different for the map details).
                let mut fields = fields.iter().collect::<Vec<_>>();
                if self.tagged {
                    fields.sort_by_key(|x| x.2);
                }
                for (key, ty, tag) in fields {
                    if self.tagged {
                        if v.get(key).is_none() {
                            continue;
                        }
                        self.vint(*tag as u64);
                    }
                    self.value(*ty, &v[key])?;
                }
            }
            Type::Int { bounds } => {
                self.tag(9);
                self.number(v.as_u64().unwrap_or_default(), *bounds)?;
            }
            Type::Bool => {
                self.tag(6);
                self.out.write(
                    v.as_bool().unwrap_or(false) as u64,
                    if self.tagged { 8 } else { 1 },
                );
            }
            Type::Optional { element } => {
                self.tag(4);
                self.out
                    .write((!v.is_null()) as u64, if self.tagged { 8 } else { 1 });
                if !v.is_null() {
                    self.value(*element, v)?;
                }
            }
            Type::Array { bounds, element } => {
                let items = v.as_array().map(Vec::as_slice).unwrap_or_default();
                self.tag(0);
                self.number(items.len() as u64, *bounds)?;
                for item in items {
                    self.value(*element, item)?;
                }
            }
            Type::Blob { bounds } => {
                let bytes = if let Some(items) = v.as_array() {
                    items
                        .iter()
                        .map(|b| {
                            b.as_u64()
                                .and_then(|n| u8::try_from(n).ok())
                                .ok_or(WireError::Bounds)
                        })
                        .collect::<Result<Vec<_>, _>>()?
                } else {
                    v.as_str().unwrap_or_default().as_bytes().to_vec()
                };
                self.tag(2);
                self.number(bytes.len() as u64, *bounds)?;
                self.out.align();
                for byte in bytes {
                    self.out.write(byte as u64, 8);
                }
            }
            Type::Bitarray { bounds } if !self.tagged => {
                let bits = v.as_str().unwrap_or_default();
                self.number(bits.len() as u64, *bounds)?;
                self.out
                    .write_msb_first(&bits.bytes().map(|c| c == b'1').collect::<Vec<_>>());
            }
            Type::Fourcc if self.tagged => {
                self.tag(7);
                let bytes = v.as_str().unwrap_or_default().as_bytes();
                if bytes.len() != 4 {
                    return Err(WireError::Bounds);
                }
                for &byte in bytes {
                    self.out.write(byte as u64, 8);
                }
            }
            _ => return Err(WireError::Type(id)),
        }
        Ok(())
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
