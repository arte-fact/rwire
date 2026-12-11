### Changed: the docs middle pane centres its content (#22)

- The docs site's reading column carried `St::Flex1`, so it took every free pixel of the
  middle pane while the prose is capped at `MaxWProse` (65ch). The slack landed in one place:
  between the text and the table of contents — 190 px of it at 1280 px, 830 px at 1920 px —
  and the text sat against the sidebar.
- The column now takes the width its prose needs, and the row carries `St::JustifyCenter`,
  so the free width is split on both sides: at 1280 px the text starts 95 px from the pane's
  inner edge instead of 16 px, and the table of contents stays against the text instead of
  being pinned to the far right.
- Nothing else moves. The 65ch reading cap, the 220 px table of contents, the `GapXl`
  between them and every token they use are unchanged; below `lg`, where the contents are
  hidden, the pane is narrower than the cap and the layout is identical.
- New test `the_middle_pane_centres_its_content`, on the row itself: it fails if the column
  grows again or the row stops centring.
