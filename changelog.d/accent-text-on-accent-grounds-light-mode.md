### Fixed: accent text reads at AA on a tag's fill and a step's circle in light mode

- `--n11` (`St::TextAccent11`) is the text of a primary `Tag`, whose fill is `--n4`, and of
  the active `Stepper` circle, whose ground is `--n3`. In light mode those grounds are the
  palette's own steps 3 and 4, and the text step was only made readable on the plain grounds:
  125 (palette, style, pair) combinations were below 4.5:1 at `0cb41a9` and at `8dc1b22`,
  across seven palettes. Nord's tag text was 3.15:1 on `--n4` and 3.96:1 on `--n3`, cloth's
  1.10:1 and 1.50:1.
- Light mode's `--n11` is now also checked against `--n3` and `--n4`, as dark mode's already
  was: it takes the nearest darker color that reads on the plain grounds and on the accent
  grounds at once. The tag fill and the step circle keep their color.
- A palette whose accent ground is darker than any dark text can read on (cloth's `--n4` is
  `#74591f`) is served the other way: the text keeps the color it has on the plain grounds,
  and `--n3` and `--n4` become the lightest tint of themselves that the text reads on.
- `--n12` and the plain-ground pairs do not move: their combinations still read at AA, and
  dark mode's CSS is byte-identical for every built-in palette and style.
