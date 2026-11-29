# Windows installer build: SKIPPED

Source: `84f8ec6d01b40e518a8c2bb2d96c72d75662e17a` / `84f8ec6d01b40e518a8c2bb2d96c72d75662e17a`

Run: https://github.com/w3fans/dPDF/actions/runs/46258017633

The build job installs the per-user MSI on a isolated runner profile, runs the
installed dpdf.exe (version, PDFium probe, bundled qpdf extract), checks the
Open With registration and Start Menu shortcut, uninstalls and checks cleanup.
A FAILURE or CANCELLED result means no installer is qualified for this commit.

