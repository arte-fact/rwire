### Changed: the docs middle pane centres its content

- The docs site's reading column carried `St::Flex1`, so it took every free pixel of the middle
  pane while its prose is capped at `MaxWProse` (65ch). The slack landed in one place, between the
  text and the table of contents — 190 px at 1280 px, 830 px at 1920 px — and the text sat against
  the sidebar.
- The column is now `WFull` up to that cap and the row carries `St::JustifyCenter`, so the free
  width is split on both sides: at 1280 px the text starts 95 px from the pane's inner edge instead
  of 16 px, and the table of contents stays 32 px from the text instead of being pinned to the far
  right (1920 px: 415 px on either side).
- `WFull` matters: content width alone made a short page shrink to its text and jump to the middle
  (a five-line page measured 179 px wide at x=555, against 578 px at x=355 for a real page). It now
  keeps the width of the column.
- What moves, measured: nothing at 375 or 768 px, where the pane is narrower than the cap; at
  900 px, contents hidden, the text shifts 15 px right; at 1024 px the contents appear and take the
  slack, so the column is 480 px as before; from 1280 px up the centring shows.
- Nothing else moves: the 65ch reading cap, the 220 px table of contents, the `GapXl` between them
  and every token they use are unchanged.
- New test `the_middle_pane_centres_its_content`, on the row and the column together: it fails if
  the column grows into the free width again, loses its cap, or the row stops centring.
