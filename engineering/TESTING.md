# Testing

From the repository root, run the fast checks before requesting an existing build.

```sh
cargo fmt --check
python3 scripts/ci/test_pr_policy.py
python3 scripts/ci/test_engineering.py
python3 scripts/ci/engineering.py source --base <approved-commit> --head HEAD
python3 scripts/ci/portable_fixtures.py generate /path/to/new/fixture-directory
python3 scripts/ci/portable_fixtures.py verify /path/to/fixture-directory
```

The portable corpus uses original generated files and observations. Verification needs Python 3.11+ and Poppler's `pdftotext`. The [portable fixture interface](../engineering/PORTABLE-PDF.md) describes how to use it with another implementation.

[Build instructions](../docs/BUILDING.md), [Windows CI](../docs/WINDOWS-CI.md) and [native acceptance](../docs/TESTING.md) describe available platforms and prerequisites. Full hosted checks run in the existing Pull-request CI workflow. Use its manual engineering-only mode for source, policy and fixture changes that need no new application build. Use the existing remote compilation mechanism where registered. External contributors can compile a public checkout with the supported platform toolchain and pinned dependencies.

The evidence command checks an already executed lane against the trusted contract. Extract the lane archive with its report and the adjacent logs directory. CI also supplies the expected run URL.

```sh
python3 scripts/ci/engineering.py evidence --source <candidate-commit> \
  --lane linux --report /path/to/report.json --output /path/to/evidence.json
```

Use `windows-hosted` or `windows-desktop` for their distinct reports. Inspect exact run results, compile and test reports, package checksums and target-specific acceptance before promotion.
