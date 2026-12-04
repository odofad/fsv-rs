// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the node colors. It is derived from fsv color.c:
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

//! Node colors: by type, by age, or by wildcard group. Directories keep
//! their type color in every mode, as color.c does.

use bevy::prelude::*;

use crate::node;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    Type,
    Age,
    Wild,
}

pub fn color_for_kind(kind: &node::NodeType) -> Color {
    // Directory, file, and symlink keep the colors this port already uses.
    // The rest are color.c default_nodetype_colors.
    match kind {
        node::NodeType::Directory => Color::srgb(0.3, 0.6, 1.0),
        node::NodeType::File => Color::srgb(0.9, 0.8, 0.3),
        node::NodeType::Symlink => Color::srgb(1.0, 0.5, 0.8),
        node::NodeType::Fifo => Color::srgb(0.0, 1.0, 0.0),
        node::NodeType::Socket => Color::srgb(1.0, 0.5, 0.0),
        node::NodeType::Char => Color::srgb(0.0, 1.0, 1.0),
        node::NodeType::Block => Color::srgb(0.3, 0.63, 1.0),
        node::NodeType::Unknown => Color::srgb(1.0, 0.0, 0.0),
    }
}

/// color.c wpattern_color, the built-in groups. Directories stay a type color.
/// `*.jpg` does not match `.jpg` or `*.JPG`.
pub fn wild_color(name: &str, kind: &node::NodeType) -> Color {
    if matches!(kind, node::NodeType::Directory) {
        return color_for_kind(kind);
    }
    const GROUPS: &[(&str, &[&str])] = &[
        ("#FF3333", &["*.arj", "*.gz", "*.lzh", "*.tar", "*.tgz", "*.z", "*.zip", "*.Z"]),
        ("#FF33FF", &["*.gif", "*.jpg", "*.png", "*.ppm", "*.tga", "*.tif", "*.xpm"]),
        ("#FFFFFF", &["*.au", "*.mov", "*.mp3", "*.mpg", "*.wav"]),
    ];
    for (hex, pats) in GROUPS {
        if pats.iter().any(|pat| wild_match(pat, name)) {
            return hex_color(hex);
        }
    }
    Color::srgb(1.0, 1.0, 0.627)
}

fn hex_color(hex: &str) -> Color {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    Color::srgb(((n >> 16) & 255) as f32 / 255.0, ((n >> 8) & 255) as f32 / 255.0, (n & 255) as f32 / 255.0)
}

fn wild_match(pat: &str, name: &str) -> bool {
    fn go(p: &[u8], n: &[u8], leading: bool) -> bool {
        if p.is_empty() {
            return n.is_empty();
        }
        match p[0] {
            b'*' => {
                if leading && n.first() == Some(&b'.') {
                    return false;
                }
                let rest = &p[1..];
                if go(rest, n, false) {
                    return true;
                }
                for i in 1..=n.len() {
                    if go(rest, &n[i..], false) {
                        return true;
                    }
                }
                false
            }
            b'?' => {
                if n.is_empty() || (leading && n[0] == b'.') {
                    return false;
                }
                go(&p[1..], &n[1..], false)
            }
            c => {
                if n.is_empty() || n[0] != c {
                    return false;
                }
                go(&p[1..], &n[1..], false)
            }
        }
    }
    go(pat.as_bytes(), name.as_bytes(), true)
}

/// color.c rainbow_color(1 - x). Old files sit at the blue end, new ones at red.
pub fn age_color(age: f32) -> Color {
    let hue = (1.0 - age.clamp(0.0, 1.0)) * 270.0;
    Color::hsl(hue, 0.78, 0.55)
}
