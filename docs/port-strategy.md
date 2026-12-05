# Port and Fix Strategy

The order of work from here. It follows the README plan and the coding rulebook. No code changes until this is agreed.

## Where things stand

- Step 1 of the plan is done. `MAP.md` indexes the picture code. One line in it is wrong: a TreeV leaf is rotated by its full angle in the C, not "a small fraction" of it.
- Step 2 is done (Phase 1). `tests/c-reference` runs upstream `geometry.c` and `camera.c` unchanged over five fixtures, and `src/reference.rs` checks the Rust against those numbers. The old copied and tautological tests are gone.
- Step 3 has its answer in `MAP.md`: MapV matches the C everywhere; TreeV has the four differences Phase 3 items 5 and 8 to 10 fix; the camera and labels are compared in 3.11.
- Phase 2 is done. The code is split by subject, and navigation, picking and the camera are plain functions with tests.
- Phase 3 is done. Every MapV and TreeV layout number in the five fixtures matches the C, and the bugs from the review are fixed. What is still different, the first view and the names, is measured and waits for Phase 5.
- Known bugs from the review: leaves rotated the wrong way, both views mirrored, picking by axis-aligned boxes, Back skipping view clicks, camera limits fixed in world units, a full scene rebuild on every animation frame, blank non-ASCII names, a deploy animation on file clicks, an empty root name for `.`.

## How every change is made

- One numbered item is one PR. A PR does one kind of thing: formatting, refactoring, a test, or a fix (rulebook §9).
- A fix starts with a test that fails without it. A test for a known mismatch can land first as `#[ignore = "port-strategy 3.1"]`. The fix removes the `ignore`.
- `MAP.md`'s "What the Rust already has" changes in the same commit as the code it describes.
- A new difference from the C goes under the README's Exceptions, with a test that records both values.

## Phase 0. Ground rules in place

No behaviour changes.

1. **Formatting.** Add `rustfmt.toml` and `clippy.toml` (rulebook §1). Run `cargo fmt`. Nothing else in the commit.
2. **Lints and lock file.** Commit `Cargo.lock`. Add `[lints.clippy]` and `rust-version`. Fix the Clippy warnings that need no design (`map_or`, the no-op `as_ref`, the same-type cast). Mark the long functions and the many-argument functions with `#[expect]` and a pointer to the phase that splits them.
3. **Docs that disagree with the code or the C.** The README's Ubuntu versions (22.04 is in the PPA list, "24.04 and up" in the intro). Packaging is "out of scope" while a PPA ships. The leaf-yaw line in `MAP.md`. The `--ignored` note in `golden.rs`. Build dependencies in the README.

## Phase 1. A real reference

Done. Tests only, plus one split in `layout.rs` so the tests can read TreeV before the view scale. This is the plan's step 2, done against the C.

1. **C harness.** `tests/c-reference/`, pinned to mcuelenaere/fsv `4ef9040`. It copies the arithmetic of the named functions verbatim from `geometry.c` and `camera.c`. GL calls become no-op macros. `GNode` comes from glib, as upstream. A `Makefile` builds it with `cc` and `pkg-config glib-2.0`. It is not part of `cargo test`.
   - MapV: `mapv_init`, `mapv_init_recursive`, `mapv_apply_label` box.
   - TreeV: `treev_init_recursive`, `treev_reshape_platform`, `treev_arrange`, `treev_arrange_recursive`, the row loop of `treev_build_dir`, the wire extents from `treev_gldraw_inbranch` and `treev_gldraw_outbranch`.
   - Camera: `field_distance`, the first MapV and TreeV views, near and far clip.
2. **Fixtures.** The existing one (three directories, five files). The 32-child `home` from `treev_root_is_a_platform_not_a_ring`. One deep chain, five levels, every level open, to exercise `treev_arrange` growing the core. One directory opening halfway, `deployment = 0.5`.
3. **Locked numbers.** The harness prints one line per node and field. The output is committed as `tests/c-reference/expected.txt`, with the upstream commit and the date in its header. Regenerating it is a deliberate act with its own commit.
4. **Rust tests against it.** Replace `golden_map` and `golden_treev_heights_and_wires`. The layout tests read `expected.txt` and compare field by field, in original units, before the view scale. Each exception compares to the C value through the exception's own function, so the raw and the changed value are both visible.
5. **Count the gap.** Whatever fails is ignored with a reason, and listed in `MAP.md` under step 3. That list is Phase 3's work, in `MAP.md` order.

## Phase 2. Make the code testable

Done. Refactoring only. The picture does not change. Each step was checked by building the full Bevy scene headlessly over the fixtures, both views, several selections and two color modes, and comparing every entity's transform, mesh, material and texture before and after: identical at every step. That check was a throwaway and is not in the repository.

1. **One coordinate function.** `coords.rs` holds the only change from layout coordinates to Bevy coordinates, and the only place a rotation sign is chosen. At first it reproduces today's mapping, mirror and all. Every Bevy position built from layout values goes through it: the `Vec3::new(x, z, y)` in `spawn_geometry`, the polar maths in `arc_mesh`, `arc_focus`, the curved labels and the arc cursor, and the camera focus that `treev_frame` returns. Layout code stays in the C frame and never builds a Bevy vector.
2. **Navigation as a value.** Selection, history, Back and the fly-from and fly-to bookkeeping move out of `AppState` into a `Nav` struct with methods. Every selection change calls one of them. A view click calls `go_from_view`, which keeps today's behaviour of recording no history; 3.3 makes it `go`.
3. **Camera as functions.** `begin_fly`, `fly_between`, `toggle_birdseye`, `step_fly`, the first view and the framing in `apply_frame` become plain functions on a camera pose, in `camera.rs`, and so do the manual moves.
4. **Picking as functions.** The ray tests move to `pick.rs`. One function, used by both click and hover.
5. **Tree access.** `Node::find` and `find_mut` replace `deployment_of`, `set_deployment`, `set_expanded`, `is_expanded_dir`, `is_dir_path` and `find_node`. `NodeType::short_name()` and `name()` replace the three `match` blocks.
6. **Long argument lists.** `tv_leaf`'s 12 arguments become a `LeafSpot` and a `LeafShape` enum. `push_box`, `raw_arc` and `tv_emit` get structs too. `tv_emit` is split along the C's own functions: platform, in-branch, build-dir, subdirectories, out-branch.
7. **Split `main.rs`.** Into `render.rs`, `labels.rs`, `color.rs`, `panel.rs` and `deploy.rs`; the click, hover and flight systems went to `pick.rs` and `camera.rs`. The moves depended on each other, so they are one commit. `layout.rs` also split into `layout/mapv.rs` and `layout/treev.rs`, so every file is under 800 lines.

`main.rs` now sets up the app and nothing else: 172 lines, from 1,473.

## Phase 3. Fixes

Done. Each item has its own commit with its tests; `MAP.md` lists what each fixed. Changes from the plan below:

- 3.4 kept the camera's ability to go under the tree, which the README's "Platform floor" expects; only straight down was added.
- 3.7 scans the root by its real path (`canonicalize`), as scanfs.c does, not just an absolute one, so `..` gets a name too.
- 3.8 also found a bug in the C harness: wire angles were unwrapped from the first vertex, which breaks past 180 degrees. Fixed, with `expected.txt` regenerated in its own commit.
- 3.11 first extended the harness to record the view fsv comes to rest on after `camera_look_at( root )`, which is what a user sees, rather than `camera_init`'s starting pose. The first view and the names are now measured against the C; matching them is 5.1 and 5.3.

Each item: failing test, then fix, then `MAP.md`. Items 1 to 4 and 7 are the bugs from the review. Items 5 and 6 carry out the decisions below. Items 8 to 11 are what Phase 1 found against the C; their tests are already written and ignored with the item number.

1. **Coordinates.** Change the coordinate function to a rotation, not a mirror: C `(x, y, z)` to Bevy `(x, z, -y)`. Theta then turns counterclockwise seen from above, as in the C, and a leaf at theta is `Quat::from_rotation_y(theta)` with +X along the radius. This fixes the mirrored views and the leaf rotation together. Tests: a leaf's +X is radial at 0, 45, 67.5, 90 and 120 degrees; MapV's first block lands right and rear; arc meshes and leaves agree on where theta is.
2. **Picking.** A ray is moved into the leaf's own frame before the box test. A platform is tested as an annular sector: radius, angle, height. Tests with fixed rays, including a click on the empty corner of a platform's bounding box.
3. **Back.** View clicks go through `Nav`. Back cannot leave `backtracking` set. Tests replay the sequence that sticks today: list click, view click on the root, Back.
4. **Camera scale.** Zoom limits and fly-to distance come from the size of the target, as `field_distance` does. Near clip is half the distance and far is 128 times near, as `camera.c` does. This removes a divergence from the C, so `MAP.md` drops the "near and far follow the engine" line. The pitch clamp allows straight down, so leaving bird's-eye does not jump. Tests on the framing functions with a 4 KB file in a 50 GB tree.
5. **Leaf height floor.** Small leaves follow the C again: `sqrt(max(64, size))`, so 8 units for the smallest. The tall-file cap above one leaf edge stays as it is. Tests: a 64-byte, a 1 KB and a 2.5 KB file give three different heights; a 1 GB file still stops at 2.4 edges. The README's "Tall files" exception gains one sentence: below one leaf edge the port follows the C.
6. **One file system.** The scan stays on the file system it starts on, like `du -x`. A mount point inside the tree shows as an empty directory. `--cross-mounts` scans across them, as upstream `scanfs.c` does. Test with a fixture that has a second device. The README's Exceptions gain an entry.
7. **Small ones.** No deploy animation on a file. The root path is made absolute at startup so `.` has a name. Each with a test.
8. **Child platform shape.** Shape each child platform at the radius the parent's estimated depth gives, as `treev_arrange` does before `treev_build_dir` rewrites the depth. Un-ignores the `treev_platforms_*`, `treev_leaf_orientation_*` and `treev_wires_wide` tests, and part of `treev_leaf_positions_*`.
9. **Directory leaf height.** `sqrt(max(64, own) + subtree)`, as `treev_init_recursive` does. Part of `treev_leaf_heights_*`.
10. **Opening directories.** No wires into a directory until it is fully open, and the parent's arc spans only fully open children. Keep the flat tile under the shrinking leaf. Rest of `treev_wires_half` and `treev_leaf_positions_half`.
11. **What Phase 2 makes comparable.** The camera first: `camera::first_camera` and `frame_treev` against the `mapv_camera` and `treev_camera` records. Then labels, which first need a function that returns a label's box; today `labels.rs` computes it while spawning. The metanode circle and its stem need a decision first: port them, or record an exception.

## Phase 4. Performance

Bevy draws through wgpu, which is Vulkan on Ubuntu, OpenGL where Vulkan is missing. Each fix below lands on a Vulkan cost: draw calls and descriptor sets (4.1), image allocations (4.2), uploads through staging buffers (4.3). The UI thread is the fourth (4.4).

### Where it is measured

- **Here and in CI**, under Xvfb with lavapipe (Vulkan on the CPU): the picture, and the numbers that are the same on every driver. Draw calls, entities, meshes, materials, textures and pipelines per frame; no spawns during an animation frame. A GitHub Actions job fails the build if these regress. Lavapipe timings mean nothing and are not recorded.
- **On real hardware**, for frame time and GPU time:
  - Intel iGPU (Mesa ANV): the baseline. The weakest of the three and the closest to a typical laptop; integrated memory makes wasted images and draw calls cost most.
  - AMD Radeon (Mesa RADV).
  - NVIDIA (proprietary driver).
  - The OpenGL fallback, `WGPU_BACKEND=gl`, on any of them.

### Steps

0. **Measure first.** A `--stats` flag prints, after a few seconds and once an open animation has run: frame time, GPU time per frame (Bevy's render diagnostics, from Vulkan timestamp queries), draw calls, pipelines, and the entity and asset counts. A script generates the test tree: about 20,000 files and directories from a fixed seed, so every run sees the same tree. Run on all three GPUs before any change; the Intel numbers are the baseline. A run on a real home directory too.
1. **Shared assets.** One unit cube. One slanted mesh per slant pair. One material per color, and the age rainbow quantised to the C's 1024 steps. A small, fixed set of pipelines, so nothing compiles mid-session. Test: asset counts do not grow with the tree.
2. **Glyph atlas.** One texture for all names. `font8x8` has Latin, Greek and Hiragana sets beside the basic one, so accented names draw. A missing glyph draws a box, not a gap. Test: a fixed texture count, and an accented name draws.
3. **Animation without rebuild.** Entities are keyed by path. The open/close ease re-runs the layout and updates what moved: the shrinking leaf, the growing platform, the sliding siblings. A rebuild is for a new tree, a new mode or a new color scheme. Test: no spawns during an animation frame, and its last frame identical to a full rebuild.
4. **Background scan.** "Change root" scans on a task, shows a count while it runs, and swaps the tree in when done. The old view stays usable until then. Test: frames keep coming during a large scan.
5. **What the numbers show.** Hover tests every piece each frame, the side panel walks the open tree each frame, and a path lookup searches the whole tree. Fixed only if 4.0 shows they matter.
6. **Measure again.** The same runs on the same three GPUs. The before and after numbers go in this file.

## Phase 5. The rest of the port

The plan's step 4, in its order, each against the harness where the C has numbers:

1. Camera framing and the first views (`camera.c`).
2. Color modes. Type is default. Age keeps the recorded exception.
3. Names on the faces (`tmaptext.c`): straight, rotated, curved, fitted to the label box.
4. Open and close motion (`colexp.c`, `animation.c`): leaf shrinks, platform grows from the leaf, and `treev_arrange` runs at each step.
5. DiscV, only what the C draws.

Packaging changes and the extended features wait until this phase is done.

## Decisions

Agreed on 2026-12-04.

- **Near and far clip follow the C.** Near is half the camera distance, far is 128 times near (Phase 3.4). The camera can then get close to the smallest block. Close up, the part of a tall block nearer than half the distance is cut away, as in fsv.
- **The leaf height floor goes; the tall-file cap stays.** Files today are far larger than in 1999, so above one leaf edge (64 KB) height grows slowly and stops at 2.4 edges. Below that, the port follows the C, so small files keep their differences (Phase 3.5).
- **The scan stays on one file system by default.** This is an exception: upstream crosses mount points. `/proc/kcore`, `/sys`, `/run` and Ubuntu's snap images would swamp the sizes the picture is built on. `--cross-mounts` gives the upstream behaviour (Phase 3.6).

Still open:

- **The metanode.** The C draws a full circle at the core radius and a stem from it to the root. The port draws neither. Port them, or record an exception.
