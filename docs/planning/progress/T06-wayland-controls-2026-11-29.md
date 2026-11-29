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

The verified main binary was moved from a native 2× Weston output to a native
1× output with page 2 active. The title and page stayed selected. Toolbar and
sidebar pixels from the prior scale remained visible after the move settled.
The protocol trace confirms both output scales, the window leaving the
2× output, and new 1180×800 buffers replacing 2360×1600 buffers.

Softbuffer 0.4.8 recreated the Wayland buffer at the new dimensions and
retained its age. Slint uses that age to choose partial paint. The local patch
resets the age each time a Wayland buffer is resized so the new pixel layout
gets a full repaint. Hosted builds and replay of both move directions remain
pending for the patched source.

## Remaining T06 acceptance

Complete operator pointer and file-manager checks, independent clipboard
readback and mixed-DPI moves on a normal Fedora GNOME session and the dedicated
Windows test desktop.
The approved-main hosted Windows desktop run passed 46 suites, including
native OLE drop, viewport, tabs, clipboard, password handling and Microsoft
Print to PDF. Its artifact identifies a visible input desktop and the exact
approved main commit. Keep Racun7's operator evidence tied to its own build
and test receipt. [Hosted desktop run 46205628188](https://github.com/w3fans/dPDF/actions/runs/46205628188)
