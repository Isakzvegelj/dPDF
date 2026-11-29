# Windows installer build: SUCCESS

Source: `230f37340655ed322da304f702c886a12fa126a9` / `230f37340655ed322da304f702c886a12fa126a9`

Run: https://github.com/w3fans/dPDF/actions/runs/46289101861

The build job installs the per-user MSI on a isolated runner profile, runs the
installed dpdf.exe (version, PDFium probe, bundled qpdf extract), checks the
Open With registration and Start Menu shortcut, uninstalls and checks cleanup.
A FAILURE or CANCELLED result means no installer is qualified for this commit.

```
d4990ad436e09124f4ba3fd2a44f9e0891f30db8f93fcd296f3e6c526a86cf6e  build-provenance.json
bcb1453b42c04e1a29c3f3befb937bfc215aab950ed8bb8542260c59b02d74f3  dPDF-0.1.54-windows-x64-portable.zip
a2e029d6c40cd2ae303486a5147e0daaf848fe73a1eb8911836c566655e2c900  dPDF-0.1.54-windows-x64.msi
```
