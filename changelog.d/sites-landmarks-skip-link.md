### Added: `Link::skip_to(id)` and `St::ClipAuto`

`rwire_components::Link::skip_to("main")` builds a "Skip to content" link that stays hidden (`St::SrOnly`) until it receives focus, then shows in the top-left corner. `St::ClipAuto` (`clip:auto`, code `0x406`) undoes `SrOnly`'s clip for it.

### Fixed: landmarks and a skip link on the four sites

The website and the examples site now wrap their content in `<main id="main">` and their header links in `<nav>`. The design system wraps its header links in `<nav>` as well, and all four sites start with a skip link to `#main` (#72, accessibility items 6-7 of #63).
