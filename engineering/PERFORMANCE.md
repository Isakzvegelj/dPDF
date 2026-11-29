# Performance

Use the existing [benchmark commands and workloads](../docs/TESTING.md#reader-startup-geometry-and-phase-measurements). Compare qualified references with the same fixtures, engine, OS, toolchain, hardware and measurement method. Record both source identities, the fixture digests and the environment. Alternate repeated reference and candidate runs and distinguish cold and warm caches.

The existing [paired comparison](../docs/planning/progress/T20-linux-reader-replay-2026-11-29.md#paired-ordinary-path-measurements) supplies the starting context for investigation thresholds. Measure user-visible startup, navigation and rendering, peak memory, tile and buffer allocation, and print throughput where applicable. Keep native and synthetic results separate. A reproducible degradation above a reviewed workload tolerance blocks promotion until corrected or explicitly accepted. A missing comparable measurement is pending.

Use the existing reader benchmark through the evidence adapter. It warms the
fixture once and then records each measured run.

> Replace the source, executable, compiler and engine values with those from the
> qualified build receipt. Choose a nonprivate machine label and use it on both
> captures from that machine.

```sh
python3 scripts/ci/performance_contract.py capture --binary /path/to/dpdf \
  --pdfium /path/to/pdfium --fixture /path/to/fixture.pdf \
  --source <commit> --machine <label> --compiler <toolchain> --output candidate.json
python3 scripts/ci/performance_contract.py compare --reference reference.json \
  --candidate candidate.json --output performance-verification.json
```

The comparator rejects incompatible or incomplete evidence and returns a
failure when a reviewed median tolerance is exceeded. The first policy uses
the existing T05 10% investigation guard for warm reader process duration,
first-page delivery, first render and cached bytes.
