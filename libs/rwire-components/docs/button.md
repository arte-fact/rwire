---
title: Button
description: Button with intent variants, sizes, and loading state
order: 200
component: button
---

## Import

```rust
use rwire::Icon;
use rwire_components::{Button, ButtonIntent, ButtonSize};
```

## Usage

```rust
// Convenience constructors
Button::primary("Save").build()
Button::secondary("Cancel").build()
Button::ghost("More options").build()
Button::outline("Filter").build()
Button::destructive("Delete").build()
Button::icon_only(Icon::Menu, "Open menu").build()  // the label is its accessible name

// Full configuration
Button::new()
    .intent(ButtonIntent::Primary)
    .size(ButtonSize::Lg)
    .text("Submit")
    .on_click(submit_handler_spec())  // builds: returns the ElementBuilder
```

`.on_click()` builds the button, binds the click and wraps it in an action-reflection region: a spinner while a deferred action is loading, the destructive look with a tooltip when it fails. `.reflect(false)` before it gives a plain click binding. Set `title`, `data`, `attr`, `aria_label` and the like on the `Button` before `.on_click()`: anything chained after it lands on the wrapper.

## Variants

```rust
Button::new().intent(ButtonIntent::Primary).build()     // solid accent
Button::new().intent(ButtonIntent::Secondary).build()   // subtle border
Button::new().intent(ButtonIntent::Ghost).build()       // transparent
Button::new().intent(ButtonIntent::Outline).build()     // bordered, muted text
Button::new().intent(ButtonIntent::Destructive).build()  // red
```

## Sizes

```rust
Button::new().size(ButtonSize::Xs).build() // 24px height
Button::new().size(ButtonSize::Sm).build() // 28px height
Button::new().size(ButtonSize::Md).build() // 36px height (default; follows the theme's density)
Button::new().size(ButtonSize::Lg).build() // 44px height
```

## States

```rust
Button::primary("Save").disabled(true).build()
Button::primary("Saving...").loading(true).build()
Button::primary("Submit").full_width(true).build()
```

## Accessibility

- Renders a native `<button>` element
- Disabled state sets the `disabled` attribute
- Use descriptive text for screen reader clarity
