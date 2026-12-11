# #82: website, examples gallery, and the docs/design-system shells

Audited at main 272cd8c, sites run locally.
`W` = apps/rwire-website/src/main.rs, `X` = apps/rwire-examples/src/main.rs, `D` = apps/rwire-docs/src/main.rs,
`S` = apps/rwire-design-system/src/main.rs, `C` = libs/rwire-components/src/catalog.rs.

## Measurements behind the rows

- **Client payload.** Runtime 21,652 B (8,103 B gzip). Capsule as served at `/`: 30.1–33.3 KB raw, 11.2–11.8 KB gzip
  (`curl -H 'Accept-Encoding: gzip'` on the website gives `Content-Length: 11704`).
- **Update cost.** CDP capture of WebSocket frames , release `examples/counter` on a free port.
  "+" click: 7 B up, then 30 B down plus a 2 B EVENT_ACK, the same on 3 clicks. A bare button+span app: 7 B up, 20 B + 2 B down.
- **Memory per connection.** Release build, N plain WebSocket clients from Node (fresh sessions, each receives its first render),
  VmRSS of the server process:
  - `examples/counter` (components, ssr): idle 5.4 MB, 1,000 connections 82 MB, 5,000 connections 447 MB, so about **88 KB per connection**.
  - A bare app (`el(Div)` + button + one renderer): idle 5.4 MB, 5,000 connections 216 MB, so about **42 KB per connection** (≈ 24,000 per GB).
  - Disconnected sessions keep their state for 24 h (server.rs:1373-1375), so RSS does not drop on close.
- **Design-system snippets.** All 70 catalogue snippets generated with their default props (`catalog::generate_code`) and compiled in a
  scratch crate (`use rwire::{el, El, Ev, ElementBuilder}; use rwire::style_tokens::St; use rwire_components::*;`): 12 fail, 2 more
  need an import that the snippet does not show (rows S5–S7).

## Website (rwire.dev)

| # | where | says | true (evidence) | fix |
|---|---|---|---|---|
| W1 | W:278, W:407-409, W:570 | [wrong] "~17KB" client payload (stat, feature card "~17KB Client", comparison table) | Capsule 30–33 KB raw, ~11.7 KB gzip as served; runtime alone 21.6 KB / 8.1 KB gz (measurements above) | "~12KB gzipped" (what goes over the wire) or "~32KB"; same figure in the 3 places |
| W2 | W:280 vs W:423 | [wrong] "50 Production-ready components" (stat), "65+ Components" (feature) on the same page | 65 components + 5 guide pages in `C` ENTRIES (70) | "65" in both, or derive it from `catalog().len()` minus guides |
| W3 | W:281 | [wrong] "200K+ Connections per GB RAM" | Measured ~42 KB/connection for a bare app (≈ 24K per GB), ~88 KB for the counter (≈ 11K per GB) | Drop the stat, or replace with a measured, reproducible figure ("~40 KB per connection") |
| W4 | W:419 | [wrong] "a minimal server held 5,000 live WebSocket connections in under 4 MB of RAM" | 5,000 connections on a bare app: RSS 216 MB (measurement above). No benchmark in the repo backs the claim (also scaling.md:19, see docs 04-05 row 33) | Remove, or add the measurement script to the repo and quote its result |
| W5 | W:581 | [wrong] comparison "Memory/conn 2–5KB" | ~42–88 KB measured | Use the measured figure |
| W6 | W:356, W:313-336 | [broken] "A complete app in 20 lines" | The sample is 24 lines and does not compile: `cannot find type ElementBuilder`, `cannot find value root` (scratch crate, `cargo build`). `increment` is never bound to anything | Make it the real counter: import `ElementBuilder`, add `fn root()` with a button bound to `increment_spec()`; count the lines after |
| W7 | W:259, W:619 | [broken] install command `cargo add rwire` (hero and CTA) | Not on crates.io: `GET crates.io/api/v1/crates/rwire` → "crate `rwire` does not exist"; CHANGELOG.md:9 "crates not yet published" | `cargo add --git https://github.com/arte-fact/rwire rwire` (and the same for components) until published |
| W8 | W:634, W:597 | [wrong] "Browse examples →" links to the docs quick-start | It should link to the examples site (`examples_url()`) | `.attr("href", examples_url())` |
| W9 | W:539 | [unclear] "Try \`cargo run -p chat\` and \`-p editor\`" | Plain text: the backticks show literally (screenshot www-light-1280) | Use `Code::inline` for the two commands |
| W10 | W:683 (also X:503, S, D:587) | [wrong] "MIT License." in every footer | Dual licensed MIT OR Apache-2.0 (README.md:328-341, LICENSE-MIT, LICENSE-APACHE) | "MIT or Apache-2.0" |
| W11 | W:33-35 | [unclear] cross-site URL defaults `http://0.0.0.0:900x` | The three other apps default to `http://127.0.0.1:900x` (D:37-39, S:35-37, X:31-33); `0.0.0.0` is not a browsable address on every OS | Use `127.0.0.1` like the others |
| W12 | W:570-578 vs docs comparison.md:17 | [wrong] competitor sizes disagree between sites: website LiveView 30KB / Blazor 200KB; docs "~100KB+" / "~300KB+" | Only in-repo source is docs/archive/comparative-study.md:43-48 (LiveView ~30KB, Blazor ~200KB, htmx ~14KB) | One set of figures, with its source, on both sites |
| W13 | W:575-576 | [unclear] "Update cost: LiveView 25 bytes, Blazor/htmx 100+ bytes" | No source in the repo (comparative-study.md:79-110 compares a counter but gives JSON/HTML frames, not these numbers) | Source it or drop the row |
| W14 | W:279 | OK | "~30 bytes per UI update" matches the counter capture (30 B + 2 B ack) | none |

## Examples gallery (examples.rwire.dev)

| # | where | says | true (evidence) | fix |
|---|---|---|---|---|
| X1 | X:99-147 | [stale] the gallery lists 4 examples (counter, todolist, fine-grained, todo-combined) + the design system | `examples/` holds 11: async-action, audio, chat, counter, editor, fine-grained, nested, push, router, todo-combined, todolist. Missing: async-action, audio, chat, editor, nested, push, router; chat and editor are the ones the website advertises (W:539) | Add the 7 (title, description, run command, code) |
| X2 | X:139 | [stale] "Interactive showcase of 50 rwire components" | 65 components + 5 guides (`C` ENTRIES) | "65 components" |
| X3 | X:132 | [wrong] todo-combined tags "Local Storage" | It uses `#[storage(memory)]` and `#[storage(persisted, table="todos")]` (examples/todo-combined/src/main.rs:34,121), server-side SQLite; nothing in the browser | "Persisted (SQLite)" |
| X4 | X:130 | [unclear] "using memory and persisted storage types" | True, but persistence needs the app wiring it shows (SqliteStore, persist_task: examples/todo-combined/src/main.rs:428-484) and that is the instructive part | Say "wires SQLite persistence" |
| X5 | X:432-436 | [unclear] "Code preview (first ~20 lines)" | The first 20 lines are the doc comment and imports (examples/counter/src/main.rs:1-20 ends inside the `#[theme]` fn), so no card shows a handler or a renderer | Show a chosen excerpt (state + handler + renderer), or link the full file on GitHub |
| X6 | X:213-283 | [unclear] header has Docs and Components but no Examples/Website link besides the logo | Website and docs headers carry Docs/Components/Examples; examples header has no link to the website besides the logo (other headers: same pattern) | Align the four headers (see #83) |

## Docs site shell (docs.rwire.dev)

| # | where | says | true (evidence) | fix |
|---|---|---|---|---|
| D1 | D:584-585 | [broken] footer Community links "GitHub" → `https://github.com`, "Discord" → `https://discord.gg` | Placeholders: the repo is https://github.com/arte-fact/rwire (other sites' footers, W:681); no rwire Discord exists in the repo | GitHub → the repo; remove Discord |
| D2 | D:209-221 | [broken] the header's logo link has no text: an empty `<a href=website>` (screenshot docs-light-1280: nothing at top left on desktop) | Other sites put `.text("rwire")` on it (X:225, S:252) | Add `.text("rwire")` (and it is an empty link for screen readers, see #72) |
| D3 | docs breadcrumb (screenshot) | [unclear] "Docs / getting started / Installation" | Section names come from the folder names stripped of the prefix, in lowercase (D:378) while the sidebar shows "GETTING STARTED" and the page "Installation" | Title-case the section label |

## Design system shell (design.rwire.dev)

| # | where | says | true (evidence) | fix |
|---|---|---|---|---|
| S1 | S:440 | [wrong] "70 production-ready components" | 70 entries include 5 guide pages (Three-column shell, Navigation, Tones, Canvas & fonts, Density) | Count components only (65), or "65 components and 5 guides" |
| S2 | S:467 (home cards) | [wrong] category cards count guides as components and list them first: Data Display "21 components: Tones, Text…", Navigation "10 components: Navigation, Link…", Layout lists "Canvas & fonts" | Same as S1 | Separate guides from components on the home page and in the sidebar |
| S3 | C (20 entries) | [stale] 20 entries have no doc page, so their page shows the playground and props only: chat-scroll, shell, navigation, tones, surfaces, density, composer, status-dot, streamed-content, tree-view, file-tree, split-pane, code-editor, document-view, chat-entry, chat-calls, chat-transcript, chat, typing-indicator, chip | `ls libs/rwire-components/docs` has 50 files; these slugs have no `<slug>.md` | Write the 15 component docs (the 5 guides may not need one) |
| S4 | C Button entry | [stale] Button description "primary, secondary, ghost, and destructive variants"; the playground offers no Outline intent | `ButtonIntent::Outline` / `Button::outline` exist (rc/button.rs:44-55,129); the catalogue's Intent axis has no Outline value | Add Outline to the axis and the description |
| S5 | C, generated snippet for shell and navigation guides | [broken] `Three-column shell::new().build()` and `Navigation::new().build()` | Not Rust: the guide name is used as a type (scratch compile: "expected one of … found `shell`", "cannot find type `Navigation`") | Give guide entries their own snippet (or none) |
| S6 | C, snippets for chat-scroll, streamed-content, file-tree, split-pane, code-editor, document-view, chat-entry, chat, chip | [broken] `X::new().build()` with no arguments | E0061 "this function takes 1/2 arguments but 0 were supplied" for each (e.g. `Chat::new(transcript)`, chat.rs:42) | Generate the required arguments in `generic_chain` (or a per-entry snippet) |
| S7 | C, snippets for textarea, tones, density | [broken] `TextareaSize::Sm` (not exported, lib.rs:207); `Tone::Cat(1)` and `Icon::Settings` need `use rwire::{Tone, Icon}`, not shown | scratch compile errors E0433 | Export `TextareaSize`; show the `use` line in snippets that need one |
| S8 | S ↔ README | OK | apps/rwire-design-system/README.md matches the app (routes, env vars, on_route model) | none |

## Pages covered

- rwire.dev: the single page (all 7 sections, header, footer).
- examples.rwire.dev: the single page (hero, filter, 5 cards, footer).
- docs.rwire.dev: the shell (header, sidebar, breadcrumb, search, prev/next, footer) here; the 30 Markdown pages in 82-docs-01-02.md,
  82-docs-03.md, 82-docs-04-05.md.
- design.rwire.dev: home, the component page template, the 70 generated snippets here; the 50 component docs in 82-ds-component-docs.md.
