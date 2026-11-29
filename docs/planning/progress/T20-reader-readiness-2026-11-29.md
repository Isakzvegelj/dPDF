# Stable reader readiness — 29 November 2026

**Published preview v0.1.54 is available. v0.2.0 acceptance is open.**
The [reader walkthrough](../../TESTING.md#scenario-a--first-stable-milestone)
and [milestone gates](../../MILESTONES.md#v020--stable-fast-reader) define the
owner and platform checks.

## Builds with evidence

| Build | Verified scope |
| --- | --- |
| [Published v0.1.54](https://github.com/w3fans/dPDF/releases/tag/v0.1.54), `e06b05b5f1e91e9e9e99b97967842bad4996bc67` | Hosted Linux/Windows, Windows MSI and portable ZIP, Fedora 44/45 native packages and installed Wayland smoke. [Preview release evidence](../../RELEASE-STATUS.md) |
| Main before the Wayland redraw fix, `a01be80e8e820ba864f69171a4999f1ae871b602` | Includes the merged helper lifecycle stack and [bounded high-zoom rendering](https://github.com/w3fans/dPDF/pull/26). [Hosted Windows desktop](https://github.com/w3fans/dPDF/actions/runs/46205628188) passed 46 checks including native file drop, clipboard, reader layouts and Microsoft Print to PDF. |
| [Main after the redraw fix](https://github.com/w3fans/dPDF/pull/30), `9f00373fdbf4fa251a3cf7f488dff45083cc33a1` | The merge tree matches passing PR CI [46210530430](https://github.com/w3fans/dPDF/actions/runs/46210530430). The Linux executable and PDFium hashes match the native Weston, Nautilus and Mutter replay in the [Wayland receipt](T06-wayland-controls-2026-11-29.md). The [native Windows build](https://github.com/w3fans/dPDF/actions/runs/46212383938) passed 20 checks and its executable was verified in both [Windows test packages](https://github.com/w3fans/dPDF/actions/runs/46213040287). An independently compiled Windows executable from the same source passed [46 desktop checks](https://github.com/w3fans/dPDF/actions/runs/46212413078). |
| [Main after the URL dependency update](https://github.com/w3fans/dPDF/pull/28), `a4b15987594cecf42db9ed32b54e1e1bb741a629` | The merged tree matches [passing PR CI](https://github.com/w3fans/dPDF/actions/runs/46212479220), including Linux/Windows builds, minimum Rust and both target notice inventories. The [native Windows build](https://github.com/w3fans/dPDF/actions/runs/46214267797) executable was verified in both [Windows test packages](https://github.com/w3fans/dPDF/actions/runs/46215062575). [Hosted desktop](https://github.com/w3fans/dPDF/actions/runs/46215065005) passed 46 checks. |
| [Approved main with print diagnostics](https://github.com/w3fans/dPDF/pull/29), `6c990229c43e24dc74013c87e3e3313d596beeb1` | The merge tree matches [passing hosted CI](https://github.com/w3fans/dPDF/actions/runs/46214337647). [Hosted Windows desktop](https://github.com/w3fans/dPDF/actions/runs/46215758617) passed 46 checks and recorded both GDI jobs. The [passing native service](https://github.com/w3fans/dPDF/actions/runs/46215727403) executable was verified in both [Windows test packages](https://github.com/w3fans/dPDF/actions/runs/46216719288/artifacts/15292106995). |
| Combined reader baseline, `0d8c9d50877672609510531e0e6239034eadecac` | [Hosted Linux and Windows passed](https://github.com/w3fans/dPDF/actions/runs/46258398015). Native Fedora verified file-manager launch, MIME association in an isolated profile, multi-file drop, byte-preserving Save As, and ordered GTK Print to File output. |
| Guarded reader candidate, `5c9c531bce3c75dddd92109147e11bd1a1887f59` | [38 hosted Linux and 20 hosted Windows checks passed](https://github.com/w3fans/dPDF/actions/runs/46276104430), including minimum Rust 1.92. A native Fedora replay verified that Review Export waits for mark placement. The output contained the note and mark, all 49 untouched page streams matched, and the source stayed byte-identical. |

The preview and earlier main binaries both reproduced stale Wayland toolbar and
sidebar pixels after moving between the 1× and 2× Weston outputs. The candidate
restored repaint results to the stationary-control tolerance in both directions.
The observed reproduction and replay are recorded in the
[Wayland receipt](T06-wayland-controls-2026-11-29.md#mixed-scale-wayland-regression).

## Acceptance status

| Gate | Evidence observed | Remaining evidence |
| --- | --- | --- |
| T01–T02 portability and source records | Public adapter tests and canonical plan/requirement review landed. | Existing installed-controller and release handoff checks for the actual candidate. |
| T03–T05 helper bounds, compact controls and performance | Helper stack and tile implementation merged. [Paired ordinary-path measurements](T20-linux-reader-replay-2026-11-29.md#paired-ordinary-path-measurements) stayed within the proposed guard on six generated cases. On the combined reader baseline, headless Fedora measurements on public 83- and 585-page PDFs gave median first-page engine delivery of 95 and 28 ms. Both were within 1% of the prior paired build on the same host. | Normal desktop performance and representative working documents on the acceptance machines. |
| T06 desktop input | Native compositor input, real file-manager drop and launch, Unicode paths, and pointer-driven thumbnail reorder on Fedora. Earlier main passed hosted Windows desktop checks. | Final package association and operator input, clipboard and mixed-DPI checks. Windows Explorer acceptance remains open. [Windows test machine checklist](https://github.com/w3fans/dPDF/issues/4) |
| T08 Windows compact print | On approved main `6c99022`, hosted Microsoft Print to PDF finished all 50 pages in 17.640 s and 10,948,952 bytes and page 7 in 1.188 s and 217,030 bytes. [T08 GDI job and phase details](T08-windows-print-measurements-2026-11-29.md) | Actual spool bytes, sheet timing, driver file identity and an optimization decision under equivalent driver settings. |
| T09 physical printing | The combined reader baseline produced pages 1–3 and 7 in order, all 50 pages in order, and the expected crop and scale on the rotated fixture through GTK Print to File. Earlier Fedora CUPS receiver and Windows virtual output checks remain available. [T09 fixtures and operator cases](T09-physical-print-2026-11-29.md) | Physical page and scale checks on Fedora and Windows, including page 7 and signed-off printer receipts. [Physical-print checklist](https://github.com/w3fans/dPDF/issues/3) |
| T19 packaging | Published Windows and Fedora packages qualified. Windows test packages for main `6c99022` passed hosted packaging tests. An earlier source of the [dependency update](https://github.com/w3fans/dPDF/pull/28) passed isolated Fedora staged desktop launch. | Native package install, upgrade, default app and user-data retention for the actual candidate. Windows test machine delivery pending share authentication. |
| T20 owner walkthrough and handoff | [Earlier native Fedora replay](T20-linux-reader-replay-2026-11-29.md) covers the file picker, tabs, search, layouts, Save As, and protected and invalid input. The two source-bound reader candidates above cover the later targeted checks. | Owner walkthrough on both platforms, final package receipts and release authority approval. [Scenario A checklist](https://github.com/w3fans/dPDF/issues/5) |

For each completed operator check, record the exact source and executable hash,
OS/desktop and display scale, the test document hash, observations and the
result. Record printer model, driver, paper, job bytes and sheet timings for
physical runs. Retain report links with the release candidate and repeat checks
affected by any subsequent source change. Mark every unavailable case as
pending with its specific prerequisite.
