# T10 Escape cancels the saved-mark picker

On the signed Fedora 45 v0.1.61 release, clicking Marks and pressing Escape kept the saved-mark picker open. Clicking Cancel closed it. The replay used a generated stamp and real keyboard and mouse events on Fedora X11.

The quick picker now accepts Escape through the same cancellation action as its Cancel button. The full mark editor keeps its existing behavior. The mark-studio smoke check sends a real Slint Escape event after exercising saved-mark placement and checks that cancellation clears the picker state. Exact hosted validation and desktop replay are pending.
