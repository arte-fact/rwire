---
title: Component Overview
description: rwire's component philosophy and builder pattern
order: 1
---
# Component Overview

```rust
use rwire_components::*;

// Every component follows the same pattern:
// Constructor -> fluent setters -> .build()
Button::primary("Submit")
    .size(ButtonSize::Lg)
    .on_click(save_handler_spec())

Card::new()
    .padding(CardPadding::Lg)
    .shadow(CardShadow::Md)
    .child(content)
    .build()
```

## Import

A single glob import brings in all components, their enums, and helper types. The core types the samples also use (`el`, `El`, `Ev`, `St`) come from `rwire`:

```rust
use rwire::{el, El, Ev, St};
use rwire_components::*;
```

## Builder Pattern

Components are builder structs that produce `ElementBuilder` instances. The pattern is always:

1. **Constructor** -- `ComponentName::new()` for defaults, or a named constructor like `Button::primary("Save")`, `Input::email()`, `Badge::success("Active")`.
2. **Fluent setters** -- chain `.size()`, `.intent()`, `.disabled()`, and other options.
3. **Build** -- call `.build()` to get an `ElementBuilder` you can compose into your tree. Some components offer shorthand terminals like `.on_click(handler_spec())` that build and attach an event in one step.

```rust
// Verbose
Button::new()
    .intent(ButtonIntent::Destructive)
    .size(ButtonSize::Sm)
    .text("Delete")
    .build()
    .on(Ev::Click, delete_handler_spec())

// Shorthand -- .on_click() builds, binds the click and reflects the action
Button::destructive("Delete")
    .size(ButtonSize::Sm)
    .on_click(delete_handler_spec())
```

The two are not identical: `.on_click()` also wraps the button in an action-reflection region, so it shows a spinner while a deferred action is loading and turns destructive, with a tooltip, when it fails. `.reflect(false)` before `.on_click()` gives the plain `build().on(Ev::Click, ..)`. Set classes and attributes on the `Button` before `.on_click()`: anything chained after it lands on the wrapper.

## Style Tokens

Components use `St` tokens (a `#[repr(u16)]` enum) for all styling. Tokens map to atomic CSS classes whose rules are delivered lazily over the WebSocket the first time they're used -- only the tokens your app actually renders reach the browser.

```rust
// Components compute their own tokens internally:
let tokens = Button::primary("Save").compute_tokens();
// => [St::DisplayInlineFlex, St::BgPrimary, St::TextOnPrimary, ...]

// You can add extra tokens with .st():
Card::new()
    .child(content)
    .build()
    .st([St::MtLg])  // add margin-top on the ElementBuilder
```

Pseudo-class styles (hover, focus, disabled) are applied automatically by each component via `.hover()`, `.focus_visible()`, and `.disabled_style()`.

## Escape Hatches

Most components expose `.class()` for adding a custom CSS class string (for the others, such as `Modal` or `Composer`, call `.class()` on the built `ElementBuilder`), and `.attr()` on the resulting `ElementBuilder` sets arbitrary HTML attributes:

```rust
Button::primary("Custom")
    .class("my-special-button")
    .build()
    .attr("data-testid", "submit-btn")
```

## Composition

Components compose naturally because they all return `ElementBuilder`:

```rust
Stack::column()
    .gap(Gap::Lg)
    .children([
        Card::new()
            .child(
                Stack::row().gap(Gap::Sm).children([
                    Input::text().placeholder("Search...").build(),
                    Button::primary("Go").build(),
                ]).build()
            )
            .build(),
        Stack::row().gap(Gap::Sm).children([
            Badge::success("Active").build(),
            Badge::warning("Pending").build(),
        ]).build(),
    ])
    .build()
```

## Full Component List

rwire ships 65 components in six categories, the same as the design-system catalogue (which also has five guide pages: Three-column shell, Navigation, Density, Tones, Canvas & fonts):

- **Layout**: Stack, Grid, Container, Card, ChatScroll, AppShell, Spacer, Divider, SplitPane
- **Navigation**: Link, NavMenu, Breadcrumb, Tabs, Chip, Pagination, Footer, TreeView, FileTree
- **Forms**: Button, Input, Textarea, Select, Checkbox, Radio, Switch, Slider, Label, FormField, Composer, CodeEditor
- **Data Display**: Text, Badge, StatusDot, Tag, Code, Kbd, Table, Stat, Avatar, AvatarGroup, Image, List, Blockquote, Timeline, StreamedContent, ChatEntry, ChatTranscript, Chat, DocumentView, ChatCalls
- **Feedback**: Alert, Toast, Spinner, Progress, Skeleton, EmptyState, Tooltip, TypingIndicator
- **Overlay**: Modal, Drawer, DropdownMenu, Accordion, CopyButton, ThemeToggle, Stepper

These pages cover the most used ones; the design-system site shows every component with its variants and a live demo.
