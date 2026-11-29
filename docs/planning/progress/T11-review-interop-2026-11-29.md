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
The generated Firefox case covers moving and deleting a foreign FreeText
annotation. Other independent editor and annotation combinations, Windows
pointer/text input, actual review printing and owner Scenario E remain open.
Production baking independence remains a later qualification.
