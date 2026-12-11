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

`.max_visible(..)` exists but is not applied yet: the component shows the first page, the
current page with its neighbours, and the last page.

## Limits

Pagination is display-only today ([#85](https://github.com/arte-fact/rwire/issues/85)): the
buttons bind no event and there is no page handler, and on the first or last page the current
page is not rendered as a highlighted button. For working navigation, render your own links or
buttons.

## Accessibility

- Prev/Next buttons are disabled at boundaries
- Current page is visually highlighted with accent styling (except on the first and last page, see Limits)
- Page buttons render within a list for screen reader context
