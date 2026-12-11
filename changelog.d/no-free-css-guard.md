### Added: a free-CSS guard over the repository's apps and examples

`libs/rwire/tests/no_free_css.rs` counts the bypasses of the token rule (`.class(`, `.style(`, `Style::new`, `El::Style`, `At::Style`, `.attr("style", …)`, `*_CSS` constants, literal colours, `filter_css`, `.grid_cols(`) in `apps/` and `examples/`, against a per-file budget. The budget lists what #80 (the sites) still allows and one known non-CSS hit; it fails above a budget and below it, so it only goes down (#99).
