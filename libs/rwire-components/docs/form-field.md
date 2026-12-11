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

- Associates the label with the input via its id: the input's own `.id(..)`, else `field-<name>` from the input's `.name(..)` (unique within a form), else `field-<label>`. All are stable across renders, so the runtime can restore a focused value. Two fields with the same label and no name (billing and shipping "City") would share an id: give them an explicit `.id(..)` or a name. The slug keeps ASCII letters and digits only; a label with none ("日本語") falls back to a generated id that changes on every render, so give such a field an `.id(..)` or a name
- The input is `aria-describedby` its help and error texts (`<id>-help`, `<id>-error`)
- `.error(..)` sets `aria-invalid="true"` on the input
- `.required(true)` adds an asterisk to the label and `required` to the input
