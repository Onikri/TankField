//! Nested Base98785 serializers. All arrays are in traversal order.
//! A known null reference is distinct from a missing live payload.
use super::{Chain, Field, Missing, Pool, Result};

pub enum Child<'a> {
    /// 0xb22d70 / 0xb24f60. Linked lists at game +40 and +50.
    GameList(&'a [Field<'a>]),
    /// 0x9d5730 through +44, including 0x9d0e10's decoded pair.
    Player {
        header: [u32; 2],
        decoded: [u32; 2],
        at_10: [u32; 3],
        flags: [u8; 7],
        at_24: [u32; 9],
        rest: Field<'a>,
    },
    /// 0x9d2b50 -> 0xbf50e0 -> 0x20310f0, virtual +48 on each member.
    Client {
        members: &'a [Field<'a>],
        at_20: [u32; 2],
        at_28: u8,
        at_2c: u32,
    },
    /// 0xa93b30. The catalog link precedes virtual +118.
    Behavior {
        catalog: Field<'a>,
        payload: Field<'a>,
    },
    /// 0xa18aa0. Seven 0x686820 children before +170.
    Object {
        ids: [u16; 2],
        sections: [Field<'a>; 7],
        at_170: [u32; 3],
        rest: Field<'a>,
    },
    /// 0x686820, one of the seven 0xa18aa0 locations.
    Location(&'a super::EffectLocation),
    /// 0xa18aa0 from +190 through the final 0xbf94f0 pair.
    EffectTail(&'a super::EffectTail<'a>),
    /// 0xb687d0 through +5f, skipping +45.
    Unit {
        links: [Field<'a>; 2],
        at_28: [u8; 0x1d],
        at_46: [u8; 0x1a],
        rest: Field<'a>,
    },
    /// 0x9f8a50 uses a short count and four words per row.
    ManagerBank(&'a [[u32; 4]]),
    /// 0x9f5c70, the +2638 section of 0x9f6960.
    ManagerRows(u8, u32, &'a [([u32; 2], u8, u32)]),
    /// 0xa8b790, including +130 before +124.
    Entry {
        header: [u32; 2],
        objects: [Field<'a>; 2],
        flags: u32,
        sections: [Field<'a>; 4],
        at_124: [u32; 3],
        at_138: [u32; 13],
    },
    /// 0xa362f0 uses only the low byte of virtual +20, then virtual +18.
    Thread(Option<(u8, Field<'a>)>),
    /// 0xabe290 live slot. The name key is 0x2830a0(name, 1), not a pointer.
    ThreadEntry {
        at_08: [u32; 4],
        name_key: u32,
        at_120: u32,
        threads: &'a [Field<'a>],
    },
    /// 0xaee020 followed by 0xabde60 in 0xabf000.
    Scheduler(&'a [u32]),
    ThreadPool(&'a Pool<'a>),
    /// 0x1ff89c0 -> 0x1ff75f0.
    VmPool(&'a Pool<'a>),
    /// 0x1ff7a20.
    VmObject {
        header: [u32; 5],
        at_2c: u16,
        at_30: u32,
        buffers: [&'a [u8]; 2],
        tail: [u32; 2],
    },
    /// 0x1ff61b0 -> 0x1ff5df0. Slots start at index two.
    VmHandles {
        at_10000c: u32,
        at_100000: u32,
        slots: &'a [([u16; 3], u8, Option<Field<'a>>)],
    },
    /// 0x1cf8e10. The pair at +4 precedes the word at +0.
    AiController(u32, [u32; 8]),
    /// 0x1ce2bd0, after the 0x1ce5660 ID list.
    AiState(&'a super::ai::State<'a>),
    /// 0xa08f00 -> 0x2d7d60. One of sixteen records in each bank.
    Bank {
        header: [u32; 2],
        fixed: &'a [u64; 40],
        dynamic: &'a [u64],
    },
}

impl Chain {
    /// 0xa94e10 and 0xb6cb80 hash a zero word after every list.
    pub(super) fn player_lists(&mut self, lists: &[[&[u32]; 16]]) {
        self.count(lists.len());
        for list in lists.iter().flatten() {
            self.words(list);
            self.word(0);
        }
    }

    /// Nested serializers called from 0x9708a0, RVAs on Child variants.
    pub(super) fn child(&mut self, child: &Child<'_>) -> Result<()> {
        use Child::*;
        match *child {
            AiState(state) => self.ai_state(state)?,
            GameList(items) => {
                self.count(items.len());
                self.records(items)?;
            }
            Player {
                header,
                decoded,
                at_10,
                flags,
                at_24,
                rest,
            } => {
                self.words(&header);
                self.words(&decoded);
                self.words(&at_10);
                self.bytes(&flags);
                self.words(&at_24);
                self.field(rest)?;
            }
            Client {
                members,
                at_20,
                at_28,
                at_2c,
            } => {
                self.count(members.len());
                self.records(members)?;
                self.words(&at_20);
                self.bytes(&[at_28]);
                self.word(at_2c);
            }
            Behavior { catalog, payload } => {
                self.field(catalog)?;
                self.field(payload)?;
            }
            Object {
                ids,
                sections,
                at_170,
                rest,
            } => {
                for id in ids {
                    self.short(id);
                }
                self.records(&sections)?;
                self.words(&at_170);
                self.field(rest)?;
            }
            Location(location) => self.effect_location(location),
            EffectTail(tail) => self.effect_tail(tail),
            Unit {
                links,
                at_28,
                at_46,
                rest,
            } => {
                self.records(&links)?;
                self.bytes(&at_28);
                self.bytes(&at_46);
                self.field(rest)?;
            }
            ManagerBank(rows) => {
                self.short(u16::try_from(rows.len()).map_err(|_| Missing(0x9f8a50))?);
                for row in rows {
                    self.words(row);
                }
            }
            ManagerRows(flag, value, rows) => {
                self.bytes(&[flag]);
                self.word(value);
                self.count(rows.len());
                for &(pair, byte, word) in rows {
                    self.words(&pair);
                    self.bytes(&[byte]);
                    self.word(word);
                }
            }
            Entry {
                header,
                objects,
                flags,
                sections,
                at_124,
                at_138,
            } => {
                self.words(&header);
                self.records(&objects)?;
                self.word(flags);
                self.records(&sections)?;
                self.words(&at_124);
                self.words(&at_138);
            }
            Thread(None) => self.bytes(&[0xff]),
            Thread(Some((kind, body))) => {
                self.bytes(&[kind]);
                self.field(body)?;
            }
            ThreadEntry {
                at_08,
                name_key,
                at_120,
                threads,
            } => {
                self.words(&at_08);
                self.word(name_key);
                self.word(at_120);
                self.count(threads.len());
                self.records(threads)?;
            }
            Scheduler(ids) => {
                self.count(ids.len());
                self.words(ids);
            }
            ThreadPool(pool) => self.pool(pool, 20)?,
            VmPool(pool) => self.pool(pool, 21)?,
            VmObject {
                header,
                at_2c,
                at_30,
                buffers,
                tail,
            } => {
                self.words(&header);
                self.short(at_2c);
                self.word(at_30);
                for data in buffers {
                    self.bytes(&[u8::from(!data.is_empty())]);
                    if !data.is_empty() {
                        self.count(data.len());
                        self.bytes(data);
                    }
                }
                self.words(&tail);
            }
            VmHandles {
                at_10000c,
                at_100000,
                slots,
            } => {
                self.word(at_10000c);
                self.count(slots.len() + 2);
                self.word(at_100000);
                for &(links, flag, payload) in slots {
                    for link in links {
                        self.short(link);
                    }
                    self.bytes(&[flag]);
                    if let Some(field) = payload {
                        self.field(field)?;
                    }
                }
            }
            AiController(first, words) => {
                self.word(first);
                self.words(&words[1..3]);
                self.word(words[0]);
                self.words(&words[3..]);
            }
            Bank {
                header,
                fixed,
                dynamic,
            } => {
                self.words(&header);
                for value in fixed {
                    self.bytes(&value.to_le_bytes());
                }
                self.count(dynamic.len());
                for value in dynamic {
                    self.bytes(&value.to_le_bytes());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync_checksum::{
        crc32,
        subsystems::{Input, Slot},
    };

    /// 0xabe290 counts slots, including the 0xa362f0 null marker.
    #[test]
    fn crc_children_thread_entry() {
        let null = Child::Thread(None);
        let live = Child::Thread(Some((7, Field::Short(0x1234))));
        let entry = Child::ThreadEntry {
            at_08: [1, 2, 3, 4],
            name_key: 5,
            at_120: 6,
            threads: &[Field::Child(&null), Field::Child(&live)],
        };
        let mut bytes: Vec<_> = [1, 2, 3, 4, 5, 6, 2]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        bytes.extend([0xff, 7, 0x34, 0x12]);
        let mut c = Chain(!0);
        c.child(&entry).unwrap();
        assert_eq!(!c.0, crc32(&bytes));
    }

    /// 0xa94e10 / 0xb6cb80 must not conflate adjacent lists.
    #[test]
    fn crc_children_pool_list_terminators() {
        let pool = Pool {
            limit: 0,
            slots: &[],
            head: [0; 4],
            tail: [0; 4],
            count: 0,
        };
        let mut lists = [[&[][..]; 16]];
        lists[0][1] = &[7, 9];
        let mut bytes = vec![0; 28];
        bytes.extend(1u32.to_le_bytes());
        bytes.extend([0; 4]);
        bytes.extend(7u32.to_le_bytes());
        bytes.extend(9u32.to_le_bytes());
        bytes.extend([0; 15 * 4]);
        assert_eq!(
            Input::Pool68(&pool, &lists).checksum(),
            Ok((0x68, crc32(&bytes)))
        );
        assert_eq!(
            Input::Units(&pool, &lists).checksum(),
            Ok((0x8c, crc32(&bytes)))
        );
    }

    /// 0x1ff7a20 buffer presence and 0x1ff5df0 handle slot indexing.
    #[test]
    fn crc_children_vm_buffers_and_handles() {
        let object = Child::VmObject {
            header: [0; 5],
            at_2c: 7,
            at_30: 9,
            buffers: [&[], b"xy"],
            tail: [0; 2],
        };
        let handles = Child::VmHandles {
            at_10000c: 1,
            at_100000: 4,
            slots: &[([5, 6, 7], 8, Some(Field::Byte(9)))],
        };
        let mut bytes = vec![0; 20];
        bytes.extend([7, 0, 9, 0, 0, 0, 0, 1, 2, 0, 0, 0, b'x', b'y']);
        bytes.extend([0; 8]);
        bytes.extend([1, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 6, 0, 7, 0, 8, 9]);
        let mut c = Chain(!0);
        c.child(&object).unwrap();
        c.child(&handles).unwrap();
        assert_eq!(!c.0, crc32(&bytes));
    }

    /// 0x1ff75f0 and 0xabde60 use different index widths.
    #[test]
    fn crc_children_pool_live_payload() {
        let slots = [
            Slot {
                tag: !0,
                links: [0; 2],
                payload: Field::Missing(1),
            },
            Slot {
                tag: 1 << 21,
                links: [0; 2],
                payload: Field::Missing(0x1ff7a20),
            },
        ];
        let pool = Pool {
            limit: 2,
            slots: &slots,
            head: [0; 4],
            tail: [0; 4],
            count: 1,
        };
        assert_eq!(
            Chain(!0).child(&Child::VmPool(&pool)),
            Err(Missing(0x1ff7a20))
        );
        assert_eq!(Chain(!0).child(&Child::ThreadPool(&pool)), Ok(()));
    }

    /// 0xa08f00, 0x1cf8e10, 0x9f8a50 and 0x9f5c70.
    #[test]
    fn crc_children_bank_widths_and_controller_order() {
        let mut c = Chain(!0);
        c.child(&Child::Bank {
            header: [0; 2],
            fixed: &[0; 40],
            dynamic: &[0x0807060504030201],
        })
        .unwrap();
        c.child(&Child::AiController(9, [12, 10, 11, 13, 14, 15, 16, 17]))
            .unwrap();
        c.child(&Child::ManagerBank(&[[18, 19, 20, 21]])).unwrap();
        c.child(&Child::ManagerRows(22, 23, &[([24, 25], 26, 27)]))
            .unwrap();
        let mut bytes = vec![0; 328];
        bytes.extend([1, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
        for w in 9u32..=17 {
            bytes.extend(w.to_le_bytes());
        }
        bytes.extend([1, 0]);
        for w in 18u32..=21 {
            bytes.extend(w.to_le_bytes());
        }
        bytes.extend([
            22, 23, 0, 0, 0, 1, 0, 0, 0, 24, 0, 0, 0, 25, 0, 0, 0, 26, 27, 0, 0, 0,
        ]);
        assert_eq!(!c.0, crc32(&bytes));
    }

    /// 0xa8b790, 0xa362f0, 0xaee020 and 0x20310f0.
    #[test]
    fn crc_children_trigger_and_members() {
        let mut c = Chain(!0);
        c.child(&Child::Entry {
            header: [0; 2],
            objects: [
                Field::Child(&Child::Thread(None)),
                Field::Child(&Child::Thread(Some((1, Field::Byte(2))))),
            ],
            flags: 3,
            sections: [Field::Byte(4); 4],
            at_124: [0; 3],
            at_138: [0; 13],
        })
        .unwrap();
        c.child(&Child::Scheduler(&[5])).unwrap();
        c.child(&Child::Client {
            members: &[Field::Byte(6)],
            at_20: [0; 2],
            at_28: 7,
            at_2c: 8,
        })
        .unwrap();
        let mut bytes = vec![0; 8];
        bytes.extend([255, 1, 2, 3, 0, 0, 0, 4, 4, 4, 4]);
        bytes.extend([0; 64]);
        bytes.extend([1, 0, 0, 0, 5, 0, 0, 0, 1, 0, 0, 0, 6]);
        bytes.extend([0; 8]);
        bytes.extend([7, 8, 0, 0, 0]);
        assert_eq!(!c.0, crc32(&bytes));
    }

    /// 0xb22d70, 0x9d5730, 0xa93b30, 0xa18aa0 and 0xb687d0.
    #[test]
    fn crc_children_incomplete_records_abort() {
        let missing = Field::Missing(0x1234);
        for child in [
            Child::GameList(&[missing]),
            Child::Player {
                header: [0; 2],
                decoded: [0; 2],
                at_10: [0; 3],
                flags: [0; 7],
                at_24: [0; 9],
                rest: missing,
            },
            Child::Behavior {
                catalog: Field::Short(1),
                payload: missing,
            },
            Child::Object {
                ids: [0; 2],
                sections: [Field::Word(0); 7],
                at_170: [0; 3],
                rest: missing,
            },
            Child::Unit {
                links: [Field::Byte(1); 2],
                at_28: [0; 0x1d],
                at_46: [0; 0x1a],
                rest: missing,
            },
        ] {
            assert_eq!(Chain(!0).field(Field::Child(&child)), Err(Missing(0x1234)));
        }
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
