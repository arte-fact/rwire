//! Size budget of the capsule for the default config, no theme: the first page
//! a browser downloads, built exactly as the server builds it
//! (`generate_capsule_css` + `generate_styled_capsule`, `server.rs`) for
//! `CapsuleConfig::new()`.
//!
//! The runtime's own budget lives in `runtime/test/size.test.ts`; this one covers
//! the whole capsule (runtime + global CSS + page shell) and runs in the
//! existing `cargo test` CI job. Measured at main cb47454 (after the #103 and
//! #108 theme changes): 30,580 bytes raw, 10,952 gzipped. Raising a budget is a deliberate, justified act, in the
//! commit that needs it; the README's figures follow.

use std::io::Write;

use rwire::capsule_gen::{generate_capsule_css, generate_styled_capsule, CapsuleConfig};

const MAX_RAW: usize = 31_000;
const MAX_GZIP: usize = 11_200;

#[test]
fn the_default_capsule_stays_within_the_size_budget() {
    let config = CapsuleConfig::new();
    let css = generate_capsule_css(&config);
    let capsule = generate_styled_capsule(&config, &css);

    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(capsule.as_bytes()).unwrap();
    let gzip = encoder.finish().unwrap().len();

    assert!(
        capsule.len() <= MAX_RAW,
        "capsule {} bytes exceeds budget {MAX_RAW}",
        capsule.len()
    );
    assert!(
        gzip <= MAX_GZIP,
        "gzipped capsule {gzip} bytes exceeds budget {MAX_GZIP}"
    );
}
