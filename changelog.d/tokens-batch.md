### Added: `Fonts::display`, `St::FontLight`; the sites' wordmark is self-hosted

- `Fonts::display(stack)` sets the theme's display face (`--Qfd`), which `St::FontDisplay`
  reads. `St::FontLight` is weight 300.
- The four sites serve the wordmark's face themselves through `CapsuleConfig::font_face` and
  `ServerWithRoot::asset`: a page view no longer requests Google Fonts. The file
  (`apps/site-chrome/assets/quicksand-latin.woff2`, 28 244 B) is Google Fonts' latin subset of
  Quicksand, byte-for-byte the `fonts.gstatic.com` file Google serves for weights 300 to 700 (one
  variable face). Its SIL Open Font License ships beside it (`assets/OFL-quicksand.txt`): a subset
  is a Modified Version under that licence, and it keeps the reserved name `Quicksand`, as
  Google's own subsets do. The wordmark is set with `FontDisplay`, `FontLight` and `TrackingWide`
  instead of an inline style (0.025em tracking, was 0.02em).

### Changed: the sites' constant inline styles become tokens (#80)

- New `St` tokens: `MinW6rem`, `W6rem`, `TopFull`, `CenterY`, `MinW10rem`.
- The design system's playground labels share one `MinW6rem` column (they were 64 or 88 px),
  its slider readout takes `W2_5rem` + `TextRight`, its number field `W6rem`, and "Close demo"
  `PositionFixed` + `TopSm` + `RightSm` + `Z9999`. The docs search results take `TopFull` +
  `MtXs` + `MaxH96`; the website editor demo drops its unused `max-height`.
- rwire-components: `DropdownMenu`'s panel and `Slider`'s track use the same tokens instead of
  an inline style.
