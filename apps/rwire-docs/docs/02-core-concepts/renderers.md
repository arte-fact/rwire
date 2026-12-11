---
title: Renderers
description: Reactive UI regions that auto-update when state changes
order: 3
---

# Renderers

```rust
use rwire::{renderer, el, El, ElementBuilder, State};

#[derive(State, Default)]
#[storage(memory)]
struct Counter { count: i32 }

#[renderer]
fn render_count(state: &Counter) -> ElementBuilder {
    el(El::Span).text(&state.count.to_string())
}
```

A renderer is a function annotated with `#[renderer]` that reads state and returns an `ElementBuilder`. Whenever a handler mutates state, rwire automatically re-renders every renderer that depends on the changed fields.

## Synced Regions

Renderers create "synced regions" in the DOM -- subtrees that the server keeps in sync with the current state. Place a renderer call anywhere in your UI tree:

```rust
fn app() -> ElementBuilder {
    el(El::Div).append([
        el(El::H1).text("Counter"),
        render_count(),   // <-- synced region
        el(El::Button).text("+").on(Ev::Click, increment_spec()),
    ])
}
```

When `increment_spec()` modifies `Counter::count`, rwire re-calls `render_count()` and hashes its output: if the hash is unchanged nothing is sent, otherwise the region's content is re-sent and the runtime morphs it into the DOM.

A region is wrapped in a `<span>`: `<span id="__synced_N">` in the live page, `<span data-rwr>` in the static first paint. The wrapper has **no box**. Without a class, the base CSS (the global CSS that `.capsule_config(..)` adds) gives both `display: contents`, so the region's content lays out as if it were a direct child of the parent, in a grid or a flex row as well. Giving the wrapper a width, padding or border has no visible effect. To give it a box, style it: `render_count().st([St::Flex1])`, a pseudo class or a breakpoint makes the wrapper keep its box, in both renders.

## Independent Update Units

Each renderer is an independent update boundary. If your app has three renderers, only the ones affected by a state change will re-render:

```rust
#[renderer]
fn render_count(state: &Counter) -> ElementBuilder {
    el(El::Span).text(&state.count.to_string())
}

#[renderer]
fn render_label(state: &Counter) -> ElementBuilder {
    el(El::Span).text(&state.label)
}
```

If a handler only changes `count`, only `render_count` re-runs. The `#[renderer]` macro performs compile-time dependency analysis to determine which fields each renderer reads, using bitmask tracking for zero-cost runtime checks.

## Composing Renderers

Renderers return `ElementBuilder`, so they compose naturally with the rest of the element tree. You can nest renderers, place them inside loops, or use them conditionally:

```rust
fn dashboard() -> ElementBuilder {
    el(El::Div).append([
        render_header(),
        el(El::Div).class("content").append([
            render_stats(),
            render_items(),
        ]),
    ])
}
```

## Reading Several States

A renderer can take several `&State` parameters. Use this when one view combines state that
lives in different places, typically the per-connection selection or route plus a shared
snapshot:

```rust
use rwire::{el, renderer, El, ElementBuilder, State};

#[derive(State, Default)]
#[storage(memory)]
struct Selection { agent: String, scroll: u32 }

#[derive(State, Default)]
#[storage(shared)]
struct Fleet { agents: Vec<(String, String)>, polled_at: u64 }

#[renderer]
fn agent_status(selection: &Selection, fleet: &Fleet) -> ElementBuilder {
    let wanted = &selection.agent;
    let status = fleet
        .agents
        .iter()
        .find(|(name, _)| name == wanted)
        .map_or("unknown", |(_, status)| status.as_str());
    el(El::P).text(&format!("{wanted}: {status}"))
}
```

`agent_status()` is one region. It re-renders when `Selection::agent` or `Fleet::agents`
changes, once per change. It does not re-render when `Selection::scroll` or
`Fleet::polled_at` changes, and it ignores every other state type. A region that reads two
shared states subscribes to both, and the static first paint (SSR) paints every state the
region reads.

Rules for the signature:

- Every parameter is a `&T` with a distinct `T`. Repeating a state type, taking a `&mut`
  parameter or a tuple parameter is a compile error.
- **The first parameter is the region's primary type.** Nested-region matching uses it (see Nested
  Regions below), and so do the single-state accessors of the region.
- If the update pass has no copy of a state the region reads, the region renders from that
  state's `Default`.

### Dependency Rules

The macro works out the dependencies **separately for each parameter**:

| How the body uses the parameter | Dependencies for that state |
|---|---|
| reads `param.field` (also `param.field.len()`, `&param.field`, …) | only those fields |
| uses the whole value (`param.method()`, passes `param` to a function, uses `param` itself in a closure) | `always()`: any change of that state |
| reads it inside a macro (`format!("{}", param.x)`, `format!("{param:?}")`) | `always()`: the analysis cannot see into macro tokens |
| never mentions it, in a **multi-state** renderer | **empty**: field changes of that state never re-render the region |
| never mentions it, in a **single-state** renderer | `always()`, as before multi-state renderers existed |

An empty set still lets the region render once, and re-render on whole-change passes
(`ChangeSet::all()`, which a route swap and `SharedServerState::update_shared` send). It
ignores field-level changes: handler writes, `update_shared_changed` and `update_shared_if`
with a field set. A multi-state renderer whose parameters are all unread renders once and then
only on whole-change passes.

To keep a narrow mask on a field that you print, bind it to a local outside the macro, as
`agent_status` does with `wanted`. To make a multi-state region follow a state whose fields
it does not otherwise need, read the field that changes:

```rust
#[derive(State, Default)]
#[storage(shared)]
struct Tick { n: u64 }

/// Wall-clock time (UTC) as "HH:MM".
fn now_hhmm() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("{:02}:{:02}", secs / 3600 % 24, secs / 60 % 60)
}

#[renderer]
fn fleet_header(fleet: &Fleet, tick: &Tick) -> ElementBuilder {
    let count = fleet.agents.len();
    let _ = tick.n; // without this read, a `Tick::n` change never reaches the region
    let now = now_hhmm();
    el(El::P).text(&format!("{count} agents at {now}"))
}
```

### Trigger Renderers: `#[renderer(always)]`

`#[renderer(always)]` gives every parameter `RendererDeps::always()`: the region re-renders on
any change of any state it reads, whatever the body reads. Use it for a **trigger renderer**,
which reads no field and uses its state only as a signal to run again, such as a clock whose
output comes from the system time:

```rust
#[renderer(always)]
fn clock(_tick: &Tick) -> ElementBuilder {
    el(El::Span).text(&now_hhmm())
}
```

A background task drives it:

```rust
let mut server = Server::bind("127.0.0.1:9000")?.root(clock);
let shared = server.shared_state();
tokio::spawn(async move {
    let mut every = tokio::time::interval(std::time::Duration::from_secs(60));
    loop {
        every.tick().await;
        shared.update_shared::<Tick>(|tick| tick.n += 1);
    }
});
server.run().await
```

A single-state renderer with an unread parameter already falls back to `always()`, so the
attribute only makes the intent explicit there. It is required when the trigger is an unread
parameter of a multi-state renderer and the trigger state changes field by field (a handler,
or `update_shared_changed`). Because `always` applies to every parameter, it also drops the
field masks of the other parameters. To keep those masks, read the trigger field as
`fleet_header` does. `always` is the only attribute: any other `#[renderer(...)]` argument is
a compile error. Use it also when the dependencies cannot be determined statically (fields
reached through methods or dynamic indexes).

## Regions Without the Macro: `region` and `region_with_deps`

Inside a renderer you can open a region over another state from a closure. The closure can
capture values computed by the parent:

```rust
use rwire::{el, renderer, El, ElementBuilder, RendererDeps, State};

#[derive(State, Default)]
#[storage(memory)]
struct Me { token: u64 }

#[derive(State, Default)]
#[storage(shared)]
struct Room { title: String, moves: Vec<String> }

fn board(room: &Room, token: u64) -> ElementBuilder {
    el(El::Ol).append(
        room.moves
            .iter()
            .map(move |m| el(El::Li).text(&format!("{m} (seen by {token})"))),
    )
}

#[renderer]
fn table(me: &Me) -> ElementBuilder {
    let token = me.token; // copy it out: the closure must be 'static
    el(El::Div).append([
        ElementBuilder::region_with_deps::<Room>(
            |room| el(El::H2).text(&room.title),
            RendererDeps::from_fields(&[Room::FIELD_TITLE]),
        ),
        ElementBuilder::region::<Room>(move |room| board(room, token)).with_name("table.board"),
    ])
}
```

- `ElementBuilder::region::<S>(f)` re-renders on any change of `S`. It is the short form of
  `synced_with_storage::<S, _>(f, RendererDeps::always())`.
- `ElementBuilder::region_with_deps::<S>(f, deps)` re-renders only when a field in `deps`
  changes.
- `.with_name("…")` labels the region in `RWIRE_TRACE` (see below). A `#[renderer]` is
  already named after its function, and `.with_name` overrides that name.

### Several States from a Closure: `synced_multi`

A `#[renderer]` cannot capture values. A region that captures a value, such as a session id,
**and** reads several states uses `ElementBuilder::synced_multi`. Pass one `ReadSpec` per
state, with explicit dependencies. The render closure receives a lookup that resolves each
state by `TypeId`:

```rust
use std::any::TypeId;
use rwire::{el, El, ElementBuilder, ReadSpec, RendererDeps, State};

#[derive(State, Default)]
#[storage(memory)]
struct Draft { text: String, cursor: u32 }

fn session_card(sid: u64) -> ElementBuilder {
    ElementBuilder::synced_multi(
        vec![
            ReadSpec::new::<Draft>(RendererDeps::from_fields(&[Draft::FIELD_TEXT])),
            ReadSpec::new::<Fleet>(RendererDeps::from_fields(&[Fleet::FIELD_AGENTS])),
        ],
        move |lookup| {
            let draft = lookup(TypeId::of::<Draft>())?.downcast_ref::<Draft>()?;
            let fleet = lookup(TypeId::of::<Fleet>())?.downcast_ref::<Fleet>()?;
            let n = fleet.agents.len();
            Some(el(El::P).text(&format!("session {sid}: {n} agents, draft {}", draft.text)))
        },
    )
    .with_name("session_card")
}
```

- The first `ReadSpec` is the primary read, as the first parameter of a `#[renderer]` is.
- The dependencies are the ones you write: the macro does not analyse a closure. A
  `Draft::cursor` change does not re-render this region. Pass `RendererDeps::always()` for a
  state whose use you cannot list field by field.
- Returning `None`, for example when a lookup fails, renders nothing for that pass.
- A `synced_multi` region has no name until you call `.with_name`.

Use this form when the region reads **data outside its parameters**, such as a process-global
snapshot behind a lock. A `#[renderer]` parameter that is used only as a trigger while the
data comes from such a snapshot is an unread parameter. In a multi-state renderer it gets an
empty mask and does not follow that state's field changes. Give it explicit dependencies
here, or use `#[renderer(always)]`. Better still, move the snapshot into a `shared` state:
the region is then subscribed to it and painted by SSR.

## Nested Regions

A region placed inside another region's output is a nested region. In an update pass:

- **A nested region re-renders on a change of its own state**, without its parent.
- **A change of an ancestor's state reaches every level.** A re-rendered region re-creates
  the renderers of its nested regions, which may capture new values, so the update pass
  re-renders every nested region below it. This holds even when an intermediate region's own
  output did not change. Each region is still sent only if its output changed.
- **A region that first appears during an update pass renders its content.** It can read a
  state this connection has never used. The pass renders it from that state's `Default` and
  then stores that copy as the connection's state, so later passes and handlers use it. A
  shared state read for the first time this way gets its cache entry and subscription, so
  later broadcasts reach the region.
- **A region whose position shifts keeps working.** A region without identity is matched by
  its position among the siblings that have the same primary type. When a sibling is inserted
  before it, the region can be registered again under a new id, and its content is painted
  into the new span. Give siblings that can move a stable key with `.with_identity(key)`, and
  they keep their id.

The update pass walks the whole subtree of a re-rendered region, whatever the masks of its
nested regions. A twelve-level chain costs twelve renderer calls per pass. Keep fast-changing
state out of the parents of large subtrees.

## Split, Nest, or Combine?

- **One multi-state region instead of an aggregate state.** When a view needs per-connection
  state and shared state, read both where they live. Copying the shared snapshot into a
  per-connection aggregate makes stale copies to keep up to date. Moving per-user fields into
  the shared state leaks them to every connection. With a multi-state renderer, each state
  keeps its own field mask.
- **Split a region** when its parts change at different rates or depend on different fields.
  A clock next to a long list belongs in its own region, so each tick re-renders the clock
  and not the list. A region always re-renders as a whole.
- **Nest a closure region** when the inner view needs a value only the parent computes, such
  as a token or a tab picked from per-connection state. Each change of the parent re-renders
  the whole nested subtree, so keep the parent's state slow-changing.

## Reading `RWIRE_TRACE`

Run the server with `RWIRE_TRACE=1` and each update pass prints one line per region on
stderr. Regions are printed by wire id, followed by the region's name in parentheses when it
has one:

```text
[rwire-trace] se=0 (agent_status) RENDER
[rwire-trace] se=1 (fleet_header) skip: state-type
[rwire-trace] se=0 (agent_status) skip: deps mask=0x1 always=false changes=ChangeSet { mask: 2, all_changed: false }
[rwire-trace] se=0 skip: hash unchanged
[rwire-trace] se=0 (agent_status) RENDER
[rwire-trace] se=2 nested of 0: RENDER
[rwire-trace] se=2 nested of 0: skip: hash unchanged
```

| Line | Meaning |
|---|---|
| `RENDER` | the renderer ran in this pass |
| `skip: state-type` | the changed state is not one of the region's reads |
| `skip: deps mask=… changes=…` | the region reads the changed state, but none of the changed fields |
| `skip: hash unchanged` | the renderer ran but its output is identical, so nothing is sent. For a top-level region this line comes **before** its `RENDER` line |
| `nested of P: …` | a nested region re-rendered because its parent `P` was re-rendered |

The `mask` printed on a `skip: deps` line is the mask of the region's **primary** read. The
`hash unchanged` and `nested of` lines print the id only. To find a nested region's name,
find its id on a `RENDER` line of an earlier pass.

## Key Differences from React

Unlike React components, rwire renderers do not receive props or manage local component state. The state struct is the single source of truth, and renderers are pure read-only projections of that state. There is no virtual DOM diffing on the client -- the server computes the diff and sends binary patch operations.
