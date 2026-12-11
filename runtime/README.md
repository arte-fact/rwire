# rwire-runtime

TypeScript source of the rwire browser runtime — the script (~22KB minified, ~8KB
gzipped; budget in `test/size.test.ts`) that executes binary DOM opcodes over a
WebSocket and sends events back. The capsule embeds the built artifact
`libs/rwire/assets/runtime.min.js` (`include_str!` in `libs/rwire/src/capsule_gen.rs`).
History: it was de-minified 1:1 from a hand-minified string
(docs/archive/RELEASE_ROADMAP.md **RT1**, **RT2**).

## Commands

```bash
npm install        # devDependencies: esbuild, typescript
npm run check      # tsc --noEmit (strict)
npm run build      # dist/runtime.js (readable) + dist/runtime.min.js
npm test           # build + node:test unit suite (every opcode branch) + size budget
npm run sync       # build + copy into libs/rwire/assets/runtime.min.js (the ONLY write path)
```

Full-stack sanity (manual): `cargo run -p counter`, then `node e2e/counter.mjs` —
boots the shipped artifact over a real WebSocket and asserts live round-trips.

Cross-validation against the Rust encoder (the real fixture set):

```bash
RWIRE_RUNTIME=$PWD/dist/runtime.min.js cargo test -p rwire --test wire_roundtrip
```

## Artifact contract

- **Injected by the capsule, before the bundle:** `const BASE='…'` (mount path;
  the only dynamic config). Everything else — name maps, opcode table, state —
  lives inside the bundle.
- **Exposed by the bundle:** `globalThis.__rwx` = the opcode executor `x()`
  (debug/testing handle; the wire harness drives it).
- **Fully static:** config flows through injected globals, never artifact
  templating. Client actions are always included (~250B; the old
  `has_client_actions` conditional collapses at RT2).
- **Minification:** identifiers only. Property names are never mangled —
  `__hk` (morph binding keys), `__t` (debounce timers), and the DOM API are
  load-bearing.

## Module map

| Module | Contents (original names kept) |
|---|---|
| `opcodes.ts` | GENERATED from `protocol/opcodes.rs` by `build.mjs` — do not edit |
| `state.ts` | shared mutable state `st` (symbols, word table, socket, composites, morph staging) + name maps `E/V/P/Y/AT/AV/SE`, `A` seed |
| `varint.ts` | `rv`/`wv` — mirrors `protocol/varint.rs` |
| `sanitize.ts` | `sa` — refuses `on*` attrs and `javascript:`, `vbscript:` and non-image `data:` URLs |
| `events.ts` | `gp` payload collection, `se`/`sep` wire messages, `snd` input debounce |
| `delegate.ts` | event delegation: bindings store a record on the element (`__b`), one document-level dispatcher per event type |
| `morph.ts` | `me`/`mk` node-reuse reconciliation, `fm` staged flush |
| `actions.ts` | client actions: target/selector stores + `uf2`/`us2` |
| `bind.ts` | `BL` local bind, `xi` WASM-opcode stub (see quirk note in file) |
| `executor.ts` | `x()` — the opcode loop; PARSE ERROR / Unknown-opcode formats are harness-load-bearing |
| `overlay.ts` | `ov` reconnect/offline overlay |
| `hash.ts` | `sh` scroll-to-hash with MutationObserver wait |
| `connect.ts` | WebSocket lifecycle, backoff, `bx`/`bj` base-path mapping |
| `live.ts` | `ls`/`ul`/`ip` live value bindings (LIVE_SOURCE/LIVE_BIND): sources by channel, readouts updated on `input`, carried across morphs |
| `router.ts` | data-route clicks, data-copy, Enter-submit, popstate |
| `index.ts` | bootstrap side effects (capsule order preserved) |

## Rules

- **Behavior-identical is the bar.** This is a port, not a rewrite; quirks are
  preserved and commented in place. Fix behavior in its own commit with a
  harness case, never silently during refactors.
- Every runtime change lands with a test — unit case here, plus a fixture in
  `libs/rwire/tests/wire_roundtrip.rs` when the wire format is involved.
- The size budget test (`test/size.test.ts`) fails the suite on bloat; raising
  the budget is a deliberate, justified act.

## Lazy extensions (`src/ext/*.ts`)

Separate ESM modules, built by `build.mjs` (the `EXTS` list) and vendored by `sync.mjs`
(`EXT_DEST`: vim and a11y into the core crate, map, push and audio into `libs/rwire-map`,
`libs/rwire-push` and `libs/rwire-audio`, `audio-worklet` beside `audio`); the core loader imports
one from `/_rw/ext/<name>.js` the first time a batch hints it (`MOD_DEF`, from
`ElementBuilder::ext("<name>")`). The core serves vim and a11y itself; any other module is served
by the crate or app that ships it, through `ServerWithRoot::asset`. A module exports `v`
(a version stamp) and `i(document)`, its installer. Five exist:

- `vim` — modal editing on `[data-vim]` textareas (docs/archive/vim-mode-design.md).
- `a11y` — the keyboard and focus behaviour of the ARIA widgets the components render: arrow
  keys move focus among the `role="tab"` / `role="menuitem"` peers, `data-trap` keeps focus in
  an open dialog and returns it to the opener, `data-focus-first` focuses an open menu's first
  item, and Escape closes the innermost of several overlays. Served by the core crate, like
  vim (`/_rw/ext/a11y.js`).
- `map` — pan (drag), pinch and wheel zoom of an `<svg data-map viewBox>`; writes the
  `viewBox` itself and, 150 ms after the gesture, copies it into the value of the
  `<input data-map-view>` beside the svg and dispatches `input`, so a bound `Ev::Input`
  handler keeps the server's view in step. `data-map-extent="x y w h"` bounds the zoom.
  The `rwire-map` crate wraps the contract (`MapExt::map`, `view_input`, `serve_map`).
- `push` — Web Push subscription from a user gesture on `[data-push="subscribe"]`;
  served by `rwire-push` (`serve_push`).
- `audio` (with its `audio-worklet`) — microphone capture and playback over the page's
  audio socket; served by `rwire-audio` (`serve_audio`).
