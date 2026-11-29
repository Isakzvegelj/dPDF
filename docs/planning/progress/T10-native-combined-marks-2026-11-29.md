# T10 native combined marks · 29 November 2026

The Fedora Wayland desktop exercised the combined signature and stamp workflow on exact source
`eb4d5b3a6263339eee07828e58f5ebfbc6624377`. The Linux executable SHA-256 was
`1835baa7b1ef397653ecf59965c994eb7fee3d48dc1f1024c3a02d12b1aa456f`.
[Hosted runtime](https://github.com/w3fans/dPDF/actions/runs/46242078706)

- Loaded a saved synthetic signature and stamp, changed the signature width to
  55 mm, retained the stamp's 40 mm width, and placed both on the same page.
- Saved a separate overlay copy using the native chooser. GNOME Papers 51.1
  opened the PDF and displayed both marks.
- qpdf confirmed the original decoded content stream and both transparency
  masks survived. The image matrices measured 54.99987 mm and 40.00001 mm wide.
  Poppler found unchanged text and pixels outside the marks. The source PDF
  stayed byte-identical.

The original studio presented the first saved name before loading an asset.
Exact correction `a33f3872418ef677a7e31eac78b93fa5fea2dfdf` passed 40 hosted
Linux and 21 hosted Windows checks. Native Fedora replay with a populated library
confirmed the prompt on open and reopen, preview at the saved size after
selection, and successful placement of the selected asset.
[Chooser validation](https://github.com/w3fans/dPDF/actions/runs/46248036905)

## PDF printing in Firefox and Papers

Firefox 161.0 and GNOME Papers 51.1 opened the same combined-mark PDF. Native
print dialogs produced valid, single-page Letter PDFs at 100% scale. Poppler
read the same selectable contract text from the original and both copies.
At 216 dpi the Papers output matched every pixel. The colored ink bounds in
the Firefox output differed by at most one pixel (0.12 mm) from the original.
The combined-mark PDF stayed byte-identical.

The evidence covers generated visual overlays and digital PDF measurements.
Physical ruler checks, native Windows package acceptance, and final operator
Scenario C acceptance remain pending.
