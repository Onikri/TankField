//! Read-only, on-demand UI textures from the installed game's virtual filesystem.
//! Only decoded RAM/GPU images are cached; no game payload is exported to disk.
use eframe::egui;
use std::{
    collections::{HashMap, HashSet},
    sync::mpsc::{self, Receiver, SyncSender, TrySendError},
};

type ImageResult = (String, Result<egui::ColorImage, String>);

#[derive(Default)]
pub(crate) struct RuntimeUiAssets {
    requests: Option<SyncSender<String>>,
    results: Option<Receiver<ImageResult>>,
    pending: HashSet<String>,
    textures: HashMap<String, egui::TextureHandle>,
    failures: HashMap<String, String>,
    /// The pictures somebody wants the pixels of, by `PIXELS` and the path.
    images: HashMap<String, egui::ColorImage>,
}
/// Before a path: its pixels are wanted, no texture.
const PIXELS: &str = "pixels:";

fn asset_key(path: &str) -> String {
    path.replace('\\', "/").to_ascii_lowercase()
}

fn read_image(
    storage: &hots_game_data::CascAssetStorage,
    path: &str,
) -> Result<egui::ColorImage, String> {
    let blob = storage
        .open_virtual(path)
        .map_err(|error| error.to_string())?;
    let image = hots_formats::dds::decode_rgba8(&blob).map_err(|error| error.to_string())?;
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width as usize, image.height as usize],
        &image.rgba8,
    ))
}

pub(crate) const HUD_TEXTURES: &[(&str, &str)] = &[
    (
        "ability-normal",
        "Assets/Textures/hud_btn_bg_ability_normal.dds",
    ),
    (
        "ability-hover",
        "Assets/Textures/hud_btn_bg_ability_hover.dds",
    ),
    (
        "ability-disabled",
        "Assets/Textures/hud_btn_bg_ability_disabled.dds",
    ),
    ("cast-fill", "Assets/Textures/hud_bar_cast.dds"),
    (
        "cast-background",
        "Assets/Textures/hud_bar_castchannel_bg.dds",
    ),
    // Retail console (bottom HUD): hex portrait, vitals, art bar, talents.
    ("portrait-frame", "Assets/Textures/hud_bg_portraitframe.dds"),
    (
        "portrait-frame-hover",
        "Assets/Textures/hud_bg_portraitframe_hover.dds",
    ),
    ("bar-health", "Assets/Textures/hud_bar_health_straight.dds"),
    ("bar-mana", "Assets/Textures/hud_bar_mana_straight.dds"),
    (
        "bar-resource",
        "Assets/Textures/hud_bar_health_generic_straight.dds",
    ),
    ("bar-xp", "Assets/Textures/hud_bar_experience.dds"),
    ("artbar-fill", "Assets/Textures/hud_bg_artbarmiddlefill.dds"),
    ("artbar-bottom", "Assets/Textures/hud_artbar_bottom.dds"),
    ("talents-normal", "Assets/Textures/hud_btn_talents_normal.dds"),
    ("talents-hover", "Assets/Textures/hud_btn_talents_hover.dds"),
    ("ability-locked", "Assets/Textures/hud_btn_bg_ability_locked.dds"),
    (
        "talent-available",
        "Assets/Textures/storm_ui_ingame_leader_talent_available.dds",
    ),
    (
        "talent-chosen",
        "Assets/Textures/storm_ui_ingame_leader_talent_available_ult.dds",
    ),
    (
        "talent-unavailable",
        "Assets/Textures/storm_ui_ingame_leader_talent_unavailable.dds",
    ),
    ("talent-bg", "Assets/Textures/storm_ui_ingame_leader_talent_bg.dds"),
];

/// Retail party-frame banner (top-bar hero art) for a catalog hero.
/// Candidates follow the retail naming: CHero id first, then the unit name.
pub(crate) fn party_frame_candidates(hero_id: &str, unit_type: &str) -> [String; 3] {
    let unit = unit_type.strip_prefix("Hero").unwrap_or(unit_type);
    let special = match hero_id.to_ascii_lowercase().as_str() {
        "lostvikings" => "lostvikings_olaf".to_owned(),
        other => other.to_owned(),
    };
    [
        format!("Assets/Textures/storm_ui_ingame_partyframe_{special}.dds"),
        format!(
            "Assets/Textures/storm_ui_ingame_partyframe_{}.dds",
            unit.to_ascii_lowercase()
        ),
        format!(
            "Assets/Textures/storm_ui_ingame_partyframe_{}.dds",
            hero_id.to_ascii_lowercase()
        ),
    ]
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiTextureAudit {
    path: String,
    consumers: Vec<String>,
    size: Option<[usize; 2]>,
    error: Option<String>,
}

pub(crate) fn audit(
    storage: &hots_game_data::CascAssetStorage,
    mut paths: std::collections::BTreeMap<String, Vec<String>>,
) -> Vec<UiTextureAudit> {
    for (key, path) in HUD_TEXTURES {
        paths
            .entry((*path).into())
            .or_default()
            .push(format!("HUD:{key}"));
    }
    paths
        .into_iter()
        .map(|(path, consumers)| {
            let result = read_image(storage, &path);
            UiTextureAudit {
                path,
                consumers,
                size: result.as_ref().ok().map(|image| image.size),
                error: result.err(),
            }
        })
        .collect()
}

impl RuntimeUiAssets {
    fn start(&mut self, context: &egui::Context) {
        if self.requests.is_some() {
            return;
        }
        let (requests, work) = mpsc::sync_channel::<String>(32);
        let (output, results) = mpsc::channel();
        let repaint = context.clone();
        std::thread::spawn(move || {
            // Open CASC on the worker: neither discovery nor decompression may
            // block input handling or hero/ability switching on the UI thread.
            let storage = open_ui_storage().map(|(_, build, storage)| {
                eprintln!("[UI-ASSETS] read-only runtime build={build}");
                storage
            });
            while let Ok(path) = work.recv() {
                let image = match &storage {
                    Ok(storage) => read_image(storage, path.strip_prefix(PIXELS).unwrap_or(&path)),
                    Err(error) => Err(error.clone()),
                };
                if output.send((path, image)).is_err() {
                    break;
                }
                repaint.request_repaint();
            }
        });
        self.requests = Some(requests);
        self.results = Some(results);
    }

    fn receive(&mut self, context: &egui::Context) {
        let Some(results) = &self.results else { return };
        while let Ok((path, result)) = results.try_recv() {
            self.pending.remove(&path);
            match result {
                Ok(image) if path.starts_with(PIXELS) => {
                    self.images.insert(path, image);
                }
                Ok(image) => {
                    let texture = context.load_texture(
                        format!("retail-ui:{path}"),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.textures.insert(path, texture);
                }
                Err(error) => {
                    eprintln!("[UI-ASSETS] unavailable path={path} reason={error}");
                    self.failures.insert(path, error);
                }
            }
        }
    }

    pub(crate) fn texture(
        &mut self,
        context: &egui::Context,
        path: &str,
    ) -> Option<egui::TextureId> {
        self.receive(context);
        let path = asset_key(path);
        if let Some(texture) = self.textures.get(&path) {
            return Some(texture.id());
        }
        self.ask(context, path);
        None
    }
    /// The picture itself, given away once.
    pub(crate) fn pixels(&mut self, context: &egui::Context, path: &str) -> Option<egui::ColorImage> {
        self.receive(context);
        let path = format!("{PIXELS}{}", asset_key(path));
        let image = self.images.remove(&path);
        if image.is_none() {
            self.ask(context, path);
        }
        image
    }
    fn ask(&mut self, context: &egui::Context, path: String) {
        if !self.pending.contains(&path) && !self.failures.contains_key(&path) {
            self.start(context);
            let Some(requests) = &self.requests else { return };
            match requests.try_send(path.clone()) {
                Ok(()) => {
                    self.pending.insert(path);
                }
                // Retry on the next frame without marking an unqueued request pending.
                Err(TrySendError::Full(_)) => context.request_repaint(),
                Err(TrySendError::Disconnected(_)) => {
                    self.failures
                        .insert(path, "UI asset worker disconnected".into());
                }
            }
        }
    }

    /// The same picture, to be kept by who asks.
    pub(crate) fn handle(&mut self, context: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        self.texture(context, path)?;
        self.textures.get(&asset_key(path)).cloned()
    }

    pub(crate) fn failure(&self, path: &str) -> Option<&str> {
        self.failures.get(&asset_key(path)).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_keys_preserve_directory_identity() {
        assert_eq!(
            asset_key("Assets\\Textures\\Icon.DDS"),
            "assets/textures/icon.dds"
        );
        assert_ne!(asset_key("mod_a/icon.dds"), asset_key("mod_b/icon.dds"));
    }

    #[test]
    fn full_queue_is_retried_without_losing_or_duplicating_a_request() {
        let context = egui::Context::default();
        let (requests, work) = mpsc::sync_channel(1);
        let mut assets = RuntimeUiAssets {
            requests: Some(requests),
            ..Default::default()
        };
        assets.texture(&context, "first.dds");
        assets.texture(&context, "second.dds");
        assert!(!assets.pending.contains("second.dds"));
        assert_eq!(work.try_recv().unwrap(), "first.dds");
        assets.texture(&context, "second.dds");
        assert_eq!(work.try_recv().unwrap(), "second.dds");
        assets.texture(&context, "second.dds");
        assert!(work.try_recv().is_err());
        drop(work);
        assets.texture(&context, "disconnected.dds");
        assert!(assets.failure("disconnected.dds").is_some());
    }

    #[test]
    fn completed_and_failed_requests_do_not_get_requeued() {
        let context = egui::Context::default();
        let (requests, work) = mpsc::sync_channel(1);
        let (output, results) = mpsc::channel();
        let mut assets = RuntimeUiAssets {
            requests: Some(requests),
            results: Some(results),
            ..Default::default()
        };
        assert!(assets
            .texture(&context, "Assets/Textures/Test.dds")
            .is_none());
        assert_eq!(work.try_recv().unwrap(), "assets/textures/test.dds");
        assert!(assets
            .texture(&context, "Assets\\Textures\\TEST.dds")
            .is_none());
        assert!(work.try_recv().is_err());
        output
            .send((
                "assets/textures/test.dds".into(),
                Ok(egui::ColorImage::from_rgba_unmultiplied(
                    [1, 1],
                    &[255, 128, 0, 128],
                )),
            ))
            .unwrap();
        assert!(assets
            .texture(&context, "Assets/Textures/Test.dds")
            .is_some());
        assert!(assets.texture(&context, "missing.dds").is_none());
        assert_eq!(work.try_recv().unwrap(), "missing.dds");
        output
            .send(("missing.dds".into(), Err("not installed".into())))
            .unwrap();
        assert!(assets.texture(&context, "missing.dds").is_none());
        assert_eq!(assets.failure("missing.dds"), Some("not installed"));
        assert!(work.try_recv().is_err());
    }
}

use hots_game_data::CascAssetStorage;
#[cfg(windows)]
pub(crate) fn open_ui_storage() -> Result<(std::path::PathBuf, String, CascAssetStorage), String> {
    let install = hots_game_data::discover_installation().map_err(|error| error.to_string())?;
    let cache_root = crate::casc_cache_root();
    let casc = CascAssetStorage::open(install.root(), &install.build().build_key, cache_root)
        .map_err(|error| error.to_string())?;
    Ok((
        install.root().to_path_buf(),
        install.build().build_key.clone(),
        casc,
    ))
}

#[cfg(not(windows))]
pub(crate) fn open_ui_storage() -> Result<(std::path::PathBuf, String, CascAssetStorage), String> {
    #[cfg(target_os = "android")]
    let casc = {
        let app = crate::android_app().ok_or("Android application context is unavailable")?;
        CascAssetStorage::from_android_assets(&app.asset_manager())
            .map_err(|error| error.to_string())?
    };
    #[cfg(not(target_os = "android"))]
    let casc = CascAssetStorage::from_pack(crate::embedded_assets::android_asset_pack_bytes())
        .map_err(|error| error.to_string())?;
    let build_key = casc.catalog().build_key().to_owned();
    Ok((crate::portable_state_root(), build_key, casc))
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
