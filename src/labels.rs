// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the names drawn on the blocks and platforms. It is derived from fsv tmaptext.c:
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

//! Names on the faces: straight on MapV blocks, turned with TreeV leaves,
//! curved along a platform's inner edge. Each name is an 8x8 bitmap font
//! texture on a flat quad.

use bevy::image::{Image, ImageSampler};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use font8x8::UnicodeFonts;

use crate::render::{MapPiece, Painter};
use crate::{coords, layout};

pub fn spawn_screen_label(p: &mut Painter, geom: &layout::BoxGeom, translation: Vec3, scale: Vec3) {
    let shown: String = geom.name.chars().take(24).collect();
    let (room_w, room_d) = block_label_room(scale.x, scale.z);
    let (width, depth) = fit_label(room_w, room_d, shown.chars().count());
    if shown.is_empty() {
        return;
    }
    let center = Vec3::new(translation.x, translation.y + scale.y * 0.5 + 0.02, translation.z);
    spawn_flat_label(p, &shown, center, geom.yaw, width, depth, [10, 10, 14, 255]);
}

pub fn spawn_label(p: &mut Painter, geom: &layout::BoxGeom, translation: Vec3, scale: Vec3) {
    let shown: String = geom.name.chars().take(24).collect();
    let (room_w, room_d) = block_label_room(scale.x, scale.z);
    let (width, depth) = fit_label(room_w, room_d, shown.chars().count());
    if shown.is_empty() {
        return;
    }
    let center = Vec3::new(translation.x, translation.y + scale.y * 0.5 + 0.006, translation.z);
    // text_draw_straight_rotated: across the radius, tops out.
    spawn_flat_label(p, &shown, center, coords::along_curve(geom.yaw), width, depth, [12, 12, 16, 255]);
}

/// Keep the bitmap's shape. A long name shrinks instead of being squashed.
fn fit_label(max_w: f32, max_d: f32, chars: usize) -> (f32, f32) {
    let aspect = chars.max(1) as f32;
    let mut width = max_w;
    let mut depth = width / aspect;
    if depth > max_d {
        depth = max_d;
        width = depth * aspect;
    }
    (width.max(0.02), depth.max(0.02))
}

fn spawn_flat_label(p: &mut Painter, text: &str, center: Vec3, yaw: f32, width: f32, depth: f32, rgba: [u8; 4]) {
    if text.is_empty() || width < 0.04 || depth < 0.02 {
        return;
    }
    let image = name_image(text, rgba);
    p.commands.spawn((
        Mesh3d(p.meshes.add(Plane3d::new(Vec3::Y, Vec2::new(width * 0.5, depth * 0.5)))),
        MeshMaterial3d(p.materials.add(StandardMaterial {
            base_color_texture: Some(p.images.add(image)),
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        })),
        Transform { translation: center, rotation: coords::yaw(yaw), ..default() },
        MapPiece,
    ));
}

fn name_image(text: &str, rgba: [u8; 4]) -> Image {
    let chars: Vec<char> = text.chars().take(40).collect();
    let n = chars.len().max(1) as u32;
    let scale = 4u32;
    let cell = 8 * scale;
    let width = n * cell;
    let height = cell;
    let mut data = vec![0u8; (width * height * 4) as usize];
    for (i, ch) in chars.iter().enumerate() {
        let glyph = font8x8::BASIC_FONTS.get(*ch).unwrap_or([0u8; 8]);
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..8u32 {
                if bits & (1 << col) == 0 {
                    continue;
                }
                for sy in 0..scale {
                    for sx in 0..scale {
                        let x = i as u32 * cell + col * scale + sx;
                        let y = row as u32 * scale + sy;
                        let idx = ((y * width + x) * 4) as usize;
                        data[idx..idx + 4].copy_from_slice(&rgba);
                    }
                }
            }
        }
    }
    let mut image = Image::new(
        Extent3d { width, height, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    image
}

/// Platform name, one glyph per step along the inner edge.
/// text_draw_curved in the original. The letters lie flat and follow the arc.
pub fn spawn_curved_label(p: &mut Painter, arc: &layout::ArcGeom) {
    let chars: Vec<char> = arc.name.chars().take(24).collect();
    let n = chars.len();
    if n == 0 {
        return;
    }
    let line = curved_label_line(arc, n);
    let wire_top = arc.y + arc.height * (48.0 / 320.0);
    for (i, ch) in chars.into_iter().enumerate() {
        if ch == ' ' {
            continue;
        }
        let t = line.start - line.step * i as f32;
        let pos = coords::world_polar(line.r, t, wire_top + 0.03);
        spawn_flat_label(p, &ch.to_string(), pos, coords::along_curve(t), line.glyph, line.glyph, [255, 255, 255, 255]);
    }
}

/// The room a name has on a block's top face, across and along its text,
/// in the units of `width` and `depth`. The text is fitted inside it.
/// mapv_apply_label and treev_apply_label give it differently: see MAP.md.
pub fn block_label_room(width: f32, depth: f32) -> (f32, f32) {
    (width * 0.72, depth * 0.5)
}

/// Where a platform's name runs, in world units: the radius of the text
/// line, the letter size, the angle per letter and the first letter's angle.
pub struct CurvedLine {
    pub r: f32,
    pub glyph: f32,
    pub step: f32,
    pub start: f32,
}

/// The text line for an `n`-letter name inside `arc`'s inner edge.
pub fn curved_label_line(arc: &layout::ArcGeom, n: usize) -> CurvedLine {
    let n = n.max(1) as f32;
    let span = (arc.theta1 - arc.theta0).abs().max(0.05);
    let usable = span * 0.85;
    let glyph = 0.16_f32.min(arc.r0 * usable / n).max(0.04);
    let r = (arc.r0 - glyph * 0.65).max(0.25);
    let step = (glyph / r).min(usable / n);
    let mid = (arc.theta0 + arc.theta1) * 0.5;
    // text_draw_curved: the first letter at the largest angle, so the
    // name runs clockwise.
    let start = mid + step * (n - 1.0) * 0.5;
    CurvedLine { r, glyph, step, start }
}
