### Docs: README, CLAUDE.md, CONTRIBUTING and the changelog match the code again

Counted in the tree rather than from memory (#54): the `St` enum holds 773 tokens up to code
`0x416` and utilities render as decimal classes (`.u192`, not `.uC0`); the component library is
65 components plus 5 guides; the default capsule fits the 31,000 B / 11,200 B gzip budget of
`libs/rwire/tests/capsule_size.rs`, so the figures read ~31KB and ~11KB gzipped. The README and
CLAUDE.md trees list every crate and app (`rwire-map`, `rwire-push`, `rwire-audio`,
`apps/site-chrome`) and all 11 examples, the samples use the tokens that exist (`PxMd`, `PySm`,
`PxLg`) and import the `ElementBuilder` they return, and the changelog no longer claims 90+
components, a 16KB runtime or a doc path that moved to `docs/archive/` in #64. CONTRIBUTING
counts "1,200+ tests", which is what `cargo test --workspace` reports.
