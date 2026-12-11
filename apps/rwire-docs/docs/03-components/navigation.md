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

Tab buttons use `role="tab"` and panels use `role="tabpanel"`. The active tab shows an accent-colored bottom border. Connect `.active()` to server state. The tab buttons bind no event yet ([#85](https://github.com/arte-fact/rwire/issues/85)), so switching tabs needs controls of your own that set that state.

---

## Pagination

Page navigation with Previous/Next buttons and page numbers. It is display-only today: the buttons bind no event and `max_visible` is not applied yet ([#85](https://github.com/arte-fact/rwire/issues/85)).

```rust
use rwire_components::Pagination;

Pagination::new()
    .current_page(3)
    .total_pages(10)
    .max_visible(5)
    .build()
```

The component auto-generates page buttons with ellipsis for large ranges. The current page shows an accent background with `aria-current="page"`. Previous and Next buttons are automatically disabled at the boundaries. Pages are 1-indexed.
