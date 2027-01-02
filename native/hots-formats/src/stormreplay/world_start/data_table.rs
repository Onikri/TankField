//! [wave 12, 2026-12-09] The Galaxy DataTable as Base98785 keeps it: a hash table of entries keyed by the interned
//! key string (`0xbf7e00` table, buckets at `+8`), whose bucket order decides the order `0x9f98b0` releases the
//! values in when the table is destroyed (thread record `+0x130`, generic event `+0x28`).

use std::collections::BTreeMap;

/// One entry (`0xbf7d60`): the value type (`+0x14`) and value (`+0x18`); `+0x10` (a Galaxy reference held) follows
/// from the kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub kind: &'static str,
    pub value: u32,
}

#[derive(Default)]
pub(super) struct DataTable {
    /// Each bucket's keys in iteration order (`0x9f98b0` and `0xbf7e60` walk a bucket from the node after the one
    /// the bucket points at).
    buckets: Vec<Vec<String>>,
    entries: BTreeMap<String, Entry>,
}

/// `0x2d2f90` -> `0x2d1270` with the seed `0x18273645` (`0x1ff6b90`): the hash `0x2d3c30` keeps at `+0x10` of the
/// interned key string. It is lookup3's `hashlittle` with `a = b = c = seed + length`, read little-endian.
pub(super) fn key_hash(text: &[u8]) -> u32 {
    let word = |at: usize| {
        let mut bytes = [0u8; 4];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = text.get(at + index).copied().unwrap_or(0);
        }
        u32::from_le_bytes(bytes)
    };
    let mut rest = text.len();
    let start = 0x1827_3645u32.wrapping_add(rest as u32);
    let (mut a, mut b, mut c) = (start, start, start);
    let mut at = 0;
    while rest > 12 {
        a = a.wrapping_add(word(at));
        b = b.wrapping_add(word(at + 4));
        c = c.wrapping_add(word(at + 8));
        a = a.wrapping_sub(c) ^ c.rotate_left(4);
        c = c.wrapping_add(b);
        b = b.wrapping_sub(a) ^ a.rotate_left(6);
        a = a.wrapping_add(c);
        c = c.wrapping_sub(b) ^ b.rotate_left(8);
        b = b.wrapping_add(a);
        a = a.wrapping_sub(c) ^ c.rotate_left(16);
        c = c.wrapping_add(b);
        b = b.wrapping_sub(a) ^ a.rotate_left(19);
        a = a.wrapping_add(c);
        c = c.wrapping_sub(b) ^ b.rotate_left(4);
        b = b.wrapping_add(a);
        rest -= 12;
        at += 12;
    }
    if rest == 0 {
        return c;
    }
    // The tail adds only the bytes left (the words above read zero past the end).
    let tail = &text[at..];
    let tail_word = |offset: usize| {
        let mut bytes = [0u8; 4];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = tail.get(offset + index).copied().unwrap_or(0);
        }
        u32::from_le_bytes(bytes)
    };
    a = a.wrapping_add(tail_word(0));
    b = b.wrapping_add(tail_word(4));
    c = c.wrapping_add(tail_word(8));
    c = (c ^ b).wrapping_sub(b.rotate_left(14));
    a = (a ^ c).wrapping_sub(c.rotate_left(11));
    b = (b ^ a).wrapping_sub(a.rotate_left(25));
    c = (c ^ b).wrapping_sub(b.rotate_left(16));
    a = (a ^ c).wrapping_sub(c.rotate_left(4));
    b = (b ^ a).wrapping_sub(a.rotate_left(14));
    (c ^ b).wrapping_sub(b.rotate_left(24))
}

impl DataTable {
    pub fn get(&self, key: &str) -> Option<Entry> {
        self.entries.get(key).copied()
    }

    pub fn bucket_count(&self) -> usize {
        self.buckets.len()
    }

    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    /// `0xbf8e30`: a present key keeps its node (type and value replaced); a new one is linked by `0xbf8590`.
    /// Returns the entry replaced.
    pub fn set(&mut self, key: &str, entry: Entry) -> Option<Entry> {
        if let Some(old) = self.entries.get_mut(key) {
            return Some(std::mem::replace(old, entry));
        }
        self.link(key.to_owned());
        self.entries.insert(key.to_owned(), entry);
        None
    }

    /// `0xbf8590`: 16 buckets at the first node (`0xbf86b0`); bucket `hash & (count - 1)`. When that bucket's chain
    /// is longer than `bsr(count) + 4` and the count below `0x1000`, `0xbf83a0` doubles the buckets first. The node
    /// goes to the front of its bucket's chain.
    fn link(&mut self, key: String) {
        if self.buckets.is_empty() {
            self.buckets = vec![Vec::new(); 16];
        }
        let hash = key_hash(key.as_bytes());
        let count = self.buckets.len();
        let chain = self.buckets[hash as usize & (count - 1)].len();
        if count < 0x1000 && chain > (count.ilog2() as usize + 1) + 3 {
            self.rehash(count * 2);
        }
        let count = self.buckets.len();
        self.buckets[hash as usize & (count - 1)].insert(0, key);
    }

    /// `0xbf83a0`: every chain spliced into one list in bucket order, reversed, then taken from its end and linked
    /// at the front of its new bucket, so each new bucket keeps the old relative order.
    fn rehash(&mut self, count: usize) {
        let old = std::mem::replace(&mut self.buckets, vec![Vec::new(); count]);
        for key in old.into_iter().flatten() {
            let bucket = key_hash(key.as_bytes()) as usize & (count - 1);
            self.buckets[bucket].push(key);
        }
    }

    /// The entries in bucket order (`0x9f98b0`, `0xbf7e60`).
    pub fn ordered(&self) -> impl Iterator<Item = (&str, Entry)> + '_ {
        self.buckets
            .iter()
            .flatten()
            .map(|key| (key.as_str(), self.entries[key]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hashes read from snapshot_07: the interned strings' `+0x10` for handles 18560..18562.
    #[test]
    fn key_hash_matches_the_engine() {
        assert_eq!(key_hash(b"BossDuelLanerHeaven"), 0x3922_c482);
        assert_eq!(key_hash(b"BossDuelLanerHell"), 0xb2c5_125f);
        assert_eq!(key_hash(b"Generic Instance"), 0x0bd8_17f4);
    }

    #[test]
    fn new_keys_go_to_the_front_of_their_bucket() {
        let mut table = DataTable::default();
        let entry = |value| Entry { kind: "int", value };
        // Keys of one bucket come back newest first; buckets in index order.
        let keys = ["a", "b", "c", "d", "e", "f"];
        for (value, key) in keys.iter().enumerate() {
            table.set(key, entry(value as u32));
        }
        let mut expected: Vec<(usize, usize, &str)> = keys
            .iter()
            .enumerate()
            .map(|(order, key)| ((key_hash(key.as_bytes()) & 15) as usize, usize::MAX - order, *key))
            .collect();
        expected.sort();
        let order: Vec<&str> = table.ordered().map(|(key, _)| key).collect();
        assert_eq!(order, expected.iter().map(|entry| entry.2).collect::<Vec<_>>());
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
