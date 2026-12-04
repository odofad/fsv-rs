// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the TreeV layout. It is derived from fsv geometry.c:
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

//! TreeV: `treev_init`, `treev_arrange` and `treev_build_dir`, laid out in
//! original units by `treev_place` and scaled for the window by
//! `treev_layout`.

use super::{file_age, ArcGeom, BoxGeom, LayoutResult};
use crate::node::Node;

/// TreeV in original units, before the view scale.
/// The reference tests read this; `treev_layout` scales it for the window.
pub(crate) struct TreevPlacement {
    pub boxes: Vec<BoxGeom>,
    pub arcs: Vec<ArcGeom>,
    pub max_r: f64,
}

pub(super) fn treev_layout(root: &Node, span: (u64, u64)) -> LayoutResult {
    let TreevPlacement { mut boxes, mut arcs, max_r } = treev_place(root, span);

    let scale = 18.0 / max_r.max(1.0);
    for b in &mut boxes {
        b.x = (b.x as f64 * scale) as f32;
        b.y = (b.y as f64 * scale) as f32;
        b.z = (b.z as f64 * scale) as f32;
        b.width = (b.width as f64 * scale) as f32;
        b.depth = (b.depth as f64 * scale) as f32;
        b.height = (b.height as f64 * scale) as f32;
    }
    for a in &mut arcs {
        a.r0 = (a.r0 as f64 * scale) as f32;
        a.r1 = (a.r1 as f64 * scale) as f32;
        a.y = (a.y as f64 * scale) as f32;
        a.height = (a.height as f64 * scale) as f32;
    }

    let (focus, span) = treev_frame(&arcs, &boxes);
    LayoutResult { boxes, arcs, span, focus, unit: scale as f32 }
}

/// geometry.c treev_init / treev_arrange / treev_build_dir, in original units.
pub(crate) fn treev_place(root: &Node, span: (u64, u64)) -> TreevPlacement {
    const SPACING_D: f64 = 2048.0;
    const MIN_CORE: f64 = 8192.0;
    const GROW: f64 = 1.25;
    const MIN_ARC: f64 = 90.0;
    const MAX_ARC: f64 = 225.0;

    let mut core = MIN_CORE;
    for _ in 0..24 {
        let (arc, _, sub) = tv_measure(root, core + SPACING_D);
        let width = arc.max(sub);
        if width > MAX_ARC {
            core *= GROW;
        } else if width < MIN_ARC && core > MIN_CORE {
            core = (core / GROW).max(MIN_CORE);
            if core <= MIN_CORE {
                break;
            }
        } else {
            break;
        }
    }

    let mut out = TreevOut { boxes: Vec::new(), arcs: Vec::new(), max_r: core + SPACING_D, span };
    if root.expanded {
        tv_emit(root, core + SPACING_D, core + SPACING_D, 90.0, 0.0, None, &mut out);
    } else {
        let spot = LeafSpot { r0: core, distance: 0.5 * SPACING_D, theta_deg: 90.0, z0: 0.0 };
        tv_leaf(root, &spot, LeafShape::Full, None, &mut out);
    }
    TreevPlacement { boxes: out.boxes, arcs: out.arcs, max_r: out.max_r }
}

/// First TreeV view looks at the root platform, not the empty core.
/// camera.c puts the target on that platform and looks straight down.
fn treev_frame(arcs: &[ArcGeom], boxes: &[BoxGeom]) -> ([f32; 3], f32) {
    let Some(platform) = arcs.iter().find(|arc| !arc.branch) else {
        return ([0.0, 0.0, 0.0], 36.0);
    };
    let r = (platform.r0 + platform.r1) * 0.5;
    let theta = (platform.theta0 + platform.theta1) * 0.5;
    let fx = r * theta.cos();
    let fy = r * theta.sin();
    let fz = platform.y + platform.height * 0.5;
    let mut reach = (platform.r1 - platform.r0).abs();
    reach = reach.max(r * (platform.theta1 - platform.theta0).abs());
    for box_geom in boxes {
        let dx = box_geom.x - fx;
        let dy = box_geom.y - fy;
        let dist = (dx * dx + dy * dy).sqrt() + box_geom.width.max(box_geom.depth);
        reach = reach.max(dist);
    }
    ([fx, fy, fz], reach.max(platform.height).max(1.0))
}

fn tv_half_deg(width: f64, radius: f64) -> f64 {
    (180.0 * width / std::f64::consts::PI) / radius.max(1.0) * 0.5
}

/// Adds an annular sector for `p`'s directory: `r` inner and outer radius,
/// `deg` start and end angle in degrees, standing on `p`'s floor.
fn push_arc(out: &mut TreevOut, p: &Platform, kind: ArcKind, r: (f64, f64), deg: (f64, f64), height: f64) {
    let (grow, anchor) = p.grow.unwrap_or((1.0, [0.0, 0.0, 0.0]));
    out.arcs.push(ArcGeom {
        r0: r.0 as f32,
        r1: r.1 as f32,
        theta0: deg.0.to_radians() as f32,
        theta1: deg.1.to_radians() as f32,
        y: p.z0 as f32,
        height: height as f32,
        path: p.node.path.clone(),
        name: p.node.name.clone(),
        branch: matches!(kind, ArcKind::Branch),
        label: matches!(kind, ArcKind::Platform),
        grow,
        anchor,
    });
}

/// treev_arrange_recursive with treev_reshape_platform: a platform's arc
/// width, its estimated depth, and the arc its open subdirectories take,
/// all at the estimated inner radius `r0_est`. The C arranges with the
/// estimate; treev_build_dir finds the real depth only while drawing,
/// after the arcs are fixed. A collapsed directory adds no arc.
fn tv_measure(node: &Node, r0_est: f64) -> (f64, f64, f64) {
    if !node.is_dir() || !node.expanded {
        return (0.0, 0.0, 0.0);
    }
    let (est_depth, arc) = tv_reshape(node.children.len().max(1), r0_est);
    let child_r_est = r0_est + est_depth + SPACING_D;
    let mut sub = 0.0;
    for child in &node.children {
        if child.is_dir() && child.expanded {
            let (ca, _, cs) = tv_measure(child, child_r_est);
            sub += ca.max(cs) * child.deployment as f64;
        }
    }
    (arc, est_depth, sub)
}

/// treev_reshape_platform: the estimated depth, rounded up to whole rows,
/// and the arc width, from the cubic, for `n_children` at inner radius `r0`.
fn tv_reshape(n_children: usize, r0: f64) -> (f64, f64) {
    const PI: f64 = std::f64::consts::PI;
    let n = n_children.max(1) as f64;
    let k = PITCH * n.sqrt().ceil() + EDGE05;
    let area = k * k;
    let mut d = tv_depth(area, r0, SPACING_W);
    if !d.is_finite() || d <= 0.0 {
        d = PITCH;
    }
    let mut depth = d;
    let frac = (depth - EDGE05).rem_euclid(PITCH);
    depth += (PITCH - frac) + EDGE05;
    let theta = 180.0 * (d + SPACING_W) / (PI * (r0 + d));
    let min_arc = (180.0 * (2.0 * LEAF + SPACING_W) / PI) / r0.max(1.0);
    (depth, theta.max(min_arc))
}

/// Same final depth as treev_build_dir: lay the rows, then step back half a block.
fn tv_rows_depth(n: usize, r0: f64, arc_deg: f64) -> f64 {
    const PI: f64 = std::f64::consts::PI;
    if n == 0 {
        return PITCH;
    }
    let mut remaining = n;
    let mut pos_r = r0 + LEAF;
    while remaining > 0 {
        let arc_len = (PI / 180.0) * pos_r * arc_deg - SPACING_W;
        let mut row_n = ((arc_len - EDGE05) / PITCH).floor() as isize;
        if row_n < 1 {
            row_n = 1;
        }
        let take = (row_n as usize).min(remaining);
        remaining -= take;
        pos_r += PITCH;
    }
    (pos_r - EDGE05 - r0).max(PITCH)
}

/// Positive root of the platform cubic in treev_reshape_platform.
fn tv_depth(a: f64, r: f64, w: f64) -> f64 {
    let a2 = a * a;
    let a3 = a * a2;
    let r2 = r * r;
    let r3 = r * r2;
    let r4 = r2 * r2;
    let w2 = w * w;
    let w3 = w2 * w;
    let w4 = w2 * w2;
    let ka = 72.0 * (a * r - w * (a + r)) - 64.0 * r3 + 48.0 * r2 * w - 36.0 * w2 + 24.0 * r * w2 - 8.0 * w3;
    let t1 = 72.0 * a * w2 - 132.0 * a * r * w2 - 240.0 * a * w * r3 + 120.0 * a * w2 * r2
        - 24.0 * a2 * w * r
        - 60.0 * w3 * r;
    let t2 = 12.0 * (w2 * r2 + a2 * w2 - w4 * r + w4 * r2 + a * w3 + w3);
    let t3 = 48.0 * (w2 * r4 - w2 * r3 - w3 * r3) + 96.0 * (a3 + w3 * r2);
    let t4 = 192.0 * a * r4 + 156.0 * a2 * r2 + 3.0 * w4 + 144.0 * a2 * w + 264.0 * a * w * r2;
    let inside = t1 + t2 + t3 + t4;
    if inside < 0.0 {
        return -1.0;
    }
    let kb = 12.0 * inside.sqrt();
    let kc = (kb.atan2(ka) / 3.0).cos();
    let kd = ka.hypot(kb).cbrt();
    if kd.abs() < 1e-9 {
        return -1.0;
    }
    (-w - 2.0 * r) / 3.0 + ((8.0 * r2 - 4.0 * w * r + 2.0 * w2) / 3.0 + 4.0 * a + 2.0 * w) * kc / kd + kc * kd / 6.0
}

/// Where a TreeV layout collects its pieces.
struct TreevOut {
    boxes: Vec<BoxGeom>,
    arcs: Vec<ArcGeom>,
    max_r: f64,
    span: (u64, u64),
}

/// A directory opening or closing: its pieces scale by the factor about
/// the anchor, a point in the layout frame.
type Grow = Option<(f32, [f32; 3])>;

/// The open directory being laid out, as `treev_draw_recursive` holds it.
struct Platform<'a> {
    node: &'a Node,
    /// Inner radius where the platform is drawn.
    r0: f64,
    /// Inner radius the C arranged it at, from estimated depths.
    r0_est: f64,
    /// treev_reshape_platform's depth, which its subdirectories are arranged from.
    est_depth: f64,
    abs_deg: f64,
    z0: f64,
    depth: f64,
    arc: f64,
    grow: Grow,
}

#[derive(Clone, Copy)]
enum ArcKind {
    /// A directory platform, with its name.
    Platform,
    /// A piece of wire.
    Branch,
}

/// How a leaf is drawn.
#[derive(Clone, Copy)]
enum LeafShape {
    /// A block as tall as its size: a file or a closed directory.
    Full,
    /// The flat tile with an X that an open directory leaves on its parent.
    Opened,
    /// A directory part way open: a block whose height is scaled by this factor.
    Shrinking(f64),
}

/// Where a leaf sits: `distance` out from the platform's inner radius
/// `r0`, at `theta_deg`, on a floor at height `z0`.
struct LeafSpot {
    r0: f64,
    distance: f64,
    theta_deg: f64,
    z0: f64,
}

const BRANCH: f64 = 256.0;

const PLATFORM_H: f64 = 320.0;

const BRANCH_H: f64 = 48.0;

/// An open directory whose deployment has reached 1, as DIR_EXPANDED in common.h.
fn fully_open(node: &Node) -> bool {
    node.is_dir() && node.expanded && f64::from(node.deployment) > 1.0 - 1e-6
}

/// treev_draw_recursive for one open directory: platform, wire in, leaves,
/// open subdirectories, wire out. `r0` is where it is drawn; `r0_est` where
/// treev_arrange shaped it.
fn tv_emit(node: &Node, r0: f64, r0_est: f64, abs_deg: f64, z0: f64, grow: Grow, out: &mut TreevOut) {
    let n = node.children.len().max(1);
    let (est_depth, arc) = tv_reshape(n, r0_est);
    // treev_build_dir lays the rows at the drawn radius and writes the real depth.
    let depth = tv_rows_depth(n, r0, arc);
    let p = Platform { node, r0, r0_est, est_depth, abs_deg, z0, depth, arc, grow };
    tv_platform(&p, out);
    // Wires only once the directory is fully open, as in treev_draw_recursive.
    let wired = fully_open(node);
    if wired {
        tv_inbranch(&p, out);
    }
    let leaf_at = tv_build_dir(&p, out);
    if let Some((first, last)) = tv_subdirs(&p, &leaf_at, out) {
        if wired {
            tv_outbranch(&p, first, last, out);
        }
    }
}

/// treev_gldraw_platform.
fn tv_platform(p: &Platform, out: &mut TreevOut) {
    let half = 0.5 * p.arc;
    push_arc(out, p, ArcKind::Platform, (p.r0, p.r0 + p.depth), (p.abs_deg - half, p.abs_deg + half), PLATFORM_H);
    out.max_r = out.max_r.max(p.r0 + p.depth);
}

/// treev_gldraw_inbranch: the stem into the platform, the root's included.
/// The full circle is the metanode loop, which this tree does not have.
fn tv_inbranch(p: &Platform, out: &mut TreevOut) {
    let stem_r = p.r0 - 0.5 * SPACING_D;
    let stem_half = tv_half_deg(BRANCH, (stem_r + p.r0) * 0.5);
    push_arc(out, p, ArcKind::Branch, (stem_r, p.r0), (p.abs_deg - stem_half, p.abs_deg + stem_half), BRANCH_H);
}

/// treev_build_dir: rows of leaves from the inner edge out, smallest first.
/// Returns where each child's leaf is, for the platforms that grow from it.
fn tv_build_dir(p: &Platform, out: &mut TreevOut) -> Vec<(std::path::PathBuf, [f32; 3])> {
    const PI: f64 = std::f64::consts::PI;
    // Every child takes a slot, including an open directory. An open
    // directory is not a block: it is the next platform. A closed
    // directory is a block. Files are blocks.
    let kids: Vec<&Node> = p.node.children.iter().collect();
    let mut leaf_at: Vec<(std::path::PathBuf, [f32; 3])> = Vec::new();
    let mut remaining = kids.len();
    let mut pos_r = p.r0 + LEAF;
    let mut idx = kids.len();
    while idx > 0 {
        let arc_len = (PI / 180.0) * pos_r * p.arc - SPACING_W;
        let mut row_n = ((arc_len - EDGE05) / PITCH).floor() as isize;
        if row_n < 1 {
            row_n = 1;
        }
        let row_n = row_n as usize;
        let take = row_n.min(remaining);
        let inter = (180.0 * PITCH / PI) / pos_r;
        let mut theta = 0.5 * inter * (take as f64 - 1.0);
        for _ in 0..take {
            idx -= 1;
            let child = kids[idx];
            let open_dir = child.is_dir() && child.expanded;
            let partial = open_dir && !fully_open(child);
            let spot =
                LeafSpot { r0: p.r0, distance: pos_r - p.r0, theta_deg: p.abs_deg + theta, z0: p.z0 + PLATFORM_H };
            if partial {
                let factor = (1.0 - child.deployment as f64).clamp(0.05, 1.0);
                // treev_build_dir's flat tile stays under the block that shrinks into the platform.
                tv_leaf(child, &spot, LeafShape::Opened, p.grow, out);
                tv_leaf(child, &spot, LeafShape::Shrinking(factor), p.grow, out);
            } else {
                let shape = if open_dir { LeafShape::Opened } else { LeafShape::Full };
                tv_leaf(child, &spot, shape, p.grow, out);
            }
            let t = (p.abs_deg + theta).to_radians();
            leaf_at.push((
                child.path.clone(),
                [(pos_r * t.cos()) as f32, (pos_r * t.sin()) as f32, (p.z0 + PLATFORM_H) as f32],
            ));
            theta -= inter;
        }
        remaining = remaining.saturating_sub(row_n);
        pos_r += PITCH;
        if remaining == 0 {
            break;
        }
    }
    leaf_at
}

/// The open subdirectories, spread around the platform's centerline as
/// treev_arrange_recursive does. Returns the angles of the first and last,
/// relative to this platform, if there are any.
fn tv_subdirs(p: &Platform, leaf_at: &[(std::path::PathBuf, [f32; 3])], out: &mut TreevOut) -> Option<(f64, f64)> {
    let child_r = p.r0 + p.depth + SPACING_D;
    let child_r_est = p.r0_est + p.est_depth + SPACING_D;
    let mut first: Option<f64> = None;
    let mut last: Option<f64> = None;
    let mut cursor = -0.5
        * p.node
            .children
            .iter()
            .filter(|c| c.is_dir() && c.expanded)
            .map(|c| {
                let (ca, _, cs) = tv_measure(c, child_r_est);
                ca.max(cs) * c.deployment as f64
            })
            .sum::<f64>();
    for child in &p.node.children {
        if !(child.is_dir() && child.expanded) {
            continue;
        }
        let (ca, _, cs) = tv_measure(child, child_r_est);
        let w = ca.max(cs) * (child.deployment as f64);
        let rel = cursor + 0.5 * w;
        cursor += w;
        // The arc spans only children that are fully open: treev_draw_recursive
        // reports those.
        if fully_open(child) {
            first = Some(first.unwrap_or(rel));
            last = Some(rel);
        }
        let child_grow = if !fully_open(child) {
            leaf_at.iter().find(|(path, _)| path == &child.path).map(|(_, anchor)| (child.deployment, *anchor))
        } else {
            p.grow
        };
        tv_emit(child, child_r, child_r_est, p.abs_deg + rel, p.z0, child_grow, out);
    }
    Some((first?, last?))
}

/// treev_gldraw_outbranch: the stem out of the platform, and the arc
/// across its open subdirectories, `first` to `last`.
fn tv_outbranch(p: &Platform, first: f64, last: f64, out: &mut TreevOut) {
    let r1 = p.r0 + p.depth;
    let mid_r = r1 + 0.5 * SPACING_D;
    let half_w = tv_half_deg(BRANCH, mid_r);
    push_arc(out, p, ArcKind::Branch, (r1, mid_r), (p.abs_deg - half_w, p.abs_deg + half_w), BRANCH_H);
    let pad = tv_half_deg(BRANCH, mid_r - 0.5 * BRANCH);
    // theta0 = min(0, first), theta1 = max(0, last). The arc always
    // includes the parent center line.
    let theta0 = first.min(last).min(0.0);
    let theta1 = first.max(last).max(0.0);
    if theta1 - theta0 > 1e-3 {
        push_arc(
            out,
            p,
            ArcKind::Branch,
            (mid_r - 0.5 * BRANCH, mid_r + 0.5 * BRANCH),
            (p.abs_deg + theta0 - pad, p.abs_deg + theta1 + pad),
            BRANCH_H,
        );
    }
}

const LEAF: f64 = 256.0;

const EDGE05: f64 = 0.5 * LEAF;

/// Center-to-center. treev_build_dir steps 1.5 leaf edges.
const PITCH: f64 = 1.5 * LEAF;

const SPACING_W: f64 = 512.0;

const SPACING_D: f64 = 2048.0;

fn tv_leaf_height(node: &Node) -> f64 {
    let raw = represented_bytes(node).sqrt();
    tall_file_cap(raw)
}

/// README exception "Tall files". geometry.c makes a leaf `sqrt(bytes)` tall.
/// On a 1999 disk that stayed near the leaf edge; a few gigabytes today is
/// about 100 edges, which hides the platforms. Up to one edge this returns
/// the C height. Above it, height climbs 0.18 edges per doubling of the
/// bytes and stops at 2.4 edges.
pub(crate) fn tall_file_cap(c_height: f64) -> f64 {
    const EDGE: f64 = 256.0;
    if c_height <= EDGE {
        c_height
    } else {
        let doublings = 2.0 * (c_height / EDGE).log2();
        (EDGE + doublings * EDGE * 0.18).min(EDGE * 2.4)
    }
}

/// treev_gldraw_leaf.
fn tv_leaf(node: &Node, spot: &LeafSpot, shape: LeafShape, grow: Grow, out: &mut TreevOut) {
    const LEAF: f64 = 256.0;
    let (full, x_mark, height_mul) = match shape {
        LeafShape::Full => (true, false, 1.0),
        LeafShape::Opened => (false, true, 1.0),
        LeafShape::Shrinking(factor) => (true, false, factor),
    };
    let edge = if full { LEAF } else { 0.875 * LEAF };
    // geometry.c: leaf.height = sqrt(bytes). The camera frames the tallest
    // one, which is what geometry_treev_max_leaf_height is for.
    let height = (if full { tv_leaf_height(node) } else { LEAF / 64.0 }) * height_mul;
    let theta = spot.theta_deg.to_radians();
    let r = spot.r0 + spot.distance;
    out.max_r = out.max_r.max(r + 0.5 * edge);
    let collapsed_dir = node.is_dir() && !node.expanded;
    out.boxes.push(BoxGeom {
        x: (r * theta.cos()) as f32,
        y: (r * theta.sin()) as f32,
        z: (spot.z0 + height * 0.5) as f32,
        width: edge as f32,
        depth: edge as f32,
        height: height as f32,
        kind: node.kind.clone(),
        name: node.name.clone(),
        path: node.path.clone(),
        floor: false,
        slant_x: 0.0,
        slant_y: 0.0,
        // treev_draw_recursive draws the folder on a block that is shrinking too.
        folder: (collapsed_dir || matches!(shape, LeafShape::Shrinking(_))) && !x_mark,
        label: full && !x_mark && !node.name.is_empty(),
        x_mark,
        yaw: theta as f32,
        grow: grow.map_or(1.0, |(s, _)| s),
        anchor: grow.map_or([0.0, 0.0, 0.0], |(_, a)| a),
        age: file_age(node, out.span.0, out.span.1),
    });
}

/// treev_init_recursive: max(64, own size), plus everything below for a
/// directory. subtree_size includes the node itself; the C's does not.
fn represented_bytes(node: &Node) -> f64 {
    (node.size.max(64) + node.subtree_size.saturating_sub(node.size)) as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::NodeType;

    fn file(size: u64) -> Node {
        let mut n = Node::new("f".into(), "f".into(), NodeType::File);
        n.size = size;
        n.subtree_size = size;
        n
    }

    /// Below one leaf edge a leaf is as tall as in the C, so small files
    /// keep their differences. Above it the Tall files cap applies.
    #[test]
    fn small_files_differ_and_a_gigabyte_still_stops_at_the_cap() {
        let heights: Vec<f64> = [64, 1024, 2560].map(|b| tv_leaf_height(&file(b))).to_vec();
        assert_eq!(heights, vec![8.0, 32.0, 2560f64.sqrt()], "sqrt(bytes), as treev_init_recursive");
        assert_eq!(tv_leaf_height(&file(1_000_000_000)), 2.4 * LEAF);
    }

    /// treev_init_recursive: a directory's leaf is sqrt(max(64, own size) +
    /// everything below it). The 64-byte floor applies to its own size only.
    #[test]
    fn a_closed_directory_counts_its_own_size_then_its_contents() {
        let mut dir = Node::new("d".into(), "d".into(), NodeType::Directory);
        dir.expanded = false;
        dir.size = 0;
        dir.subtree_size = 9100;
        assert_eq!(tv_leaf_height(&dir), 9164f64.sqrt());
        dir.size = 4096;
        dir.subtree_size = 4096 + 9100;
        assert_eq!(tv_leaf_height(&dir), 13196f64.sqrt());
    }
}
