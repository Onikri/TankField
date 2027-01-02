use super::{data, fixed, map_xml, StartupWorldError};
use hots_game_data::Blob;
use roxmltree::Node;
use std::collections::BTreeMap;

#[derive(Clone)]
enum Shape {
    Rect([i32; 4]),
    Circle([i32; 2], i32),
    Diamond {
        center: [i32; 2],
        width: i32,
        height: i32,
    },
    Unsupported,
}

#[derive(Clone)]
pub(super) struct Region {
    shapes: Vec<(bool, Shape)>,
    /// Engine region `+0xf0` bytes: `[B, G, R, A]` from the XML `<color>`.
    color: [u8; 4],
}

fn value<'a>(node: Node<'a, '_>, field: &str) -> Result<&'a str, StartupWorldError> {
    node.children()
        .find(|child| child.has_tag_name(field))
        .and_then(|child| child.attribute("value"))
        .ok_or_else(|| data(format!("missing region {field}")))
}

fn point<const N: usize>(raw: &str) -> Result<[i32; N], StartupWorldError> {
    raw.split(',')
        .map(fixed)
        .collect::<Result<Vec<_>, _>>()?
        .try_into()
        .map_err(|_| data("region has the wrong number of coordinates"))
}

/// The map's regions by id, and their ids in file order (the order game start gives them Galaxy handles:
/// slots 3..25 of `snapshot_07` hold the 23 regions of `Regions` in file order, before the points).
pub(super) fn load(blob: &Blob, names: &mut BTreeMap<u32, String>) -> Result<(BTreeMap<u32, Region>, Vec<u32>), StartupWorldError> {
    let doc = map_xml(blob)?;
    let mut regions = BTreeMap::new();
    let mut order = Vec::new();
    for region in doc
        .root_element()
        .children()
        .filter(|node| node.has_tag_name("region"))
    {
        let id = region
            .attribute("id")
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| data("map region needs a numeric id"))?;
        let mut shapes = Vec::new();
        for node in region.children().filter(|node| node.has_tag_name("shape")) {
            let negative = node.children().any(|child| child.has_tag_name("negative"));
            let shape = match node.attribute("type") {
                Some("rect") => Shape::Rect(point(value(node, "quad")?)?),
                Some("circle") => Shape::Circle(
                    point(value(node, "center")?)?,
                    fixed(value(node, "radius")?)?,
                ),
                Some("diamond") => Shape::Diamond {
                    center: point(value(node, "center")?)?,
                    width: fixed(value(node, "width")?)?,
                    height: fixed(value(node, "height")?)?,
                },
                _ => Shape::Unsupported,
            };
            shapes.push((negative, shape));
        }
        let color = match region.children().find(|node| node.has_tag_name("color")) {
            Some(node) => {
                let raw = node.attribute("value").unwrap_or("");
                let values: Vec<u8> = raw
                    .split(',')
                    .map(|part| part.trim().parse::<u8>().map_err(|_| data(format!("region {id}: bad color {raw:?}"))))
                    .collect::<Result<_, _>>()?;
                match values.as_slice() {
                    [r, g, b, a] => [*b, *g, *r, *a],
                    _ => return Err(data(format!("region {id}: color needs RGBA"))),
                }
            }
            None => [0; 4],
        };
        if regions.insert(id, Region { shapes, color }).is_some() {
            return Err(data(format!("duplicate map region id {id}")));
        }
        if let Ok(name) = value(region, "name") {
            if !name.is_empty() {
                names.insert(id, name.to_owned());
            }
        }
        order.push(id);
    }
    Ok((regions, order))
}

// 0xa343f0 projects the two rotated half-axes onto either map axis.
fn diamond_bounds(x: i32, y: i32, width: i32, height: i32) -> [i32; 4] {
    let r = ((i64::from(width.wrapping_add(height)) * 0x5a8) >> 12) as i32;
    [x.wrapping_sub(r), y.wrapping_sub(r), x.wrapping_add(r), y.wrapping_add(r)]
}

impl Region {
    /// CRC adapter (`0xac2720`): `(negative, shape kind, four serialized u32
    /// geometry words; circle uses three)` in native order.
    pub(super) fn crc_color(&self) -> [u8; 4] {
        self.color
    }

    pub(super) fn crc_shapes(&self) -> Vec<(bool, u8, [u32; 4])> {
        self.shapes.iter().map(|&(negative, ref shape)| match *shape {
            Shape::Rect(bounds) => (negative, 0, bounds.map(|v| v as u32)),
            Shape::Circle([x, y], radius) => (negative, 1, [x as u32, y as u32, radius as u32, 0]),
            Shape::Diamond { center: [x, y], width, height } => (
                negative, 2, [x as u32, y as u32, width as u32, height as u32],
            ),
            Shape::Unsupported => (negative, 0xff, [0; 4]),
        }).collect()
    }

    pub(super) fn rect(bounds: [i32; 4]) -> Self {
        Self { shapes: vec![(false, Shape::Rect(bounds))], color: [0; 4] }
    }

    /// Rasterize a rotated Unfog rectangle into horizontal runs of whole cells.
    pub(super) fn search_rectangle(center: [i32; 2], size: [i32; 2], local: impl Fn([i32; 2]) -> [i32; 2]) -> Self {
        let mut runs = Vec::new();
        let limit = (size[0] / 2).saturating_add(size[1] / 2);
        let range = |v: i32| (v.saturating_sub(limit) >> 12).max(0)..((v.saturating_add(limit) >> 12) + 1).min(256);
        for y in range(center[1]) {
            let mut first = None;
            let xs = range(center[0]);
            let end = xs.end;
            for x in xs.chain([end]) {
                let inside = x != end && {
                    let p = local([(x << 12) + 2048 - center[0], (y << 12) + 2048 - center[1]]);
                    (0..2).all(|i| p[i].unsigned_abs() <= (size[i] / 2) as u32)
                };
                if inside {
                    first.get_or_insert(x);
                } else if let Some(start) = first.take() {
                    runs.push((false, Shape::Rect([start << 12, y << 12, x << 12, (y + 1) << 12])));
                }
            }
        }
        if runs.is_empty() { return Self::rect([0; 4]); }
        Self { shapes: runs, color: [0; 4] }
    }

    pub(super) fn circle(center: [i32; 2], radius: i32) -> Self {
        Self { shapes: vec![(false, Shape::Circle(center, radius))], color: [0; 4] }
    }

    /// The shape vector copied into 0xaebc60, before fog rasterization.
    pub(super) fn write_revealer_shapes(&self, out: &mut Vec<u8>) -> Option<()> {
        out.extend(u32::try_from(self.shapes.len()).ok()?.to_le_bytes());
        for (negative, shape) in &self.shapes {
            if *negative {
                return None;
            }
            let (kind, fields) = match *shape {
                Shape::Rect(bounds) => (0, bounds),
                Shape::Circle([x, y], radius) => (1, [x, y, radius, 0]),
                Shape::Diamond { center: [x, y], width, height } => (2, [x, y, width, height]),
                Shape::Unsupported => return None,
            };
            out.push(kind);
            for &value in &fields[..if kind == 1 { 3 } else { 4 }] {
                out.extend(value.to_le_bytes());
            }
        }
        Some(())
    }

    pub(super) fn fog_rectangles(&self) -> Result<Vec<[i32; 4]>, String> {
        self.shapes
            .iter()
            .filter(|(negative, _)| !negative)
            .map(|(_, shape)| match shape {
                Shape::Rect(bounds) => Ok(bounds.map(|value| value >> 12)),
                _ => Err("fog fill needs the original non-rectangular rasterizer".into()),
            })
            .collect()
    }

    pub(super) fn bounds(&self) -> Result<[i32; 4], String> {
        let mut result = None::<[i32; 4]>;
        for (_, shape) in self.shapes.iter().filter(|(negative, _)| !negative) {
            let [left, bottom, right, top] = match *shape {
                Shape::Rect(bounds) => bounds,
                Shape::Circle([x, y], radius) => [x - radius, y - radius, x + radius, y + radius],
                Shape::Diamond {
                    center: [x, y],
                    width,
                    height,
                } => diamond_bounds(x, y, width, height),
                Shape::Unsupported => {
                    return Err("region geometry needs the engine shape implementation".into())
                }
            };
            result = Some(match result {
                Some([l, b, r, t]) => [l.min(left), b.min(bottom), r.max(right), t.max(top)],
                None => [left, bottom, right, top],
            });
        }
        Ok(result.unwrap_or_default())
    }

    /// `0xac3500`: the union of the positive shapes' bounds (`0xac3540(region, out, 1)`, each shape's vt+0x50),
    /// or of the negative ones when there is no positive shape; `None` for a region without shapes.
    pub(super) fn search_bounds(&self) -> Result<Option<[i32; 4]>, String> {
        for negative in [false, true] {
            let mut result = None::<[i32; 4]>;
            for (_, shape) in self.shapes.iter().filter(|(n, _)| *n == negative) {
                let [left, bottom, right, top] = match *shape {
                    Shape::Rect(bounds) => bounds,
                    Shape::Circle([x, y], radius) => [x - radius, y - radius, x + radius, y + radius],
                    Shape::Diamond { center: [x, y], width, height } => {
                        diamond_bounds(x, y, width, height)
                    }
                    Shape::Unsupported => {
                        return Err("region geometry needs the engine shape implementation".into())
                    }
                };
                result = Some(match result {
                    Some([l, b, r, t]) => [l.min(left), b.min(bottom), r.max(right), t.max(top)],
                    None => [left, bottom, right, top],
                });
            }
            if result.is_some() {
                return Ok(result);
            }
        }
        Ok(None)
    }

    /// Centers inside any positive shape and outside all negative shapes (0xac4730).
    pub(super) fn contains(&self, [x, y]: [i32; 2]) -> Result<bool, String> {
        let mut positive = false;
        for (negative, shape) in &self.shapes {
            let inside = match shape {
                Shape::Rect([left, bottom, right, top]) => {
                    (*left..=*right).contains(&x) && (*bottom..=*top).contains(&y)
                }
                Shape::Circle([cx, cy], radius) => {
                    // 0xa33560 truncates each product before adding.
                    let square = |v| ((i64::from(v) * i64::from(v)) >> 12) as i32;
                    square(x.wrapping_sub(*cx)).wrapping_add(square(y.wrapping_sub(*cy))) <= square(*radius)
                }
                Shape::Diamond {
                    center: [cx, cy],
                    width,
                    height,
                } => {
                    // 0xa335a0: rotate into the local rectangle before rounding.
                    let dx = x.wrapping_sub(*cx);
                    let dy = y.wrapping_sub(*cy);
                    let project = |v| (i64::from(v) * 0xb50) >> 12;
                    let w = i64::from(*width) >> 1;
                    let h = i64::from(*height) >> 1;
                    (-w..=w).contains(&project(dy.wrapping_add(dx)))
                        && (-h..=h).contains(&project(dy.wrapping_sub(dx)))
                }
                Shape::Unsupported => {
                    return Err("region geometry needs the engine shape implementation".into())
                }
            };
            if inside && *negative {
                return Ok(false);
            }
            positive |= inside;
        }
        Ok(positive)
    }
}

pub(super) fn circle_contains([x, y]: [i32; 2], [cx, cy]: [i32; 2], radius: i32) -> bool {
    let xx = i128::from(x) - i128::from(cx);
    let yy = i128::from(y) - i128::from(cy);
    xx * xx + yy * yy <= i128::from(radius) * i128::from(radius)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_rectangle_raster_rotates_and_clips_at_map_edge() {
        let r = Region::search_rectangle([2048, 2048], [3 * 4096, 4096], |[x, y]| [y, -x]);
        assert_eq!(r.fog_rectangles().unwrap(), vec![[0, 0, 1, 1], [0, 1, 1, 2]]);
        assert!(!r.contains([6144, 2048]).unwrap());
        assert!(r.contains([2048, 6144]).unwrap());
    }

    #[test]
    fn rotated_rectangle_projects_both_axes() {
        let region = Region { shapes: vec![(false, Shape::Diamond {
            center: [0, 0], width: 8 * 4096, height: 2 * 4096,
        })], color: [0; 4] };
        assert_eq!(region.bounds().unwrap(), [-14480, -14480, 14480, 14480]);
        assert_eq!(region.search_bounds().unwrap(), Some(region.bounds().unwrap()));
        assert!(region.contains([8192, 8192]).unwrap());
        assert!(!region.contains([8192, -8192]).unwrap());
        assert!(!region.contains([12288, 12288]).unwrap());
    }

    #[test]
    fn circle_truncates_each_fixed_point_square() {
        let region = Region::circle([0, 0], 4096);
        assert!(region.contains([4096, 63]).unwrap());
        assert!(!region.contains([4096, 64]).unwrap());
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
