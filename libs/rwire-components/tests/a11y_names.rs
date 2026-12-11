//! Accessible names and roles (#88): every control a screen reader meets says
//! what it is, and collapsed content leaves the accessibility tree.

use rwire::{el, El};
use rwire_components::{Accordion, AccordionItem, Avatar, CopyButton, Tag, Toast};

/// The opening tag of the first element whose opening tag contains `marker`.
fn tag_with<'a>(html: &'a str, marker: &str) -> &'a str {
    let at = html
        .find(marker)
        .unwrap_or_else(|| panic!("{marker:?} not in {html}"));
    let start = html[..=at].rfind('<').expect("an opening tag");
    let end = at + html[at..].find('>').expect("a closing >");
    &html[start..=end]
}

#[test]
fn the_copy_button_is_named() {
    let html = CopyButton::new("cargo run").build().to_static_html();
    let button = tag_with(&html, "<button");
    assert!(button.contains(" aria-label=\"Copy\""), "{button}");
    assert!(button.contains(" title=\"Copy\""), "{button}");
    assert!(button.contains(" type=\"button\""), "{button}");
}

#[test]
fn the_copy_button_label_can_be_localised() {
    let html = CopyButton::new("x")
        .label("Copier")
        .build()
        .to_static_html();
    assert!(
        tag_with(&html, "<button").contains(" aria-label=\"Copier\""),
        "{html}"
    );
}

#[test]
fn a_tag_remove_button_names_its_tag() {
    let html = Tag::new("rust").removable(true).build().to_static_html();
    let button = tag_with(&html, "<button");
    assert!(button.contains(" aria-label=\"Remove rust\""), "{button}");
    assert!(button.contains(" type=\"button\""), "{button}");
}

#[test]
fn an_image_avatar_is_an_image() {
    let html = Avatar::new()
        .src("/a.png")
        .alt("Ada Lovelace")
        .build()
        .to_static_html();
    let image = tag_with(&html, "aria-label=\"Ada Lovelace\"");
    assert!(image.contains(" role=\"img\""), "{image}");
}

#[test]
fn an_image_avatar_without_alt_is_decorative() {
    let html = Avatar::new().src("/a.png").build().to_static_html();
    let image = tag_with(&html, "background-image");
    assert!(image.contains(" aria-hidden=\"true\""), "{image}");
    assert!(!image.contains("role="), "{image}");
}

#[test]
fn closed_accordion_content_leaves_the_accessibility_tree() {
    let html = Accordion::new()
        .id("faq")
        .item(
            AccordionItem::new("Open")
                .open(true)
                .content(el(El::P).text("a")),
        )
        .item(AccordionItem::new("Closed").content(el(El::P).text("b")))
        .build()
        .to_static_html();
    let open = tag_with(&html, "id=\"faq-0\"");
    assert!(
        !open.contains("inert") && !open.contains("aria-hidden"),
        "{open}"
    );
    let closed = tag_with(&html, "id=\"faq-1\"");
    assert!(
        closed.contains(" inert") && closed.contains(" aria-hidden=\"true\""),
        "{closed}"
    );
}

#[test]
fn an_accordion_trigger_controls_its_content() {
    let html = Accordion::new()
        .id("faq")
        .item(AccordionItem::new("Q").content(el(El::P).text("a")))
        .build()
        .to_static_html();
    let trigger = tag_with(&html, "<button");
    assert!(trigger.contains(" aria-controls=\"faq-0\""), "{trigger}");
}

#[test]
fn toasts_announce_politely_unless_they_warn() {
    for (toast, role) in [
        (Toast::info("i"), "status"),
        (Toast::success("s"), "status"),
        (Toast::warning("w"), "alert"),
        (Toast::error("e"), "alert"),
    ] {
        let html = toast.build().to_static_html();
        assert!(
            html.contains(&format!(" role=\"{role}\"")),
            "{role}: {html}"
        );
    }
}
