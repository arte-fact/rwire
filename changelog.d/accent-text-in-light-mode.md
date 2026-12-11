### Fixed: accent text reads at AA in light mode

- In light mode the accent text steps (`--n11`: `St::TextAccent`, rwire-markdown's links
  and code keywords; `--n12`: `St::TextAccent12`) were the palette's steps as given, and
  some built-in palettes fell short on the plain grounds: 198 (palette, style, pair)
  combinations were below 4.5:1. Nord's keywords were 4.49:1 on the subtle ground of a
  code block, and cloth's `--n12` was 1.01:1.
- They are now set after the style, like dark mode's, from the palette's own step: kept
  as written where it reads on the app, subtle, surface and raised grounds, else the
  nearest darker color that does. Only the palettes that fell short change: catppuccin,
  cloth, dracula (studio style), nord (`#4C6B94` → `#4c6a93`, `#466389` with studio),
  one_dark, rose_pine (studio style), tokyo_night.
- Dark mode is unchanged: its CSS is byte-identical for every built-in palette and style.
