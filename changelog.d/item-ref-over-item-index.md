### Changed: the docs steer row handlers to `item_ref::<T>()`

`EventContext::item_index()` stays, documented as the untyped reading for a positional payload that is not a row (such as `StreamedContent`'s load-more count). For rows, the docs, the agent skill and CLAUDE.md point to `ctx.item_ref::<T>()` with `get` / `get_mut`, and to a marker type for a param that packs several positions (#95). No API change.
