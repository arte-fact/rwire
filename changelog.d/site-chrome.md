### Changed: one header and footer for the four sites; `Palette::Cloth`

- rwire.dev, the docs, the design system and the examples share one header and footer
  (`apps/site-chrome`): the same links in the same order, the current site marked with
  `aria-current`, the same footer columns. The design system takes the other sites' theme
  (Nord, soft style, a light/dark toggle); its style, palette and density switches move to a
  "Preview theme" panel in its sidebar and on its home page.
- Breaking (rwire-themes): `Palette` gains a `Cloth` variant, so `Palette::ALL` lists every
  preset. A `match` on `Palette` needs an arm for it.
