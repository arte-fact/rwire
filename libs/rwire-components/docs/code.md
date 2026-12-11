---
title: Code
description: Inline code and code blocks for documentation and code display
order: 303
component: code
---

## Import

```rust
use rwire_components::{Code, CodeMode};
```

## Usage

```rust
// Inline code
Code::inline("let x = 42").build()

// Code block
Code::block("fn main() {\n    println!(\"Hello\");\n}")
    .language("rust")
    .build()
```

## Modes

```rust
Code::inline("npm install").build()  // inline span
Code::block("multi\nline\ncode").build() // block with pre/code
```

## The Block

A block is the same card as a Markdown fenced block: a header with the language
and a copy button, then the code, highlighted when the language is known (Rust,
TOML, JSON, SQL, shell, JavaScript/TypeScript, CSS, YAML; anything else stays plain).

```rust
Code::block("SELECT * FROM users")
    .language("sql")
    .build()
```

To render a file with your own labels (another language than English), call
`rwire_components::highlight_code_with(code, lang, &CodeLabels { .. })`.

## Accessibility

- Inline code renders as a `<code>` element
- A block is a named region (`Code (sql)`) the keyboard can reach, since it scrolls
  horizontally; the copy button has an accessible name
