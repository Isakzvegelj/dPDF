# T05 visible-page rendering priority

The continuous reader queued whole-page renders in document order. When a jump landed on page 3, the page ending at the top of the viewport could render first because the prerender band retained it. The renderer is serial, so a difficult page 2 could delay the first pixels on page 3.

On Fedora 45 in a private 1440 × 1000 X11 display, the verified `28be7c2` binary used the page entry to jump from page 1 to page 3. Two generated five-page PDFs placed the same vector-heavy page at page 2 or page 4. In five alternating trials per file, the median time from submitting the entry to the visible page-3 marker was 809.93 ms with the dense page immediately above and 75.46 ms with the dense page farther away. Page-1 medians were 126.27 ms and 126.04 ms. The timer includes key delivery and frame capture. Source PDF bytes were preserved.

The first candidate submitted visible whole pages before high-zoom detail, adjacent whole-page prefetches, and thumbnails. The existing 200% viewport suite caught one exception. In a zoomed two-page spread, the explicitly requested page can lie outside the horizontal viewport while detail tiles on its partner fill the queue. The revised order submits the explicitly requested whole page first, even in that spread. The existing render slot limits and generation checks still apply. A geometry case covers a preceding page that touches the viewport, a partly visible page, and a page outside the horizontal viewport.

Exact-candidate timings and native validation are pending. The generated benchmark does not establish representative office-PDF or operator acceptance.
