# Windows installer build: SUCCESS

Source: `9f00373fdbf4fa251a3cf7f488dff45083cc33a1` / `9f00373fdbf4fa251a3cf7f488dff45083cc33a1`

Run: https://github.com/w3fans/dPDF/actions/runs/46213040287

The build job installs the per-user MSI on a isolated runner profile, runs the
installed dpdf.exe (version, PDFium probe, bundled qpdf extract), checks the
Open With registration and Start Menu shortcut, uninstalls and checks cleanup.
A FAILURE or CANCELLED result means no installer is qualified for this commit.

```
aac832a97dac921b12d9b1733878cef0fbf76ecc6e75c2dbc2fd783af06102b7  build-provenance.json
3f1b4ffd2f22a30cb41de52cfd42b12c26ea72426df8074833d262dbc8079b08  dPDF-0.1.54-windows-x64-portable.zip
42b04feeb9bd9c3ca170b17143ddd13678edfaf6df37c093e40ac2eb805349ac  dPDF-0.1.54-windows-x64.msi
```
