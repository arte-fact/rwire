### Added: `Link::skip_to(id)`, `St::ClipAuto`, `St::ScrollMtHeader` and `St::LeftSm`

`rwire_components::Link::skip_to("main")` builds a "Skip to content" link that stays hidden (`St::SrOnly`) until it receives focus, then shows as a primary button one space step off the top-left corner. `St::ClipAuto` (`clip:auto`, code `0x406`) undoes `SrOnly`'s clip for it, `St::ScrollMtHeader` (`0x407`) keeps the focused `<main>` clear of the sticky header, and `St::LeftSm` (`left:var(--S2)`, `0x408`) pairs with `TopSm` for the corner offset.

### Fixed: landmarks and a skip link on the four sites

The website and the examples site now wrap their content in `<main id="main">` and their header links in `<nav>`. The design system wraps its header links in `<nav>` as well, and all four sites start with a skip link to `#main` (#72, accessibility items 6-7 of #63).
