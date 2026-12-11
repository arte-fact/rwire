### Fixed: the getting-started and core-concepts docs match the code

- Install from the repository (`rwire = { git = "https://github.com/arte-fact/rwire" }`,
  `cargo add --git …`): rwire is not on crates.io yet.
- Sizes: ~22KB runtime (~8KB gzipped), ~30–33KB capsule with global CSS; the global CSS needs
  `.capsule_config(..)`.
- Memory state is kept 24 h after a disconnect; persisted state is SQLite, wired by the app.
- The wire: click ≈ 7 bytes, a counter update ≈ 18–24 bytes (the region re-sent) + a 2-byte ack,
  session symbols take 2 bytes, `STYLE_DEF` carries an order, names arrive by `MAP_DEF` (no
  tree-shaking), the pseudo-class rule example is `.h0u774:hover`.
- Docs site: the header's logo link has its text, the breadcrumb section is title-cased, the
  footer's GitHub link is the repository and the placeholder Discord link is gone.
- README: "65 components + 5 guides" (the catalogue's `EntryKind`) instead of "90+ components".
