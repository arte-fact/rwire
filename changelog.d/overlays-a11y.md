### Fixed: Modal, Drawer and DropdownMenu follow the dialog and menu patterns (#86)

- Escape closes an open Modal or Drawer (it clicks the close button, so it needs `on_close`) and an open DropdownMenu, through the runtime's `data-kbd` hook.
- An open Modal or Drawer takes the focus, keeps Tab inside, and gives the focus back to the opener on close; an open menu focuses its first item, and Up/Down, Home and End move between items. This is the `a11y` runtime extension (2.4 KB, 1.1 KB gzipped, loaded on first use).
- A closed overlay is `inert` and `aria-hidden` (it stays in the DOM for its transition).
- The focus trap skips hidden inputs and anything inert, hidden, `aria-hidden` or not rendered. Overlays nest (a menu in a dialog): each gives the focus back to its own opener, and Escape closes the innermost one (the last `[data-kbd="escape"]` in the page).
- Downstream: a closed Modal, Drawer or DropdownMenu is now `inert`, so tests or scripts that reach into a closed overlay find nothing focusable or clickable there.
- The DropdownMenu trigger carries `aria-haspopup="menu"` and `aria-expanded`.
