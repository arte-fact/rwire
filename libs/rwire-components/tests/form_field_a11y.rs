//! FormField wires its parts for assistive technology (#87): the input is
//! described by the help and error texts, marked invalid on error and required
//! when the field is, and its generated id is stable across renders.

use rwire_components::{FormField, Input};

/// The opening tag of the first element whose opening tag contains `marker`.
fn tag_with<'a>(html: &'a str, marker: &str) -> &'a str {
    let at = html
        .find(marker)
        .unwrap_or_else(|| panic!("{marker:?} not in {html}"));
    let start = html[..=at].rfind('<').expect("an opening tag");
    let end = at + html[at..].find('>').expect("a closing >");
    &html[start..=end]
}

fn field() -> FormField {
    FormField::new()
        .label("Email")
        .input(Input::email().id("email").build())
}

#[test]
fn the_input_is_described_by_its_help_and_error() {
    let html = field()
        .help("We never share it")
        .error("Not an email")
        .build()
        .to_static_html();
    let input = tag_with(&html, "<input");
    assert!(
        input.contains(" aria-describedby=\"email-help email-error\""),
        "{input}"
    );
    assert!(tag_with(&html, "We never share it").contains(" id=\"email-help\""));
    assert!(tag_with(&html, "Not an email").contains(" id=\"email-error\""));
}

#[test]
fn a_field_without_help_or_error_describes_nothing() {
    let html = field().build().to_static_html();
    assert!(
        !tag_with(&html, "<input").contains("aria-describedby"),
        "{html}"
    );
}

#[test]
fn an_error_marks_the_input_invalid_once() {
    let html = field().error("Not an email").build().to_static_html();
    let input = tag_with(&html, "<input");
    assert!(input.contains(" aria-invalid=\"true\""), "{input}");

    let already = FormField::new()
        .input(Input::email().id("email").invalid(true).build())
        .error("Not an email")
        .build()
        .to_static_html();
    let input = tag_with(&already, "<input");
    assert_eq!(input.matches("aria-invalid").count(), 1, "{input}");
}

#[test]
fn a_required_field_requires_its_input_once() {
    let html = field().required(true).build().to_static_html();
    let input = tag_with(&html, "<input");
    assert!(input.contains(" required"), "{input}");

    let already = FormField::new()
        .input(Input::email().id("email").required(true).build())
        .required(true)
        .build()
        .to_static_html();
    let input = tag_with(&already, "<input");
    assert_eq!(input.matches(" required").count(), 1, "{input}");
}

#[test]
fn without_an_input_id_the_id_comes_from_the_label() {
    let render = || {
        FormField::new()
            .label("Email address")
            .input(Input::email().build())
            .help("h")
            .build()
            .to_static_html()
    };
    let html = render();
    let input = tag_with(&html, "<input");
    assert!(input.contains(" id=\"field-email-address\""), "{input}");
    assert!(
        input.contains(" aria-describedby=\"field-email-address-help\""),
        "{input}"
    );
    assert_eq!(html, render(), "the same field renders the same ids");
}

#[test]
fn same_label_fields_with_names_get_distinct_ids() {
    let city = |name: &'static str| {
        FormField::new()
            .label("City")
            .input(Input::text().name(name).build())
            .help("h")
            .build()
            .to_static_html()
    };
    let billing = city("billing_city");
    let shipping = city("shipping[city]");
    let billing_input = tag_with(&billing, "<input");
    let shipping_input = tag_with(&shipping, "<input");
    assert!(
        billing_input.contains(" id=\"field-billing-city\""),
        "{billing_input}"
    );
    assert!(
        shipping_input.contains(" id=\"field-shipping-city\""),
        "{shipping_input}"
    );
    assert!(tag_with(&billing, "<label").contains(" for=\"field-billing-city\""));
    assert!(billing_input.contains(" aria-describedby=\"field-billing-city-help\""));
}

#[test]
fn a_label_with_no_ascii_letter_falls_back_to_a_generated_id() {
    let html = FormField::new()
        .label("日本語")
        .input(Input::text().build())
        .build()
        .to_static_html();
    let input = tag_with(&html, "<input");
    assert!(input.contains(" id=\"field_"), "{input}");
}
