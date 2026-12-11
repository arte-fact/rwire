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
    .build()
```

`.max_visible(..)` exists but is not applied yet: the component shows the current page with its
neighbours, plus the first and last pages when they are not next to it (see Limits).

## Limits

Pagination is display-only today ([#85](https://github.com/arte-fact/rwire/issues/85)): the
buttons bind no event and there is no page handler. Near the ends, buttons are missing: the
first page's button only shows from page 3 on, and the last page's only up to two pages before
it. So on page 1 or the last page the current page has no button, and on page 2 (or the one
before the last) page 1 (or the last page) has none. For working navigation, render your own links or
buttons.

## Accessibility

- Prev/Next buttons are disabled at boundaries
- Current page is visually highlighted with accent styling (except on the first and last page, which have no button, see Limits)
- Page buttons render within a list for screen reader context
