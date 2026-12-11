# #82: content audit of the four sites against main (272cd8c)

All four sites run locally from main (`target/debug/rwire-{website,docs,design-system,examples}`), checked page by page.
Code samples were compiled in scratch crates outside the repo; numbers were measured (method in 82-sites-shell.md).

## Where the rows are

| File | Scope | Rows |
|---|---|---|
| 82-sites-shell.md | rwire.dev (whole page), examples.rwire.dev (whole page), the docs and design-system shells, the 70 generated design-system snippets | 13 website, 6 examples, 3 docs shell, 8 design system |
| 82-docs-01-02.md | docs: getting-started (3 pages), core-concepts (7 pages); every sample compiled, quick-start run end to end | 21 |
| 82-docs-03.md | docs: components (6 pages) + coverage gap vs the catalogue | 20 + 16 coverage rows |
| 82-docs-04-05.md | docs: theming (6 pages), advanced (8 pages) | 40 |
| 82-ds-component-docs.md | design.rwire.dev: the 50 component doc pages (`libs/rwire-components/docs/*.md`) | 47 |

Coverage: every page of the four sites is covered (website 1, examples 1, docs 30 pages + shell, design system home +
70 entry pages: 50 with a doc page, 20 without, listed in S3). Nothing was skipped.

## The ten that matter most

1. **Memory claims are wrong by an order of magnitude or more.** Measured: ~42 KB per connection for a bare app, ~88 KB for
   the counter (release build, 5,000 live connections; RSS 5.4 MB → 216 MB / 447 MB). The sites say "5,000 connections in
   under 4 MB", "2–5KB/conn", "200K+ connections per GB" (website W3–W5, docs scaling.md:19). No benchmark in the repo backs them.
2. **The install command does not work.** `cargo add rwire` / `rwire = "0.1"`: the crate is not on crates.io (website hero and
   CTA, install.md, quick-start.md).
3. **The size figure is stale everywhere.** "~17KB" (website ×3, comparison.md, tree-shaking.md) and "~13KB runtime" (project-structure.md,
   comparison.md, libs/rwire/Cargo.toml description). Real: 21.6 KB runtime (8.1 KB gz); 30–33 KB capsule (~11.7 KB gz as served).
4. **The landing page's "complete app in 20 lines" does not compile** (no `ElementBuilder` import, no `root`) and binds nothing.
5. **Twelve of the 70 design-system code snippets do not compile** (two guide pages print `Three-column shell::new()`; nine components
   omit required constructor arguments; `TextareaSize` is not exported). Six component doc pages call `.build()` after `on_click`/`on_change`.
6. **Documented behaviour that does not exist:** Tabs and Pagination bind no events (clicks do nothing, docs show handlers);
   `Pagination::max_visible` is never read; Modal/Drawer have no Escape or focus trap; FormField claims `aria-describedby`;
   `ServerConfig::idle_timeout` and `state_memory_limit` are listed as guard rails but nothing enforces them.
7. **Theming docs describe the removed design:** `data-theme` selectors, "no runtime accent switching", tree-shaken CSS layers,
   wrong variable names (`--l` is text-high, not text-muted; same error in CLAUDE.md).
8. **Session lifetime is wrong:** docs say 5 minutes; the code keeps disconnected sessions 24 h (server.rs:1373).
9. **The examples gallery shows 4 of the 11 examples.** Chat and editor, which the website advertises, are missing.
10. **Counts disagree:** 50 (website stat, examples, docs overview), "65+" (website feature), 70 (design-system home, which counts guides).
    True: 65 components + 5 guides.

## Proposed fix PRs (one at a time, in this order)

Each PR that changes something visible carries before/after screenshots.

1. **website**: W1–W13: figures, the sample, the install line, the links, the licence line. Needs one decision first (below).
2. **docs 01–02**: rows of 82-docs-01-02.md + the docs shell rows D1–D3.
3. **docs 03**: rows of 82-docs-03.md; the coverage gap as a follow-up (new sections for the 9 unmentioned components).
4. **docs 04–05**: rows of 82-docs-04-05.md (+ the `--l` row in CLAUDE.md).
5. **design system**: S1–S7: counts, guides apart from components, the snippet generator (with a test that the 70 default snippets compile, so this can't drift again).
6. **component docs**: the rows of 82-ds-component-docs.md + the 15 missing component doc pages.
7. **examples gallery**: X1–X5: the 7 missing examples, the counts, the tags, and a useful code excerpt.

Copy fixes only. Where the docs describe behaviour the code lacks, the PR makes the docs say the truth, and the
code gap goes to a separate ticket (list below) unless the coordinator decides otherwise.

## Code gaps found (not docs; for separate tickets)

- Tabs and Pagination have no event API; `Pagination::max_visible` is unused; on page 1 the current page is not rendered (82-ds-component-docs.md rows 30–32, 36).
- Modal, Drawer, DropdownMenu: no Escape, no focus trap, no `aria-expanded` on the trigger.
- `TextareaSize` not re-exported (lib.rs:207).
- No accessible name: CopyButton (icons only); Tag remove button ("×"); the Avatar image div (`aria-label` without `role="img"`).
- Toast uses `role=alert` while the docs promise `status`.
- `ServerConfig::idle_timeout` and `state_memory_limit` exist but are never read.
- The `rwire_auth` cookie never gets `Secure` behind an HTTPS proxy (the session cookie does).
- FormField: no `aria-describedby` / `aria-invalid` link between the input and its error.
- libs/rwire/Cargo.toml `description` says "~13KB runtime".

Overlap: #72 (skip link, landmarks) covers the docs' empty logo link only partly (D2 is a missing text, a one-line fix); #80 (inline
styles to St) covers the `font-family:'Quicksand'` inline styles in all four headers, so the PRs above do not touch them.

## Decision

Memory figures (W3–W5, scaling.md:19): decided **(a)**. Replace them with the measured figures (~42 KB per connection for a
bare app, ~88 KB for the counter), state the method, and commit the measurement script so every number can be reproduced.
