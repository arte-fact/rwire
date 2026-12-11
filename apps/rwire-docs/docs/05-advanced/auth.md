---
title: Authentication & Identity
description: The built-in login gate, session identity in handlers, and where authorization lives
order: 8
---
# Authentication & Identity

rwire ships a deliberately small auth story: a **single-credential login
gate** guarding the whole app, **delegated auth** when an outside authority
(an identity hub, an SSO gateway) decides who a request belongs to, and
**session identity in handlers** for building your own per-user logic.
Credential stores and roles are application concerns — the framework gives
you the primitives and stays out of the way.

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
cookie (7-day TTL, CSPRNG, constant-time compared) and every request — including the
WebSocket upgrade — requires it. `GET /logout` clears it. For local tooling,
`.dev_session("token")` pre-authorizes a fixed token.

Run behind TLS: the gate is only as good as the transport.

## Who is this connection? `ctx.session_id()`

Handlers on `#[storage(shared)]` state serve *every* connection, and the
event itself carries no identity. The connection's session id does:

```rust
#[handler]
fn join_room(room: &mut Room, ctx: &EventContext) {
    let Some(sid) = ctx.session_id() else { return };
    room.members.insert(sid.to_string(), display_name);
}
```

The id is stable across reconnects for the cookie's lifetime, so it works as
a per-user key for presence, membership, rate limiting, and authorization
maps. It is an opaque random id — map it to your own user model; don't parse
it.

## Where authorization lives

In your handlers. A handler is plain Rust running on the server with the full
state in hand — check `room.members`, an admin set, or anything else before
mutating, and return early otherwise. There is no framework-level permission
layer to configure or misconfigure.

## Delegated auth (`auth_with`)

When another service owns the users, hand it the decision:

```rust
use rwire::{DelegatedAuth, Identity};

let auth = DelegatedAuth::new("hub_session", |request| async move {
    let token = request.cookie("hub_session")?.to_string();
    my_hub_lookup(&token).await.map(|user| Identity::new(user.id))
})
.login_url("https://hub.example/login");

Server::bind("0.0.0.0:9000")?
    .root(app)
    .auth_with(auth)
    .run()
    .await
```

rwire calls the async validator for every page request and WebSocket
handshake that carries the cookie, caches successes for a short time
(`.cache_ttl(..)`), redirects a page request without a valid identity to
`login_url` (with `?next=<path>`) and refuses such a handshake. Open sockets are
re-validated every `cache_ttl`: a revoked identity closes with code 4401, and
an authority that stays unreachable past `.outage_grace(..)` closes them with
1013 (use `DelegatedAuth::with_validation` to tell a revocation from an outage).
Handlers read the caller with `ctx.identity()`.
