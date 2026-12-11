# conn-memory

Measures the server memory one live connection costs, on a minimal app (a button and a
renderer). The website quotes the result; rerun it after a change to the connection path.

```bash
cargo build --release -p conn-memory
node bench/conn-memory/measure.mjs 5000
```

Linux only (it reads `VmRSS` from `/proc`), Node 22+ (built-in `WebSocket`). Each client is a
fresh session that receives its first render, as a new visitor would. Disconnected sessions keep
their state for 24 h, so the memory does not drop when the clients close: restart the binary
between runs.
