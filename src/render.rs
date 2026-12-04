// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the scene built from a layout. It is derived from fsv geometry.c (the drawing half):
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

//! Turns a layout into Bevy entities: blocks, platforms, wires, folder
//! outlines, cursors and names. Rebuilt whole when the layout changes.

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use std::path::PathBuf;

use crate::{color, coords, labels, layout, AppState};

/// What a piece of the scene is drawn with: the commands, and the three
/// asset stores.
pub struct Painter<'a, 'w, 's> {
    pub commands: &'a mut Commands<'w, 's>,
    pub meshes: &'a mut Assets<Mesh>,
    pub materials: &'a mut Assets<StandardMaterial>,
    pub images: &'a mut Assets<Image>,
}

/// A piece the pointer can pick. Its path is the node it stands for.
#[derive(Component)]
pub struct Pickable {
    pub path: PathBuf,
    pub shape: crate::pick::PickShape,
}

/// Everything a rebuild despawns.
#[derive(Component)]
pub struct MapPiece;

pub fn rebuild_layout(
    mut commands: Commands,
    mut state: ResMut<AppState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    existing: Query<Entity, With<MapPiece>>,
) {
    if !state.dirty {
        return;
    }
    for e in &existing {
        commands.entity(e).despawn();
    }
    spawn_geometry(&mut commands, &mut state, &mut meshes, &mut materials, &mut images);
    state.dirty = false;
}

pub fn spawn_geometry(
    commands: &mut Commands,
    state: &mut AppState,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    images: &mut ResMut<Assets<Image>>,
) {
    state.nav.clear_places();
    let result = layout::layout(&mut state.root, state.mode);
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let folder_mat =
        materials.add(StandardMaterial { base_color: Color::srgb(0.08, 0.1, 0.14), unlit: true, ..default() });
    let cursor_mat =
        materials.add(StandardMaterial { base_color: Color::srgb(1.0, 1.0, 1.0), unlit: true, ..default() });

    let mut top = result.span;
    for geom in result.boxes {
        top = top.max(geom.z + geom.height * 0.5);
        let mut color = match state.paint {
            color::Paint::Age => match geom.age {
                Some(age) => color::age_color(age),
                None => color::color_for_kind(&geom.kind),
            },
            color::Paint::Wild => color::wild_color(&geom.name, &geom.kind),
            color::Paint::Type => color::color_for_kind(&geom.kind),
        };
        if geom.floor {
            let [r, g, b, a] = color.to_srgba().to_f32_array();
            color = Color::srgba(r * 0.12, g * 0.12, b * 0.12, a);
        }

        let mesh = meshes.add(slanted_box(geom.slant_x, geom.slant_y));
        let mut translation = coords::world(geom.x, geom.y, geom.z);
        let mut scale = coords::size(geom.width.max(0.01), geom.depth.max(0.01), geom.height.max(0.01));
        grown(&mut translation, &mut scale, geom.grow, geom.anchor);
        if !geom.x_mark {
            state.nav.note_place(&geom.path, translation, scale);
        }

        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color,
                perceptual_roughness: 0.55,
                ..default()
            })),
            Transform { translation, rotation: coords::yaw(geom.yaw), scale },
            Pickable { path: geom.path.clone(), shape: crate::pick::PickShape::Box },
            MapPiece,
        ));

        if geom.folder {
            let pts = layout::folder_outline(geom.slant_x, geom.slant_y);
            let y = translation.y + scale.y * 0.5 + 0.012;
            let thick = (scale.x.min(scale.z) * 0.012).clamp(0.008, 0.04);
            let yaw_q = coords::yaw(geom.yaw);
            for w in pts.windows(2) {
                let la = yaw_q * coords::world(w[0][0] * scale.x, w[0][1] * scale.z, 0.0);
                let lb = yaw_q * coords::world(w[1][0] * scale.x, w[1][1] * scale.z, 0.0);
                let a = Vec3::new(translation.x + la.x, y, translation.z + la.z);
                let b = Vec3::new(translation.x + lb.x, y, translation.z + lb.z);
                spawn_segment(commands, cube.clone(), folder_mat.clone(), a, b, thick);
            }
        }

        if geom.x_mark {
            let y = translation.y + scale.y * 0.5 + 0.012;
            let yaw_q = coords::yaw(geom.yaw);
            let thick = (scale.x.min(scale.z) * 0.045).clamp(0.006, 0.035);
            let h = 0.40;
            let corner = |sx: f32, sz: f32| {
                let local = yaw_q * coords::world(sx * scale.x, sz * scale.z, 0.0);
                Vec3::new(translation.x + local.x, y, translation.z + local.z)
            };
            spawn_segment(commands, cube.clone(), folder_mat.clone(), corner(-h, -h), corner(h, h), thick);
            spawn_segment(commands, cube.clone(), folder_mat.clone(), corner(h, -h), corner(-h, h), thick);
        }

        if geom.label && !geom.name.is_empty() {
            if matches!(state.mode, layout::LayoutMode::TreeV) {
                labels::spawn_label(&mut Painter { commands, meshes, materials, images }, &geom, translation, scale);
            } else {
                labels::spawn_screen_label(
                    &mut Painter { commands, meshes, materials, images },
                    &geom,
                    translation,
                    scale,
                );
            }
        }

        if state.nav.selected.as_ref() == Some(&geom.path) && !geom.x_mark {
            spawn_cursor(commands, cube.clone(), cursor_mat.clone(), translation, scale, geom.yaw);
        }
    }

    let root_path = state.root.path.clone();
    for arc in result.arcs {
        let current = match &state.nav.selected {
            Some(path) => arc.path == *path,
            None => arc.path == root_path,
        };
        spawn_arc(&mut Painter { commands, meshes, materials, images }, &arc);
        if !arc.branch {
            let (translation, scale) = arc_focus(&arc);
            state.nav.note_place(&arc.path, translation, scale);
        }
        if current && !arc.branch {
            spawn_arc_cursor(commands, cube.clone(), cursor_mat.clone(), &arc);
        }
    }

    state.frame = if matches!(state.mode, layout::LayoutMode::TreeV) { result.span } else { top.max(8.0) };
    state.focus = coords::world(result.focus[0], result.focus[1], result.focus[2]);
    state.unit = result.unit;
}

/// Unit box (-0.5..0.5) with the top face inset. Scale it by the block size.
fn slanted_box(ox: f32, oy: f32) -> Mesh {
    let ox = ox.clamp(0.0, 0.45);
    let oy = oy.clamp(0.0, 0.45);
    let b = [
        Vec3::new(-0.5, -0.5, -0.5),
        Vec3::new(0.5, -0.5, -0.5),
        Vec3::new(0.5, -0.5, 0.5),
        Vec3::new(-0.5, -0.5, 0.5),
    ];
    let t = [
        Vec3::new(-0.5 + ox, 0.5, -0.5 + oy),
        Vec3::new(0.5 - ox, 0.5, -0.5 + oy),
        Vec3::new(0.5 - ox, 0.5, 0.5 - oy),
        Vec3::new(-0.5 + ox, 0.5, 0.5 - oy),
    ];
    let quads = [
        [b[0], b[1], b[2], b[3]],
        [t[0], t[3], t[2], t[1]],
        [b[0], t[0], t[1], b[1]],
        [b[1], t[1], t[2], b[2]],
        [b[2], t[2], t[3], b[3]],
        [b[3], t[3], t[0], b[0]],
    ];

    let mut positions = Vec::with_capacity(24);
    let mut normals = Vec::with_capacity(24);
    let mut uvs = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for quad in quads {
        let n = (quad[1] - quad[0]).cross(quad[2] - quad[0]).normalize_or_zero();
        let base = positions.len() as u32;
        for p in quad {
            positions.push([p.x, p.y, p.z]);
            normals.push([n.x, n.y, n.z]);
            uvs.push([0.0, 0.0]);
        }
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn spawn_segment(
    commands: &mut Commands,
    cube: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    from: Vec3,
    to: Vec3,
    thickness: f32,
) {
    let mid = (from + to) * 0.5;
    let dir = to - from;
    let len = dir.length().max(0.001);
    let rot = Quat::from_rotation_arc(Vec3::Y, dir.normalize_or_zero());
    commands.spawn((
        Mesh3d(cube),
        MeshMaterial3d(mat),
        Transform { translation: mid, rotation: rot, scale: Vec3::new(thickness, len, thickness) },
        MapPiece,
    ));
}

fn spawn_arc(p: &mut Painter, arc: &layout::ArcGeom) {
    let (mesh, mut translation, mut scale) = arc_mesh(arc);
    grown(&mut translation, &mut scale, arc.grow, arc.anchor);
    let color = if arc.branch {
        // geometry.c branch_color. Dark red, not the salmon of a new file.
        Color::srgb(0.5, 0.0, 0.0)
    } else {
        Color::srgb(0.22, 0.42, 0.72)
    };
    let mut entity = p.commands.spawn((
        Mesh3d(p.meshes.add(mesh)),
        MeshMaterial3d(p.materials.add(StandardMaterial {
            base_color: color,
            unlit: true,
            cull_mode: None,
            perceptual_roughness: 0.7,
            ..default()
        })),
        Transform { translation, scale, ..default() },
        MapPiece,
    ));
    if !arc.branch {
        // A platform still growing is picked by its box; the arc numbers are
        // before the grow.
        let shape = if arc.grow >= 0.999 {
            crate::pick::PickShape::Sector {
                r0: arc.r0,
                r1: arc.r1,
                theta0: arc.theta0,
                theta1: arc.theta1,
                z0: arc.y,
                z1: arc.y + arc.height.max(0.01),
            }
        } else {
            crate::pick::PickShape::Box
        };
        entity.insert(Pickable { path: arc.path.clone(), shape });
    }
    if arc.label && !arc.name.is_empty() && arc.grow >= 0.98 {
        // treev_apply_label, platform case: curved along the inner edge.
        labels::spawn_curved_label(p, arc);
    }
}

/// Scales a piece about the point it grows from, while its directory opens.
/// `anchor` is in the layout frame.
pub fn grown(translation: &mut Vec3, scale: &mut Vec3, grow: f32, anchor: [f32; 3]) {
    if grow >= 0.999 {
        return;
    }
    let s = grow.max(0.02);
    let a = coords::world(anchor[0], anchor[1], anchor[2]);
    *translation = a + (*translation - a) * s;
    *scale *= s;
}

fn arc_mesh(arc: &layout::ArcGeom) -> (Mesh, Vec3, Vec3) {
    let mut theta0 = arc.theta0;
    let mut theta1 = arc.theta1;
    if theta1 < theta0 {
        std::mem::swap(&mut theta0, &mut theta1);
    }
    // Don't fatten a thin branch. 0.01 rad is a whole block at these radii.
    let span = (theta1 - theta0).max(0.0002);
    let segs = ((span / 0.09).ceil() as usize).clamp(2, 96);
    let y0 = arc.y;
    let y1 = arc.y + arc.height.max(0.01);
    let mut pts = Vec::with_capacity((segs + 1) * 2);
    for s in 0..=segs {
        let t = theta0 + span * (s as f32 / segs as f32);
        pts.push(coords::world_polar(arc.r0, t, y0));
        pts.push(coords::world_polar(arc.r1, t, y1));
    }
    let mut min = pts[0];
    let mut max = pts[0];
    for p in &pts {
        min = min.min(*p);
        max = max.max(*p);
    }
    min.y = min.y.min(y0);
    max.y = max.y.max(y1);
    let center = (min + max) * 0.5;
    let size = (max - min).max(Vec3::splat(0.02));
    // Rebuild a proper quad mesh in local space so the picker AABB matches.
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    let to_local = |p: Vec3| (p - center) / size;
    let mut ring = Vec::with_capacity(segs + 1);
    for s in 0..=segs {
        let t = theta0 + span * (s as f32 / segs as f32);
        // Ground points in the layout plane; heights are added below.
        let inner = [arc.r0 * t.cos(), arc.r0 * t.sin()];
        let outer = [arc.r1 * t.cos(), arc.r1 * t.sin()];
        ring.push((inner, outer));
    }
    let push_quad = |positions: &mut Vec<[f32; 3]>,
                     normals: &mut Vec<[f32; 3]>,
                     uvs: &mut Vec<[f32; 2]>,
                     indices: &mut Vec<u32>,
                     quad: [Vec3; 4]| {
        let n = (quad[1] - quad[0]).cross(quad[2] - quad[0]).normalize_or_zero();
        let base = positions.len() as u32;
        for p in quad {
            let l = to_local(p);
            positions.push([l.x, l.y, l.z]);
            normals.push([n.x, n.y, n.z]);
            uvs.push([0.0, 0.0]);
        }
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    for s in 0..segs {
        let (i0, o0) = ring[s];
        let (i1, o1) = ring[s + 1];
        let b0 = coords::world(i0[0], i0[1], y0);
        let b1 = coords::world(o0[0], o0[1], y0);
        let b2 = coords::world(i1[0], i1[1], y0);
        let b3 = coords::world(o1[0], o1[1], y0);
        let t0 = coords::world(i0[0], i0[1], y1);
        let t1 = coords::world(o0[0], o0[1], y1);
        let t2 = coords::world(i1[0], i1[1], y1);
        let t3 = coords::world(o1[0], o1[1], y1);
        push_quad(&mut positions, &mut normals, &mut uvs, &mut indices, [t0, t2, t3, t1]);
        push_quad(&mut positions, &mut normals, &mut uvs, &mut indices, [b0, b1, b3, b2]);
        push_quad(&mut positions, &mut normals, &mut uvs, &mut indices, [b0, t0, t2, b2]);
        push_quad(&mut positions, &mut normals, &mut uvs, &mut indices, [b1, b3, t3, t1]);
    }
    let (i0, o0) = ring[0];
    let (i1, o1) = ring[segs];
    push_quad(
        &mut positions,
        &mut normals,
        &mut uvs,
        &mut indices,
        [
            coords::world(i0[0], i0[1], y0),
            coords::world(o0[0], o0[1], y0),
            coords::world(o0[0], o0[1], y1),
            coords::world(i0[0], i0[1], y1),
        ],
    );
    push_quad(
        &mut positions,
        &mut normals,
        &mut uvs,
        &mut indices,
        [
            coords::world(i1[0], i1[1], y1),
            coords::world(o1[0], o1[1], y1),
            coords::world(o1[0], o1[1], y0),
            coords::world(i1[0], i1[1], y0),
        ],
    );
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    (mesh, center, size)
}

fn spawn_arc_cursor(commands: &mut Commands, cube: Handle<Mesh>, mat: Handle<StandardMaterial>, arc: &layout::ArcGeom) {
    let bar = layout::cursor_bar();
    let dr = (arc.r1 - arc.r0).abs() * bar;
    let dth = (arc.theta1 - arc.theta0).abs() * bar;
    let dy = arc.height.max(0.01) * bar;
    let thick = ((arc.r1 - arc.r0).abs() * 0.015).clamp(0.012, 0.05);
    for (r, sgn_r) in [(arc.r0, 1.0_f32), (arc.r1, -1.0)] {
        for (th, sgn_th) in [(arc.theta0, 1.0_f32), (arc.theta1, -1.0)] {
            for (y, sgn_y) in [(arc.y, 1.0_f32), (arc.y + arc.height, -1.0)] {
                let p = coords::world_polar(r, th, y);
                let radial = coords::world(th.cos(), th.sin(), 0.0) * (dr * sgn_r);
                let tangent = coords::world_polar(r, th + dth * sgn_th, y);
                spawn_segment(commands, cube.clone(), mat.clone(), p, p + radial, thick);
                spawn_segment(commands, cube.clone(), mat.clone(), p, tangent, thick);
                spawn_segment(commands, cube.clone(), mat.clone(), p, p + coords::world(0.0, 0.0, dy * sgn_y), thick);
            }
        }
    }
}

fn spawn_cursor(
    commands: &mut Commands,
    cube: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    translation: Vec3,
    scale: Vec3,
    yaw: f32,
) {
    let yaw_q = coords::yaw(yaw);
    let half = scale * 0.52;
    let c0 = translation - half;
    let c1 = translation + half;
    let bar = (c1 - c0) * layout::cursor_bar();
    let thick = (scale.x.min(scale.y).min(scale.z) * 0.04).clamp(0.01, 0.05);
    for c in 0..8 {
        let (px, dx) = if c & 1 != 0 { (c1.x, -bar.x) } else { (c0.x, bar.x) };
        let (py, dy) = if c & 2 != 0 { (c1.y, -bar.y) } else { (c0.y, bar.y) };
        let (pz, dz) = if c & 4 != 0 { (c1.z, -bar.z) } else { (c0.z, bar.z) };
        let p = translation + yaw_q * (Vec3::new(px, py, pz) - translation);
        spawn_segment(commands, cube.clone(), mat.clone(), p, p + yaw_q * Vec3::new(dx, 0.0, 0.0), thick);
        spawn_segment(commands, cube.clone(), mat.clone(), p, p + yaw_q * Vec3::new(0.0, dy, 0.0), thick);
        spawn_segment(commands, cube.clone(), mat.clone(), p, p + yaw_q * Vec3::new(0.0, 0.0, dz), thick);
    }
}

pub fn arc_focus(arc: &layout::ArcGeom) -> (Vec3, Vec3) {
    let mid = (arc.theta0 + arc.theta1) * 0.5;
    let span = (arc.theta1 - arc.theta0).abs().max(0.02);
    let r = (arc.r0 + arc.r1) * 0.5;
    let translation = coords::world_polar(r, mid, arc.y + arc.height * 0.5);
    let scale = coords::size((r * span).max(0.05), (arc.r1 - arc.r0).abs().max(0.05), arc.height.max(0.05));
    (translation, scale)
}
