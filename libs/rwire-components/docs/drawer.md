---
title: Drawer
description: Slide-in panel from edge of screen with backdrop overlay
order: 601
component: drawer
---

## Import

```rust
use rwire_components::{Drawer, DrawerPosition};
```

## Usage

```rust
#[derive(State, Default)]
#[storage(memory)]
struct AppState {
    drawer_open: bool,
}

#[renderer]
fn render_drawer(state: &AppState) -> ElementBuilder {
    Drawer::new()
        .title("Navigation")
        .position(DrawerPosition::Left)
        .open(state.drawer_open)
        .on_close(close_drawer_spec())
        .content(sidebar_content())
        .build()
}
```

## Positions

```rust
Drawer::new().position(DrawerPosition::Left).build()  // slide from left (default)
Drawer::new().position(DrawerPosition::Right).build()  // slide from right
Drawer::new().position(DrawerPosition::Bottom).build() // bottom sheet: full width, up to 85% of the viewport height
```

## Parts

```rust
Drawer::new()
    .title("Panel Title")         // header title
    .open(true)                   // visibility (server-controlled)
    .on_close(close_handler_spec())    // close button and backdrop click
    .content(panel_content)       // main content
    .footer(panel_actions)        // optional footer
    .build()
```

## Accessibility

- Renders with backdrop overlay
- The close button (`aria-label="Close drawer"`) renders only when `on_close` is set, and triggers it
- Drawer visibility is server-controlled via the `open` flag; a closed drawer stays in the DOM, moved off-screen
- The panel carries `role="dialog"` and `aria-modal="true"`, even when closed
- There is no Escape handling and no focus trap yet ([#86](https://github.com/arte-fact/rwire/issues/86))
