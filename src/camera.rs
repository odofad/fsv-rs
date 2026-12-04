// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the camera. It is derived from fsv camera.c:
//   fsv - 3D File System Visualizer
//   Copyright (C)1999 Daniel Richard G. <skunk@mit.edu>
// Translated from C to Rust and changed in 2026. The git history and the
// README's Exceptions record the changes.
//
// fsv is licensed under the GNU Lesser General Public License, version 2
// or any later version. This file uses that permission to take version 3.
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

//! The orbit camera: its pose, flights, bird's eye, the first view and the
//! manual moves, as plain functions on `OrbitCamera`. The two systems at
//! the end only read input and call them.
//!
//! The limits here are fixed world units, not sizes from the target, and
//! near and far follow the engine; port-strategy 3.4 changes both.

use std::f32::consts::PI;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy_egui::EguiContexts;

use crate::{layout, node, AppState};

struct FlyTo {
    start_focus: Vec3,
    start_yaw: f32,
    start_pitch: f32,
    start_dist: f32,
    end_focus: Vec3,
    end_yaw: f32,
    end_pitch: f32,
    end_dist: f32,
    mid_dist: f32,
    swing: bool,
    t: f32,
    duration: f32,
}

struct SavedCam {
    yaw: f32,
    pitch: f32,
    distance: f32,
    focus: Vec3,
}

#[derive(Component)]
pub struct OrbitCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub focus: Vec3,
    fly: Option<FlyTo>,
    /// Toolbar bird's-eye toggle. Straight down, framing the root.
    pub birdseye: bool,
    /// Camera pose from just before the bird's-eye toggle went on.
    saved: Option<SavedCam>,
}

/// Yaw then pitch, no roll. Local -Z points at the focus, so a pitch of
/// -90 degrees sits straight above it without `look_at` flipping the heading.
pub fn apply_orbit(transform: &mut Transform, orbit: &OrbitCamera) {
    let rot = Quat::from_euler(EulerRot::YXZ, orbit.yaw, orbit.pitch, 0.0);
    transform.translation = orbit.focus + rot * Vec3::new(0.0, 0.0, orbit.distance);
    transform.rotation = rot;
}

pub fn step_fly(orbit: &mut OrbitCamera, dt: f32) {
    let Some(mut fly) = orbit.fly.take() else {
        return;
    };
    fly.t = (fly.t + dt / fly.duration.max(0.05)).min(1.0);
    let s = smoothstep(fly.t);
    orbit.focus = fly.start_focus.lerp(fly.end_focus, s);
    orbit.yaw = lerp_angle(fly.start_yaw, fly.end_yaw, s);
    orbit.pitch = lerp_angle(fly.start_pitch, fly.end_pitch, s);
    orbit.distance = if fly.swing {
        if fly.t < 0.5 {
            lerp(fly.start_dist, fly.mid_dist, smoothstep(fly.t * 2.0))
        } else {
            lerp(fly.mid_dist, fly.end_dist, smoothstep((fly.t - 0.5) * 2.0))
        }
    } else {
        lerp(fly.start_dist, fly.end_dist, s)
    };
    if fly.t < 1.0 {
        orbit.fly = Some(fly);
    }
}

pub fn begin_fly(orbit: &mut OrbitCamera, translation: Vec3, scale: Vec3, is_dir: bool, fov: f32) {
    let mut focus = translation + Vec3::new(0.0, scale.y * 0.5, 0.0);
    if is_dir {
        focus.y += scale.y * 0.25;
    }

    let width = scale.x.max(0.05);
    let depth = scale.z.max(0.05);
    let height = scale.y.max(0.05);
    let footprint = (width * depth).sqrt();
    let mut diameter = std::f32::consts::SQRT_2 * footprint.max(0.5 * width.max(depth));
    let k = if is_dir {
        diameter = diameter.max(width.max(depth * 1.5)).max(height * 2.0);
        1.35
    } else {
        2.2
    };
    let half = (fov * 0.5).max(0.2);
    let end_dist = (k * diameter * (0.5 / half.tan())).clamp(1.8, 80.0);

    // Keep the heading you already have. The flight is the focus moving
    // from the folder you were on to the one that just opened.
    let end_yaw = orbit.yaw;
    let end_pitch = orbit.pitch;
    let travel = orbit.focus.distance(focus);
    let duration = (2.4 + travel * 0.22).clamp(2.4, 5.5);
    let mid_dist = (orbit.distance + end_dist) * 0.5;

    // A click is a look-at. The original leaves bird's-eye for that,
    // and it does not restore the old pose first.
    orbit.birdseye = false;
    orbit.saved = None;
    orbit.fly = Some(FlyTo {
        start_focus: orbit.focus,
        start_yaw: orbit.yaw,
        start_pitch: orbit.pitch,
        start_dist: orbit.distance,
        end_focus: focus,
        end_yaw,
        end_pitch,
        end_dist,
        mid_dist,
        swing: false,
        t: 0.0,
        duration,
    });
}

pub fn fly_between(orbit: &mut OrbitCamera, focus: Vec3, yaw: f32, pitch: f32, distance: f32) {
    let travel = orbit.focus.distance(focus) + (orbit.distance - distance).abs() * 0.15;
    let duration = (0.55 + travel * 0.06).clamp(0.7, 1.6);
    orbit.fly = Some(FlyTo {
        start_focus: orbit.focus,
        start_yaw: orbit.yaw,
        start_pitch: orbit.pitch,
        start_dist: orbit.distance,
        end_focus: focus,
        end_yaw: yaw,
        end_pitch: pitch,
        end_dist: distance,
        mid_dist: (orbit.distance + distance) * 0.5,
        swing: false,
        t: 0.0,
        duration,
    });
}

pub fn toggle_birdseye(orbit: &mut OrbitCamera, root_width: f32, fov: f32) {
    if orbit.birdseye {
        orbit.birdseye = false;
        if let Some(saved) = orbit.saved.take() {
            fly_between(orbit, saved.focus, saved.yaw, saved.pitch, saved.distance);
        }
        return;
    }

    orbit.saved = Some(SavedCam { yaw: orbit.yaw, pitch: orbit.pitch, distance: orbit.distance, focus: orbit.focus });
    orbit.birdseye = true;
    // camera_birdseye_view, MapV: phi = 90, theta = 270,
    // distance = field_distance(fov, root width).
    // Yaw 0 with pitch -90 puts label-up toward -Z, so names stay readable.
    let half = (fov * 0.5).max(0.2);
    let distance = (root_width * (0.5 / half.tan())).clamp(2.0, 400.0);
    fly_between(orbit, orbit.focus, 0.0, -std::f32::consts::FRAC_PI_2, distance);
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let mut d = (b - a) % (PI * 2.0);
    if d > PI {
        d -= PI * 2.0;
    }
    if d < -PI {
        d += PI * 2.0;
    }
    a + d * t
}

pub fn orbit_camera(
    time: Res<Time>,
    mut cameras: Query<(&mut Transform, &mut OrbitCamera)>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut scroll: EventReader<MouseWheel>,
    mut motion: EventReader<bevy::input::mouse::MouseMotion>,
    mut egui: EguiContexts,
) {
    let Ok((mut transform, mut orbit)) = cameras.get_single_mut() else {
        return;
    };

    let over_ui = crate::panel::pointer_over_ui(egui.ctx_mut());

    let mut delta = Vec2::ZERO;
    for ev in motion.read() {
        delta += ev.delta;
    }

    let mut manual = false;

    if !over_ui && buttons.pressed(MouseButton::Middle) {
        manual = true;
        revolve(&mut orbit, delta);
    }

    if !over_ui && buttons.pressed(MouseButton::Right) {
        manual = true;
        slide(&mut orbit, *transform.right(), *transform.up(), delta);
    }

    for ev in scroll.read() {
        if over_ui {
            continue;
        }
        manual = true;
        zoom(&mut orbit, wheel_ticks(ev));
    }

    if manual {
        orbit.fly = None;
    } else if orbit.fly.is_some() {
        step_fly(&mut orbit, time.delta_secs());
    }

    apply_orbit(&mut transform, &orbit);
}

pub fn apply_frame(mut state: ResMut<AppState>, mut orbits: Query<&mut OrbitCamera>) {
    if !state.frame_pending || state.dirty {
        return;
    }
    state.frame_pending = false;
    if !matches!(state.mode, layout::LayoutMode::TreeV) {
        return;
    }
    let Ok(mut orbit) = orbits.get_single_mut() else {
        return;
    };
    frame_treev(&mut orbit, state.focus, state.frame);
}

/// The camera for a new window: where it is, and its orbit.
/// `frame` and `focus` are what the first layout reported.
pub fn first_camera(mode: layout::LayoutMode, frame: f32, focus: Vec3) -> (Transform, OrbitCamera) {
    let tree = matches!(mode, layout::LayoutMode::TreeV);
    let dist = if tree { (frame * 1.35).clamp(2.5, 24.0) } else { 32.0 };
    let focus = if tree { focus } else { Vec3::ZERO };
    let pitch = if tree { -1.15 } else { -0.85 };
    let transform = Transform::from_xyz(focus.x, focus.y + dist * 0.9, focus.z + dist * 0.4).looking_at(focus, Vec3::Y);
    (transform, OrbitCamera { yaw: 0.0, pitch, distance: dist, focus, fly: None, birdseye: false, saved: None })
}

/// Frames a new TreeV layout: look down on `focus` from a distance that
/// fits `frame`.
pub fn frame_treev(orbit: &mut OrbitCamera, focus: Vec3, frame: f32) {
    // camera.c frames TreeV with the tallest leaf, not just the footprint.
    let dist = (frame * 1.35).clamp(2.5, 24.0);
    orbit.focus = focus;
    orbit.distance = dist;
    // Initial TreeV pitch is overhead. A shallow pitch turns the platform
    // into the stick in front of the core ring.
    orbit.pitch = -1.35;
    orbit.fly = None;
}

/// Middle-button drag: turn around the focus. `delta` is in pixels.
pub fn revolve(orbit: &mut OrbitCamera, delta: Vec2) {
    orbit.yaw -= delta.x * 0.005;
    orbit.pitch = (orbit.pitch - delta.y * 0.005).clamp(-1.2, 1.2);
}

/// Right-button drag: slide the focus across the view. `right` and `up`
/// are the camera's own axes; `delta` is in pixels.
pub fn slide(orbit: &mut OrbitCamera, right: Vec3, up: Vec3, delta: Vec2) {
    let pan = orbit.distance * 0.0016;
    orbit.focus += (-right * delta.x + up * delta.y) * pan;
}

/// Wheel: move toward the focus for positive `ticks`.
pub fn zoom(orbit: &mut OrbitCamera, ticks: f32) {
    let zoom = ticks * orbit.distance * 0.12;
    orbit.distance = (orbit.distance - zoom).clamp(1.5, 400.0);
}

/// One wheel event in lines. A touchpad's pixels count 60 to a line.
pub fn wheel_ticks(ev: &MouseWheel) -> f32 {
    match ev.unit {
        MouseScrollUnit::Line => ev.y,
        MouseScrollUnit::Pixel => ev.y / 60.0,
    }
}

/// After the folder has opened and the meshes exist, glide to it.
pub fn fly_to_opened(
    mut state: ResMut<AppState>,
    mut orbits: Query<&mut OrbitCamera>,
    projections: Query<&Projection>,
) {
    if state.dirty {
        return;
    }
    let Some(flight) = state.nav.ready_flight() else {
        return;
    };
    let path = flight.to;
    let (translation, scale) = flight.to_place;
    if let Some((from_pos, from_scale)) = flight.from_place {
        if let Ok(mut orbit) = orbits.get_single_mut() {
            let new_span = from_scale.x.max(from_scale.z).max(0.05);
            let old_len = flight.from_pos.length();
            let new_len = from_pos.length();
            let ratio =
                if old_len > 0.5 && new_len > 0.5 { new_len / old_len } else { new_span / flight.from_span.max(0.05) };
            orbit.focus = from_pos;
            orbit.distance = (orbit.distance * ratio).clamp(1.5, 400.0);
        }
    }
    let is_dir = state.root.find(&path).is_some_and(node::Node::is_dir);
    let fov = match projections.get_single() {
        Ok(Projection::Perspective(p)) => p.fov,
        _ => std::f32::consts::FRAC_PI_4,
    };
    if let Ok(mut orbit) = orbits.get_single_mut() {
        begin_fly(&mut orbit, translation, scale, is_dir, fov);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orbit() -> OrbitCamera {
        OrbitCamera {
            yaw: 0.3,
            pitch: -0.5,
            distance: 10.0,
            focus: Vec3::new(1.0, 2.0, 3.0),
            fly: None,
            birdseye: false,
            saved: None,
        }
    }

    #[test]
    fn straight_down_sits_above_the_focus_and_looks_at_it() {
        let mut cam = orbit();
        cam.pitch = -std::f32::consts::FRAC_PI_2;
        let mut transform = Transform::default();
        apply_orbit(&mut transform, &cam);
        assert!((transform.translation - Vec3::new(1.0, 12.0, 3.0)).length() < 1e-4);
        assert!((*transform.forward() - Vec3::NEG_Y).length() < 1e-4);
    }

    #[test]
    fn a_flight_ends_exactly_where_it_was_sent() {
        let mut cam = orbit();
        fly_between(&mut cam, Vec3::new(-4.0, 0.0, 5.0), 2.0, -1.0, 6.0);
        for _ in 0..1000 {
            step_fly(&mut cam, 0.01);
        }
        assert!(cam.fly.is_none(), "the flight is over");
        assert_eq!((cam.focus, cam.yaw, cam.pitch, cam.distance), (Vec3::new(-4.0, 0.0, 5.0), 2.0, -1.0, 6.0));
    }

    #[test]
    fn an_angle_eases_the_short_way_round() {
        let halfway = lerp_angle(3.0, -3.0, 0.5);
        assert!((halfway.abs() - PI).abs() < 0.01, "3 to -3 crosses pi, not 0: {halfway}");
    }

    #[test]
    fn bird_s_eye_goes_up_and_comes_back() {
        let mut cam = orbit();
        let before = (cam.focus, cam.yaw, cam.pitch, cam.distance);
        toggle_birdseye(&mut cam, 20.0, 60.0_f32.to_radians());
        while cam.fly.is_some() {
            step_fly(&mut cam, 0.05);
        }
        assert!((cam.pitch + std::f32::consts::FRAC_PI_2).abs() < 1e-5, "looking straight down");
        toggle_birdseye(&mut cam, 20.0, 60.0_f32.to_radians());
        while cam.fly.is_some() {
            step_fly(&mut cam, 0.05);
        }
        assert_eq!((cam.focus, cam.yaw, cam.pitch, cam.distance), before);
    }
}
