### Added: documentation for multi-state renderers and nested regions

- The Renderers guide (`apps/rwire-docs/docs/02-core-concepts/renderers.md`) covers renderers
  that read several states: the signature and its primary type, the per-parameter dependency
  rules (an unread parameter gets an empty mask in a multi-state renderer and keeps `always()`
  in a single-state one; a read inside a macro falls back to `always()`),
  `#[renderer(always)]` for trigger renderers, `region::<S>` / `region_with_deps`,
  `synced_multi` with `ReadSpec` for a multi-state region built from a closure, region names
  and how to read `RWIRE_TRACE`. It also describes how nested regions behave in an update
  pass, when to split or nest a region, that region wrappers are boxless
  (`display: contents`), and when to use one multi-state region instead of an aggregate state.
  `state.md` lists `shared` storage, and `elements.md` lists the region builder methods.
- The agent skill (`skills/rwire/`): the model, two recipes (a pane over the route and a
  shared fleet; a clock region), and pitfalls for the nested-region bugs fixed in PR #33 (with
  the workarounds to remove after bumping), the empty mask of an unread parameter, and trigger
  renderers. The verification page lists the CI checks, including the `persist` feature gate
  for tests that use `#[storage(persisted)]`.
- `docs/archive/multi-state-renderers.md` is marked as shipped. `README.md` and `CLAUDE.md` no longer
  say a renderer takes exactly one state.
