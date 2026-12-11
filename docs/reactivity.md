# Reactivity

rwire is a **state-reactivity** framework. The server owns all state; the
browser is a thin renderer. You mutate state, and the framework diffs the
affected `#[renderer]` regions and patches each connected client over the binary
protocol. Per-region content-hash dedup means an unchanged render sends no bytes.

## Renderers bind to a state type

A `#[renderer]` function takes `&SomeState` and returns an `ElementBuilder`. It
is associated with `TypeId::of::<SomeState>()`. When that state type changes, the
region re-renders; regions bound to other state types are skipped.

```rust
#[renderer]
fn render_count(state: &Counter) -> ElementBuilder {
    Text::heading1(state.count.to_string()).build()
}
```

## What triggers a re-render

There are two triggers, both handled by the connection loop in
`libs/rwire/src/server.rs`:

1. **Client events.** A client event runs its `#[handler]`, which mutates state;
   the connection re-renders the regions for that handler's state type and pushes
   the diff.
2. **Broadcasts.** A `BroadcastMsg::StateChanged { key, state_type_id, changes }`
   arriving on the connection's broadcast channel re-renders the regions for
   `state_type_id` and pushes the diff. This is how state mutated **outside** a
   client event reaches the browser.

## Pushing updates from background tasks

For process-global state, declare it `#[storage(shared)]` and mutate it through
the `SharedServerState` handle taken **before `run()`** — never through a side
channel:

```rust
#[derive(State, Default)]
#[storage(shared)]
struct Metrics { polls: u64 }

let shared = server.shared_state();        // before run()
std::thread::spawn(move || loop {
    // …poll…
    shared.update_shared::<Metrics>(|m| m.polls += 1);
    // shared.update_shared_changed::<Metrics>(
    //     ChangeSet::from_fields(&[Metrics::FIELD_POLLS]), |m| m.polls += 1);
    // shared.update_shared_if::<Metrics>(|m| m.tick().then(ChangeSet::all));
    std::thread::sleep(interval);
});
```

- `update_shared::<T>(f)` mutates the single shared instance and broadcasts
  `ChangeSet::all()`; `update_shared_changed::<T>(changes, f)` broadcasts exactly
  `changes` (pair with the `FIELD_*` consts so only the renderers reading those
  fields re-render); `update_shared_if::<T>(f)` broadcasts only when `f` returns
  `Some(changes)` — the shape for a ticker that usually has nothing to do.
- All three are sync and callable from any thread. Each re-renders every
  connection subscribed to `T` and pushes the diff, exactly like a handler
  mutation; the framework owns the data, so the renderer just reads `&T`.
- (`SharedServerState::notify_all(type_id, changes)` still exists as the
  low-level primitive — it re-renders a state type on every connection without
  touching the shared cache — but shared state via `update_shared*` is the
  supported recipe: the data lives in one place the renderers already read.)

## Cross-tab sync for persisted state

For `#[storage(persisted)]` state, a handler mutation marks the cache dirty and
calls `shared.broadcast(key, type_id, changes, except_conn_id=self)`. Other
connections subscribed to that key receive the broadcast and re-render, so edits
in one tab appear in others.

## Nested renderers

Nested synced regions (a renderer inside another, even bound to a different
state) are supported via the `CREATE_SYNCED` opcode. When a parent re-renders it
re-emits each nested child with its original wrapper id, so the child keeps its
value and stays updatable — it is not destroyed by the parent clearing its
children. Verified at the protocol level by `libs/rwire/tests/nested_renderer.rs`
and end-to-end in the browser by the `examples/nested` app (bump the outer state,
confirm the inner region survives and still updates). Flat, sibling renderers
remain the simplest pattern and are fine to prefer.

## Tree-shaking

There is **no tree-shaking gap** and nothing to declare manually: the capsule ships
only the runtime and global CSS, and everything else arrives over the wire the first
time a connection uses it, deduped per connection.

- **Names** (`El`/`Ev`/`At`/`Av`, the style-token and inline style prop/value maps):
  the capsule ships them **empty**. Each `(kind, code) → name` entry is sent with the
  `MAP_DEF` opcode the first time a connection references the code
  (`ConnectionState.sent_maps`, see `map_def_prefix` in `builder.rs`).
- **CSS rules** (`.u`/`.h`/`.b` utility/pseudo/breakpoint classes): the static capsule
  ships only globals (reset, all CSS variables, theme, keyframes, composites), and each
  class rule is sent with the `STYLE_DEF` opcode the first time a connection references
  it (`ConnectionState.sent_css`, see `style_def_prefix`).

The set is therefore exact and automatic: a name or rule used only in a deeply-nested
plain helper still arrives the moment that branch first renders.

Because `sent_maps` and `sent_css` live exactly as long as the WebSocket connection (and
the client's maps and dynamic stylesheet), a hard refresh starts a fresh connection with
empty sets and re-receives every entry in the initial batch: they cannot drift.

Composites (`.c{id}`) are detected by a one-time startup analysis; their id set is
fixed there, so their CSS stays static and is never missing. The design history is in
`docs/archive/tree-shaking-redesign.md`.
