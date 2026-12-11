### Added: a size budget for the default capsule

`libs/rwire/tests/capsule_size.rs` builds the capsule for the default config (no theme) as the server does and fails when it grows past 31,000 bytes raw or 11,200 gzipped (measured: 30,568 and 10,944). It runs in the existing `cargo test` CI job, next to the runtime's own budget in `runtime/test/size.test.ts` (#101).
