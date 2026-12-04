# C reference

The numbers the Rust layout is checked against, produced by upstream fsv itself.

`harness.c` includes upstream `geometry.c` unchanged, so its private functions and variables are visible. `camera.c`'s own constants and the functions the first views need (`field_distance`, `camera_init`, `mapv_look_at`, `treev_look_at` and their helpers) are cut out by `extract.awk`, also unchanged. `morph()` is stubbed to land at once, so a camera pan records where it comes to rest. Stand-ins replace the window, the GUI and OpenGL. The OpenGL ones (`gl_record.c`) keep the model-view matrix as OpenGL would and record every primitive the C draws, in world coordinates. Nothing in the harness computes geometry itself.

`upstream/` holds the pinned files from mcuelenaere/fsv `4ef9040` (see `upstream/SOURCE`). The build checks them against `upstream/SHA256SUMS`. Do not edit them.

## Use

```
sudo apt install build-essential pkg-config libglib2.0-dev libgl-dev
make check      # rebuild, run, and compare with expected.txt
make expected   # regenerate expected.txt
```

`cargo test` does not need any of this. It reads `fixtures.txt` and `expected.txt` from the repository.

Regenerating `expected.txt` is a deliberate act. It goes in its own commit, with the reason: a new fixture, a new record, or a new upstream pin. A Rust change never regenerates it.

## Fixtures

`fixtures.txt` is shared by the harness and the Rust tests (`src/reference.rs`), so both build the same trees. One leading space per level. `dir NAME open|closed|half [OWN_SIZE]` and `file NAME SIZE`. `half` is open with deployment 0.5, as in the middle of the open animation. Children are listed in fsv's order.

| Fixture | What it exercises |
|---|---|
| `small` | The original three directories and five files: one open, one closed |
| `home` | 8 closed directories and 24 files on one platform |
| `deep` | A chain of five open directories, each with its own size of 4096 |
| `wide` | 30 open directories of 20 files: the core radius grows from 8192 to 10240 |
| `half` | One directory opening, one open, one closed |

## Records

One per line in `expected.txt`, between `fixture NAME` and `end`. Lengths are in original units, angles in degrees. Paths are fixture paths such as `root/docs/notes`; `(meta)` is fsv's metanode above the root.

| Record | Values |
|---|---|
| `mapv PATH` | `c0.x c0.y c1.x c1.y height` |
| `mapv_label PATH` | position `x y z` and box `w d` as passed to `text_draw_straight`, then the position in world `x y z` |
| `mapv_camera` | `fov distance near far theta phi target.x target.y target.z` after `camera_init( FSV_MAPV, TRUE )` |
| `treev_camera` | `fov distance near far theta phi target.r target.theta target.z` after `camera_init( FSV_TREEV, TRUE )` |
| `mapv_view`, `treev_view` | the same fields once the first `camera_look_at( root )` has come to rest: the view fsv settles on after loading |
| `treev_core` | `treev_core_radius` |
| `treev_platform PATH` | `r0 theta_absolute theta depth arc_width height subtree_arc_width deployment` |
| `treev_leaf PATH` | `distance theta height`: the leaf on its parent's platform |
| `treev_top PATH` | the four top corners in world `x y`, then `z`. Corner 0 is left/front, corner 1 right/front, so 0 to 1 is the leaf's +x |
| `treev_wire PATH` | `index primitive r_min r_max theta_min theta_max` for each piece of the directory's branch list |
| `treev_label_leaf PATH` | `r theta z w d` as passed to `text_draw_straight_rotated`, then world `x y z` |
| `treev_label_platform PATH` | `r theta z dr dtheta` as passed to `text_draw_curved`, then world `x y z` |

The order follows fsv's: `geometry_init`, then `camera_init`, then the first draw. TreeV platform depth is the one `treev_build_dir` writes during that draw.
