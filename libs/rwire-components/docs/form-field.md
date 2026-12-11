---
title: FormField
description: Form field wrapper with label, help text, and error messages
order: 209
component: form-field
---

## Import

```rust
use rwire_components::{FormField, Input};
```

## Usage

```rust
FormField::new()
    .label("Email")
    .input(Input::email().id("email").name("email").build())
    .help("We'll never share your email")
    .build()
```

## With Error

```rust
FormField::new()
    .label("Password")
    .input(Input::password().id("password").name("password").invalid(true).required(true).build())
    .error("Password must be at least 8 characters")
    .required(true)
    .build()
```

## Parts

```rust
FormField::new()
    .label("Name")       // top label text
    .input(input.build()) // the form control
    .help("Help text")   // subtle helper below input
    .error("Error msg")  // red error below the help text
    .required(true)      // adds asterisk to label
    .build()
```

## Accessibility

- Associates the label with the input via its id: give the input a stable `.id(..)`, otherwise FormField generates one that changes on every render (and the runtime cannot restore a focused value after a re-render)
- Help and error texts are not linked with `aria-describedby`, and the error does not set `aria-invalid` on the input ([#87](https://github.com/arte-fact/rwire/issues/87)); set `.invalid(true)` on the input yourself
- `.required(true)` adds an asterisk to the label only; also set `.required(true)` on the input
