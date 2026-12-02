# T10 Apply stamp opacity with Enter

In the signed Fedora 45 v0.1.61 preview, changing a generated stamp's opacity to 0% and pressing Enter left the visible stamp unchanged. Clicking Apply made it transparent. The test used the normal Marks picker, real keyboard and mouse events on Fedora X11, and a generated PDF. The source stayed byte-identical.

The opacity field now uses the same apply action for Enter as the Apply button. The reader smoke test enters this field and dispatches Return, then verifies the geometry and opacity edit and their Undo/Redo history. [PR #78](https://github.com/w3fans/dPDF/pull/78) passed Linux and hosted Windows checks, including minimum-supported Rust. The tested tree matches the merged tree. A source-bound Fedora X11 replay applied the opacity on Enter, changed the visible stamp as expected, and kept the PDF byte-identical. [Hosted validation](https://github.com/w3fans/dPDF/actions/runs/46977937004)
