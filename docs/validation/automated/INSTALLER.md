# Windows installer build: SKIPPED

Source: `8a77f9b0efb36c570ed43f5f07c3104eeebaee63` / `8a77f9b0efb36c570ed43f5f07c3104eeebaee63`

Run: https://github.com/w3fans/dPDF/actions/runs/46257822261

The build job installs the per-user MSI on a isolated runner profile, runs the
installed dpdf.exe (version, PDFium probe, bundled qpdf extract), checks the
Open With registration and Start Menu shortcut, uninstalls and checks cleanup.
A FAILURE or CANCELLED result means no installer is qualified for this commit.

