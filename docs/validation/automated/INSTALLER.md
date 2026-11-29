# Windows installer build: SUCCESS

Source: `a4b15987594cecf42db9ed32b54e1e1bb741a629` / `a4b15987594cecf42db9ed32b54e1e1bb741a629`

Run: https://github.com/w3fans/dPDF/actions/runs/46215062575

The build job installs the per-user MSI on a isolated runner profile, runs the
installed dpdf.exe (version, PDFium probe, bundled qpdf extract), checks the
Open With registration and Start Menu shortcut, uninstalls and checks cleanup.
A FAILURE or CANCELLED result means no installer is qualified for this commit.

```
776a12005e7d0f5a24b91e003403bcd1598e17ca79b5cb717d838f298e139257  build-provenance.json
857a4472d7d01ed36290bd786024e6c9d5b61a0e28af6353d28b277280cb39e2  dPDF-0.1.54-windows-x64-portable.zip
61da0a304b6def9340a3425dd085cdae8e2251837e55a8b82baccca3db01ca3d  dPDF-0.1.54-windows-x64.msi
```
