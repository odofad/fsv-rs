// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the file system scan. It is derived from fsv scanfs.c:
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

use crate::node::{Node, NodeType};
use jwalk::WalkDir;
use std::collections::HashMap;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};

/// Whether the scan goes into other file systems mounted inside the tree.
/// README exception "One file system": fsv's scanfs.c always does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mounts {
    /// Stay on the root's file system. A mount point is an empty directory.
    #[default]
    Stay,
    /// Go into every mount, as upstream does.
    Cross,
}

pub fn scan(root: &Path, mounts: Mounts) -> Result<Node, std::io::Error> {
    // The real path, as scanfs.c gets it from getcwd after chdir: "." and
    // ".." get their names, and every path in the tree is absolute.
    let root = &std::fs::canonicalize(root)?;
    let mut nodes: HashMap<PathBuf, Node> = HashMap::new();

    let walk = WalkDir::new(root).sort(true);
    let walk = match mounts {
        Mounts::Cross => walk,
        Mounts::Stay => {
            let root_dev = std::fs::metadata(root)?.dev();
            walk.process_read_dir(move |_, _, _, children| {
                for entry in children.iter_mut().flatten() {
                    let other_fs = entry.metadata().is_ok_and(|m| m.dev() != root_dev);
                    if entry.file_type().is_dir() && other_fs {
                        // Listed, but not read.
                        entry.read_children_path = None;
                    }
                }
            })
        }
    };

    for entry in walk {
        let entry = entry?;
        let path = entry.path();

        let ft = entry.file_type();
        let kind = if ft.is_dir() {
            NodeType::Directory
        } else if ft.is_symlink() {
            NodeType::Symlink
        } else if ft.is_fifo() {
            NodeType::Fifo
        } else if ft.is_socket() {
            NodeType::Socket
        } else if ft.is_char_device() {
            NodeType::Char
        } else if ft.is_block_device() {
            NodeType::Block
        } else if ft.is_file() {
            NodeType::File
        } else {
            NodeType::Unknown
        };

        let metadata = entry.metadata().ok();
        let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
        let mtime = metadata.and_then(|m| m.modified().ok());

        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();

        let mut node = Node::new(name, path.clone(), kind);
        node.size = size;
        node.mtime = mtime;
        // Collapsed by default; root will be expanded later
        node.expanded = false;
        node.deployment = 0.0;

        nodes.insert(path, node);
    }

    let mut children_map: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    let all_paths: Vec<PathBuf> = nodes.keys().cloned().collect();

    for path in &all_paths {
        if let Some(parent_path) = path.parent() {
            if nodes.contains_key(parent_path) {
                children_map.entry(parent_path.to_path_buf()).or_default().push(path.clone());
            }
        }
    }

    fn build(path: &Path, nodes: &mut HashMap<PathBuf, Node>, children_map: &HashMap<PathBuf, Vec<PathBuf>>) -> Node {
        let mut node = nodes.remove(path).expect("node exists");
        if let Some(child_paths) = children_map.get(path) {
            for child_path in child_paths {
                let child = build(child_path, nodes, children_map);
                node.children.push(child);
            }
        }
        node
    }

    let mut root_node = build(root, &mut nodes, &children_map);
    root_node.expanded = true;
    root_node.deployment = 1.0;

    compute_subtree_size(&mut root_node);
    sort_children(&mut root_node);

    Ok(root_node)
}

fn sort_children(node: &mut Node) {
    node.children.sort_by(|a, b| {
        let a_dir = a.is_dir();
        let b_dir = b.is_dir();
        match (a_dir, b_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => b.subtree_size.cmp(&a.subtree_size).then(a.name.cmp(&b.name)),
        }
    });
    for child in &mut node.children {
        sort_children(child);
    }
}

fn compute_subtree_size(node: &mut Node) -> u64 {
    let mut total = node.size;
    for child in &mut node.children {
        total += compute_subtree_size(child);
    }
    node.subtree_size = total;
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    /// /dev/pts is a file system of its own inside /dev on Linux. Staying on
    /// one file system lists it as an empty directory; crossing reads it.
    #[test]
    fn a_mount_point_is_empty_unless_crossing() {
        let dev = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
        let (top, mount) = (Path::new("/dev"), Path::new("/dev/pts"));
        if dev(top).is_none() || dev(mount).is_none() || dev(top) == dev(mount) {
            eprintln!("skipped: /dev/pts is not a separate file system here");
            return;
        }
        let stay = scan(top, Mounts::Stay).expect("scan /dev");
        assert!(stay.find(mount).expect("the mount point is listed").children.is_empty());
        let cross = scan(top, Mounts::Cross).expect("scan /dev");
        assert!(!cross.find(mount).expect("listed").children.is_empty(), "/dev/pts holds at least ptmx");
    }

    #[test]
    fn the_root_has_its_real_name_and_path() {
        let root = scan(Path::new("tests/c-reference/upstream/.."), Mounts::Stay).expect("scan");
        assert_eq!(root.name, "c-reference");
        assert!(root.path.is_absolute());
        assert!(root.children.iter().all(|c| c.path.starts_with(&root.path)));
    }
}
