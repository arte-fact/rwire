# rwire Design System

The component documentation site of rwire, generated from the component catalog
(`libs/rwire-components/src/catalog.rs`): one page per component, with live examples,
variants and states, and the component's documentation.

## Running it

```bash
cargo run -p rwire-design-system
```

Then open http://127.0.0.1:9002. Environment variables (all optional):

| Variable | Default | Configures |
|---|---|---|
| `BIND_ADDR` | `0.0.0.0:9002` | The address the server binds |
| `DOCS_DIR` | `libs/rwire-components/docs` | The Markdown docs shown on each component page |
| `WEBSITE_URL`, `DOCS_URL`, `EXAMPLES_URL` | local ports | Cross links to the other sites (see `.env.example`) |

## What's inside

- **`/`**: the catalog, grouped by category (Layout, Forms, Data display, Feedback,
  Navigation, Overlay).
- **`/components/<slug>`**: one page per catalog entry. It shows a playground of the
  entry's variants and boolean, number and text props, the live examples, and the
  component's doc page from `DOCS_DIR` (`<slug>.md`).

The site has no hand-written component list: adding a `ComponentEntry` to the catalog adds
its page. Navigation is driven by an `on_route` handler on the page state
(`apps/rwire-design-system/src/main.rs`), not by a `Router` outlet.

## Styling

Components use the theme's CSS variables (short names such as `--a`, `--k`, `--n1`…`--n12`;
see the theme table in `CLAUDE.md`) through `St` style tokens. Names and utility CSS are
delivered lazily over the wire, the first time a connection uses them.
