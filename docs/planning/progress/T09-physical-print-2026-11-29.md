# Physical printer qualification

Physical results are pending for Fedora and Windows. The generated fixtures
are available for Scenario A, the physical portion of Scenario C and the
[physical printer checklist](#operator-cases).

## Fixtures

From the source checkout, use Python and the candidate's dPDF and PDFium with
qpdf installed. Substitute their full paths for the arguments below. The fixture
generator writes into a new directory and makes no printer requests.

```sh
python3 scripts/make-print-qualification.py print-fixtures \
  --binary /path/to/dpdf --pdfium /path/to/libpdfium.so --qpdf /path/to/qpdf
```

On Windows use `dpdf.exe`, `pdfium.dll` and `qpdf.exe`. The output manifest
records runtime hashes and each fixture hash. Keep the manifest with the test
results and use the same inputs on both platforms.

After copying the fixture directory to another machine, verify the files before
printing. This command checks the fixture manifest and requires only Python.

```sh
python3 scripts/make-print-qualification.py print-fixtures --verify
```

`Reader 50 pages.pdf` matches the generated source used in the
[Windows virtual timing run](T08-windows-print-measurements-2026-11-29.md#hosted-virtual-baseline).
Each of the three marked Letter PDFs has the same 40 × 20 mm colored rectangle.
They exercise `/UserUnit` 0.5, 1 and 2. The `6c99022` Linux tree generated
these PDFs and independent qpdf inspection measured each placement matrix
within 0.02 mm of both target dimensions. Poppler render bounds fell within
0.6 mm after normalizing each raster to its declared physical page size. The
rotated fixture has an intrinsic 90° rotation and a smaller CropBox.

## Operator cases

Use the candidate's normal print dialog and an operator-selected real queue.
Record the printer, driver/version, port or connection, paper, platform build
and candidate source and executable hashes. Use the site's slow PostScript
queue where available and a dedicated test queue or window when possible.
Record the fresh job identifier, measured job bytes, submission interval,
and intervals from dialog confirmation to first and last sheet for each
submitted job. Record the observation interval and any unavailable metric.

| Case | Settings and expected result |
| --- | --- |
| A current page | In the 50-page reader fixture, select page 7 and print Current, one copy, portrait, Fit. One sheet shows page 7 and clause 7 without clipped content. |
| All and disjoint | Print All once, then range `1-3,7` in a separate job. Verify 1–50 and 1, 2, 3, 7 respectively, with one submission per action. |
| Copies and landscape | Print range `1-2`, two collated copies, with Landscape and Fit. Verify 1, 2, 1, 2 and check orientation, margins and content. |
| Ruler | Print each of the three marked PDFs with US Letter, Actual size and no extra driver scaling. Measure the colored rectangle edge to edge in both directions. Proposed paper tolerance is ±1 mm per dimension, agreed before measurement. Record 40 mm width and 20 mm height against the measured values, ruler graduation and orientation. |
| Fit and crop | Print the rotated/cropped fixture with Landscape and Fit. Check upright text, crop boundaries and margins. Repeat one ruler case with Fit and compare the measured scale with the printable area and the selected driver settings. |
| Cancel and unavailable | Cancel the dialog before confirmation. During a coordinated unavailable-queue case, record the visible result and any retry or duplicate job. Preserve normal queue configuration. |
| Compact and fallback | Where the configured queue supports both paths, repeat the same cases with equivalent job settings. Compare pages, content, scale, submitted bytes and timings. Record the path selected and any fallback reason. |

If a queue, paper, or observation tool is unavailable, leave that case pending
and record the prerequisite. Retain source hashes before and after each case.
Attach actual sheet counts, dimensions, and operator sign-off to the private
receipt. Each platform needs its own receipt.
