### Fixed: client toggles first met after a connection's first render are bound

- A `Target` or `Selector` type absent from a connection's first render had
  no client slot, and every update skipped its bindings: the control stayed
  dead for the rest of the connection. Sessions survive a reload and the
  first render is the page the session left, so a page without a code block
  followed by one with code left every copy button of that page showing both
  icons (`rwire-markdown`'s `CopiedCode`).
- An update now allocates the next slot for such a type and emits its
  `INIT_TARGET` / `INIT_SELECTOR` before the first binding, with the defaults
  the first render would have used; the connection keeps the slot for later
  updates. No runtime or wire change: both opcodes already existed and the
  runtime applies them anywhere in a batch.

### Changed (breaking): `build_synced_update_with_known_symbols` takes the client-action indices mutably

- Its last parameter is now `Option<&mut ClientActionIndices>` (was
  `Option<&ClientActionIndices>`): the update records the slots it allocates
  for types first met after the first render. Callers passing `None` compile
  unchanged; a caller passing `Some(&indices)` passes `Some(&mut indices)`.
