### Changed (breaking): `#[handler]` keeps the function callable; event bindings take `<name>_spec()`

- The `#[handler]` expansion no longer replaces the annotated function with a
  zero-arg `HandlerSpec` factory. The function is emitted unchanged — a plain,
  directly callable fn whose doc comments and other attributes survive — and a
  generated `<name>_spec()` item next to it returns the `HandlerSpec` to bind at
  event sites. The `_spec()` item is public, documented API: what it returns and
  how to bind it (`.on(Ev::Click, <name>_spec())`).
- **Migration:**
  - Binding call sites: `x()` → `x_spec()` — `.on(Ev::Click, x_spec())`,
    `.on_ref(…, x_spec(), r)`, `.on_route(x_spec())`, component terminals
    (`.on_click(…)`, `.on_change(…)`, `.action(…)`, `.submit(…)`, …).
  - `use` imports must be renamed too: `use …::{close_edit, save_edit}` does not
    resolve at the binding site (E0425) — import the spec items instead:
    `use …::{close_edit_spec, save_edit_spec}` wherever the names are only used
    for bindings.
  - A user item already named `<name>_spec` now collides with the generated one
    (E0428, duplicate definition) — e.g. a hand-written `pub fn open_overlay_spec(key)`
    next to a `#[handler] fn open_overlay`. Rename the hand-written item (e.g.
    `open_overlay_spec` → `overlay_spec`) and keep binding the generated
    `open_overlay_spec()`.
  - Calls of the handler fn itself are unchanged and now work directly from
    tests: `x(&mut state)` / `x(&mut state, &ctx)`.

### Changed (breaking): an analyzed `#[handler]` body that names no state field yields an empty `ChangeSet`

- The field inference in the `#[handler]` expansion now emits
  `ChangeSet::from_fields(&[])` — an empty set, so no field-bound renderer
  re-renders — when an *analyzed* body touches no field of the state (e.g. the
  param is unused and the handler only does side effects such as
  `fn refresh(_s: &mut S) { GLOBAL.reload() }`). `ChangeSet::all()` is reserved
  for *opaque* bodies (the state passed to a function, a method call on it like
  `state.resize(..)`, captured in a closure) and for mutations hidden inside a
  macro's token stream (`write!(state.buf, …)`), which the analysis cannot
  attribute to a field.
- **Opt-out rule:** `#[handler(always)]` (see Added) makes the `ChangeSet`
  `all()` regardless of what the body names — the escape hatch for handlers
  like the `refresh` example above, whose side effect must re-render every
  region of the state. Any other `#[handler(...)]` argument is a compile error.

### Added: `#[handler(always)]` — force `ChangeSet::all()` on a handler

- Mirrors `#[renderer(always)]`: the generated `<name>_spec()` carries
  `ChangeSet::all()`, so every region of the handler's state re-renders when it
  fires, even when the analyzed body names no field. Only `always` is accepted
  as an attribute argument; anything else fails to compile with
  "unsupported #[handler(...)] attribute; only `always` is supported".

### Fixed: `_spec()` rename swept through the remaining docs; CI drift gate covers vendored extensions

- Every doc example and doc comment still showing the old-style binding call
  now shows `<name>_spec()` (the docs-site async-actions and data-display pages,
  the `StreamedContent::load_more` example, and the rest of the docs, README,
  CLAUDE.md and component docs), and the handlers docs page documents the
  migration from `x()` to `x_spec()`.
- The runtime drift gate in CI now also fails on a stale vendored *extension*
  artifact (`vim`/`map`/`push`/`audio`/`audio-worklet`/`upload` `.min.js`), not
  just `runtime.min.js` + `opcodes.ts`.
