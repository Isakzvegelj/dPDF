# T06 closing Find during a search

The Fedora reader started a real search from page 1 of a generated 18,000-page PDF. Escape closed Find before the search had finished. The only occurrence was on page 18,000, and the reader jumped to it after the panel had closed. The source bytes remained unchanged.

The toolbar toggle, Escape, and the panel's close button now cancel unfinished work. The existing worker token discards deferred requests and results already in transit. The query stays available for a new search, and completed results stay available when Find reopens. The ordinary reader diagnostic covers cancellation while the worker queue is full, a later search, and preservation of its completed results.

[PR #75](https://github.com/w3fans/dPDF/pull/75) passed Linux and hosted Windows checks, including the minimum-supported Rust toolchain. The Fedora X11 replay with real keyboard input held page 1 after Escape, navigated to page 18,000 when the retained query ran again, preserved the completed result after reopening Find and left the PDF unchanged. The merge has the tree of the tested candidate. [Hosted validation](https://github.com/w3fans/dPDF/actions/runs/46970011259)

The signed Fedora 45 v0.1.62 package opened the Find panel with Ctrl+F, F3 and Shift+F3 on the startup screen. Those shortcuts now observe the same open-document condition as the toolbar button. The tab lifecycle check exercises Ctrl+F and F3 after closing the last PDF and before reopening a document.
