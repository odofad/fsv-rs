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
//! The mapping here is `(x, y, z)` to `(x, z, y)`. That is a mirror, not a
//! rotation, so both views come out mirrored and a turned leaf turns the
//! wrong way. Port-strategy 3.1 changes it here, and nowhere else.

use bevy::math::{Quat, Vec3};

/// A point in the layout frame, in Bevy coordinates.
pub fn world(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, z, y)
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
/// as the layout gives it.
pub fn yaw(yaw: f32) -> Quat {
    Quat::from_rotation_y(yaw)
}

/// The yaw for a flat letter on a curve at angle `theta`: the text runs
/// along the curve and the letters' tops point at the centre.
pub fn along_curve(theta: f32) -> f32 {
    (-theta.cos()).atan2(-theta.sin())
}
