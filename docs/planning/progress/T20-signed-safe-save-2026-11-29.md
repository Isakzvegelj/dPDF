# T20 signed Save As and source preservation

The Linux runtime verified on main `22a992a7c9ae6a138432363080e700f9624a652d`
opened a generated PDF with a detached CMS signature through the normal reader
in a private Weston session on Fedora 45. The real GTK Save As dialog wrote a
separate copy with the same SHA-256 as the input. Poppler `pdfsig` validated
the copy's complete document signature. The ephemeral certificate established
test signature integrity only.

The same runtime accepted two source destinations through the real GTK dialog.
Replacing a generated hard-link alias broke its link to the original inode.
After a second generated PDF replaced the original pathname to simulate an
external update, saving to the original pathname wrote the old opened snapshot
over the newer bytes. The source SHA-256 changed from
`f77889748a9ddafec4bc04f37e8d0c5169a4915a7c1a5824c22a48d3fb960617`
back to the snapshot hash
`9cfcd6ad028afd95ba801f05ad4f1a1ecc470ce82214acb04144f0e9189befeb`.

The worker now checks the destination against the opened source with the
shared file-identity guard before atomic replacement. The regressions exercise
the source pathname, its hard-link alias, a missing source pathname and
replacement of a separate output with the byte-exact opened snapshot.

[Hosted Linux and Windows checks](https://github.com/w3fans/dPDF/actions/runs/46222204036)
passed. The corrected [Linux executable](https://github.com/w3fans/dPDF/actions/runs/46222204036/artifacts/15294896405)
passed the same five-operation GTK replay on private Fedora Wayland. It
refused the hard-link alias, the pathname after an external update and the
pathname after source removal. Both the fresh and replacement copies kept
the exact opened bytes, and Poppler confirmed the separate copy's full
signature. The tested source tree matches main after [PR #36](https://github.com/w3fans/dPDF/pull/36).
Native Windows operator validation remains open.
