# Fedora 45 preview RPM upgrade qualification

An isolated Fedora 45 RPM database installed v0.1.53, upgraded it in place to
the [published v0.1.54 preview](https://github.com/w3fans/dPDF/releases/tag/v0.1.54)
and removed v0.1.54. Both RPM signatures and digests verified with Fedora's
configured signing key database. The package hashes matched the respective
release manifests.

| RPM | Source | Package SHA-256 |
| --- | --- | --- |
| `dpdf-0.1.53-1.fc45.x86_64` | `6387cb03fa329519af06f68114675990bb502cc2` | `6454e2933b4aa5da60a6cdd43736c77fde4607a23141ace5e3a3bae1d9c30e6c` |
| `dpdf-0.1.54-1.fc45.x86_64` | `e06b05b5f1e91e9e9e99b97967842bad4996bc67` | `45097167dac2089ab2192c6b87c1a2aa21faa7bcdf2aad2f0234c7475f8a385a` |

Before and after the upgrade, the installed desktop entry opened the same
Unicode-named 50-page fixture through Gio on a private X11 display. The running
process used the package's executable and bundled PDFium. dPDF reopened the
generated stamp from the same mark library and retained its preferred width
and height of 40 × 20 mm. The alternate PDF default, preferences, generated
mark files and fixture matched their baseline hashes after upgrade and removal.
The isolated dPDF desktop entry disappeared from PDF associations after removal.

The RPM transactions ran offline in a disposable install root. The launch
used dependencies from the read-only Fedora 45 host and private user data.
Fedora 44, DNF dependency resolution, normal GNOME, recovery checkpoint
reopening, and an upgrade to the actual current-main candidate remain open.
The Windows major-upgrade test still needs an approved older MSI.
