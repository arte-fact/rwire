### Fixed: the examples gallery lists every example (#82)

- The gallery showed 4 of the 11 examples. It now also lists router, async-action,
  nested, chat, push, editor and audio, and a test keeps every `examples/` directory
  listed.
- Each card's code preview starts at the example's first state, handler or renderer
  instead of its doc comment and imports.
- The todo-combined card says it wires SQLite persistence (it was tagged "Local
  Storage"), and the design-system card counts 65 components.
