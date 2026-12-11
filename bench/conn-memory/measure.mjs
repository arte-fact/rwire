// Server memory per live connection (Linux, Node 22+).
//
//   cargo build --release -p conn-memory
//   node bench/conn-memory/measure.mjs [connections=5000] [binary=target/release/conn-memory]
//
// Starts the binary, reads its resident memory (VmRSS) idle, opens N WebSocket
// connections (each a fresh session that receives its first render), reads
// VmRSS again and prints the difference per connection.
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";

const n = Number(process.argv[2] ?? 5000);
const binary = process.argv[3] ?? "target/release/conn-memory";
const port = 9050;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const rssKb = (pid) => Number(readFileSync(`/proc/${pid}/status`, "utf8").match(/VmRSS:\s+(\d+)/)[1]);

const server = spawn(binary, [], { env: { ...process.env, BIND_ADDR: `127.0.0.1:${port}` }, stdio: "ignore" });
for (let i = 0; ; i++) {
  try { await fetch(`http://127.0.0.1:${port}/`); break; } catch { if (i > 50) throw new Error("server did not start"); await sleep(100); }
}
await sleep(500);
const idle = rssKb(server.pid);

const sockets = [];
let rendered = 0;
for (let i = 0; i < n; i++) {
  const ws = new WebSocket(`ws://127.0.0.1:${port}/`);
  ws.binaryType = "arraybuffer";
  ws.onmessage = () => { if (!ws.seen) { ws.seen = true; rendered++; } };
  sockets.push(ws);
  if (i % 200 === 199) await sleep(50);
}
for (let i = 0; rendered < n && i < 300; i++) await sleep(100);
await sleep(1000);
const loaded = rssKb(server.pid);

const perConn = (loaded - idle) / rendered;
console.log(`connections rendered: ${rendered}/${n}`);
console.log(`RSS idle: ${(idle / 1024).toFixed(1)} MB, with connections: ${(loaded / 1024).toFixed(1)} MB`);
console.log(`per connection: ${perConn.toFixed(1)} KB (~${Math.round((1024 * 1024) / perConn).toLocaleString("en")} per GB)`);
for (const ws of sockets) ws.close();
server.kill();
process.exit(rendered === n ? 0 : 1);
