use std::{
    collections::HashMap,
    fmt, fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CascKey([u8; 16]);

impl CascKey {
    pub const ZERO: Self = Self([0; 16]);

    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }
}

impl CascKey {
    pub fn from_hex(value: &str) -> Result<Self, ConfigError> {
        let value = value.trim();
        if value.len() != 32 {
            return Err(ConfigError::InvalidKey(value.to_owned()));
        }
        let mut bytes = [0_u8; 16];
        for (index, chunk) in value.as_bytes().chunks_exact(2).enumerate() {
            let text = std::str::from_utf8(chunk)
                .map_err(|_| ConfigError::InvalidKey(value.to_owned()))?;
            bytes[index] = u8::from_str_radix(text, 16)
                .map_err(|_| ConfigError::InvalidKey(value.to_owned()))?;
        }
        Ok(Self(bytes))
    }

    pub fn bytes(&self) -> &[u8; 16] {
        &self.0
    }

    pub fn prefix9(&self) -> [u8; 9] {
        self.0[..9].try_into().expect("nine-byte key prefix")
    }
}

impl fmt::Display for CascKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentLocation {
    pub content_key: CascKey,
    pub encoding_key: CascKey,
}

#[derive(Debug, Clone)]
pub struct BuildConfig {
    path: PathBuf,
    values: HashMap<String, Vec<String>>,
    pub root_key: CascKey,
    pub encoding: ContentLocation,
}

impl BuildConfig {
    pub fn read(game_root: impl AsRef<Path>, build_key: &str) -> Result<Self, ConfigError> {
        let path = config_path(game_root.as_ref(), build_key)?;
        let text = fs::read_to_string(&path).map_err(ConfigError::Io)?;
        let values = parse_values(&text);
        let root_key = parse_key(&values, "root", 0)?;
        let encoding = ContentLocation {
            content_key: parse_key(&values, "encoding", 0)?,
            encoding_key: parse_key(&values, "encoding", 1)?,
        };
        Ok(Self {
            path,
            values,
            root_key,
            encoding,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn values(&self, name: &str) -> Option<&[String]> {
        self.values.get(name).map(Vec::as_slice)
    }
}

fn config_path(game_root: &Path, key: &str) -> Result<PathBuf, ConfigError> {
    let normalized = key.trim().to_ascii_lowercase();
    if normalized.len() != 32 || !normalized.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(ConfigError::InvalidKey(key.to_owned()));
    }
    Ok(game_root
        .join("HeroesData")
        .join("config")
        .join(&normalized[..2])
        .join(&normalized[2..4])
        .join(normalized))
}

fn parse_values(text: &str) -> HashMap<String, Vec<String>> {
    text.lines()
        .filter_map(|line| {
            let line = line.split('#').next()?.trim();
            if line.is_empty() {
                return None;
            }
            let (name, value) = line.split_once('=')?;
            Some((
                name.trim().to_owned(),
                value.split_whitespace().map(str::to_owned).collect(),
            ))
        })
        .collect()
}

fn parse_key(
    values: &HashMap<String, Vec<String>>,
    name: &'static str,
    index: usize,
) -> Result<CascKey, ConfigError> {
    let value = values
        .get(name)
        .and_then(|values| values.get(index))
        .ok_or(ConfigError::MissingValue { name, index })?;
    CascKey::from_hex(value)
}

#[derive(Debug)]
pub enum ConfigError {
    Io(io::Error),
    InvalidKey(String),
    MissingValue { name: &'static str, index: usize },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "не удалось прочитать CASC config: {error}"),
            Self::InvalidKey(key) => write!(formatter, "некорректный CASC-ключ {key}"),
            Self::MissingValue { name, index } => {
                write!(formatter, "в build config отсутствует {name}[{index}]")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_casc_key_without_reordering_bytes() {
        let key = CascKey::from_hex("853c68e307b1a1ca388f9fb168da2389").unwrap();
        assert_eq!(&key.bytes()[..4], &[0x85, 0x3c, 0x68, 0xe3]);
        assert_eq!(key.to_string(), "853c68e307b1a1ca388f9fb168da2389");
    }

    #[test]
    fn parses_build_config_values() {
        let values = parse_values(
            "# Build Configuration\nroot = 71a5d7b370c6265f52cfd240a16c0003\n\
             encoding = 55c674d0f209dfda3eab06e63fab6227 853c68e307b1a1ca388f9fb168da2389\n",
        );
        assert_eq!(values["encoding"].len(), 2);
        assert_eq!(parse_key(&values, "root", 0).unwrap().bytes()[0], 0x71);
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
