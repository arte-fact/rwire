### Added: a size budget for a minimal app's capsule

`libs/rwire/tests/capsule_size.rs` builds a minimal app's capsule as the server does and fails when it grows past 31,000 bytes raw or 11,200 gzipped (measured: 30,568 and 10,944). It runs in the existing `cargo test` CI job, next to the runtime's own budget in `runtime/test/size.test.ts` (#101).
