### Added: `ElementBuilder::grid_cols(n)` — dynamic grid column count

- Emits `grid-template-columns:repeat(n,minmax(0,1fr))` as an inline `style`
  attribute (the plain `SET_ATTR` path, not an `St` token), so any `n` works with
  no new token on the wire or in static HTML; merges with earlier `.style(..)`,
  panics on `n = 0`. For the fixed counts, `St::GridCols1..=4` remain. Because the
  inline style is emitted inside rwire, app-level no-free-CSS guards cannot see
  the `.style(` marker: the skill's guard guidance lists `.grid_cols(` as its own
  marker so a dynamic column count stays visible to the guard.

### Added: public static render with an explicit state map

- `ElementBuilder::to_static_html_and_styles(&state_for)` is now `pub` (with
  `StaticStates` and `SyncedRenderer` exported from `rwire`), so tests and SSR
  code can render a tree with each synced region rendered from a supplied state
  instead of its default.

### Fixed: docs — `shared` storage listed everywhere storage kinds appear; stale background-push recipes; `Select::on_change` payload

- `docs/state-system.md` (the `#[storage(…)]` list plus a new "Shared State"
  section), the docs-site `02-core-concepts/state.md` and `README.md` now list
  `shared` (process-global, one instance for the server, never persisted) with
  its write path `SharedServerState::{update_shared, update_shared_if,
  update_shared_changed}` taken via `server.shared_state()` before `run()`.
- The stale background-push recipe in `docs/reactivity.md` (which recommended
  `SharedServerState::notify_all` plus a side shared lock) now uses
  `#[storage(shared)]` + `update_shared*`; `skills/rwire/references/recipes.md`
  §4 lists all three methods.
- `Select::on_change` documents exactly what the handler receives: the binding
  is `Ev::Change` on the wrapper div, the runtime resolves the inner `<select>`
  from the event target, and the handler reads the selected option's `value` via
  `ctx.text()` (`ctx.field(..)`/`ctx.data(..)` are `None`). Pinned by a
  server-level WebSocket round-trip test that fires the change event and asserts
  the handler received the value.
