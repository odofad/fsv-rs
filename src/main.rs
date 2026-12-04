// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the app, camera, picking and panel. It is derived from fsv camera.c, color.c, tmaptext.c, colexp.c, animation.c and dialog.c:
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

//! Startup: scan the tree, build the app, add the systems. Everything
//! else lives in its own module.

mod camera;
mod color;
mod coords;
mod deploy;
mod labels;
mod layout;
mod nav;
mod node;
mod panel;
mod pick;
mod render;
mod scan;

#[cfg(test)]
mod reference;

use std::path::PathBuf;

use bevy::prelude::*;
use bevy_egui::EguiPlugin;
use clap::Parser;

use crate::color::Paint;

#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Args {
    #[arg(default_value = ".")]
    path: PathBuf,
    #[arg(long)]
    print: bool,
    #[arg(long)]
    treev: bool,
    /// Scan into other file systems mounted inside the tree, as fsv does.
    #[arg(long)]
    cross_mounts: bool,
}

/// Everything the systems share.
#[derive(Resource)]
struct AppState {
    root: node::Node,
    mode: layout::LayoutMode,
    /// Selection, history, and the flight to the selected node.
    nav: nav::Nav,
    /// Block under the cursor. Readout only, does not rebuild.
    hovered: Option<PathBuf>,
    /// color.c. Directories keep the type color in every mode.
    paint: Paint,
    /// World size the TreeV camera should fit, and the point it looks at.
    frame: f32,
    focus: Vec3,
    frame_pending: bool,
    /// Properties window, from the list's right-click menu.
    props: Option<PathBuf>,
    root_input: String,
    root_error: String,
    /// Directories easing open or closed. TreeV only.
    deploys: Vec<deploy::DeployAnim>,
    /// Whether a scan crosses into other file systems.
    mounts: scan::Mounts,
    /// World units per original unit in the current layout.
    unit: f32,
    /// Rebuild the meshes. Not Bevy's change flag: writing geometry
    /// onto the tree must not schedule another rebuild by itself.
    dirty: bool,
}

fn main() {
    let args = Args::parse();

    let mounts = if args.cross_mounts { scan::Mounts::Cross } else { scan::Mounts::Stay };
    match scan::scan(&args.path, mounts) {
        Ok(root) => {
            if args.print {
                node::print_tree(&root, 0);
                return;
            }

            let mode = if args.treev { layout::LayoutMode::TreeV } else { layout::LayoutMode::MapV };

            let root_input = root.path.display().to_string();
            App::new()
                .add_plugins(DefaultPlugins)
                .add_plugins(EguiPlugin)
                .insert_resource(AppState {
                    nav: nav::Nav::new(root.path.clone()),
                    root,
                    mode,
                    hovered: None,
                    paint: Paint::Type,
                    frame: 36.0,
                    focus: Vec3::ZERO,
                    frame_pending: true,
                    props: None,
                    root_input,
                    root_error: String::new(),
                    deploys: Vec::new(),
                    unit: 1.0,
                    mounts,
                    dirty: true,
                })
                .add_systems(Startup, setup)
                .add_systems(
                    Update,
                    (
                        panel::side_panel,
                        camera::orbit_camera.after(panel::side_panel),
                        pick::hover_pick.after(panel::side_panel),
                        pick::click_expand.after(panel::side_panel).before(render::rebuild_layout),
                        deploy::step_deploy.after(pick::click_expand).before(render::rebuild_layout),
                        render::rebuild_layout,
                        camera::apply_frame,
                        camera::fly_to_opened.after(render::rebuild_layout),
                    ),
                )
                .run();
        }
        Err(e) => {
            eprintln!("scan error: {}", e);
            std::process::exit(1);
        }
    }
}

fn setup(
    mut commands: Commands,
    mut state: ResMut<AppState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.insert_resource(AmbientLight { color: Color::WHITE, brightness: 400.0 });

    commands.spawn((
        DirectionalLight { illuminance: 22_000.0, shadows_enabled: false, ..default() },
        Transform::from_xyz(8.0, 24.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    render::spawn_geometry(&mut commands, &mut state, &mut meshes, &mut materials, &mut images);
    state.dirty = false;

    let (transform, orbit) = camera::first_camera(state.mode, state.frame, state.focus);
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 60.0_f32.to_radians(), ..default() }),
        transform,
        orbit,
    ));
}
