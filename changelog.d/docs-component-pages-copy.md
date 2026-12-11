### Fixed: the component pages match the components (#82)

- Samples compile: no `.build()` after `on_click` / `on_change` (they already return the
  `ElementBuilder`), `Image::rounded()` / `full_width()` take no argument, `Tab::new`
  takes an owned title, and the Textarea page no longer imports the unexported
  `TextareaSize` (#90).
- Text, number and choice inputs in the samples carry a stable `.id(..)`.
- Button: its `icon`, `data`, `attr`, `title` and `submits` options; the `Outline` intent, the `Xs` size, `icon_only`, and what `on_click`'s action
  reflection adds. AppShell: 264px sidebar, the shell's own landmarks, a "Three Columns"
  section. Drawer: the bottom sheet and `.footer`. Image: the aspect ratios.
- Accessibility notes say what the components do today: Modal, Drawer and DropdownMenu
  have no Escape or focus trap (#86); FormField links no help or error text (#87);
  CopyButton and Tag's remove button have no accessible name (#88); Tabs and Pagination
  bind no events (#85); Toast is `role="alert"`; the ThemeToggle icon shows the mode a
  click switches to.
