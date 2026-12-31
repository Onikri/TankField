//! What other pages take from this one: a match to be gone through, a report to be opened, a hero's round picture.
use super::{report, Faces};
use crate::egui::{self, Color32, Pos2, Vec2};
use crate::replay_session::ReplayEntry;
use crate::{hero_catalog, NativeApp};
use std::collections::HashMap;
use std::path::Path;

/// The match goes behind the others that wait; the name its report will have.
pub fn ask(app: &mut NativeApp, path: &Path) -> Result<String, String> {
    let schema = crate::replay_passport::schema()?;
    let header = crate::replay_passport::header(path, &schema)?;
    if !crate::replay_passport::plays(header.build) {
        return Err(format!("Реплей записан в версии {}, а движка этой версии здесь нет", header.build));
    }
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    app.analysis.ask(&ReplayEntry { path: path.to_string_lossy().into_owned(), name: name.clone(), build: header.build, loops: header.game_loops, playable: true, computed: false, card: None });
    Ok(name)
}
/// `card`: who played, for the replay itself may not be here.
pub fn open(app: &mut NativeApp, name: &str, path: &Path, card: &hots_replay_card::Card) -> Result<(), String> {
    let mut open = report::Open::read(name, path)?;
    super::nicks_into(&mut open.report.players, card);
    app.analysis.open = Some(open);
    Ok(())
}
type Face = (Option<(egui::TextureId, Vec2)>, String);
/// The heroes' pictures by their units.
#[derive(Default)]
pub struct Heads(HashMap<String, Face>);
impl Heads {
    pub fn look(&mut self, context: &egui::Context, app: &mut NativeApp, unit: Option<&str>, hero: &str) {
        let key = unit.unwrap_or(hero);
        if self.0.get(key).is_some_and(|face| face.0.is_some()) {
            return;
        }
        let index = unit.map_or(0, hero_catalog::index_by_unit_type);
        let mut picture = app.hero_portraits.get(index).cloned().flatten();
        if let (None, Some(unit)) = (&picture, unit) {
            let key = unit.strip_prefix("Hero").unwrap_or(unit).to_lowercase();
            picture = app.runtime_ui_assets.handle(context, &format!("Assets/Textures/storm_ui_glues_draft_portrait_{key}.dds"));
        }
        self.0.insert(key.to_owned(), (picture.map(|picture| (picture.id(), picture.size_vec2())), hero.chars().take(1).collect()));
    }
    pub fn round(&self, painter: &egui::Painter, unit: Option<&str>, hero: &str, at: Pos2, radius: f32, ring: Color32) {
        let mut faces = Faces::default();
        faces.0[0] = self.0.get(unit.unwrap_or(hero)).cloned().unwrap_or_else(|| (None, hero.chars().take(1).collect()));
        faces.round(painter, 0, at, radius, ring);
    }
}
