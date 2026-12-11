### Changed: one header and footer for the four sites; `Palette::Cloth`

- rwire.dev, the docs, the design system and the examples share one header and footer
  (`apps/site-chrome`): the same links in the same order, the current site marked with
  `aria-current`, the same footer columns. The design system takes the other sites' theme
  (Nord, soft style, a light/dark toggle); its style, palette and density switches move to a
  "Preview theme" panel in its sidebar and on its home page.
- rwire-themes: `Palette::Cloth` (new public variant), so `Palette::ALL` lists every preset;
  `Palette` is now `#[non_exhaustive]`. Breaking: a `match` on `Palette` outside the crate
  needs a wildcard arm (no known consumer has one); later presets will not break it again.
