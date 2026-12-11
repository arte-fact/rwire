### Fixed: FormField wires its parts for assistive technology (#87)

- The input is `aria-describedby` its help and error texts, which get ids (`<id>-help`, `<id>-error`).
- `.error(..)` sets `aria-invalid="true"` on the input, and `.required(true)` sets `required`, unless the input already has them.
- Without an input id, the id derives from the input's `name` (`field-billing-city`), else from the label (`field-email-address`): stable across renders, instead of a per-render counter. Same-label fields without a name need an explicit `.id(..)`; a label with no ASCII letter or digit keeps the generated id.
- Downstream: FormField inputs without an id change id (`field_N` becomes `field-<name or label>`); CSS or tests that target `field_N` need updating.
- rwire: `ElementBuilder::has_attr(At)`, `ElementBuilder::attr_value(At)`, and the `At` tokens `AriaDescribedby`, `AriaHaspopup`, `AriaCurrent` and `Inert`.
