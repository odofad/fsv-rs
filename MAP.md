# Picture map

Index of the original picture code in [mcuelenaere/fsv](https://github.com/mcuelenaere/fsv) (`src/`, LGPL-2.1). This is the checklist for the port. A behavior that is not on this page is not a feature.

GTK, dialogs, and the old OpenGL setup (`gui.c`, `dialog.c`, `ogl.c`) are not mapped. Bevy replaces them.

## Data

`common.h`

- `NodeDesc`: type, name, `size`, `size_alloc`, owner, perms, atime/mtime/ctime, color, five geometry slots.
- `DirNodeDesc` adds three more geometry slots, `deployment` (0 collapsed, 1 expanded), and `subtree.size` plus a count per node type. Subtree size does not include the directory node itself.
- `scanfs` walks with `scandir`, then `compare_node`: directories first, then larger to smaller (a directory's size is its own size plus `subtree.size`), then A to Z.

`geometry.h` stores per-mode numbers in those slots:

| Mode | Fields |
|---|---|
| MapV | corners `c0`, `c1`, `height` |
| TreeV leaf | `distance`, `theta`, `height` |
| TreeV platform | `theta`, `depth`, `arc_width`, `height`, `subtree_arc_width` |
| DiscV | `radius`, `theta`, derived `pos`. Marked work in progress |

## 1. MapV pack

`mapv_init` then `mapv_init_recursive`.

Constants: root aspect 1.2, border proportion 0.01, directory height 384, file height 128. Side slant by type: directory 0.032, file 0.064, symlink 0.333, fifo and socket 0, char and block 0.25.

Root footprint is `sqrt(subtree.size / 1.2)` by `1.2` times that. The root node's own height is 0. The first real directory is height 384.

Children are packed onto the parent's top face, after the slant inset. A node counts as `max(256, size)`, plus subtree size if it is a directory. Block area is `(sqrt(that) + border)^2`, then scaled so the blocks fill the face. Rows run along the wide side. A block that comes out taller than it is wide ends the row. The third pass is an empty comment: the optimizer was never written. Placement starts at the right/rear corner and walks the already-sorted list, so the largest blocks land first.

`mapv_apply_label` sits on the top face, inset by the same slant. A directory label is at z = 0 of that face. A file label is at the file height. Label box is 0.8125 of the face width and `(2 - phi)` of the depth. `phi` is 1.618.

Call: `mapv_init` -> `mapv_init_recursive` -> same for each child directory.

## 2. TreeV platforms

`treev_init` -> `treev_init_recursive` -> `treev_arrange` -> `treev_arrange_recursive` -> `treev_reshape_platform`.

Constants, original units:

| Name | Value |
|---|---|
| leaf edge | 256 |
| platform height | 158.2 |
| branch width | 256 |
| gap between platforms (depth) | 2048 |
| gap across an arc (width) | 512 |
| minimum core radius | 8192 |
| core grow factor | 1.25 |
| arc of the whole tree | 90 to 225 degrees |
| curve step | 5 degrees |

`treev_init_recursive` sets every platform height to 158.2 and every leaf height to `sqrt(max(64, size))`, with subtree size added for a directory. The multiplier is 1. There is no cap.

`treev_reshape_platform` estimates area from the child count (`1.5 * edge * ceil(sqrt(n)) + 0.5 * edge`, squared), then solves a cubic so the outer edge length equals the depth. Depth is then rounded up to a whole number of leaf rows. Arc width has a floor: the inner edge must be at least two leaf edges plus the 512 spacer.

`treev_arrange` grows or shrinks the core radius (start 8192, step 1.25) until the root subtree arc sits between 90 and 225 degrees. A collapsed directory contributes no arc. An expanded directory contributes the max of its own arc and its subtree arc. Children are spread around the parent's centerline.

## 3. TreeV leaves and wires

`treev_build_dir` lays children from the inner edge outward, walking the child list backwards, so the smallest land on the inside. A row holds `floor((arc_length - 128) / 384)` nodes. Centers are 384 apart (1.5 edges). The first center is one edge out from the inner radius. After the rows, platform depth is rewritten to the real outer edge. That is the depth that matters. The reshape value is only an estimate.

`treev_draw_recursive` returns true only when that directory is fully expanded. The parent records the first and last child that returned true.

Wires (`treev_gldraw_inbranch`, `treev_gldraw_outbranch`) run only for a directory that is itself fully expanded:

- one radial stem, cartesian width 256, from halfway across the incoming gap to the inner edge
- if at least one child is fully expanded, one arc from that first child's angle to that last child's angle, centered in the outgoing gap, radial thickness 256, plus a square corner of one branch-width

A wire does not go to a closed folder. It is one arc spanning every open child, not one wire per child.

`treev_apply_label`: a leaf name is on the top face, rotated with the leaf. A platform name is curved just inside the inner edge, at z = 0.

Collapsed directory: drawn as a leaf, plus the folder glyph. Expanded: platform plus leaf children. In between: the leaf shrinks and the platform grows from that leaf's position, scaled by `deployment`.

## 4. Camera

`camera.c`. Field of view is 60 degrees. Near clip is half the distance. Far clip is 128 times the near clip.

Distance comes from `field_distance`: the target should fill the view. MapV uses the root width, or the stacked expanded height, whichever is larger. First view is theta 270, phi 0, distance 4 times that. TreeV uses twice the outer radius of the laid-out tree. First view is theta 0, phi 90 (looking down), distance 2 times the fit, aimed at the middle of the root platform.

`camera_look_at` flies to a node. `camera_birdseye_view` saves the camera, goes up, and restores it. `camera_dolly` and `camera_revolve` are the manual moves. Scrollbars exist. DiscV scrollbar code is empty.

TreeV camera heading (`treev_camera_theta`, `camera_treev_lpan_look_at`): at a leaf it is `-15 * leaf.theta / platform.arc_width`, a small fraction of where the leaf sits in its parent's arc. At a platform it is `-0.125 * (target theta - 90)`. So the camera swings only a little as it moves round the tree.

Those are camera headings, not leaf rotations. A leaf turns by its full angle: `treev_gldraw_leaf` rotates its corners by `leaf.theta` inside the platform, and the platform is turned by `platform.theta` with `glRotated`, so a leaf's edges run along and across the radius.

## 5. Color

`color.c`. Default mode is by node type. Directories always keep the type color, in every mode.

Age uses mtime and a window of one week ending now. Rainbow, 1024 steps. Older than the window is the first color at half brightness. Newer than now is the last color at half brightness. An archive older than a week is one color, not a spread from oldest file to newest.

Wildcards are a third mode. A directory still uses the type color. An unmatched file falls back to the type color.

## 6. Names and motion

`tmaptext.c` draws three ways: straight (MapV), straight but rotated (TreeV leaves), curved (TreeV platform names). The glyph aspect is fixed. The label box from geometry is the maximum size, and the text is fitted inside it.

`colexp` drives `deployment` between 0 and 1. Each step calls `geometry_colexp_in_progress`, which marks TreeV branches stale and asks for a rearrange. `animation.c` is the timer: `morph` eases a double toward a target. Open and close are that ease, not an instant swap.

## 7. DiscV

`discv_init_recursive` does assign radii and angles. `discv_gldraw_node` draws a disc. `discv_gldraw_folder` is empty. `discv_build_dir` forces deployment to 1 and is marked to be fixed. Not in scope until MapV and TreeV numbers match, and then only the part that actually draws.

## What the Rust already has, against this map

Checked by `src/reference.rs` against numbers from upstream itself (`tests/c-reference`, mcuelenaere/fsv `4ef9040`), over five fixtures. `cargo test` runs what matches. `cargo test -- --ignored` shows the rest, each with the port-strategy item that fixes it.

Matches the C:

- MapV, every node, all five fixtures: corners and heights, the row walk, the 256-byte floor, directory own sizes, the root sized from the real byte count.
- TreeV root platform: inner radius, angle, depth, arc width, including the core radius growing from 8192 to 10240 in `wide`. Child platform depth wherever the arc width still gives the same rows.
- TreeV platforms, leaf positions and +x direction in all five fixtures.
- TreeV leaf edges: 256 for a block, 224 for the flat tile an open directory leaves on its parent.
- TreeV wires where nothing is opening: the stem in, the stem out, the arc across the open children with its square corners. The C stems are rectangles and the port's are thin arcs; they agree to within a unit at the corners.

- Orientation (3.1, fixed): layout coordinates become Bevy's through a rotation in `coords.rs`, so MapV starts at the right/rear corner on screen, TreeV leaves have their +x along the radius, and leaf and platform names run clockwise with the tops of the letters out, as tmaptext.c draws them.

- Picking (3.2, fixed; fsv uses OpenGL selection): a leaf is tested as its own turned box, a platform as its arc. A click in the empty corner of a platform's bounding box no longer picks it.

- Back (3.3, fixed): every move, a click in the view included, goes on the history, and Back never stays on the node already shown.

- Camera limits (3.4, fixed): the wheel stops at camera.c's 16 original units, not a fixed world distance, so a small block in a big tree can be reached; flights size themselves from the target with no fixed floor; near is half the distance and far 128 times near; the camera can look straight down. Going under the tree stays possible (README "Platform floor").

- Small leaves (3.5, fixed): below one leaf edge a leaf is `sqrt(bytes)` tall, as in the C. The 51.2 floor is gone; the Tall files cap above one edge stays.

- Mounts (3.6, README exception "One file system"): the scan stays on the root's file system and shows a mount point as an empty directory. `--cross-mounts` gives scanfs.c's behaviour.

- Small ones (3.7, fixed): a click on a file starts no open animation, and the root is scanned by its real path, as scanfs.c does, so `.` and `..` have names.

- Child platforms (3.8, fixed): each platform is shaped at the radius treev_arrange estimates from its parents' estimated depths, and drawn at the radius their real depths give, as in the C. Every platform, leaf position and +x direction, and every wire where nothing is opening, now matches in all five fixtures.

- Directory leaf height (3.9, fixed): `sqrt(max(64, own) + subtree)`, as treev_init_recursive. Every leaf height in the five fixtures matches through the Tall files cap.

- Opening directories (3.10, fixed): no wires into a directory until it is fully open, the parent's arc spans only fully open children, and the flat tile stays under the shrinking block, which carries the folder outline, as treev_draw_recursive draws it.

Differs from the C (port-strategy Phase 3):


Kept on purpose (README Exceptions), recorded by tests that show both values:

- Tall files: the C height up to one leaf edge, then the slow climb to 2.4 edges (`tall_file_exception_is_recorded`).
- Platform height 320, not 158.2 (`platform_floor_exception_is_recorded`).
- The C draws a branch as a flat quad on z = 0. The port gives it 48 units of height.

Compared, still different (port-strategy Phase 5; the tests are written and ignored with the item):

- **5.1 First view.** fsv opens on where `camera_look_at( root )` comes to rest (`mapv_view`, `treev_view`). Headings match. MapV: the C sits 52.5 degrees up, 639 units away in `small`, aimed halfway up the stack of open directories; the port 48.7 degrees, 731 units, aimed at the base. TreeV: the C sits 30 degrees up, 1995 units away, aimed 0.3 of the way into the root platform less 0.2 of the gap; the port looks nearly straight down (77 degrees) from 2.4 times as far.
- **5.3 Names.** Positions and heights match: MapV names on the top face, TreeV names on each leaf through the Tall files cap. The room they get does not. The C gives a block 0.8125 of its slant-inset face across and (2 - phi) along; a TreeV leaf 0.875 of the edge (0.8125 for a directory) across and (2 - phi) along. The port gives 0.72 and 0.5 of the whole face. A platform name's line sits about 44 units outside the C's band inside the inner edge.

- **Needs a decision: the metanode.** The C draws a full circle at the core radius and a stem from it to the root. The port draws neither. Port them, or add them to the Exceptions.

Not in the reference:

- Color. The port starts by type and age is the switch. The rainbow runs from the oldest file to the newest, not a one-week window (README exception).
- The open/close ease over time. The reference has one fixed moment, deployment 0.5.
