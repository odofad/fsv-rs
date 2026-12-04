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

use std::path::{Path, PathBuf};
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

    /// The node at `path`, searching this node and everything below it.
    pub fn find(&self, path: &Path) -> Option<&Node> {
        if self.path == path {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.find(path))
    }

    /// The node at `path`, for changing it.
    pub fn find_mut(&mut self, path: &Path) -> Option<&mut Node> {
        if self.path == path {
            return Some(self);
        }
        self.children.iter_mut().find_map(|child| child.find_mut(path))
    }

    /// True when `path` is a directory that is open.
    pub fn is_open_dir(&self, path: &Path) -> bool {
        self.find(path).is_some_and(|node| node.is_dir() && node.expanded)
    }

    /// Opens or closes the directory at `path`. A file is left as it is.
    pub fn set_expanded(&mut self, path: &Path, open: bool) {
        if let Some(node) = self.find_mut(path).filter(|node| node.is_dir()) {
            node.expanded = open;
        }
    }

    /// Sets how far the directory at `path` is open, 0 to 1.
    pub fn set_deployment(&mut self, path: &Path, value: f32) {
        if let Some(node) = self.find_mut(path) {
            node.deployment = value;
        }
    }
}

impl NodeType {
    /// Short name for lists: `dir`, `file`, `link` and so on.
    pub fn short_name(&self) -> &'static str {
        match self {
            NodeType::Directory => "dir",
            NodeType::File => "file",
            NodeType::Symlink => "link",
            NodeType::Fifo => "fifo",
            NodeType::Socket => "sock",
            NodeType::Char => "char",
            NodeType::Block => "block",
            NodeType::Unknown => "?",
        }
    }

    /// Full name for the properties window.
    pub fn name(&self) -> &'static str {
        match self {
            NodeType::Directory => "Directory",
            NodeType::File => "File",
            NodeType::Symlink => "Symlink",
            NodeType::Fifo => "Named pipe",
            NodeType::Socket => "Socket",
            NodeType::Char => "Character device",
            NodeType::Block => "Block device",
            NodeType::Unknown => "Unknown",
        }
    }
}

/// `--print`: the tree as text, one node per line.
pub fn print_tree(node: &Node, depth: usize) {
    let indent = "  ".repeat(depth);
    let kind = node.kind.short_name();
    let exp = if node.expanded { "+" } else { "-" };
    println!("{}{} [{}] {} size={} subtree={}", indent, node.name, kind, exp, node.size, node.subtree_size);
    for child in &node.children {
        print_tree(child, depth + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Node {
        let mut root = Node::new("root".into(), "root".into(), NodeType::Directory);
        let mut docs = Node::new("docs".into(), "root/docs".into(), NodeType::Directory);
        docs.expanded = false;
        docs.children.push(Node::new("notes".into(), "root/docs/notes".into(), NodeType::File));
        root.children.push(docs);
        root
    }

    #[test]
    fn find_reaches_any_depth_and_misses_cleanly() {
        let root = tree();
        assert_eq!(root.find(Path::new("root/docs/notes")).map(|n| n.name.as_str()), Some("notes"));
        assert!(root.find(Path::new("root/nothing")).is_none());
    }

    #[test]
    fn a_file_cannot_be_opened() {
        let mut root = tree();
        root.set_expanded(Path::new("root/docs/notes"), true);
        let notes = root.find(Path::new("root/docs/notes")).expect("notes is in the tree");
        assert!(notes.expanded, "Node::new starts expanded; set_expanded leaves a file alone");
        root.set_expanded(Path::new("root/docs"), true);
        assert!(root.is_open_dir(Path::new("root/docs")));
        assert!(!root.is_open_dir(Path::new("root/docs/notes")));
    }
}
