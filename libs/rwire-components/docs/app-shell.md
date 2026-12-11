---
title: AppShell
description: Full-page layout with header, optional sidebar, and main content area
order: 104
component: app-shell
---

## Import

```rust
use rwire_components::{AppShell, MobilePane};
```

## Usage

```rust
AppShell::new()
    .header(header_content.build())
    .sidebar(nav_menu.build())
    .main(page_content.build())
    .build()
```

## Customizing Dimensions

```rust
AppShell::new()
    .sidebar_width(300)   // sidebar width in pixels (default: 264)
    .header_height(64)    // header height in pixels (default: 56)
    .header(header.build())
    .main(content.build())
    .build()
```

## Without Sidebar

```rust
// Header + main content only
AppShell::new()
    .header(header.build())
    .main(content.build())
    .build()
```

## Three Columns

With a right-hand panel the shell lays out sidebar, main and panel in a full-height row:

```rust
AppShell::new()
    .sidebar(sidebar.build())
    .main(conversation)
    .panel(Some(terminal))        // None: no panel
    .panel_width(340)             // the default
    .collapsed(false)             // fold the sidebar away
    .resizable(on_resize_spec())  // drag handles; the handler reads ctx.data("pane") and ctx.data("w")
    .mobile(MobilePane::Main)     // the column a phone shows
    .build()
```

- Below 1100px the panel becomes a drawer over the main column; below 760px one column shows, the one `mobile(..)` names. `.breakpoints(one_column, drawer)` moves both thresholds.
- `.collapsible_sidebar(true)` / `.collapsible_panel(true)` let the visitor fold a column client-side; `.sidebar_collapsed(..)` / `.panel_collapsed(..)` set the initial state, and `AppShell::sidebar_toggle()` / `panel_toggle()` render the toggles.
- The drawer is the app's to manage: close it with `panel(None)` and move the focus into it and back.

## Accessibility

- The shell renders the `<header>`, `<aside>` and `<main>` landmarks around the slots (`.landmarks(false)` turns them off for a shell embedded in a page that has its own `<main>`); put a `<nav>` inside the sidebar
- Header should contain the primary navigation or site title
