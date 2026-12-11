# rwire — status

Status maintained by the rwire group coordinator; the project index lives in the knowledge base (`pilotage/INDEX-PROJETS.md`).

## Roadmap step

Step 1 (empty the PR queue) is done. rwire is feature-frozen: it only takes changes the mcp-agents rwire front (MR !20) needs now and that block a page, through the roadmap lead — one queue, **up to four open PRs at a time**, each stating its merge order in its description (the owner, 2026-12-11).

## Main

Upstream (GitHub) main is **feead26**; CI green on that commit (`rust` and `runtime`
check runs: success). Merged since 107d9cd:

- #49 — this status at 107d9cd, the owner's standing directives.
- #51 — `.env.production` / `.env.local` untracked, `.env.example` shipped.
- #52 — downstream projects procedure (`docs/downstream.md`).
- #53, #56 — continuous deployment of the four sites from main.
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
| #110 | #95 | rows read with `item_ref::<T>()`, `item_index()` kept for positional payloads | any order |
| #111 | #100 | `Router` + `outlet()` recommended, `on_route` the exception (draft: re-check) | any order |
| #112 | #101 | a size budget for the default capsule | any order; a PR that grows the capsule past it raises it |

## Queue (branches ready, PR opened as a slot frees)

In this order:

1. This status update.
2. #74 — skill drift fixes.
3. #76 — the API/DX audit doc (its optimisations are tickets #92–#101).
4. #82 docs copy fixes, one PR each: docs 03 (components pages), docs 04–05 (theming and
   advanced), the component pages (`libs/rwire-components/docs`), and the examples gallery.
   Docs 01–02 + docs shell + README, the website and the design-system counts are the design
   teammate's.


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

## Waiting branches (no PR; 1 to 5 unique commits each, 162 commits behind main)

Triaged against 84e2256. Merged since then: #41 and #42 (theme), #43 (ETAT) and #45
(rwire-audio); none of them touches the waiting branches' files. None of their content is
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
