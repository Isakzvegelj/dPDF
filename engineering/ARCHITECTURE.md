# Architecture boundaries

[Application architecture](../docs/ARCHITECTURE.md) describes the reader, worker, edits, recovery and platform ports. Rust and Slint own the reader. PDFium handles stay on the PDF worker and dedicated engine helpers. Paths and immutable PDF snapshots cross that boundary. qpdf edits go through the bounded helper and publish a separate output using the storage adapter. The original source remains intact.

The [executable policy](policy.json) records existing paths permitted to create child processes, use platform bindings and load native libraries. The geometry and frame cache remain independent of the UI and PDF engine. Production source cannot add shell launches or direct network sockets. Approved process adapters can add work within their existing boundary. Existing test-only shell launches remain bound to fixed counts by file. Changes to dependency manifests, native pins, vendored code or these allowances need separate protected review. The checks operate on Git blobs and supplement the behavioral suites.

Keep the existing Rust build wrappers, GitHub lanes, installer tooling and release controllers. Changes to these interfaces also require protected review.
