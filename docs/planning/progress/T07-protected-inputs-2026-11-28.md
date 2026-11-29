# T07 protected secondary inputs — work started 28 November 2026

Status: IN_PROGRESS. Base is approved main `a01be80e8e820ba864f69171a4999f1ae871b602`, tree `bd3fb96e99447789fb07960bdbac8d7e826f6d8e`. It includes the merged T03 lifecycle stack and T05 renderer. A separate persistent worktree preserves the original dirty source checkout. No release, version, tag or production-baking change.

## Baseline evidence

The [exact main runtime identity](T07-main-runtime-identity-2026-11-28.json) verifies hosted Linux run 44461347785, artifact 14500364004: source/tree, ZIP, executable and native-library hashes, all 38 automated native checks, Rust 1.92 source compatibility, canonical notice inventory and all 648 notice references. Its scope does not include Windows operator, physical printer or owner acceptance.

`scripts/reproduce-protected-sources.py` exercised generated AES-256 secondary inputs against that executable. [Results](T07-secondary-preparation-baseline-2026-11-28.json) reproduce the preparation requirement for replace, insert and merge: each rejects locked secondary bytes with a password error while preserving all sources and an existing destination. The same operations succeed with an explicitly unlocked snapshot, with 10/11/11 output pages and qpdf validation. Passwords use a private, deleted fixture-encryption job or stdin; none appear in command arguments or retained reports.

This is a CLI/backend reproduction, not a GUI password-prompt test and not a passing T07 feature check. Source inspection confirms `page_jobs::Work::run` currently queues additional PDF bytes directly into assembly. Its completion protocol handles image preparation/publication but has no protected-input prompt/continuation. The current README correctly identifies the separate-open/extract workaround. The original fixture setup used the wrong qpdf JSON encryption key; it was corrected to the existing corpus's `256bit` schema before the recorded reproduction. No application defect is inferred from that setup error.

## Next implementation substep

Add a per-operation protected-input continuation while retaining the existing owned helper worker and publication claim:

- Read each selected secondary once; retain immutable bytes across prompts and retries, so a later source-path change cannot substitute content. The active primary continues to use its opened snapshot.
- Probe password requirements in a bounded helper. qpdf's `--requires-password` distinguishes required, unencrypted and correctly supplied/empty-password cases; supplied secrets travel through `--password-file=-` stdin. Reuse the existing single-line UTF-8 password validation and cancellable decryption.
- Return only bytes and an operation/input identity to the document owner. Retain the helper ticket/lease while awaiting user input; no live engine handles cross threads. Wrong-password retry keeps the same snapshot. Cancel, owner-tab close or shutdown cancels the whole operation and discards preparation/staging.
- Generalize the existing masked prompt queue with an explicit target type for opened documents versus page-operation inputs. Replies must match operation generation and input identity. A concurrent document-open prompt must not redirect a page-input password, reset an entry in progress or close the wrong tab.
- Bound retained additional snapshots and unlocked output, document the proposed aggregate budget and preserve the existing mixed-input workflow. Keep one decoded image at a time. Do not impose a smaller source-count limit that silently breaks the existing 55-input case.
- Preserve existing destinations until all inputs are authenticated/prepared and final publication is claimed. Explain that the edited result is unencrypted while originals remain unchanged. Secrets remain operation memory only.

Required focused behavior: multiple protected inputs; Unicode/spaced/empty-password cases; wrong retry; cancel first/later input; close/shutdown/stale reply; source alias mutation during a prompt; no plaintext credential in logs/argv/settings/recovery; unchanged source/destination on failure. Run existing page, password, alias and owned-helper corpora on the final source. Native compilation remains on approved hosted/remote-build paths, never this source workstation.

## Remaining T07 scope

After prompt/continuation behavior, qualify or explicitly refuse metadata cases for replace/insert/merge/extract/reorder: named destinations/links, nested bookmarks, annotations, page labels, forms and attachments. Keep existing EXIF/PNG/large-invalid-image and mixed-unit coverage, and verify raw streams/render for untouched pages 1–9 after page-10 replacement. General destination-tree repair and Scenario B acceptance are not established by this baseline. T07 is not complete.

## Parallel Windows qualification

The owner requested all Windows tests on the existing qualification machine. A new exact-main request was staged on 28 November, preserving previous queue history. It covers service/debug/minimum-compiler checks, a dedicated desktop at three scales, accepted-artifact MSI/portable and file-only printing; physical/owner acceptance remains separately observed. The initial network route failed before authentication, so staging is not delivery, readback, dispatch or acceptance. Do not transfer hosted results to that machine or test unmerged task code there.

## Implementation candidate (unqualified)

The first continuation increment is implemented on the isolated task branch.
`page_jobs` retains the existing helper ticket while a masked prompt is pending,
identifies replies by owner/generation/input, and resumes the same immutable
snapshot. Wrong passwords prompt again; Escape cancels the whole operation.
Owner close and shutdown release waiting snapshots/tickets through existing
cancellation. A typed UI target separates document-open and page-input prompts,
retains in-progress text when another prompt arrives, and removes stale page
prompts on completion/close. The dialog and page-operation panel explain that
edited output is unencrypted. Empty-password encrypted inputs are decrypted
automatically; password text is never passed to helper argv or diagnostic output.

Additional retained PDF snapshots have a 256-MiB per-operation byte budget,
excluding the already-shared primary snapshot. Input length is checked before
allocation, and decryption stdout is bounded by the remaining budget after
ciphertext plus earlier snapshots. There is no new source-count cap. Existing
64-MiB image-input/pixel admission and one-image handoff remain; these byte limits
are not a whole-process RSS measurement. CLI remains noninteractive.

`scripts/check-protected-pages.py` adds generated native-window cases for
replace/insert/merge, AES-256/AES-128, Unicode/spaced/empty passwords, multiple
protected inputs, retry, cancel first/later, close, shutdown, stale replies,
concurrent document-open prompts, source mutation while prompting and sparse
over-budget refusal. It checks raw page streams, qpdf validity/unencrypted output,
source/destination preservation and absence of fixture credentials in diagnostics
and persisted data. It is wired into Linux private-display and Windows desktop
lanes, not Windows service sessions. New helper unit cases cover probe status
interpretation and bounded decrypted output.

Local source format, diff, Python syntax and existing CI script contracts pass
(25 tests, 4 platform skips). Native compile/Clippy/unit/runtime checks and
experienced lifecycle review are still PENDING. No feature PASS, metadata
compatibility acceptance, Windows delivery or task completion is claimed.

## Metadata baseline (exact approved main)

`scripts/reproduce-page-metadata.py` now retains 30 generated combinations of
named/direct links, text annotations, page labels, a simple form and a catalog
attachment across replace/insert/merge/extract/reorder. The [recorded baseline](T07-page-metadata-baseline-2026-11-28.json)
uses the same verified main executable above. Every fixture/output passes qpdf
structural checking and every source hash is unchanged. Five outputs nevertheless
have a retained link whose target cannot resolve to an output page: named-link
replace/merge/extract and direct-link replace/extract. Secondary merge and primary
extract also drop the generated catalog attachment. Form/annotation/label presence
in this small corpus is an observation, not semantic/viewer acceptance.

Next bounded compatibility increment: clearly refuse edits that would lose catalog
attachments or publish retained page links with unresolved/local targets outside
the output page tree. Keep bookmark repair's current scope; do not claim general
destination-tree, action-chain, form, annotation or page-label preservation.
The complete compatibility contract and Scenario B remain open.

The continuation corpus also now covers two inputs with **different** passwords
and a destination changed into a hard link of the protected input while its
prompt is open. The latter intentionally changes the generated destination before
resumption, then requires refusal with that alias's bytes unchanged. Other
cancellation cases preserve the original pre-existing destination. Both additions
remain native-runtime PENDING until the final source is tested.

## First native diagnostic failure and correction

Superseded candidate `dc54aa7df43424619aa47e6f7d0c71780983db27`, run
46197931037, passed Linux Clippy, debug/release unit tests, release build and
existing helper/password corpora. Its new `protected-pages` suite failed at
stage 0: the smoke mode waited for review-ready state without opting into the
automatic review loader used by helper diagnostics. It did not reach the new
password workflow; no feature PASS can be inferred. The run was superseded by
the combined metadata candidate and cancelled; Windows validation was incomplete.

Corrected `run_window` to opt the protected-page diagnostic into review loading
and require explicit isolated config/data directories before it can start. This
is diagnostic setup, not a password/backend workaround or relaxed assertion.
Retain the same native fixture checks and require complete validation of the
corrected source. No timeout was increased and no check removed.

## Protected-stream comparison correction

Hosted run 46200460931 built PR head `6f409b92b265c8ce5a502ef1f18a548ac598d259`
through Linux merge commit `b94b2cea0d158238bfa57249c721eace24687ddc`. The only
failed Linux native suite was `protected-pages`. Its first replacement completed
wrong-password retry and publication, then failed the fixture’s raw-stream
comparison. A qpdf control confirmed that fixture encryption compressed the
secondary page stream. Decryption with stream preservation kept those encoded
bytes and restored exact decoded content. The original assertion compared
the result to the pre-encryption stream encoding.

The corrected test compares untouched primary raw streams against the original
primary, and appended or replaced raw streams against the actual protected
input read by qpdf with its password on stdin. It also verifies the protected
fixture’s decoded streams match its plaintext source. Source and destination
identity, page counts, encryption removal, lifecycle and secret checks remain.

Artifact 15286032219 retained that run’s Linux executable. Its archive, source
tree, executable, PDFium and runtime checksums were verified before replay. On
Fedora 45 with qpdf 12.4.2 and a private Xvfb display, the corrected test passed
all 16 cases on executable SHA-256
`c68cff6fdf71156c43be64856d01446d0680aab284bbdeb7ccdb3a2f2b235a93`. The original
hosted run remains failed. The final source, including the subsequent metadata
guards, requires a new hosted run and native Windows desktop acceptance.
