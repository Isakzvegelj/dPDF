# T07 retained page-link / attachment guard — 28 November 2026

Status: implemented candidate, native qualification and experienced review PENDING.
This is a bounded follow-up to the protected-input continuation, not full T07 exit.

## Reproduction and intended result

The [exact-main 30-case baseline](T07-page-metadata-baseline-2026-11-28.json)
reproduces five published retained links with destinations outside the output page
tree or missing named destinations, plus secondary-merge / primary-extract loss of
a catalog attachment. All outputs pass qpdf structural checks. The focused new
`check-page-compatibility.py` correctly fails on that binary at its first missing
refusal; this is EXPECTED_BASELINE_FAILURE, not a failure of the new implementation.

The candidate refuses these seven edits before atomic publication. Sources and an
existing destination remain untouched. It retains supported paths and reports a
clear compatibility error instead of publishing an apparently successful copy.

## Scope and implementation

`page_compatibility::attachments` inventories used immutable source snapshots with
the existing cancellable qpdf metadata helper. Secondary catalog attachments and
extract operations that discard primary catalog attachments are refused. A
retained primary attachment-name inventory must match the output. The generated
corpus also checks the retained payload bytes; the implementation's inventory
comparison alone is not a general attachment-content equivalence proof.

After the existing bookmark restoration, structural and page-count checks,
`page_compatibility::validate` checks retained annotation destinations against the
actual output page inventory. It resolves direct arrays, destination dictionaries,
name trees (including indirect children), legacy catalog `/Dests`, annotation
`/A` and `/AA` actions and `/Next` action chains. Remote/URI actions are not local
page targets, but their chained local actions are checked. Unresolved or foreign
local targets and unsupported/cyclic traversal are refused. Native handles never
enter this inspection. All inspections/publication remain within existing owned
helper/cancellation and source-alias protections.

Traversal bounds: 16 reference hops, depth below 64, and one million metadata
visits, with cancellation checks during traversal. Existing metadata helper
limits remain 30 seconds / 64 MiB stdout; no resource cap is increased. The
additional per-source/output inspections add work and must pass the existing
helper/responsiveness corpora. These are logical limits, not an RSS measurement.
The guard applies to explicit CLI/GUI page-operation entry points. Rendered
overlay/print preparation retains its separate metadata semantics; this increment
does not qualify T10 overlay metadata. Existing overlay/bookmark/units/review/
password regressions must remain passing.

## Checks and limits

Pure generated graph tests cover direct/named/legacy targets, names ending in
`R`, foreign page references, chained local actions after URI actions, cycles,
attachment inventory and cancellation. Native generated checks exercise all 30
baseline combinations: seven clear refusals with existing-output/source safety,
23 supported paths with structural/page-count/link-target checks, simple
annotation/form/label observations and retained attachment payload comparison.
The suite is wired into Linux and native Windows service corpora. Actual desktop
password continuation remains a separate suite/lane.

Local format, diff and Python syntax/CI contracts pass; native checks are PENDING.
No feature/runtime/platform PASS is claimed for this increment yet.

This does not repair destination trees or prove all bookmarks, unused named
destinations, catalog open actions, action semantics, labels, widget appearances,
complex forms/XFA, annotation ownership, file-attachment annotations or external
viewer round trips. Source validity is still checked by existing helpers. Full
T07 metadata contract and Scenario B qualification remain OPEN. No release,
version, tag, production baking or the Windows test machine acceptance is implied.

The protected-input native-window corpus also includes a generated encrypted
named-link input: authenticate (including a wrong-password retry), then require
metadata refusal before publication with the pre-existing destination and all
sources unchanged. This checks the combined continuation/guard path and remains
native-runtime PENDING until the final source is qualified.

## First native source gate

Candidate `d4897f68ac409f70f7d899bda501743b2d8011f6`, run 46199673852,
Linux job 141148891130, failed Clippy with two diagnostics: constant-size
`chunks_exact(2)` should use `as_chunks::<2>()`, and the named-destination lookup
had a collapsible nested `if`. Its Rust 1.92 source check completed successfully;
no runtime suite ran and this is not feature acceptance. The correction uses
fixed-size name pairs with the same odd-remainder refusal, and a let-chain for
the lookup. No lint is suppressed, validation removed or build cap changed.
Require complete exact-source gates on the corrected candidate.

## Source catalog and XFA follow-up

On approved main `a01be80e8e820ba864f69171a4999f1ae871b602`, merging two
separately opened source files with a named link to each file’s second page
published two links to output page 2. Their expected targets were 2 and 4.
Both source hashes remained identical and `qpdf --check` returned 0. The original
guard checked that the resolved target existed, which would allow this collision.
The follow-up checks the page’s source from the assembly plan and refuses a
retained named link when its source catalog is absent. A generated collision
case now requires refusal and unchanged source and destination hashes.

A generated indirect AcroForm containing an XFA data stream lost that stream
under all five tested edits on the same main executable: replace, insert,
merge, extract and reorder. Each output passed `qpdf --check`. The follow-up
refuses XFA in the page-edit source preflight and tests all five operations
with an existing output. The ordinary AcroForm case checks the field’s name,
value, type and page. The text annotation and page label cases now compare
retained content, position and per-page label dictionaries.

The expanded independent Poppler suite passed on the verified main executable
with all nine untouched contract pages pixel- and text-identical. Page 10
rendered differently and contained no extractable text after PNG replacement.
Input hashes stayed identical. Native checks for the follow-up and interactive
external viewer acceptance remain pending. See the page assembly compatibility
table in [Architecture](../../ARCHITECTURE.md) for the supported scope.
