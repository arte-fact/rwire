---
title: State
description: Server-owned application state in Rust
order: 1
---

# State

```rust
use rwire::State;

#[derive(State, Default)]
#[storage(memory)]
struct Counter {
    count: i32,
    label: String,
}
```

Every rwire app starts with a state struct. Derive `State` and `Default`, pick a storage type, and you have reactive state that handlers can mutate and renderers can read.

## Storage Types

The `#[storage(...)]` attribute controls where state lives:

```rust
// Server memory -- lost on restart, good for session data
#[derive(State, Default)]
#[storage(memory)]
struct AppState { count: i32 }

// Persisted -- survives server restarts (SQLite, wired by the app)
#[derive(State, Default)]
#[storage(persisted)]
struct UserData { name: String }

// Shared -- one process-global instance for the whole server, never persisted
#[derive(State, Default)]
#[storage(shared)]
struct Metrics { polls: u64 }
```

| Storage | Location | Lifetime | Use case |
|---------|----------|----------|----------|
| `memory` | Server RAM | Per connection | Session data, counters, form input |
| `persisted` | SQLite (`SqliteStore`, wired by the app) | Across restarts | User profiles, saved documents |
| `shared` | Server RAM, one instance per process | Until restart | Server-wide live data (metrics, fleets); background tasks write it via `SharedServerState::update_shared` / `update_shared_if` / `update_shared_changed`, taken with `server.shared_state()` before `run()` |

For purely visual state (menu toggles, tab switching), use [Client Actions](/docs/05-advanced/client-actions) instead of state -- they run entirely in the browser with zero server round-trips.

## Accessing State

Handlers receive `&mut State` for writing. Renderers receive `&State` for reading. The framework manages all the plumbing -- no global singletons, no prop drilling, no context providers.

```rust
#[handler]
fn increment(state: &mut Counter) {
    state.count += 1;  // &mut -- can write
}

#[renderer]
fn render_count(state: &Counter) -> ElementBuilder {
    // & -- read-only
    el(El::Span).text(&state.count.to_string())
}
```

## Default Derive Requirement

`Default` is required because rwire creates initial state instances for new connections. Each connected client gets its own independent copy of every `memory` state. A `shared` state is the exception: one instance serves every connection, so it must never hold what a single visitor typed.

## Multiple State Types

An app can use multiple state structs with different storage types. Each handler and renderer declares which state type it operates on through its function signature:

```rust
#[derive(State, Default)]
#[storage(memory)]
struct AppState { items: Vec<String> }

#[derive(State, Default, Clone, Serialize, Deserialize)]
#[storage(persisted, table = "prefs", key = "session_id")]
struct UserPrefs { session_id: String, theme: String }
```

The framework routes events to the correct handler based on the state type in its signature. A handler takes one state. A renderer can read several states, each with its own field dependencies: see "Reading Several States" in [Renderers](/docs/02-core-concepts/renderers).
