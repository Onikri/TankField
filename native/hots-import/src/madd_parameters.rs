//! Parameter records of compiled material graphs (`MADD`) and the shader
//! constants the game makes of them.
//!
//! The game registers one converter per parameter type in 0x1295770 (all
//! addresses are Base98785). A track moves a field of the stored record
//! (0x1297d10); the converter runs on the moved record.

use crate::{f32_at, u16_at, u32_at, ImportError};
use glam::{Mat3, Vec3};

/// `*UVSelection` (type 28, 0x12990e0): one-hot over the four UV channels.
pub(crate) fn uv_selection_constant(stored: u32) -> [f32; 4] {
    match stored {
        1 => [0.0, 1.0, 0.0, 0.0],
        2 => [0.0, 0.0, 1.0, 0.0],
        3 => [0.0, 0.0, 0.0, 1.0],
        _ => [1.0, 0.0, 0.0, 0.0],
    }
}

/// `*Control` (type 29, 0x1296580): how a layer joins the colour below it, as
/// weights of (product, sum, sum with alpha, blend by alpha).
pub(crate) fn layer_operation_constant(stored: u32) -> [f32; 4] {
    match stored {
        1 => [2.0, 0.0, 0.0, 0.0],
        2 => [0.0, 1.0, 1.0, 0.0],
        3 => [0.0, 0.0, 0.0, 1.0],
        4 | 5 => [0.0; 4],
        6 => [0.0, 1.0, 0.0, 0.0],
        _ => [1.0, 0.0, 0.0, 0.0],
    }
}

/// `EnvioTextureSize` (type 32, 0x1298e00) of the texture of the parameter
/// before it: width, height, the number of the last mip and 1.
pub fn texture_size_constant(width: u32, height: u32) -> [f32; 4] {
    [
        width as f32,
        height as f32,
        width.max(height).max(1).ilog2() as f32,
        1.0,
    ]
}

/// `*ChannelSelection` (type 23, 0x12944f0): u32 channel, f32 multiplier,
/// f32 add, f32 alpha multiplier, u8 invert, u8 clamp.
///
/// The shaders compare the constant with 2..6, so the stored channel is 0
/// RGBA, 1 RGB with alpha 1, 2 R, 3 G, 4 B, 5 A: another order than in `LAYR`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelSelection {
    channel: u32,
    multiply: f32,
    add: f32,
    pub(crate) alpha_factor: f32,
    invert: bool,
    pub(crate) clamp: bool,
}

impl ChannelSelection {
    /// What tracks move, with the number of the float in the record.
    pub(crate) const COMPONENTS: [(u8, &'static str); 3] =
        [(1, "HDRMultiplier"), (2, "HDRAdd"), (3, "AlphaMultiplier")];

    pub(crate) fn decode(payload: &[u8]) -> Result<Self, ImportError> {
        let &[invert, clamp] = payload
            .get(16..18)
            .and_then(|flags| flags.try_into().ok())
            .ok_or(ImportError::Invalid("truncated MADD channel selection"))?;
        Ok(Self {
            channel: u32_at(payload, 0)?,
            multiply: f32_at(payload, 4)?,
            add: f32_at(payload, 8)?,
            alpha_factor: f32_at(payload, 12)?,
            invert: invert != 0,
            clamp: clamp != 0,
        })
    }

    fn set(&mut self, component: u8, value: f32) {
        match component {
            1 => self.multiply = value,
            2 => self.add = value,
            3 => self.alpha_factor = value,
            _ => {}
        }
    }

    /// Multiplier and add of the colour; inversion is folded in, as in the game.
    pub(crate) fn color_scale(self) -> (f32, f32) {
        if self.invert {
            (-self.multiply, self.add + self.multiply)
        } else {
            (self.multiply, self.add)
        }
    }

    /// The sign of `w` is the clamp flag, `|w| - 1` the alpha multiplier.
    pub(crate) fn shader_constant(self) -> [f32; 4] {
        let (multiply, add) = self.color_scale();
        let w = self.alpha_factor + 1.0;
        [
            self.channel.wrapping_add(1) as i32 as f32,
            multiply,
            add,
            if self.clamp { -w } else { w },
        ]
    }

    /// The same channel as a `CHANNELSELECT_*` number of `LAYR`.
    pub(crate) fn layer_channel(self) -> Result<u8, ImportError> {
        Ok(match self.channel {
            0 => 1,
            1 => 0,
            2 => 3,
            3 => 4,
            4 => 5,
            5 => 2,
            _ => return Err(ImportError::Invalid("unknown MADD channel")),
        })
    }
}

/// `*UVTransform` (type 26, 0x1299130) and `EnvironmentMapUVWTransform`
/// (type 27, 0x1299300): seven floats, u16 frame, u8 rows, u8 columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UvTransform {
    pub(crate) offset: [f32; 2],
    pub(crate) tiling: [f32; 2],
    /// Degrees about X, Y and Z.
    pub(crate) angles: [f32; 3],
    frame: u16,
    rows: u8,
    columns: u8,
}

impl Default for UvTransform {
    fn default() -> Self {
        Self {
            offset: [0.0; 2],
            tiling: [1.0; 2],
            angles: [0.0; 3],
            frame: 0,
            rows: 0,
            columns: 0,
        }
    }
}

impl UvTransform {
    /// What tracks move, with the number of the field in the record.
    pub(crate) const COMPONENTS: [(u8, &'static str); 8] = [
        (0, "UOffset"),
        (1, "VOffset"),
        (2, "UTiling"),
        (3, "VTiling"),
        (4, "XAngle"),
        (5, "YAngle"),
        (6, "ZAngle"),
        (7, "FlipbookCurFrame"),
    ];

    pub(crate) fn decode(payload: &[u8]) -> Result<Self, ImportError> {
        let &[rows, columns] = payload
            .get(30..32)
            .and_then(|cells| cells.try_into().ok())
            .ok_or(ImportError::Invalid("truncated MADD UV transform"))?;
        let float = |index: usize| f32_at(payload, index * 4);
        Ok(Self {
            offset: [float(0)?, float(1)?],
            tiling: [float(2)?, float(3)?],
            angles: [float(4)?, float(5)?, float(6)?],
            frame: u16_at(payload, 28)?,
            rows,
            columns,
        })
    }

    fn set(&mut self, component: u8, value: f32) {
        match component {
            0 | 1 => self.offset[component as usize] = value,
            2 | 3 => self.tiling[component as usize - 2] = value,
            4..=6 => self.angles[component as usize - 4] = value,
            7 => self.frame = value as u16,
            _ => {}
        }
    }

    /// The turn (columns are the rows of the game's row-vector matrix) and
    /// the moved origin.
    fn matrix(self, origin: Vec3) -> (Mat3, Vec3) {
        let [x, y, z] = self.angles.map(f32::to_radians);
        let turn = Mat3::from_rotation_z(z) * Mat3::from_rotation_y(y) * Mat3::from_rotation_x(x);
        (turn, turn * origin)
    }

    /// The cell of the flipbook as (size, origin). A record with cells uses
    /// nothing else.
    pub(crate) fn cell(self) -> Option<([f32; 2], [f32; 2])> {
        if self.columns == 0 {
            return None;
        }
        let (columns, rows) = (f32::from(self.columns), f32::from(self.rows));
        let frame = self.frame;
        Some((
            [1.0 / columns, 1.0 / rows],
            [
                f32::from(frame % u16::from(self.columns)) / columns,
                f32::from(frame / u16::from(self.columns)) / rows,
            ],
        ))
    }

    /// Two rows for (u, v, 1) or (u, v, 0, 1): about the middle of the
    /// texture the offset is taken away, then come the turn and the tiling.
    pub fn uv_rows(self) -> [f32; 8] {
        if let Some((size, origin)) = self.cell() {
            return [
                size[0], 0.0, origin[0], origin[0], //
                0.0, size[1], origin[1], origin[1],
            ];
        }
        let (turn, moved) = self.matrix(Vec3::new(-0.5 - self.offset[0], -0.5 - self.offset[1], -0.5));
        let mut rows = [0.0; 8];
        for (lane, row) in rows.chunks_exact_mut(4).enumerate() {
            let tiling = self.tiling[lane];
            let origin = moved[lane] * tiling + 0.5;
            row.copy_from_slice(&[turn.x_axis[lane] * tiling, turn.y_axis[lane] * tiling, origin, origin]);
        }
        rows
    }

    /// Three rows for a direction in renderer space. The game multiplies
    /// (x, y, z) with them; the renderer's vectors are (x, z, -y) of those.
    pub(crate) fn environment_rows(self) -> [f32; 12] {
        let (turn, moved) = self.matrix(Vec3::new(-self.offset[0], -self.offset[1], 0.0));
        let mut rows = [0.0; 12];
        for (lane, row) in rows.chunks_exact_mut(4).enumerate() {
            let tiling = self.tiling.get(lane).copied().unwrap_or(1.0);
            let [x, y, z, w] = [turn.x_axis, turn.y_axis, turn.z_axis, moved].map(|axis| axis[lane] * tiling);
            row.copy_from_slice(&[x, z, -y, w]);
        }
        rows
    }
}

/// `FresnelParams*` (type 30, 0x1294830): u32 flags, f32 exponent, scale and
/// bias, offset, two angles in radians, mask.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fresnel {
    flags: u32,
    exponent: f32,
    scale: f32,
    bias: f32,
    offset: Vec3,
    /// About the camera's up axis.
    yaw: f32,
    /// About the camera's right axis.
    pitch: f32,
    mask: Vec3,
}

impl Fresnel {
    pub(crate) fn decode(payload: &[u8]) -> Result<Self, ImportError> {
        // Renderer vectors are (x, z, -y) of the game's.
        let vector = |at: usize| -> Result<Vec3, ImportError> {
            Ok(Vec3::new(f32_at(payload, at)?, f32_at(payload, at + 8)?, f32_at(payload, at + 4)?))
        };
        Ok(Self {
            flags: u32_at(payload, 0)?,
            exponent: f32_at(payload, 4)?,
            scale: f32_at(payload, 8)?,
            bias: f32_at(payload, 12)?,
            offset: vector(16)? * Vec3::new(1.0, 1.0, -1.0),
            yaw: f32_at(payload, 28)?,
            pitch: f32_at(payload, 32)?,
            mask: vector(36)?,
        })
    }

    /// The constant turns with the camera.
    pub fn follows_camera(self) -> bool {
        self.yaw != 0.0 || self.pitch != 0.0
    }

    /// The rows act in the space of the drawn object: with its world matrix
    /// `W` (rows are its axes) they become `Wᵀ·M·W`, the offset `offset·Wᵀ`.
    pub fn is_local(self) -> bool {
        self.flags & 0x20 != 0
    }

    /// Three rows for the view vector of renderer space, then exponent,
    /// one-sided, inverted, 0, scale and bias. `up` and `right` are the
    /// camera's axes.
    pub fn shader_constant(self, up: Vec3, right: Vec3) -> [f32; 18] {
        let mut view = Mat3::from_diagonal(self.mask);
        if self.follows_camera() {
            view = view * Mat3::from_axis_angle(right, self.pitch) * Mat3::from_axis_angle(up, self.yaw);
        }
        let flag = |bits: u32| if self.flags & bits != 0 { 1.0 } else { 0.0 };
        let mut constant = [0.0; 18];
        for (lane, row) in constant[..12].chunks_exact_mut(4).enumerate() {
            row.copy_from_slice(&view.row(lane).extend(self.offset[lane]).to_array());
        }
        constant[12..].copy_from_slice(&[self.exponent, flag(0x10), flag(0xa), 0.0, self.scale, self.bias]);
        constant
    }
}

/// A record whose fields tracks can move one by one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnimatedRecord {
    Channel(ChannelSelection),
    Uv(UvTransform),
    Environment(UvTransform),
}

impl AnimatedRecord {
    pub(crate) fn components(self) -> &'static [(u8, &'static str)] {
        match self {
            Self::Channel(_) => &ChannelSelection::COMPONENTS,
            Self::Uv(_) | Self::Environment(_) => &UvTransform::COMPONENTS,
        }
    }

    pub(crate) fn set(&mut self, component: u8, value: f32) {
        match self {
            Self::Channel(record) => record.set(component, value),
            Self::Uv(record) | Self::Environment(record) => record.set(component, value),
        }
    }

    pub(crate) fn shader_constant(self) -> Vec<f32> {
        match self {
            Self::Channel(record) => record.shader_constant().to_vec(),
            Self::Uv(record) => record.uv_rows().to_vec(),
            Self::Environment(record) => record.environment_rows().to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uv(offset: [f32; 2], tiling: [f32; 2], angles: [f32; 3], cells: (u16, u8, u8)) -> UvTransform {
        let mut payload = Vec::new();
        for value in [offset[0], offset[1], tiling[0], tiling[1], angles[0], angles[1], angles[2]] {
            payload.extend_from_slice(&value.to_le_bytes());
        }
        payload.extend_from_slice(&cells.0.to_le_bytes());
        payload.extend_from_slice(&[cells.1, cells.2]);
        UvTransform::decode(&payload).unwrap()
    }

    fn close(actual: &[f32], expected: &[f32]) {
        assert_eq!(actual.len(), expected.len());
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 2e-6, "{actual:?} != {expected:?}");
        }
    }

    /// Rows of materials in captured frames of the game.
    #[test]
    fn uv_rows_match_the_running_game() {
        close(
            &uv([0.0; 2], [4.0, 1.0], [0.0, 0.0, 180.0], (0, 0, 0)).uv_rows(),
            &[-4.0, 0.0, 2.5, 2.5, 0.0, -1.0, 1.0, 1.0],
        );
        // The offset is stretched with the texture.
        close(
            &uv([0.0, 0.15], [1.0, 4.0], [0.0; 3], (0, 0, 0)).uv_rows(),
            &[1.0, 0.0, 0.0, 0.0, 0.0, 4.0, -2.1, -2.1],
        );
    }

    #[test]
    fn uv_offset_turns_with_the_texture() {
        let rows = uv([0.25, 0.0], [2.0, 3.0], [0.0, 0.0, 90.0], (0, 0, 0)).uv_rows();
        close(&rows, &[0.0, -2.0, 1.5, 1.5, 3.0, 0.0, -1.75, -1.75]);
        // A turn about X squeezes V and brings the depth of the middle in.
        let rows = uv([0.0; 2], [1.0; 2], [90.0, 0.0, 0.0], (0, 0, 0)).uv_rows();
        close(&rows, &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn flipbook_replaces_the_transform() {
        let rows = uv([0.3, 0.4], [5.0, 6.0], [0.0, 0.0, 30.0], (7, 2, 4)).uv_rows();
        close(&rows, &[0.25, 0.0, 0.75, 0.75, 0.0, 0.5, 0.5, 0.5]);
        let rows = uv([0.3, 0.4], [5.0, 6.0], [0.0; 3], (0, 1, 1)).uv_rows();
        close(&rows, &[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn environment_rows_read_renderer_vectors() {
        // The game's captured rows are the identity; (x, z, -y) of its axes here.
        close(
            &UvTransform::default().environment_rows(),
            &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        );
        let rows = uv([0.1, 0.2], [0.5, 3.0], [0.0; 3], (0, 1, 1)).environment_rows();
        close(&rows, &[0.5, 0.0, 0.0, -0.05, 0.0, 0.0, -3.0, -0.6, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn tracks_move_the_stored_record() {
        let mut record = AnimatedRecord::Uv(uv([0.0; 2], [1.0, 2.0], [0.0; 3], (0, 0, 0)));
        record.set(1, -0.1);
        close(&record.shader_constant(), &[1.0, 0.0, 0.0, 0.0, 0.0, 2.0, -0.3, -0.3]);
        let mut payload = [0; 20];
        payload[4..8].copy_from_slice(&1.0_f32.to_le_bytes());
        payload[12..16].copy_from_slice(&1.0_f32.to_le_bytes());
        payload[16] = 1;
        let mut record = AnimatedRecord::Channel(ChannelSelection::decode(&payload).unwrap());
        record.set(1, 3.0);
        record.set(3, 0.25);
        // Inversion comes after the track.
        close(&record.shader_constant(), &[1.0, -3.0, 3.0, 1.25]);
    }

    #[test]
    fn layer_operations_match_the_game() {
        // 2 and 3 are captured, the others are branches of 0x1296580.
        assert_eq!(layer_operation_constant(2), [0.0, 1.0, 1.0, 0.0]);
        assert_eq!(layer_operation_constant(3), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(layer_operation_constant(0), [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(layer_operation_constant(1), [2.0, 0.0, 0.0, 0.0]);
        assert_eq!(layer_operation_constant(4), [0.0; 4]);
        assert_eq!(layer_operation_constant(6), [0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn texture_sizes_match_the_running_game() {
        assert_eq!(texture_size_constant(512, 512), [512.0, 512.0, 9.0, 1.0]);
        assert_eq!(texture_size_constant(128, 128), [128.0, 128.0, 7.0, 1.0]);
        // No texture (0x1298e00).
        assert_eq!(texture_size_constant(1, 1), [1.0, 1.0, 0.0, 1.0]);
    }

    fn fresnel(flags: u32, offset: [f32; 3], angles: [f32; 2], mask: [f32; 3]) -> Fresnel {
        let mut payload = flags.to_le_bytes().to_vec();
        let floats = [[2.0, 3.0, -0.5].as_slice(), &offset, &angles, &mask].concat();
        floats.iter().for_each(|value| payload.extend_from_slice(&value.to_le_bytes()));
        assert_eq!(payload.len(), 48);
        Fresnel::decode(&payload).unwrap()
    }

    #[test]
    fn fresnel_mask_and_offset_are_in_renderer_space() {
        let constant = fresnel(0x12, [0.1, 0.2, 0.3], [0.0; 2], [4.0, 5.0, 6.0]).shader_constant(Vec3::Y, Vec3::X);
        close(
            &constant,
            &[
                4.0, 0.0, 0.0, 0.1, 0.0, 6.0, 0.0, 0.3, 0.0, 0.0, 5.0, -0.2, //
                2.0, 1.0, 1.0, 0.0, 3.0, -0.5,
            ],
        );
        let sided = |flags| {
            let constant = fresnel(flags, [0.0; 3], [0.0; 2], [1.0; 3]).shader_constant(Vec3::Y, Vec3::X);
            (constant[13], constant[14])
        };
        assert_eq!([1, 2, 8, 0x11, 0x20].map(sided), [(0.0, 0.0), (0.0, 1.0), (0.0, 1.0), (1.0, 0.0), (0.0, 0.0)]);
        assert!(fresnel(0x21, [0.0; 3], [0.0; 2], [1.0; 3]).is_local());
    }

    #[test]
    fn fresnel_turns_the_view_about_the_camera() {
        let half = std::f32::consts::FRAC_PI_2;
        let record = fresnel(1, [0.0; 3], [half, 0.0], [1.0; 3]);
        assert!(record.follows_camera() && !record.is_local());
        // Yaw about up takes the view direction (-z) to the left (-x).
        let rows = record.shader_constant(Vec3::Y, Vec3::X);
        let turned = |rows: &[f32], v: Vec3| {
            Vec3::from_array(std::array::from_fn(|lane| Vec3::from_slice(&rows[lane * 4..]).dot(v)))
        };
        assert!((turned(&rows, Vec3::NEG_Z) - Vec3::NEG_X).length() < 1e-6);
        // Pitch about right takes it up, after the yaw and before the mask.
        let rows = fresnel(1, [0.0; 3], [0.0, half], [1.0, 1.0, 0.5]).shader_constant(Vec3::Y, Vec3::X);
        assert!((turned(&rows, Vec3::NEG_Z) - Vec3::Y * 0.5).length() < 1e-6);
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
