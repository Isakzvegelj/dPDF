# T05 navigation to a zoomed facing page

The page entry updated the reported page while a zoomed two-page spread went back to its left edge. After choosing 250% zoom and entering page 4 in a generated four-page PDF, the Fedora 45 reader showed “Page 4 of 4” and still displayed page 3. The captured reader area contained 20,592 pixels from the page-3 marker and zero from the requested page. The tested Linux executable was built from `28be7c2` and the input stayed byte-identical.

The jump now offsets an overflowing spread to reveal a requested right-hand page. A spread that fits remains at its left edge. The layout test uses pages of different widths and verifies the horizontal bounds. The existing real-window test also checks that the requested page is in the viewport at the end of the zoom sequence.

The corrected runtime and native display replay are pending.
