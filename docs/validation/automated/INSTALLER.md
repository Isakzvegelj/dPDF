# Windows installer build: SUCCESS

Source: `d1065926b9d304ad15e4143c3d12801f8f4c5643` / `d1065926b9d304ad15e4143c3d12801f8f4c5643`

Run: https://github.com/w3fans/dPDF/actions/runs/46310167780

The build job installs the per-user MSI on a isolated runner profile, runs the
installed dpdf.exe (version, PDFium probe, bundled qpdf extract), checks the
Open With registration and Start Menu shortcut, uninstalls and checks cleanup.
A FAILURE or CANCELLED result means no installer is qualified for this commit.

```
671661a200b10ad7e0f4881104dd875cc61d875f6574e10de6d6323317b09f7f  build-provenance.json
dbb7ca4d7f7543cc6de5439bdc580c3704219449f634104cfff57353eb5e9f5a  dPDF-0.1.54-windows-x64-portable.zip
a6aac801cc4b24dd91c6f088df9f6250f82f3b9b2df72776378d2320fc76a5eb  dPDF-0.1.54-windows-x64.msi
```
