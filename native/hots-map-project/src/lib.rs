//! A map as the editor keeps it. The truth is here, the engine only shows it: what a match breaks is whole again from this model.
//! Plan: docs/handover/map-editor-plan.md. Everything is a whole number of 1/4096, the engine's own fineness (galaxy `fixed`), so that an edit
//! and its way back, a thing and its mirrored one, meet to the last digit.
mod area;
mod camp;
pub mod check;
pub mod role;
mod duty;
pub mod cliffs;
mod file;
mod fresh;
mod grain;
mod history;
pub mod joints;
mod kinds;
mod lines;
mod own;
mod paint;
mod pick;
mod place;
mod prefab;
mod project;
pub mod ramps;
mod relief;
pub mod rules;
mod scatter;
pub mod scene;
mod sculpt;
mod template;
mod stand;
pub mod swatch;
pub mod story;
mod town;
mod view;

pub use cliffs::{Cliffs, Ledge};
pub use area::{Area, Form, Growth, Herd, Houses, Maze, Order, Plan, Rail, Remade, Rise, Tint, Walls, Wet, Zone, MOST_GROWN};
pub use camp::{Camp, CampKind, Guard, MOST_CAMPS, MOST_GUARDS};
pub use scene::{Backdrop, Group, Picture, Sound, Waves, LONGEST_PICTURE, MOST_PICTURES};
pub use story::Shot;
pub use town::{Town, MOST_TOWNS};
pub use role::{Machine, Role};
pub use rules::{Rule, Who};
pub use duty::{Duty, Habit, LONGEST_WAY, MOST_OF_IT};
pub use file::{Trouble, VERSION};
pub use history::{Change, History, Step, KEPT};
pub use kinds::{Kind, Kinds};
pub use lines::{Bend, Cast, Caster, Course, Ground, Line, Pool};
pub use own::{Own, LARGEST, MOST_LANES, SMALLEST, Pack, PACKS, pack_of};
pub use fresh::{fresh, landscape, Wanted, SIZES};
pub use view::{minimap, view, View};
pub use template::{again as as_another, area as area_of, Family, Sort as AreaSort, FAMILIES};
pub use grain::{Grain, GrainForm, Mix, Stain, Stuff, MIXES, MOST_STAINS};
pub use paint::{parts, Alike, Coat, Dye, Dyes, Paint, Pencil, Sets, Shape, Swap, Trace, BLOCK, POINTS, SIDE, WHOLE};
pub use pick::{same, Clip};
pub use place::{Angle, At, Fixed, Grid, Symmetry, FULL, ONE};
pub use prefab::{OwnArea, Prefab};
pub use project::{other_side, Day, Decor, Hero, Id, Pair, Project, Thing, What};
pub use ramps::Ramp;
pub use relief::{Below, Brush, Does, Pass, Patch, Relief, Stroke, HIGHEST, LOWEST, PARTS};
pub use swatch::{Spin, Swatch, Takes};
pub use sculpt::{layers_of, Bed, Layer, Make, Rolling, Sculpt, Weather, ANY};
pub use scatter::{strew, Chance, Seed, Strew};
pub use stand::{wishes, Stand, Wish};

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
