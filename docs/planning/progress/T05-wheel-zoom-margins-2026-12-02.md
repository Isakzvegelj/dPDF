# T05 pointer zoom over blank margins

Ctrl+wheel in the released Fedora 45 reader left the page width unchanged when the pointer was over the blank margin. Sending the same gesture over the page increased the visible page width. This was reproduced using real X11 pointer and keyboard events on the signed v0.1.60 package and a generated three-page document.

The reader now uses the nearest page edge when the pointer is in the margin or a gap. On-page zoom still uses the point under the pointer. The page lookup reuses the bounded viewport-anchor search used for resize. The geometry check covers a side margin and a gap in continuous view. Exact-candidate hosted checks and desktop replay are pending.

The signed preview also jumped from the bottom of a tall page back to the top on Ctrl+0. A generated page with differently colored ends made the change visible in an isolated Fedora desktop. Fit modes now preserve the existing viewport anchor where the new scroll bounds permit. Selecting the active fit mode again avoids unnecessary rerendering. The existing physical-reader smoke check also exercises the fit-width transition and repeated selection.
