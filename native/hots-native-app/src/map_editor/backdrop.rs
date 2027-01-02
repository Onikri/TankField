//! A picture over the ground: a plan drawn elsewhere, to build after it. It is in the map's folder and never in the match.
use super::land::Eye;
use super::Editor;
use crate::animations::dialog;
use crate::egui::{self, epaint::Mesh, Color32, ColorImage, Painter, Pos2, RichText, TextureHandle, TextureOptions};
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{At, Backdrop, Fixed};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

const LARGEST: u32 = 2048;

#[derive(Default)]
pub(super) struct Under {
    chosen: Option<Receiver<Vec<PathBuf>>>,
    /// Which file it is of, and nothing when it could not be read.
    shown: Option<(PathBuf, Option<TextureHandle>)>,
    pub is_open: bool,
}
fn read(path: &Path) -> Result<image::RgbaImage, String> {
    let picture = image::open(path).map_err(|why| why.to_string())?;
    let picture = if picture.width().max(picture.height()) > LARGEST { picture.thumbnail(LARGEST, LARGEST) } else { picture };
    Ok(picture.to_rgba8())
}
impl Editor {
    pub(super) fn go_on_with_the_backdrop(&mut self, context: &egui::Context) {
        if let Some(path) = super::passing::come(&mut self.backdrop.chosen) {
            if let Err(why) = self.lay_under(&path) {
                self.say(format!("Не удалось взять картинку: {why}"));
            }
        }
        let path = self.project.backdrop.as_ref().zip(self.folder.as_ref()).map(|(under, folder)| folder.join(&under.file));
        if self.backdrop.shown.as_ref().map(|shown| &shown.0) != path.as_ref() {
            self.backdrop.shown = path.map(|path| {
                let picture = read(&path).ok().map(|picture| {
                    let size = [picture.width() as usize, picture.height() as usize];
                    context.load_texture("map backdrop", ColorImage::from_rgba_unmultiplied(size, picture.as_raw()), TextureOptions::LINEAR)
                });
                (path, picture)
            });
        }
    }
    pub(super) fn lay_under(&mut self, path: &Path) -> Result<(), String> {
        let picture = read(path)?;
        // the map gets its folder with the first writing
        self.touched();
        self.write_now();
        let folder = self.folder.clone().ok_or("у карты ещё нет папки")?;
        let ending = path.extension().map_or_else(|| "png".to_owned(), |ending| ending.to_string_lossy().to_lowercase());
        // another name for another picture, so that it is read anew
        let file = (1..).map(|k| format!("backdrop{k}.{ending}")).find(|name| !folder.join(name).exists()).expect("numbers do not end");
        std::fs::copy(path, folder.join(&file)).map_err(|why| why.to_string())?;
        let was = self.project.backdrop.take();
        if let Some(was) = was.as_ref().map(|was| folder.join(&was.file)) {
            let _ = std::fs::remove_file(was);
        }
        // as wide or as high as the map
        let [left, bottom, right, top] = self.project.own.as_ref().map_or([0.0, 0.0, 128.0, 128.0], |own| own.square().map(f64::from));
        let scale = ((right - left) / f64::from(picture.width())).min((top - bottom) / f64::from(picture.height()));
        let size = [picture.width(), picture.height()].map(|k| Fixed::of(f64::from(k) * scale));
        self.project.backdrop = Some(Backdrop { file, at: self.project.middle, size, strength: was.map_or(50, |was| was.strength) });
        self.backdrop.is_open = true;
        self.touched();
        Ok(())
    }
    pub(super) fn paint_the_backdrop(&self, painter: &Painter, eye: &Eye, is_free: &dyn Fn(Pos2) -> bool) {
        let (Some(under), Some((_, Some(picture)))) = (&self.project.backdrop, &self.backdrop.shown) else { return };
        let ([x, y], [wide, high]) = (under.at.real(), under.size.map(|k| k.real().max(1.0)));
        let (left, bottom) = (x - wide / 2.0, y - high / 2.0);
        // so many pieces that it lies on the ground as it goes
        let parts = [wide, high].map(|k| ((k / 2.0).ceil() as usize).clamp(1, 128));
        let clip = painter.clip_rect().expand(60.0);
        let corners: Vec<Option<Pos2>> = (0..=parts[1]).flat_map(|j| (0..=parts[0]).map(move |i| [i, j])).map(|[i, j]| {
            let at = [left + wide * i as f64 / parts[0] as f64, bottom + high * j as f64 / parts[1] as f64].map(|k| k as f32);
            eye.at([at[0], at[1], self.draft(at)? + 0.05]).filter(|at| clip.contains(*at) && is_free(*at))
        }).collect();
        let mut mesh = Mesh::with_texture(picture.id());
        let color = Color32::from_white_alpha((f32::from(under.strength.min(100)) * 2.55) as u8);
        for j in 0..parts[1] {
            for i in 0..parts[0] {
                let of = [[i, j], [i + 1, j], [i + 1, j + 1], [i, j + 1]];
                let Some(all) = of.iter().map(|[i, j]| corners[j * (parts[0] + 1) + i]).collect::<Option<Vec<Pos2>>>() else { continue };
                let first = mesh.vertices.len() as u32;
                for ([i, j], pos) in of.into_iter().zip(all) {
                    mesh.vertices.push(egui::epaint::Vertex { pos, uv: egui::pos2(i as f32 / parts[0] as f32, 1.0 - j as f32 / parts[1] as f32), color });
                }
                mesh.add_triangle(first, first + 1, first + 2);
                mesh.add_triangle(first, first + 2, first + 3);
            }
        }
        painter.add(mesh);
    }
    pub(super) fn backdrop_window(&mut self, context: &egui::Context, p: &Palette) {
        let mut is_open = self.backdrop.is_open;
        if !is_open {
            return;
        }
        kit::window(icons::IMAGE, "Картинка-подложка", "map backdrop window").open(&mut is_open).resizable(false).show(context, |ui| {
            // the sliders take all there is
            ui.set_width(330.0);
            ui.label(RichText::new("План или рисунок лежит поверх земли, пока вы правите карту. В игре его нет.").color(p.text_secondary));
            if let Some(mut under) = self.project.backdrop.clone() {
                let was = under.clone();
                if matches!(&self.backdrop.shown, Some((_, None))) {
                    ui.label(RichText::new("Файла картинки нет в папке карты").color(p.warning));
                }
                let ([mut x, mut y], [mut wide, high]) = (under.at.real(), under.size.map(Fixed::real));
                let mut strength = f64::from(under.strength);
                use super::relief_panel::slider;
                slider(ui, p, "Видно, %", &mut strength, 5.0..=100.0, 0);
                slider(ui, p, "Ширина, кл", &mut wide, 4.0..=300.0, 1);
                slider(ui, p, "Слева", &mut x, 0.0..=256.0, 1);
                slider(ui, p, "Снизу", &mut y, 0.0..=256.0, 1);
                let share = high / was.size[0].real().max(0.1);
                (under.at, under.strength) = (At::of(x, y), strength.round() as u8);
                if (wide - was.size[0].real()).abs() > 1e-3 {
                    under.size = [Fixed::of(wide), Fixed::of(wide * share)];
                }
                if under != was {
                    self.project.backdrop = Some(under);
                    self.touched();
                }
            }
            ui.horizontal(|ui| {
                let has = self.project.backdrop.is_some();
                if kit::button(ui, Some(icons::IMAGE), if has { "Другая…" } else { "Выбрать…" }, !has).on_hover_text("Файл PNG, JPG или WebP").clicked() {
                    self.backdrop.chosen = Some(dialog::choose("Картинка под карту", "Картинки", "*.png;*.jpg;*.jpeg;*.webp"));
                }
                if has && kit::button(ui, Some(icons::TRASH), "Убрать", false).on_hover_text("Убрать картинку с карты").clicked() {
                    if let (Some(under), Some(folder)) = (self.project.backdrop.take(), &self.folder) {
                        let _ = std::fs::remove_file(folder.join(under.file));
                    }
                    self.touched();
                }
            });
        });
        self.backdrop.is_open = is_open;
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
