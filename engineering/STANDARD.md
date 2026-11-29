# dPDF engineering standard

Policy revision 1 applies to the contents of this repository. [AGENTS.md](../AGENTS.md) is the operational entry point.

1. Preserve approved product behavior, supported platforms, workflows and user data.
2. Change an existing contract only through a separate product decision and independent review. Preserve released history.
3. Keep changes focused. Respect documented architecture and reuse existing interfaces, dependencies and automation.
4. Never remove, skip, weaken or edit an expected result to make a candidate pass. Add a regression for substantive fixes.
5. Verify affected behavior and existing integration contracts with exact candidate evidence. Record missing and skipped checks explicitly.
6. Keep untrusted code away from privileged runners and publishing credentials. Use isolated generated fixtures for deliberate failures.
7. Use the established build, release and recovery mechanisms. The release controller allocates versions. Preserve published assets and checksums.
8. Record actual limitations. If bounded investigation fails, report the exact failing check, last evidence and missing prerequisite for escalation.

Read [architecture](ARCHITECTURE.md), [regression and review](REGRESSION.md), [testing](TESTING.md), [performance](PERFORMANCE.md), [platforms](PLATFORMS.md) and [release](RELEASE.md). A versioned policy distribution can be adopted by a separately reviewed change after checking it against this repository's product contracts.
