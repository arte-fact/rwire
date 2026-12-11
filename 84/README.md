# Skip link variants for PR #84 (never merged)

Screenshots of the focused "Skip to content" link (one real Tab press), on the website and the docs,
light and dark, 1280 px and 375 px. `sheet-<v>.png` puts the eight views of one variant on one image.

- `base`: PR #84 as is: flush in the top-left corner, link colour on the app background.
- `a`: pill on the header content edge, centred in the header bar: raised surface, subtle border, full radius, shadow-md.
- `b`: primary button one space step (S2) off the corner: BgPrimary / TextOnPrimary, radius-md, shadow-md.
- `c`: slim full-width bar over the header (overlay, pushes nothing), centred text, primary colours.

Measured contrast of the link text (WCAG 2): a 5.5–10.8:1 everywhere; b and c fail AA (2.9:1 docs dark,
3.75:1 website dark, 3.91:1 docs light) because the soft style's primary pair is not contrast-checked.
