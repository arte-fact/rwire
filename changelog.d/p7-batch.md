### Changed (breaking): one code block

- `Code::block` renders the same card as a Markdown fenced block: the language, a copy
  button and syntax highlighting. The highlighter and the card move from rwire-markdown to
  rwire-components (`highlight_code`, `highlight_code_with`, `highlight_lines`,
  `CodeLabels`); rwire-markdown re-exports them, so its API is unchanged, and it now depends
  on rwire-components.
- Breaking: `Code::compute_block_tokens` and `Code::compute_block_code_tokens` are removed
  (the block has no token list of its own any more).

### Fixed: readable text on the accent fill; status badges on the computed pairs

- The text on the accent fill (`--m`, `St::TextOnAccent` on `St::BgAccent` and its hover)
  is computed like the text on the primary fill: it reads at AA in every built-in palette
  and style (144 of 216 combinations were below). Where no text reads on both the fill and
  its hover, the accent step itself moves one shade: Nord's `--n9` goes from `#5e81ac` to
  `#5778a1`, with every accent fill (the current page, sliders, steppers, chat bubbles).
- `Badge` and `Tag` success / warning / error use the theme's computed subtle pairs
  (`BgSuccessSubtle` + `TextOnSuccessSubtle`, …) instead of the raw scale steps; the outline
  badges' text uses `TextSuccess` / `TextWarning` / `TextError`.

### Fixed: the text inks keep their order (#107)

- Default (`--k`) reads stronger than muted (`--j`), and muted stronger than faint (`--j2`),
  each by at least `rwire::theme::INK_STEP` (1.1×) on the app ground and each at AA. A
  faint ink that read stronger than muted (106 of 216 combinations) drops to the palest
  colour that still reads; muted and default only get stronger. Nord does not change; the
  default palette's muted text darkens a little (light: 4.74 → 5.26:1). Exception: the
  studio style in dark with the default palette.
