//! Tables by columns, in the open Parquet format (parquet-format 2.x, thrift compact): one row group, plain values, nothing packed. Written
//! here because no library for it is at hand offline; DuckDB, pandas and the like read it.
use std::io::Write;

pub enum Column { Int(Vec<i32>), Float(Vec<f32>), Text(Vec<String>) }
impl Column {
    fn len(&self) -> usize { match self { Self::Int(v) => v.len(), Self::Float(v) => v.len(), Self::Text(v) => v.len() } }
    fn kind(&self) -> i64 { match self { Self::Int(_) => 1, Self::Float(_) => 4, Self::Text(_) => 6 } }
    /// The least and the most.
    fn ends(&self) -> Option<(Vec<u8>, Vec<u8>)> {
        match self {
            Self::Int(v) => Some((v.iter().min()?.to_le_bytes().to_vec(), v.iter().max()?.to_le_bytes().to_vec())),
            Self::Float(v) => Some((v.iter().copied().reduce(f32::min)?.to_le_bytes().to_vec(), v.iter().copied().reduce(f32::max)?.to_le_bytes().to_vec())),
            Self::Text(v) => Some((v.iter().min()?.as_bytes().to_vec(), v.iter().max()?.as_bytes().to_vec())),
        }
    }
    fn bytes(&self) -> Vec<u8> {
        match self {
            Self::Int(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
            Self::Float(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
            Self::Text(v) => v.iter().flat_map(|x| (x.len() as u32).to_le_bytes().into_iter().chain(x.bytes()).collect::<Vec<_>>()).collect(),
        }
    }
}
/// A structure in thrift's compact form.
#[derive(Default)]
struct Thrift { out: Vec<u8>, last: Vec<i16> }
impl Thrift {
    fn varint(&mut self, mut v: u64) { while v >= 0x80 { self.out.push(v as u8 | 0x80); v >>= 7 } self.out.push(v as u8) }
    fn zigzag(&mut self, v: i64) { self.varint(((v << 1) ^ (v >> 63)) as u64) }
    fn begin(&mut self) { self.last.push(0) }
    fn end(&mut self) { self.out.push(0); self.last.pop(); }
    fn field(&mut self, id: i16, kind: u8) { let last = self.last.last_mut().unwrap(); let d = id - *last; *last = id; self.out.push((d as u8) << 4 | kind) }
    fn i32(&mut self, id: i16, v: i64) { self.field(id, 5); self.zigzag(v) }
    fn i64(&mut self, id: i16, v: i64) { self.field(id, 6); self.zigzag(v) }
    fn text(&mut self, id: i16, v: &str) { self.field(id, 8); self.string(v) }
    fn bytes(&mut self, v: &[u8]) { self.varint(v.len() as u64); self.out.extend_from_slice(v) }
    fn string(&mut self, v: &str) { self.varint(v.len() as u64); self.out.extend_from_slice(v.as_bytes()) }
    fn list(&mut self, id: i16, kind: u8, n: usize) { self.field(id, 9); if n < 15 { self.out.push((n as u8) << 4 | kind) } else { self.out.push(0xf0 | kind); self.varint(n as u64) } }
}
pub fn write(path: &std::path::Path, columns: &[(&str, Column)]) -> std::io::Result<()> {
    let rows = columns.first().map_or(0, |c| c.1.len());
    let mut out = b"PAR1".to_vec();
    let mut chunks = Vec::new();
    for (_, column) in columns {
        assert_eq!(column.len(), rows);
        let (at, data) = (out.len(), column.bytes());
        let mut t = Thrift::default();
        t.begin();
        t.i32(1, 0); // a data page
        t.i32(2, data.len() as i64);
        t.i32(3, data.len() as i64);
        t.field(5, 12);
        t.begin();
        t.i32(1, rows as i64);
        t.i32(2, 0); // plain
        t.i32(3, 3);
        t.i32(4, 3);
        t.end();
        t.end();
        out.extend_from_slice(&t.out);
        out.extend_from_slice(&data);
        chunks.push((at, out.len() - at));
    }
    let mut t = Thrift::default();
    t.begin();
    t.i32(1, 1);
    t.list(2, 12, columns.len() + 1);
    t.begin();
    t.text(4, "schema");
    t.i32(5, columns.len() as i64);
    t.end();
    for (name, column) in columns {
        t.begin();
        t.i32(1, column.kind());
        t.i32(3, 0); // always there
        t.text(4, name);
        if column.kind() == 6 { t.i32(6, 0) } // utf8
        t.end();
    }
    t.i64(3, rows as i64);
    t.list(4, 12, 1);
    t.begin();
    t.list(1, 12, columns.len());
    for ((name, column), (at, size)) in columns.iter().zip(&chunks) {
        t.begin();
        t.i64(2, *at as i64);
        t.field(3, 12);
        t.begin();
        t.i32(1, column.kind());
        t.list(2, 5, 1);
        t.zigzag(0);
        t.list(3, 8, 1);
        t.string(name);
        t.i32(4, 0); // not packed
        t.i64(5, rows as i64);
        t.i64(6, *size as i64);
        t.i64(7, *size as i64);
        t.i64(9, *at as i64);
        if let Some((least, most)) = column.ends() {
            t.field(12, 12);
            t.begin();
            t.i64(3, 0);
            t.field(5, 8);
            t.bytes(&most);
            t.field(6, 8);
            t.bytes(&least);
            t.end();
        }
        t.end();
        t.end();
    }
    t.i64(2, chunks.iter().map(|c| c.1 as i64).sum());
    t.i64(3, rows as i64);
    t.end();
    t.text(6, "replay-analytics");
    t.end();
    out.extend_from_slice(&t.out);
    out.extend_from_slice(&(t.out.len() as u32).to_le_bytes());
    out.extend_from_slice(b"PAR1");
    std::fs::File::create(path)?.write_all(&out)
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
