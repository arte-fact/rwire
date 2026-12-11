### Fixed: destructive text, the focus ring and links reach AA in every theme

- The text on the solid destructive fill (`TextOnDestructive` on `BgDestructive` and its
  hover) is computed like the primary text: the fill stays, the text moves until it reads
  at 4.5:1 (Nord soft: hover 3.94:1 light, 3.73:1 dark before).
- The focus ring (`--K`, read by `--Qf`, `RingTheme`, `RingFocus`) reaches 3:1 (WCAG non-text
  contrast) on the app, subtle, surface and raised grounds (Nord soft, light: 2.78:1 before); `MIN_UI_CONTRAST`
  is public next to `MIN_TEXT_CONTRAST`. The neon style's outline reads `--K` (it read `--n9`,
  1.6–2.9:1 in 7 palettes), and `Link` draws `RingFocus` instead of the unchecked `OutlineAccent`.
- Links (`--lk`) are also checked on the subtle ground (4.49:1 under Nord light before).
