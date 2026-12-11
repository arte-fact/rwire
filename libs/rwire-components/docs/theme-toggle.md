---
title: ThemeToggle
description: Button for switching between light and dark themes
order: 605
component: theme-toggle
---

## Import

```rust
use rwire_components::{ThemeToggle, ThemeToggleMode, ToggleSize};
```

## Usage

```rust
ThemeToggle::new()
    .on_toggle(toggle_theme_spec())
    .build()
```

## With Current Mode

```rust
// The icon shows the mode a click switches to
ThemeToggle::new()
    .mode(ThemeToggleMode::Dark)   // shows sun icon (switch to light)
    .on_toggle(toggle_theme_spec())
    .build()

ThemeToggle::new()
    .mode(ThemeToggleMode::Light)  // shows moon icon (switch to dark)
    .on_toggle(toggle_theme_spec())
    .build()

ThemeToggle::new()
    .mode(ThemeToggleMode::System) // shows monitor icon (following the OS)
    .on_toggle(toggle_theme_spec())
    .build()
```

## Sizes

```rust
ThemeToggle::new().size(ToggleSize::Sm).build()
ThemeToggle::new().size(ToggleSize::Md).build() // default
ThemeToggle::new().size(ToggleSize::Lg).build()
```

## Integration

```rust
#[handler]
fn toggle_theme(theme: &mut Theme) {
    theme.mode = theme.mode.toggle();
}
```

## Accessibility

- Renders a `<button>` with a sun, moon or monitor icon
- Icon changes based on the current mode
- Keyboard accessible via standard button interaction
