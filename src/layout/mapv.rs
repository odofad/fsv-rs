// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the MapV layout. It is derived from fsv geometry.c:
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

//! MapV: `mapv_init` and `mapv_init_recursive`, then the boxes the
//! renderer draws, in world units.

use super::{file_age, BoxGeom, LayoutResult, GOLDEN};
use crate::node::{MapGeom, Node, NodeType};

/// MapV constants from fsv geometry.c.
const DIR_HEIGHT: f64 = 384.0;

const LEAF_HEIGHT: f64 = 128.0;

const BORDER_PROPORTION: f64 = 0.01;

const ROOT_ASPECT: f64 = 1.2;

const DIR_SLANT: f64 = 0.032;

/// How the renderer turns original units into the world.
/// None of this is written back onto the node.
#[derive(Debug, Clone, Copy)]
pub struct View {
    /// World width of the root rectangle.
    pub target_width: f64,
    /// If the true directory height would be thinner than this, stretch Z only.
    /// `0.0` keeps the original proportion.
    pub min_dir_height: f64,
    /// Fraction of each drawn block left empty. `0.0` is the original, blocks touching.
    pub gap: f64,
}

impl Default for View {
    fn default() -> Self {
        Self {
            target_width: 20.0,
            min_dir_height: 0.0,
            // The packer already leaves the C border. No second gap.
            gap: 0.0,
        }
    }
}

/// MapV block size. A child is at least 256 bytes. A directory adds the
/// subtree without counting itself twice.
fn map_child_bytes(node: &Node) -> f64 {
    let own = node.size.max(256) as f64;
    if node.is_dir() {
        own + node.subtree_size.saturating_sub(node.size) as f64
    } else {
        own
    }
}

fn side_slant(kind: &NodeType) -> f64 {
    match kind {
        NodeType::Directory => 0.032,
        NodeType::File => 0.064,
        NodeType::Symlink => 0.333,
        NodeType::Fifo | NodeType::Socket | NodeType::Char | NodeType::Block | NodeType::Unknown => 0.0,
    }
}

/// Fill `node.map` for the root and every descendant. Original units only.
pub fn build_mapv(root: &mut Node) {
    // mapv_init sizes the root from the real byte count. The 256-byte floor
    // applies to children only.
    let bytes = (root.subtree_size.max(1)) as f64;
    let root_d = (bytes / ROOT_ASPECT).sqrt();
    let root_w = ROOT_ASPECT * root_d;
    root.map = Some(MapGeom {
        c0x: -0.5 * root_w,
        c0y: -0.5 * root_d,
        c1x: 0.5 * root_w,
        c1y: 0.5 * root_d,
        height: DIR_HEIGHT,
    });
    pack_children(root);
}

struct Placed {
    index: usize,
    geom: MapGeom,
}

struct Block {
    index: usize,
    area: f64,
    bytes: f64,
}

fn pack_children(dir: &mut Node) {
    let placed = pack_rects(dir);
    for placed in placed {
        let child = &mut dir.children[placed.index];
        child.map = Some(placed.geom);
        if child.is_dir() {
            pack_children(child);
        }
    }
}

/// `mapv_init_recursive`. Rows across the full width, children in scan order.
/// The C source leaves the "optimize the layout" pass empty.
fn pack_rects(dir: &Node) -> Vec<Placed> {
    let Some(parent) = dir.map else {
        return Vec::new();
    };
    if dir.children.is_empty() {
        return Vec::new();
    }

    let mut dims_x = parent.c1x - parent.c0x;
    let mut dims_y = parent.c1y - parent.c0y;
    dims_x -= 2.0 * parent.height.min(DIR_SLANT * dims_x);
    dims_y -= 2.0 * parent.height.min(DIR_SLANT * dims_y);
    if dims_x <= 1.0 || dims_y <= 1.0 {
        return Vec::new();
    }
    let nominal = (BORDER_PROPORTION * (dims_x * dims_y).sqrt()).min(dims_x.min(dims_y) / 3.0);
    dims_x -= nominal;
    dims_y -= nominal;
    if dims_x <= 1.0 || dims_y <= 1.0 {
        return Vec::new();
    }
    let dir_area = dims_x * dims_y;

    let mut blocks: Vec<Block> = Vec::with_capacity(dir.children.len());
    let mut total_area = 0.0;
    for (index, child) in dir.children.iter().enumerate() {
        let bytes = map_child_bytes(child);
        let area = (bytes.sqrt() + nominal).powi(2);
        total_area += area;
        blocks.push(Block { index, area, bytes });
    }
    if total_area <= 0.0 {
        return Vec::new();
    }
    let scale = dir_area / total_area;
    for block in &mut blocks {
        block.area *= scale;
    }

    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row: Vec<usize> = Vec::new();
    let mut row_area = 0.0;
    for (n, block) in blocks.iter().enumerate() {
        if row.is_empty() {
            row_area = 0.0;
        }
        row.push(n);
        row_area += block.area;
        let by = row_area / dims_x;
        let bx = block.area / by;
        if bx / by < 1.0 {
            rows.push(std::mem::take(&mut row));
            row_area = 0.0;
        }
    }
    if !row.is_empty() {
        rows.push(row);
    }

    let cx = (parent.c0x + parent.c1x) * 0.5;
    let cy = (parent.c0y + parent.c1y) * 0.5;
    let mut pos_y = cy + 0.5 * dims_y;
    let mut placed = Vec::with_capacity(blocks.len());
    for row in &rows {
        let area: f64 = row.iter().map(|&i| blocks[i].area).sum();
        let by = area / dims_x;
        let mut pos_x = cx + 0.5 * dims_x;
        for &i in row {
            let block = &blocks[i];
            let bx = block.area / by;
            let node_area = scale * block.bytes;
            let k = bx + by;
            let disc = k * k - 4.0 * (block.area - node_area);
            let border = if disc > 0.0 { 0.25 * (k - disc.sqrt()) } else { 0.0 };
            let child = &dir.children[block.index];
            let height = if child.is_dir() { DIR_HEIGHT } else { LEAF_HEIGHT };
            placed.push(Placed {
                index: block.index,
                geom: MapGeom {
                    c0x: pos_x - bx + border,
                    c0y: pos_y - by + border,
                    c1x: pos_x - border,
                    c1y: pos_y - border,
                    height,
                },
            });
            pos_x -= bx;
        }
        pos_y -= by;
    }
    placed
}

pub(super) fn emit_mapv(root: &Node, view: &View, span: (u64, u64)) -> LayoutResult {
    let mut boxes = Vec::new();
    let Some(root_geom) = root.map else {
        return LayoutResult {
            boxes,
            arcs: Vec::new(),
            span: view.target_width as f32,
            focus: [0.0, 0.0, 0.0],
            unit: 1.0,
        };
    };

    let root_w = (root_geom.c1x - root_geom.c0x).max(1.0);
    let xy = view.target_width / root_w;
    let mut z_scale = xy;
    if view.min_dir_height > 0.0 {
        let dir_h = DIR_HEIGHT * xy;
        if dir_h < view.min_dir_height {
            z_scale = view.min_dir_height / DIR_HEIGHT;
        }
    }

    // The base ignores the gap, so one scale serves the root and its children.
    let scale = MapvScale { xy, z_scale, gap: view.gap, span };
    push_box(root, 0.0, BoxRole::Base, &scale, &mut boxes);
    emit_children(root, 0.0, &scale, &mut boxes);

    LayoutResult { boxes, arcs: Vec::new(), span: view.target_width as f32, focus: [0.0, 0.0, 0.0], unit: xy as f32 }
}

/// How MapV's original units become world units, and what every box needs.
#[derive(Clone, Copy)]
struct MapvScale {
    xy: f64,
    z_scale: f64,
    gap: f64,
    span: (u64, u64),
}

/// The root's base, or a node on it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BoxRole {
    Base,
    Child,
}

fn emit_children(dir: &Node, z0: f64, scale: &MapvScale, out: &mut Vec<BoxGeom>) {
    let Some(geom) = dir.map else {
        return;
    };
    if !dir.expanded {
        return;
    }
    let child_z = z0 + geom.height;
    for child in &dir.children {
        push_box(child, child_z, BoxRole::Child, scale, out);
        if child.is_dir() {
            emit_children(child, child_z, scale, out);
        }
    }
}

fn push_box(node: &Node, z0: f64, role: BoxRole, scale: &MapvScale, out: &mut Vec<BoxGeom>) {
    let is_base = role == BoxRole::Base;
    let MapvScale { xy, z_scale, gap, span } = *scale;
    let Some(geom) = node.map else {
        return;
    };
    // Children are packed into this rectangle. Shrinking an open directory
    // would leave them hanging off the sides.
    let open_dir = node.is_dir() && node.expanded;
    let draw_gap = if is_base || open_dir { 0.0 } else { gap };

    let full_w = geom.c1x - geom.c0x;
    let full_d = geom.c1y - geom.c0y;
    let k = side_slant(&node.kind);
    // Same inset the packer used, in original units. Do not recompute it
    // from the stretched world height or the top face moves out from under
    // the children.
    let slant_x = (geom.height.min(k * full_w) / full_w).clamp(0.0, 0.45) as f32;
    let slant_y = (geom.height.min(k * full_d) / full_d).clamp(0.0, 0.45) as f32;

    let mut c0x = geom.c0x;
    let mut c0y = geom.c0y;
    let mut c1x = geom.c1x;
    let mut c1y = geom.c1y;
    if draw_gap > 0.0 {
        let ix = (full_w * draw_gap * 0.5).min(full_w * 0.46);
        let iy = (full_d * draw_gap * 0.5).min(full_d * 0.46);
        c0x += ix;
        c1x -= ix;
        c0y += iy;
        c1y -= iy;
    }
    let w = c1x - c0x;
    let d = c1y - c0y;
    if w < 1e-6 || d < 1e-6 || geom.height <= 0.0 {
        return;
    }
    let collapsed_dir = node.is_dir() && !node.expanded;
    out.push(BoxGeom {
        x: ((c0x + c1x) * 0.5 * xy) as f32,
        y: ((c0y + c1y) * 0.5 * xy) as f32,
        z: ((z0 + geom.height * 0.5) * z_scale) as f32,
        width: (w * xy) as f32,
        depth: (d * xy) as f32,
        height: (geom.height * z_scale) as f32,
        kind: node.kind.clone(),
        name: node.name.clone(),
        path: node.path.clone(),
        floor: is_base || open_dir,
        slant_x,
        slant_y,
        folder: collapsed_dir && !is_base,
        label: !is_base && !node.name.is_empty() && (collapsed_dir || !node.is_dir()),
        x_mark: false,
        yaw: 0.0,
        grow: 1.0,
        anchor: [0.0, 0.0, 0.0],
        age: file_age(node, span.0, span.1),
    });
}

/// Folder outline on the top face, in unit-box space (-0.5..0.5).
/// Port of mapv_gldraw_folder. `ox`/`oy` are the slant insets.
pub fn folder_outline(ox: f32, oy: f32) -> Vec<[f32; 2]> {
    let hw = 0.5 - ox;
    let hd = 0.5 - oy;
    let dims_x = hw * 2.0;
    let dims_y = hd * 2.0;
    let border = 0.0625 * dims_x.min(dims_y);
    let c0x = -hw + border;
    let c0y = -hd + border;
    let c1x = hw - border;
    let c1y = hd - border;
    let tab_x = c1x - (GOLDEN as f32 - 1.0) * (c1x - c0x);
    let tab_y = c1y - border;
    vec![
        [c0x, c0y],
        [c0x, tab_y],
        [c0x + border, c1y],
        [tab_x - border, c1y],
        [tab_x, tab_y],
        [c1x, tab_y],
        [c1x, c0y],
        [c0x, c0y],
    ]
}
