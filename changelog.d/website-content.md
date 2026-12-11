### Fixed: the website's figures, sample and links match the code

- The memory figures are measured: about 42 KB per connection on a minimal app, reproducible
  with the new `bench/conn-memory` (`node bench/conn-memory/measure.mjs`). The website and
  the scaling docs no longer claim "5,000 connections in under 4 MB" or "2–5KB/conn".
- The client size is the real one: ~12KB gzipped (runtime ~22KB) instead of "~17KB".
- The component count is the catalogue's: 65 components and 5 guides (`EntryKind`), everywhere on the website.
- The landing sample is a complete, compiled program (a test includes it), and its heading counts its lines.
- The install command names the repository (`cargo add --git …`): rwire is not on crates.io yet.
- "Browse examples" links to the examples site; the licence line says MIT or Apache-2.0.
