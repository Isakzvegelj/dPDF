# Requirements and Implementation Matrix

Current published preview: **v0.1.54**, source
`e06b05b5f1e91e9e9e99b97967842bad4996bc67`, per
[delivery and validation record](RELEASE-STATUS.md). That record reports hosted
Linux/Windows checks, Windows MSI/portable qualification, Fedora 44/45 installed
qualification and native Wayland smoke. These are recorded results, not fresh
network verification or qualification of this working branch. The source audit
on 2026-11-13 used `268b234e4336789922a6b15dd1236963e131d707`; see
[current-state audit](planning/CURRENT-STATE-2026-11-13.md).

Earlier [v0.1.49 package evidence](validation/fedora-copr-v0.1.49.md) and
[reader desktop evidence](validation/reader-desktop-preview.md) retain their
recorded versions, platforms and scope. Bare check marks below denote historical
automated coverage, not a new pass at HEAD. Physical printers, manual Windows
input and owner acceptance remain open. Requirement IDs and wording are in
[PRODUCT_SPEC.md](PRODUCT_SPEC.md); remaining work maps to the
[implementation-plan coverage ledger](planning/IMPLEMENTATION-PLAN.md#requirement-coverage-ledger).

## PDF/print helper qualification

The lifecycle stack from [#10](https://github.com/w3fans/dPDF/pull/10),
[#16](https://github.com/w3fans/dPDF/pull/16) and
[#17](https://github.com/w3fans/dPDF/pull/17) is integrated on main. The November 14 qualification supplies source-bound lifecycle evidence
for page assembly R-PLAT-4/R-PAGE-1/4/5/6, overlay saves and native/quick printing
R-PRN-1/2/3/5/6. Final functional head e71a6726 passed all hosted jobs in run
43532813603 and eighteen held-helper window cases. Exact-source native Linux
replays cover staged export responsiveness, immutable print handoff, normal
shutdown, discovery cancellation, source/scratch preservation and no retry after
ambiguous submission. [Progress receipt](planning/progress/T03-print-ownership-2026-11-14.md)
retains exact hashes, failures, inherited-group policy and nested-reaping scope.

R-PRN-5/6 physical and Windows-driver gates, package/operator acceptance,
and representative office performance still require their own evidence. The
[stable-reader readiness record](planning/progress/T20-reader-readiness-2026-11-29.md)
tracks the remaining v0.2.0 checks.

## Status vocabulary

| State | Meaning |
| --- | --- |
| Not started | No implementation. |
| Prototype | Generated-fixture or diagnostic code only; not reachable as a product feature. |
| Implemented | Reachable in the app; partial or no automated coverage. |
| Automated tests passed | Implemented and covered by the release gate's automated checks. |
| Platform qualified | Automated plus real interactive/hardware checks on **both** Fedora and native Windows (Windows test machine). |
| User accepted | Owner accepted it in real use. |

Evidence columns:

- **Linux:** historical Fedora release-gate and installed-package results remain
  scoped to their linked receipts. v0.1.54 hosted Linux, Fedora 44/45 installed
  checks (34 application + nine CUPS cases per target) and native Wayland smoke
  are recorded in RELEASE-STATUS. Private-X11 suites do not qualify compositor
  interaction or physical paper output.
- **Linux CI:** public PRs retain independent hosted validation; private builds
  use controlled adapters. This development workstation uses approved public hosted PR CI for Rust
  compilation; no local Rust compilation is permitted. Skipped jobs never count as PASS; see
  [BUILD-INFRASTRUCTURE.md](BUILD-INFRASTRUCTURE.md).
- **Hosted Win:** v0.1.54 native hosted validation and MSI/portable qualification
  are recorded in RELEASE-STATUS. Earlier check marks retain their original
  service/desktop lane scope. Hosted runs do not establish manual Windows input
  or physical-printer acceptance.
- **Windows test machine:** the last full recorded native workstation pass is
  **v0.1.14** ([receipt](validation/windows-v0.1.14.md)); v0.1.16 was deferred.
  Current manual Windows qualification needs an exact-source receipt from the
  controlled native harness; hosted evidence cannot substitute for it.
- **User:** no row is owner-accepted yet. Real-user acceptance remains pending.

## Platform and UI

| ID | Milestone | Status | Main files | Automated tests | Linux | Hosted Win | Windows test machine | User | Remaining / blocker |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| R-PLAT-1 native Fedora + Windows | all | Automated tests passed | `build`, `build.ps1`, `Cargo.toml` | gate build, fmt, Clippy (default + Windows print feature) | ✓ | ✓ MSVC | ✓ v0.1.14 | – | Windows test machine retest of current tag |
| R-PLAT-2 Rust + Slint | all | Implemented | `ui/*.slint`, `src/app.rs` | — | ✓ | ✓ | ✓ | – | — |
| R-PLAT-3 PDFium pinned | all | Candidate 8125 qualification pending | `src/pdf.rs` | `check-engine-paths.py` | ✓ | ✓ | ✓ v0.1.14 | – | Candidate 8125 / binding 0.9.5; previous check marks retain historical scope. [Candidate receipt](planning/progress/T19-engine-8125-2026-11-14.md); c89d8f86 hosted Linux/Windows and generated paired comparisons passed; NASM source-bundle exclusion follow-up requires new hosted gates. Fedora source-build/package and experienced review pending (T19) |
| R-PLAT-4 qpdf assembly | v0.4.0 | Automated tests passed | `src/assembly.rs` | `check-pages.py`; qpdf 11 job-syntax unit test | ✓ (12.3.2 gate; 11.9 Linux CI) | ✓ (12.4.2) | ✓ v0.1.14 | – | Current Windows packaging stages the pinned qpdf helper and its notices; native current-tag acceptance is pending. qpdf 11 support was broken (job JSON `rotate` list) until the PR-CI fix; mixed rotation angles in one export need qpdf 12 |
| R-PLAT-5 Rust image cleanup | v0.4.0 | Automated tests passed | `src/imaging.rs`, `src/mark_studio.rs` | `check-marks.py`, studio smoke; see R-SIG-3 | ✓ historical | ✓ historical | ✓ v0.1.14 | – | Real scanner/phone-image and native clipboard acceptance (T10) |
| R-PLAT-6 native integrations | v0.2.0 | Implemented | `src/platform.rs`, `packaging/` | registration checks | ✓ user-level launcher | ✓ registration (15 checks) | – | – | v0.1.54 installer qualification recorded; manual default-app UX remains |
| R-PLAT-7 packaging | v0.2.0 | Implemented | `scripts/stage-linux.sh`, `packaging/windows/*.ps1`, `packaging/windows/dpdf.wxs`, `.github/workflows/windows-installer.yml` | `check-windows-stage.py`, `check-desktop.py`, `test-msi.ps1` (install/run/uninstall) | ✓ source-built F44/F45 RPMs and [isolated Fedora 45 preview upgrade](planning/progress/T19-fedora-rpm-upgrade-2026-11-29.md) | v0.1.54 MSI + portable ZIP qualification recorded in RELEASE-STATUS | – | – | Code signing, exact-candidate upgrade and manual Windows/user install acceptance. [v0.1.54 delivery evidence](RELEASE-STATUS.md) |
| R-UI-1 layout | v0.2.0 | Implemented | `ui/workspace.slint` | `--smoke-ui` | ✓ | ✓ | ✓ v0.1.14 | – | Retain R-UI-4 status coverage; native visual acceptance remains |
| R-UI-2 toolbar | v0.2.0 | Implemented | `ui/workspace.slint` | `--smoke-ui` | ✓ | ✓ | – | – | Single reader toolbar at every width. View holds page layout, rotation and fit options. The tools menu holds remarks visibility, active revision and editing tools. The shared revision selector dates to PR #4 (c0833c2); T04 implementation/generated checks complete ([exit receipt](planning/progress/T04-exit-2026-11-13.md)); real Wayland/Windows visual/input acceptance remains T06; empty-Review history crossover fixed in PR #9 (a80603e), full public CI and focused X11 replay passed ([receipt](planning/progress/T04-history-2026-11-13.md)); focused-text history crossover fixed in PR #12 (a50144c), full CI and native X11 replay passed ([receipt](planning/progress/T04-focused-text-history-2026-11-13.md)); long-label/empty/loading toolbar states exercised at three scales in both themes, broader native acceptance still pending; signatures under "Marks…" |
| R-UI-3 sidebar | v0.2.0 | Automated tests passed | `src/app.rs` | thumbnails, bookmarks, remarks list in smoke | ✓ | ✓ | – | – | Library is a separate window |
| R-UI-4 status bar | v0.2.0 | Automated tests passed | `ui/workspace.slint` (`status-detail`), `src/app.rs` | smoke asserts page/total, view mode and zoom; review UI suite asserts hidden remarks and active revision | ✓ installed Fedora UI | interactive Windows status-bar acceptance pending | – | – | Reserve status-message space when a long review revision is active. Owner visual acceptance and native Windows qualification remain pending |
| R-UI-5 themes | v0.2.0 | Automated tests passed | `ui/*.slint`, `src/about.rs` | dark smoke, About light/dark | ✓ | ✓ | ✓ v0.1.14 | – | — |
| R-UI-6 shortcuts | v0.2.0 | Implemented | `ui/workspace.slint` | partial (wheel zoom, keyboard tab switch, Undo/Redo) | ✓ partial | ✓ partial | – | – | Focused-text history isolation merged #12; native X11 Search/revision Undo/Redo at scales 1/1.5/2 and actual Ctrl+S cancel / Ctrl+Shift+S Save As passed ([receipt](planning/progress/T04-focused-text-history-2026-11-13.md)); uncommitted page/zoom values crossing Ctrl+Tab fixed in merged PR #13 (de7a53d), full CI and three-scale corrected native X11 replay passed ([receipt](planning/progress/T04-tab-input-2026-11-13.md)); broader native matrix pending |

## Reading (v0.2.0)

[Current Linux reader replay](planning/progress/T20-linux-reader-replay-2026-11-29.md)
records native Wayland input for tabs, bookmarks, thumbnails, page entry,
search, layouts, zoom and Save As, plus paired generated engine benchmarks.
The normal GNOME and Windows operator checks remain open.

| ID | Status | Main files | Automated tests | Linux | Hosted Win | Windows test machine | User | Remaining / blocker |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| R-READ-1 fast open / CLI / Open with | Automated tests passed | `src/main.rs`, `src/pdf.rs` | `check-reader.py`, `benchmark-reader.py`, registration | ✓ | ✓ | ✓ v0.1.14 | – | Long/very large document benchmarks |
| R-READ-2 drag-and-drop | Automated tests passed | `src/app.rs` | `check-file-drop.py` (X11 XDND), Windows OLE drop diag; bounded Wayland parser in vendored Winit (v0.1.51) | ✓ X11 and [native Nautilus/Weston transfer](planning/progress/T06-wayland-controls-2026-11-29.md) | ✓ [merged main hosted desktop](https://github.com/w3fans/dPDF/actions/runs/46212413078), 3 scales | – | – | Normal GNOME and real Explorer acceptance |
| R-READ-3 tabs | Automated tests passed | `src/app.rs` | `check-tabs.py`, smoke | ✓ | ✓ | ✓ v0.1.14 | – | — |
| R-READ-4 smooth scroll | Automated tests passed | `src/document.rs`, `src/cache.rs` | `check-viewport.py` | ✓ | ✓ | – | – | Subjective acceptance |
| R-READ-5 single/continuous/facing | Automated tests passed | `src/document.rs` | unit tests, smoke | ✓ | ✓ | ✓ v0.1.14 | – | — |
| R-READ-6 fit/actual/zoom/wheel | Automated tests passed | `src/app.rs`, `src/document.rs` | smoke Ctrl+wheel, editable zoom field | ✓ | ✓ | – | – | T05 bounded high-zoom detail merged. [Mixed-scale Wayland candidate](planning/progress/T06-wayland-controls-2026-11-29.md) passed both native Weston output moves. Operator mixed-DPI acceptance remains open |
| R-READ-7 thumbnails | Automated tests passed | `src/app.rs` | smoke | ✓ | ✓ | ✓ v0.1.14 | – | — |
| R-READ-8 bookmarks | Automated tests passed | `src/pdf.rs`, `src/app.rs` | smoke bookmark navigation (v0.1.43) | ✓ including private native Wayland pointer | ✓ | – | – | Owner Scenario A |
| R-READ-9 page entry | Automated tests passed | `src/app.rs`, `ui/workspace.slint` | smoke slow entry, invalid/clamped (v0.1.43) | ✓ | ✓ | – | – | v0.1.43 fixed resets while typing |
| R-READ-10 search | Automated tests passed | `src/pdf.rs` | `check-reader.py` (10,000-match cap) | ✓ | ✓ | ✓ v0.1.14 | – | HiDPI acceptance |
| R-READ-11 rotate view | Automated tests passed | `src/document.rs` | unit tests, smoke | ✓ | ✓ | ✓ v0.1.14 | – | — |
| R-READ-12 light/dark theme | Automated tests passed | `ui/*.slint`, `src/about.rs` | Same coverage as R-UI-5 | ✓ historical | ✓ historical | ✓ v0.1.14 | – | Native visual acceptance (T06); retain theme behavior |
| R-READ-13 text selection/copy | Automated tests passed | `src/pdf.rs`, `src/app.rs` | `check-reader.py`, `check-clipboard.py` (X11), native Wayland reader + independent wl-paste | ✓ X11 and GNOME's normal Xwayland clipboard bridge | ✓ [merged main hosted desktop](https://github.com/w3fans/dPDF/actions/runs/46212413078), 3 scales | – | – | [Three-scale private Mutter results](planning/progress/T06-wayland-controls-2026-11-29.md). Operator clipboard readback remains pending on Windows and GNOME. The bridge-free fixture reported Clipboard unavailable |
| Physical page units (`/UserUnit`) | Automated tests passed | `src/pdf_units.rs` | `check-physical-reader.py`, `check-page-units.py` | ✓ | ✓ | – | – | Fixed in v0.1.40; earlier docs describe it as a defect |

## Printing (v0.2.0)

| ID | Status | Main files | Automated tests | Linux | Hosted Win | Windows test machine | User | Remaining / blocker |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| R-PRN-1 native dialog | Automated tests passed | `src/native_print.rs`, `src/windows_print.rs` | `check-native-print.py` (GTK), `check-windows-print.py` | ✓ GTK, print to file | ✓ GDI, Microsoft Print to PDF | – | – | **Gate:** Windows test machine Windows 11 print qualification |
| R-PRN-2 current/range | Automated tests passed | `src/print_plan.rs`, `src/platform.rs` | unit tests; smoke invalid-range refusal (v0.1.43) | ✓ | ✓ | – | – | — |
| R-PRN-3 fit/actual physical scale | Automated tests passed | `src/print_plan.rs` | native print geometry incl. UserUnit | ✓ to file | ✓ to PDF | – | – | **Gate:** physical paper output on both platforms. [Verified ruler fixtures](planning/progress/T09-physical-print-2026-11-29.md) |
| R-PRN-4 remember printer | Native queue persistence implemented | `src/preferences.rs`, `src/native_print.rs`, `src/windows_print.rs` | preferences and native receipt tests | [Isolated two-queue CUPS replay passed](planning/progress/T08-windows-print-measurements-2026-11-29.md#remember-the-printer-used-by-the-native-dialog) | Pending native dialog qualification | – | – | Windows desktop qualification. Cancellation and file output preserve the recent printer |
| R-PRN-5 reliable on Linux + Windows | Implemented | `src/platform.rs`, `src/windows_print.rs` | `check-windows-stage.py` compares the staged reader's configured queues with Windows | partial | [Queue discovery passed](planning/progress/T08-windows-print-measurements-2026-11-29.md#refresh-the-windows-printer-list) | – | – | **v0.2.0 blocker:** real printers on both platforms |
| R-PRN-6 fast/compact jobs | Implemented on eligible Linux CUPS queues; overall qualification incomplete | `src/native_print/direct_pdf.rs`, `scripts/check-native-cups.py` | [CUPS/file regressions](validation/native-cups-preview.md), [published RPM qualification](validation/fedora-copr-v0.1.48.md) | F44/F45: 34 app + nine CUPS checks each recorded for v0.1.54 in RELEASE-STATUS; earlier v0.1.48 receipt retained | baseline measurements only | – | – | Direct PDF for all/single/contiguous pages and private vector subsets for disjoint ranges on configured PDF queues; preparation failures/advanced layouts retain renderer and confirmation. Virtual-file output remains rasterized. [T08 records hosted GDI phases](planning/progress/T08-windows-print-measurements-2026-11-29.md). Physical spool and sheet measurements remain due before the optimization decision |

## Page operations (v0.4.0)

| ID | Status | Main files | Automated tests | Linux | Hosted Win | Windows test machine | User | Remaining / blocker |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| R-PAGE-1 insert PDF/image | Automated tests passed | `src/assembly.rs`, `src/image_pages.rs` | `check-pages.py` | ✓ | ✓ | ✓ v0.1.14 | – | External-viewer check |
| R-PAGE-2 remove | Automated tests passed | `src/pages.rs` | `check-pages.py` | ✓ | ✓ | ✓ v0.1.14 | – | — |
| R-PAGE-3 drag reorder | Automated tests passed in existing CI | `src/app.rs` | smoke thumbnail drag/edge scroll | ✓ X11, initialized Mutter | ✓ | – | – | [Cold 1× Mutter diagnostic timeout](planning/progress/T06-wayland-controls-2026-11-29.md) and real pointer acceptance remain open |
| R-PAGE-4 extract | Automated tests passed | `src/assembly.rs` | `check-pages.py` (clean catalog) | ✓ | ✓ | ✓ v0.1.14 | – | — |
| R-PAGE-5 merge | Automated tests cover page content and editable PDF form fields | `src/assembly.rs`, `src/page_compatibility.rs` | `check-pages.py`, `check-page-compatibility.py` (including PDF layer visibility) | ✓ | ✓ | ✓ v0.1.14 | – | Preserve the default visibility of compatible layered sources. Refuse conflicting layer configurations or edits that would lose a form calculation dependency. Complete native Windows Scenario B |
| R-PAGE-6 replace with PDF/scan | Exact hosted Linux/Windows and CVF replacement passed. PDF and scan replacement kept all 83 labels in the public report. Papers followed the Contents link to the replacement on page vii. | `src/assembly.rs`, `src/image_pages.rs`, `src/page_bookmarks.rs`, `src/page_compatibility.rs` | `check-pages.py` (EXIF, alpha, JPEG passthrough, UserUnit, bookmarks, internal links, labels, opening views) | ✓ | ✓ | ✓ v0.1.14 | – | Complete Scenario B on Racun7 and owner acceptance |
| R-PAGE-7 rotate pages | Automated tests passed | `src/pages.rs` | `check-pages.py` | ✓ | ✓ | ✓ v0.1.14 | – | — |
| R-PAGE-8 contract page 10 | Automated tests passed | as above | exact raw streams and pixels on pages 1–9 | ✓ | ✓ | ✓ v0.1.14 | – | **Gate:** Scenario B in external viewers |

## Signatures and stamps (v0.4.0)

| ID | Status | Main files | Automated tests | Linux | Hosted Win | Windows test machine | User | Remaining / blocker |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| R-SIG-1 import file/clipboard | Automated tests passed | `src/mark_studio.rs` | `check-marks.py`, `check-clipboard.py --marks` | ✓ X11 and [private Mutter bridge](planning/progress/T06-wayland-controls-2026-11-29.md) | ✓ | ✓ v0.1.14 (file) | – | Dedicated Windows and Fedora manual clipboard checks. Camera import remains later |
| R-SIG-2 library + metadata | Automated and generated native checks passed | `src/marks.rs`, `src/storage.rs`, `src/mark_studio.rs` | `check-marks.py`, asset lock and studio selection checks | ✓ [Fedora Wayland chooser replay](planning/progress/T10-native-combined-marks-2026-11-29.md) | ✓ | ✓ v0.1.14 | – | Current packaged Windows library selection |
| R-SIG-3 cleanup studio | Automated tests passed | `src/mark_studio.rs`, `src/imaging.rs` | studio smoke (crop drag, deskew, save) | ✓ | ✓ | ✓ v0.1.14 | – | Real phone/scanner images |
| R-SIG-4 sizing mm/aspect/opacity/default | Automated tests passed | `src/placement_ui.rs`, `src/marks.rs` | smoke placement, Undo/Redo | ✓ [55 mm signature and 40 mm stamp measured in the PDF](planning/progress/T10-native-combined-marks-2026-11-29.md) | ✓ | – | – | Printed-ruler check |
| R-SIG-5 physical size, not pixels | Automated tests passed | `src/overlay.rs`, `src/pdf_units.rs` | `check-overlays.py` (192 cases incl. UserUnit 1/2/0.5) | ✓ | ✓ | – | – | — |
| R-SIG-6 preview + simple overlay export | Automated and generated native checks passed | `src/overlay.rs`, `src/app/ui_smoke.rs` | `check-overlays.py` (including PDF layer visibility), smoke export | ✓ [combined Fedora overlay](planning/progress/T10-native-combined-marks-2026-11-29.md) | ✓ | ✓ v0.1.14 | – | **Gate:** packaged Windows and operator Scenario C |
| R-SIG-7 works in common viewers | External-viewer evidence for generated combined marks | `src/overlay.rs`, `src/page_compatibility.rs` | qpdf masks, Poppler rendered pixels and visual-mark navigation in `check-pages.py` | ✓ [Papers 51.1 and Firefox 161.0 PDF printing](planning/progress/T10-native-combined-marks-2026-11-29.md#pdf-printing-in-firefox-and-papers) | – | – | – | Windows external-viewer qualification |

## Secure Signature Block (v0.6.0)

Production baking is **disabled**. No row below may be read as production-ready.

| ID | Status | Main files | Automated tests | Linux | Hosted Win | Windows test machine | User | Remaining / blocker |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| R-SSB-1 modes | Simple overlay: Automated tests passed. Secure baked region: **Prototype**. Digital seal: Not started | `src/overlay.rs`, `src/block_probe.rs` | `--probe-block` generated cases | ✓ prototype | ✓ prototype | – | – | [T12 contract draft](planning/SECURE-REGION-CONTRACT.md) awaiting technical review; production worker/UI after approved preflight proof |
| R-SSB-2 true content removal | **Prototype** | `src/block_probe.rs`, `scripts/probe-combined-block.py` | `check-block-rust.py`: live label/line/date and assets removed; outside pixels unchanged (PDFium and Poppler) | ✓ generated only | ✓ generated only | – | – | Arbitrary real contracts unqualified |
| R-SSB-3 outside/other pages untouched | **Prototype** | as above | exact untouched-page streams/pixels, 32 geometry cases and generated refusals for shared images, print alternates and retained Type 3 glyphs | ✓ | ✓ | – | – | — |
| R-SSB-4 region UI, margin, anchors | Not started | — | — | – | – | – | – | Design after the preflight is complete |
| R-SSB-5 print-quality bake | **Prototype** | `src/block_probe.rs` | Current Rust probe: 400 DPI (`BLOCK_DPI`); historical Python prototype: 350 DPI | ✓ | – | – | – | — |
| R-SSB-6 templates | Not started | — | — | – | – | – | – | — |
| R-SSB-7 conservative refusal | **Prototype** | `src/block_probe.rs` | 14 generated refusal identities (catalog, page tree, resources, stream sharing, aliases) before mutation | ✓ | ✓ | – | – | Graph preflight not a general proof; clips/masks/marked content unqualified |
| R-SSB-8 bake warnings | Not started | — | — | – | – | – | – | Signature-invalidation warnings exist for other edits (see R-INT-4) |
| R-SEAL-1, R-SEAL-2 digital seal | Not started | — | — | – | – | – | – | Separate interface; no legal claims |

## Remarks and revisions (v0.6.0)

| ID | Status | Main files | Automated tests | Linux | Hosted Win | Windows test machine | User | Remaining / blocker |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| R-REM-1 note/highlight/underline | Automated tests passed | `src/review.rs`, `src/app.rs` | `check-review.py`, `check-review-ui.py` (incl. remark Undo/Redo) | ✓ X11 + Wayland diag | ✓ | ✓ v0.1.14 (backend) | – | Optional callouts deferred (T22). Remark Undo/Redo (separate history, Review-panel focus rule) added after v0.1.44 |
| R-REM-2 global on/off | Automated tests passed | `src/review.rs`, `src/app.rs` | `check-review-ui.py`, including loaded review thumbnail refresh | ✓ [native GTK review print-to-file](planning/progress/T11-review-interop-2026-11-29.md#verified-native-review-printing) | ✓ | – | – | Native Windows review printing and owner Scenario E |
| R-REM-3 revision sets + filters | Automated tests passed | `src/review.rs` | `check-review.py` | ✓ | ✓ | ✓ v0.1.14 | – | — |
| R-REM-4 annotations + metadata | Automated tests passed | `src/review.rs`, `src/page_compatibility.rs` | native annotations, grouped markup preview and appearance preservation, annotation stacking, catalog metadata, foreign/thread preservation, deleted-note identity and same-workspace assembly refusal | ✓ | ✓ | – | – | [Generated Fedora viewer and review identity checks](planning/progress/T11-review-interop-2026-11-29.md#review-identity-across-page-edits) passed. Full Scenario E and Windows remain open |
| R-REM-5 export variants | Automated and generated native checks passed | `src/review.rs` | clean/current/mixed exports and edits during export | ✓ [mixed-draft clean export and live edits during export](planning/progress/T11-review-interop-2026-11-29.md#native-clean-export-from-a-mixed-draft) | ✓ | – | – | Windows desktop export validation. Flatten-remarks copy is a future option |
| R-REM-6 independence | Automated tests passed | `src/review.rs`, `src/overlay.rs` | independent marks + remarks in review UI suite | ✓ | ✓ | – | – | Re-check once baking exists |

## Sharing, performance, integrity

| ID | Status | Main files | Automated tests | Linux | Hosted Win | Windows test machine | User | Remaining / blocker |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| R-SHR-1 email with attachment | Not started | — | — | – | – | – | – | Deliberately deferred: no reliable cross-platform attach |
| R-SHR-2 reveal / copy path | Automated tests passed | `src/app.rs`, `src/platform.rs` | smoke share panel, unsaved refusal | ✓ | ✓ | – | – | — |
| R-PERF-1, R-PERF-2 launch, zoom, scroll | Automated tests passed | `src/pdf.rs`, `src/cache.rs`, `src/document.rs` | `benchmark-reader.py`, viewport virtualisation | ✓ | – | – | – | Representative office-PDF and long-document benchmarks |
| R-PERF-3 bounded memory | Automated tests passed | `src/cache.rs` | `benchmark-buffers.py` (shared reader) | ✓ | – | – | – | — |
| R-PERF-4 preserve untouched pages | Automated tests passed for assembly/overlay; secure baking is prototype | `src/assembly.rs`, `src/overlay.rs`, `src/block_probe.rs` | exact untouched streams/pixels; see R-INT-1 and R-SSB-3 | ✓ historical | ✓ historical | ✓ v0.1.14 assembly | – | Retain assembly fidelity (T07); production baking proof remains T13/T14 |
| R-INT-1 preserve untouched pages | Automated tests passed | `src/assembly.rs` | exact streams/pixels | ✓ | ✓ | ✓ v0.1.14 | – | — |
| R-INT-2 atomic, source never damaged | Hosted checks and native Fedora Save As replay passed | `src/storage.rs`, `src/pdf.rs` | `check-aliases.py` (hard links, symlinks, UNC), failed-save smoke, unwritable Save As (v0.1.43), `save_copy_rejects_the_source_path_and_its_hard_link`, [reproduction and replay](planning/progress/T20-signed-safe-save-2026-11-29.md) | ✓ private Wayland | ✓ | ✓ v0.1.14 | – | Current Windows operator replay pending |
| R-INT-3 recovery | Automated tests passed | `src/recovery.rs`, `src/snapshot.rs`, `src/app.rs` (Privacy panel) | `check-recovery.py` (incl. disable/keep and delete-all while off and on); recovery unit tests | ✓ (+ Linux CI) | ✓ | ✓ v0.1.14 (adapted) | – | User-facing disable/delete-all controls added after v0.1.43: native Windows desktop-lane result and owner check of the Privacy panel pending. Drafts remain unencrypted local files by design |
| R-INT-4 warnings | Implemented | `src/app.rs`, `src/overlay.rs` | — | ✓ | – | – | – | Dialogs for review/assembly/mark exports on signed PDFs; flatten warnings wait for SSB |
| R-INT-5 view-only / exact Save As | Automated tests passed | `src/pdf.rs` | unit test; byte-identical Save As smoke (v0.1.43); encrypted Save As | ✓ | ✓ | – | – | — |
| Password-protected PDFs | Automated tests passed | `src/encrypted.rs` | `check-passwords.py` (AES-256/128, retry, queue) | ✓ | ✓ | ✓ v0.1.10 (adapted) | – | Native password entry by hand on Windows |

Protected **secondary** PDFs in page assembly remain a T07 gap, separate from
opening protected documents above. The [28 November exact-main baseline](planning/progress/T07-protected-inputs-2026-11-28.md)
reproduces insert/replace/merge rejection with unchanged inputs and destination;
unlocked controls pass. A password-continuation candidate and generated GUI
lifecycle suite are now implemented; native/runtime/platform qualification is pending. A [retained-link/attachment guard candidate](planning/progress/T07-compatibility-guard-2026-11-28.md)
addresses reproduced metadata losses, including XFA streams and colliding named
destinations. Poppler on approved main verified pixels and extracted text on all
nine untouched contract pages. Native qualification of the candidate and broader
compatibility remain pending. This does not extend the existing R-PAGE or password acceptance.


Portable-helper coverage preparation (14 November): R-PLAT-7's staging check now
accepts the pinned qpdf input and exercises complete bundled-helper discovery,
Unicode paths and failed-helper source/destination preservation. The candidate
requires exact-source native hosted execution; see
[the T19 receipt](planning/progress/T19-portable-qpdf-2026-11-14.md). This changes
no installer, native operator or milestone qualification mark above.

MSI retention preparation (14 November): the artifact-only source 847d1c58 run
passed fresh generated install/probe/registration/uninstall and sentinel checks;
this qualifies that source/profile only. Valid generated mark-library seeding,
exact installed-binary comparison and CLI reload through uninstall are a separate
candidate; see [the receipt](planning/progress/T19-msi-mark-retention-2026-11-14.md).
Native execution of the new check, older-package upgrade, recovery/GUI reopening,
explicit default-app starting states and owner acceptance remain separate gates.

## Milestone summary

| Milestone | State | Open gates |
| --- | --- | --- |
| v0.2.0 | Reader features implemented; v0.1.54 Fedora/hosted evidence recorded; status bar covered | Physical printer output on Fedora and Windows (#3); Windows test machine Windows 11 desktop and print qualification (#4); Wayland/Explorer drops; manual installer/default-app acceptance (v0.1.54 Windows/Fedora automated package qualification recorded); long-document performance; Scenario A recorded on both platforms (#5); owner acceptance |
| v0.4.0 | Page operations and simple-overlay signatures implemented and tested; qpdf 11 compatibility restored | Scenarios B/C in external viewers; real scans and printed-ruler size check (#7); Windows test machine retest |
| v0.6.0 | Remarks/revisions implemented and tested, including remark Undo/Redo; Secure Signature Block is a prototype only | Production preflight/worker; region UI, margins, anchors, templates; warnings; Scenario D in independent editors (#8); digital seal design |

## Release tooling evidence (2026-11-13)

[T01 public adapter checks](planning/progress/T01-public-release-tests-2026-11-13.md)
now run without private files: nine unit tests pass; local installed-controller
integration passes seven cases with two deliberate unit-only skips. All public CI
jobs passed and [PR #5](https://github.com/w3fans/dPDF/pull/5) merged to main
`1cf522aeccc1794e5cbad4af42a7a02fd1b05c75`. T01 is complete under its explicit
exit criteria; authority-side integration retains a separate PENDING status. This tooling receipt does not promote
any application requirement or transfer historical platform qualification.


Dated T19 evidence supplement (14 November): the independent unmerged engine
candidate and complete scoped advisory lookup are recorded in
[the receipt](planning/progress/T19-engine-8125-advisory-refresh-2026-11-14.md).
It also links the verified vendored Winit provenance correction. These records do
not change main's runtime pins, row qualification marks, manual platform/package
acceptance or experienced review gates. Native minimum-compiler source checks merged in [PR #19](https://github.com/w3fans/dPDF/pull/19)
after final source 87e12390 passed all jobs in run 43548625649; actual Rust 1.92.0
and explicit GNU/MSVC targets were verified. This qualifies source compatibility,
not a release binary or runtime/operator acceptance on the minimum compiler.


The [Windows registration cleanup diagnostic](planning/progress/T19-registration-cleanup-diagnostics-2026-11-14.md)
retains an exact-source native failure and adds bounded, value-redacted snapshot
evidence. The cause remains unknown; existing strict restoration/default checks
and production registration behavior are unchanged. New-source native gates
remain pending, and no broader installed/default/operator acceptance is inferred.


The [recovery-lock handoff fix](planning/progress/T03-recovery-lock-handoff-2026-11-14.md)
retains a native failure and deterministic inherited-descriptor reproduction.
An explicit owning lock guard releases after store cleanup, with a checkpoint/
exclusion regression. Exact-source native CI remains pending; no broader
recovery/lifecycle completion or unrelated-failure diagnosis is claimed.
