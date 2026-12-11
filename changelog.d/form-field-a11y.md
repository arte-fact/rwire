### Fixed: FormField wires its parts for assistive technology (#87)

- The input is `aria-describedby` its help and error texts, which get ids (`<id>-help`, `<id>-error`).
- `.error(..)` sets `aria-invalid="true"` on the input, and `.required(true)` sets `required`, unless the input already has them.
- Without an input id, the id derives from the label (`field-email-address`), stable across renders, instead of a per-render counter.
- rwire: `ElementBuilder::has_attr(At)`, and the `At` tokens `AriaDescribedby`, `AriaHaspopup`, `AriaCurrent` and `Inert`.
