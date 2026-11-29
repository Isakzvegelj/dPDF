# Release qualification

Use `./release.sh patch`, `minor`, `major`, `beta` or `stable` through the registered release authority. The installed controller supplies the version under the approved track policy. Existing source and version are reused when resuming an interrupted release. Build and verify the stamped source, and retain the source, platform packages, licenses, changelog and checksums.

The [development workflow](../docs/DEVELOPMENT_WORKFLOW.md), [release status](../docs/RELEASE-STATUS.md) and [milestones](../docs/MILESTONES.md) specify synchronization, publication and acceptance. Complete all applicable gates before calling a stable milestone delivered. Record open safety decisions and preserve the existing trusted publication and source ownership. A governance-only update can use normal source review without publishing an application release.
