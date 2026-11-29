# Windows installer build: SUCCESS

Source: `28746ae4a65adbcf0081d0a51f25d3e1b642a6be` / `28746ae4a65adbcf0081d0a51f25d3e1b642a6be`

Run: https://github.com/w3fans/dPDF/actions/runs/46297129295

The build job installs the per-user MSI on a isolated runner profile, runs the
installed dpdf.exe (version, PDFium probe, bundled qpdf extract), checks the
Open With registration and Start Menu shortcut, uninstalls and checks cleanup.
A FAILURE or CANCELLED result means no installer is qualified for this commit.

```
a17500a0845c219a0c1a43a2f0db3a1bd08bbc0c8bb2d0cacc4f69ff99fc2d02  build-provenance.json
1b3c047d4bc8e96d26a43de0d6eea13c709f312799977fc880729ca2b1c2a584  dPDF-0.1.54-windows-x64-portable.zip
8f923fcfd3c6893d01354389dc7c70794e8c2d16eeb552784a6eeb83f024b967  dPDF-0.1.54-windows-x64.msi
```
