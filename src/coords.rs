// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file is fsv-rs's own. It is not derived from an fsv file.
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Lesser General Public License as published by
// the Free Software Foundation, either version 3 of the License, or (at
// your option) any later version.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU Lesser
// General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// and the GNU General Public License along with this program, in the files
// COPYING.LESSER and COPYING. If not, see <https://www.gnu.org/licenses/>.

//! The only place layout coordinates become Bevy coordinates (rulebook §3).
//!
//! The layout uses the C frame: x right, y rear, z up, angles
//! counterclockwise from +x seen from above. Bevy has y up.
//!
//! The mapping is `(x, y, z)` to `(x, z, -y)`: a rotation, so the picture
//! has the C's handedness. The rear (+y) is away from a camera in front,
//! and an angle turns counterclockwise seen from above, as in the C.

use bevy::math::{Quat, Vec3};

/// A point in the layout frame, in Bevy coordinates.
pub fn world(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, z, -y)
}

/// A Bevy point or direction back in the layout frame, as `(x, y, z)`.
pub fn layout(v: Vec3) -> Vec3 {
    Vec3::new(v.x, -v.z, v.y)
}

/// A point at radius `r` and angle `theta` (radians) in the layout's
/// ground plane, at height `z`.
pub fn world_polar(r: f32, theta: f32, z: f32) -> Vec3 {
    world(r * theta.cos(), r * theta.sin(), z)
}

/// The size of a box: `width` along layout x, `depth` along layout y,
/// `height` up.
pub fn size(width: f32, depth: f32, height: f32) -> Vec3 {
    Vec3::new(width, height, depth)
}

/// The rotation of something turned by `yaw` (radians) about the up axis,
/// counterclockwise seen from above: its +x points along `yaw`.
pub fn yaw(yaw: f32) -> Quat {
    Quat::from_rotation_y(yaw)
}

/// The yaw for a name at angle `theta` on a TreeV leaf or along a
/// platform's edge, as tmaptext.c draws it: the text runs clockwise,
/// across the radius, and the tops of the letters point out.
/// A name lies along its quad's +x, with the tops toward -z.
pub fn along_curve(theta: f32) -> f32 {
    theta - std::f32::consts::FRAC_PI_2
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-5
    }

    #[test]
    fn the_mapping_is_a_rotation_not_a_mirror() {
        let (x, y, z) = (world(1.0, 0.0, 0.0), world(0.0, 1.0, 0.0), world(0.0, 0.0, 1.0));
        assert!(close(x.cross(y), z), "x cross y is up, as in the C frame");
        assert!(close(z, Vec3::Y), "up is up");
        let p = Vec3::new(1.0, 2.0, 3.0);
        assert!(close(layout(world(p.x, p.y, p.z)), p), "layout undoes world");
    }

    #[test]
    fn a_turned_leaf_has_its_x_along_the_radius() {
        for deg in [0.0_f32, 45.0, 67.5, 90.0, 120.0, 200.0] {
            let t = deg.to_radians();
            let x = yaw(t) * Vec3::X;
            assert!(close(x, world(t.cos(), t.sin(), 0.0)), "{deg} degrees: +x is {x}");
        }
    }

    #[test]
    fn the_rear_is_away_from_a_camera_in_front() {
        // The first MapV view looks from the front (+z in Bevy) toward the rear.
        assert!(world(0.0, 1.0, 0.0).z < 0.0);
    }

    /// tmaptext.c: a turned or curved name runs clockwise, across the
    /// radius, with the tops of its letters pointing out. Seen from above
    /// it reads the right way round.
    #[test]
    fn names_on_a_curve_read_clockwise_with_tops_out() {
        for deg in [0.0_f32, 30.0, 90.0, 135.0, 270.0] {
            let t = deg.to_radians();
            let q = yaw(along_curve(t));
            let text = q * Vec3::X;
            let top = q * Vec3::NEG_Z;
            assert!(close(text, world(t.sin(), -t.cos(), 0.0)), "{deg}: text runs clockwise");
            assert!(close(top, world(t.cos(), t.sin(), 0.0)), "{deg}: tops point out");
            assert!(close(text.cross(top), Vec3::Y), "{deg}: not mirrored seen from above");
        }
        assert!((along_curve(PI) - PI / 2.0).abs() < 1e-6);
    }
}
