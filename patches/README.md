---
this_file: patches/README.md
---

# Local GPUI source

The desktop GPUI crate uses the Zed fork at commit
`5d1f83d9f27a19bec1fb241dc33b42238af9cf8d` from
[`wingleeio/zed`](https://github.com/wingleeio/zed/tree/5d1f83d9f27a19bec1fb241dc33b42238af9cf8d).
Its Cargo path dependencies expect that checkout beside this Cap tree, under
`zed-cap/`. Apply `zed-gpui.patch` in that checkout before building. The patch
contains the 25 modified tracked files and the new
`crates/gpui_wgpu/src/surface_frame.rs` file used by the local build.

The patch is the complete local GPUI delta against that pinned commit. It is
kept here with the app source so a release can reconstruct its build input.
