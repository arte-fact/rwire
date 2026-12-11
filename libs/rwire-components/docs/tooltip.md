---
title: Tooltip
description: CSS-only tooltip that appears on hover and focus
order: 406
component: tooltip
---

## Import

```rust
use rwire_components::{Tooltip, TooltipPosition};
```

## Usage

```rust
Tooltip::new("Delete this item")
    .position(TooltipPosition::Top)
    .child(Button::primary("Delete").build())
    .build()
```

## Positions

```rust
Tooltip::new("Top tooltip").position(TooltipPosition::Top).child(trigger).build()
Tooltip::new("Bottom").position(TooltipPosition::Bottom).child(trigger).build()
Tooltip::new("Left").position(TooltipPosition::Left).child(trigger).build()
Tooltip::new("Right").position(TooltipPosition::Right).child(trigger).build()
```

## Accessibility

- Shown and hidden by CSS; on hover the runtime re-positions the popup (`position: fixed`) so a scrolling or overflow-hidden container does not clip it
- Appears on both hover and focus for keyboard users
- The tip is a child `<span>` marked `data-tip` (its text is in the DOM); the placement is in `data-tt`. It is not linked with `aria-describedby`
- Default position is Top
