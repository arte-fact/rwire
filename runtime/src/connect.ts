// WebSocket lifecycle: connect, exponential-backoff reconnect (cap 30s), the
// full client-state reset on reopen (the server replays the page onto a clean
// slate; name maps intentionally survive — MAP_DEF re-delivery is per
// connection), and the stale-capsule escape hatch (after 2 failed retries,
// reload once /ready answers — a deploy may have shipped a new capsule).
//
// Two counters, on purpose. `rc` counts closes since the last applied batch and
// escalates the reload hatch: a capsule that cannot parse the server's frames
// never applies a batch, so `rc` reaches 2 and the hatch fires — and the hatch
// re-arms on any applied batch, and on a failed probe, so a deploy that lands
// while the server is still down does not cost the page its escape.
// `fl` is the flap counter: it grows on every close and an applied batch leaves
// at most one step of it, so a flapping link (weak wifi) settles instead of
// pinning the backoff at 1 s, the overlay waits for a sustained outage instead
// of flashing at every close, and a page recovered from one outage does not
// flash it again at the next single blip.

import { st, resetSession } from "./state.ts";
import { resetActions } from "./actions.ts";
import { x } from "./executor.ts";
import { ov } from "./overlay.ts";
import { sh } from "./hash.ts";
import { resetLive } from "./live.ts";

let rc = 0; // closes since the last applied batch (drives the reload hatch)
let fl = 0; // flap counter: closes, left at one step by a recovery
let rn = false; // reconnecting (a previous socket existed)
let op = false; // a connection has opened at least once
let rl = false; // a /ready probe is in flight: one probe at a time
let bt: ReturnType<typeof setTimeout> | undefined; // the pending backoff timer

// The backoff is reset only when a batch is applied end to end (BATCH_END),
// never on open: a connection that opens, receives the page and dies on a
// parse error escalates to the reload below instead of looping forever.
st.onBatch = () => {
  rc = 0;
  rl = false; // this capsule parses: a later deploy can still make it stale
  // A batch means the link works end to end. A single blip is forgotten; a
  // longer outage leaves one step of memory, so the next blip neither shows the
  // overlay nor retries after the 30 s cap it was heading for.
  fl = fl > 1 ? 1 : 0;
  km((document.querySelector("[data-rw-mode]") as HTMLElement | null)?.dataset.rwMode);
};

let tm: string | undefined; // the theme mode last seen this visit

/** Keep a theme mode changed during the visit (the theme `<style>`'s
 *  `data-rw-mode`) in the `rw_mode` cookie: the server starts the next page
 *  and connection in it. The mode the page started in is never written, so
 *  an app's own default stays the app's to change. */
export function km(m: string | undefined): void {
  if (m) {
    // Scoped to the app's mount: apps under other base paths keep their own.
    if (tm && m != tm) document.cookie = "rw_mode=" + m + ";path=" + (BASE || "/") + ";max-age=31536000";
    tm = m;
  }
}

/** Strip the BASE mount prefix: browser path → server route. */
export function bx(p: string): string {
  return BASE && p.slice(0, BASE.length) === BASE ? p.slice(BASE.length) || "/" : p;
}

/** Join the BASE mount prefix: server route → browser path. */
export function bj(u: string): string {
  return BASE + u;
}

export function connect(): void {
  const w = new WebSocket(
    (location.protocol === "https:" ? "wss://" : "ws://") + location.host + BASE,
  );
  st.w = w;
  w.binaryType = "arraybuffer";
  w.onopen = () => {
    ov(false);
    if (rn) {
      // Full re-render incoming: clear everything the server owns.
      document.body
        .querySelectorAll(":scope>:not(script):not(style)")
        .forEach((c) => c.remove());
      resetSession();
      resetLive();
      resetActions();
    }
    rn = false;
    op = true;
    // The path is reported on every open, `/` included: a returning session
    // whose state still points at a previous page lands on the URL it loaded.
    w.send("R" + bx(location.pathname));
    if (location.hash) sh(location.hash);
  };
  let first = true;
  w.onmessage = (e) => {
    if (first) {
      first = false;
      // Drop the static first paint (SSR) — the live render replaces it.
      document.getElementById("rw")?.remove();
    }
    x(new Uint8Array(e.data as ArrayBuffer));
  };
  w.onclose = () => {
    rn = true;
    fl++;
    // A flap is not an outage: the overlay waits for 3 closes with no batch in
    // between (a literal, not a constant — this file is on a byte budget).
    if (fl >= 3) ov(true, !navigator.onLine);
    if (op && rc >= 2 && !rl) {
      rl = true; // no second probe while this one is in flight
      fetch("/ready", { cache: "no-store" })
        .then(() => location.reload())
        .catch(() => (rl = false)); // not back yet: the next close probes again
    }
    const e = Math.max(rc, fl);
    rc++;
    // 1000 = 2^0: the first retry stays at a second, then doubles, capped at 30 s.
    bt = setTimeout(connect, Math.min(1000 * 2 ** (e - 1), 30000));
  };
  w.onerror = () => {};
}

/** Reconnect now, dropping the backoff a close has already scheduled: a second
 *  socket would overwrite `st.w` and the first one would keep running unsent. */
function reconnectNow(): void {
  clearTimeout(bt);
  connect();
}

/** Overlay Retry button: reset backoff and reconnect now. */
export function retryConnect(): void {
  rc = 0;
  fl = 0;
  reconnectNow();
}

/** `online` event: reconnect immediately if the socket is dead. */
export function reconnectIfDead(): void {
  if (st.w!.readyState > 1) reconnectNow();
}

/** `offline` event: show the offline overlay if we were reconnecting. */
export function offlineNotice(): void {
  if (rn) ov(true, true);
}

/** Tab became visible with a dead socket: reconnect without waiting out the backoff. */
export function onVisibilityChange(): void {
  if (!document.hidden && st.w!.readyState > 1) reconnectNow();
}
