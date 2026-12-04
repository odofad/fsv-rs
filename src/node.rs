// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the node and geometry records. It is derived from fsv common.h and geometry.h:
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

use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeType {
    Directory,
    File,
    Symlink,
    Fifo,
    Socket,
    Char,
    Block,
    Unknown,
}

/// MapV rectangle in the original fsv units.
/// x/y come from sqrt(bytes). Height is 384 for a directory and 128 for a file.
/// The renderer scales this. Do not bake a gap or a camera scale in here.
#[derive(Debug, Clone, Copy)]
pub struct MapGeom {
    pub c0x: f64,
    pub c0y: f64,
    pub c1x: f64,
    pub c1y: f64,
    pub height: f64,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub subtree_size: u64,
    pub mtime: Option<SystemTime>,
    pub kind: NodeType,
    pub children: Vec<Node>,
    pub expanded: bool,
    /// 0 collapsed, 1 open. TreeV eases this; the layout reads it.
    pub deployment: f32,
    pub map: Option<MapGeom>,
}

impl Node {
    pub fn new(name: String, path: PathBuf, kind: NodeType) -> Self {
        Self {
            name,
            path,
            size: 0,
            subtree_size: 0,
            mtime: None,
            kind,
            children: Vec::new(),
            expanded: true,
            deployment: 1.0,
            map: None,
        }
    }

    pub fn is_dir(&self) -> bool {
        matches!(self.kind, NodeType::Directory)
    }
}
