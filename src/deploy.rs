// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the open and close animation. It is derived from fsv colexp.c and animation.c:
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

//! Directories easing open or closed. `deployment` runs from 0 to 1 over
//! half a second; the layout reads it. MapV opens at once.

use std::path::{Path, PathBuf};

use bevy::prelude::*;

use crate::{layout, AppState};

pub struct DeployAnim {
    path: PathBuf,
    from: f32,
    to: f32,
    elapsed: f32,
}

pub fn start_deploy(state: &mut AppState, path: &Path, open: bool) {
    if !state.root.find(path).is_some_and(crate::node::Node::is_dir) {
        return;
    }
    let to = if open { 1.0 } else { 0.0 };
    if !matches!(state.mode, layout::LayoutMode::TreeV) {
        state.root.set_expanded(path, open);
        state.root.set_deployment(path, to);
        state.dirty = true;
        return;
    }
    let current = state.root.find(path).map_or(0.0, |node| node.deployment);
    if open {
        state.root.set_expanded(path, true);
    }
    state.deploys.retain(|d| d.path != path);
    if (current - to).abs() < 0.02 {
        state.root.set_deployment(path, to);
        state.root.set_expanded(path, open);
        state.dirty = true;
        return;
    }
    state.deploys.push(DeployAnim { path: path.to_path_buf(), from: current, to, elapsed: 0.0 });
    state.dirty = true;
}

pub fn step_deploy(time: Res<Time>, mut state: ResMut<AppState>) {
    if state.deploys.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    let mut i = 0;
    while i < state.deploys.len() {
        state.deploys[i].elapsed += dt;
        let elapsed = state.deploys[i].elapsed;
        let from = state.deploys[i].from;
        let to = state.deploys[i].to;
        let path = state.deploys[i].path.clone();
        let p = (elapsed / 0.5).clamp(0.0, 1.0);
        // colexp.c: open is inverse quadratic, close is quadratic. Half a second.
        let eased = if to >= from { 1.0 - (1.0 - p) * (1.0 - p) } else { p * p };
        let v = if p >= 1.0 { to } else { from + (to - from) * eased };
        state.root.set_deployment(&path, v);
        if p >= 1.0 {
            if to < 0.5 {
                state.root.set_expanded(&path, false);
            }
            state.deploys.remove(i);
        } else {
            i += 1;
        }
    }
    state.dirty = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{Node, NodeType};

    fn state() -> AppState {
        let mut root = Node::new("root".into(), "root".into(), NodeType::Directory);
        let mut dir = Node::new("dir".into(), "root/dir".into(), NodeType::Directory);
        dir.expanded = false;
        dir.deployment = 0.0;
        let mut file = Node::new("file".into(), "root/file".into(), NodeType::File);
        file.expanded = false;
        file.deployment = 0.0;
        root.children.extend([dir, file]);
        AppState::new(root, layout::LayoutMode::TreeV, crate::scan::Mounts::Stay)
    }

    #[test]
    fn a_file_does_not_animate() {
        let mut state = state();
        start_deploy(&mut state, Path::new("root/file"), true);
        assert!(state.deploys.is_empty(), "nothing to open");
    }

    #[test]
    fn a_closed_directory_eases_open() {
        let mut state = state();
        start_deploy(&mut state, Path::new("root/dir"), true);
        assert_eq!(state.deploys.len(), 1);
    }
}
