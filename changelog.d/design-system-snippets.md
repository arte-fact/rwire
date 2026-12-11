### Fixed: every design-system code snippet compiles

- The playground's generated snippets compile for every catalogue entry: every variant-axis value
  one at a time, plus the bool props all off and all on (304 distinct snippets), kept in
  `libs/rwire-components/tests/snippets/generated.rs`, compiled and rendered by
  `tests/snippets_compile.rs`, and checked current by `tests/snippets_current.rs`
  (`UPDATE_SNIPPETS=1` regenerates). 45 of them did not compile before: the two guide pages,
  components whose constructor takes arguments, Input's `.type(...)` (the method is
  `input_type`), missing `Icon`/`Tone` imports, text props shown as bools, and playground-only
  toggles.
- `TextareaSize` is exported (additive public API; part of #90).
- The Button playground offers the `Outline` intent and the `Xs` size.
