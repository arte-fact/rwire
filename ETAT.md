# rwire — status

Status maintained by the rwire group coordinator; the project index lives in the knowledge base (`pilotage/INDEX-PROJETS.md`).

## Roadmap step

Step 1 (empty the PR queue) is done. rwire is feature-frozen: it only takes changes the mcp-agents rwire front (MR !20) needs now and that block a page, through the roadmap lead — one queue, one open PR at a time.

## Main

Upstream (GitHub) main is **0cb41a9**; CI green on that commit (`rust` and `runtime`
check runs: success). Merged by the owner since the last status:

- #35 — docs: multi-state renderers and nested regions (guide, skill, pitfalls).
- #36 — `#[handler]` keeps the fn callable; bindings take `<name>_spec()`.
- #37 — small DX changes: dynamic `grid_cols(n)`, `to_static_html_and_styles`, a `Select::on_change` WebSocket test; shared storage got docs only.
- #38 — a text encoding never changes the text it carries.
- #39 — search snippets cut on char boundaries, never panic.
- #40 — client toggles first met after a connection's first render are bound.
- #41 — the accent scale gets a dark variant, so accent text reads in dark mode.
- #42 — accent text reads at AA in light mode.

## Open PRs

This ETAT refresh (`docs/etat-refresh`), as a draft. Queue, one open PR at a time:

1. This ETAT refresh.
2. The #32 fix (`fix/audio-page-closed-closes-queue`), opened once this PR is merged or closed.

The doc-reader team has nothing queued.

Issue #32 (rwire-audio: `page_closed` leaves the link queue open): exception to the
freeze granted by the owner on 2026-12-10; the fix is ready and cross-reviewed on its branch.

## Waiting branches (no PR; 1 to 5 unique commits each, 152 commits behind main)

Triaged against 84e2256 (#41 and #42 since then touch only the theme): none of their content is on main; none is deleted. Verdicts are
measured against the feature freeze (provisional, set by the coordinator). Merge results
come from `git merge-tree` and throwaway merges, not real rebases.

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
| 2 | multi-state renderers | fixed in #34; study `docs/multi-state-renderers.md` kept as the design record |
| 3 | connection hook with the identity (`on_connect`) | waiting branch `feat/on-connect` |
| 4, 5, 8 | short 404, favicon, capsule `<title>`/gzip | fixed in #16 |
| 6, 7, 11, 12, 13 | textarea field, style order, disabled reasons, button tooltip, Nord dark contrast | merged in #21 |
| 9 | delegated auth hardening, `/metrics` behind the gate | fixed in #15 |
| 10 | login `next` ignores `base_path` | waiting branch `fix/login-next-base-path` |

## Process

Changelog fragments in `changelog.d/`; never push to `main`; merges by the owner only.
Agents on office push their own branches and open draft PRs.

## claw-rwire (provisional)

On tokio since claw-rwire #1; no open PR.
