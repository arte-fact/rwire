# rwire — status

Status maintained by the rwire group coordinator; the project index lives in the knowledge base (`pilotage/INDEX-PROJETS.md`).

## Roadmap step

Step 1 (empty the PR queue) is done. rwire is feature-frozen: it only takes changes the mcp-agents rwire front (MR !20) needs now and that block a page, through the roadmap lead — one queue, one open PR at a time.

## Main

Upstream (GitHub) main is **84e2256**; CI green on that commit (`rust` and `runtime`
check runs: success). Merged by the owner since the last status:

- #35 — docs: multi-state renderers and nested regions (guide, skill, pitfalls).
- #36 — `#[handler]` keeps the fn callable; bindings take `<name>_spec()`.
- #37 — small DX changes (dynamic `grid_cols(n)`, public static render with states, shared-store helpers).
- #38 — a text encoding never changes the text it carries.
- #39 — search snippets cut on char boundaries, never panic.
- #40 — client toggles first met after a connection's first render are bound.

## Open PRs

None on GitHub. Queue order, agreed with the doc-reader coordinator:

1. doc-reader's `fix/accent-scale-in-dark-mode`.
2. This ETAT refresh (`docs/etat-refresh`).
3. The #32 fix.
4. doc-reader's light-mode contrast fix (games/doc-reader-opus#14).

Steps 3 and 4 can be swapped by agreement. Without a token on this machine, reviewed
branches are pushed and opened as draft PRs by Topaze.

Issue #32 (rwire-audio: `page_closed` leaves the link queue open): exception to the
freeze granted by the owner on 2026-12-10; fix in progress.

## Waiting branches (no PR; 4 to 8 unique commits each, 148 commits behind main)

Triaged against 84e2256: none of their content is on main. Verdict for all five is
**rebase and keep**; none is deleted. Merge-tree and test results differ per branch (below).

- `feat/on-connect` — an `on_connect(ctx)` hook with `ctx.identity()`, to start a per-user task (gap 3). Rebase needs porting: the skill moved to `skills/rwire`, and its tests no longer compile against the handler-spec API of #36 (`greet()` is now `greet_spec()`).
- `fix/login-next-base-path` — the login `next` includes `base_path`; `serve_metrics(false)` turns `/metrics` off (gap 10, and the `/metrics` option of gap 9). Merges clean, tests pass.
- `feat/outlet-guard-opt-out` — `outlet_guard(false)` for an outlet shown conditionally. Serves no listed gap. Rebase needs porting: the skill moved to `skills/rwire`, and `outlet_guard` lands on an `impl` that no longer matches `ServerWithRoot`, so its test does not compile.
- `fix/review-minors` — SQLite writes on the blocking pool, a failed `accept()` no longer stops the server, `TCP_NODELAY` upstream, tests on port 0. Serves no listed gap. Merges clean, tests pass.
- `feat/markdown-frontmatter-extra` — free front-matter keys and simple lists (asked by news). Serves no listed gap. Rebase: one `pub use` line in `rwire-markdown/src/lib.rs`; `rwire-markdown` tests pass after resolving it.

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
Agents on this machine have no GitHub token yet: branches are prepared and reviewed
locally, pushed once a token exists.

## claw-rwire (provisional)

On tokio since claw-rwire #1; no open PR.
