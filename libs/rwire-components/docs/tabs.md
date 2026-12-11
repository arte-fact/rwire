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

- Tab headers are `<button role="tab">` elements, but nothing is bound on them yet: clicking a tab or pressing an arrow key does nothing ([#85](https://github.com/arte-fact/rwire/issues/85)). Switch tabs with controls of your own (links, buttons) that set the active index
- All panels render; inactive ones are hidden
- Use server state to track the active tab index
