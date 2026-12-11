# Archived docs

Plans, studies and designs whose work is done, superseded, or carried by a ticket. They are
kept as history and never deleted; the code and the current docs are the reference. Moved
here for #54 (main 3764ea3); open work was moved to tickets first.

- `AUDIT_ROADMAP.md`: audit remediation, 15/16 items done; the open L6 deduplication is #58 (AUDIT_ROADMAP.md:24-32, :360).
- `PWA_ROADMAP.md`: PWA support, 10/10 items done (PWA_ROADMAP.md:23-27; `libs/rwire/src/pwa.rs`).
- `RELEASE_ROADMAP.md`: release engineering, 28/28 phases closed; publishing is #57, HTML/Markdown highlighting #59, the Code of Conduct #60 (RELEASE_ROADMAP.md:13, :22-26, :84-92).
- `api-dx-audit.md`: API/DX/UX audit of #76 (PR #115), written against main 2308273; the
  freeze-compatible items are merged (#105, #106, #110, #111, #112) and its last open one, #98,
  shipped as `apps/site-chrome` (a77a1a3); the remaining API changes are #92, #93, #96, #97.
- `async-action-design.md`: implemented (`libs/rwire/src/actions.rs`, `examples/async-action`).
- `chat-component-design.md`: implemented as the `ChatItem` trait (`libs/rwire-components/src/chat_item.rs:164`; RELEASE_ROADMAP F7).
- `comparative-study.md`: superseded by the public `apps/rwire-docs/docs/05-advanced/comparison.md` (its own note, :3-6).
- `docs-upgrade-roadmap.md`: implemented: SVG namespace (`runtime/src/executor.ts:79`), router and URL push (`libs/rwire/src/router.rs`, `runtime/src/router.ts`).
- `file-editor-design.md`: implemented as `libs/rwire-editor` (its title: IMPLEMENTED 2026-07-07).
- `multi-state-renderers.md`: shipped in PR #34 (9e629f1); kept as the design record; the guide is `apps/rwire-docs/docs/02-core-concepts/renderers.md`.
- `routing-study.md`: superseded: route-aware tree-shaking was replaced by lazy `STYLE_DEF`/`MAP_DEF` delivery (`libs/rwire/src/builder.rs:220,302`); the router is `libs/rwire/src/router.rs`.
- `scroll-handling.md`: implemented except back/forward restoration and the optional `SCROLL_TO` opcode, both in #62 (`runtime/src/router.ts`, `runtime/src/hash.ts`, `runtime/src/index.ts:13`).
- `skill-rwire-findings.md`: folded into `skills/rwire/references/pitfalls.md` (9ea8959; PR #28).
- `theming-study.md`: implemented: ThemeStyle presets and seed palettes (`libs/rwire/src/theme.rs:104`, `libs/rwire/src/tokens/palette.rs:78`).
- `tree-shaking-redesign.md`: implemented as lazy delivery (`STYLE_DEF` 0x87, `MAP_DEF` 0x88 in `libs/rwire/src/protocol/opcodes.rs:247,255`; `libs/rwire/tests/lazy_css.rs`), despite its "planned" header.
- `vim-mode-design.md`: M1–M3b done (`runtime/src/ext/vim.ts`, `runtime/e2e/editor.mjs`); the docs-site page (M4) is #61.
- `website-study.md`: gap analysis that fed the website roadmap; the sites shipped (`apps/rwire-website`, `apps/rwire-docs`, `apps/rwire-design-system`, `apps/rwire-examples`).
- `website-roadmap/README.md`: website plan, "SHIPPED" (its status, :3-9).
- `website-roadmap/01-foundation.md`: phase 1 shipped (website-roadmap/README.md:31).
- `website-roadmap/02-components.md`: phase 2 shipped (website-roadmap/README.md:32).
- `website-roadmap/03-landing-page.md`: phase 3 shipped (website-roadmap/README.md:33).
- `website-roadmap/04-documentation.md`: phase 4 shipped (website-roadmap/README.md:34).
- `website-roadmap/05-polish.md`: phase 5 shipped (website-roadmap/README.md:35); its accessibility checklist (:112-124) is #63.
