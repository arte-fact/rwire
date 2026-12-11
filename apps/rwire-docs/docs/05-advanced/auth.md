---
title: Authentication & Identity
description: The built-in login gate, session identity in handlers, and where authorization lives
order: 8
---
# Authentication & Identity

rwire ships a deliberately small auth story: a **single-credential login
gate** guarding the whole app, and **session identity in handlers** for
building your own per-user logic. Multi-user credential stores, roles, and
OAuth are application concerns (or a future crate) — the framework gives you
the primitives and stays out of the way.

## The login gate

```rust
Server::bind("0.0.0.0:9000")?
    .root(app)
    .auth("admin", std::env::var("APP_PASSWORD")?)  // gate page + WebSocket
    .auth_brand("My Dashboard")                     // login page title
    .run()
    .await
```

With `auth` set, unauthenticated requests get a login form (a static
pre-capsule page); a correct login sets an `HttpOnly; SameSite=Strict` token
cookie (7-day TTL, CSPRNG, constant-time compared; `Secure` auto-added behind
an `X-Forwarded-Proto: https` proxy) and every request — including the
WebSocket upgrade — requires it. `GET /logout` clears it. For local tooling,
`.dev_session("token")` pre-authorizes a fixed token.

Run behind TLS: the gate is only as good as the transport.

## Who is calling? The browser, the tab, the user

Handlers on `#[storage(shared)]` state serve *every* connection, and the event
itself carries no identity. Three ids tell callers apart, at three scopes:

| Id | Scope | Stable across |
|---|---|---|
| `ctx.session_id()` | **the browser**: the `rwire_sid` cookie, shared by every tab | reconnects, for the cookie's lifetime |
| `rwire::ext_socket::current_connection()` → `connection_id` | **the tab**: one page socket | nothing: a reconnect gets a new one |
| `ctx.identity()` | **the user**, under delegated auth | sessions and devices |

```rust
#[handler]
fn join_room(room: &mut Room, ctx: &EventContext) {
    let Some(sid) = ctx.session_id() else { return };
    room.members.insert(sid.to_string(), display_name);
}

#[handler]
fn start_typing(room: &mut Room) {
    // Which tab is typing: two tabs of one browser are two writers.
    let Some(tab) = rwire::ext_socket::current_connection() else { return };
    room.typing.insert(tab.connection_id, now());
}
```

Which one to use:

- **Per person in a browser** (membership, presence, rate limits, authorization
  maps): `session_id()`. It is an opaque random id: map it to your own user
  model, and don't parse it.
- **Per tab** (that tab's cursor, its selection in a shared view, "typing…"):
  `current_connection()`. It is available while a handler or a render runs on
  the page connection, and `None` elsewhere (a background task, work spawned
  from `ctx.defer()`, a unit test). It also carries `session` and `identity`.
  Prefer a `#[storage(memory)]` state for per-tab data: it is per connection
  by construction and goes away with it, while a table keyed by
  `connection_id` has to be pruned by hand.
- **Per signed-in user** across browsers: `ctx.identity()`.

## Where authorization lives

In your handlers. A handler is plain Rust running on the server with the full
state in hand — check `room.members`, an admin set, or anything else before
mutating, and return early otherwise. There is no framework-level permission
layer to configure or misconfigure.
