//! Every code snippet the design-system playground shows compiles (this file includes
//! `snippets/generated.rs`, kept current by `snippets_current.rs`) and renders.

mod generated {
    include!("snippets/generated.rs");
}

#[test]
fn every_snippet_compiles_and_renders() {
    assert!(!generated::ALL.is_empty());
    for snippet in generated::ALL {
        let _ = snippet().to_static_html();
    }
}
