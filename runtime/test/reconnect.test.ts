// The reconnect overlay must not flash on a flapping link (weak wifi), and the
// stale-capsule reload hatch must still fire when a capsule cannot parse the
// server's frames. Each scenario imports a fresh copy of connect.ts (its
// counters are module state) over a stubbed WebSocket, timer and overlay.
// `st.onBatch()` stands for an applied batch: it is the decision point under
// test, not the binary protocol (covered by executor.test.ts).

import { test } from "node:test";
import assert from "node:assert/strict";

class FakeSocket {
  readyState = 0;
  sent: string[] = [];
  onopen: (() => void) | null = null;
  onmessage: ((e: { data: ArrayBuffer }) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;
  url: string;
  constructor(url: string) {
    this.url = url;
    sockets.push(this);
  }
  send(d: string): void {
    this.sent.push(d);
  }
  close(): void {
    this.readyState = 3;
    this.onclose?.();
  }
}

let sockets: FakeSocket[] = [];
let timers: { fn: () => void; ms: number }[] = [];
let fetches: string[] = [];
let reloads = 0;
let ovStyle: Record<string, string> = {};
let ovMessage = "";

/** A fake element good enough for overlay.ts: style, innerHTML, two lookups. */
function fakeEl() {
  const style: Record<string, string> = { cssText: "", display: "" };
  const kids: Record<string, any> = {
    "#__rwovm": { textContent: "", onclick: null },
    "#__rwovr": { textContent: "", onclick: null },
  };
  ovStyle = style;
  return {
    style,
    innerHTML: "",
    querySelector: (sel: string) => {
      const kid = kids[sel];
      if (!kid) return null;
      return {
        get textContent() {
          return kid.textContent;
        },
        set textContent(v: string) {
          kid.textContent = v;
          ovMessage = v;
        },
        set onclick(f: (() => void) | null) {
          kid.onclick = f;
        },
      };
    },
    appendChild: () => {},
  };
}

const overlayEl = fakeEl();

/** Node exposes some of these as getter-only globals: define, do not assign. */
function def(name: string, value: unknown): void {
  Object.defineProperty(globalThis, name, { value, writable: true, configurable: true });
}

function installGlobals(): void {
  sockets = [];
  timers = [];
  fetches = [];
  reloads = 0;
  ovMessage = "";
  overlayEl.style.display = "";
  def("WebSocket", FakeSocket);
  def("BASE", ""); // the server injects the mount path; root here
  def("RWV", "0");
  def("navigator", { onLine: true });
  def("location", {
    protocol: "http:",
    host: "example.test",
    pathname: "/",
    hash: "",
    reload: () => {
      reloads++;
    },
  });
  def("fetch", (url: string) => {
    fetches.push(url);
    return Promise.resolve({ ok: true });
  });
  def("setTimeout", (fn: () => void, ms: number) => {
    timers.push({ fn, ms });
    return timers.length;
  });
  def("clearTimeout", () => {});
  def("document", {
    hidden: false,
    cookie: "",
    body: { appendChild: () => {}, querySelectorAll: () => [] },
    querySelector: () => null,
    getElementById: (id: string) => (id === "__rwov" ? overlayEl : null),
    createElement: () => overlayEl,
  });
}

/** A fresh connect.ts over the stubs, plus the shared state module. */
let seq = 0;
async function fresh(): Promise<{
  connect: () => void;
  retryConnect: () => void;
  offlineNotice: () => void;
  reconnectIfDead: () => void;
  onVisibilityChange: () => void;
  onBatch: () => void;
}> {
  installGlobals();
  const m: any = await import(`../src/connect.ts?scenario=${seq++}`);
  const s: any = await import("../src/state.ts");
  return {
    connect: m.connect,
    retryConnect: m.retryConnect,
    offlineNotice: m.offlineNotice,
    reconnectIfDead: m.reconnectIfDead,
    onVisibilityChange: m.onVisibilityChange,
    onBatch: () => s.st.onBatch(),
  };
}

const last = (): FakeSocket => sockets[sockets.length - 1];
const open = (): void => {
  last().readyState = 1;
  last().onopen?.();
};
/** The overlay text currently visible, "" when hidden. */
const shown = (): string => (overlayEl.style.display === "none" ? "" : ovMessage);
/** One failed attempt: a close, then the timer that schedules the next socket. */
const fail = (): number => {
  timers = [];
  last().onclose?.();
  const ms = timers[0]?.ms ?? -1;
  timers[0]?.fn();
  return ms;
};

test("a flapping link (a batch per attempt) never shows the overlay", async () => {
  const c = await fresh();
  c.connect();
  open();
  for (let i = 0; i < 6; i++) {
    c.onBatch(); // the batch that gets through before each flap
    const ms = fail();
    assert.equal(ms, 1000, "a link that keeps delivering batches retries at 1 s");
    open();
    assert.equal(shown(), "", "no overlay while batches keep applying");
  }
});

test("a sustained outage shows Reconnecting… only from the third failed attempt", async () => {
  const c = await fresh();
  c.connect();
  open();
  fail();
  assert.equal(shown(), "", "one failed attempt is a flap, not an outage");
  fail();
  assert.equal(shown(), "", "two failed attempts still wait");
  fail();
  assert.equal(shown(), "Reconnecting…", "the third failed attempt is a sustained outage");
});

test("the backoff doubles and caps at 30 s", async () => {
  const c = await fresh();
  c.connect();
  open();
  const delays = [fail(), fail(), fail(), fail(), fail(), fail(), fail()];
  assert.deepEqual(delays, [1000, 2000, 4000, 8000, 16000, 30000, 30000]);
});

test("going offline says You’re offline, whatever the flap count", async () => {
  const c = await fresh();
  c.connect();
  open();
  fail(); // the socket died: rn is set, so the offline event has something to say
  (globalThis as any).navigator.onLine = false;
  c.offlineNotice();
  assert.equal(shown(), "You’re offline");
});

test("the reload hatch fires once, after two failed retries, when /ready answers", async () => {
  const c = await fresh();
  c.connect();
  open();
  fail(); // 1 close, no batch
  await new Promise((r) => setImmediate(r));
  assert.equal(fetches.length, 0, "one failed retry is not enough");
  fail(); // 2 closes
  await new Promise((r) => setImmediate(r));
  fail(); // 3 closes: rc was 2 before this attempt
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(fetches, ["/ready"]);
  assert.equal(reloads, 1);
  fail(); // a further close must not reload again
  await new Promise((r) => setImmediate(r));
  assert.equal(reloads, 1, "the hatch reloads once, not on every close");
});

test("an applied batch disarms the reload hatch", async () => {
  const c = await fresh();
  c.connect();
  open();
  fail();
  open();
  c.onBatch(); // the capsule parsed and the page landed
  fail();
  fail();
  await new Promise((r) => setImmediate(r));
  assert.equal(fetches.length, 0, "a capsule that applies a batch is not stale");
});

test("Retry resets both counters", async () => {
  const c = await fresh();
  c.connect();
  open();
  fail();
  fail();
  fail();
  assert.equal(shown(), "Reconnecting…");
  c.retryConnect(); // the overlay's button
  open();
  assert.equal(shown(), "", "a retry hides the overlay once the socket opens");
  assert.equal(fail(), 1000, "and starts the backoff over");
});
