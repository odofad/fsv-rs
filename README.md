# fsv-rs

Rust port of [fsv](https://fsv.sourceforge.net/) ([mcuelenaere/fsv](https://github.com/mcuelenaere/fsv)). Ubuntu 22.04 and up. Bevy / wgpu, so the window is Vulkan.

Code rules are in [docs/coding-rulebook.md](docs/coding-rulebook.md).

## Licence

fsv is Copyright (C)1999 Daniel Richard G. and is free software under the GNU Lesser General Public License, version 2 or any later version. fsv-rs is derived from it and takes up that option: it is licensed under the GNU Lesser General Public License, version 3 or later. The LGPL 3 is a set of additional permissions on the GNU General Public License 3, so both texts are here: [COPYING.LESSER](COPYING.LESSER) and [COPYING](COPYING). Each source file names the fsv files it is derived from.

fsv-rs comes with no warranty. The Rust crates it builds on keep their own licences; their notices, and those of the fonts egui bundles, are in [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md). Packages of fsv-rs ship that file beside COPYING and COPYING.LESSER.

## Install on Ubuntu

For Ubuntu 22.04, 24.04, 26.04, and 26.10, from [ppa:odofad/experimental](https://launchpad.net/~odofad/+archive/ubuntu/experimental):

```
sudo add-apt-repository ppa:odofad/experimental
sudo apt update
sudo apt install fsv-rs
```

## Build from source

Rust 1.88 or newer, and on Ubuntu:

```
sudo apt install pkg-config libasound2-dev libudev-dev
cargo build --release
cargo test
```

## Plan

The Bevy app stays. Scanner, window, camera, and both layouts stay in the tree. We do not start over.

A function is ported when a small fake tree produces the same radii, angles, and heights as the C function. A screenshot is not the test. Notes are not the test. The numbers are.

GTK, dialogs, and the old OpenGL setup are not ported function by function. Bevy replaces `gui.c`, `dialog.c`, and `ogl.c`.

The current order of work, with the known bugs, is in [docs/port-strategy.md](docs/port-strategy.md).

### 1. Map the picture code

Write an index, one page, from the source. No new drawing in this step.

| C file | Rust | What it decides |
|---|---|---|
| `common.h` | `node.rs` | Node, sizes, per-mode geometry |
| `scanfs.c` | `scan.rs` | The tree |
| `geometry.c` MapV | `layout.rs` | Area is size. Dir height 384. File height 128 |
| `geometry.c` TreeV | `layout.rs` | Platforms, rows, wires, `sqrt(size)` file height |
| `geometry.c` DiscV | later | Incomplete upstream. Last |
| `camera.c` | `main.rs` | Orbit, fly-to, bird's eye, framing |
| `color.c` | `main.rs` | Type, age, wildcards. Dirs ignore age |
| `tmaptext.c` | `main.rs` | Names on the faces |
| `animation.c`, `colexp.c` | later | Open and close motion |

Under each function, the constants it uses and the next function it calls. If a behavior is not on that page, it is not a feature.

Functions to walk, in order:

1. `mapv_init` / the treemap pack
2. `mapv_apply_label`
3. `treev_init_recursive`
4. `treev_reshape` / `treev_build_dir`
5. `treev_gldraw_inbranch` / `treev_gldraw_outbranch`
6. `treev_apply_label`
7. Camera framing (`geometry_treev_max_leaf_height`, bird's eye)
8. `node_type_color` / `time_color`
9. Face labels
10. Expand / collapse motion
11. `discv_init_recursive` (only what the C actually draws)

### 2. Golden numbers, no window

Done: `tests/c-reference` produces them from upstream itself, and `src/reference.rs` checks the Rust against them. `MAP.md` has the results.

A Rust test, or a tiny `print` mode, over a fixture of three directories and five files. Compare radii, angles, and heights to the formulas. Do this before changing the picture again.

MapV must show area from size, directory height 384, file height 128, in the original units, before the view scale.

TreeV must show platform height 158.2, leaf edge 256, branch width 256, and a wire only where `treev_gldraw_outbranch` runs: from an open directory to a child that is itself open.

### 3. Re-check what we already draw

Same order as the list above. Each function that already has Rust code gets the fixture before any more tweaking. Where the Rust disagrees with the C, the C wins, except the exceptions below.

### 4. Then the rest

Camera framing, color modes, names on the faces, open/close motion. DiscV last. The PPA stays experimental until the numbers match.

## Exceptions

These stay written down so they are not "fixed" by accident.

- **Tall files.** `leaf.height = sqrt(size)` is the formula. On a modern disk that makes a gigabyte file about a hundred times the platform, and the tree disappears. The port keeps the order of `sqrt` and stops at 2.4 leaf-edges. Below one leaf edge (64 KB) the port follows the C, so small files keep their differences. `tall_file_exception_is_recorded` prints both the C value and the port's for every fixture leaf.
- **Platform floor.** The C platform is 158.2 tall. The port uses 320 so the slab still reads when the camera goes under it.
- **Branch height.** The C branch is a flat quad on z = 0, 256 wide. The port gives it 48 of height so the wire is not a sheet.
- **Age colors.** Default in `color.c` is by type. Age is a switch. Directories keep the type color. The one-week window paints an old archive one color, so the rainbow runs from the oldest file in the tree to the newest. That difference is recorded, not hidden.
- **One file system.** `scanfs.c` goes into every file system mounted inside the tree. On Ubuntu that puts `/proc/kcore` (many terabytes), `/sys`, `/run` and every snap image into a scan of `/`, and the sizes the picture is built on stop meaning anything. The port stays on the file system it starts on, like `du -x`: a mount point shows as an empty directory. `--cross-mounts` scans across them, as upstream does.
- **DiscV.** `discv_gldraw_folder` is still empty upstream. We do not invent the missing half.
- **Mouse.** Locked. The middle button orbits. The right button slides the view. The wheel zooms, and it does nothing while the pointer is on a panel. The manual dollies with the middle button and opens a menu with the right button. Do not put those back.
- **A click on a closed folder opens it.** A click on an open folder only flies there. It does not collapse. The manual's left click only selects. Leave this as it is.
- **Right click on the view still pans.** The context menu is on the list, which is where the manual also puts it. Do not move pan off the right button.

## Out of scope until the numbers match

More spacing, thicker wires, new camera moves, and packaging beyond the experimental PPA.

## Extended features

Not part of the port. Do not build these while a picture function is still wrong.

- **Thumbnails on the file blocks.** The name stays on top. The picture is a square patch on the side, not a texture stretched down the tower, so height still means size. A file shorter than one leaf-edge is raised to a cube so the picture is not crushed. Taller files keep their height and the same square.
- **Read Ubuntu's cache, do not invent one.** `~/.cache/thumbnails/large` then `normal`. The file name is the MD5 of the `file://` URI. Use the PNG only if its stored modification time matches the file. A miss, or an entry under `thumbnails/fail`, leaves the block its color. Only the platform the camera has flown to.
- **Video is separate.** Files skips anything over 50 MB, so a rush is not in that cache. A frame grab for video comes after the stills, and it is saved the same way.
