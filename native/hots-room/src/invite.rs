//! `host:port/CODE/FINGERPRINT`: where the server is, which room, and the certificate it has to show. The certificate is the server's own;
//! nobody else can answer in its place, for the invitation says which one it is.
use ring::rand::{SecureRandom, SystemRandom};

/// Without the signs that look alike.
const SIGNS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE: usize = 8;
/// So much of the certificate's SHA-256: 160 bits.
const PRINT: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invite {
    pub host: String,
    /// Empty: the server alone, to open a room there.
    pub code: String,
    pub print: String,
}
impl std::fmt::Display for Invite {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}/{}/{}", self.host, self.code, self.print)
    }
}
impl std::str::FromStr for Invite {
    type Err = &'static str;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut parts = text.trim().split('/');
        let (Some(host), Some(code), Some(print), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return Err("Приглашение скопировано не полностью") };
        let (code, print) = (code.to_ascii_uppercase(), print.to_ascii_uppercase());
        let signs = |s: &str| s.bytes().all(|b| SIGNS.contains(&b));
        let port = host.rsplit_once(':').and_then(|(name, port)| (!name.is_empty()).then(|| port.parse::<u16>().ok())?);
        if port.is_none() || !(code.is_empty() || code.len() == CODE) || print.len() != PRINT || !signs(&code) || !signs(&print) {
            return Err("Это не приглашение в комнату");
        }
        Ok(Self { host: host.to_owned(), code, print })
    }
}
pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    SystemRandom::new().fill(&mut bytes).expect("the system's random numbers");
    bytes
}
/// 40 random bits.
pub fn new_code() -> String {
    random::<CODE>().iter().map(|b| SIGNS[(b & 31) as usize] as char).collect()
}
pub fn fingerprint(certificate: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, certificate);
    let (mut out, mut bits, mut have) = (String::new(), 0u32, 0);
    for b in digest.as_ref() {
        bits = bits << 8 | u32::from(*b);
        have += 8;
        while have >= 5 && out.len() < PRINT {
            have -= 5;
            out.push(SIGNS[(bits >> have & 31) as usize] as char);
        }
    }
    out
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
