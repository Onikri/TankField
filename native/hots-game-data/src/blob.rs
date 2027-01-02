use sha2::{Digest, Sha256};
use std::{fmt, sync::Arc};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlobId(pub [u8; 32]);

impl fmt::Debug for BlobId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct Blob {
    id: BlobId,
    bytes: Arc<[u8]>,
}

impl Blob {
    pub fn from_vec(bytes: Vec<u8>) -> Self {
        let id = BlobId(Sha256::digest(&bytes).into());
        Self {
            id,
            bytes: Arc::from(bytes),
        }
    }

    pub fn id(&self) -> BlobId {
        self.id
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn shared_bytes(&self) -> Arc<[u8]> {
        Arc::clone(&self.bytes)
    }
    pub fn len(&self) -> usize {
        self.bytes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub(crate) fn from_shared(id: BlobId, bytes: Arc<[u8]>) -> Self {
        Self { id, bytes }
    }

    /// Builds a blob whose identity comes from CASC's authored 128-bit
    /// content key. CASC has already content-addressed and verified this
    /// payload, so hashing every M3/DDS byte with SHA-256 again only adds a
    /// full CPU/memory pass during scene loading.
    pub(crate) fn from_casc_content_key(bytes: Vec<u8>, content_key: [u8; 16]) -> Self {
        let mut id = [0_u8; 32];
        id[..16].copy_from_slice(&content_key);
        // Domain-separate CASC-derived ids from ordinary SHA-256 ids while
        // retaining all 128 authored key bits in both halves.
        for (index, byte) in content_key.into_iter().enumerate() {
            id[16 + index] = byte ^ 0xa5;
        }
        Self {
            id: BlobId(id),
            bytes: Arc::from(bytes),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AssetPath(Arc<str>);

impl AssetPath {
    pub fn new(value: impl AsRef<str>) -> Result<Self, AssetPathError> {
        let normalized = value
            .as_ref()
            .trim()
            .replace('\\', "/")
            .trim_start_matches('/')
            .to_ascii_lowercase();
        if normalized.is_empty() {
            return Err(AssetPathError::Empty);
        }
        if normalized.as_bytes().contains(&0) {
            return Err(AssetPathError::InteriorNul);
        }
        if normalized.split('/').any(|part| part == "..") {
            return Err(AssetPathError::ParentTraversal);
        }
        Ok(Self(Arc::from(normalized)))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_ref()
    }
    pub fn casc_name(&self) -> String {
        self.0.replace('/', "\\")
    }
}

impl fmt::Debug for AssetPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0.as_ref())
    }
}

impl fmt::Display for AssetPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0.as_ref())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetPathError {
    Empty,
    InteriorNul,
    ParentTraversal,
}

impl fmt::Display for AssetPathError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "путь ассета пуст",
            Self::InteriorNul => "путь ассета содержит NUL",
            Self::ParentTraversal => "путь ассета содержит переход к родителю",
        })
    }
}

impl std::error::Error for AssetPathError {}

pub trait AssetStorage {
    type Error: std::error::Error + Send + Sync + 'static;
    fn open(&self, path: &AssetPath) -> Result<Blob, Self::Error>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_asset_paths() {
        let path = AssetPath::new("\\Mods\\Heroes.StormMod/BASE.StormData").unwrap();
        assert_eq!(path.as_str(), "mods/heroes.stormmod/base.stormdata");
    }

    #[test]
    fn content_address_is_stable() {
        assert_eq!(
            Blob::from_vec(vec![1, 2, 3]).id(),
            Blob::from_vec(vec![1, 2, 3]).id()
        );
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
