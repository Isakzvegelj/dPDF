# Windows installer build: SUCCESS

Source: `6c990229c43e24dc74013c87e3e3313d596beeb1` / `6c990229c43e24dc74013c87e3e3313d596beeb1`

Run: https://github.com/w3fans/dPDF/actions/runs/46216719288

The build job installs the per-user MSI on a isolated runner profile, runs the
installed dpdf.exe (version, PDFium probe, bundled qpdf extract), checks the
Open With registration and Start Menu shortcut, uninstalls and checks cleanup.
A FAILURE or CANCELLED result means no installer is qualified for this commit.

```
8fb549cf75f472c5a1432f35f85349b86a8e9fe5a93b4c92eae2600f292b92a7  build-provenance.json
1e2f3c2d42af601ed544c4a0c137d632f68c4f6759291ad0169d782b794f7a74  dPDF-0.1.54-windows-x64-portable.zip
c9618143483c8e027b32e8a5dca012e6a80ee51bbd4c0d60f4fe4428c59e8bde  dPDF-0.1.54-windows-x64.msi
```
