# Native review annotation round trips

Generated two-page PDFs exercised two independent viewers on Fedora. Papers
51.1 changed the text of an existing dPDF note and saved the file. dPDF retained
the changed note, native highlight and underline, both revision labels, and
the selected revision and filter. Papers also added a foreign FreeText
annotation. Its contents, rectangle and appearance survived dPDF's regular
and clean copies.

Firefox 161.0 opened that dPDF copy and independently read the Papers-edited
note and FreeText, note popup and highlight on page 1. The saved copy
retained the page 2 underline. Native pointer and keyboard input added a
distinct Firefox FreeText annotation. After reopening the saved PDF, a native
pointer drag moved that annotation. A second reopen confirmed its new
page-relative position. Native selection and Delete removed it while leaving
the Papers FreeText and the dPDF remarks intact. The Firefox test used a
private X11 desktop and isolated browser profile. It obtained PDF bytes from
the built-in [PDF.js saveDocument method](https://mozilla.github.io/pdf.js/api/draft/module-pdfjsLib-PDFDocumentProxy.html#saveDocument).

The Firefox resave and all four dPDF export cases passed qpdf structural
checks. Independently decoded page-content streams matched the input
byte-for-byte. Each foreign FreeText annotation kept its contents, rectangle
and appearance stream exactly through every export. Input PDF hashes stayed
unchanged. Subsequent current and clean exports kept the moved rectangle and
appearance stream, and the deleted annotation stayed absent after re-export.

| Export case | dPDF review state | Foreign annotation state |
| --- | --- | --- |
| All | All three native remarks visible in their two revisions | Papers and Firefox FreeText preserved |
| Current | The prior revision note hidden, current revision's highlight and underline visible | Both free text annotations preserved |
| Hidden | All three native remarks and revision metadata retained, native remarks hidden | Both free text annotations preserved |
| Clean | The three native remarks and their revision metadata removed | Both free text annotations preserved |

The dPDF export runtime came from [Linux CI on the merged print-diagnostics tree](https://github.com/w3fans/dPDF/actions/runs/46214337647),
tree `7c5d5f3c2c524ac3b26e1210603df6478b730872` merged as `6c99022`.
The Linux executable SHA-256 is
`b753053fff703edc2decdf4349b00335288cb96ae1c1a1b64595f8a491e71688`.
The Papers input matches the executable bytes from the earlier URL update.
The [main review suite](../../../scripts/check-review.py) supplies generated
checks for reply and popup ownership, malformed input and source aliases.
## Verified native review printing

On the [Linux runtime from PR #33](https://github.com/w3fans/dPDF/actions/runs/46218792258/artifacts/15292543973),
normal Ctrl+P and GTK Print to File produced five two-page PDFs on a private
Wayland desktop. With two generated highlights in separate revisions, All
printed both, Current printed the QA highlight, Selected printed the
Editorial highlight, and Remarks Off printed neither. Printing the clean
copy produced the same pixels as Remarks Off. Both foreign FreeText
annotations and all pixels outside the selected highlight regions stayed
identical across outputs. qpdf validated each output and input hashes matched.

## Thumbnail refresh after loading review

On approved main `577c678`, turning Remarks Off removed visible highlights from
the page but left 348 highlight-colored pixels in its cached sidebar thumbnail.
Switching the sidebar away and back to Pages cleared them. The render worker
had prepared the clean reading snapshot and evicted its frame cache. The
sidebar still held a bitmap from the original document.

The reader now clears resident sidebar bitmaps when the active document
receives its clean review snapshot. The real-window regression waits for an
original annotated thumbnail, triggers review loading, and checks that the
refreshed thumbnail loses the embedded highlight while retaining its source
page marker.

The [original fix's hosted checks](https://github.com/w3fans/dPDF/actions/runs/46221376368)
passed on Linux and Windows. A repeat with the same generated PDF and actual
Wayland pointer input on Fedora showed no stale highlight in the sidebar
before or after toggling Remarks. The page highlight disappeared and returned
with the switch. The replay ran on the [verified Linux runtime](https://github.com/w3fans/dPDF/actions/runs/46221376368/artifacts/15294487648)
for head `5e4f87a`. The refreshed tree retains the native regression.

## Review identity across page edits

Generated copies of the same workspace exposed two failures. Combining copies
with the same remark identifier produced an unreadable review workspace.
Combining distinct identifiers from that workspace could keep both native notes
initially and erase the unregistered note on a later review export.

Exact correction `a916ef5f30a710819d7c79a044404cc4c7fbe34d` refuses assembly of
overlapping review workspaces before publishing output. Review export replaces
the annotations registered in its model and preserves pre-existing foreign or
unregistered annotations. Linux and hosted Windows passed 40 and 21 checks.
The corrected Linux executable independently re-exported the original failing
PDF with both native notes and the source bytes preserved.
[Hosted regression evidence](https://github.com/w3fans/dPDF/actions/runs/46244957729)

## Native clean export from a mixed draft

On the same exact Linux build, native Fedora Wayland controls placed a
generated stamp and created a note on a 50-page PDF. Review Undo and Redo
changed only the note. Mark Undo and Redo changed only the stamp. Each step
was checked against the application's recovery snapshot.

The native **Without dPDF remarks** export kept the 40 mm stamp and its alpha
mask. qpdf found no annotations or review catalog metadata in the copy.
Independent checks confirmed all 50 original decoded page-content streams
and their extracted text survived. The first-page pixel changes stayed within
the stamp. Both unsaved drafts and the byte-identical recovery checkpoint
remained in the original tab. The source PDF was unchanged.

## Native review edit during export

The same Linux executable started a 50-page review export from the Fedora
Wayland file chooser. A test wrapper paused the qpdf write while the normal
**Update text** action changed the live note. The first PDF carried the
earlier note. The original tab and its recovery checkpoint retained the
later text, which a second export wrote to a separate PDF. The second export
retired its saved checkpoint.

Independent qpdf checks verified both native notes, their matching review
metadata and all 50 decoded page-content streams. Poppler extracted identical
source text from both copies. The source PDF bytes were unchanged.

In a separate run, closing the unsaved tab and confirming discard cancelled
the held export. The original PDF was unchanged and there was no output,
staged PDF or checkpoint for the discarded draft.

Other independent editor and annotation combinations, Windows pointer/text
and print input, physical queues and owner Scenario E remain open. Production
baking independence remains a later qualification.
