### Added: `Fonts::display`, `St::FontLight`; the sites' wordmark is self-hosted

- `Fonts::display(stack)` sets the theme's display face (`--Qfd`), which `St::FontDisplay`
  reads. `St::FontLight` is weight 300.
- The four sites serve the wordmark's face themselves (Quicksand, latin subset, SIL Open Font
  License) through `CapsuleConfig::font_face` and `ServerWithRoot::asset`: a page view no
  longer requests Google Fonts. The wordmark is set with `FontDisplay`, `FontLight` and
  `TrackingWide` instead of an inline style (0.025em tracking, was 0.02em).
