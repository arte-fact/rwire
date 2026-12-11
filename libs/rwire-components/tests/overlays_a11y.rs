//! Overlays follow the WAI-ARIA dialog and menu patterns (#86): Escape closes
//! (the runtime clicks the `[data-kbd="escape"]` control), an open dialog
//! traps focus (`data-trap`, driven by the `a11y` extension), a closed overlay
//! leaves the accessibility tree, and a menu trigger says whether it is open.

use rwire::{el, ChangeSet, El, HandlerSpec};
use rwire_components::{Button, Drawer, DropdownItem, DropdownMenu, Modal};

#[derive(rwire::State, Default)]
#[storage(memory)]
struct S;
fn noop(_s: &mut S) {}
fn spec() -> HandlerSpec {
    HandlerSpec::from_fn_with_changes::<S>(noop, ChangeSet::all())
}

/// The opening tag of the first element whose opening tag contains `marker`.
fn tag_with<'a>(html: &'a str, marker: &str) -> &'a str {
    let at = html
        .find(marker)
        .unwrap_or_else(|| panic!("{marker:?} not in {html}"));
    let start = html[..=at].rfind('<').expect("an opening tag");
    let end = at + html[at..].find('>').expect("a closing >");
    &html[start..=end]
}

/// The first opening tag of the html (the overlay's outer element).
fn outer(html: &str) -> &str {
    &html[..=html.find('>').unwrap()]
}

fn modal(open: bool) -> Modal {
    Modal::new()
        .title("Confirm")
        .open(open)
        .on_close(spec())
        .content(el(El::P).text("Sure?"))
}

fn drawer(open: bool) -> Drawer {
    Drawer::new()
        .title("Menu")
        .open(open)
        .on_close(spec())
        .content(el(El::P).text("links"))
}

#[test]
fn an_open_dialog_closes_on_escape_and_traps_focus() {
    for (name, built) in [
        ("modal", modal(true).build()),
        ("drawer", drawer(true).build()),
    ] {
        assert_eq!(built.extensions(), ["a11y"], "{name}");
        let html = built.to_static_html();
        let close = tag_with(&html, "data-kbd=\"escape\"");
        assert!(close.starts_with("<button"), "{name}: {close}");
        assert!(
            tag_with(&html, "role=\"dialog\"").contains(" data-trap"),
            "{name}"
        );
        assert!(!outer(&html).contains("inert"), "{name}: {html}");
    }
}

#[test]
fn a_closed_dialog_is_inert_and_listens_to_no_key() {
    for (name, built) in [
        ("modal", modal(false).build()),
        ("drawer", drawer(false).build()),
    ] {
        assert_eq!(
            built.extensions(),
            ["a11y"],
            "{name}: loaded before it opens"
        );
        let html = built.to_static_html();
        assert!(!html.contains("data-kbd"), "{name}");
        assert!(!html.contains("data-trap"), "{name}");
        let outer = outer(&html);
        assert!(
            outer.contains(" inert") && outer.contains(" aria-hidden=\"true\""),
            "{name}: {outer}"
        );
    }
}

#[test]
fn a_dialog_without_on_close_has_no_escape() {
    let html = Modal::new().open(true).build().to_static_html();
    assert!(!html.contains("data-kbd"), "{html}");
}

fn menu(open: bool) -> DropdownMenu {
    DropdownMenu::new()
        .open(open)
        .on_toggle(spec())
        .trigger(Button::secondary("Actions").build())
        .item(DropdownItem::new("Edit").on_click(spec()))
        .item(DropdownItem::new("Delete").on_click(spec()))
}

#[test]
fn the_menu_trigger_says_it_opens_a_menu_and_whether_it_is_open() {
    for open in [false, true] {
        let html = menu(open).build().to_static_html();
        let trigger = tag_with(&html, "Actions");
        assert!(trigger.contains(" aria-haspopup=\"menu\""), "{trigger}");
        assert!(
            trigger.contains(&format!(" aria-expanded=\"{open}\"")),
            "{trigger}"
        );
    }
}

#[test]
fn an_open_menu_takes_focus_and_closes_on_escape() {
    let built = menu(true).build();
    assert_eq!(built.extensions(), ["a11y"]);
    let html = built.to_static_html();
    assert!(tag_with(&html, "role=\"menu\"").contains(" data-focus-first"));
    assert!(html.contains("data-kbd=\"escape\""), "{html}");
}

#[test]
fn a_closed_menu_is_inert() {
    let html = menu(false).build().to_static_html();
    let menu = tag_with(&html, "role=\"menu\"");
    assert!(
        menu.contains(" inert") && menu.contains(" aria-hidden=\"true\""),
        "{menu}"
    );
    assert!(!html.contains("data-kbd"), "{html}");
}
