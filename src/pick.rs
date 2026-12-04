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
//! A piece is tested as the axis-aligned box its translation and scale
//! span. That ignores a TreeV leaf's yaw and tests a platform by its
//! bounding box, not its arc; port-strategy 3.2 changes that here.

use std::path::Path;

use bevy::prelude::*;
use bevy_egui::EguiContexts;

use crate::render::Pickable;
use crate::{deploy, panel, AppState};

/// The ray from the camera through the pointer, if the pointer is in the window.
pub fn pointer_ray(window: &Window, camera: &Camera, camera_transform: &GlobalTransform) -> Option<Ray3d> {
    let cursor = window.cursor_position()?;
    camera.viewport_to_world(camera_transform, cursor).ok()
}

/// The nearest piece the ray hits, and how far along the ray. On a tie the
/// first piece wins.
pub fn nearest<'a>(ray: Ray3d, pieces: impl IntoIterator<Item = (&'a Path, &'a Transform)>) -> Option<(f32, &'a Path)> {
    let mut best: Option<(f32, &Path)> = None;
    for (path, transform) in pieces {
        let half = transform.scale * 0.5;
        if let Some(dist) =
            ray_box(ray.origin, *ray.direction, transform.translation - half, transform.translation + half)
        {
            if best.is_none_or(|(d, _)| dist < d) {
                best = Some((dist, path));
            }
        }
    }
    best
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
    let Some((_, path)) = nearest(ray, pickables.iter().map(|(p, t)| (p.path.as_path(), t))) else {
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
        nearest(ray, pickables.iter().map(|(p, t)| (p.path.as_path(), t))).map(|(_, path)| path.to_path_buf());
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
        let pieces = [(Path::new("low"), &low), (Path::new("high"), &high)];
        let (dist, path) = nearest(down_at(0.0), pieces).expect("the ray hits both");
        assert_eq!(path, Path::new("high"));
        assert!((dist - 7.5).abs() < 1e-5);
    }

    #[test]
    fn a_ray_beside_every_piece_hits_nothing() {
        let only = piece(0.0, 0.0, 1.0);
        assert!(nearest(down_at(3.0), [(Path::new("only"), &only)]).is_none());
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
}
