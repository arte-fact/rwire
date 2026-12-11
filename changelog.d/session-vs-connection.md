### Fixed: the docs say which id names the browser, the tab and the user

`ctx.session_id()` is the browser (the `rwire_sid` cookie, shared by every tab), `rwire::ext_socket::current_connection()` is the tab (one page connection, new on reconnect) and `ctx.identity()` is the signed-in user. The auth guide, the agent skill and CLAUDE.md now say so and when to use which; CLAUDE.md no longer claims that `EventContext` carries no session id (#94). A test pins the two scopes: two sockets with one cookie share the session and get two connections.
