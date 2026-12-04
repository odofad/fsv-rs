// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds what MapV and TreeV share: the pieces a layout returns. It is derived from fsv geometry.c:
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

//! A layout turns the tree into pieces in the C frame: boxes (MapV blocks
//! and TreeV leaves) and arcs (TreeV platforms and wires). `mapv` and
//! `treev` hold the two modes.

mod mapv;
mod treev;

pub use mapv::{build_mapv, folder_outline, View};
// The reference tests read TreeV before the view scale, and the Tall files cap.
#[cfg(test)]
pub(crate) use treev::{tall_file_cap, treev_place};

use crate::node::{Node, NodeType};

const GOLDEN: f64 = 1.618033988749895;

#[derive(Debug, Clone)]
pub struct BoxGeom {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub width: f32,
    pub depth: f32,
    pub height: f32,
    pub kind: NodeType,
    pub name: String,
    pub path: std::path::PathBuf,
    /// Expanded directory pad. Drawn dark so the blocks on it read separately.
    pub floor: bool,
    /// Top-face inset, as a fraction of width and depth. From mapv_side_slant_ratios.
    pub slant_x: f32,
    pub slant_y: f32,
    /// Folder outline. Collapsed directories only.
    pub folder: bool,
    /// Name laid on the top face.
    pub label: bool,
    /// Flat X. An opened directory leaves this on its parent.
    pub x_mark: bool,
    /// Yaw around the up axis, radians. MapV leaves this at 0.
    pub yaw: f32,
    /// Uniform scale about `anchor` while a directory is opening or closing.
    /// 1 means the block is already where it belongs.
    pub grow: f32,
    /// Point the grow is around, in the layout frame: x, y, z up.
    pub anchor: [f32; 3],
    /// File age, 0 oldest to 1 newest. Directories stay None: color.c
    /// keeps their type color even in timestamp mode.
    pub age: Option<f32>,
}

#[derive(Debug, Clone, Copy)]
pub enum LayoutMode {
    MapV,
    TreeV,
}

/// Annular sector. TreeV platforms and the dark red branches.
#[derive(Debug, Clone)]
pub struct ArcGeom {
    pub r0: f32,
    pub r1: f32,
    pub theta0: f32,
    pub theta1: f32,
    pub y: f32,
    pub height: f32,
    pub path: std::path::PathBuf,
    pub name: String,
    pub branch: bool,
    pub label: bool,
    pub grow: f32,
    /// Point the grow is around, in the layout frame: x, y, z up.
    pub anchor: [f32; 3],
}

pub struct LayoutResult {
    pub boxes: Vec<BoxGeom>,
    pub arcs: Vec<ArcGeom>,
    /// Camera distance for the first TreeV view. MapV ignores it.
    pub span: f32,
    /// Point the TreeV camera looks at, in the layout frame. MapV leaves this at the origin.
    pub focus: [f32; 3],
    /// World units per original unit: the view scale. The camera's limits
    /// are in original units, as in camera.c.
    pub unit: f32,
}

pub fn layout(root: &mut Node, mode: LayoutMode) -> LayoutResult {
    let mut oldest = u64::MAX;
    let mut newest = 0u64;
    mtime_span(root, &mut oldest, &mut newest);
    if oldest == u64::MAX {
        oldest = 0;
    }
    let span = (oldest, newest);
    match mode {
        LayoutMode::MapV => {
            build_mapv(root);
            mapv::emit_mapv(root, &View::default(), span)
        }
        LayoutMode::TreeV => treev::treev_layout(root, span),
    }
}

fn mtime_span(node: &Node, oldest: &mut u64, newest: &mut u64) {
    if !node.is_dir() {
        if let Some(t) = node.mtime {
            if let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) {
                let s = d.as_secs();
                *oldest = (*oldest).min(s);
                *newest = (*newest).max(s);
            }
        }
    }
    for child in &node.children {
        mtime_span(child, oldest, newest);
    }
}

/// color.c time_color: directories are not aged. Files run from the
/// oldest mtime in the tree to the newest. The original default window
/// is one week, which paints an archive all one color.
fn file_age(node: &Node, oldest: u64, newest: u64) -> Option<f32> {
    if node.is_dir() {
        return None;
    }
    let t = node.mtime?;
    let s = t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    if newest <= oldest {
        return Some(1.0);
    }
    Some(((s.saturating_sub(oldest)) as f32 / (newest - oldest) as f32).clamp(0.0, 1.0))
}

/// Corner-bracket length, as a fraction of the box. From mapv_gldraw_cursor.
pub fn cursor_bar() -> f32 {
    let t = GOLDEN as f32 - 1.0;
    t * t * t * t
}
