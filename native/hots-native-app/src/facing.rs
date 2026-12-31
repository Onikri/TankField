//! Bones that turn to the camera (section BBSC of a model). Before a model is drawn the engine turns them one after the
//! other (`0x12af4e0` > `0x12d4420`) and moves what hangs on them along. Everything here is in the engine's axes, z up.
use glam::{Mat3, Mat4, Quat, Vec3};
use hots_import::clips::FacingBone;

/// Too little of a direction to turn by (`0x2649fa0`), compared with squares of lengths.
const LITTLE: f32 = 1e-4;
/// No direction at all (`0x2643300`), compared with every part of it.
const NOTHING: f32 = 2.384_185_8e-7;
/// Axes shorter than this say nothing about how a bone stands (`0x2649f98`), compared with squares of lengths.
const FLAT: f32 = 1.192_092_9e-7;

/// The camera of a picture: where it is and its axes (+0x180, +0x150, +0x160 and +0x170 of the engine's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub position: Vec3,
    pub right: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
}

impl Eye {
    /// Out of the renderer's camera, whose y is up: a row of the projected view is an axis of the camera, stretched.
    pub fn of(view_projection: Mat4, position: Vec3) -> Self {
        let rows = view_projection.transpose();
        let turned = |v: Vec3| Vec3::new(v.x, -v.z, v.y);
        let axis = |row: usize| turned(rows.col(row).truncate().normalize_or_zero());
        Self { position: turned(position), right: axis(0), forward: axis(2), up: axis(1) }
    }

    pub fn words(&self) -> impl Iterator<Item = u32> {
        [self.position, self.right, self.forward, self.up].into_iter().flat_map(|axis| axis.to_array()).map(f32::to_bits)
    }
}

fn unit(v: Vec3) -> Vec3 {
    let length = v.length();
    if length > 0.0 { v / length } else { v }
}

/// How something stands in the world, whatever its size (`0x11c0dd0`).
pub fn rotation_of(stands: Mat4) -> Quat {
    let (x, y) = (stands.x_axis.truncate(), stands.y_axis.truncate());
    if x.length_squared() <= FLAT || y.length_squared() <= FLAT {
        return Quat::IDENTITY;
    }
    let (x, y) = (x.normalize(), y.normalize());
    let z = x.cross(y);
    if z.length_squared() <= FLAT {
        return Quat::IDENTITY;
    }
    Quat::from_mat3(&Mat3::from_cols(x, y, z.normalize()))
}

/// How a bone stands in the world once it has turned to the camera (`0x12d4420`); `None` when it is left as it stands.
/// `stands`: the bone before that. `own`: its own rotation by the clips. `on_bone`: whether it hangs on another bone.
pub fn turned(facing: &FacingBone, eye: &Eye, stands: Mat4, own: Quat, on_bone: bool) -> Option<Quat> {
    let along = if facing.from_eye { unit(stands.w_axis.truncate() - eye.position) } else { eye.forward };
    if along.abs().max_element() < NOTHING {
        return None;
    }
    let axes = match facing.kind {
        // round an axis of the world, which stays; seen right along it the camera's own axis tells where to turn
        0 => {
            let y = unit(if along.y * along.y + along.z * along.z >= LITTLE { Vec3::new(0.0, along.y, along.z) } else { eye.right });
            [Vec3::X, y, unit(Vec3::new(0.0, -y.z, y.y))]
        }
        1 => {
            let x = unit(if along.z * along.z + along.x * along.x >= LITTLE { Vec3::new(along.x, 0.0, along.z) } else { eye.up });
            [x, Vec3::Y, unit(Vec3::new(-x.z, 0.0, x.x))]
        }
        2 => {
            let y = unit(if along.y * along.y + along.x * along.x >= LITTLE { Vec3::new(along.x, along.y, 0.0) } else { eye.up });
            [unit(Vec3::new(y.y, -y.x, 0.0)), y, Vec3::Z]
        }
        // round an axis of the bone
        3 | 5 => {
            let axis = unit(if facing.kind == 3 { stands.x_axis } else { stands.y_axis }.truncate());
            let across = axis.cross(along);
            if across.length_squared() < LITTLE {
                return None;
            }
            let across = unit(across);
            let third = axis.cross(across);
            if facing.kind == 3 { [axis, across, third] } else { [across, third, axis] }
        }
        4 => return None,
        // all of it: y away from the camera, z as near to the camera's up as can be
        6 => {
            let right = along.cross(eye.up);
            if right.length_squared() < LITTLE {
                [Vec3::X, Vec3::Y, Vec3::Z]
            } else {
                let right = unit(right);
                [right, along, unit(right.cross(along))]
            }
        }
        _ => [Vec3::X, Vec3::Y, Vec3::Z],
    };
    if axes.iter().any(|axis| (axis.length_squared() - 1.0).abs() >= 0.001) {
        return None;
    }
    let mut stands = Quat::from_mat3(&Mat3::from_cols(axes[0], axes[1], axes[2]));
    if !on_bone {
        stands *= own;
    }
    match facing.kind {
        0..=2 => stands *= facing.turns[0],
        6 if on_bone => stands *= facing.turns[1],
        _ => {}
    }
    Some(stands)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tree of the game's own picture: a memory snapshot of a match has the camera and the bones it turned.
    #[test]
    fn a_bone_stands_as_in_the_game() {
        let eye = Eye {
            position: Vec3::new(31.5, 80.01531, 34.63353),
            right: Vec3::X,
            forward: Vec3::new(0.0, 0.5877852, -0.8090169),
            up: Vec3::new(0.0, 0.8090169, 0.5877852),
        };
        let facing = FacingBone { bone: 15, kind: 6, from_eye: true, turns: [Quat::IDENTITY; 2] };
        let on = Mat3::from_cols(Vec3::new(0.9592034, 0.2827168, 0.0), Vec3::new(-0.2827168, 0.9592034, 0.0), Vec3::Z);
        let bones = [
            (Vec3::new(41.56757, 119.0169, 12.4992), Quat::from_xyzw(-0.2668182, -0.0379944, -0.2297632, 0.9351863), [0.2190463, 0.8485811, -0.4815901]),
            (Vec3::new(41.25487, 119.0503, 12.4992), Quat::from_xyzw(-0.2661268, -0.03582885, -0.2269978, 0.9361435), [0.212423, 0.8500311, -0.4819995]),
        ];
        for (at, local, away) in bones {
            let stands = Mat4::from_cols(on.x_axis.extend(0.0), on.y_axis.extend(0.0), on.z_axis.extend(0.0), at.extend(1.0));
            let world = turned(&facing, &eye, stands, Quat::IDENTITY, false).unwrap();
            assert!((world * Vec3::Y).abs_diff_eq(Vec3::from(away), 2e-5));
            let own = rotation_of(stands).inverse() * world;
            assert!(own.dot(local).abs() > 0.999_999, "{own} {local}");
        }
    }

    #[test]
    fn the_axes_of_the_renderer_come_back() {
        let position = Vec3::new(31.5, 34.63353, -80.01531);
        let view = Mat4::look_to_rh(position, Vec3::new(0.0, -0.8090169, -0.5877852), Vec3::Y);
        let eye = Eye::of(Mat4::perspective_rh(0.5, 1.7, 0.1, 100.0) * view, position);
        assert!(eye.position.abs_diff_eq(Vec3::new(31.5, 80.01531, 34.63353), 1e-4));
        assert!(eye.forward.abs_diff_eq(Vec3::new(0.0, 0.5877852, -0.8090169), 1e-4), "{eye:?}");
        assert!(eye.up.abs_diff_eq(Vec3::new(0.0, 0.8090169, 0.5877852), 1e-4) && eye.right.abs_diff_eq(Vec3::X, 1e-4));
    }

    #[test]
    fn one_axis_stays_in_the_other_kinds() {
        let eye = Eye { position: Vec3::ZERO, right: Vec3::X, forward: Vec3::new(0.48, 0.6, -0.64), up: Vec3::Z };
        let stands = Mat4::from_quat(Quat::from_xyzw(0.1, 0.2, 0.3, 0.9).normalize());
        for (kind, own, stays) in [
            (0, Vec3::X, Vec3::X),
            (1, Vec3::Y, Vec3::Y),
            (2, Vec3::Z, Vec3::Z),
            (3, Vec3::X, stands.x_axis.truncate()),
            (5, Vec3::Z, stands.y_axis.truncate()),
        ] {
            let facing = FacingBone { bone: 0, kind, from_eye: false, turns: [Quat::IDENTITY; 2] };
            let world = turned(&facing, &eye, stands, Quat::IDENTITY, true).unwrap();
            assert!((world * own).abs_diff_eq(stays, 1e-5), "{kind}");
        }
        assert_eq!(turned(&FacingBone { bone: 0, kind: 4, from_eye: false, turns: [Quat::IDENTITY; 2] }, &eye, stands, Quat::IDENTITY, true), None);
    }
}
