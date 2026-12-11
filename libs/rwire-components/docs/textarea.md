---
title: Textarea
description: Multi-line text input with size variants
order: 202
component: textarea
---

## Import

```rust
use rwire_components::Textarea;
```

## Usage

```rust
Textarea::new()
    .id("description")
    .placeholder("Enter description")
    .rows(6)
    .build()
```

Give it a stable `.id(..)`: after a re-render the runtime restores the focused element's value by
its id, so a server update does not clobber what the user is typing.

Sizes (`TextareaSize`) exist in the crate but are not exported yet ([#90](https://github.com/arte-fact/rwire/issues/90)).

## States

```rust
Textarea::new().disabled(true).build()
Textarea::new().readonly(true).build()
Textarea::new().required(true).build()
Textarea::new().invalid(true).build()
```

## Options

```rust
Textarea::new()
    .rows(8)                     // visible rows (default: 4)
    .id("description")
    .name("description")
    .value("Initial content")
    .placeholder("Write here...")
    .build()
```

## Accessibility

- Renders a native `<textarea>` element
- Pair with `FormField` for label and error messaging
- Invalid state adds `aria-invalid="true"`
