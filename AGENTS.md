# dPDF contribution requirements

Read [the engineering standard](engineering/STANDARD.md) before editing. It applies to Fedora and Windows. The native macOS implementation is maintained separately.

- Preserve approved behavior, source documents, user data and release history. Use the current verification and release adapters. Make product changes through a separate, reviewed contract change.
- Keep changes focused. Reuse the Rust, Slint, PDFium and qpdf boundaries documented in [the architecture guide](engineering/ARCHITECTURE.md).
- Add regression coverage for substantive fixes. Run the applicable checks in [the test guide](engineering/TESTING.md), and record actual results and missing evidence.
- Treat tests, approved expectations, architecture allowances and release controls as protected. Ordinary tasks may add coverage. A separate independent review is required for protected changes.
- Use isolated generated fixtures for destructive, failing, or security-sensitive checks. Keep credentials, machine configuration, real documents and agent state outside Git.
- Use the existing build services and release authority. The installed release controller chooses versions. Follow [the release guide](engineering/RELEASE.md).
