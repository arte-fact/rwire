### Changed: `#[handler]` keeps the function callable; event bindings take `<name>_spec()`

- The `#[handler]` expansion no longer replaces the annotated function with a
  zero-arg `HandlerSpec` factory. The function is emitted unchanged — a plain,
  directly callable fn whose doc comments and other attributes survive — and a
  generated `<name>_spec()` item next to it returns the `HandlerSpec`.
- **API break:** every event-binding call site changes from `my_handler()` to
  `my_handler_spec()` (`.on(Ev::Click, my_handler_spec())`, `.on_ref(…, my_handler_spec(), r)`,
  `.action(my_handler_spec())`, imports of handler names, …). Tests can now call
  the handler directly: `my_handler(&mut state)` / `my_handler(&mut state, &ctx)`.
- The expansion moved to `libs/rwire-macros/src/handler.rs` (unit-tested there);
  `libs/rwire/tests/handler_macro.rs` pins direct callability, the spec
  registration, and the inferred `ChangeSet`. The `#[renderer]` expansion is
  unchanged on this branch (owned by `feat/multi-state-renderers`) and should get
  the same treatment.

### Added: `FileUpload` component — file picks streamed to a `#[handler]` in base64 chunks

- `rwire_components::FileUpload` renders `<input type="file" data-upload=…>` plus a
  hidden report input bound to your handler; a new lazy runtime extension
  (`upload`, built from `runtime/src/ext/upload.ts`, vendored by `npm run sync`,
  served with `ServeUpload::serve_upload()`) reads each picked file and writes
  each 16 KiB chunk as a base64 JSON envelope into the report input with a
  bubbling `change` event — the ordinary event path, so the wire format is
  unchanged. Parse chunks with `UploadChunk::from_ctx(ctx)` (`id`/`name`/`mime`/
  `size`/`index`/`chunks` + decoded `data`, `is_last()`); read failures arrive as
  `UploadError::from_ctx(ctx)`.

### Added: `ElementBuilder::grid_cols(n)` — dynamic grid column count

- Emits `grid-template-columns:repeat(n,minmax(0,1fr))` as an inline `style`
  attribute (the plain `SET_ATTR` path, not an `St` token), so any `n` works with
  no new token on the wire or in static HTML; merges with earlier `.style(..)`,
  panics on `n = 0`. For the fixed counts, `St::GridCols1..=4` remain.

### Added: public static render with an explicit state map

- `ElementBuilder::to_static_html_and_styles(&state_for)` is now `pub` (with
  `StaticStates` and `SyncedRenderer` exported from `rwire`), so tests and SSR
  code can render a tree with each synced region rendered from a supplied state
  instead of its default.

### Fixed: docs — `shared` storage documented everywhere kinds are listed; background-push recipes updated

- `docs/state-system.md` (the `#[storage(…)]` list and options), the docs-site
  `02-core-concepts/state.md` and `README.md` now list `shared` (process-global,
  one instance for the server, never persisted) with its write path
  `SharedServerState::{update_shared, update_shared_if, update_shared_changed}`
  taken via `server.shared_state()` before `run()`; `docs/state-system.md` gained
  a "Shared State" section.
- The stale background-push recipe in `docs/reactivity.md` (which recommended
  `SharedServerState::notify_all` plus a side shared lock the renderer reads) now
  uses `#[storage(shared)]` + `update_shared*`; `skills/rwire/references/recipes.md`
  §4 lists all three methods. `Select::on_change` now documents exactly what the
  handler receives (binding on the wrapper div, the selected option's `value` via
  `ctx.text()`), pinned by a test.
