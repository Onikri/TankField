//! Writes an MPQ archive as the game's own are laid out (format 3: header of 208 bytes with MD5 sums, hash table and block table, every member
//! one compressed unit, `(attributes)` with CRC32 and MD5, `(listfile)`): checked against a `.StormReplay` and a `.stormmap` of build 98785.
//! The two tables of format 3 that are not needed for a lookup (HET, BET) are left out; their places in the header are 0.
use flate2::{write::ZlibEncoder, Compression, Crc};
use std::io::Write;

const HEADER: usize = 208;
const EXISTS: u32 = 0x8000_0000;
const SINGLE_UNIT: u32 = 0x0100_0000;
const COMPRESSED: u32 = 0x200;
/// The header names it, and behind each member's stored bytes stands the MD5 of every so many of them; without these the engine does not open
/// a member.
const RAW_CHUNK: usize = 0x4000;

pub struct Member {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// `front` is what stands before the archive (a replay's user header with its padding), empty for a map.
pub fn archive(front: &[u8], members: &[Member]) -> Vec<u8> {
    let list: String = members.iter().map(|m| format!("{}\r\n", m.name)).collect();
    let count = members.len() + 2;
    let mut attributes = [100u32.to_le_bytes(), 5u32.to_le_bytes()].concat(); // version, CRC32 | MD5
    let named: Vec<(&str, &[u8])> = members
        .iter()
        .map(|m| (m.name.as_str(), m.bytes.as_slice()))
        .chain([("(listfile)", list.as_bytes())])
        .collect();
    for (_, bytes) in &named {
        let mut crc = Crc::new();
        crc.update(bytes);
        attributes.extend(if bytes.is_empty() { 0 } else { crc.sum() }.to_le_bytes());
    }
    attributes.extend([0; 4]); // of (attributes) itself nothing is said
    for (_, bytes) in &named {
        attributes.extend(if bytes.is_empty() { [0; 16] } else { md5(bytes) });
    }
    attributes.extend([0; 16]);

    let mut out = vec![0; HEADER];
    let mut blocks = Vec::new();
    let table = &*Box::leak(Box::new(crypt_table()));
    let slots = (count * 4 / 3 + 1).next_power_of_two();
    let mut hashes = vec![[u32::MAX; 4]; slots];
    for (name, bytes) in named.into_iter().chain([("(attributes)", attributes.as_slice())]) {
        let index = (blocks.len() / 4) as u32;
        let mut at = hash(table, name, 0) as usize & (slots - 1);
        while hashes[at][3] != u32::MAX {
            at = (at + 1) & (slots - 1);
        }
        hashes[at] = [hash(table, name, 1), hash(table, name, 2), 0, index];
        if bytes.is_empty() {
            blocks.extend([0, 0, 0, EXISTS | COMPRESSED]);
            continue;
        }
        let mut zlib = ZlibEncoder::new(vec![2u8], Compression::best()); // 2: zlib
        zlib.write_all(bytes).expect("written to memory");
        let packed = zlib.finish().expect("written to memory");
        let stored = if packed.len() < bytes.len() { &packed[..] } else { bytes }; // as long as the member itself: not compressed
        blocks.extend([out.len() as u32, stored.len() as u32, bytes.len() as u32, EXISTS | SINGLE_UNIT | COMPRESSED]);
        out.extend(stored);
        for chunk in stored.chunks(RAW_CHUNK) {
            out.extend(md5(chunk));
        }
    }
    let words = |w: Vec<u32>| w.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<u8>>();
    let hashes = words(encrypt(table, hashes.concat(), hash(table, "(hash table)", 3)));
    let blocks = words(encrypt(table, blocks, hash(table, "(block table)", 3)));
    let hashes_at = out.len();
    out.extend(&hashes);
    let blocks_at = out.len();
    out.extend(&blocks);

    let size = out.len();
    let mut header = Vec::with_capacity(HEADER);
    header.extend(b"MPQ\x1a");
    header.extend((HEADER as u32).to_le_bytes());
    header.extend((size as u32).to_le_bytes());
    header.extend(3u16.to_le_bytes()); // format
    header.extend(5u16.to_le_bytes()); // sectors of 512 << 5
    for v in [hashes_at, blocks_at, slots, count] {
        header.extend((v as u32).to_le_bytes());
    }
    header.extend([0; 12]); // high parts of the places
    for v in [size, 0, 0, hashes.len(), blocks.len(), 0, 0, 0] {
        header.extend((v as u64).to_le_bytes()); // the archive, BET, HET; then the stored tables' sizes
    }
    header.extend((RAW_CHUNK as u32).to_le_bytes());
    header.extend(md5(&blocks));
    header.extend(md5(&hashes));
    header.extend([0; 48]); // the tables there are none of
    let sum = md5(&header);
    header.extend(sum);
    out[..HEADER].copy_from_slice(&header);
    [front, &out].concat()
}

fn crypt_table() -> [u32; 0x500] {
    let mut table = [0; 0x500];
    let mut seed = 0x0010_0001u32;
    let mut next = || {
        seed = (seed * 125 + 3) % 0x002A_AAAB;
        seed & 0xffff
    };
    for i in 0..0x100 {
        for k in 0..5 {
            let high = next() << 16;
            table[i + k * 0x100] = high | next();
        }
    }
    table
}

/// Kind 0: the place in the hash table, 1 and 2: the two names kept there, 3: a key.
fn hash(table: &[u32; 0x500], name: &str, kind: u32) -> u32 {
    let (mut one, mut two) = (0x7FED_7FEDu32, 0xEEEE_EEEEu32);
    for c in name.bytes() {
        let c = if c == b'/' { b'\\' } else { c.to_ascii_uppercase() } as u32;
        one = table[(kind * 0x100 + c) as usize] ^ one.wrapping_add(two);
        two = c.wrapping_add(one).wrapping_add(two).wrapping_add(two << 5).wrapping_add(3);
    }
    one
}

fn encrypt(table: &[u32; 0x500], mut words: Vec<u32>, mut key: u32) -> Vec<u32> {
    let mut seed = 0xEEEE_EEEEu32;
    for word in &mut words {
        seed = seed.wrapping_add(table[0x400 + (key & 0xff) as usize]);
        let plain = *word;
        *word = plain ^ key.wrapping_add(seed);
        key = (!key << 21).wrapping_add(0x1111_1111) | key >> 11;
        seed = plain.wrapping_add(seed).wrapping_add(seed << 5).wrapping_add(3);
    }
    words
}

/// RFC 1321.
pub fn md5(input: &[u8]) -> [u8; 16] {
    const TURNS: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let mut state = [0x6745_2301u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    let mut data = input.to_vec();
    data.push(0x80);
    data.resize((data.len() + 8).next_multiple_of(64) - 8, 0);
    data.extend((input.len() as u64 * 8).to_le_bytes());
    for chunk in data.chunks_exact(64) {
        let word = |i: usize| u32::from_le_bytes(chunk[i * 4..i * 4 + 4].try_into().expect("four bytes"));
        let [mut a, mut b, mut c, mut d] = state;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => (b & c | !b & d, i),
                1 => (d & b | !d & c, (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), 7 * i % 16),
            };
            let constant = (((i + 1) as f64).sin().abs() * 4_294_967_296.0) as u32;
            let sum = a.wrapping_add(f).wrapping_add(constant).wrapping_add(word(g));
            (a, d, c) = (d, c, b);
            b = b.wrapping_add(sum.rotate_left(TURNS[i / 16][i % 4]));
        }
        for (s, v) in state.iter_mut().zip([a, b, c, d]) {
            *s = s.wrapping_add(v);
        }
    }
    let mut out = [0; 16];
    for (o, s) in out.chunks_exact_mut(4).zip(state) {
        o.copy_from_slice(&s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use hots_game_data::StormMapStorage;

    #[test]
    fn sums() {
        let hex = |b: [u8; 16]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        assert_eq!(hex(md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(md5(b"12345678901234567890123456789012345678901234567890123456789012345678901234567890")), "57edf4a22be3c955ac49da2e2107b67a");
    }

    #[test]
    fn written_members_are_read_again() {
        let members: Vec<Member> = [("replay.details", vec![7u8; 5000]), ("base.stormdata\\GameData.xml", (0..200u8).collect()), ("empty", Vec::new())]
            .into_iter()
            .map(|(name, bytes)| Member { name: name.into(), bytes })
            .collect();
        let read = StormMapStorage::from_bytes("written", archive(&[], &members)).unwrap();
        for m in &members {
            assert_eq!(read.read_member(&m.name).unwrap().bytes(), &m.bytes[..], "{}", m.name);
        }
        assert!(read.read_member("(listfile)").unwrap().bytes().starts_with(b"replay.details\r\n"));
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
