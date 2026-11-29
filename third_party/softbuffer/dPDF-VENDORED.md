# Softbuffer source and local patch

This copy uses the upstream 0.4.8 Cargo archive, commit
`d871852faa1137d4615b99b9ad31c3ba80f345b5`. Its SHA-256 is
`aac18da81ebbf05109ab275b157c22a653bb3c12cf884450179942f81bcbf6c3`.
The Cargo manifest, library and benchmark sources, README, upstream revision
metadata and both license files are retained.

The local patch resets the age of a Wayland shared-memory buffer when its size
changes. A resized buffer can retain bytes from a different row stride.
Reporting age zero tells an age-aware renderer to repaint that buffer fully.
The other platform backends follow the upstream archive unchanged.

Review the patch when a compatible upstream revision includes the same
invalidation. See [upstream release](https://github.com/rust-windowing/softbuffer/releases/tag/v0.4.8)
and [buffer source](https://github.com/rust-windowing/softbuffer/blob/d871852faa1137d4615b99b9ad31c3ba80f345b5/src/backends/wayland/buffer.rs).
