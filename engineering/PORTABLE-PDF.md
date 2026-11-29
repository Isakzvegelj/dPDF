# Portable PDF verification, version 1

The [manifest](portable-pdf-v1.json) records original generated PDFs, their SHA-256 digests, text, page counts, crop/rotation, physical media dimensions, bookmarks, and lab output contracts. It contains no real documents. Read [the behavior contracts](behaviors.json) for application-level invariants.

Generate and verify with Python, qpdf and Poppler installed.

```sh
python3 scripts/ci/portable_fixtures.py generate /path/to/new/fixture-directory
python3 scripts/ci/portable_fixtures.py verify /path/to/fixture-directory
python3 scripts/ci/portable_fixtures.py verify-output unchanged-copy /path/to/saved.pdf
python3 scripts/ci/portable_fixtures.py verify-output extracted-pages-1-3-7 /path/to/extracted.pdf
python3 scripts/ci/portable_fixtures.py verify-output replace-page-10 /path/to/replaced.pdf \
  --inputs /path/to/fixture-directory
```

Exercise the ordinary application controls for each case and record the source lineage and result. Check the fixture directory again after executing the application to verify source preservation. Compare geometry and text rather than requiring pixel-identical application screenshots. Use new fixture revisions for intentional expected-result changes.

For replacement, open `reader-50.pdf`, replace page 10 with page 1 of `rotated-crop.pdf` and save to a third file. The verifier checks the rotation, crop, media box, user unit and text on all 50 pages, the bookmark titles and destinations, and the original fixture digests.

Platform-specific UI, clipboard, packaging, physical printer, cryptographic signature and secure-baking acceptance remain distinct. The portable interface does not require dPDF's Rust binary or the Fedora or Windows toolchain.
