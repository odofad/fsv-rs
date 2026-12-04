# fsv-rs Coding Rulebook

The standing rules for fsv-rs code. They keep the port checkable against the C, and the code easy to change.

Order of precedence: the README plan and its Exceptions, then `MAP.md`, then this file. Where the Rust and the C disagree, the C wins, except where the README lists an exception.

## 1. Tooling

- The formatting and Clippy rules start after one formatting-only commit. Until then, `cargo fmt` would change many lines that have nothing to do with the change at hand.
- That commit adds `rustfmt.toml` with `max_width = 120` and `use_small_heuristics = "Max"`, and `clippy.toml` with `too-many-lines-threshold = 100`, `allow-unwrap-in-tests = true` and `allow-expect-in-tests = true`.
- After it, run `cargo fmt` and `cargo clippy --all-targets -- -D warnings` before every commit. CI, when there is one, fails on either.
- Turn on `too_many_lines`, `unwrap_used` and `fn_params_excessive_bools` under `[lints.clippy]` in `Cargo.toml`.
- Prefer `#[expect(...)]` with a short reason over `#[allow(...)]`.
- Set `rust-version` in `Cargo.toml` to the oldest toolchain the PPA builds with. Clippy's `incompatible_msrv` checks it.
- The README lists the build dependencies (`pkg-config`, `libasound2-dev`, `libudev-dev`). A new system library goes there in the same commit.
- `Cargo.lock` is committed. The PPA builds from it.

## 2. Porting

- One Rust function per C function, where the C has one. Its doc comment names the C function and file: `/// geometry.c treev_build_dir.`
- A function that mirrors one C function keeps the C's shape, even past the size limits in §11. Split it only along the C's own boundaries.
- Constants keep the C value and say which C name they come from. A changed value is an exception and goes in the README.
- Layout code works in the original units: 256 leaf edge, 384 directory height, degrees for theta. World scale is applied once, at the edge of the renderer. Do not bake a view scale or a gap into a node.
- A behaviour that is not in `MAP.md` is not a feature. Map it first, from the C source, then port it.
- Do not invent the half of a function that upstream left empty (DiscV, the MapV third pass).
- Every difference from the C is either a bug or a line under Exceptions in the README. There is no third kind.
- Extended features (thumbnails, video frames) do not start while a picture function still disagrees with the C.

## 3. Coordinates

- The layout uses the C frame: x right, y rear, z up, theta in degrees, counterclockwise seen from above.
- The change from layout coordinates to Bevy coordinates happens in one function. Nothing else swaps axes or flips signs.
- A rotation is written once, next to that function, with the test that pins it.
- Tests check the frame, not just the numbers: a leaf at theta has its +X along the radius, and the C's right/rear corner lands right/rear on screen.
- Keep degrees and radians apart by type where they meet. A `Degrees` newtype at the layout boundary is cheaper than the next sign bug.

## 4. Structure

- `main.rs` stays short: parse arguments, scan, build the app, add the plugins.
- Logic that does not need a window lives in plain functions that tests can call: layout, picking maths, camera framing and flights, selection history, the open/close ease, colors.
- Bevy systems are thin. They read input and state, call those functions, and write the result.
- Split by subject as the code is touched, not in one large move. Likely modules: `camera.rs`, `pick.rs`, `nav.rs`, `render.rs`, `labels.rs`, `color.rs`, `panel.rs`.
- When you would write the second copy of a helper, extract it instead. Picking, tree walks by path and node-kind names each belong in one place.
- No workspace of several crates until there is a clear reason.

## 5. Naming and Style

- Follow the Rust Style Guide and the API Guidelines: `UpperCamelCase` types, `snake_case` functions and variables, `SCREAMING_SNAKE_CASE` constants.
- No `get_` prefix on getters. `as_`, `to_` and `into_` mean what the API Guidelines say.
- Prefer methods when there is a clear receiver: `node.kind.name()`, not a `match` in every file.
- No boolean parameters that are hard to read at the call site. `tv_leaf(..., true, false, ...)` becomes an enum such as `LeafShape::Full`, `LeafShape::Flat`, `LeafShape::Opened`.
- More than about six parameters means a struct.
- No string literals for kinds or modes. Use the enum and a method on it.

## 6. Errors

- Use the standard library error types. A new error crate has to earn its place.
- Prefer `?`. Avoid `unwrap()` and `expect()` outside tests and true invariants. An `expect` message states the invariant.
- Never panic on what the disk holds: unreadable directories, permission problems, odd file types, names that are not UTF-8, sizes that make no sense.
- An unreadable directory shows as an empty directory. It does not stop the scan.
- An error the user can fix (a bad root path) is shown in the panel, not only on stderr.

## 7. Testing

- A test fails when the picture would change in a way the C does not allow.
- **Golden numbers come from the C.** A small harness builds the upstream geometry functions over the fixture and prints radii, angles and heights. The Rust test locks those numbers, with the upstream commit in a comment. A Rust copy of the Rust code is not a reference.
- No tautological tests. A test that restates a constant, or repeats the implementation's own logic, proves nothing.
- Each exception in the README has a test that records the raw C value and the value the port uses.
- Each bug found on screen gets a regression test in numbers before the fix is done. A screenshot is not the test.
- Tests run without a window or a GPU.
- `cargo test` passes before every commit.

## 8. Rendering and Performance

- Share what can be shared: one unit cube, one mesh per slant pair, one material per color.
- Labels draw from one glyph atlas, not a texture per name or per letter.
- The open/close ease moves and scales existing entities. A full rebuild is for a change of tree, mode, or color scheme.
- Never block a frame on the disk. A scan after startup runs off the main thread and reports progress.
- Picking uses the shape that is drawn. A rotated leaf is tested as rotated. A platform is tested as an arc, not as its bounding box.
- The camera's limits follow the size of what it looks at, not fixed world units.

## 9. Comments and Docs

- Comments explain why: which C function, which exception, which order matters.
- No history in comments ("an earlier version…", "fixed after…"). History lives in the commit log.
- When behaviour that the README or `MAP.md` describes changes, update them in the same commit.
- The README's Exceptions list is the only place a deliberate difference from the C is written down. Code comments point to it.
- Module docs (`//!`) for any module that is not trivial: what it does, its units, and what it does not do.

## 10. Licence and Dependencies

- fsv is LGPL, version 2 or any later version. fsv-rs takes up that option and is LGPL, version 3 or later.
- The repository carries `COPYING.LESSER` (LGPL 3) and `COPYING` (GPL 3), because the LGPL 3 is written as additions to the GPL 3. `Cargo.toml` says `license = "LGPL-3.0-or-later"`.
- Every source file carries the header the existing files use: the port's copyright, the upstream copyright line `Copyright (C)1999 Daniel Richard G.` with the fsv files it derives from, and the LGPL 3 notice.
- A new dependency must have a licence that can be combined with LGPL 3. MIT, Apache-2.0, BSD, Zlib and similar are fine.
- `deny.toml` lists the licences that can be combined with LGPL 3. `cargo deny check licenses` passes before any dependency change is committed. Widening that list is a decision of its own, in its own commit.
- `THIRD-PARTY-LICENSES.md` carries the notices of every crate in `Cargo.lock`. After a dependency change, run `scripts/third-party-licences.sh` and commit the result with the change.
- Add a dependency only when it earns its place. Review its enabled features.

## 11. Size Limits

- Aim for functions under about 60 lines. Split anything over 100, or say why not (§2).
- Split files over about 800 lines.

## 12. Before Merging

- [ ] `cargo test` passes
- [ ] `cargo fmt` and `cargo clippy` are clean (after the formatting-only commit)
- [ ] New golden numbers came from the C harness
- [ ] Any new difference from the C is in the README's Exceptions, with a test
- [ ] README and `MAP.md` match the behaviour
- [ ] No new axis swaps or sign flips outside the coordinate function
- [ ] No new `unwrap` or `expect` outside tests and invariants
- [ ] A second copy of a helper was extracted instead
- [ ] Formatting, refactoring and features are in separate commits
- [ ] After a dependency change: `cargo deny check licenses` passes and `THIRD-PARTY-LICENSES.md` is regenerated

---

Sources: the README plan and Exceptions, `MAP.md`, the upstream fsv source, the Rust API Guidelines and Style Guide, and the Magvault coding rulebook and testing guidelines.
