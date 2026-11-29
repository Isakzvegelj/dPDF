# T08 Windows print measurement checkpoint

Virtual queue timing instrumentation is ready for review. Hosted virtual printer
baselines are recorded below. Per-phase timing for the instrumented source and
the physical printer measurements remain pending.

The existing benchmark on approved main records elapsed wall time, source and
finished output sizes, and output validation. Its result cannot isolate GDI time
or identify a spool job. Code inspection confirmed the GDI call returned a job
ID that the application did not retain and the benchmark did not read native
queue or driver settings. Replayed the existing virtual-file report schema on
the approved Linux runtime as a control. The Windows phase data still requires
a dedicated Windows desktop run.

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

Both approved-main Windows desktop runs passed their Microsoft Print to PDF
checks. Time includes opening the dialog through validation of the completed
PDF. Measurements use generated documents and the hosted Windows environments
for each run.

| Source and run | 50 pages (seconds / PDF bytes) | Page 7 (seconds / PDF bytes) |
| --- | ---: | ---: |
| `a01be80`, [46205628188](https://github.com/w3fans/dPDF/actions/runs/46205628188) | 17.906 / 10,948,952 | 1.203 / 217,030 |
| `9f00373`, [46212413078](https://github.com/w3fans/dPDF/actions/runs/46212413078) | 22.735 / 10,948,952 | 1.438 / 217,030 |

Both source PDFs stayed byte-identical. The timings reflect separate hosted
environments. A controlled driver comparison requires repeated trials in the
same environment with observed driver details.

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

Local checks exercise report validation and existing dialog contracts without
compilation or native jobs. No physical spool measurement, sheet timing, driver
equivalence or optimization result is claimed here.
