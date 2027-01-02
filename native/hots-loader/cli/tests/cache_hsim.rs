use bootstrap_replay::cache::{decode_ai_trees, encode_ai_trees, Pack};
use bootstrap_replay::hsim::{
    parse_frame, parse_header, HsimWriter, DEFAULT_VARIANT, END_MAGIC, HSIM_HEADER_SIZE,
    UNIT_RECORD_SIZE,
};
use hots_game_data::Blob;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;

#[test]
fn pack_roundtrip_preserves_entries() {
    let mut pack = Pack::new();
    pack.insert("a/b", vec![1, 2, 3]);
    pack.insert("zero", Vec::new());
    pack.insert_str("text", "hello");
    let bytes = pack.encode();
    let decoded = Pack::decode(&bytes).expect("decode pack");
    assert_eq!(decoded.entries.get("a/b"), Some(&vec![1, 2, 3]));
    assert_eq!(decoded.entries.get("zero"), Some(&Vec::new()));
    assert_eq!(decoded.entries.get("text"), Some(&b"hello".to_vec()));
    assert_eq!(decoded.entries.len(), 3);
    let mut broken = bytes.clone();
    broken.pop();
    assert!(Pack::decode(&broken).is_err(), "truncated pack must fail");
}

#[test]
fn ai_tree_pack_roundtrip() {
    let mut trees = BTreeMap::new();
    trees.insert("core.aitree".to_owned(), Blob::from_vec(vec![9, 8, 7, 6]));
    trees.insert("hero.aitree".to_owned(), Blob::from_vec(vec![1, 2]));
    let bytes = encode_ai_trees(&trees);
    let decoded = decode_ai_trees(&bytes).expect("decode trees");
    assert_eq!(decoded.len(), 2);
    assert_eq!(decoded["core.aitree"].bytes(), &[9, 8, 7, 6]);
    assert_eq!(decoded["hero.aitree"].bytes(), &[1, 2]);
    assert!(decode_ai_trees(&bytes[..2]).is_err());
}

#[test]
fn hsim_writer_layout_and_fend() {
    let mut writer = HsimWriter::new(Vec::new(), DEFAULT_VARIANT).unwrap();
    let units = vec![0x11u8; UNIT_RECORD_SIZE * 2];
    writer.push_frame(0, 0xffff_ffff, 0, &[]).unwrap();
    writer.push_loop(1, 0x030b_00e9, 1, &units).unwrap();
    writer.push_frame(256, 0xdead_beef, 0, &units[..UNIT_RECORD_SIZE])
        .unwrap();
    writer.set_end_reason(1);
    writer.finish().unwrap();
    let bytes = writer.into_inner();
    assert_eq!(&bytes[..8], b"HSIM1\0\0\0");
    let (version, record_size, variant) = parse_header(&bytes).unwrap();
    assert_eq!((version, record_size, variant), (1, 64, DEFAULT_VARIANT));
    let (frame0, next) = parse_frame(&bytes, HSIM_HEADER_SIZE).unwrap().unwrap();
    assert_eq!((frame0.time, frame0.checksum, frame0.flags), (0, 0xffff_ffff, 0));
    assert_eq!(frame0.unit_count(), 0);
    let (frame1, next2) = parse_frame(&bytes, next).unwrap().unwrap();
    assert_eq!(frame1.time, 256);
    assert_eq!(frame1.checksum, 0x030b_00e9);
    assert_eq!(frame1.flags, 1);
    assert_eq!(frame1.loop_index(), 1);
    assert_eq!(frame1.unit_count(), 2);
    assert_eq!(frame1.units, units);
    let (frame2, next3) = parse_frame(&bytes, next2).unwrap().unwrap();
    assert_eq!(frame2.unit_count(), 1);
    let tail = &bytes[next3..];
    assert_eq!(tail.len(), 12);
    assert_eq!(
        u32::from_le_bytes(tail[0..4].try_into().unwrap()),
        END_MAGIC
    );
    assert_eq!(u32::from_le_bytes(tail[4..8].try_into().unwrap()), 256);
    assert_eq!(u32::from_le_bytes(tail[8..12].try_into().unwrap()), 1);
    assert!(parse_frame(&bytes[..next2 + 20 + UNIT_RECORD_SIZE - 10], next2).is_err());
}

#[test]
fn hsim_writer_matches_real_ref_prefix_when_available() {
    let repo = hots_bootstrap::repo_root();
    let reference = repo.join(".codex-local/port/refs/23.hsim");
    if !reference.is_file() {
        eprintln!("skipping: {} is missing", reference.display());
        return;
    }
    let mut file = File::open(&reference).unwrap();
    let mut head = [0u8; HSIM_HEADER_SIZE];
    file.read_exact(&mut head).unwrap();
    let (version, record_size, variant) = parse_header(&head).unwrap();
    assert_eq!((version, record_size), (1, 64));
    let mut frame_head = [0u8; 20];
    file.read_exact(&mut frame_head).unwrap();
    let time = u32::from_le_bytes(frame_head[4..8].try_into().unwrap());
    let checksum = u32::from_le_bytes(frame_head[8..12].try_into().unwrap());
    let flags = u32::from_le_bytes(frame_head[12..16].try_into().unwrap());
    let count = u32::from_le_bytes(frame_head[16..20].try_into().unwrap()) as usize;
    let mut units = vec![0u8; count * UNIT_RECORD_SIZE];
    file.read_exact(&mut units).unwrap();
    let mut expected = head.to_vec();
    expected.extend_from_slice(&frame_head);
    expected.extend_from_slice(&units);

    let mut writer = HsimWriter::new(Vec::new(), variant).unwrap();
    writer.push_frame(time, checksum, flags, &units).unwrap();
    let written = writer.into_inner();
    assert_eq!(written, expected, "header + first frame must be byte-identical");
    let _ = PathBuf::from(&reference);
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
