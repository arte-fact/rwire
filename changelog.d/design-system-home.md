### Changed: the design-system home counts components and guides apart

- `ComponentEntry` has a `kind: EntryKind` (`Component` or `Guide`), set on every catalogue entry,
  and `is_guide()`: the 5 guide pages (three-column shell, navigation, tones, surfaces, density)
  are marked in the data; a test pins 65 components and 5 guides.
- The design-system home shows "65 components and 5 guides", counts only components in the
  category cards, and lists the guides in their own section.
- The card titles take the theme's text colour (they showed the browser's link blue), and the
  grid goes 1 → 2 → 3 columns, with no horizontal overflow at 375 px.
