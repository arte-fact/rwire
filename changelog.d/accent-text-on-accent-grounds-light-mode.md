### Fixed: accent text reads at AA on a tag's fill and a step's circle in light mode

- `St::TextAccentOnFill` is the text a primary `Tag` paints on its own fill (`--n4`) and an
  active `Stepper` circle on `--n3`. In light mode those fills are the palette's own steps, and
  the link step `--n11` reads nothing on several of them: 125 (palette, style, pair)
  combinations were below 4.5:1, across seven palettes — Nord's tag 3.15:1 on `#a3c9dc`,
  cloth's 1.10:1 on `#74591f`.
- Light mode now declares `--n11a` for that text: the nearest colour to the palette's step 11
  that reads on both fills, in whichever direction moves it least. Darker where the fill is
  light (Nord `#4c6a93` → `#3a5273`), lighter where the fill is dark (cloth `#726235` →
  `#edd49b`).
- Dark mode declares no `--n11a`: its `--n11` is already checked on `--n3` and `--n4`, and the
  token falls back to it. Dark mode's theme CSS is byte-identical.
- **Nothing else moves.** `--n11`, `--n12`, `--n3` and `--n4` keep their values — light mode's
  CSS is byte-identical once the one new declaration is removed — so links and code keywords
  read exactly as before (Nord 4.81:1 and 4.55:1 on the plain grounds), and the accent fills
  stay as visible against the page as they were.
- New test `the_accent_text_step_never_moves_an_accent_fill`: `--n3` and `--n4` are declared
  once, by the palette. Serving the text by bleaching a fill trades a text contrast failure for
  a non-text one (WCAG 1.4.11).
