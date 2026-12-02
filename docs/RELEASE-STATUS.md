# Development preview delivery status

## v0.1.59 — published and verified on 2 December 2026

The development preview uses source `b9afaad0f084be9985cf21c4541498585b183518`.

| Component | Evidence |
| --- | --- |
| Windows MSI and portable ZIP, Fedora RPMs and source RPMs, and checksums | [GitHub release](https://github.com/w3fans/dPDF/releases/tag/v0.1.59) |
| Signed Fedora 44 and 45 packages in the shared repository | [COPR build 11418619](https://copr.fedorainfracloud.org/coprs/zvegelj/apps/build/11418619/) |
| Linux regressions and repository checks | [Exact release source CI](https://github.com/w3fans/dPDF/actions/runs/46741911539) |
| Hosted Windows application checks | [Exact release source validation](https://github.com/w3fans/dPDF/actions/runs/46741911619) |
| Hosted Windows MSI installation, launch, removal, and generated-profile retention | [Installer workflow](https://github.com/w3fans/dPDF/actions/runs/46741911621) |

Both signed Fedora packages passed isolated upgrade from v0.1.58, desktop-entry
launch and removal. The PDF default, generated document, preferences and saved
mark were preserved. The signed Fedora 45 reader printed page 7 of a generated
contract to a one-page PDF via the GTK dialogs in a private Wayland session. qpdf
checked the output, and text rendered on the printed page identified page 7.
The original PDF bytes stayed unchanged.

On the same private X11 display with software rendering and warm file caches,
the signed Fedora 45 preview displayed the first page in median times of
135–155 ms and the next page in 56–77 ms across a 50-page generated contract,
a 585-page public report and a 120-page generated scan. GNOME Papers 51.1 took
487–526 ms and 70–122 ms on those cases. The median for each document used five
interleaved startup and seven navigation measurements per reader. Trackpad
scrolling, display scaling and physical printing require separate desktop checks.

Stable v0.2.0 still needs the operator walkthrough, Windows workstation results,
and physical paper output and size measurements on both platforms.
[Stable acceptance gates](MILESTONES.md#v020--stable-fast-reader)

## v0.1.55 — published and verified

Source `dc01fd103b4e14bef07f6df716d267aac6c629ee`.

| Component | Evidence |
| --- | --- |
| Published packages and checksums | [GitHub release](https://github.com/w3fans/dPDF/releases/tag/v0.1.55) |
| Signed Fedora 44 and 45 packages and corresponding source RPMs | [Shared COPR build 11411868](https://copr.fedorainfracloud.org/coprs/zvegelj/apps/build/11411868/) |
| Hosted Windows application checks | [Native Windows validation](https://github.com/w3fans/dPDF/actions/runs/46532396358) |
| Hosted MSI installation and portable package checks | [Windows package workflow](https://github.com/w3fans/dPDF/actions/runs/46532396361) |

The Fedora 44 RPM passed an isolated upgrade from v0.1.54 and removal with
preferences and the existing PDF default preserved. The Fedora 45 RPM passed
an isolated desktop launch and document integrity check. Its packaged reader
also passed native Wayland file chooser, Unicode tab, rotation, and
byte-identical Save As checks. Stable acceptance still requires native Windows
desktop and physical printer results.

## v0.1.54 — published and verified

Product versioning continued from 0.1.53 through the existing standard patch
controller. The public repository contains reviewed source without importing
prior private Git history or local agent state.

Source: `e06b05b5f1e91e9e9e99b97967842bad4996bc67`.

| Component | Result | Evidence |
|---|---|---|
| Release notes and downloads | PASS | [v0.1.54](https://github.com/w3fans/dPDF/releases/tag/v0.1.54) |
| Hosted Linux validation | PASS | [Actions run](https://github.com/w3fans/dPDF/actions/runs/42484352471) |
| Hosted native Windows validation | PASS | [Actions run](https://github.com/w3fans/dPDF/actions/runs/42484352484) |
| Windows MSI and portable ZIP | PASS | [Installer qualification](https://github.com/w3fans/dPDF/actions/runs/42487270092) |
| Fedora 44/45 source builds | PASS | [COPR build 11287475](https://copr.fedorainfracloud.org/coprs/zvegelj/dpdf/build/11287475/) |
| Fedora installed qualification | PASS | Each target: 34 application checks, nine controlled CUPS cases, upgrade/lifecycle and desktop checks |
| Fedora acceptance desktop | PASS | Upgraded to 0.1.54; package/source verification and native Wayland smoke passed; PDF default preserved |
| Published downloads | PASS | Actual Windows and Fedora binary downloads matched SHA256; portable executable matched exact-source native provenance |

The initial Windows packaging attempt failed because its legacy child host could
not resolve Get-FileHash. Packaging was recovered with the current PowerShell
host and the already validated immutable native executable. The tag and
application version were preserved; no replacement build was substituted.
Detailed initial failures remain in their workflow history.

Source/history secret scans and private-reference checks passed. The portable
package's 407 readable text files also passed the private-reference scan.

This is a development preview. Physical Windows desktop, physical-printer,
ruler and owner acceptance remain separate stable-reader gates. Production
Secure Signature Block remains disabled.

## Routine publication

Use the established `./release.sh patch` on the registered release authority.
The public workflows create notes and Windows assets; the existing local COPR
operator handles Fedora source builds and verified attachments. Keep one
publisher per component. Existing-tag recovery never allocates another version.
