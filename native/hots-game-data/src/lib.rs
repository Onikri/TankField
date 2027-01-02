//! Direct, zero-extraction access to an installed Heroes of the Storm build.
//!
//! This crate deliberately does not create an unpacked mirror of the game. It
//! discovers a local installation, validates its active build and exposes the
//! CASC archive segments as bounded `Read + Seek` streams. Logical CASC path
//! resolution is layered on top of this source without changing that policy.

mod blob;
mod blte;
mod build_info;
#[cfg(windows)]
mod casclib;
#[cfg(windows)]
mod catalog;
mod config;
mod direct;
mod discovery;
mod encoding;
mod index;
pub mod map_cache;
mod mndx;
mod mod_dependencies;
pub mod older;
#[cfg(not(windows))]
mod packed_catalog;
mod resolver;
mod storage;
pub mod stormmap;

pub use blob::{AssetPath, AssetPathError, AssetStorage, Blob, BlobId};
pub use blte::{BlteError, BlteReader};
pub use build_info::{BuildInfo, BuildInfoError};
#[cfg(windows)]
pub use casclib::{CascFileRecord, CascLibError, LogicalCascFile, LogicalCascStorage};
#[cfg(windows)]
pub use catalog::{
    casc_io_metrics, reset_casc_io_metrics, AssetCatalog, CascAssetStorage, CascIoMetrics,
    CatalogEntry, CatalogError,
};
pub use config::{BuildConfig, CascKey, ConfigError, ContentLocation};
pub use direct::{DirectCascError, DirectCascStorage, EncodedReader};
pub use discovery::{candidate_installations, discover_installation, DiscoveryError};
pub use encoding::{EncodingEntry, EncodingError, EncodingTable};
pub use index::{IndexError, IndexedFile, LocalIndex};
pub use mndx::{MndxError, MndxHeader};
pub use mod_dependencies::{included_mods, map_mod_order, ModOrderError, BASE_MODS};
#[cfg(not(windows))]
pub use packed_catalog::{
    casc_io_metrics, reset_casc_io_metrics, AssetCatalog, CascAssetStorage, CascIoMetrics,
    CatalogEntry, CatalogError,
};
pub use resolver::{AssetResolver, ResolvedAsset, ResolverError};
pub use storage::{ArchiveSegment, GameStorage, SegmentSlice, StorageError};
pub use stormmap::{locate_stormmap, locate_stormmap_slug, StormMapError, StormMapStorage};

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct GameInstall {
    root: PathBuf,
    build: BuildInfo,
}

impl GameInstall {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DiscoveryError> {
        let root = path.as_ref().to_path_buf();
        discovery::validate_installation(&root)?;
        let build = BuildInfo::read(root.join(".build.info"))?;
        Ok(Self { root, build })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn build(&self) -> &BuildInfo {
        &self.build
    }

    pub fn open_storage(&self) -> Result<GameStorage, StorageError> {
        GameStorage::open(&self.root)
    }

    pub fn open_build_config(&self) -> Result<BuildConfig, ConfigError> {
        BuildConfig::read(&self.root, &self.build.build_key)
    }

    pub fn open_local_index(&self) -> Result<LocalIndex, IndexError> {
        LocalIndex::read(&self.root)
    }

    pub fn open_casc(&self) -> Result<DirectCascStorage, DirectCascError> {
        DirectCascStorage::open(&self.root, &self.build.build_key)
    }

    pub fn open_asset_resolver(&self) -> Result<AssetResolver, ResolverError> {
        AssetResolver::open(&self.root, &self.build.build_key)
    }

    #[cfg(windows)]
    pub fn open_logical_storage(&self) -> Result<LogicalCascStorage, CascLibError> {
        LogicalCascStorage::open(&self.root)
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
