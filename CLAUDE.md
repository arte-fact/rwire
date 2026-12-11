# CLAUDE.md - rwire

## Project Overview

rwire is a WebSocket-based UI framework where the server owns all state and renders DOM via a compact binary protocol. The browser runs a small JavaScript runtime (~22KB minified, ~8KB gzipped) that executes DOM opcodes and sends events back to the server.

## Quick Start

```bash
# Run the counter example
cargo run -p counter
# Open http://127.0.0.1:9000
```

## Architecture

```
Server (Rust)                    Browser (JS ~8KB gzipped)
┌─────────────────┐              ┌─────────────────┐
│ State + Logic   │  ──binary──> │ Opcode Executor │
│ ElementBuilder  │  <──events── │ Event Sender    │
└─────────────────┘              └─────────────────┘
```

**Key insight**: All application logic lives on the server. The browser is a thin rendering layer.

## Crate Structure

```
rwire/
├── libs/
│   ├── rwire/               # Core framework library
│   │   ├── builder.rs       # Fluent el() API, BuildContext, lazy CSS/name-map prefixes
│   │   ├── capsule.rs       # HTTP serving for capsule HTML
│   │   ├── capsule_gen.rs   # Capsule HTML; embeds the built runtime artifact (assets/runtime.min.js)
│   │   ├── config.rs        # Server configuration (bind address, max connections)
│   │   ├── form.rs          # Form builder and validation rules
│   │   ├── health.rs        # Health check endpoints (/health, /ready)
│   │   ├── item_ref.rs      # ItemRef<T> for type-safe dynamic content binding
│   │   ├── metrics.rs       # Prometheus-format metrics (counters, gauges, histograms)
│   │   ├── protocol/        # Binary opcode encoder/decoder
│   │   │   ├── opcodes.rs   # El, Ev enums and byte constants
│   │   │   ├── encoder.rs   # OpcodeBuffer for building messages
│   │   │   ├── decoder.rs   # ClientEvent parsing
│   │   │   └── varint.rs    # Variable-length integer encoding
│   │   ├── registry.rs      # Connection registry with admission control
│   │   ├── router.rs        # URL pattern matching and client-side routing
│   │   ├── server.rs        # WebSocket server, connection handling
│   │   ├── session.rs       # Session ID generation and cookie management
│   │   ├── state.rs         # State traits, HandlerFn, EventContext, Renderer
│   │   ├── store.rs         # State persistence (MemoryStore, JsonFileStore)
│   │   ├── style.rs         # CSS-in-Rust styling utilities
│   │   ├── style_tokens.rs  # St (u16), Pc (u8), Bp (u8) enums + CSS mappings
│   │   ├── attr_tokens.rs   # At/Av attribute token enums (binary attr opcodes)
│   │   ├── theme.rs         # Theme as state, ThemeProvider, CSS variable generation
│   │   └── tokens/          # Design tokens
│   │       ├── css.rs       # CSS custom property generation
│   │       ├── palette.rs   # Color palettes, ColorScale, hex→oklch conversion
│   │       └── primitives.rs # Raw values (spacing, radius, typography, shadows)
│   ├── rwire-editor/        # FileEditor kit: stateful explorer+editor (autosave, managed ops, guarded saves)
│   ├── rwire-macros/        # Proc macros (#[handler], #[renderer], #[derive(State)])
│   ├── rwire-components/    # UI component library (70 components)
│   ├── rwire-markdown/      # Markdown rendering for docs
│   ├── rwire-map/           # A pannable, zoomable SVG map: its runtime extension + builder helpers
│   ├── rwire-push/          # Web Push: VAPID, subscriptions, aes128gcm send + the `push` runtime extension
│   ├── rwire-audio/         # Microphone capture + gapless playback over a dedicated audio socket (`audio` extension)
│   └── rwire-themes/        # Predefined styles and palettes
├── runtime/                 # TypeScript source of the JS runtime → builds libs/rwire/assets/runtime.min.js
├── bench/
│   └── conn-memory/         # Server memory per live connection (the figure the website quotes)
├── apps/
│   ├── llama-modnitor/      # LLM launcher + hardware monitor (real-world app; runtime data gitignored)
│   ├── rwire-website/       # Marketing landing page
│   ├── rwire-docs/          # Documentation site
│   ├── rwire-design-system/ # Component showcase
│   └── rwire-examples/      # Examples gallery
└── examples/
    ├── async-action/        # Async action lifecycle: deferred handlers, action-aware buttons and forms
    ├── chat/                # Multi-tab chatroom: shared state + Chat family (E2E: runtime/e2e/chat.mjs)
    ├── editor/              # File explorer + editor: FsSnapshot sandbox, dirty diff, gated save (E2E: runtime/e2e/editor.mjs)
    ├── counter/             # Simple counter app
    ├── push/                # Web Push: subscribe button, test send (rwire-push)
    ├── audio/               # Microphone + playback: speak and hear it back, a tone with marks (E2E: runtime/e2e/audio-chrome.mjs)
    ├── nested/              # A synced region nested in another one
    ├── router/              # Persistent shell + outlet: Link navigation, deep links, back/forward
    ├── todolist/            # Todo list with filtering
    ├── todo-combined/       # Todo list with ItemRef dynamic binding
    └── fine-grained/        # Fine-grained reactivity demo
```

## Binary Protocol

Single-byte opcodes followed by arguments. Strings are interned in a symbol table.
`ref`, symbol index, and handler index are varint-encoded (1-3 bytes); type codes are single bytes.

| Opcode | Hex | Format | Description |
|--------|-----|--------|-------------|
| SYMBOLS | 0xF0 | `[count, len, bytes...]` (varints) | Symbol table |
| GET_BY_ID | 0x01 | `[sym]` | Get element by ID |
| CREATE | 0x02 | `[type]` | Create element (type→name via MAP_DEF) |
| SET_CLASS | 0x10 | `[ref, sym]` | Set className |
| SET_TEXT | 0x11 | `[ref, sym]` | Set textContent |
| SET_ATTR | 0x12 | `[ref, attr, val]` | setAttribute |
| SET_DATA | 0x14 | `[ref, key, val]` | dataset[key]=val |
| SET_KEY | 0x16 | `[ref, key]` | Morph key (`__k`) for keyed list reordering |
| APPEND | 0x20 | `[parent, child]` | appendChild |
| BIND_LOCAL | 0x30 | `[ref, ev, handler]` | addEventListener (local) |
| BIND_REMOTE | 0x31 | `[ref, ev, handler]` | Server round-trip event |
| BIND_DEBOUNCED | 0x33 | `[ref, ev, handler, ms_hi, ms_lo]` | Debounced event |
| BIND_REMOTE_PARAM | 0x34 | `[ref, ev, handler, len, params...]` | Event with item params |
| BIND_SENTINEL | 0x4F | `[ref, handler, len, params...]` | One-shot visibility sentinel (infinite scroll) |
| BIND_RESIZE | 0x50 | `[ref]` | Pointer-drag handle resizing the previous sibling |
| LIVE_SOURCE | 0x51 | `[ref, channel]` | Input pushes its value to a live channel (client-side) |
| LIVE_BIND | 0x52 | `[ref, channel, kind, args...]` | Element follows a live channel (text, fill, lookup, sum…) |
| STYLE_DEF | 0x87 | `[count, (order, rule_len, rule)...]` | Lazy CSS rule delivery, inserted in `order` (code order) |
| MAP_DEF | 0x88 | `[count, (kind, code, len, name)...]` | Lazy name-map delivery |
| MOD_DEF | 0x8B | `[count, (len, name)...]` | Lazy runtime-extension hint (`/_rw/ext/{name}.js`) |
| EVENT_ACK | 0xF3 | | The server handled one client event (sent alone, after its effects); the runtime releases the controls busied at the tap |
| BATCH_END | 0xFF | | End of message |

Symbol indices: 0x00-0x7F reserved (e.g., 0x04="id"), 0x80-0xFF session-specific.

The capsule ships empty name maps and only global CSS; `MAP_DEF` (element/event/attr/style-token
names) and `STYLE_DEF` (utility/pseudo/breakpoint rules) stream over the wire the first time a
connection references each, deduped per connection (`ConnectionState.sent_maps` / `sent_css`).

## Key Patterns

### Adding a New Element or Event Type

One edit: add the variant to the `El` (or `Ev`) enum in `protocol/opcodes.rs`:

```rust
Details = 0x32 => "details",
```

`define_token_enum!` generates the mappings; the browser learns the name lazily
over the wire (`MAP_DEF`). No JS or capsule changes needed.

### Changing the JS Runtime

The runtime is TypeScript at `runtime/` (see `runtime/README.md`); the capsule
embeds the built artifact `libs/rwire/assets/runtime.min.js` via `include_str!`.

```bash
cd runtime
npm test        # build + unit tests (every opcode branch) + size budget
npm run sync    # the ONLY write path for libs/rwire/assets/runtime.min.js
```

Commit source and artifact together. `cargo test --test wire_roundtrip` drives
the vendored artifact through Rust-encoded fixtures (needs node; skips without).
Manual full-stack check: `cargo run -p counter` + `node runtime/e2e/counter.mjs`.

### Creating Components

```rust
use rwire::{el, El, Ev, State, handler, renderer, ElementBuilder};

#[derive(State, Default)]
#[storage(memory)]
struct MyState { value: i32 }

fn my_component() -> ElementBuilder {
    el(El::Div).class("container").append([
        el(El::Button).text("Click").on(Ev::Click, handle_click_spec()),
        render_value(),  // Synced region
    ])
}

#[renderer]
fn render_value(state: &MyState) -> ElementBuilder {
    el(El::Span).text(&state.value.to_string())
}

#[handler]
fn handle_click(state: &mut MyState) {
    state.value += 1;
}
```

### Dynamic Content with ItemRef

For lists and dynamic content, use `ItemRef<T>` and `iter_with_ref()` for type-safe item binding:

```rust
use rwire::{el, El, Ev, handler, renderer, State, ItemRef, IterWithRef, EventContext};

#[derive(State, Default)]
#[storage(memory)]
struct TodoState {
    items: Vec<TodoItem>,
}

#[derive(Default, Clone)]
struct TodoItem {
    text: String,
    done: bool,
}

#[renderer]
fn render_items(state: &TodoState) -> ElementBuilder {
    el(El::Ul).append(
        // iter_with_ref() yields (ItemRef<T>, &T) tuples
        state.items.iter_with_ref().map(|(item_ref, item)| {
            el(El::Li)
                .text(&item.text)
                // on_ref() binds handler with item reference
                .on_ref(Ev::Click, toggle_item_spec(), item_ref)
        })
    )
}

#[handler]
fn toggle_item(state: &mut TodoState, ctx: &EventContext) {
    // Extract ItemRef from context and use it to access the item
    if let Some(item_ref) = ctx.item_ref::<TodoItem>() {
        if let Some(item) = item_ref.get_mut(&mut state.items) {
            item.done = !item.done;
        }
    }
}
```

Read rows with `ctx.item_ref::<T>()`, not the untyped `ctx.item_index()`: keep that one for a
positional payload that is not a row (`StreamedContent`'s load-more count), and give a packed
param its own marker type (`ItemRef<Marker>`).

**Key benefits:**
- No data attributes or string parsing
- Type-safe: ItemRef<T> ensures you access the right collection
- Efficient: encodes as varint (1-3 bytes vs JSON strings)
- Copy: ItemRef can be used multiple times per element

### State Storage Types

rwire supports two storage types for state:

```rust
// Memory state - server-side, lost on restart
#[derive(State, Default)]
#[storage(memory)]
struct AppState { count: i32 }

// Persisted state - survives server restart
#[derive(State, Default)]
#[storage(persisted)]
struct UserData { name: String }
```

### Multiplayer: shared state + per-connection identity

Handlers take exactly one state (renderers may read several: `fn pane(route: &CurrentRoute,
fleet: &Fleet)`), so a handler on the shared state cannot read the caller's per-connection state.
It can name the caller: `ctx.session_id()` is the browser (the cookie, shared by its tabs),
`rwire::ext_socket::current_connection()` the tab (one page connection, new on reconnect), and
`ctx.identity()` the signed-in user (`apps/rwire-docs/docs/05-advanced/auth.md`, "Who is
calling?"). `empire-web` in the sibling `../empire` workspace, the reference implementation of
this pattern, predates them and mints its own per-connection token:

1. A `#[storage(shared)]` state holds the whole table (one instance for the process; every
   connection that renders it is subscribed and re-rendered on change).
2. A `#[storage(memory)]` state mints a random `token` per connection in its `Default` (it can
   also hold per-connection UI state such as the active tab).
3. The root renderer reads the memory state and nests a **closure region** over the shared state:
   `ElementBuilder::synced_with_storage::<Room, _>(move |room| view(room, token, tab), RendererDeps::always())`.
   - Regions discovered only through another renderer's output are found by the server's
     discovery pass (renders with default states until no new state type appears).
   - When a parent region re-renders, its existing nested regions are re-rendered with the
     parent's fresh renderer (closure captures) and the connection adopts that renderer — so a
     memory-state change (e.g. the tab) repaints the shared view.
4. Every handler bound from that view carries the token as param bytes
   (`spec.with_param_bytes(token.to_le_bytes())`) and reads it back with `ctx.param_bytes()`.
5. Server-driven time (animations, computer turns) is a background task calling
   `SharedServerState::update_shared_if::<Rooms>(|rooms| rooms.tick().then(ChangeSet::all))` — it
   broadcasts only on ticks that changed something.
6. Many tables: the shared state is a map of rooms keyed by a share code; the URL (`/r/<code>`)
   names the viewer's room via an `on_route` handler on the memory state, and handlers carry
   `(token, code)` as param bytes. `ctx.navigate("/r/<code>")` from a handler pushes the URL
   **and** runs the route handling (router swap / `on_route`), exactly like a `Link` click — so
   creating or entering a table is just a navigation.

Give text/number inputs a stable `id` (`Input::id`, honoured by `FormField`): the runtime restores
the focused element's value by id after a morph, so another player's broadcast doesn't clobber
what the user is typing.

### Client-side live bindings (no round-trip)

- `el.live_source(ch)` on an input pushes its value on every `input` event to elements bound with
  `el.live_text(ch)` (text mirror) / `el.live_fill(ch)` (width between the input's `min`/`max`).
  Channels come from `rwire::builder::next_live_channel()`. `Slider` uses this for its readout
  and fill; give it `.name()` to submit it with a `<form>`.
- `el.live_lookup(ch, &table)` / `live_lookup_signed(ch, &table)` show a server-computed curve
  sampled evenly over the input's `min`..`max` (linear interpolation between samples, signed
  variant prints `+`/`−` and groups digits). Pair with an SVG drawn from the same samples and a
  `St::ChartCursor` div bound with `live_fill` to make an "expected outcome" chart follow a
  slider (`feed_step` in `../empire`'s `empire-web`). `Slider::above_track(el)` slots content between
  the readout and the track.
- `el.data("autoscroll", "1")` on a scroll box keeps it scrolled to the bottom after every update
  (journals, logs).
- **Runtime extensions** are lazy ESM modules the loader imports from `/_rw/ext/<name>.js` the
  first time a batch hints `el.ext("<name>")`. The core vendors `vim`; any crate or app ships
  its own through `ServerWithRoot::asset(path, content_type, bytes)`, which serves a file as
  it is (before auth, like the PWA assets). `rwire-map` is the model: `el(El::Svg).map(extent,
  view)` + `view_input(id, handler)` + `.serve_map()` on the server give a map that drags,
  pinches and wheels client-side and reports its view back (`../marches` uses it). The
  TypeScript sources live in `runtime/src/ext/`, built and vendored by `npm run sync`.
- **Extension sockets** (`rwire::ext_socket`): `ServerWithRoot::ext_socket(path, handler)` accepts
  WebSocket handshakes on a path of an extension's own (`/_rw/ext/<name>/ws`), for a stream the
  event path is not made for (binary media). The handshake passes the page socket's gates (auth,
  Origin, admission) and must carry `?t=<ticket>`: a single-use ticket a render issues with
  `rwire::ext_socket::ticket(path, label)`, bound to the page connection (session cookie, identity,
  connection id). A refused ticket closes the socket with 4403. The handler gets an `ExtSocket`
  (the socket, its claim, the `SharedServerState`); `ExtSocket::next_ticket()` gives the ticket of
  the next connection, valid while the socket lives and 2 minutes more, so the extension
  reconnects with no render. `rwire-audio` is built on it (`.serve_audio(|link| …)`).

## Capsule Size (lazy delivery)

The capsule is just the runtime — there is no static tree-shaking pass. The name maps and CSS
stream over the wire on first use:
- Capsule ships empty maps (`const E={},V={}...`) and only global CSS (reset, vars, theme, composites)
- `MAP_DEF` (0x88) delivers element/event/attr/style-token names; `STYLE_DEF` (0x87) delivers
  utility/pseudo/breakpoint CSS — both the first time a connection references them, deduped via
  `ConnectionState.sent_maps` / `sent_css` (see `map_def_prefix` / `style_def_prefix` in builder.rs)
- Result: a minimal app's capsule is ~32KB (~22KB runtime + ~10KB global CSS; ~12KB gzipped as served); per connection, a
  one-time ~0.5KB stream of only the names it uses

## Theme System

Theme is a framework-provided state type. Handlers mutate `&mut Theme`, a built-in renderer converts theme state to CSS variables via a `<style>` element, and the synced element system patches the browser. All color/mode/style/radius changes are reactive — no `data-*` attribute selectors.

### CSS Variable Architecture

CSS uses short variable names for minimal wire size. Semantic variables are defined in `theme.rs` and referenced in `St` token CSS in `style_tokens.rs`:

| Short Name | Semantic Meaning | Example Value |
|------------|-----------------|---------------|
| `--a` | bg-app | `oklch(0.985 0 0)` |
| `--b` | bg-subtle | `oklch(0.97 0 0)` |
| `--c` | bg-muted | `oklch(0.94 0 0)` |
| `--j` | text-muted | `oklch(0.55 0 0)` |
| `--k` | text-default | `oklch(0.40 0 0)` |
| `--l` | text-high | `oklch(0.25 0 0)` |
| `--n1`..`--n12` | accent scale | resolved from palette |
| `--r`/`--s` | surface bg/hover | |
| `--v`/`--x`/`--w` | primary bg / hover / text on it | `--w` computed: ≥ 4.5:1 on both fills (`on_primary`) |
| `--o`/`--p`/`--q` | success/warning/error fill | brand step of the scale |
| `--o3`/`--p3`/`--q3` | success/warning/error **text** | computed: ≥ 4.5:1 on app and subtle bg |
| `--M`,`--N`,`--O`,`--P`,`--I`,`--y` + `--M1`…`--z` | subtle bg + its text | computed in `subtle_pairs` (theme.rs) |
| `--n0` | accent-subtle bg (selected row) | computed: text-default/high read on it |

Two font hooks: `--Qft` is the body face (the base CSS reads it on `body`; a `ThemeStyle`'s
`q_css` sets it, `flat()` makes it mono) and `--Qfd` the display face read by `St::FontDisplay`
(titles, labels, buttons — unset, it inherits the body face).

Non-color primitives use short names: `--S4` (space-4), `--R2` (radius-md), `--Z1` (shadow-sm), `--T2` (text-sm), `--W5` (font-medium), `--X3` (leading-normal). Color scales: `--N` (neutral), `--U` (blue), `--O` (red), `--P` (green), `--M` (amber), `--Yw`/`--Yb` (white/black). Component hooks: `--Q` prefix (Qm=font-mono, Qc=bg-code, Qs=bg-sidebar, Qe=text-on-emphasis, Qh=header-h).

The Rust `St` enum variant names (`St::BgApp`, `St::Primary`) serve as human-readable documentation for the short CSS names.

### Configuring Themes

Define a theme with the `#[theme]` macro and pass it to the server:

```rust
#[theme]
fn app_theme() -> Theme {
    Theme::dark().accent("#5E81AC").style(ThemeStyle::soft())
}

Server::bind("127.0.0.1:9000")?
    .root(app)
    .capsule_config(CapsuleConfig::new())
    .theme(app_theme())
    .run().await
```

Handlers can mutate theme at runtime:

```rust
#[handler]
fn toggle_mode(theme: &mut Theme) {
    theme.mode = theme.mode.toggle();
}
```

`ColorScale::from_color(css_color)` accepts `#RRGGBB`, `#RGB`, or `oklch(L C H)` and generates a 12-step Radix-style color scale automatically.

### Adding a New Semantic Variable

1. Choose the next available short name (check `generate_theme_css` in `theme.rs`)
2. Add the variable in `generate_theme_css()` — both light and dark branches
3. Reference it in `St::css()` in `style_tokens.rs` as `var(--x)` where `x` is the short name
4. Add to the style preset match arms in `generate_theme_css()` if style presets need to override it

### Style Tokens

`St` enum (`#[repr(u16)]`) provides 770+ CSS utility tokens (codes up to `0x408`). Each maps to a CSS class `.u{code}{declaration}`:

```rust
// In style_tokens.rs
BgApp = 0xC0,  // → .uC0{background:var(--a)}

// In components
el(El::Div).st([St::BgApp, St::Px4, St::Py2])
    .hover([St::BgSubtle])
    .sm([St::Px6])  // responsive breakpoint
```

### Adding a New Style Token

1. Add variant to `St` enum in `style_tokens.rs` (next code: `0x409`+)
2. Add CSS mapping to `St::css()` method
3. Add `(u16_code, "css")` to `UTIL_MAPPINGS` const

## Testing

```bash
cargo test --workspace
```

## Code Quality

### Before Committing

Always run these checks before committing code:

```bash
# Check for warnings and lint issues
cargo clippy --workspace

# Run all tests
cargo test --workspace

# Format code (if rustfmt is configured)
cargo fmt --all

# After breaking framework changes: the out-of-tree consumer must still build
[ -d ../claw-rwire ] && cargo check --manifest-path ../claw-rwire/Cargo.toml
```

**Goal: Zero warnings.** All clippy warnings should be fixed, not suppressed.

### Code Style Guidelines

**Prefer:**
- `entry().or_insert_with()` over `contains_key()` + `insert()` for HashMap
- `is_some_and()` / `is_none_or()` over `map_or(false/true, ...)`
- `strip_prefix()` / `strip_suffix()` over `starts_with()` + manual slicing
- `&[T]` over `&Vec<T>` in function parameters
- Eliding lifetimes when the compiler can infer them
- `.to_string()` over `format!("{}", x)` for simple conversions

**Avoid:**
- Unused imports, fields, methods, or traits
- `#[allow(dead_code)]` - remove dead code instead
- Backwards-compatibility shims for internal code
- Over-engineering: no abstractions for one-time operations

### Dead Code Policy

- **Remove unused code immediately** - don't comment it out or mark with `_`
- **Delete deprecated APIs** once migration is complete
- **Remove feature flags** for features that are now always-on
- **Clean up plan documents** after implementation is done

### When to Refactor

Refactor when:
- Adding a third similar pattern (Rule of Three)
- A function exceeds ~50 lines
- A module exceeds ~500 lines
- Test coverage for a module is below 60%

Don't refactor:
- During unrelated feature work
- Without test coverage
- For purely aesthetic reasons

### Deprecation Process

- We are in an experimental phase; breaking changes are allowed.
- Consumers: the in-workspace apps/examples (covered by `cargo test --workspace`,
  including `apps/llama-modnitor`) and the out-of-tree **`../claw-rwire`** (personal
  assistant app; other agents commit rwire changes from there). Do breaking changes,
  then fix consumers using compiler errors as guidance — and run the claw-rwire
  smoke-check from "Before Committing" so it doesn't rot silently. The per-change
  check for out-of-tree consumers is in `docs/downstream.md`; the team keeps their
  inventory internally.
- Versioning: 0.x semver discipline once published — breaking changes bump the
  minor and get a changelog entry, written as a fragment in `changelog.d/`
  (one file per PR, never `CHANGELOG.md` directly); the wire protocol is explicitly unstable
  (no compat matrix: the runtime ships from the same binary).

### Test Coverage

Each module should have:
- Unit tests in the module (`#[cfg(test)] mod tests`)
- Integration tests in `tests/` for public API
- Edge case coverage (empty inputs, large inputs, error conditions)

Test file naming: `tests/<module_name>.rs`

## E2E Debugging

When debugging browser interactions, use the Playwright MCP tools. A helper script is available:

```bash
# Restart the todo-combined server (kills existing, rebuilds, starts fresh)
./restart-server.sh

# Server logs go to /tmp/server.log
cat /tmp/server.log
```

### Debugging Workflow

1. **Start server**: `./restart-server.sh` or `cargo run -p todo-combined`
2. **Navigate**: Use `mcp__plugin_playwright_playwright__browser_navigate` to open http://127.0.0.1:9000
3. **Inspect DOM**: Use `mcp__plugin_playwright_playwright__browser_snapshot` to see element refs
4. **Interact**: Use `browser_click`, `browser_type` with element refs from snapshot
5. **Check logs**: `cat /tmp/server.log` for server-side events and errors
6. **Console**: Use `browser_console_messages` to check JS errors

### Tips

- Element refs (e.g., `ref=e33`) are used to target elements for interaction
- Always check server log after interactions to verify events are received
- For persistence debugging, restart server and check "Hydrated X entries" message
- Use `browser_snapshot` after clicks to see updated DOM state

## Common Issues

### "Address already in use"
Kill existing process: `fuser -k 9000/tcp`

### Handler not firing
- Check event type matches (Ev::Click vs Ev::Submit)
- Verify handler is registered (handler index in BIND_LOCAL opcode)

### State not updating
- Ensure state type derives `State`
- Check renderer is marked with `#[renderer]`
- Verify storage type matches expected behavior (memory vs persisted)

## Design Decisions

1. **Server-side state**: Simplifies client, enables server-side validation, natural fit for Rust.

2. **Binary protocol**: Compact, fast to parse, symbol interning reduces repetition.

3. **Lazy delivery**: the capsule is just the runtime; names (`MAP_DEF`) and CSS (`STYLE_DEF`) stream over the wire on first use, deduped per connection. No static tree-shaking.

4. **ItemRef for dynamic content**: Type-safe item binding without runtime string parsing or data attributes.

5. **Varint encoding**: Compact wire format for element refs and item indices (1-3 bytes instead of fixed 4).

6. **Theme as state**: Theme is a framework-provided state type (`&mut Theme` in handlers). A built-in renderer converts theme to CSS variables in a `<style>` element, patched reactively via the synced element system. Short variable names (`--a` through `--L`) minimize CSS size.
