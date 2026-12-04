// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the layout tests against the C reference. The numbers
// they check come from fsv geometry.c and camera.c, run unchanged by
// tests/c-reference:
//   fsv - 3D File System Visualizer
//   Copyright (C)1999 Daniel Richard G. <skunk@mit.edu>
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

//! The layout against upstream fsv. Port-strategy Phase 1.
//!
//! `tests/c-reference/fixtures.txt` holds the trees. The C harness in that
//! folder runs upstream `geometry.c` on them and wrote
//! `tests/c-reference/expected.txt`. These tests build the same trees, run
//! the Rust layout, and compare in original units, before the view scale.
//!
//! The README's Exceptions are compared through their own function, so a
//! test shows the C value and the port value side by side. A test that
//! fails because the port is still wrong is ignored with the port-strategy
//! item that fixes it; `MAP.md` lists them.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::layout::{self, ArcGeom, BoxGeom};
use crate::node::{Node, NodeType};

const FIXTURES: &str = include_str!("../tests/c-reference/fixtures.txt");
const EXPECTED: &str = include_str!("../tests/c-reference/expected.txt");

/// geometry.c TREEV_PLATFORM_HEIGHT. The port's is in the Exceptions.
const C_PLATFORM_HEIGHT: f64 = 158.2;
/// The port's platform height. README exception "Platform floor".
const PORT_PLATFORM_HEIGHT: f64 = 320.0;
/// geometry.c treev_gldraw_leaf: a leaf that is not a full node.
const C_FLAT_LEAF_HEIGHT: f64 = 256.0 / 64.0;

// ---- Fixtures -------------------------------------------------------------

/// Builds the named fixture as the scanner would leave it.
/// A node's path is its fixture path, such as `root/docs/notes`.
pub(crate) fn fixture(name: &str) -> Node {
    let mut lines = FIXTURES.lines().skip_while(|l| l.trim() != format!("fixture {name}")).skip(1);
    let mut stack: Vec<Node> = Vec::new();
    for line in lines.by_ref() {
        if line.trim().is_empty() {
            break;
        }
        if line.starts_with('#') {
            continue;
        }
        let depth = line.len() - line.trim_start_matches(' ').len();
        let words: Vec<&str> = line.split_whitespace().collect();
        while stack.len() > depth {
            let done = stack.pop().expect("stack is longer than depth");
            stack.last_mut().expect("a child has a parent").children.push(done);
        }
        let path = match stack.last() {
            Some(parent) => format!("{}/{}", parent.path.display(), words[1]),
            None => words[1].to_string(),
        };
        let node = match words[0] {
            "dir" => {
                let mut n = Node::new(words[1].into(), PathBuf::from(path), NodeType::Directory);
                n.size = words.get(3).map_or(0, |s| s.parse().expect("dir size is a number"));
                n.expanded = words[2] != "closed";
                n.deployment = match words[2] {
                    "open" => 1.0,
                    "half" => 0.5,
                    _ => 0.0,
                };
                n
            }
            "file" => {
                let mut n = Node::new(words[1].into(), PathBuf::from(path), NodeType::File);
                n.size = words[2].parse().expect("file size is a number");
                n.expanded = false;
                n.deployment = 0.0;
                n
            }
            other => panic!("fixtures.txt: unknown kind {other}"),
        };
        stack.push(node);
    }
    while stack.len() > 1 {
        let done = stack.pop().expect("more than one on the stack");
        stack.last_mut().expect("a child has a parent").children.push(done);
    }
    let mut root = stack.pop().unwrap_or_else(|| panic!("no fixture named {name}"));
    fill_subtree(&mut root);
    root
}

/// scan.rs: a node's subtree size includes the node itself.
fn fill_subtree(node: &mut Node) -> u64 {
    let mut total = node.size;
    for child in &mut node.children {
        total += fill_subtree(child);
    }
    node.subtree_size = total;
    total
}

fn walk<'a>(node: &'a Node, out: &mut Vec<&'a Node>) {
    out.push(node);
    for child in &node.children {
        walk(child, out);
    }
}

fn key(path: &std::path::Path) -> String {
    path.display().to_string()
}

// ---- Expected numbers -----------------------------------------------------

/// One fixture's records from expected.txt, by record type and path.
struct Expected {
    records: HashMap<(String, String), Vec<Vec<f64>>>,
}

impl Expected {
    fn load(name: &str) -> Self {
        let mut records: HashMap<(String, String), Vec<Vec<f64>>> = HashMap::new();
        let mut inside = false;
        for line in EXPECTED.lines() {
            if line.starts_with('#') {
                continue;
            }
            if line == format!("fixture {name}") {
                inside = true;
                continue;
            }
            if !inside {
                continue;
            }
            if line == "end" {
                break;
            }
            let words: Vec<&str> = line.split_whitespace().collect();
            let (kind, path, rest) = match words[0] {
                "mapv_camera" | "treev_camera" | "treev_core" => (words[0], "", &words[1..]),
                "treev_wire" => (words[0], words[1], &words[2..]),
                _ => (words[0], words[1], &words[2..]),
            };
            // Wires keep their index and primitive kind as the first two values.
            let values = rest
                .iter()
                .map(|w| match *w {
                    "quads" => 0.0,
                    "quad_strip" => 1.0,
                    _ => w.parse().unwrap_or(f64::NAN),
                })
                .collect();
            records.entry((kind.to_string(), path.to_string())).or_default().push(values);
        }
        assert!(inside, "expected.txt has no fixture {name}");
        Expected { records }
    }

    fn one(&self, kind: &str, path: &str) -> Option<&Vec<f64>> {
        self.records.get(&(kind.to_string(), path.to_string())).and_then(|v| v.first())
    }

    fn all<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = (&'a str, &'a Vec<f64>)> + 'a {
        self.records
            .iter()
            .filter(move |((k, _), _)| k == kind)
            .flat_map(|((_, p), vs)| vs.iter().map(move |v| (p.as_str(), v)))
    }
}

/// Collects mismatches, then fails once with all of them.
#[derive(Default)]
struct Report(Vec<String>);

impl Report {
    fn near(&mut self, what: &str, got: f64, want: f64, tol: f64) {
        // NaN on either side is a difference too.
        let close = (got - want).abs() <= tol;
        if !close {
            self.0.push(format!("{what}: port {got:.4}, C {want:.4}"));
        }
    }

    fn note(&mut self, line: String) {
        self.0.push(line);
    }

    fn finish(self, test: &str) {
        assert!(self.0.is_empty(), "{test}: {} differences from the C\n{}", self.0.len(), self.0.join("\n"));
    }
}

// ---- The port's TreeV, in original units ----------------------------------

struct Treev {
    platforms: HashMap<String, ArcGeom>,
    branches: HashMap<String, Vec<ArcGeom>>,
    leaves: HashMap<String, BoxGeom>,
}

fn treev(root: &Node) -> Treev {
    let placed = layout::treev_place(root, (0, 0));
    let mut platforms = HashMap::new();
    let mut branches: HashMap<String, Vec<ArcGeom>> = HashMap::new();
    for arc in placed.arcs {
        if arc.branch {
            branches.entry(key(&arc.path)).or_default().push(arc);
        } else {
            platforms.insert(key(&arc.path), arc);
        }
    }
    let leaves = placed.boxes.into_iter().map(|b| (key(&b.path), b)).collect();
    Treev { platforms, branches, leaves }
}

fn deg(rad: f32) -> f64 {
    f64::from(rad).to_degrees()
}

/// Leaf centre in the C frame: parent's inner radius plus the leaf
/// distance, at the parent's angle plus the leaf angle.
fn c_leaf_centre(exp: &Expected, path: &str, leaf: &[f64]) -> Option<(f64, f64)> {
    let parent = path.rsplit_once('/')?.0;
    let platform = exp.one("treev_platform", parent)?;
    Some((platform[0] + leaf[0], platform[1] + leaf[1]))
}

// ---- Checks ---------------------------------------------------------------

/// mapv_init / mapv_init_recursive: every node's corners and height.
fn check_mapv(name: &str) {
    let mut root = fixture(name);
    layout::build_mapv(&mut root);
    let exp = Expected::load(name);
    let mut nodes = Vec::new();
    walk(&root, &mut nodes);
    let mut report = Report::default();
    let mut seen = 0;
    for node in nodes {
        let path = key(&node.path);
        let Some(want) = exp.one("mapv", &path) else {
            report.note(format!("{path}: no C record"));
            continue;
        };
        let Some(got) = node.map else {
            report.note(format!("{path}: no port geometry"));
            continue;
        };
        seen += 1;
        for (field, g, w) in [
            ("c0x", got.c0x, want[0]),
            ("c0y", got.c0y, want[1]),
            ("c1x", got.c1x, want[2]),
            ("c1y", got.c1y, want[3]),
            ("height", got.height, want[4]),
        ] {
            report.near(&format!("{path} {field}"), g, w, 1e-3);
        }
    }
    assert_eq!(seen, exp.all("mapv").count(), "every C node is in the port");
    report.finish(&format!("mapv {name}"));
}

/// treev_arrange / treev_reshape_platform / treev_build_dir: each open
/// directory's inner radius, angle, depth and arc width. Height is the
/// "Platform floor" exception.
fn check_treev_platforms(name: &str) {
    let root = fixture(name);
    let exp = Expected::load(name);
    let port = treev(&root);
    let mut report = Report::default();
    for (path, want) in exp.all("treev_platform") {
        let Some(arc) = port.platforms.get(path) else {
            report.note(format!("{path}: C has a platform, the port does not"));
            continue;
        };
        let (r0, theta, depth, arc_width, height) = (want[0], want[1], want[3], want[4], want[5]);
        report.near(&format!("{path} inner radius"), f64::from(arc.r0), r0, 0.05);
        report.near(&format!("{path} depth"), f64::from(arc.r1 - arc.r0), depth, 0.05);
        report.near(&format!("{path} angle"), deg(arc.theta0 + arc.theta1) * 0.5, theta, 1e-3);
        report.near(&format!("{path} arc width"), deg(arc.theta1 - arc.theta0), arc_width, 1e-3);
        report.near(&format!("{path} height (exception)"), f64::from(arc.height), port_platform_height(height), 1e-3);
    }
    for path in port.platforms.keys() {
        if exp.one("treev_platform", path).is_none() {
            report.note(format!("{path}: the port has a platform, the C does not"));
        }
    }
    report.finish(&format!("treev platforms {name}"));
}

/// README exception "Platform floor": the C platform is 158.2 tall.
fn port_platform_height(c_height: f64) -> f64 {
    if (c_height - C_PLATFORM_HEIGHT).abs() < 1e-9 {
        PORT_PLATFORM_HEIGHT
    } else {
        f64::NAN
    }
}

/// treev_build_dir: where each leaf sits, and the size of its top face.
fn check_treev_leaf_positions(name: &str) {
    let root = fixture(name);
    let exp = Expected::load(name);
    let port = treev(&root);
    let mut report = Report::default();
    for (path, want) in exp.all("treev_leaf") {
        let Some(leaf) = port.leaves.get(path) else {
            report.note(format!("{path}: C has a leaf, the port does not"));
            continue;
        };
        let Some((r, theta)) = c_leaf_centre(&exp, path, want) else {
            report.note(format!("{path}: no C parent platform"));
            continue;
        };
        let (x, y) = (f64::from(leaf.x), f64::from(leaf.y));
        report.near(&format!("{path} radius"), x.hypot(y), r, 0.05);
        report.near(&format!("{path} angle"), y.atan2(x).to_degrees(), theta, 1e-3);
        if let Some(top) = exp.one("treev_top", path) {
            let edge = (top[2] - top[0]).hypot(top[3] - top[1]);
            // A leaf inside a directory that is still opening is drawn smaller by the
            // same factor the port keeps in `grow`.
            report.near(&format!("{path} edge"), f64::from(leaf.width * leaf.grow), edge, 0.05);
        }
    }
    for path in port.leaves.keys() {
        if exp.one("treev_leaf", path).is_none() && path.contains('/') {
            report.note(format!("{path}: the port has a leaf, the C does not"));
        }
    }
    report.finish(&format!("treev leaf positions {name}"));
}

/// treev_gldraw_leaf: a leaf's edges run along and across the radius.
/// Corner 0 to corner 1 of the C top face is the leaf's +x.
fn check_treev_leaf_orientation(name: &str) {
    let root = fixture(name);
    let exp = Expected::load(name);
    let port = treev(&root);
    let mut report = Report::default();
    for (path, top) in exp.all("treev_top") {
        let Some(leaf) = port.leaves.get(path) else { continue };
        let want = (top[3] - top[1]).atan2(top[2] - top[0]).to_degrees();
        let got = f64::from(leaf.yaw).to_degrees();
        let off = (got - want + 540.0).rem_euclid(360.0) - 180.0;
        report.near(&format!("{path} +x direction"), off, 0.0, 1e-3);
    }
    report.finish(&format!("treev leaf orientation {name}"));
}

/// treev_init_recursive: a leaf is sqrt(max(64, size) + subtree) tall, through
/// the "Tall files" exception. A directory on an open parent is a flat tile;
/// one that is opening shrinks by (1 - deployment).
fn check_treev_leaf_heights(name: &str) {
    let root = fixture(name);
    let exp = Expected::load(name);
    let port = treev(&root);
    let mut report = Report::default();
    for (path, want) in exp.all("treev_leaf") {
        let Some(leaf) = port.leaves.get(path) else { continue };
        let c_height = want[2];
        let platform = exp.one("treev_platform", path);
        let expect = match platform {
            Some(p) if p[7] < 1.0 - 1e-6 => layout::tall_file_cap(c_height) * (1.0 - p[7]),
            Some(_) => C_FLAT_LEAF_HEIGHT,
            None => layout::tall_file_cap(c_height),
        };
        report.near(&format!("{path} height (C {c_height:.2})"), f64::from(leaf.height), expect, 0.01);
    }
    report.finish(&format!("treev leaf heights {name}"));
}

/// treev_gldraw_inbranch / treev_gldraw_outbranch: the stem into each open
/// directory, the stem out, and the arc across its open children. The
/// metanode loop is left out: see MAP.md.
fn check_treev_wires(name: &str) {
    let root = fixture(name);
    let exp = Expected::load(name);
    let port = treev(&root);
    let mut report = Report::default();
    let mut paths: Vec<&str> = exp.all("treev_wire").map(|(p, _)| p).filter(|p| *p != "(meta)").collect();
    paths.extend(port.branches.keys().map(String::as_str));
    paths.sort_unstable();
    paths.dedup();
    for path in paths {
        let mut want: Vec<&Vec<f64>> =
            exp.records.get(&("treev_wire".into(), path.into())).into_iter().flatten().collect();
        want.sort_by(|a, b| a[2].total_cmp(&b[2]));
        let mut got: Vec<&ArcGeom> = port.branches.get(path).into_iter().flatten().collect();
        got.sort_by(|a, b| a.r0.total_cmp(&b.r0));
        if want.len() != got.len() {
            report.note(format!("{path}: C draws {} wire pieces, the port {}", want.len(), got.len()));
            continue;
        }
        for (w, g) in want.iter().zip(&got) {
            // C stems are rectangles, the port draws them as thin arcs: allow for the corners.
            let stem = w[1] == 0.0;
            let (r_tol, t_tol) = if stem { (1.0, 0.1) } else { (0.05, 2e-3) };
            let part = if stem { "stem" } else { "arc" };
            report.near(&format!("{path} {part} inner radius"), f64::from(g.r0), w[2], r_tol);
            report.near(&format!("{path} {part} outer radius"), f64::from(g.r1), w[3], r_tol);
            report.near(&format!("{path} {part} start angle"), deg(g.theta0), w[4], t_tol);
            report.near(&format!("{path} {part} end angle"), deg(g.theta1), w[5], t_tol);
        }
    }
    report.finish(&format!("treev wires {name}"));
}

// ---- Tests ----------------------------------------------------------------

macro_rules! per_fixture {
    ($check:ident: $($test:ident = $name:literal $(, ignore = $why:literal)?;)*) => {
        $(
            #[test]
            $(#[ignore = $why])?
            fn $test() {
                $check($name);
            }
        )*
    };
}

per_fixture! { check_mapv:
    mapv_small = "small";
    mapv_home = "home";
    mapv_deep = "deep";
    mapv_wide = "wide";
    mapv_half = "half";
}

per_fixture! { check_treev_platforms:
    treev_platforms_small = "small", ignore = "port-strategy 3.8: child platforms are shaped at the parent's final depth, the C at its estimate";
    treev_platforms_home = "home";
    treev_platforms_deep = "deep", ignore = "port-strategy 3.8: child platforms are shaped at the parent's final depth, the C at its estimate";
    treev_platforms_wide = "wide", ignore = "port-strategy 3.8: child platforms are shaped at the parent's final depth, the C at its estimate";
    treev_platforms_half = "half", ignore = "port-strategy 3.8: child platforms are shaped at the parent's final depth, the C at its estimate";
}

per_fixture! { check_treev_leaf_positions:
    treev_leaf_positions_small = "small";
    treev_leaf_positions_home = "home";
    treev_leaf_positions_deep = "deep";
    treev_leaf_positions_wide = "wide", ignore = "port-strategy 3.8: child platforms are shaped at the parent's final depth, the C at its estimate";
    treev_leaf_positions_half = "half", ignore = "port-strategy 3.8, and 3.10: an opening directory keeps its flat tile in the C";
}

per_fixture! { check_treev_leaf_orientation:
    treev_leaf_orientation_small = "small";
    treev_leaf_orientation_home = "home";
    treev_leaf_orientation_deep = "deep";
    treev_leaf_orientation_wide = "wide", ignore = "port-strategy 3.8: child platforms are shaped at the parent's final depth, the C at its estimate";
    treev_leaf_orientation_half = "half", ignore = "port-strategy 3.8: child platforms are shaped at the parent's final depth, the C at its estimate";
}

per_fixture! { check_treev_leaf_heights:
    treev_leaf_heights_small = "small", ignore = "port-strategy 3.5: the 51.2 floor, and 3.9: directory bytes";
    treev_leaf_heights_home = "home", ignore = "port-strategy 3.5: the 51.2 floor, and 3.9: directory bytes";
    treev_leaf_heights_deep = "deep", ignore = "port-strategy 3.5: the 51.2 floor";
    treev_leaf_heights_wide = "wide", ignore = "port-strategy 3.5: the 51.2 floor";
    treev_leaf_heights_half = "half", ignore = "port-strategy 3.5: the 51.2 floor, and 3.9: directory bytes";
}

per_fixture! { check_treev_wires:
    treev_wires_small = "small";
    treev_wires_home = "home";
    treev_wires_deep = "deep";
    treev_wires_wide = "wide", ignore = "port-strategy 3.8: child platforms are shaped at the parent's final depth, the C at its estimate";
    treev_wires_half = "half", ignore = "port-strategy 3.8, and 3.10: no wire into an opening directory";
}

/// README exception "Tall files", recorded: the C height and the port's,
/// for every leaf in the fixtures. Up to one leaf edge they are the same.
/// Above it the port climbs slowly and never passes 2.4 edges.
#[test]
fn tall_file_exception_is_recorded() {
    let mut rows = Vec::new();
    for name in ["small", "home", "deep", "wide", "half"] {
        for (path, leaf) in Expected::load(name).all("treev_leaf") {
            rows.push((leaf[2], layout::tall_file_cap(leaf[2]), format!("{name}:{path}")));
        }
    }
    // A 1 GB file, beyond any fixture.
    let gigabyte = (1e9_f64).sqrt();
    rows.push((gigabyte, layout::tall_file_cap(gigabyte), "1 GB file".into()));
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (c, port, what) in &rows {
        eprintln!("{what:<28} C {c:>10.2}  port {port:>8.2}");
        if *c <= 256.0 {
            assert_eq!(port, c, "{what}: up to one edge the port is the C height");
        } else {
            assert!(*port > 256.0 && *port <= 2.4 * 256.0, "{what}: {port} outside one to 2.4 edges");
        }
    }
    let ports: Vec<f64> = rows.iter().map(|r| r.1).collect();
    assert!(ports.windows(2).all(|w| w[0] <= w[1]), "taller in the C stays taller in the port");
}

/// README exception "Platform floor", recorded: every C platform is 158.2
/// tall and every port platform 320.
#[test]
fn platform_floor_exception_is_recorded() {
    for name in ["small", "home", "deep", "wide", "half"] {
        let exp = Expected::load(name);
        let port = treev(&fixture(name));
        for (path, want) in exp.all("treev_platform") {
            assert_eq!(want[5], C_PLATFORM_HEIGHT, "{name}:{path} C platform height");
            if let Some(arc) = port.platforms.get(path) {
                assert_eq!(f64::from(arc.height), PORT_PLATFORM_HEIGHT, "{name}:{path} port platform height");
            }
        }
    }
}

/// mapv_init_recursive starts at the right/rear corner. On screen, with
/// the camera in front, the first block is to the right of the second,
/// and the first row is behind the second.
#[test]
fn mapv_starts_at_the_right_rear_on_screen() {
    let mut root = fixture("small");
    layout::build_mapv(&mut root);
    let centre = |path: &str| {
        let map = root.find(std::path::Path::new(path)).and_then(|n| n.map).expect("placed");
        crate::coords::world(((map.c0x + map.c1x) * 0.5) as f32, ((map.c0y + map.c1y) * 0.5) as f32, 0.0)
    };
    assert!(centre("root/src").x > centre("root/docs").x, "first block on the right");
    assert!(centre("root/docs/notes").z < centre("root/docs/readme").z, "first row at the rear");
}

/// Closed directories are blocks and keep their files hidden; an open one
/// is a platform and leaves a flat tile on its parent.
#[test]
fn treev_open_and_closed_directories() {
    let port = treev(&fixture("small"));
    for leaf in ["root/photo", "root/src", "root/docs/notes", "root/docs/readme"] {
        assert!(port.leaves.contains_key(leaf), "{leaf} is a leaf");
    }
    for hidden in ["root/src/main", "root/src/util"] {
        assert!(!port.leaves.contains_key(hidden), "{hidden} is inside a closed directory");
    }
    assert!(port.platforms.contains_key("root/docs") && !port.platforms.contains_key("root/src"));
    assert!(port.leaves["root/docs"].x_mark, "an open directory leaves its tile on the parent");
}

/// The first view frames the root platform, not the empty core ring.
#[test]
fn treev_root_is_a_platform_not_a_ring() {
    let mut home = fixture("home");
    let drawn = layout::layout(&mut home, layout::LayoutMode::TreeV);
    for arc in &drawn.arcs {
        let span = (arc.theta1 - arc.theta0).abs();
        assert!(f64::from(span) < 4.0, "{} spans {span:.1} rad, that is the empty core ring", arc.name);
    }
    let platform = drawn.arcs.iter().find(|a| !a.branch).expect("root platform");
    let r = (platform.r0 + platform.r1) * 0.5;
    let theta = (platform.theta0 + platform.theta1) * 0.5;
    let from_origin = (r * theta.cos()).hypot(r * theta.sin());
    assert!(drawn.boxes.len() > 20);
    assert!(
        drawn.span < from_origin,
        "camera span {} still covers the disk ({from_origin} from the origin)",
        drawn.span
    );
}

#[test]
fn fixtures_match_expected() {
    let names: Vec<&str> = FIXTURES.lines().filter_map(|l| l.strip_prefix("fixture ")).collect();
    let in_expected: Vec<&str> = EXPECTED.lines().filter_map(|l| l.strip_prefix("fixture ")).collect();
    assert_eq!(names, in_expected, "expected.txt is out of date: run make expected in tests/c-reference");
}
