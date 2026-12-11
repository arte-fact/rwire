//! Tabs and Pagination are interactive (#85): their buttons send the chosen
//! index (Tabs, 0-based) or page (Pagination, 1-based) to the app's handler,
//! read with `ctx.item_index()`; Pagination shows at most `max_visible` page
//! buttons and always the current one.

use rwire::{ChangeSet, ElementBuilder, Ev, HandlerSpec, ItemRef};
use rwire_components::{Pagination, Tab, Tabs};

#[derive(rwire::State, Default)]
#[storage(memory)]
struct S;
fn noop(_s: &mut S) {}
fn spec() -> HandlerSpec {
    HandlerSpec::from_fn_with_changes::<S>(noop, ChangeSet::all())
}

/// Every click binding in the tree, as the index its params carry.
fn clicks(el: &ElementBuilder, out: &mut Vec<usize>) {
    for (ev, spec) in el.events() {
        if *ev == Ev::Click {
            let bytes = spec.param_bytes.as_deref().expect("a param");
            out.push(ItemRef::<()>::decode(bytes).expect("an index").0.index());
        }
    }
    for child in el.children() {
        clicks(child, out);
    }
}

fn click_params(el: &ElementBuilder) -> Vec<usize> {
    let mut out = Vec::new();
    clicks(el, &mut out);
    out
}

#[test]
fn each_tab_sends_its_index() {
    let tabs = Tabs::new()
        .tab(Tab::new("A", rwire::el(rwire::El::P)))
        .tab(Tab::new("B", rwire::el(rwire::El::P)))
        .tab(Tab::new("C", rwire::el(rwire::El::P)))
        .active(1)
        .on_select(spec())
        .build();
    assert_eq!(click_params(&tabs), [0, 1, 2]);
}

#[test]
fn tabs_without_a_handler_bind_nothing() {
    let tabs = Tabs::new()
        .tab(Tab::new("A", rwire::el(rwire::El::P)))
        .build();
    assert!(click_params(&tabs).is_empty());
    assert!(tabs.extensions().is_empty(), "no keyboard extension either");
}

#[test]
fn interactive_tabs_load_the_keyboard_extension() {
    let tabs = Tabs::new()
        .tab(Tab::new("A", rwire::el(rwire::El::P)))
        .on_select(spec())
        .build();
    assert_eq!(tabs.extensions(), ["a11y"]);
}

/// The page numbers shown, `…` for an ellipsis, the current page in brackets.
fn shown(current: usize, total: usize, max: usize) -> String {
    let html = Pagination::new()
        .current_page(current)
        .total_pages(total)
        .max_visible(max)
        .build()
        .to_static_html();
    let mut out = Vec::new();
    for part in html.split("<li>").skip(1) {
        if part.contains("...") {
            out.push("…".to_string());
        } else if let Some(at) = part.find("aria-label=\"Page ") {
            let n = &part[at + 17..];
            let n = &n[..n.find('"').unwrap()];
            out.push(if part.contains("aria-current=\"page\"") {
                format!("[{n}]")
            } else {
                n.to_string()
            });
        }
    }
    out.join(" ")
}

#[test]
fn pagination_always_shows_the_current_page() {
    assert_eq!(shown(1, 10, 5), "[1] 2 3 4 … 10");
    assert_eq!(shown(2, 10, 5), "1 [2] 3 4 … 10");
    assert_eq!(shown(5, 10, 5), "1 … 4 [5] 6 … 10");
    assert_eq!(shown(9, 10, 5), "1 … 7 8 [9] 10");
    assert_eq!(shown(10, 10, 5), "1 … 7 8 9 [10]");
}

#[test]
fn pagination_honours_max_visible() {
    assert_eq!(shown(5, 20, 7), "1 … 3 4 [5] 6 7 … 20");
    assert_eq!(shown(3, 4, 5), "1 2 [3] 4");
    assert_eq!(shown(1, 1, 5), "[1]");
}

#[test]
fn page_buttons_send_their_page() {
    let pagination = Pagination::new()
        .current_page(5)
        .total_pages(10)
        .on_page(spec())
        .build();
    // Previous (4), the pages 1 4 5 6 10, Next (6); the current page sends too.
    assert_eq!(click_params(&pagination), [4, 1, 4, 5, 6, 10, 6]);
}

#[test]
fn previous_and_next_bind_nothing_at_the_ends() {
    let first = Pagination::new()
        .current_page(1)
        .total_pages(3)
        .on_page(spec())
        .build();
    assert_eq!(click_params(&first), [1, 2, 3, 2]);
    let last = Pagination::new()
        .current_page(3)
        .total_pages(3)
        .on_page(spec())
        .build();
    assert_eq!(click_params(&last), [2, 1, 2, 3]);
}
