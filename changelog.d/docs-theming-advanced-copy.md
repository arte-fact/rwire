### Fixed: theming and advanced docs match the code (#82)

- Theming describes the current design: the theme is state (mode, palette, style and
  radius change at runtime), there are no `data-theme` selectors, utility and
  breakpoint rules stream over the wire instead of being tree-shaken, and the
  capsule's CSS layers are the real ones. `--l` is text-high and `--j` text-muted
  (also in CLAUDE.md). Fonts: web fonts on `CapsuleConfig`, stacks on `Theme::fonts`.
- The palettes and styles pages list every built-in (cloth, `ThemeStyle::flat()`,
  `styles::cloth()` / `styles::studio()`).
- The rwire crate description gives the real runtime size (~22KB, ~8KB gzipped), not ~13KB.
- Disconnected sessions are kept 24 hours, not 5 minutes (docs and two code comments).
- Scaling: `idle_timeout` and `state_memory_limit` are documented as not enforced yet
  (#89), and the frame and message limits are the real ones.
- Auth: a section on delegated auth (`auth_with`), and the login cookie no longer
  claims an automatic `Secure` flag (#90).
- The comparison table gives gzipped client runtimes, the same figures as the website: rwire
  ~8KB, LiveView ~47KB, htmx 2 ~17KB (re-measured from unpkg), Blazor ~200KB (not gzipped).
- Sizes, opcode names, varint ranges, unknown style tokens and the item-ref sample are
  corrected across client-actions, comparison, config, item-ref, router and capsule size.
