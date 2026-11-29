# rwire — status

Status maintained by the rwire group coordinator; the project index lives in the knowledge base (`pilotage/INDEX-PROJETS.md`).

## Roadmap step

Step 1 (empty the PR queue) is done. rwire is feature-frozen: it only takes changes the mcp-agents rwire front (MR !20) needs now and that block a page, through the roadmap lead — one queue, one open PR at a time.

## Main

Green CI. Upstream (GitHub) main is now **9e629f1**: PR #33 (nested-region update-pass
fixes, merged as b1af31b) and PR #34 (multi-state renderers, branch
`feat/multi-state-renderers`) were merged by the owner. The GitLab branch
`fix/nested-regions-update-pass` is frozen at 8943428.

## Open PRs

- `docs/multi-state-and-nested-regions` — user guide and skill for PR #33 and PR #34
  (local branch, not pushed yet).

## Waiting branches (no PR; rebased on main by merge)

- `feat/components-styling` — gaps 6, 7, 11, 12, 13: `Field::textarea` in `Form`, last `st()` call wins, `Composer` disabled state with its reason, `Button::title` and tooltips on disabled buttons, Nord dark contrast with a WCAG test. Each has a workaround in the front.
- `feat/on-connect` — an `on_connect(ctx)` hook with `ctx.identity()`, to start a per-user task.
- `fix/login-next-base-path` — the login `next` includes `base_path`; option to turn `/metrics` off.
- `feat/outlet-guard-opt-out` — explicit opt-out for the router outlet guard.
- `fix/review-minors` — minor follow-ups from an earlier review.
- `feat/markdown-frontmatter-extra` — free extra fields in the Markdown front matter (asked by news).
- ~~`docs/multi-state-renderers`~~ — design study for multi-state renderers: **absorbed by
  `feat/multi-state-renderers` (!2)**; the study doc (`docs/multi-state-renderers.md`,
  00dd5c3) and its prototype tests are already in that branch's history, so the waiting
  branch is gone.

## mcp-agents front gaps

From §5 of the rwire trial notes (MR !20):

| Gap | Subject | Status |
|---|---|---|
| 1 | optional SQLite persistence (`persist` feature) | fixed in #12 |
| 2 | multi-state renderers | fixed in #34 (main 9e629f1); study `docs/multi-state-renderers.md` kept as the design record |
| 3 | connection hook with the identity (`on_connect`) | waiting branch `feat/on-connect` |
| 4, 5, 8 | short 404, favicon, capsule `<title>`/gzip | fixed in #16 |
| 6, 7, 11, 12, 13 | textarea field, style order, disabled reasons, button tooltip, Nord dark contrast | waiting branch `feat/components-styling` |
| 9 | delegated auth hardening, `/metrics` behind the gate | fixed in #15 |
| 10 | login `next` ignores `base_path` | waiting branch `fix/login-next-base-path` |

## Process

Changelog fragments in `changelog.d/`; never push to `main`; merges by the owner only.

## claw-rwire (provisional)

On tokio since claw-rwire #1; no open PR.
