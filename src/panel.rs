// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the side panel. It is derived from fsv dialog.c, dirtree.c and filelist.c:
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

//! The side panel: toolbar, directory tree, file list, context menu,
//! properties window and change root. egui stands in for fsv's GTK.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};

use crate::color::Paint;
use crate::render::Pickable;
use crate::{camera, deploy, layout, node, pick, scan, AppState};

/// True once the side panel has been drawn this frame and the pointer is on it.
/// Checked after `side_panel`, because egui only knows the panel after that.
pub fn pointer_over_ui(ctx: &egui::Context) -> bool {
    ctx.is_pointer_over_area() || ctx.wants_pointer_input()
}

struct FileRow {
    name: String,
    kind: &'static str,
    size: String,
    path: PathBuf,
    is_dir: bool,
    expanded: bool,
    has_sub: bool,
}

/// The directory whose children belong in the file list.
/// A file points at its parent. Nothing selected means the root.
fn list_dir<'a>(root: &'a node::Node, selected: Option<&Path>) -> &'a node::Node {
    let Some(path) = selected else {
        return root;
    };
    let Some(node) = root.find(path) else {
        return root;
    };
    if node.is_dir() {
        return node;
    }
    node.path.parent().and_then(|parent| root.find(parent)).unwrap_or(root)
}

fn file_rows(dir: &node::Node) -> Vec<FileRow> {
    let rows: Vec<FileRow> = dir
        .children
        .iter()
        .map(|child| {
            let kind = child.kind.short_name();
            let bytes = if child.is_dir() { child.subtree_size } else { child.size };
            FileRow {
                name: child.name.clone(),
                kind,
                size: human_size(bytes),
                path: child.path.clone(),
                is_dir: child.is_dir(),
                expanded: child.expanded,
                has_sub: child.children.iter().any(|c| c.is_dir()),
            }
        })
        .collect();
    rows
}

fn node_count(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => "1 node".to_string(),
        n => format!("{n} nodes"),
    }
}

/// What was picked in the panel this frame. Acted on once the panel is drawn.
#[derive(Default)]
struct Picks {
    select: Option<PathBuf>,
    toggle: Option<PathBuf>,
    menu: Option<MenuCmd>,
}

pub fn side_panel(
    mut contexts: EguiContexts,
    mut state: ResMut<AppState>,
    mut orbits: Query<&mut camera::OrbitCamera>,
    projections: Query<&Projection>,
    pickables: Query<(&Pickable, &Transform)>,
) {
    let mut changed = false;
    let mut bird_on = orbits.get_single().map(|o| o.birdseye).unwrap_or(false);
    let listed = list_dir(&state.root, state.nav.selected.as_deref());
    let list_name = listed.name.clone();
    let rows = file_rows(listed);
    let count = node_count(rows.len());
    let selected_now = state.nav.selected.clone();
    let mut picks = Picks::default();

    egui::SidePanel::left("tree_panel").resizable(true).default_width(280.0).show(contexts.ctx_mut(), |ui| {
        ui.horizontal(|ui| {
            changed |= toolbar(ui, &mut state, &mut orbits, &projections, &pickables, &mut bird_on);
        });

        let avail = ui.available_height();
        let tree_h = (avail * 0.55).clamp(100.0, avail - 96.0);
        ui.label(egui::RichText::new("Directory tree").small());
        egui::ScrollArea::vertical().id_salt("dir_tree").max_height(tree_h).show(ui, |ui| {
            show_dirs(
                ui,
                &mut state.root,
                selected_now.as_deref(),
                0,
                &mut picks.select,
                &mut picks.toggle,
                &mut picks.menu,
            );
        });

        ui.separator();
        ui.label(egui::RichText::new(format!("{list_name}  {count}")).small());
        egui::ScrollArea::vertical().id_salt("file_list").max_height((avail - tree_h).max(80.0)).show(ui, |ui| {
            file_list(ui, &rows, state.nav.selected.as_ref(), &mut picks);
        });
        ui.separator();
        change_root(ui, &mut state);
    });

    act_on(&mut state, &pickables, picks);
    if changed {
        state.dirty = true;
    }
    show_props(contexts.ctx_mut(), &mut state);
}

/// Mode, color, Back, Root, Up and bird's eye. True when the mode or the
/// color changed, so the scene has to be rebuilt.
fn toolbar(
    ui: &mut egui::Ui,
    state: &mut AppState,
    orbits: &mut Query<&mut camera::OrbitCamera>,
    projections: &Query<&Projection>,
    pickables: &Query<(&Pickable, &Transform)>,
    bird_on: &mut bool,
) -> bool {
    let mut changed = false;
    let mode_label = match state.mode {
        layout::LayoutMode::MapV => "MapV",
        layout::LayoutMode::TreeV => "TreeV",
    };
    if ui.button(mode_label).clicked() {
        state.mode = match state.mode {
            layout::LayoutMode::MapV => layout::LayoutMode::TreeV,
            layout::LayoutMode::TreeV => layout::LayoutMode::MapV,
        };
        state.frame_pending = true;
        changed = true;
    }
    if ui
        .button(match state.paint {
            Paint::Type => "Type",
            Paint::Age => "Age",
            Paint::Wild => "Wild",
        })
        .clicked()
    {
        state.paint = match state.paint {
            Paint::Type => Paint::Age,
            Paint::Age => Paint::Wild,
            Paint::Wild => Paint::Type,
        };
        changed = true;
    }
    if ui.button("Back").clicked() && state.nav.can_go_back() {
        state.nav.back(|p| pick::live_place(pickables, p));
        state.dirty = true;
    }
    if ui.button("Root").clicked() {
        let path = state.root.path.clone();
        state.nav.go(path, |p| pick::live_place(pickables, p));
        state.dirty = true;
    }
    if ui.button("Up").clicked() {
        if let Some(path) = state.nav.selected.clone().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
            if state.root.find(&path).is_some() {
                state.nav.go(path, |p| pick::live_place(pickables, p));
                state.dirty = true;
            }
        }
    }
    if ui.toggle_value(bird_on, "Bird's eye").changed() {
        if let Ok(mut orbit) = orbits.get_single_mut() {
            let fov = match projections.get_single() {
                Ok(Projection::Perspective(p)) => p.fov,
                _ => std::f32::consts::FRAC_PI_4,
            };
            let width = match state.mode {
                layout::LayoutMode::MapV => layout::View::default().target_width as f32,
                layout::LayoutMode::TreeV => 36.0,
            };
            camera::toggle_birdseye(&mut orbit, width, fov);
        }
    }
    changed
}

/// The selected directory's children, one row each.
fn file_list(ui: &mut egui::Ui, rows: &[FileRow], selected: Option<&PathBuf>, picks: &mut Picks) {
    for row in rows {
        let text = format!("{:<4}  {:<8}  {}", row.kind, row.size, row.name);
        let on = selected == Some(&row.path);
        let resp = ui.selectable_label(on, text);
        if resp.clicked() {
            picks.select = Some(row.path.clone());
        }
        resp.context_menu(|ui| {
            fill_menu(ui, &row.path, row.is_dir, row.expanded, row.has_sub, &mut picks.menu);
        });
    }
}

/// The path box and Scan.
fn change_root(ui: &mut egui::Ui, state: &mut AppState) {
    ui.label("Change root");
    ui.text_edit_singleline(&mut state.root_input);
    if ui.button("Scan").clicked() {
        match scan::scan(Path::new(&state.root_input), state.mounts) {
            Ok(root) => {
                state.root_input = root.path.display().to_string();
                state.nav.reset(root.path.clone());
                state.root = root;
                state.hovered = None;
                state.deploys.clear();
                state.props = None;
                state.root_error.clear();
                state.frame_pending = true;
                state.dirty = true;
            }
            Err(err) => state.root_error = err.to_string(),
        }
    }
    if !state.root_error.is_empty() {
        ui.label(egui::RichText::new(&state.root_error).small().color(egui::Color32::LIGHT_RED));
    }
}

/// A menu command first, then a tree toggle, then a plain selection.
fn act_on(state: &mut AppState, pickables: &Query<(&Pickable, &Transform)>, picks: Picks) {
    if let Some(cmd) = picks.menu {
        apply_menu(state, pickables, cmd);
    } else if let Some(path) = picks.toggle {
        let was_open = state.root.is_open_dir(&path);
        if was_open {
            state.nav.select(path.clone());
        } else {
            state.nav.go(path.clone(), |p| pick::live_place(pickables, p));
        }
        deploy::start_deploy(state, &path, !was_open);
    } else if let Some(path) = picks.select {
        state.nav.go(path.clone(), |p| pick::live_place(pickables, p));
        let open = state.root.is_open_dir(&path);
        if !open {
            deploy::start_deploy(state, &path, true);
        }
        state.dirty = true;
    }
}

enum MenuCmd {
    Expand(PathBuf),
    ExpandAll(PathBuf),
    Collapse(PathBuf),
    Look(PathBuf),
    Props(PathBuf),
}

/// dialog.c context_menu. Right click on a row, not on the view.
fn fill_menu(ui: &mut egui::Ui, path: &Path, is_dir: bool, expanded: bool, has_sub: bool, menu: &mut Option<MenuCmd>) {
    if is_dir {
        if expanded {
            if ui.button("Collapse").clicked() {
                *menu = Some(MenuCmd::Collapse(path.to_path_buf()));
                ui.close_menu();
            }
        } else {
            if ui.button("Expand").clicked() {
                *menu = Some(MenuCmd::Expand(path.to_path_buf()));
                ui.close_menu();
            }
            if has_sub && ui.button("Expand all").clicked() {
                *menu = Some(MenuCmd::ExpandAll(path.to_path_buf()));
                ui.close_menu();
            }
        }
    }
    if ui.button("Look at").clicked() {
        *menu = Some(MenuCmd::Look(path.to_path_buf()));
        ui.close_menu();
    }
    if ui.button("Properties").clicked() {
        *menu = Some(MenuCmd::Props(path.to_path_buf()));
        ui.close_menu();
    }
}

fn apply_menu(state: &mut AppState, pickables: &Query<(&Pickable, &Transform)>, cmd: MenuCmd) {
    match cmd {
        MenuCmd::Expand(path) => {
            state.nav.go(path.clone(), |p| pick::live_place(pickables, p));
            deploy::start_deploy(state, &path, true);
        }
        MenuCmd::ExpandAll(path) => {
            state.nav.go(path.clone(), |p| pick::live_place(pickables, p));
            expand_all(&mut state.root, &path, false);
            state.dirty = true;
        }
        MenuCmd::Collapse(path) => {
            collapse_all(&mut state.root, &path, false);
            deploy::start_deploy(state, &path, false);
            state.nav.select(path);
        }
        MenuCmd::Look(path) => {
            state.nav.go(path, |p| pick::live_place(pickables, p));
            state.dirty = true;
        }
        MenuCmd::Props(path) => state.props = Some(path),
    }
}

fn expand_all(node: &mut node::Node, path: &Path, inside: bool) {
    let here = inside || node.path == path;
    if here && node.is_dir() {
        node.expanded = true;
        node.deployment = 1.0;
    }
    if here {
        for child in &mut node.children {
            expand_all(child, path, true);
        }
    } else {
        for child in &mut node.children {
            expand_all(child, path, false);
        }
    }
}

fn collapse_all(node: &mut node::Node, path: &Path, inside: bool) {
    let here = inside || node.path == path;
    if here && inside && node.is_dir() {
        node.expanded = false;
        node.deployment = 0.0;
    }
    if here {
        for child in &mut node.children {
            collapse_all(child, path, true);
        }
    } else {
        for child in &mut node.children {
            collapse_all(child, path, false);
        }
    }
}

fn show_props(ctx: &egui::Context, state: &mut AppState) {
    let Some(path) = state.props.clone() else { return };
    let snap = state.root.find(&path).map(|node| {
        (node.name.clone(), node.kind.clone(), node.size, node.subtree_size, node.children.len(), node.is_dir())
    });
    let Some((name, kind, size, subtree, kids, is_dir)) = snap else {
        state.props = None;
        return;
    };
    let meta = std::fs::symlink_metadata(&path).ok();
    let link = if matches!(kind, node::NodeType::Symlink) { std::fs::read_link(&path).ok() } else { None };
    let mut open = true;
    egui::Window::new("Properties").open(&mut open).collapsible(false).resizable(true).show(ctx, |ui| {
        ui.label(egui::RichText::new(&name).strong());
        ui.label(kind.name());
        ui.label(path.display().to_string());
        if is_dir {
            ui.label(format!("Total size  {}", human_size(subtree)));
            ui.label(format!("Contains  {}", node_count(kids)));
        } else {
            ui.label(format!("Size  {}", human_size(size)));
            if let Some(meta) = meta.as_ref() {
                use std::os::unix::fs::MetadataExt;
                ui.label(format!("Allocation  {}", human_size(meta.blocks() * 512)));
            }
        }
        if let Some(meta) = meta.as_ref() {
            use std::os::unix::fs::MetadataExt;
            ui.label(format!("Owner  uid {}", meta.uid()));
            ui.label(format!("Group  gid {}", meta.gid()));
        }
        if let Some(target) = &link {
            ui.label(format!("Points to  {}", target.display()));
        }
    });
    if !open {
        state.props = None;
    }
}

fn show_dirs(
    ui: &mut egui::Ui,
    node: &mut node::Node,
    selected: Option<&Path>,
    depth: usize,
    select: &mut Option<PathBuf>,
    toggle: &mut Option<PathBuf>,
    menu: &mut Option<MenuCmd>,
) {
    if !node.is_dir() {
        return;
    }
    ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 14.0);
        let has_sub = node.children.iter().any(|child| child.is_dir());
        let marker = if !has_sub {
            " "
        } else if node.expanded {
            "−"
        } else {
            "+"
        };
        if ui.small_button(marker).clicked() && has_sub {
            *toggle = Some(node.path.clone());
        }
        let on = selected == Some(node.path.as_path());
        let resp = ui.selectable_label(on, &node.name);
        if resp.clicked() {
            *select = Some(node.path.clone());
        }
        let path = node.path.clone();
        let expanded = node.expanded;
        resp.context_menu(|ui| {
            fill_menu(ui, &path, true, expanded, has_sub, menu);
        });
    });
    if node.expanded {
        for child in &mut node.children {
            show_dirs(ui, child, selected, depth + 1, select, toggle, menu);
        }
    }
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "K", "M", "G", "T"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{:.1} {}", size, UNITS[unit])
    }
}
