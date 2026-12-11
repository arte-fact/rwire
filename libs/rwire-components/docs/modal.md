---
title: Modal
description: Modal dialog with backdrop and close handler
order: 600
component: modal
---

## Import

```rust
use rwire_components::{Modal, ModalSize};
```

## Usage

```rust
#[derive(State, Default)]
#[storage(memory)]
struct AppState {
    modal_open: bool,
}

#[renderer]
fn render_modal(state: &AppState) -> ElementBuilder {
    Modal::new()
        .title("Confirm Action")
        .open(state.modal_open)
        .on_close(close_modal_spec())
        .content(el(El::P).text("Are you sure?"))
        .footer(
            Stack::row().gap(Gap::Sm).children([
                Button::secondary("Cancel").on_click(close_modal_spec()),
                Button::primary("Confirm").on_click(confirm_action_spec()),
            ]).build()
        )
        .build()
}
```

## Sizes

```rust
Modal::new().size(ModalSize::Sm).build()   // small
Modal::new().size(ModalSize::Md).build()   // medium (default)
Modal::new().size(ModalSize::Lg).build()   // large
Modal::new().size(ModalSize::Xl).build()   // extra large
Modal::new().size(ModalSize::Full).build()  // full screen
```

## Parts

```rust
Modal::new()
    .title("Dialog Title")          // header title
    .open(true)                     // visibility (server-controlled)
    .on_close(close_handler_spec())      // close button and backdrop click
    .close_on_backdrop_click(false) // require an explicit close (default: true)
    .content(body_element)          // main content
    .footer(footer_element)         // footer with actions
    .build()
```

## Accessibility

- Renders with backdrop overlay and centered dialog
- Close button in header and backdrop click trigger `on_close`
- Modal visibility is server-controlled via the `open` flag; a closed modal stays in the DOM, faded out, `inert` and `aria-hidden`
- The dialog carries `role="dialog"` and `aria-modal="true"`. While open, Escape closes it (it clicks the close button, so it needs `on_close`), focus moves into the dialog, Tab stays inside, and focus returns to the opener on close (the `a11y` runtime extension)
- Use `on_close` handler to update server state
