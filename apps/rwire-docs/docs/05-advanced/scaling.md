---
title: Scaling & Deployment Model
description: What one rwire process gives you, where the ceilings are, and how to deploy behind a proxy
order: 7
---
# Scaling & Deployment Model

rwire is a **single-process, connection-oriented** server: every open tab is a
live WebSocket with its state in that process's memory. That model is a
deliberate fit for the framework's niche — self-hosted software, dashboards,
internal tools — and this page states plainly what it gives you, where the
ceilings are, and what to do at them.

## Memory: what a connection costs

A live connection costs about 42&nbsp;KB of server memory on a minimal app (one
button, one renderer): 5,000 connections take the process from 5&nbsp;MB to about
210&nbsp;MB. That is the framework's own share: the socket and its buffers, the
symbol table, the sent-names/CSS dedup sets, the synced-region hashes. Richer
pages cost more.
Budget for `(~42 KB + your state size + your page) × open connections`, plus the
shared/persisted cache (one instance per state type, not per connection).
Measure your own app with `bench/conn-memory` (see its README).

Guard rails, all on by default:

| Limit | Default | Where |
|---|---|---|
| Total connections | 10,000 | `ServerConfig::max_connections` |
| Connections per IP | 100 | `ServerConfig::max_connections_per_ip` |
| Unresponsive peer | closed after 60 s (Ping after 30 s of silence) | `ServerConfig::idle_timeout` |
| Inbound events per connection | 100/s (100 burst) | token bucket, built in |
| Inbound WS frame and message | 256 KB each; 64 KB per decoded event payload | built in |
| Disconnected-session cache | 10,000 sessions, 24 h TTL | built in |

Over-limit connections get a `503` before the upgrade; `/health` and `/ready`
answer even at capacity, so probes and load balancers see the truth.

`idle_timeout` detects dead peers (a laptop asleep, a dropped network), not idle users:
browsers answer the Ping on their own, so an open tab stays connected however long its
user is away. Memory held by application state is the application's to bound; rwire
bounds only what it owns per connection (symbol table, event rate, the session cache).

## Reconnects and deploys

The client reconnects with exponential backoff (cap 30s) and re-requests its
route; **memory state does not survive a disconnect beyond the 24-hour
session cache (or a restart)**, while `persisted` state survives anything (it's in SQLite).
After a deploy, reconnecting clients probe `/ready` and reload themselves —
they always run the new capsule, so there is no protocol version skew, ever.

## Horizontal scaling: partition, don't pool

There is deliberately **no multi-process story** in 0.x. The two mechanisms
that look like they might cross processes don't:

- `#[storage(shared)]` broadcasts over **in-process** channels. Two processes
  are two separate rooms.
- `#[storage(persisted)]` writes a **single SQLite file** (WAL mode). Run
  exactly one process per database file.

So scale by **partitioning**, not pooling: one process per app, per team, per
tenant — each with its own port and database. If you must run several
replicas of one app, the load balancer needs **sticky sessions** (the
`rwire_sid` cookie or IP hash), users on different replicas won't share
`shared` state, and each replica needs its own SQLite file. At that point,
honestly evaluate whether the app has outgrown the framework's niche.

## Behind a reverse proxy

The intended production shape: TLS terminates at a proxy (nginx, Caddy,
Traefik) that forwards WebSocket upgrades and sets `X-Forwarded-Proto: https`
(session cookies then auto-mark `Secure`). Same-origin deployments need no
Origin configuration; a page on another domain needs
`ServerConfig::allow_origin`. To mount an app under a path prefix, give the
capsule a `base_path` and strip the prefix at the proxy — the server stays
path-unaware. Prometheus metrics are at `/metrics` for capacity tracking
(active connections, rejects, event rates).
