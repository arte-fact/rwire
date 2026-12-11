---
title: Pagination
description: Page navigation with prev/next and page numbers
order: 504
component: pagination
---

## Import

```rust
use rwire_components::Pagination;
```

## Usage

```rust
Pagination::new()
    .current_page(3)
    .total_pages(10)
    .build()
```

## Options

```rust
Pagination::new()
    .current_page(5)     // 1-indexed current page
    .total_pages(20)     // total number of pages
    .max_visible(7)      // page buttons shown (default 5, at least 3)
    .on_page(go_to_page_spec()) // each button sends its page
    .build()
```

When the pages do not fit in `max_visible` buttons, the first and last pages show, with a window
of `max_visible - 2` pages around the current one and an ellipsis for the pages left out. The
current page always shows.

## Changing Page

```rust
#[handler]
fn go_to_page(state: &mut AppState, ctx: &EventContext) {
    if let Some(page) = ctx.item_index() {
        state.page = page; // 1-based
    }
}
```

Previous and Next send the page before and after; they bind nothing when disabled.

## Accessibility

- Prev/Next buttons are disabled at boundaries
- The current page is highlighted with accent styling and carries `aria-current="page"`
- Page buttons render within a list for screen reader context
