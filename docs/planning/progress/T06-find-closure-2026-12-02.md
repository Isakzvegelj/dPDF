# T06 closing Find during a search

The Fedora reader started a real search from page 1 of a generated 18,000-page PDF. Escape closed Find before the search had finished. The only occurrence was on page 18,000, and the reader jumped to it after the panel had closed. The source bytes remained unchanged.

The toolbar toggle, Escape, and the panel's close button now cancel unfinished work. The existing worker token discards deferred requests and results already in transit. The query stays available for a new search, and completed results stay available when Find reopens. The ordinary reader diagnostic covers cancellation while the worker queue is full, a later search, and preservation of its completed results.

Exact-candidate hosted checks and the native replay are pending.
