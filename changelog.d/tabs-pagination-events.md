### Added: Tabs and Pagination are interactive (#85)

- `Tabs::on_select(spec)`: each tab sends its 0-based index (`ctx.item_index()`); Left/Right, Home and End move between tabs from the keyboard.
- `Pagination::on_page(spec)`: every page button, Previous and Next send their 1-based page; `max_visible` is applied (first, last and a window around the current page), and the current page always shows (it was missing on the first and last pages).
- rwire: a core `a11y` runtime extension (`/_rw/ext/a11y.js`, 534 B, loaded on first use like `vim`) for the keyboard patterns, and `ElementBuilder::extensions()`.
