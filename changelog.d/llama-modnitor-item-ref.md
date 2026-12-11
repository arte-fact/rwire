### Changed: llama-modnitor reads its rows through `ItemRef`

The node handlers of `apps/llama-modnitor` read `ctx.item_ref::<LlmNode>()` and `get`/`get_mut` instead of the untyped `ctx.item_index()` (#70). Flag rows, whose param packs a node and a row position into one number, use their own marker type (`ItemRef<FlagRow>`), so a flag ref cannot be read as a node; the packing bounds (rows below 4096, the varint maximum of 4,210,687) are documented and checked in debug builds; the varint module's header now states that maximum correctly. No behaviour change.
