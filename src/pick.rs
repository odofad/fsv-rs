// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file is fsv-rs's own. It is not derived from an fsv file; fsv
// picks with OpenGL's selection buffer.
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

//! What is under the pointer. Used by both the click and the hover.
//!
//! A block or leaf is tested as its own box, turned as it is drawn. A
//! platform is tested as the arc it is: radius, angle and height.

use std::path::Path;

use bevy::prelude::*;
use bevy_egui::EguiContexts;

use crate::coords;

use crate::render::Pickable;
use crate::{deploy, panel, AppState};

/// The ray from the camera through the pointer, if the pointer is in the window.
pub fn pointer_ray(window: &Window, camera: &Camera, camera_transform: &GlobalTransform) -> Option<Ray3d> {
    let cursor = window.cursor_position()?;
    camera.viewport_to_world(camera_transform, cursor).ok()
}

/// What a piece is tested as.
#[derive(Clone, Copy, Debug)]
pub enum PickShape {
    /// The piece's box: its transform's scale, turned by its rotation.
    Box,
    /// An annular sector in the layout frame: inner and outer radius, start
    /// and end angle in radians, bottom and top. A platform.
    Sector { r0: f32, r1: f32, theta0: f32, theta1: f32, z0: f32, z1: f32 },
}

/// The nearest piece the ray hits, and how far along the ray. On a tie the
/// first piece wins.
pub fn nearest<'a>(
    ray: Ray3d,
    pieces: impl IntoIterator<Item = (&'a Path, &'a Transform, PickShape)>,
) -> Option<(f32, &'a Path)> {
    let mut best: Option<(f32, &Path)> = None;
    for (path, transform, shape) in pieces {
        if let Some(dist) = hit(ray, transform, shape) {
            if best.is_none_or(|(d, _)| dist < d) {
                best = Some((dist, path));
            }
        }
    }
    best
}

/// How far along the ray it meets the piece, if it does.
pub fn hit(ray: Ray3d, transform: &Transform, shape: PickShape) -> Option<f32> {
    match shape {
        PickShape::Box => {
            // Into the box's own frame. A rotation keeps distances.
            let back = transform.rotation.inverse();
            let origin = back * (ray.origin - transform.translation);
            let dir = back * *ray.direction;
            let half = transform.scale * 0.5;
            ray_box(origin, dir, -half, half)
        }
        PickShape::Sector { r0, r1, theta0, theta1, z0, z1 } => {
            let sector = Sector { r0, r1, theta0: theta0.min(theta1), theta1: theta0.max(theta1), z0, z1 };
            ray_sector(coords::layout(ray.origin), coords::layout(*ray.direction), &sector)
        }
    }
}

struct Sector {
    r0: f32,
    r1: f32,
    theta0: f32,
    theta1: f32,
    z0: f32,
    z1: f32,
}

impl Sector {
    fn holds_angle(&self, x: f32, y: f32) -> bool {
        let rel = (y.atan2(x) - self.theta0).rem_euclid(std::f32::consts::TAU);
        rel <= self.theta1 - self.theta0 + 1e-6
    }

    fn holds(&self, p: Vec3) -> bool {
        let r = p.x.hypot(p.y);
        r >= self.r0 - 1e-5
            && r <= self.r1 + 1e-5
            && p.z >= self.z0 - 1e-5
            && p.z <= self.z1 + 1e-5
            && self.holds_angle(p.x, p.y)
    }
}

/// Distance along a ray (layout frame) to an annular sector: the nearest
/// of its top and bottom, its inner and outer walls, and its two ends.
fn ray_sector(origin: Vec3, dir: Vec3, s: &Sector) -> Option<f32> {
    if s.holds(origin) {
        return Some(0.0);
    }
    let mut ts: Vec<f32> = Vec::new();
    // Top and bottom.
    if dir.z != 0.0 {
        ts.extend([(s.z0 - origin.z) / dir.z, (s.z1 - origin.z) / dir.z]);
    }
    // Inner and outer walls.
    let a = dir.x * dir.x + dir.y * dir.y;
    if a > 0.0 {
        let b = 2.0 * (origin.x * dir.x + origin.y * dir.y);
        for r in [s.r0, s.r1] {
            let c = origin.x * origin.x + origin.y * origin.y - r * r;
            let disc = b * b - 4.0 * a * c;
            if disc >= 0.0 {
                let root = disc.sqrt();
                ts.extend([(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)]);
            }
        }
    }
    // The two ends, each a half-plane through the centre line.
    for theta in [s.theta0, s.theta1] {
        let normal = Vec3::new(-theta.sin(), theta.cos(), 0.0);
        let along = dir.dot(normal);
        if along != 0.0 {
            ts.push(-origin.dot(normal) / along);
        }
    }
    ts.into_iter().filter(|t| *t >= 0.0).filter(|t| s.holds(origin + dir * *t)).min_by(f32::total_cmp)
}

/// Where the largest piece for `path` is, and its larger ground side. The
/// origin and 1 when nothing on screen has that path.
pub fn place_of<'a>(pieces: impl IntoIterator<Item = (&'a Path, &'a Transform)>, path: &Path) -> (Vec3, f32) {
    let mut best: Option<(f32, Vec3, f32)> = None;
    for (piece, transform) in pieces {
        if piece != path {
            continue;
        }
        let span = transform.scale.x.max(transform.scale.z);
        let area = transform.scale.x * transform.scale.z;
        if best.is_none_or(|(a, _, _)| area > a) {
            best = Some((area, transform.translation, span));
        }
    }
    best.map_or((Vec3::ZERO, 1.0), |(_, pos, span)| (pos, span.max(0.05)))
}

/// Distance along the ray to the box from `min` to `max`, or None if it
/// misses. 0 when the ray starts inside.
pub fn ray_box(origin: Vec3, dir: Vec3, min: Vec3, max: Vec3) -> Option<f32> {
    let inv = Vec3::new(
        if dir.x != 0.0 { 1.0 / dir.x } else { f32::INFINITY },
        if dir.y != 0.0 { 1.0 / dir.y } else { f32::INFINITY },
        if dir.z != 0.0 { 1.0 / dir.z } else { f32::INFINITY },
    );
    let t1 = (min - origin) * inv;
    let t2 = (max - origin) * inv;
    let tmin = t1.min(t2);
    let tmax = t1.max(t2);
    let t_near = tmin.x.max(tmin.y).max(tmin.z);
    let t_far = tmax.x.min(tmax.y).min(tmax.z);
    if t_near <= t_far && t_far >= 0.0 {
        Some(t_near.max(0.0))
    } else {
        None
    }
}

pub fn click_expand(
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform)>,
    pickables: Query<(&Pickable, &Transform)>,
    mut state: ResMut<AppState>,
    mut egui: EguiContexts,
) {
    if panel::pointer_over_ui(egui.ctx_mut()) {
        return;
    }

    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }

    let Ok(window) = windows.get_single() else {
        return;
    };
    let Ok((camera, cam_transform)) = cameras.get_single() else {
        return;
    };
    let Some(ray) = pointer_ray(window, camera, cam_transform) else {
        return;
    };
    let Some((_, path)) = nearest(ray, pickables.iter().map(|(p, t)| (p.path.as_path(), t, p.shape))) else {
        return;
    };
    let path = path.to_path_buf();
    state.nav.go_from_view(path.clone(), |p| live_place(&pickables, p));
    let open_dir = state.root.is_open_dir(&path);
    state.dirty = true;
    if !open_dir {
        deploy::start_deploy(&mut state, &path, true);
    }
}

pub fn hover_pick(
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform)>,
    pickables: Query<(&Pickable, &Transform)>,
    mut state: ResMut<AppState>,
    mut egui: EguiContexts,
) {
    if panel::pointer_over_ui(egui.ctx_mut()) {
        return;
    }
    let Ok(window) = windows.get_single() else {
        return;
    };
    if window.cursor_position().is_none() {
        state.hovered = None;
        return;
    }
    let Ok((camera, cam_transform)) = cameras.get_single() else {
        return;
    };
    let Some(ray) = pointer_ray(window, camera, cam_transform) else {
        return;
    };
    state.hovered =
        nearest(ray, pickables.iter().map(|(p, t)| (p.path.as_path(), t, p.shape))).map(|(_, path)| path.to_path_buf());
}

pub fn live_place(pickables: &Query<(&Pickable, &Transform)>, path: &Path) -> (Vec3, f32) {
    place_of(pickables.iter().map(|(p, t)| (p.path.as_path(), t)), path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(x: f32, y: f32, size: f32) -> Transform {
        Transform::from_translation(Vec3::new(x, y, 0.0)).with_scale(Vec3::splat(size))
    }

    fn down_at(x: f32) -> Ray3d {
        Ray3d::new(Vec3::new(x, 10.0, 0.0), Dir3::NEG_Y)
    }

    #[test]
    fn the_nearer_of_two_stacked_pieces_wins() {
        let low = piece(0.0, 0.0, 1.0);
        let high = piece(0.0, 2.0, 1.0);
        let pieces = [(Path::new("low"), &low, PickShape::Box), (Path::new("high"), &high, PickShape::Box)];
        let (dist, path) = nearest(down_at(0.0), pieces).expect("the ray hits both");
        assert_eq!(path, Path::new("high"));
        assert!((dist - 7.5).abs() < 1e-5);
    }

    #[test]
    fn a_ray_beside_every_piece_hits_nothing() {
        let only = piece(0.0, 0.0, 1.0);
        assert!(nearest(down_at(3.0), [(Path::new("only"), &only, PickShape::Box)]).is_none());
    }

    #[test]
    fn a_box_behind_the_ray_is_not_hit() {
        let up = Ray3d::new(Vec3::new(0.0, 10.0, 0.0), Dir3::Y);
        assert!(ray_box(up.origin, *up.direction, Vec3::splat(-0.5), Vec3::splat(0.5)).is_none());
    }

    #[test]
    fn place_of_takes_the_largest_piece_with_the_path() {
        let small = piece(1.0, 0.0, 1.0);
        let large = piece(5.0, 0.0, 3.0);
        let other = piece(9.0, 0.0, 9.0);
        let pieces = [(Path::new("a"), &small), (Path::new("a"), &large), (Path::new("b"), &other)];
        assert_eq!(place_of(pieces, Path::new("a")), (Vec3::new(5.0, 0.0, 0.0), 3.0));
        assert_eq!(place_of(pieces, Path::new("c")), (Vec3::ZERO, 1.0));
    }

    #[test]
    fn a_turned_leaf_is_tested_as_turned() {
        let leaf = Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4));
        let pieces = |x: f32, z: f32| {
            let ray = Ray3d::new(Vec3::new(x, 10.0, z), Dir3::NEG_Y);
            nearest(ray, [(Path::new("leaf"), &leaf, PickShape::Box)]).map(|(_, p)| p.to_path_buf())
        };
        assert!(pieces(0.6, 0.0).is_some(), "the turned corner reaches past 0.5");
        assert!(pieces(0.45, 0.45).is_none(), "inside the unturned box, outside the turned one");
    }

    fn platform() -> (Transform, PickShape) {
        let (r0, r1, t0, t1) = (10.0_f32, 12.0, 80.0_f32.to_radians(), 100.0_f32.to_radians());
        let shape = PickShape::Sector { r0, r1, theta0: t0, theta1: t1, z0: 0.0, z1: 1.0 };
        // The box around the arc, as the renderer gives its transform.
        let min = crate::coords::world(r1 * t1.cos(), r0 * t0.sin(), 0.0);
        let max = crate::coords::world(r1 * t0.cos(), r1, 1.0);
        let lo = min.min(max);
        let hi = min.max(max);
        (Transform::from_translation((lo + hi) * 0.5).with_scale(hi - lo), shape)
    }

    #[test]
    fn a_click_in_the_empty_corner_of_a_platforms_box_misses_it() {
        let (transform, shape) = platform();
        let down_at = |x: f32, y: f32| Ray3d::new(crate::coords::world(x, y, 5.0), Dir3::NEG_Y);
        // Radius 10.2 at 78.7 degrees: inside the box, outside the arc.
        assert!(nearest(down_at(2.0, 10.0), [(Path::new("p"), &transform, PickShape::Box)]).is_some());
        assert!(nearest(down_at(2.0, 10.0), [(Path::new("p"), &transform, shape)]).is_none());
        let (dist, _) = nearest(down_at(0.0, 11.0), [(Path::new("p"), &transform, shape)]).expect("on the arc");
        assert!((dist - 4.0).abs() < 1e-4, "hits the top face: {dist}");
    }

    #[test]
    fn a_platform_is_hit_on_its_outer_wall_from_the_side() {
        let (transform, shape) = platform();
        let toward_centre = Ray3d::new(
            crate::coords::world(0.0, 20.0, 0.5),
            Dir3::new(crate::coords::world(0.0, -1.0, 0.0)).expect("unit"),
        );
        let (dist, _) = nearest(toward_centre, [(Path::new("p"), &transform, shape)]).expect("the wall");
        assert!((dist - 8.0).abs() < 1e-4, "outer wall at radius 12: {dist}");
    }
}
