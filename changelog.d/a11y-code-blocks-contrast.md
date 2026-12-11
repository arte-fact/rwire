### Fixed: code blocks are labelled, keyboard-reachable regions

The `<pre>` of a `Code` block (`rwire-components`) and of a highlighted block (`rwire-markdown`) is now a region with an accessible name, "Code (<language>)" or "Code", and `tabindex="0"`, since it scrolls horizontally (#75, accessibility item 8 of #63). `rwire_markdown::CodeLabels` gains a `code` field (default "Code") for apps that translate their words.

### Changed: the contrast tests cover the rwire website's theme

`libs/rwire-themes/tests/contrast.rs` now includes the website's theme (the default palette with the accent seeded from `#5e81ac`) next to the built-in palettes. Every pair the suite checks reads at AA with it.
