# rwire State System

Technical reference for rwire's state management tiers: Memory, Persisted, and Shared.

## Overview

rwire provides several storage strategies for state, each optimized for different use cases:

| Storage | Location | Survives Refresh | Survives Restart | Use Case |
|---------|----------|------------------|------------------|----------|
| **Memory** | Server RAM | No | No | Session data, computed views |
| **Persisted** | SQLite + RAM | Yes | Yes | User data, preferences, documents |
| **Shared** | Server RAM, one instance for the whole process | No | No | Server-wide live data (metrics, fleets, presence) |

All of them use the same `#[derive(State)]` macro with a `#[storage(...)]` attribute:

```rust
use rwire::State;

#[derive(State, Default)]
#[storage(memory)]
struct SessionState { user_id: Option<u64> }

#[derive(State, Default)]
#[storage(persisted, table = "todos")]
struct TodoState { items: Vec<TodoItem> }

#[derive(State, Default)]
#[storage(shared)]   // table = "<StructName>" by default
struct Metrics { polls: u64 }
```

Instant client-side feedback (toggles, mirrors of an input) does not need a state tier:
it uses client actions and live bindings (`docs/reactivity.md`, and
`apps/rwire-docs/docs/05-advanced/client-actions.md`).

## Memory State

Memory state lives in server RAM, one copy per WebSocket connection.

### How It Works

```
User Action → WebSocket → Server Handler → State Mutation → WebSocket → DOM Update
     (~10-50ms round-trip)
```

1. **Connection**: Each WebSocket gets its own `ConnectionState` with state instances
2. **Events**: Browser sends event to server via binary protocol
3. **Handler**: Server executes Rust handler, mutates state
4. **Update**: Server sends DOM diff back to browser

### Best For

- Complex business logic
- Validation requiring server data
- State derived from server-side computations
- Session-scoped data (login state, permissions)

## Persisted State

Persisted state combines in-memory performance with SQLite durability.

### Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                         SERVER PROCESS                          │
├─────────────────────────────────────────────────────────────────┤
│  SharedServerState (Arc)                                        │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │  shared_cache: HashMap<"table:session_id", State>         │  │
│  │  dirty_keys: HashSet<String>  ← pending writes            │  │
│  └───────────────────────────────────────────────────────────┘  │
│           │                              ▲                       │
│           │ background task              │ handler mutation      │
│           ▼                              │                       │
│  ┌─────────────────┐          ┌──────────┴─────────┐            │
│  │  persist_task   │          │  WebSocket Handler │            │
│  │  (100ms loop)   │          │  1. mutate cache   │            │
│  └────────┬────────┘          │  2. mark dirty     │            │
│           │                   │  3. return (~1ms)  │            │
│           ▼                   └────────────────────┘            │
│  ┌─────────────────┐                                            │
│  │     SQLite      │                                            │
│  └─────────────────┘                                            │
└─────────────────────────────────────────────────────────────────┘
```

### Key Properties

1. **Memory-first**: Handlers mutate RAM, return immediately (~1ms)
2. **Background persistence**: Dirty keys written to SQLite every 100ms
3. **Session-scoped**: State keyed by `table:session_id`
4. **Hydration**: State loaded from SQLite at server startup

### Session Persistence

Sessions are maintained via HTTP cookies:

```
First Visit:
  Browser → GET / → Server generates session ID
  Server → Set-Cookie: rwire_sid=abc123 (HttpOnly, 1 year)
  Browser → WebSocket with Cookie header
  Server → Uses session_id for state keying

Page Refresh:
  Browser → GET / with Cookie → Server finds existing session
  Browser → WebSocket with Cookie → Same session_id
  Server → Loads state from shared_cache (keyed by session)
```

### Data Flow

```
STARTUP
  SQLite ──hydrate──► shared_cache

HANDLER (instant)
  1. shared_cache.write(key, state)   ← RAM mutation
  2. dirty_keys.insert(key)           ← mark for persist
  3. return to client                 ← done (~1ms)

BACKGROUND TASK (async, every 100ms)
  for key in dirty_keys.drain():
      db.save(key, shared_cache.get(key))

SHUTDOWN
  flush all dirty_keys synchronously
```

### Best For

- User preferences and settings
- Document/content storage
- Shopping carts
- Any data that should survive restarts

## Shared State

Shared state is **process-global**: exactly one instance exists for the whole
server (not one per connection like `Memory`), and it is **never persisted**
(unlike `Persisted`). Every connection that renders it is subscribed and
re-rendered when it changes. Use it for server-wide live data — metrics a
background task polls, a fleet snapshot, presence.

```rust
#[derive(State, Default)]
#[storage(shared)]            // or #[storage(shared, table = "metrics")]
struct Metrics { polls: u64 }
```

Handlers mutate it like any other state (`&mut Metrics`). Code *outside* a
connection — a background task, a poller — writes it through the
`SharedServerState` handle taken **before `run()`**:

```rust
let shared = server.shared_state();          // before run()
std::thread::spawn(move || loop {
    // ... poll ...
    shared.update_shared::<Metrics>(|m| m.polls += 1);            // broadcast ChangeSet::all()
    // shared.update_shared_changed::<Metrics>(ChangeSet::from_fields(&[Metrics::FIELD_POLLS]), |m| …);
    // shared.update_shared_if::<Metrics>(|m| m.tick().then(ChangeSet::all));  // broadcast only on change
    std::thread::sleep(Duration::from_secs(1));
});
```

- `update_shared::<T>(f)` mutates and broadcasts `ChangeSet::all()`.
- `update_shared_changed::<T>(changes, f)` mutates and broadcasts exactly `changes` — pair with the
  `FIELD_*` consts the `State` derive emits so only the renderers reading those fields re-render.
- `update_shared_if::<T>(f)` lets `f` decide: return `Some(changes)` to broadcast, `None` to leave
  every connection untouched (ideal for a ticker that usually has nothing to do).
- All three are synchronous and callable from any thread; each re-renders every subscribed
  connection, exactly like a handler mutation.

## Fine-Grained Reactivity

rwire uses compile-time bitmasks for efficient change tracking.

### How It Works

Each state struct gets field IDs (0-63):

```rust
#[derive(State, Default)]
#[storage(memory)]
struct Counter {
    count: i32,      // FIELD_COUNT = 0
    name: String,    // FIELD_NAME = 1
}
```

Handlers declare which fields they change:

```rust
#[handler]
fn increment(state: &mut Counter) {
    state.count += 1;
    // Macro generates: ChangeSet::from_fields(&[Counter::FIELD_COUNT])
}
```

Renderers declare which fields they depend on:

```rust
#[renderer]
fn render_count(state: &Counter) -> ElementBuilder {
    el(El::Span).text(&state.count.to_string())
    // Macro generates: RendererDeps::from_fields(&[Counter::FIELD_COUNT])
}

#[renderer]
fn render_name(state: &Counter) -> ElementBuilder {
    el(El::Span).text(&state.name)
    // Macro generates: RendererDeps::from_fields(&[Counter::FIELD_NAME])
}
```

### Update Logic

After a handler runs, only matching renderers update:

```rust
// ChangeSet { mask: 0b01 } from increment_spec()
// RendererDeps { mask: 0b01 } for render_count → UPDATE
// RendererDeps { mask: 0b10 } for render_name  → SKIP
```

Check is a single bitwise AND: `(deps.mask & changes.mask) != 0`

## API Reference

### Derive Macro

```rust
#[derive(State)]
#[storage(memory | persisted | shared, table = "name")]
struct MyState { ... }
```

Options:
- `memory` - Server RAM, one copy per connection (default if omitted)
- `persisted` - SQLite-backed, requires `table = "name"`
- `shared` - One process-global instance for the whole server, never persisted;
  background tasks write it via `SharedServerState::update_shared` /
  `update_shared_if` / `update_shared_changed` (see "Shared State" above)

### Handler Macro

```rust
#[handler]
fn my_handler(state: &mut MyState) {
    // Mutations here
}

#[handler]
fn with_context(state: &mut MyState, ctx: &EventContext) {
    // Access event data via ctx
}
```

### Renderer Macro

```rust
#[renderer]
fn my_renderer(state: &MyState) -> ElementBuilder {
    el(El::Div).text("...")
}
```

### EventContext

Available in handlers for event metadata (`libs/rwire/src/state.rs`):

```rust
ctx.text()               // Text payload (input value), Option<&str>
ctx.field("name")        // A form field, Option<&str>
ctx.data("key")          // A data-* attribute of the target, Option<&str>
ctx.item_ref::<T>()      // ItemRef for list items
ctx.param_bytes()        // Param bytes bound with spec.with_param_bytes(..)
ctx.navigate("/path")    // Push a URL and run the route handling
ctx.identity()           // The delegated-auth identity, if any
```

## Example: Multi-Storage Todo

```rust
use rwire::{handler, State};

#[derive(Default, Clone)]
struct TodoItem {
    text: String,
    done: bool,
}

// UI state - one copy per connection
#[derive(State, Default)]
#[storage(memory)]
struct UiState {
    show_completed: bool,
}

// Session state - server validation
#[derive(State, Default)]
#[storage(memory)]
struct DraftState {
    input_text: String,
}

// Persistent data - survives restarts
#[derive(State, Default)]
#[storage(persisted, table = "todos")]
struct TodoState {
    items: Vec<TodoItem>,
}

#[handler]
fn toggle_show_completed(state: &mut UiState) {
    state.show_completed = !state.show_completed;
}

#[handler]
fn update_draft(state: &mut DraftState, ctx: &EventContext) {
    state.input_text = ctx.text().unwrap_or_default().to_string();
}

#[handler]
fn add_todo(state: &mut TodoState, ctx: &EventContext) {
    let text = ctx.text().unwrap_or_default().to_string();
    if !text.is_empty() {
        state.items.push(TodoItem { text, done: false });
    }
}
```

## Configuration

Persisted state needs the `persist` feature (on by default) and a SQLite store, hydrated
before `run()` and flushed by a background task (the full version, with a child table, is
`examples/todo-combined`). This snippet and the multi-storage example above compile as
written, with a `build_app()` root function added:

```rust
use rwire::persist::SqliteStore;
use rwire::{persist_task, Server};
use std::sync::Arc;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let store = SqliteStore::new("./app.db")?;
    // store.register(PersistableType { .. }) for each persisted type, then:
    store.ensure_schema()?;

    let mut server = Server::bind("127.0.0.1:9000")?
        .persist_interval(Duration::from_millis(100))
        .root(build_app);

    let shared = server.shared_state();
    shared.hydrate(&store)?;
    let (persist_shared, persist_store) = (Arc::clone(&shared), store.clone());
    tokio::spawn(async move { persist_task(persist_shared, persist_store).await });

    server.run().await
}
```
