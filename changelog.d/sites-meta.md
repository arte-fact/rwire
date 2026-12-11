### Added: `CapsuleConfig::description`; the four sites have a title, a language and a description

- `CapsuleConfig::description(text)` writes `<meta name="description">` (escaped), one for the
  whole app like `title`.
- rwire.dev, docs, design and examples set `title`, `lang("en")` and `description`: no page had a
  `<title>` (the tab showed the URL) or a `lang` (WCAG 2.4.2, 3.1.1).
- The design-system, docs and examples footers say "MIT or Apache-2.0" (the licence), not
  "MIT License".
