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
| [Main after the URL dependency update](https://github.com/w3fans/dPDF/pull/28), `a4b15987594cecf42db9ed32b54e1e1bb741a629` | The merged tree matches [passing PR CI](https://github.com/w3fans/dPDF/actions/runs/46212479220), including Linux/Windows builds, minimum Rust and both target notice inventories. [The exact main Windows build](https://github.com/w3fans/dPDF/actions/runs/46214267797) passed, and its executable was verified in both [Windows test packages](https://github.com/w3fans/dPDF/actions/runs/46215062575). |
| [Current approved main with print diagnostics](https://github.com/w3fans/dPDF/pull/29), `6c990229c43e24dc74013c87e3e3313d596beeb1` | The merge tree matches [passing hosted CI](https://github.com/w3fans/dPDF/actions/runs/46214337647). [Windows phase-timing validation](https://github.com/w3fans/dPDF/actions/runs/46215758617) is in progress. |

The preview and earlier main binaries both reproduced stale Wayland toolbar and
sidebar pixels after moving between the 1× and 2× Weston outputs. The candidate
restored repaint results to the stationary-control tolerance in both directions.
The observed reproduction and replay are recorded in the
[Wayland receipt](T06-wayland-controls-2026-11-29.md#mixed-scale-wayland-regression).

## Acceptance status

| Gate | Evidence observed | Remaining evidence |
| --- | --- | --- |
| T01–T02 portability and source records | Public adapter tests and canonical plan/requirement review landed. | Existing installed-controller and release handoff checks for the actual candidate. |
| T03–T05 helper bounds, compact controls and performance | Helper stack and tile implementation merged. Generated geometry and GUI measurements are recorded. | Representative office PDFs on acceptance machines, plus affected checks on the combined candidate. |
| T06 desktop input | Native compositor fixtures on Fedora, including real pointer-driven thumbnail reorder with source bytes preserved, and current hosted Windows desktop checks. | Operator GNOME and Windows Explorer input, clipboard and resize/mixed-DPI checks. [Windows test machine checklist](https://github.com/w3fans/dPDF/issues/4) |
| T08 Windows compact print | On approved main, hosted Microsoft Print to PDF produced all 50 pages in 17.906 s and 10,948,952 bytes, and page 7 in 1.203 s and 217,030 bytes. Those numbers cover the dialog-through-file validation interval and finished virtual output. | Native candidate submission phases, actual spool bytes, sheet timing and an optimization decision under equivalent driver settings. [Measurement change](https://github.com/w3fans/dPDF/pull/29) |
| T09 physical printing | Existing generated Fedora print-to-file and CUPS receiver cases and Windows virtual output. | Physical page and scale checks on Fedora and Windows, including page 7 and signed-off printer receipts. [Physical-print checklist](https://github.com/w3fans/dPDF/issues/3) |
| T19 packaging | Published Windows and Fedora packages qualified. Both Windows test packages for main `9f00373` passed hosted packaging tests. The merged dependency update passed [hosted validation](https://github.com/w3fans/dPDF/actions/runs/46212479220). An earlier source of the update passed isolated Fedora staged desktop launch. | Native package install, upgrade, default app and user-data retention for the actual candidate. [Dependency update](https://github.com/w3fans/dPDF/pull/28) |
| T20 owner walkthrough and handoff | Scenario A steps and generated fixture are available in TESTING. | Owner walkthrough on both platforms, exact-candidate receipts and release authority approval. [Scenario A checklist](https://github.com/w3fans/dPDF/issues/5) |

For each completed operator check, record the exact source and executable hash,
OS/desktop and display scale, the test document hash, observations and the
result. Record printer model, driver, paper, job bytes and sheet timings for
physical runs. Retain report links with the release candidate and repeat checks
affected by any subsequent source change. Mark every unavailable case as
pending with its specific prerequisite.
