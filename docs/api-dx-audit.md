# API, DX and UX audit against rwire's original vision

Issue #76, against `main` 2308273. Every claim carries a file:line or a commit. No refactor comes
out of this doc directly: each optimisation in §4 becomes its own ticket for the owner to
prioritise.

## 1. Original intent

**The first README** (a5f0900, 2026-01-27, when the project was called wire-wasm), `README.md`:

> A WebSocket-based UI framework where the server owns all state and renders DOM via a compact
> binary protocol. The browser runs a minimal ~1.5KB JavaScript runtime […]

Its five stated benefits:
- "Tiny client footprint: ~1.5KB JavaScript runtime (tree-shaken per app)";
- "No client-side state management";
- "Rust everywhere: Write UI logic in Rust with full type safety";
- "Binary protocol";
- "Reactive updates: Only changed elements re-render".

The quick start was five items: a `#[derive(ClientState)]` struct, `Server::bind(..).root(..)`, a
builder tree, one `#[renderer]`, and two `#[handler]`s bound as `.on(Ev::Click, increment())`.

**The early design decisions** (6f8d90e, `CLAUDE.md`, "Design Decisions"):
1. server-side state, "natural fit for Rust";
2. a binary protocol with symbol interning;
3. "Tree shaking at startup".

**The developer experience as the comparative study framed it** (`docs/archive/comparative-study.md`
§5, :196-305):

> rwire defines UI entirely in Rust — there is no template language, no HTML strings, no JSX-like
> macro. Components are builder structs.

It claims type safety for UI, handlers and state (:200-206), and less boilerplate than LiveView,
Blazor and Leptos (:233-292).

**Styling** (`docs/archive/theming-study.md:381`): the goal "is not to expose more raw CSS, but to
expand the semantic vocabulary".

In short, the vision is: all state on the server, typed end to end, pure-Rust builders, a tiny
client, and a small surface (state + handler + renderer).

## 2. Current state: what a developer writes today

**State, renderer, handler.** Still the quick start's shape (`examples/counter/src/main.rs`):

```rust
#[derive(State, Default)] #[storage(memory)]           // :13-17
struct Counter { count: i32 }
#[renderer] fn render_count(state: &Counter) -> ElementBuilder { /* … */ }   // :71-76
#[handler]  fn increment(state: &mut Counter) { state.count += 1; }         // :78-81
// bound with the generated spec: Button::secondary("-").on_click(decrement_spec())  // :52-54
```

**List.** `iter_with_ref()` + `on_ref(…)` with an `ItemRef<T>`, read back with `ctx.item_ref::<T>()`
(`examples/todo-combined/src/main.rs:303-312`, the row at :324-336).

**Form.** `rwire::form` (`examples/async-action/src/main.rs:197-206`):
`Form::new().action(save_form_spec()).fields([Field::text("name").id("name").label("Name"), …])`.

**Routing.** A shell plus an outlet (`examples/router/src/main.rs:27-35`):
`Server::bind(..).root(shell).routes(Router::new().page("/", |_| home()).page("/item/:id", |p| …))`.

**Theme.** A `#[theme]` function (`apps/rwire-docs/src/main.rs:84-86`), mutated as state by
`#[handler] fn toggle_theme(theme: &mut Theme)` (`:623`).

**Multi-user.** A `#[storage(shared)]` state that every connection renders (`examples/chat/src/main.rs:53-62`), next to a
`#[storage(memory)]` state per connection (`Me`, :65-69). A handler gets one state, so `send(room:
&mut Room, ctx)` reads the author's name from a hidden form field the page renders
(`:231` `.hidden_field("name", me.name.clone())`, read at `:114-118`). CLAUDE.md "Multiplayer"
(:245-277) describes the general recipe: a token minted per connection, carried as param bytes.

**Persistence.** `#[storage(persisted, table = …)]`, plus app code for the store
(`examples/todo-combined/src/main.rs:440-496`): `SqliteStore::new`, `register(PersistableType { load_fn,
save_fn, … })`, `ensure_schema`, `hydrate`, and a spawned `persist_task`. `load_todo_state` and
`save_todo_state` are written by hand (:506, :544).

## 3. Gaps

Each gap is where the current API departs from the intent or makes a core task harder than needed.

1. **No handler access to the connection's own state.** A handler gets one state, so a
   handler on a shared state cannot read the per-connection state next to it.
   - The chat example works around it by trusting a client-supplied name
     (`examples/chat/src/main.rs:116`, sent as a hidden field at `:231`) instead of reading the
     connection's `Me` (`:65-69`). This goes against "all state on the server".
   - A connection key is reachable today, but two ids exist and the docs do not say which one to
     use. `EventContext::session_id()` (`libs/rwire/src/state.rs:603-606`) is per browser: the
     cookie, shared by every tab. `rwire::ext_socket::current_connection()`
     (`libs/rwire/src/ext_socket.rs:93`) is task-local to the page connection, so it is per tab.
     CLAUDE.md:248 still says "`EventContext` carries no session id", and the multiplayer recipe
     mints its own token instead.
2. **Persistence boilerplate.** The derive generates `SCHEMA` (`libs/rwire-macros/src/lib.rs:139-159`),
   but loading, saving, registration, hydration and the persist task stay with the app
   (`examples/todo-combined/src/main.rs:440-496`, :506-578). That is well beyond the one-line
   `#[storage(...)]` promise.
3. **Two form systems.** `rwire::form::{Form, Field}` (`libs/rwire/src/form.rs:119,393`) and
   `rwire_components::FormField` (`libs/rwire-components/src/form_field.rs:30`). An app must
   choose between them, and their id rules differ: `Field` sets an id only when asked
   (`form.rs:311-318`).
4. **Two ways to read a list item.** `item_ref::<T>()` and the untyped `item_index()`
   (`libs/rwire/src/state.rs:618-622`, "a lower-level alternative"). Apps reached for the untyped
   one (#69, #70), which weakens "typed end to end".
5. **App configuration has no API.** The four sites keep their URLs in `static mut` set once with
   `Box::leak` (`apps/rwire-docs/src/main.rs:62-65,94-97`, the same in the other three). That
   needs `unsafe` in a framework that otherwise needs none.
6. **Two routing models.** `Router` + `outlet()` (`examples/router/src/main.rs:27-35`) and an
   `on_route` handler with a root re-render (`apps/rwire-design-system/src/main.rs:120-131`, which
   explains why it avoids `Router`). Both are documented, but the choice is left to the app.
7. **Client footprint versus the first promise.** ~1.5KB (a5f0900) became a 21,652-byte runtime,
   8,140 gzipped (`libs/rwire/assets/runtime.min.js`, budget at `runtime/test/size.test.ts:33-34`),
   and a minimal capsule of about 32KB / 12KB gzipped (`examples/counter`). Lazy extensions keep
   rarely used features out (`runtime/src/ext/`), but the README's 1.5KB promise is long gone
   (now corrected by #65).
8. **Free CSS is still public API.** `.class()`, `.style()` and `Style::new` remain, and the
   `no_free_css` guard lives only in a consumer (`skills/rwire/references/components-theme.md` §5).
   The audit #66 found bypasses in four apps of this repo, and #80 adds more.
9. **Repeated app glue.** The same theme handlers (`toggle_theme` and the palette/style cycles)
   appear in all four sites (`apps/*/src/main.rs`, e.g. `apps/rwire-docs/src/main.rs:623`,
   `apps/rwire-website/src/main.rs:705`), along with the header and footer (#58).

## 4. Optimisations, ranked by impact (ties: lower cost first)

| # | Optimisation | Developer impact | Cost | Risk |
|---|---|---|---|---|
| 1 | **Persistence by derive**: generate `PersistableType` (load/save) and register it from `Server` (`.persist("app.db")`), hydrating and spawning the task inside `run()` (gap 2) | High for any app that stores data | Medium–high: macro work for child tables | Medium: migrations and schema changes need a story |
| 2 | **Document `session_id()` (per browser) versus `current_connection()` (per tab) and when to use which**: correct CLAUDE.md:248, base the multiplayer recipe on them, and update the chat example to stop trusting the client name (gap 1, no new API) | Medium | Low (docs + one example) | Low |
| 3 | **Deprecate `item_index()` for app code** (doc it as internal, or `#[doc(hidden)]`), keeping `item_ref::<T>()` as the way (gap 4) | Medium | Low | Low: a breaking change only if removed; start with docs |
| 4 | **The free-CSS guard in this repo**: a `no_free_css`-style test over `apps/` and `examples/` (gap 8, after #71 and #80) | Medium (keeps the token rule true) | Low | Low |
| 5 | **Read the connection's own state in a handler** (e.g. `ctx.state::<Me>()`, read-only), so multi-user handlers stop needing client fields or a hand-kept table keyed by connection (gap 1) | Medium: today a per-tab key (`current_connection()`) and a keyed table already do it, with more code | Medium: handler macro and dispatch | Medium: borrow rules across states; read-only keeps it simple |
| 6 | **One form system**: make `FormField` the component face of `rwire::form::Field`, or retire one, with the same id rule (gap 3) | Medium | Medium | Medium: two call-site migrations |
| 7 | **Typed app config**: `Server::config::<C>(c)` and `ctx`/renderer access, replacing `static mut` + `Box::leak` (gap 5) | Medium (removes `unsafe` from apps) | Medium | Low |
| 8 | **One recommended routing model** in the docs and skill, the other kept as the documented exception (gap 6) | Low–medium | Low | Low |
| 9 | **Shared site chrome and theme controls** in components (a `SiteHeader` with theme/style/palette toggles wired), used by the four sites (gap 9, with #58) | Low–medium | Low–medium | Low |
| 10 | **Footprint**: track the capsule size in CI next to the runtime budget, and state the real figures publicly (gap 7) | Low | Low | Low |

Tickets, in rank order: #93, #94, #95, #99, #92, #96, #97, #100, #98, #101.

Optimisations 1, 5, 6, 7 and 9 are features, so they need the owner's go-ahead under the feature freeze. 2, 3, 4, 8 and 10 are docs or tests and fit the freeze.

Status at 23aaa09: the freeze-compatible ones are done — #94 (PR #105), #95 (#110), #99 (#106), #100 (#111), #101 (#112). The API changes #93, #92, #96, #97 and #98 wait for the owner's decision.
