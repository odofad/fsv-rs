// fsv-rs - a Rust port of fsv, the 3D File System Visualizer
// Copyright (C) 2026 odofad
//
// This file holds the selection and its history. It is derived from fsv
// camera.c and dialog.c (the current node, Back, Root and Up):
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

//! The selected node, the history Back walks, and the bookkeeping for the
//! flight to a newly selected node.
//!
//! A flight starts from where the old node is on screen and ends where the
//! new one is after the rebuild. `go` records where the old one was; the
//! rebuild reports both through `note_place`; `ready_flight` hands them to
//! the camera once both are known.
//!
//! A click in the view, the panel, the menu and the toolbar all go
//! through `go`, so Back retraces every move.

use std::path::{Path, PathBuf};

use bevy::math::Vec3;

/// What the camera needs to fly to a new node.
pub struct Flight {
    /// The node flown to.
    pub to: PathBuf,
    /// Where it is now, and its size: translation and scale of its largest piece.
    pub to_place: (Vec3, Vec3),
    /// Where the node flown from is after the rebuild, if it is still on screen.
    pub from_place: Option<(Vec3, Vec3)>,
    /// Where the node flown from was before the rebuild, and its larger ground side.
    pub from_pos: Vec3,
    pub from_span: f32,
}

pub struct Nav {
    root: PathBuf,
    /// The current node. None means the root, before anything is chosen.
    pub selected: Option<PathBuf>,
    /// Nodes the camera has already visited. Back walks this.
    history: Vec<PathBuf>,
    backtracking: bool,
    fly_to: Option<PathBuf>,
    fly_from: Option<PathBuf>,
    fly_from_pos: Vec3,
    fly_from_span: f32,
    fly_from_place: Option<(Vec3, Vec3)>,
    fly_to_place: Option<(Vec3, Vec3)>,
    fly_from_area: f32,
    fly_to_area: f32,
}

impl Nav {
    pub fn new(root: PathBuf) -> Self {
        Nav {
            root,
            selected: None,
            history: Vec::new(),
            backtracking: false,
            fly_to: None,
            fly_from: None,
            fly_from_pos: Vec3::ZERO,
            fly_from_span: 1.0,
            fly_from_place: None,
            fly_to_place: None,
            fly_from_area: 0.0,
            fly_to_area: 0.0,
        }
    }

    /// A new tree: nothing selected, no history. A flight already under
    /// way keeps its bookkeeping, as before.
    pub fn reset(&mut self, root: PathBuf) {
        self.root = root;
        self.selected = None;
        self.history.clear();
    }

    /// The current node, the root when nothing is chosen.
    pub fn current(&self) -> PathBuf {
        self.selected.clone().unwrap_or_else(|| self.root.clone())
    }

    /// True when there is somewhere for Back to go.
    pub fn can_go_back(&self) -> bool {
        !self.history.is_empty()
    }

    /// Select `path`, from the view, the panel, the menu or the toolbar,
    /// and fly there. The node left behind goes on the history, unless
    /// this move is Back. `place` says where a node is on screen now.
    pub fn go(&mut self, path: PathBuf, place: impl Fn(&Path) -> (Vec3, f32)) {
        let from_path = self.current();
        let backtracking = std::mem::take(&mut self.backtracking);
        if from_path != path && !backtracking && self.history.last() != Some(&from_path) {
            self.history.push(from_path.clone());
        }
        self.start_flight(from_path, path.clone(), &place);
        self.selected = Some(path);
    }

    /// Back: fly to the last node on the history that is not the one shown,
    /// without recording the one left behind.
    pub fn back(&mut self, place: impl Fn(&Path) -> (Vec3, f32)) {
        let current = self.current();
        while let Some(prev) = self.history.pop() {
            if prev != current {
                self.backtracking = true;
                self.go(prev, place);
                return;
            }
        }
    }

    /// Select `path` without flying, as closing a directory does.
    pub fn select(&mut self, path: PathBuf) {
        self.selected = Some(path);
    }

    fn start_flight(&mut self, from: PathBuf, to: PathBuf, place: &impl Fn(&Path) -> (Vec3, f32)) {
        let (from_pos, from_span) = place(&from);
        self.fly_from = Some(from);
        self.fly_from_pos = from_pos;
        self.fly_from_span = from_span;
        self.fly_to = Some(to);
    }

    /// The rebuild is about to report places again.
    pub fn clear_places(&mut self) {
        self.fly_from_place = None;
        self.fly_to_place = None;
        self.fly_from_area = 0.0;
        self.fly_to_area = 0.0;
    }

    /// The rebuild put a piece of `path` here. The largest piece counts.
    pub fn note_place(&mut self, path: &Path, translation: Vec3, scale: Vec3) {
        let area = scale.x * scale.z;
        if self.fly_from.as_deref() == Some(path) && area >= self.fly_from_area {
            self.fly_from_area = area;
            self.fly_from_place = Some((translation, scale));
        }
        if self.fly_to.as_deref() == Some(path) && area >= self.fly_to_area {
            self.fly_to_area = area;
            self.fly_to_place = Some((translation, scale));
        }
    }

    /// The flight, once the node flown to is on screen. Takes it: the next
    /// call returns None until the next `go`.
    pub fn ready_flight(&mut self) -> Option<Flight> {
        let to = self.fly_to.clone()?;
        let to_place = self.fly_to_place?;
        let flight = Flight {
            to,
            to_place,
            from_place: self.fly_from_place,
            from_pos: self.fly_from_pos,
            from_span: self.fly_from_span,
        };
        self.fly_to = None;
        self.fly_from = None;
        Some(flight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nowhere(_: &Path) -> (Vec3, f32) {
        (Vec3::ZERO, 1.0)
    }

    fn nav() -> Nav {
        Nav::new("root".into())
    }

    fn at(nav: &Nav) -> PathBuf {
        nav.current()
    }

    #[test]
    fn back_retraces_panel_moves() {
        let mut nav = nav();
        nav.go("root/a".into(), nowhere);
        nav.go("root/a/b".into(), nowhere);
        nav.back(nowhere);
        assert_eq!(at(&nav), PathBuf::from("root/a"));
        nav.back(nowhere);
        assert_eq!(at(&nav), PathBuf::from("root"));
        assert!(!nav.can_go_back());
    }

    #[test]
    fn going_where_you_are_records_nothing() {
        let mut nav = nav();
        nav.go("root".into(), nowhere);
        assert!(!nav.can_go_back());
    }

    #[test]
    fn a_flight_waits_until_the_node_is_on_screen() {
        let mut nav = nav();
        nav.go("root/a".into(), |_| (Vec3::X, 2.0));
        assert!(nav.ready_flight().is_none(), "not drawn yet");
        nav.clear_places();
        nav.note_place(Path::new("root/a"), Vec3::Y, Vec3::ONE);
        nav.note_place(Path::new("root/a"), Vec3::Z, Vec3::splat(3.0));
        let flight = nav.ready_flight().expect("drawn now");
        assert_eq!(flight.to, PathBuf::from("root/a"));
        assert_eq!(flight.to_place, (Vec3::Z, Vec3::splat(3.0)), "the largest piece");
        assert_eq!((flight.from_pos, flight.from_span), (Vec3::X, 2.0));
        assert!(nav.ready_flight().is_none(), "taken");
    }

    /// A click in the view, then Back. The click used to go unrecorded, so
    /// Back popped the node already shown and lost the next move as well.
    #[test]
    fn back_after_a_view_click_returns_to_where_the_click_left() {
        let mut nav = nav();
        nav.go("root/a".into(), nowhere);
        nav.go("root".into(), nowhere);
        nav.back(nowhere);
        assert_eq!(at(&nav), PathBuf::from("root/a"));
        nav.go("root/b".into(), nowhere);
        nav.back(nowhere);
        assert_eq!(at(&nav), PathBuf::from("root/a"), "the move after Back was recorded");
    }

    #[test]
    fn back_never_stays_put() {
        let mut nav = nav();
        nav.go("root/a".into(), nowhere);
        nav.go("root".into(), nowhere);
        nav.go("root/b".into(), nowhere);
        nav.go("root".into(), nowhere);
        // History: root, a, root, b. Shown: root.
        nav.back(nowhere);
        assert_eq!(at(&nav), PathBuf::from("root/b"));
        nav.back(nowhere);
        assert_eq!(at(&nav), PathBuf::from("root"));
        nav.back(nowhere);
        assert_eq!(at(&nav), PathBuf::from("root/a"));
    }
}
