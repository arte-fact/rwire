---
title: Installation
description: Install rwire and create your first project
order: 1
---

# Installation

## Prerequisites

- **Rust (stable)** -- install via [rustup.rs](https://rustup.rs) if you don't have it
- **A modern browser** -- any browser with WebSocket support (Chrome, Firefox, Safari, Edge)

No Node.js, no bundler, no build tools. Just Rust.

## Create a New Project

```bash
cargo new my-app
cd my-app
```

Add rwire and the async runtime to your `Cargo.toml`. rwire is not on crates.io yet: it
installs from its repository.

```toml
[dependencies]
rwire = { git = "https://github.com/arte-fact/rwire" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Or use cargo-add:

```bash
cargo add --git https://github.com/arte-fact/rwire rwire
cargo add tokio --features macros,rt-multi-thread
```

## Hello World

Replace `src/main.rs` with:

```rust
use rwire::{el, El, Server};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    Server::bind("127.0.0.1:9000")?
        .root(|| {
            el(El::Div).append([
                el(El::H1).text("Hello, rwire!"),
                el(El::P).text("Server-rendered UI over WebSocket."),
            ])
        })
        .run()
        .await
}
```

Run it:

```bash
cargo run
```

Open [http://127.0.0.1:9000](http://127.0.0.1:9000) in your browser.

## What Just Happened

When you open that URL, here is the sequence:

1. The server responds to the HTTP request with a **capsule** -- a small HTML page containing the JavaScript runtime (~22KB, ~8KB gzipped). With `.capsule_config(CapsuleConfig::new())` and a theme it also carries the global CSS (reset, theme variables): about 30–33KB, ~11–12KB gzipped as served. There is no application HTML in this initial page.
2. The browser executes the capsule JS, which opens a WebSocket connection back to the server.
3. The server calls your `root` function to build the element tree, encodes it as **binary opcodes** (CREATE element, SET_TEXT, APPEND child, etc.), and sends the bytes over the WebSocket.
4. The capsule JS executes those opcodes against the real DOM, and your UI appears.

All of this happens in a single round-trip. The capsule itself is just the runtime — the element/event/attribute name tables and the utility CSS are delivered lazily over the WebSocket as your app first uses them, so the client only ever receives what it needs. See [Capsule size](/docs/05-advanced/tree-shaking).

No virtual DOM, no hydration, no client-side framework. The server owns the state and the DOM structure. The browser is a thin rendering layer.

## Markdown Rendering

Markdown rendering lives in a separate crate, `rwire-markdown`. Add it alongside `rwire`:

```toml
rwire-markdown = { git = "https://github.com/arte-fact/rwire" }
```

Markdown is treated as untrusted content:

- **Links** keep their `href` only when relative (a path, `?query`, `#anchor`)
  or `http:`, `https:` or `mailto:`. Any other scheme (`javascript:`, `tel:`,
  `data:`…) is rendered as plain text.
- **Images from another origin** (`https://…`, or protocol-relative `//…`)
  are not loaded by default: loading one tells that server who reads the
  page and when. The image is rendered as its alt text. Same-origin images
  (`/img/a.png`) and raster `data:image/*` are kept. For trusted content,
  turn remote images back on:

```rust
Markdown::new(post).remote_images(true).build()
// or: parse_markdown_with_options(post, ParseOptions { remote_images: true, ..Default::default() })
```

## Next Steps

Continue to the [Quick Start](./quick-start) guide to build a fully interactive counter app with state, handlers, and reactive rendering.
