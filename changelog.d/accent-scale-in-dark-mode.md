### Fixed: the accent scale has a dark variant, so accent text reads in dark mode

- The accent scale (`--n1` … `--n12`) was written once for both modes, so
  `St::TextAccent` (`--n11`) kept the light mode's dark step on the dark
  ground: rwire-markdown's links and code keywords came out at 2.67:1 and
  2.28:1 with Nord, under the 4.5:1 of WCAG AA. 846 (palette, style, pair)
  combinations of the built-in themes were below AA in dark mode.
- Dark mode now has its own accent scale. The grounds (steps 1 to 5) are the
  brand step laid over the app background, faintest first. The borders,
  marks and solid fills (steps 6 to 10) are unchanged. The text steps are
  computed after the style: `--n11` starts from the palette's step 6 and
  `--n12` from its step 4, each pushed toward white until it reads at
  `MIN_TEXT_CONTRAST` on the plain grounds (`--n11` also on `--n3` and `--n4`,
  under a primary tag and an active step). Light mode is unchanged.
- Visible in dark mode: `TextAccent`, `TextAccent11`, `TextAccent12`, and the
  accent grounds `BgAccent1` … `BgAccent5`, `BgAccent4` under a primary tag,
  the active step and timeline dot. No API, runtime or wire change.
