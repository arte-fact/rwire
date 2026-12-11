# rwire — status

Status maintained by the rwire group coordinator; the project index lives in the knowledge base (`pilotage/INDEX-PROJETS.md`).

## Roadmap step

Step 1 (empty the PR queue) is done. rwire is feature-frozen: it only takes changes the mcp-agents rwire front (MR !20) needs now and that block a page, through the roadmap lead (the owner, 2026-12-11):

- **up to four open PRs at a time**, each with a "Merge order" line in its description;
- **batching**: related tickets go in one PR, one commit per ticket, one `Closes #N` line per ticket.

## Main

Upstream (GitHub) main is **76030bf**. Merged since 107d9cd:

- #49 — this status at 107d9cd, the owner's standing directives.
- #51 — `.env.production` / `.env.local` untracked, `.env.example` shipped.
- #52 — downstream projects procedure (`docs/downstream.md`).
- #53 (+ #56 CI job rename) — continuous deployment of the four sites from main.
- #64 — done and superseded plans, studies and designs archived.
- #65 — stale docs updated against the code.
- #77 — audio example: each page's commands reach its own link (#67).
- #78 — stable ids on the chat, async-action and playground inputs (#68).
- #81 — todo-combined on components and tokens, ItemRef throughout (#69).
- #84 — sites: skip link, main and nav landmarks (#72).
- #91 — docs search field labelled, results close on Escape (#73).
- #102 — llama-modnitor reads its rows through ItemRef (#70).
- #103 — the text on a primary fill reads at AA in every theme.
- #104 — code blocks are labelled, keyboard-reachable regions (#75).
- #105 — `session_id` (per browser) vs `current_connection` (per tab) (#94).
- #106 — a free-CSS guard over `apps/` and `examples/` (#99).
- #108 — muted text reads at AA in every theme.
- #109 — navigation text reads at AA in every theme.
- #110 — rows read with `item_ref::<T>()`, `item_index()` kept for positional payloads (#95).
- #111 — `Router` + `outlet()` recommended, `on_route` the exception (#100).
- #112 — a size budget for the default capsule (#101).
- #113 — rwire.dev in Nord; the public headers keep only the mode toggle (part of #83).
- #114 — the skill names both `no_free_css` guards and the current counts (#74).
- #115 — the API/DX/UX audit doc (#76); its tickets are #92–#101.
- #116 — this status at c541b88.
- #117 — website content: measured figures, a compiled sample, working install (part of #82).
- #118 — design-system home: 65 components and 5 guides, a guide marker (part of #82).
- #119, #120 — docs 03, 04 and 05 match the code (part of #82).
- #121 — destructive text, the focus ring and links reach AA everywhere.
- #122 — docs 01–02 and the docs shell match the code (part of #82).
- #123 — the component pages match the components (part of #82).
- #124 — the examples gallery lists all 11 examples (part of #82).
- #125 — form fields have a 3:1 border; toggles show the invalid state.
- #126 — page title, lang and meta description on the four sites (part of #83).
- #127 — every design-system snippet compiles; `TextareaSize` exported (part of #82 and #90).
- #129 — `multi_state_pattern` takes a free port, not 19201 (test only).
- #131 — `TextareaSize` shown again in the docs.
- #130 — this status at 724d2ef.
- #128 — the `sites` deploy is automatic on main; a late pipeline never puts an older image
  back; DNS before the router (#79).
- #132 — one header and footer for the four sites; the design system takes the shared shell
  (#98, part of #83 and #80).
- #133 — the `rwire_auth` cookie gets `Secure` like the session cookie (#90); `idle_timeout`
  drives the heartbeat (dead-peer detection, floor `MIN_IDLE_TIMEOUT` = 2 s, default 60 s);
  `state_memory_limit` removed, breaking (#89).
- #134 — components accessibility: accessible names (#88), FormField ARIA (#87), Tabs and
  Pagination events and keys (#85), overlays with Escape, focus trap and focus return (#86),
  through the new lazy `a11y` runtime extension.
- #136 — below 640 px a current-site switch replaces the sites' header links (part of #83).
- #137 — P7 batch: one code block, readable on-accent text and badges, ordered inks; #107 (text
  hierarchy default > muted > faint) done (part of #83).

The #82 content audit is closed: every copy fix is merged (#117–#124, #127), and the code gaps it
found are fixed (#85–#90, in #133 and #134).

Merged before 107d9cd:

- #35 — docs: multi-state renderers and nested regions (guide, skill, pitfalls).
- #36 — `#[handler]` keeps the fn callable; bindings take `<name>_spec()`.
- #37 — small DX changes: dynamic `grid_cols(n)`, `to_static_html_and_styles`, a `Select::on_change` WebSocket test; shared storage got docs only.
- #38 — a text encoding never changes the text it carries.
- #39 — search snippets cut on char boundaries, never panic.
- #40 — client toggles first met after a connection's first render are bound.
- #41 — the accent scale gets a dark variant, so accent text reads in dark mode.
- #42 — accent text reads at AA in light mode.
- #43 — this status refreshed at 0cb41a9, waiting branches triaged against the freeze (closes #44).
- #45 — rwire-audio closes a link's input and bounds its task on every exit, page close
  included (closes #32, under the freeze exception granted by the owner on 2026-12-10).

## Open PRs

Up to four at a time. Each description carries a "Merge order" line.

| PR | Ticket | Subject | Merge order |
|---|---|---|---|
| this one | — | this status update | independent |

## Queue (branches ready, PR opened as a slot frees)

Empty.

## Deploy

rwire.dev is live. Every merge to main that touches a site path deploys the four sites
automatically (#53, #56, #128); `deploy/README.md` gives the ordering rules, the fail-opens and
the recovery (`rollback` job).

## Waiting for the owner

Undecided; nothing starts on them without the owner's go.

- #57 — publish rwire 0.1 on crates.io and announce.
- API changes from the #76 audit, beyond the freeze: #93 (persistence by derive), #92 (handlers
  read the connection's own state), #96 (one form system), #97 (typed app configuration).
- #58 — deduplicate the component catalog, the app header/footer and the form-control trio
  (header/footer done in #132).
- #59 — highlight HTML and Markdown code blocks.
- #60 — a Code of Conduct.
- #61 — vim mode: its docs-site page.
- #62 — scroll: restore the position on back/forward; optional `SCROLL_TO` opcode.
- #63 — accessibility checklist for the sites.


## Standing directives (the owner, 2026-12-11)

1. **Idle-time backlog**, when the queue is empty:
   - docs cleanup: superseded docs move to an archive folder with a one-line reason; nothing
     is deleted;
   - guidelines conformance audit of the apps and sites;
   - API/DX/UX audit against the original vision: a short doc, and each optimisation it
     finds becomes a ticket for the owner.
2. **Downstream projects** (#46): keep an inventory of the projects that use rwire, check
   every change against them, and open update MRs or issues in each after a release.
3. **Continuous deployment** of the rwire sites to raptors (#47).

## Waiting branches (no PR; 1 to 5 unique commits each)

Triaged at 84e2256; re-check (merge-tree) before reviving. None of their content is
on main; none is deleted. Verdicts are measured against the feature freeze (provisional,
set by the coordinator). Merge results come from `git merge-tree` and
throwaway merges, not real rebases.

Keep; rebase when the front needs it:

- `feat/on-connect` (2 commits) — an `on_connect(ctx)` hook with `ctx.identity()`, to start a per-user task (gap 3). Porting cost: 22 errors, all in `tests/lifecycle.rs`, caused by #36 (11 handler calls `x()` become `x_spec()`, one `handler_id` on `()`), plus a conflict in `.claude/skills/rwire/SKILL.md` (now a symlink to `skills/rwire`). Mechanical, one file.
- `fix/login-next-base-path` (2 commits) — the login `next` includes `base_path`; `serve_metrics(false)` turns `/metrics` off (gap 10, and the `/metrics` option of gap 9). Merges clean, `delegated_auth` and lib tests pass.

Parked, not rebased, until the freeze lifts or a page needs it:

- `feat/outlet-guard-opt-out` (1 commit) — `outlet_guard(false)` for an outlet shown conditionally. Merges with one conflict (`.claude/skills/rwire/SKILL.md`, now a symlink to `skills/rwire`); compile unverified.
- `fix/review-minors` (5 commits) — SQLite writes on the blocking pool, a failed `accept()` no longer stops the server, `TCP_NODELAY` upstream, tests on port 0. Merges clean, `integration` and `router_outlet` tests pass. Revive first: "a failed `accept()` no longer stops the server" (robustness).
- `feat/markdown-frontmatter-extra` (1 commit) — free front-matter keys and simple lists (asked by news). One conflict, a `pub use` line in `rwire-markdown/src/lib.rs`; `rwire-markdown` tests pass once resolved.

`feat/components-styling` is merged (PR #21, 7fa7002).

## mcp-agents front gaps

From §5 of the rwire trial notes (MR !20):

| Gap | Subject | Status |
|---|---|---|
| 1 | optional SQLite persistence (`persist` feature) | fixed in #12 |
| 2 | multi-state renderers | fixed in #34; study `docs/archive/multi-state-renderers.md` kept as the design record |
| 3 | connection hook with the identity (`on_connect`) | waiting branch `feat/on-connect` |
| 4, 5, 8 | short 404, favicon, capsule `<title>`/gzip | fixed in #16 |
| 6, 7, 11, 12, 13 | textarea field, style order, disabled reasons, button tooltip, Nord dark contrast | merged in #21 |
| 9 | delegated auth hardening, `/metrics` behind the gate | fixed in #15 |
| 10 | login `next` ignores `base_path` | waiting branch `fix/login-next-base-path` |

## Process

Changelog fragments in `changelog.d/`; never push to `main`; merges by the owner only.
Agents on office push their own branches and open draft PRs.
PRs state their downstream impact. No state labels on GitHub: tickets are tracked by their
open/closed state and this file.

## claw-rwire (provisional)

On tokio since claw-rwire #1; no open PR.
Checked against main da113ae (claw-rwire 46f4c5a): it never sets `state_memory_limit`, so #133
does not touch it. It does not build: `cargo check` stops on 270 errors, all from #36 (handler
calls `x()` must become `x_spec()`; E0308 `HandlerSpec` found `()`, E0061 argument counts). The
fix is the claw-rwire team's.
