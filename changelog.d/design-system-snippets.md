### Fixed: every design-system code snippet compiles

- The playground's generated snippets compile for every catalogue entry and every combination it
  offers (each variant, the bool props all off and all on): 300 distinct snippets, kept in
  `libs/rwire-components/tests/snippets/generated.rs`, compiled and rendered by
  `tests/snippets_compile.rs`, and checked current by `tests/snippets_current.rs`
  (`UPDATE_SNIPPETS=1` regenerates). 45 did not compile before: the two guide pages, components
  whose constructor takes arguments, Input's `.type(...)` (the method is `input_type`), missing
  `Icon`/`Tone` imports, text props shown as bools, and playground-only toggles.
- `TextareaSize` is exported.
- The Button playground offers the `Outline` intent and the `Xs` size.
