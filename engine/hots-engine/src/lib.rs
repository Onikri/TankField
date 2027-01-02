pub mod rt;
pub mod helpers;
pub mod auto;
pub mod check;
pub mod host;
pub mod ported;
pub mod raw;
/// Every port, one per RVA: the raw ports listed in raw/prefer.txt, then those written by hand, then the converted ones,
/// then the rest of the ones made from machine code.
pub fn ports() -> impl Iterator<Item = &'static rt::Port> {
    let mut met = std::collections::HashSet::new();
    let prefer: std::collections::HashSet<u32> = include_str!("raw/prefer.txt").split_whitespace().filter_map(|x| u32::from_str_radix(x, 16).ok()).collect();
    let first = raw::PORTS.iter().copied().filter(move |p| prefer.contains(&p.rva));
    first.chain(ported::PORTS.iter().chain(auto::PORTS).chain(raw::PORTS).copied()).filter(move |p| met.insert(p.rva))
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
