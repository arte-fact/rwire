//! An invalid form field keeps its invalid border colour on hover: the hover border
//! (`BorderEmphasis`) outranks `BorderFieldInvalid`, so the fields leave it out when
//! invalid. One table over the five fields that have a hover border.

use rwire::{ElementBuilder, St};
use rwire_components::{Checkbox, Input, Radio, Select, Textarea};

/// Builds a field, valid or invalid.
type BuildField = fn(bool) -> ElementBuilder;

fn hover_sets_a_border(built: &ElementBuilder) -> bool {
    // The hover rule's class, `h{pseudo}u{token}` (Pc::Hover = 0), anywhere in the
    // field: Select wraps its <select> in a container.
    let class = format!("h0u{}", St::BorderEmphasis.as_u16());
    built
        .to_static_html()
        .split(|c: char| c == '"' || c.is_whitespace())
        .any(|word| word == class)
}

#[test]
fn invalid_fields_have_no_hover_border_and_valid_ones_do() {
    let fields: [(&str, BuildField); 5] = [
        ("Input", |invalid| Input::text().invalid(invalid).build()),
        ("Select", |invalid| Select::new().invalid(invalid).build()),
        ("Textarea", |invalid| {
            Textarea::new().invalid(invalid).build()
        }),
        ("Checkbox", |invalid| {
            Checkbox::new().invalid(invalid).build()
        }),
        ("Radio", |invalid| Radio::new().invalid(invalid).build()),
    ];
    for (name, build) in fields {
        assert!(
            hover_sets_a_border(&build(false)),
            "{name}: valid, hover border expected"
        );
        assert!(
            !hover_sets_a_border(&build(true)),
            "{name}: invalid, no hover border expected"
        );
    }
}
