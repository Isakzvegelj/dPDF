# T08 Windows print measurement checkpoint

The virtual queue timing instrumentation from [PR #29](https://github.com/w3fans/dPDF/pull/29)
is merged. The exact-source hosted desktop run recorded GDI phase timings for
both generated jobs. Physical queue measurements remain pending.

The existing benchmark on approved main records elapsed wall time, source and
finished output sizes, and output validation. Its result cannot isolate GDI time
or identify a spool job. Code inspection confirmed the GDI call returned a job
ID that the application did not retain and the benchmark did not read native
queue or driver settings. Replayed the existing virtual-file report schema on
the approved Linux runtime as a control.

## Virtual printer lane

The existing Microsoft Print to PDF diagnostic now records the GDI job ID, port
and four cumulative microsecond samples from immediately before `StartDocW`. The samples are taken after `StartDocW`, after
drawing and ending the first page, immediately before `EndDoc` and after `EndDoc`. The benchmark validates order and job identity before
accepting a completed measurement. The harness also attempts to record the
queue, driver, driver model, driver file version and SHA-256, port and print
processor outside the measured path. An unavailable local driver file is
recorded with a reason. The version describes the installed driver's file.
See [Microsoft's print driver fields](https://learn.microsoft.com/en-us/windows/win32/printdocs/driver-info-6).
This is the existing dialog-controlled virtual printer path with two generated
jobs, all 50 pages and page 7. Keep the exact source/runtime identity, Windows
build, driver details, generated input hash and output validation with each run.

## Hosted virtual baseline

These approved-main Windows desktop runs passed their Microsoft Print to PDF
checks. Time includes opening the dialog through validation of the completed
PDF. Measurements use generated documents and the hosted Windows environments
for each run.

| Source and run | 50 pages (seconds / PDF bytes) | Page 7 (seconds / PDF bytes) |
| --- | ---: | ---: |
| `a01be80`, [46205628188](https://github.com/w3fans/dPDF/actions/runs/46205628188) | 17.906 / 10,948,952 | 1.203 / 217,030 |
| `9f00373`, [46212413078](https://github.com/w3fans/dPDF/actions/runs/46212413078) | 22.735 / 10,948,952 | 1.438 / 217,030 |
| `6c99022`, [46215758617](https://github.com/w3fans/dPDF/actions/runs/46215758617) | 17.640 / 10,948,952 | 1.188 / 217,030 |

All source PDFs stayed byte-identical. The timings reflect separate hosted
environments. A controlled driver comparison requires repeated trials in the
same environment with observed driver details.

The `6c99022` executable passed all 46 desktop checks. The
[report archive](https://github.com/w3fans/dPDF/actions/runs/46215758617/artifacts/15292230648)
contains the typed `print-benchmark.json` for executable SHA-256
`463882dca3caba3dd4faf2f774d4e0277dd43c6401a1b5df65cd329e2055d0b0`.
The observed queue was Microsoft Print to PDF, driver model 4, port
`PORTPROMPT:` and processor `winprint`. The driver file path was unavailable,
so the driver binary version and hash remain unknown.

| Generated job | GDI job ID | StartDoc return | First page draw return | Before EndDoc | EndDoc return |
| --- | ---: | ---: | ---: | ---: | ---: |
| 50 pages, fit | 18 | 0.061681 s | 0.328552 s | 12.591900 s | 15.718666 s |
| Page 7, fit | 19 | 0.062370 s | 0.329320 s | 0.329320 s | 0.584598 s |

All four samples are cumulative from the start of the GDI submission.
The separate [native service build](https://github.com/w3fans/dPDF/actions/runs/46215727403)
passed 20 checks. Its executable is the one in the
[compiled MSI and portable ZIP](https://github.com/w3fans/dPDF/actions/runs/46216719288/artifacts/15292106995).

## Physical printer baseline

After explicit operator selection of a test queue, use the same fixture content
with a unique basename per trial. Record the Windows build, exact queue, model,
driver and version, port, processor, connection, paper and orientation. Use the
normal print dialog for all 50 pages and separately page 7, with fit scaling and
one copy. In parallel, a read-only observer can identify the new job by its
unique document name on that queue and capture its ID, datatype, status and
maximum visible spool bytes using `GetJob` level 2. Keep the sample interval and
record an unavailable result if the spooler removes the job before observation.
Record time from operator confirmation to the first and last visible sheets
and retain the output count and content checks. Compare repeated trials under
equivalent idle queue and driver settings. Keep machine-specific identities and
device measurements in the private operator receipt.
The [physical qualification fixtures](T09-physical-print-2026-11-29.md) include
the same 50-page input, separate scale cases and a receipt checklist.

On Windows, Microsoft documents [StartDocW](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-startdocw)
as synchronous and returning the print job ID. [GetJob](https://learn.microsoft.com/en-us/windows/win32/printdocs/getjob)
and [JOB_INFO_2](https://learn.microsoft.com/en-us/windows/win32/printdocs/job-info-2)
expose job data, including spool bytes. Spool status `PRINTED` can mean the job
was sent to the printer and does not certify sheet timing. A virtual printer's
finished PDF length is separately useful as a reproducible output measurement.

## Optimization decision

[EnumPrintProcessorDatatypes](https://learn.microsoft.com/en-us/windows/win32/printdocs/enumprintprocessordatatypes)
describes the spool processor's accepted data types. It does not establish that
the endpoint understands PDF. [WritePrinter](https://learn.microsoft.com/en-us/windows/win32/printdocs/writeprinter)
requires device-language job settings for RAW data, so PDF passthrough needs
positive device capability and independent equivalence tests. Microsoft directs
current XPS work toward the [Print Document Package API](https://learn.microsoft.com/en-us/windows/win32/printdocs/xps-printing);
that path would need driver and settings equivalence before selection. Retain
the existing GDI path pending measured native results and review.

Local checks exercise report validation and existing dialog contracts.
Physical spool measurements, sheet timings and the optimization decision
remain open.

## Remember the printer used by the native dialog

On the previous candidate, a generated document sent to a nondefault queue
in an isolated two-queue CUPS desktop was received once at the chosen queue.
The next native dialog selected the system default again and the preference
still had no saved printer.

The native helpers now return the chosen device after a successful submission.
The reader remembers the device for the next job when the printer preference
still matches the value used to open the dialog. File output, cancellation and
errors leave that preference alone. Windows desktop and physical printer
qualification remain open.

The exact reader build `714c127` passed the isolated Fedora two-queue replay.
Both direct PDF and raster submission reached the alternate queue once. A
fresh reader reused the saved queue. Canceling a different selection and
printing to a file preserved the saved queue without submitting a device job.
[Build and hosted checks](https://github.com/w3fans/dPDF/actions/runs/46314532747)

## Refresh the Windows printer list

The staged Windows reader failed when Print Options requested configured
queues. The equivalent diagnostic returned the unsupported-platform error.
[Hosted baseline](https://github.com/w3fans/dPDF/actions/runs/46319211194)

Print Options now enumerates installed printers and connections through the
existing cancellable helper. The staged application matched the operating
system's single configured queue and passed the UTF-16 bounds regression.
The same run found a Rust lint that was corrected in the next candidate.
[Hosted application checks](https://github.com/w3fans/dPDF/actions/runs/46320280015)

Interactive printer selection and physical output remain pending on the
dedicated Windows test machine.
