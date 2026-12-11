### Fixed: Modal, Drawer and DropdownMenu follow the dialog and menu patterns (#86)

- Escape closes an open Modal or Drawer (it clicks the close button, so it needs `on_close`) and an open DropdownMenu, through the runtime's `data-kbd` hook.
- An open Modal or Drawer takes the focus, keeps Tab inside, and gives the focus back to the opener on close; an open menu focuses its first item, and Up/Down, Home and End move between items. This is the `a11y` runtime extension (now 1.9 KB, 0.9 KB gzipped, loaded on first use).
- A closed overlay is `inert` and `aria-hidden` (it stays in the DOM for its transition).
- The DropdownMenu trigger carries `aria-haspopup="menu"` and `aria-expanded`.
