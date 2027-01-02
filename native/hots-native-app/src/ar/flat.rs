//! Compatibility overlay for frames without the engine's depth pass.
use super::*;

pub(super) fn ray(p: Pose, part: Vec2) -> [f32; 3] {
    let v = p.view();
    let (s, c) = v.yaw.sin_cos();
    let (a, b) = v.pitch.sin_cos();
    let t = (p.fov * 0.5).tan();
    let x = (2.0 * part.x - 1.0) * t * p.aspect;
    let y = (1.0 - 2.0 * part.y) * t;
    [c * x - s * (b + a * y), s * x + c * (b + a * y), b * y - a]
}

pub(super) fn paint(
    ui: &egui::Ui,
    v: &View,
    units: &figure::Units,
    layer: &Layer,
    map: Option<Rect>,
) {
    let painter = ui.painter().with_clip_rect(v.shown);
    let at = |p: &Place| {
        let [mut x, mut y, h] = p.at;
        if p.unit != 0 {
            let u = units.get(&p.unit)?;
            x += u[0];
            y += u[1];
        }
        let z = v.ground.as_ref().map_or(v.pose.at[2], |g| g.at([x, y]));
        v.pixel([x, y, z + h])
    };
    for shape in &layer.shapes {
        let color = |c: [f32; 4]| {
            Color32::from_rgba_unmultiplied(
                (255. * c[0]) as u8,
                (255. * c[1]) as u8,
                (255. * c[2]) as u8,
                (255. * c[3] * shape.shown) as u8,
            )
        };
        let width = shape.width * v.whole.height()
            / (2. * v.pose.view().distance * (v.pose.fov * 0.5).tan()).max(1.);
        let stroke = Stroke::new(width.clamp(2., 16.), color(shape.color));
        let path = |points: Vec<Pos2>, closed: bool, head: bool| {
            if points.len() < 2 {
                return;
            }
            if head {
                let end = points[points.len() - 1];
                let d =
                    (end - points[points.len() - 2]).normalized() * stroke.width.mul_add(2., 10.);
                let n = Vec2::new(-d.y, d.x) * 0.46;
                painter.add(egui::Shape::convex_polygon(
                    vec![end, end - d + n, end - d - n],
                    stroke.color,
                    Stroke::NONE,
                ));
            }
            if closed {
                painter.add(egui::Shape::convex_polygon(
                    points,
                    color(shape.fill),
                    stroke,
                ));
            } else {
                painter.add(egui::Shape::line(points, stroke));
            }
        };
        let arc = |p: &Place, r: f32, start: f32, sweep: f32, sector: bool| {
            let mut pts = Vec::new();
            if sector {
                pts.extend(at(p));
            }
            for i in 0..=48 {
                let (s, c) = (start + sweep * i as f32 / 48.).sin_cos();
                let mut q = *p;
                q.at[0] += r * c;
                q.at[1] += r * s;
                pts.extend(at(&q));
            }
            path(pts, sector || sweep.abs() >= 6.28, false);
        };
        use Form::*;
        match &shape.form {
            Way { points, head } => path(points.iter().filter_map(at).collect(), false, *head > 0.),
            Area { points } => path(points.iter().filter_map(at).collect(), true, false),
            Ruler { from, to } | Line { from, to, .. } => path(
                [from, to].into_iter().filter_map(at).collect(),
                false,
                false,
            ),
            Cross { at: p, radius: r } => {
                for sign in [-1., 1.] {
                    path(
                        [-*r, *r]
                            .into_iter()
                            .filter_map(|x| {
                                let mut q = *p;
                                q.at[0] += x;
                                q.at[1] += x * sign;
                                at(&q)
                            })
                            .collect(),
                        false,
                        false,
                    );
                }
            }
            Ring {
                at,
                radius,
                from,
                sweep,
            } => arc(at, *radius, *from, *sweep, false),
            Slice {
                at,
                radius,
                toward,
                half,
            } => arc(at, *radius, toward - half, 2. * half, true),
            Wall { points, .. } if !points.is_empty() => {
                path(points.iter().filter_map(at).collect(), true, false)
            }
            Dome { at, radius, .. } | Halo { at, radius } | Wall { at, radius, .. } => {
                arc(at, *radius, 0., std::f32::consts::TAU, false)
            }
            Face { .. } => {}
        }
    }
    let pixels: Vec<_> = layer
        .words
        .iter()
        .map(|w| at(&w.place).map(|p| ((p - v.whole.min) / v.whole.size() * v.size).into()))
        .collect();
    words(ui, v, &layer.words, &pixels, map);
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
