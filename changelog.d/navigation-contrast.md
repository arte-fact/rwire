### Fixed: navigation text reads at AA (selected rows, breadcrumbs, tabs, timestamps)

- TreeView's selected row sits on the subtle accent pair (`BgAccentSubtle` + `TextAccent12`),
  the treatment the design-system sidebar uses, instead of accent text on the solid accent
  (1.75:1 in the docs sidebar under Nord, light).
- `--n12` (`St::TextAccent12`) is now also checked on the selected-row ground `--n0`; the
  rwire-themes contrast test covers the pair for every built-in theme (44 failing before).
- Breadcrumb, Tabs and FormField use `TextMuted` instead of `TextMedium`; chat timestamps,
  CodeEditor line numbers, the Pagination ellipsis and the Composer hint use `TextFaint`
  instead of `TextLow`. `TextMedium`/`TextLow` read the raw neutral scale (`--N9`/`--N8`),
  which ignores the palette (2.3–2.6:1 under Nord).
