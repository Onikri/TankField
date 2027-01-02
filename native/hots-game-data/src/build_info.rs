use std::{collections::HashMap, fmt, fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildInfo {
    pub branch: String,
    pub version: String,
    pub build_key: String,
    pub cdn_key: String,
    pub product: String,
}

impl BuildInfo {
    pub fn read(path: impl AsRef<Path>) -> Result<Self, BuildInfoError> {
        let text = fs::read_to_string(path).map_err(BuildInfoError::Io)?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, BuildInfoError> {
        let mut lines = text.lines().filter(|line| !line.trim().is_empty());
        let header = lines.next().ok_or(BuildInfoError::MissingHeader)?;
        let columns: Vec<&str> = header
            .split('|')
            .map(|entry| entry.split('!').next().unwrap_or(entry).trim())
            .collect();

        let values = lines
            .map(|line| line.split('|').collect::<Vec<_>>())
            .find(|values| field(&columns, values, "Active") == Some("1"))
            .ok_or(BuildInfoError::MissingActiveBuild)?;

        let fields: HashMap<&str, &str> = columns
            .iter()
            .copied()
            .zip(values.iter().copied())
            .collect();

        let required = |name: &'static str| {
            fields
                .get(name)
                .copied()
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .ok_or(BuildInfoError::MissingField(name))
        };

        Ok(Self {
            branch: required("Branch")?,
            version: required("Version")?,
            build_key: required("Build Key")?,
            cdn_key: required("CDN Key")?,
            product: fields.get("Product").copied().unwrap_or("hero").to_owned(),
        })
    }

    pub fn build_number(&self) -> Option<u32> {
        self.version.rsplit('.').next()?.parse().ok()
    }
}

fn field<'a>(columns: &[&str], values: &'a [&str], name: &str) -> Option<&'a str> {
    let index = columns.iter().position(|column| *column == name)?;
    values.get(index).copied()
}

#[derive(Debug)]
pub enum BuildInfoError {
    Io(io::Error),
    MissingHeader,
    MissingActiveBuild,
    MissingField(&'static str),
}

impl fmt::Display for BuildInfoError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "не удалось прочитать .build.info: {error}"),
            Self::MissingHeader => formatter.write_str("в .build.info отсутствует заголовок"),
            Self::MissingActiveBuild => formatter.write_str("в .build.info нет активного билда"),
            Self::MissingField(field) => {
                write!(formatter, "в .build.info отсутствует поле {field}")
            }
        }
    }
}

impl std::error::Error for BuildInfoError {}

impl From<io::Error> for BuildInfoError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_active_hots_build() {
        let text =
            "Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|CDN Key!HEX:16|Version!STRING:0\n\
                    eu|1|build|cdn|2.55.17.97650\n";
        let info = BuildInfo::parse(text).expect("active row should parse");
        assert_eq!(info.branch, "eu");
        assert_eq!(info.version, "2.55.17.97650");
        assert_eq!(info.build_number(), Some(97650));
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
