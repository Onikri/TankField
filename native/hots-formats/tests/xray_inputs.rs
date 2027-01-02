//! Offline check for snapshot_host.py --xray-crc-inputs. No replay world involved.
use hots_replay_core::sync_checksum::subsystems::{Field, Input, OrderSerial, Pool, Slot};
use serde_json::Value;
use std::io::{BufRead, BufReader};

fn bytes(v: &Value) -> Vec<u8> {
    let s = v.as_str().unwrap();
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}
fn word(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn short(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes(b[i..i + 2].try_into().unwrap())
}
fn num(v: &Value) -> u32 {
    v.as_u64().unwrap().try_into().unwrap()
}
fn words(v: &Value) -> Vec<u32> {
    v.as_array().unwrap().iter().map(num).collect()
}

fn dialog_state(v: &Value) -> hots_formats::stormreplay::dialog_crc::Dialog {
    use hots_formats::stormreplay::dialog_crc::{Control, Dialog, Property, PropertyValue};
    let d = words(&v[0]);
    let mut controls = Vec::new();
    for c in v[3].as_array().unwrap() {
        let h = words(&c[0]);
        let mut properties = Vec::new();
        for p in c[4].as_array().unwrap() {
            let values = p[2].as_array().unwrap().iter().map(|value| {
                match value.as_array().unwrap().as_slice() {
                    [a] => PropertyValue::Reference(num(a)),
                    [a, b] if a.is_string() => PropertyValue::Text(bytes(a), num(b)),
                    [a, b] => PropertyValue::Pair(num(a), num(b)),
                    _ => panic!("unexpected property value"),
                }
            }).collect();
            properties.push(Property { key: num(&p[0]), mask: num(&p[1]), values });
        }
        controls.push(Control {
            flags: h[0], id: h[1], parent: h[2], dialog: h[3], kind: h[4], state: h[5],
            template: bytes(&c[1]), path: bytes(&c[2]), tail: words(&c[3]).try_into().unwrap(),
            properties,
        });
    }
    Dialog {
        flags: d[0], id: d[1], owner: d[2], layout: d[3..].try_into().unwrap(),
        name: bytes(&v[1]), tail: words(&v[2]).try_into().unwrap(), controls,
    }
}

#[test]
#[ignore = "set TANK_CRC_INPUTS to a path list of X-ray JSONL files"]
fn xray_crc_inputs() {
    for path in std::env::split_paths(&std::env::var_os("TANK_CRC_INPUTS").unwrap()) {
        let mut count = 0;
        let mut cache = hots_formats::stormreplay::dialog_crc::DialogCache::default();
        for line in BufReader::new(std::fs::File::open(&path).unwrap()).lines() {
            let frame: Value = serde_json::from_str(&line.unwrap()).unwrap();
            let d = &frame["crc_inputs"];
            let check = |input: Input<'_>| {
                let (offset, crc) = input.checksum().unwrap();
                let expected = u32::from_str_radix(
                    frame["words"][usize::from(offset) / 4 - 2]
                        .as_str()
                        .unwrap(),
                    16,
                )
                .unwrap();
                assert_eq!(
                    crc, expected,
                    "{path:?} loop {} +{offset:#x}",
                    frame["loop"]
                );
            };
            if let Some(tree) = d["f0_dialogs"].as_array() {
                let header = words(&tree[0]).try_into().unwrap();
                let state: Vec<_> = tree[1].as_array().unwrap().iter().map(dialog_state).collect();
                let dialogs: Vec<_> = cache.update(&state).expect("missing prior dialog state")
                    .into_iter().map(Field::Word).collect();
                check(Input::ListF0(header, &dialogs));
            }
            if d["5c"].is_object() && d["18"].is_number() {
                use hots_replay_core::sync_checksum::subsystems::{BitmapPool, Selections};
                check(Input::Manager228(num(&d["18"])));
                check(Input::WorldCounter(num(&d["48"])));
                let mut selections = Selections::default();
                for (id, value) in d["5c"].as_object().unwrap() {
                    let i: usize = id.parse().unwrap();
                    let group = match i {
                        0..=15 => &mut selections.players[i],
                        16..=175 => &mut selections.player_groups[(i - 16) / 10][(i - 16) % 10],
                        176..=191 => &mut selections.users[i - 176],
                        _ => &mut selections.user_groups[(i - 192) / 10][(i - 192) % 10],
                    };
                    let b = bytes(value);
                    let n = usize::from(b[0]);
                    assert_eq!(b.len(), 3 + n * 5 + usize::from(b[1]) * 8);
                    group.active = b[2];
                    group.tags = (0..n).map(|j| word(&b, 3 + j * 4)).collect();
                    group.indices = b[3 + n * 4..3 + n * 5].to_vec();
                    group.subgroups = b[3 + n * 5..]
                        .chunks_exact(8)
                        .map(|g| g[..7].try_into().unwrap())
                        .collect();
                }
                check(Input::Selection(&selections));
                let b = &d["60"];
                let rows: Vec<[u32; 6]> = b[1]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|row| words(row).try_into().unwrap())
                    .collect();
                let data: Vec<_> = b[2]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| bytes(&v[2]))
                    .collect();
                let players = std::array::from_fn(|i| {
                    ([num(&b[2][i][0]), num(&b[2][i][1])], data[i].as_slice())
                });
                check(Input::PlayerBuffers(num(&b[0]), &rows, &players));
                let bitmap = |v: &Value| {
                    let a = words(v);
                    assert_eq!(a[0], 0);
                    BitmapPool {
                        bits: &[],
                        slots: &[],
                        trailer: a[1..].try_into().unwrap(),
                    }
                };
                check(Input::Bitmap90(&bitmap(&d["90"])));
                check(Input::BitmapBc(&bitmap(&d["bc"])));
                let a = &d["74"];
                let counts = std::array::from_fn(|i| Field::Word(num(&a[2][i])));
                check(Input::TwoPools(&bitmap(&a[0]), &bitmap(&a[1]), &counts));
                let a = words(&d["7c"]);
                assert_eq!(a[1], 0);
                let halves =
                    |v: u32, w: u32| [v as u16, (v >> 16) as u16, w as u16, (w >> 16) as u16];
                check(Input::Pool7c(&Pool {
                    limit: a[0],
                    slots: &[],
                    head: halves(a[2], a[3]),
                    count: a[4],
                    tail: halves(a[5], a[6]),
                }));
                check(Input::TableA4(&words(&d["a4"]).try_into().unwrap()));
                if let Some(bank) = d["d4"].as_array() {
                    let header = words(&bank[0]).try_into().unwrap();
                    let items = bank[1].as_array().unwrap();
                    if items.iter().all(|item| num(&item[3]) == 0) {
                        let paths: Vec<_> = items.iter().map(|item| bytes(&item[0])).collect();
                        let entries: Vec<_> = items.iter().zip(&paths).map(|(item, path)| {
                            hots_replay_core::sync_checksum::subsystems::AiEntry {
                                data: path,
                                metadata: [num(&item[1]), num(&item[2]), num(&item[3])],
                                children: Field::Missing(0x1cef9f0),
                            }
                        }).collect();
                        check(Input::AiBanks(Some((&header, &entries))));
                    }
                }
                let a = words(&d["d8"]);
                assert_eq!(a[0], 0);
                check(Input::ManagerD8(&[], a[6]));
                let a = words(&d["dc"]);
                assert_eq!(a[4..6], [0; 2]);
                check(Input::ListDc([a[0], a[1]], &[]));
                check(Input::ListE0(words(&d["e0"]).try_into().unwrap(), &[]));
                let a = words(&d["e4"]);
                assert_eq!(a[6..8], [0; 2]);
                check(Input::ListE4([a[0], a[1], a[2]], &[]));
                let a = words(&d["ec"]);
                assert_eq!(a[4..6], [0; 2]);
                check(Input::ListEc([a[0], a[1], a[6]], &[]));
                let a = words(&d["f4"]);
                if a[1] == 0 {
                    check(Input::ListF4([a[0], a[1]], a[2..].try_into().unwrap(), &[]));
                } else if a[1] == 1 && d["ping"].is_array() {
                    let node = bytes(&d["ping"][0]);
                    let model = bytes(&d["ping"][1]);
                    assert_eq!(&node[40..56], &[0; 16]);
                    let fields = [
                        Field::Bytes(&node[16..21]),
                        Field::Bytes(&node[24..32]),
                        Field::Bytes(&model),
                        Field::Bytes(&[0xff; 4]),
                        Field::Bytes(&node[56..88]),
                        Field::Bytes(&node[120..124]),
                        Field::Bytes(&node[104..108]),
                    ];
                    check(Input::ListF4([a[0], a[1]], a[2..].try_into().unwrap(), &fields));
                }
                let a = words(&d["100"]);
                assert_eq!(a[1], 0);
                check(Input::BytePool(
                    a[0],
                    &[],
                    a[2].to_le_bytes(),
                    a[3],
                    a[4].to_le_bytes(),
                ));
                let a = words(&d["108"]);
                assert_eq!((a[8], a[10]), (0, 0));
                check(Input::Registry(a[2], a[8], &[], &[]));
            }
            let b = bytes(&d["20"]);
            check(Input::PlayerMasks(
                &std::array::from_fn(|i| word(&b, i * 4)),
                short(&b, 72),
            ));
            let b = bytes(&d["4c"]);
            check(Input::Alliances(&std::array::from_fn(|i| {
                std::array::from_fn(|j| word(&b, i * 64 + j * 4))
            })));
            let lists: Vec<_> = d["50"].as_array().unwrap().iter().map(words).collect();
            check(Input::PlayerLists(&std::array::from_fn(|i| {
                std::array::from_fn(|j| lists[i * 4 + j].as_slice())
            })));
            if let Some(data) = d.get("104") {
                use hots_replay_core::sync_checksum::subsystems::MapState;
                let pairs = words(&data[0]);
                let rows = words(&data[1]);
                let wide = words(&data[3]);
                let arrays = words(&data[4]);
                let flags = words(&data[7]);
                let buffers: Vec<_> = data[6]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|b| bytes(&b[1]))
                    .collect();
                // This capture path covers the initial UI without custom keys.
                if data[8]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|v| v.as_object().unwrap().is_empty())
                {
                    check(Input::Map(&MapState {
                        pairs: &std::array::from_fn(|i| [pairs[2 * i], pairs[2 * i + 1]]),
                        rows: &std::array::from_fn(|i| rows[4 * i..4 * i + 4].try_into().unwrap()),
                        words: words(&data[2]).try_into().unwrap(),
                        wide: std::array::from_fn(|i| {
                            u64::from(wide[2 * i]) | (u64::from(wide[2 * i + 1]) << 32)
                        }),
                        arrays: &[
                            arrays[..16].try_into().unwrap(),
                            arrays[16..].try_into().unwrap(),
                            words(&data[5]).try_into().unwrap(),
                        ],
                        blocks: &std::array::from_fn(|i| {
                            (num(&data[6][i][0]), buffers[i].as_slice())
                        }),
                        flags: std::array::from_fn(|i| flags[i / 4].to_le_bytes()[i % 4]),
                        indices: flags[16..].try_into().unwrap(),
                        keys: &[[[0x1827_3645; 11]; 4]; 16],
                    }));
                }
            }
            if let Some(data) = d.get("b8") {
                use hots_replay_core::sync_checksum::subsystems::RegionRecord;
                let rows = data[0].as_array().unwrap();
                let inside: Vec<_> = rows.iter().map(|row| words(&row[1])).collect();
                let records: Vec<_> = rows
                    .iter()
                    .zip(&inside)
                    .map(|(row, tags)| RegionRecord {
                        header: words(&row[0]).try_into().unwrap(),
                        inside: tags,
                    })
                    .collect();
                let entries: Vec<_> = data[1]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|row| words(row).try_into().unwrap())
                    .collect();
                check(Input::Regions(&records, &entries, &words(&data[2])));
            }
            if let Some(data) = d.get("98") {
                let mut registry =
                    hots_replay_core::sync_checksum::subsystems::EventRegistry::default();
                for (i, bank) in registry.banks.iter_mut().enumerate() {
                    for (j, tags) in bank.iter_mut().enumerate() {
                        *tags = words(&data[0][i][j]);
                    }
                }
                for (i, table) in registry.tables.iter_mut().enumerate() {
                    let row = &data[1][i];
                    table.buckets = num(&row[0]);
                    table.entries = row[1]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|pair| (num(&pair[0]), words(&pair[1])))
                        .collect();
                }
                check(Input::Manager98(&registry));
            }
            let p = &d["80"];
            if let Some(rows) = p[1].as_array() {
                let m = bytes(&p[2]);
                let records: Vec<_> = rows
                    .iter()
                    .map(|row| {
                        let mut b = Vec::new();
                        if row[1].is_string() {
                            let inline = bytes(&row[1]);
                            let spill = bytes(&row[2]);
                            let link = bytes(&row[3]);
                            b.push((inline.len() / 4) as u8);
                            b.extend(inline);
                            b.extend(((spill.len() / 4) as u32).to_le_bytes());
                            b.extend(spill);
                            b.push(u8::from(!link.is_empty()));
                            b.extend(link);
                            b.extend(bytes(&row[4]));
                        }
                        b
                    })
                    .collect();
                let slots: Vec<_> = rows
                    .iter()
                    .zip(&records)
                    .map(|(row, record)| {
                        let s = bytes(&row[0]);
                        Slot {
                            tag: word(&s, 0),
                            links: [short(&s, 4), short(&s, 6)],
                            payload: Field::Bytes(record),
                        }
                    })
                    .collect();
                check(Input::Pool80(&Pool {
                    limit: num(&p[0]),
                    slots: &slots,
                    head: std::array::from_fn(|i| short(&m, 2 * i)),
                    tail: std::array::from_fn(|i| short(&m, 12 + 2 * i)),
                    count: word(&m, 8),
                }));
            }
            let p = &d["6c"];
            let m = bytes(&p[2]);
            let slots: Vec<_> = bytes(&p[1])
                .chunks_exact(12)
                .map(|s| Slot {
                    tag: word(s, 0),
                    links: [short(s, 4), short(s, 6)],
                    payload: Field::Word(word(s, 8)),
                })
                .collect();
            check(Input::Pool6c(&Pool {
                limit: num(&p[0]),
                slots: &slots,
                head: std::array::from_fn(|i| short(&m, 2 * i)),
                tail: std::array::from_fn(|i| short(&m, 12 + 2 * i)),
                count: word(&m, 8),
            }));
            check(Input::ArrayB0(&words(&d["b0"])));
            check(Input::GalaxyCode(num(&d["c0"])));
            if !d["10c"].is_null() {
                let t = words(&d["10c"]);
                assert_eq!(t.len(), 540);
                // Only empty talent override tables have a complete capture.
                if t[529..535] == [0; 6] {
                    let rows = std::array::from_fn(|i| t[i * 32..i * 32 + 32].try_into().unwrap());
                    check(Input::PlayerBits(
                        &rows,
                        t[512..528].try_into().unwrap(),
                        t[528].to_le_bytes(),
                        std::array::from_fn(|i| Field::Words(&t[529 + i * 2..531 + i * 2])),
                        t[535..].try_into().unwrap(),
                    ));
                }
            }
            let p = &d["110"];
            let m = bytes(&p[2]);
            let slots: Vec<_> = bytes(&p[1])
                .chunks_exact(72)
                .map(|s| {
                    (
                        [word(s, 0), word(s, 4), word(s, 8)],
                        [word(s, 64), word(s, 68)],
                    )
                })
                .collect();
            check(Input::Pool110(
                num(&p[0]),
                &slots,
                &std::array::from_fn(|i| word(&m, 4 * i)),
            ));
            check(Input::Switch(num(&d["118"]) != 0));
            let mut serial = OrderSerial::default();
            assert!(num(&d["124"]) < 10000);
            for _ in 0..num(&d["124"]) {
                serial.allocate();
            }
            check(Input::Order(&serial));
            count += 1;
        }
        assert!(count > 0);
        println!("{path:?} {count} frames");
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
