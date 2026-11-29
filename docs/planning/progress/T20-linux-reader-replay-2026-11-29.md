# Current Linux reader replay

The [Linux artifact from PR #32](https://github.com/w3fans/dPDF/actions/runs/46217439625/artifacts/15292263133)
matches the tree merged as `2f8d56b845c4890d25197f4c730c89bd3762677b`.
Both its executable and PDFium are byte-identical to the
[artifact from PR #33](https://github.com/w3fans/dPDF/actions/runs/46218792258/artifacts/15292543973)
for the tree merged as `577c6785ec5cd4fa03c86b4643a0611e7235c4aa`.

| Runtime file | SHA-256 |
| --- | --- |
| dPDF | `b753053fff703edc2decdf4349b00335288cb96ae1c1a1b64595f8a491e71688` |
| PDFium | `f728930966f503652b92acc89b9374a2eeca00ce42e26dccd3e4b5c5161b2d64` |

## Reader behavior

On Fedora 45, normal dPDF windows ran under private Weston 15.0.1 with a
private GTK file portal. Native Wayland keyboard and pointer messages were
observed in both sessions. These runs used generated documents.

- Launched from a PDF argument, opened a Unicode-named second file through the
  normal file picker, switched tabs and recovered the first tab's page 7.
- Entered page 50, navigated by bookmark and thumbnails, and checked single
  page, continuous scroll and the final page of a three-page facing view.
- Found the unique clause on page 7, advanced between the 100 matches for
  `payment` and displayed No matches for an absent query.
- Changed the view through a full rotation cycle, zoomed with Ctrl+wheel from
  59% to 74%, switched the theme, toggled the sidebar and maximized/restored
  a window using the compositor's decoration.
- Cancelled Save As from Ctrl+S. Used Ctrl+Shift+S to save at 100% with the
  view rotated. The new file matched the input SHA-256
  `a2452e471f6c2059fbfd3678eeee02c202b102b873e47ab7889a2cf1f0c50ea1`.
- Refused a generated damaged PDF with a visible error while the existing
  tab stayed open. An encrypted PDF displayed a masked prompt, rejected a
  wrong password and opened after retry. Save As preserved its exact bytes and
  encryption.

The remaining [Scenario A](../../TESTING.md#scenario-a--first-stable-milestone)
checks include the operator's normal GNOME setup and Windows Explorer and
The Windows test machine, physical print and display checks, further error cases, and owner
acceptance. The print-to-file evidence is in the
[physical printer checkpoint](T09-physical-print-2026-11-29.md).

## Paired ordinary-path measurements

On the same Fedora 45 machine, `scripts/compare-reader.py` interleaved ten
fresh runs per build for each generated fixture. It used the same PDFium bytes
for known earlier main `a01be80` and the current runtime above. The earlier
executable SHA-256 is
`8f4464294ac604f37fd530206aaae584da9872c9d7dc08d18568786b60e2353c`.

| Generated fixture | First page ready, previous / current (ms median) | Peak RSS, previous / current (KiB median) |
| --- | ---: | ---: |
| 50 pages | 16.32 / 16.64 | 99,118 / 98,940 |
| 300 pages | 19.47 / 19.51 | 99,232 / 99,928 |
| 1,000 pages | 28.06 / 28.38 | 102,086 / 102,540 |
| Detailed vector | 20.73 / 20.44 | 94,386 / 94,970 |
| Large image | 76.10 / 74.64 | 129,600 / 130,200 |
| Mixed geometry | 16.88 / 17.27 | 90,296 / 90,802 |

No timing or memory median exceeded the proposed 10% investigation guard.
The largest measured timing increase was 3.83% for last-page delivery in
the 1,000-page fixture. Peak RSS medians increased by at most 0.71%. All runs
verified unchanged source bytes, matching loaded geometry and bounded cache
bytes. The measurements cover headless engine delivery. Representative
office workflows, physical Windows hardware and performance in the operator's
normal desktop remain open. See the [T05 benchmark record](T05-high-zoom-2026-11-15.md).
