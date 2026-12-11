### Changed: llama-modnitor reads its node rows through `ItemRef`

The node handlers of `apps/llama-modnitor` read `ctx.item_ref::<LlmNode>()` and `get`/`get_mut` instead of the untyped `ctx.item_index()` (#70). The flag-row handlers keep the raw index: their param packs a node and a row position into one number. No behaviour change.
