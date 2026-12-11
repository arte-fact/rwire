### Changed: `idle_timeout` closes unresponsive peers (#89)

- `ServerConfig::idle_timeout` drives the WebSocket heartbeat: after half of it without a message from the peer the server sends a Ping, and a peer that has still sent nothing when it runs out is closed. It was declared but never read (the heartbeat was a fixed 30 s + 30 s).
- Default: 60 seconds (was a documented but unused 5 minutes), so the default behaviour is the same as before: Ping after 30 s of silence, close 30 s later.
- Only messages from the peer count as signs of life: a page that receives frequent broadcasts no longer postpones the Ping forever, so a dead peer on a busy page is found too.
- It detects dead peers, not idle users: browsers answer Pings on their own.
- Floor: 2 seconds (`MIN_IDLE_TIMEOUT`), applied by the builder and by the server; a zero or tiny value would drop every connection.
