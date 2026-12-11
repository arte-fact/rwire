---
title: Project Structure
description: Understanding the anatomy of an rwire application
order: 3
---

# Project Structure

An rwire application is a standard Rust binary crate. There is no special project layout, no config files, and no build step beyond `cargo build`.

## Typical Layout

```
my-app/
├── Cargo.toml          # rwire + tokio dependencies
├── src/
│   └── main.rs         # Server setup, state, handlers, renderers, UI
└── todo.db             # (optional) SQLite file, if you wire persisted state
```

For larger applications, split into modules:

```
my-app/
├── Cargo.toml
├── src/
│   ├── main.rs         # Server setup and root function
│   ├── state.rs        # State structs
│   ├── handlers.rs     # Event handlers
│   ├── renderers.rs    # Reactive renderers
│   └── components.rs   # Reusable UI functions
```

There is no `public/` directory, no `index.html`, no `package.json`. The server generates everything the browser needs at startup.

## The main() Function

Every rwire app starts with `Server::bind()`. The builder pattern configures the server before starting it:

```rust
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    Server::bind("127.0.0.1:9000")?
        .persist_interval(Duration::from_millis(100)) // flush rate (set before .root)
        .root(app)                                    // Root UI function (holds an `outlet()`)
        .routes(Router::new().page("/", |_| home()))  // Pages, rendered in the outlet
        .capsule_config(CapsuleConfig::new())         // fonts + capsule options
        .theme(app_theme())                           // theme (from a #[theme] function)
        .run()
        .await
}
```

- **`.persist_interval(duration)`** -- How often dirty persisted state is flushed to the store. Set this on the builder *before* `.root(...)`.
- **`.root(app)`** -- The function called to build the initial DOM for each connection. It receives no arguments and returns an `ElementBuilder`.
- **`.routes(router)`** -- The app's pages: each path renders its view in the `outlet()` of the root layout, on `Link::to()` clicks and browser back/forward, without a page reload. This is the recommended routing model; the other one, `.on_route(handler)` with a root renderer that owns the whole page, replaces it for that case only (see the [Router](/docs/05-advanced/router) page).
- **`.capsule_config(config)`** -- Configures fonts and capsule-level options. Theme and colors are set separately via `.theme()`.
- **`.theme(theme)`** -- The app theme, typically from a `#[theme]` function; drives the reactive CSS variables.

Only `.root()` and `.run().await` are required. Everything else is optional, but without `.capsule_config(CapsuleConfig::new())` the page has no global CSS (reset, theme variables).

## State Structs

State structs hold your application data. The `#[derive(State)]` macro and `#[storage(...)]` attribute control where and how state is stored.

```rust
// Memory: server-side, per-session, lost on disconnect
#[derive(State, Default)]
#[storage(memory)]
struct AppState {
    items: Vec<String>,
    filter: String,
}

// Persisted: server-side, backed by SQLite, survives restarts
#[derive(State, Default, Clone, Serialize, Deserialize)]
#[storage(persisted, table = "app", key = "session_id")]
struct UserData {
    session_id: String,
    preferences: Preferences,
}

// Shared: one process-global instance for the whole server, never persisted
#[derive(State, Default)]
#[storage(shared)]
struct Metrics {
    polls: u64,
}

```

**Memory** state is the most common choice. It lives on the server in a per-session hashmap. Use it for anything that needs server-side logic or validation.

**Persisted** state adds durability. State is still read from memory for instant access; the app wires the storage: a `SqliteStore`, the `PersistableType` of each state, `hydrate` at start and a `persist_task` that flushes dirty entries. The `todo-combined` example shows the whole wiring (`examples/todo-combined/src/main.rs`).

**Shared** state is process-global: one instance for the whole server, never persisted, re-rendered on every connection when it changes. Background tasks write it through `SharedServerState::update_shared` / `update_shared_if` / `update_shared_changed`, taken with `server.shared_state()` before `run()`.

For purely visual state like menu toggles or tab switching, use [Client Actions](/docs/05-advanced/client-actions) instead of state -- they run entirely in the browser with zero latency.

## Handlers vs Renderers

These are the two core building blocks for interactivity.

**Handlers** mutate state in response to events:

```rust
#[handler]
fn add_item(state: &mut AppState, ctx: &EventContext) {
    if let Some(text) = ctx.text() {
        state.items.push(text.to_string());
    }
}
```

- Receive `&mut State` (mutable reference)
- Optionally receive `&EventContext` for input values, item refs, form fields
- Triggered by user events (click, input, submit, etc.)

**Renderers** produce UI from the current state:

```rust
#[renderer]
fn render_items(state: &AppState) -> ElementBuilder {
    el(El::Ul).append(
        state.items.iter().map(|item| {
            el(El::Li).text(item)
        })
    )
}
```

- Receive `&State` (immutable reference)
- Return `ElementBuilder`
- Automatically re-run when their state type changes
- Placed inline in the element tree: `el(El::Div).append([render_items()])`

The framework tracks which renderers depend on which state types. When a handler mutates `AppState`, only renderers that read `AppState` are re-invoked.

## The Capsule

The "capsule" is what the browser actually receives when it requests your app's URL. It is a complete HTML page generated by the server at startup. It contains:

- **A `<style>` tag** with the global CSS (reset, theme variables, keyframes, composite classes), when the app sets `.capsule_config(..)`
- **A `<script>` tag** with the JavaScript runtime (~22KB, ~8KB gzipped)
- **WebSocket connection setup** that auto-connects and handles reconnection

The capsule is just the runtime. The element/event/attribute **name maps** start empty and the
utility/pseudo/breakpoint **CSS** is not embedded; both are delivered lazily over the WebSocket
(via `MAP_DEF` and `STYLE_DEF`) the first time a connection references them, deduped per
connection. So nothing needs declaring per app or per route, and nothing can be missing.

There is no build step. Every connected browser receives the same capsule HTML; the per-session
DOM — along with the names and CSS it uses — is then streamed over the WebSocket as binary opcodes.
See [Capsule size](/docs/05-advanced/tree-shaking).

## WebSocket Connection

The capsule JS opens a WebSocket connection as soon as it loads. The connection lifecycle:

1. **Connect** -- The JS runtime opens `ws://` (or `wss://`) to the server
2. **Initial render** -- The server calls your `root()` function and sends the full element tree as binary opcodes
3. **Events** -- User interactions (clicks, input, etc.) are sent as compact binary messages to the server
4. **Updates** -- The server runs handlers, re-renders affected regions, and sends only the changed opcodes back
5. **Reconnect** -- If the connection drops, the runtime automatically reconnects and the server re-sends the full state

Each connection (each tab) gets its own state instance. There is no shared global state by default. The session cookie lets a reconnecting tab resume the states cached for it.
