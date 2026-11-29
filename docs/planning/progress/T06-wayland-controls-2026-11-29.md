# T06 Wayland desktop evidence

Fedora private compositor checks used the Linux runtime from
[run 44461347785](https://github.com/w3fans/dPDF/actions/runs/44461347785),
artifact 14500364004. The source was approved main `a01be80e8e820ba864f69171a4999f1ae871b602`.
The executable SHA-256 was `8f4464294ac604f37fd530206aaae584da9872c9d7dc08d18568786b60e2353c`.
The PDFium SHA-256 was `f728930966f503652b92acc89b9374a2eeca00ce42e26dccd3e4b5c5161b2d64`.

## Results by fixture

- Headless Weston 15.0.1 passed viewport and tab assertions at 1×, 1.5× and 2×
  in the private Wayland session. The bridge-free clipboard smoke reported
  Clipboard unavailable.
- Headless Mutter 51.1 with its Xwayland bridge passed selected text and saved
  path readback, thumbnail reorder, edge scrolling and the rest of the reader
  smoke at 1×, 1.5× and 2× after the private desktop portal answered a readiness
  query. Wayland window protocol events confirmed the app's display backend.
- All three Mutter scales passed generated image clipboard import and snapshot
  retention after a subsequent clipboard update. Both source
  fixtures were unchanged.
- In separate cold Mutter sessions at 1×, the first reader smoke passed text
  and path-copy assertions and later timed out waiting for the first thumbnail
  reorder. The control with clipboard testing disabled timed out at the same
  stage. A second run in each repeated session passed.

## Native Wayland file drops

On the same verified binary, Nautilus 51.1 sent two generated PDFs through the
native Wayland data-device protocol under nested Weston 15.0.1. One filename
included Unicode, spaces, a percent sign and a hash. Hovering in dPDF and then
releasing outside the window cancelled the offer before dPDF read it. A separate
drop opened both documents, and Ctrl+Tab switched between the two titles.
Both input hashes were unchanged.

A separate generated GTK source sent a valid local list with one remote URI
appended, then with a malformed percent escape appended. dPDF refused each
whole list. A third source wrote valid paths and held its pipe open for
13.501 seconds. dPDF released the offer after 10.006 seconds. The reader
responded to an actual theme change during the transfer and opened both
documents on the next complete drop.

The two clients used native Wayland throughout. Pointer input entered the
isolated compositor through its X11 host window. These checks cover the actual
Wayland transfer and reader path in the fixture.

## Reorder investigation

The first and second application windows accepted the same size in the Wayland
configuration trace. In two debugger runs the drag used Slint's in-window path
and reached the app's drop callback. The debugger runs both passed, so they did
not capture the failing dispatch. Cold runs passed in a private session with
the portal initialized before the app opened, and in a control where the fixture
app had no session bus. Portal activation correlates with the failing setup.
The exact scheduling dependency and its relevance to normal pointer input
remain open. The cold failure stays in the evidence record.

For another isolated run, confirm the compositor socket and Xwayland access,
then query the desktop portal on the fixture D-Bus before launching the reader.

```sh
gdbus call --session --dest org.freedesktop.portal.Desktop \
  --object-path /org/freedesktop/portal/desktop --method org.freedesktop.DBus.Peer.Ping
```

Use generated pages, private data/config directories and a dedicated fixture
clipboard. Retain the run status, active display backend and all failed
milestones. Keep the cold-start control separate from the initialized-session
result.

## Mixed-scale Wayland regression

The verified main binary and the installed Fedora v0.1.54 RPM both left stale
toolbar and sidebar pixels after moving the reader between native 1× and 2×
Weston outputs. The title and page 2 stayed selected. The protocol trace
confirmed both output changes and buffer dimensions of 1180×800 and 2360×1600.

Softbuffer 0.4.8 recreated the Wayland buffer at the new dimensions and
retained its age. Slint uses that age to choose partial paint. The patch
resets the age when the size changes so the new pixel layout gets a full
repaint.

On the patched build, both native output moves passed. The table shows the
fraction of window pixels that changed after switching the theme away and
back to force a repaint. The control threshold was 0.50%. Page 2 stayed
selected and the input PDFs remained byte-identical on all three builds.

| Verified runtime | Stationary at 2× | 2× to 1× | 1× to 2× |
| --- | ---: | ---: | ---: |
| Fedora v0.1.54 (`e06b05b`) | 0.196% | 22.436% | 12.513% |
| Approved main (`a01be80`) | 0.196% | 22.418% | 12.006% |
| Patched candidate (`c7f2017`) | 0.196% | 0.176% | 0.176% |

[Hosted run 46207882387](https://github.com/w3fans/dPDF/actions/runs/46207882387)
passed 38 Linux and 20 Windows checks and the Rust 1.92 source checks on both
platforms. The Linux artifact (15289206909, merge tree
`2a1cbf2a32fd6aa958334aa1c3999dbb60ca8cd9`) provided the executable with SHA-256
`c44f1a81450840488e80b0663f2516922a5f5e12a818d2d0b62550056ed2af0f`.
That binary passed both output moves, native Nautilus hover cancellation
and two-file drop, keyboard tab switching and the initialized Mutter reader
and clipboard checks at 1×, 1.5× and 2×.

## Remaining T06 acceptance

Complete operator pointer and file-manager checks, independent clipboard
readback and mixed-DPI moves on a normal Fedora GNOME session and the dedicated
Windows test desktop.
The approved-main hosted Windows desktop run passed 46 suites, including
native OLE drop, viewport, tabs, clipboard, password handling and Microsoft
Print to PDF. Its artifact identifies a visible input desktop and the exact
approved main commit. Keep the Windows operator evidence tied to its own build
and test receipt. [Hosted desktop run 46205628188](https://github.com/w3fans/dPDF/actions/runs/46205628188)
