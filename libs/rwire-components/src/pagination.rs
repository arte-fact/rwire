//! Pagination component.
//!
//! Page navigation with prev/next and page numbers.
//!
//! # Example
//!
//! ```ignore
//! use rwire_components::Pagination;
//!
//! Pagination::new()
//!     .current_page(3)
//!     .total_pages(10)
//!     .build()
//! ```

use rwire::attr_tokens::At;
use rwire::style_tokens::St;
use rwire::{el, El, ElementBuilder, Ev, HandlerSpec, ItemRef};
use std::borrow::Cow;

/// One entry of the page list: a page button or an ellipsis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PageItem {
    Page(usize),
    Gap,
}

/// The pages to show: all of them when they fit in `max_visible` buttons, else
/// the first, the last and a window of `max_visible - 2` pages around `current`
/// (shifted to stay in range), with an ellipsis where pages are left out. The
/// current page is always shown.
fn page_items(current: usize, total: usize, max_visible: usize) -> Vec<PageItem> {
    let max = max_visible.max(3);
    if total <= max {
        return (1..=total).map(PageItem::Page).collect();
    }
    let window = max - 2;
    let start = current
        .saturating_sub((window - 1) / 2)
        .clamp(2, total - window);
    let end = start + window - 1;
    let mut items = vec![PageItem::Page(1)];
    if start > 2 {
        items.push(PageItem::Gap);
    }
    items.extend((start..=end).map(PageItem::Page));
    if end < total - 1 {
        items.push(PageItem::Gap);
    }
    items.push(PageItem::Page(total));
    items
}

/// Pagination builder.
#[derive(Clone, Debug)]
pub struct Pagination {
    current_page: usize,
    total_pages: usize,
    max_visible: usize,
    on_page: Option<HandlerSpec>,
    extra_class: Option<Cow<'static, str>>,
}

impl Default for Pagination {
    fn default() -> Self {
        Self {
            current_page: 1,
            total_pages: 1,
            max_visible: 5,
            on_page: None,
            extra_class: None,
        }
    }
}

#[rwire::component]
impl Pagination {
    /// Create a new pagination component.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the current page (1-indexed).
    pub fn current_page(mut self, page: usize) -> Self {
        self.current_page = page;
        self
    }

    /// Set the total number of pages.
    pub fn total_pages(mut self, total: usize) -> Self {
        self.total_pages = total;
        self
    }

    /// Set the maximum number of visible page buttons.
    pub fn max_visible(mut self, max: usize) -> Self {
        self.max_visible = max;
        self
    }

    /// The handler a page button sends when clicked: the 1-based page number,
    /// read with `ctx.item_index()` (Previous and Next send theirs too).
    pub fn on_page(mut self, handler: HandlerSpec) -> Self {
        self.on_page = Some(handler);
        self
    }

    /// Add custom class.
    pub fn class(mut self, class: impl Into<Cow<'static, str>>) -> Self {
        self.extra_class = Some(class.into());
        self
    }

    /// Compute style tokens for the pagination list.
    pub fn compute_tokens(&self) -> Vec<St> {
        vec![
            St::DisplayFlex,
            St::ItemsCenter,
            St::GapSm,
            St::ListStyleNone,
            St::M0,
            St::P0,
        ]
    }

    /// Build a page button with common tokens.
    fn build_page_button(text: &str, is_active: bool, is_disabled: bool) -> ElementBuilder {
        let mut tokens = vec![
            St::BgTransparent,
            St::BorderDefault,
            St::RoundedMd,
            St::TextSm,
            St::TextHigh,
            St::CursorPointer,
            St::TransitionAll,
        ];

        if is_active {
            tokens.extend([St::BgAccent, St::TextOnAccent, St::BorderAccent]);
        }

        tokens.extend([St::PySm, St::PxSp3]);
        let mut button = el(El::Button).st(tokens).hover([St::BgHover]).text(text);

        if is_disabled {
            button = button.bool_attr(At::Disabled);
        }

        button
    }

    /// Build the pagination into an ElementBuilder.
    pub fn build(self) -> ElementBuilder {
        let mut nav = el(El::Nav).at_str(At::AriaLabel, "Pagination");

        if let Some(ref extra) = self.extra_class {
            nav = nav.class(extra.as_ref());
        }

        let mut list = el(El::Ul).st(self.compute_tokens());

        let current = self.current_page.clamp(1, self.total_pages.max(1));
        let total = self.total_pages;
        let on_page = self.on_page;
        // A page button sends its 1-based page number (`ctx.item_index()`).
        let bind = |button: ElementBuilder, page: usize| match &on_page {
            Some(handler) => {
                let mut param = Vec::new();
                ItemRef::<()>::new(page).encode(&mut param);
                button.on(Ev::Click, handler.clone().with_param_bytes(param))
            }
            None => button,
        };

        let prev = Self::build_page_button("Previous", false, current == 1)
            .at_str(At::AriaLabel, "Previous page");
        let prev = if current > 1 {
            bind(prev, current - 1)
        } else {
            prev
        };
        list = list.append([el(El::Li).append([prev])]);

        for item in page_items(current, total, self.max_visible) {
            let li = match item {
                PageItem::Page(page) => {
                    let is_current = page == current;
                    let mut button = Self::build_page_button(&page.to_string(), is_current, false)
                        .at_str(At::AriaLabel, &format!("Page {page}"));
                    if is_current {
                        button = button.at_str(At::AriaCurrent, "page");
                    }
                    el(El::Li).append([bind(button, page)])
                }
                PageItem::Gap => {
                    el(El::Li).append([el(El::Span).st([St::TextFaint, St::PSm]).text("...")])
                }
            };
            list = list.append([li]);
        }

        let next = Self::build_page_button("Next", false, current >= total)
            .at_str(At::AriaLabel, "Next page");
        let next = if current < total {
            bind(next, current + 1)
        } else {
            next
        };
        list = list.append([el(El::Li).append([next])]);

        nav.append([list])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pagination_defaults() {
        let pagination = Pagination::new();
        assert_eq!(pagination.current_page, 1);
        assert_eq!(pagination.total_pages, 1);
        assert_eq!(pagination.max_visible, 5);
    }

    #[test]
    fn test_pagination_tokens() {
        let pagination = Pagination::new();
        let tokens = pagination.compute_tokens();
        assert!(tokens.contains(&St::DisplayFlex));
        assert!(tokens.contains(&St::ItemsCenter));
        assert!(tokens.contains(&St::GapSm));
        assert!(tokens.contains(&St::ListStyleNone));
        assert!(tokens.contains(&St::M0));
        assert!(tokens.contains(&St::P0));
    }

    #[test]
    fn test_pagination_with_pages() {
        let pagination = Pagination::new().current_page(3).total_pages(10);
        assert_eq!(pagination.current_page, 3);
        assert_eq!(pagination.total_pages, 10);
    }
}
