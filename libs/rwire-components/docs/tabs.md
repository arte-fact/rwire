---
title: Tabs
description: Tab navigation with content panels
order: 503
component: tabs
---

## Import

```rust
use rwire_components::{Tabs, Tab};
```

## Usage

```rust
Tabs::new()
    .tab(Tab::new("Overview", overview_content.build()))
    .tab(Tab::new("Settings", settings_content.build()))
    .tab(Tab::new("History", history_content.build()))
    .active(0)
    .build()
```

## Active Tab

```rust
// Set the active tab by 0-based index
Tabs::new()
    .tab(Tab::new("Tab 1", content1.build()))
    .tab(Tab::new("Tab 2", content2.build()))
    .tab(Tab::new("Tab 3", content3.build()))
    .active(1) // "Tab 2" is active
    .build()
```

## Switching Tabs

```rust
#[handler]
fn select_tab(state: &mut AppState, ctx: &EventContext) {
    if let Some(index) = ctx.item_index() {
        state.active_tab = index;
    }
}

Tabs::new()
    .tab(Tab::new("Overview", overview_content.build()))
    .tab(Tab::new("Settings", settings_content.build()))
    .active(state.active_tab)
    .on_select(select_tab_spec()) // each tab sends its 0-based index
    .build()
```

## Dynamic Tabs

```rust
// Build tabs from a list
let mut tabs = Tabs::new();
for section in &sections {
    tabs = tabs.tab(Tab::new(section.title.clone(), render_section(section).build()));
}
tabs.active(current_tab).build()
```

## Accessibility

- Tab headers are `<button role="tab">` elements; with `.on_select(..)` a click chooses a tab, and Left/Right (wrapping), Home and End move to a tab and choose it (the `a11y` runtime extension, loaded by the page on first use)
- Only the active tab is in the tab order (`tabindex` 0, the others -1)
- All panels render; inactive ones are hidden
- Use server state to track the active tab index
