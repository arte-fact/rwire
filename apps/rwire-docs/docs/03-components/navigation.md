---
title: Navigation Components
description: NavMenu, Breadcrumb, Tabs, Pagination, and routing
order: 3
---
# Navigation Components

## Client-Side Routing with Link

rwire has two `Link` types. For client-side navigation, use `rwire::Link` (from the router module). It creates `<a>` elements with `data-route` so the JS runtime intercepts clicks, updates the URL via `history.pushState`, and sends a route message over WebSocket instead of causing a full page reload.

```rust
use rwire::Link;

// Text link -- client-side route change
Link::to("/docs", "Documentation")

// Link with custom content (icons, badges, etc.)
Link::to_with_content("/settings", settings_icon)
```

For styled external links, use `rwire_components::Link`:

```rust
use rwire_components::Link;

// External link (opens in new tab with rel="noopener noreferrer")
Link::external("https://github.com/example/rwire")
    .text("GitHub")
    .build()

// Internal styled link (no client-side routing -- use rwire::Link for that)
Link::new("/about").text("About").build()
```

### Routing Setup

Register the routes on the server with `.routes(Router)`, and put `outlet()` in the root where the page swaps (a `Router` without an outlet stops `run()`). Each view takes the route's `&RouteParams`:

```rust
use rwire::{el, outlet, El, ElementBuilder, Router, Server};

Server::bind("127.0.0.1:9000")?
    .root(shell)
    .routes(
        Router::new()
            .page("/", |_| home())
            .page("/docs", |_| docs())
            .page("/docs/:slug", |params| doc_page(params.get("slug").unwrap_or(""))),
    )
    .run()
    .await

fn shell() -> ElementBuilder {
    el(El::Div).append([nav_bar(), outlet()])
}
```

The `examples/router` app is the complete version, and the [Router](/docs/05-advanced/router) page explains the model.

---

## NavMenu

Horizontal navigation bar with active-path highlighting.

```rust
use rwire_components::{NavMenu, NavItem};

NavMenu::new()
    .item(NavItem::new("Home", "/"))
    .item(NavItem::new("Docs", "/docs"))
    .item(NavItem::new("API", "/api"))
    .active_path("/docs")
    .build()
```

Active items get a `BgEmphasis` background and `TextDefault` color. Inactive items show `TextMuted` with hover highlighting.

---

## Breadcrumb

Trail of navigation links showing the current location in a hierarchy.

```rust
use rwire_components::Breadcrumb;

Breadcrumb::new()
    .item("Home", Some("/"))
    .item("Products", Some("/products"))
    .item("Laptop", None::<&str>)  // current page, no link
    .build()
```

The last item renders as text (not a link) with `aria-current="page"`. Earlier items are client-routed links (`.external_links()` makes them plain anchors, for a trail that leaves the app) with a `/` separator generated via CSS `::after`. Below the `md` breakpoint only the direct parent and the current page show.

---

## Tabs

Tab navigation with content panels. All panels render; the inactive ones are hidden.

```rust
use rwire_components::{Tabs, Tab};

Tabs::new()
    .tab(Tab::new("Overview", overview_content.build()))
    .tab(Tab::new("Settings", settings_content.build()))
    .tab(Tab::new("History", history_content.build()))
    .active(0)
    .build()
```

Tab buttons use `role="tab"` and panels use `role="tabpanel"`. The active tab shows an accent-colored bottom border. Connect `.active()` to server state and `.on_select(spec)` to a handler: each tab sends its 0-based index, read with `ctx.item_index()`. Left/Right, Home and End move between tabs from the keyboard.

---

## Pagination

Page navigation with Previous/Next buttons and page numbers. `.on_page(spec)` makes every button send its 1-based page, read with `ctx.item_index()`.

```rust
use rwire_components::Pagination;

Pagination::new()
    .current_page(3)
    .total_pages(10)
    .max_visible(5)
    .on_page(go_to_page_spec())
    .build()
```

The component shows at most `max_visible` page buttons (the first, the last and a window around the current page), with an ellipsis for the pages left out. The current page shows an accent background with `aria-current="page"`. Previous and Next buttons are automatically disabled at the boundaries. Pages are 1-indexed.
