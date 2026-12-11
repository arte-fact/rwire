//! rwire Docs
//!
//! The official rwire documentation site.
//! Built with rwire itself, demonstrating the framework's capabilities.

use rwire::capsule_gen::CapsuleConfig;
use rwire::icons::{icon, Icon};
use rwire::router::Link;
use rwire::style_tokens::St;
use rwire::theme::Theme;
use rwire::{el, handler, renderer, theme, At, Av, El, ElementBuilder, Ev, Server, State};
use rwire_components::*;
use rwire_markdown::{parse_markdown, DocPage, DocSite, TableOfContents};
use rwire_themes::palettes;

// ============================================================================
// Configuration
// ============================================================================

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

struct Config {
    bind_addr: String,
    docs_dir: String,
    website_url: String,
    design_system_url: String,
    examples_url: String,
}

impl Config {
    fn from_env() -> Self {
        Self {
            bind_addr: env_or("BIND_ADDR", "0.0.0.0:9001"),
            docs_dir: env_or("DOCS_DIR", concat!(env!("CARGO_MANIFEST_DIR"), "/docs")),
            website_url: env_or("WEBSITE_URL", "http://127.0.0.1:9000"),
            design_system_url: env_or("DESIGN_SYSTEM_URL", "http://127.0.0.1:9002"),
            examples_url: env_or("EXAMPLES_URL", "http://127.0.0.1:9003"),
        }
    }
}

// ============================================================================
// State
// ============================================================================

#[derive(State, Default)]
#[storage(memory)]
struct DocsState {
    current_path: String,
    search_query: String,
    searching: bool,
    sidebar_open: bool,
}

// ============================================================================
// Entry Point
// ============================================================================

// Store docs_dir and cross-site URLs as static strings (set once at startup)
static mut DOCS_DIR: &str = "";
static mut WEBSITE_URL: &str = "";
static mut DESIGN_SYSTEM_URL: &str = "";
static mut EXAMPLES_URL: &str = "";

fn docs_dir() -> &'static str {
    unsafe { DOCS_DIR }
}

fn website_url() -> &'static str {
    unsafe { WEBSITE_URL }
}

fn design_system_url() -> &'static str {
    unsafe { DESIGN_SYSTEM_URL }
}

fn examples_url() -> &'static str {
    unsafe { EXAMPLES_URL }
}

#[theme]
fn site_theme() -> Theme {
    Theme::default()
        .palette(palettes::nord())
        .fonts(site_chrome::fonts())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env();

    // Leak strings so they live for 'static — only called once at startup
    unsafe {
        DOCS_DIR = Box::leak(config.docs_dir.into_boxed_str());
        WEBSITE_URL = Box::leak(config.website_url.into_boxed_str());
        DESIGN_SYSTEM_URL = Box::leak(config.design_system_url.into_boxed_str());
        EXAMPLES_URL = Box::leak(config.examples_url.into_boxed_str());
    }

    println!("rwire Docs");
    println!("Open http://127.0.0.1:9001 in your browser");
    println!();

    // Navigation uses the `on_route` + root-rerender model: `Link` clicks send the
    // path, `on_route_change` updates `DocsState.current_path`, and the `root`
    // renderer re-renders the page from it. (No `Router`/`outlet()` here — installing
    // a router would route navigation through the outlet swap instead, which this
    // app has no outlet for, freezing the page.)
    let capsule_config =
        site_chrome::wordmark_font_face(CapsuleConfig::new())
        .title("rwire docs")
        .lang("en")
        .description("Documentation for rwire: getting started, state, handlers and renderers, components, theming, and the binary protocol.");

    Server::bind(&config.bind_addr)?
        .root(root)
        .asset(
            site_chrome::WORDMARK_FONT_PATH,
            "font/woff2",
            site_chrome::WORDMARK_FONT,
        )
        .on_route(on_route_change_spec())
        .capsule_config(capsule_config)
        .theme(site_theme())
        .run()
        .await
}

// ============================================================================
// Root Layout
// ============================================================================

#[renderer]
fn root(state: &DocsState) -> ElementBuilder {
    let site = DocSite::load(docs_dir());

    // Default to first doc page if path is empty
    let path = if state.current_path.is_empty() {
        site.sections()
            .first()
            .and_then(|(_, paths)| paths.first())
            .cloned()
            .unwrap_or_default()
    } else {
        state.current_path.clone()
    };

    let main_content = build_doc_page(&site, &path);
    let sidebar = build_sidebar(&site, &path);

    // Mobile drawer (visible only when sidebar_open on small screens)
    let mobile_drawer = Drawer::new()
        .title("Navigation")
        .position(DrawerPosition::Left)
        .open(state.sidebar_open)
        .on_close(toggle_sidebar_spec())
        .content(build_sidebar(&site, &path))
        .build();

    // Desktop sidebar: hidden on mobile, visible at md+
    let desktop_sidebar = el(El::Aside)
        .st([
            St::DisplayNone,
            St::BgSidebar,
            St::BorderRDefault,
            St::OverflowYScroll,
            St::PyMd,
        ])
        .md([St::DisplayBlock])
        .st([St::PositionSticky, St::TopHeader, St::FlexShrink0])
        // Left inline: the height is the documented `calc()`/`vh` exception (#80), and 260 px
        // has no token.
        .attr("style", "height:calc(100vh - 56px);width:260px")
        .append([sidebar]);

    let body = el(El::Div).st([St::DisplayFlex, St::MinHScreen]).append([
        desktop_sidebar,
        el(El::Main)
            .attr("id", "main")
            .at(At::Tabindex, Av::MinusOne)
            .st([St::ScrollMtHeader, St::Flex1, St::MinW0, St::PMd])
            .append([main_content]),
    ]);

    el(El::Div)
        .st([St::BgApp, St::TextDefault, St::MinHScreen])
        .append([
            rwire_components::Link::skip_to("main").build(),
            build_header(),
            mobile_drawer,
            body,
            build_footer(),
        ])
}

// ============================================================================
// Header
// ============================================================================

fn build_header() -> ElementBuilder {
    let hamburger = el(El::Button)
        .st([
            St::DisplayFlex,
            St::ItemsCenter,
            St::JustifyCenter,
            St::BgTransparent,
            St::BorderNone,
            St::CursorPointer,
            St::TextMuted,
            St::P0,
        ])
        .md([St::DisplayNone])
        .on(Ev::Click, toggle_sidebar_spec())
        .append([icon(Icon::Menu)]);
    site_chrome::header(
        site_chrome::Site::Docs,
        &site_links(),
        Some(hamburger),
        vec![el(El::Div)
            .st([St::DisplayNone])
            .md([St::DisplayBlock])
            .append([render_search_input()])],
        render_theme_toggle(),
    )
}

fn site_links() -> site_chrome::SiteLinks<'static> {
    site_chrome::SiteLinks {
        website: website_url(),
        docs: "/",
        design_system: design_system_url(),
        examples: examples_url(),
    }
}

#[renderer]
fn render_search_input(state: &DocsState) -> ElementBuilder {
    search_box(state)
}

/// The header's search field and, while searching, its results panel.
fn search_box(state: &DocsState) -> ElementBuilder {
    let input = Input::search()
        .placeholder("Search docs...")
        .size(InputSize::Sm)
        .id("search-input")
        .value(state.search_query.clone())
        .on_input_debounced(on_search_input_spec(), 300)
        .at_str(At::AriaLabel, "Search docs");

    let mut container = el(El::Div).st([St::PositionRelative]);
    container = container.append([input]);

    if state.searching {
        let site = DocSite::load(docs_dir());
        let results = site.search(&state.search_query, 8);

        // Transparent full-screen backdrop: a click outside dismisses, and so
        // does Escape (the runtime clicks the `[data-kbd="escape"]` element,
        // even from inside the field).
        let backdrop = el(El::Div)
            .st([St::PositionFixed, St::Inset0, St::Z40])
            .data("kbd", "escape")
            .on(Ev::Click, close_search_spec());

        // Dropdown panel positioned below input
        let panel = el(El::Div)
            .st([
                St::PositionAbsolute,
                St::Right0,
                St::Z50,
                St::BgApp,
                St::BorderSubtle,
                St::RoundedMd,
                St::ShadowLg,
                St::OverflowYAuto,
                St::PySm,
                St::MaxW360px,
                St::TopFull,
                St::MtXs,
                St::MaxH96,
            ])
            .append(if results.is_empty() {
                vec![el(El::Div)
                    .st([St::PxMd, St::PySm, St::TextMuted, St::TextSm])
                    .text("No results found")]
            } else {
                results
                    .iter()
                    .map(|r| {
                        Link::to_with_content(
                            &r.path,
                            el(El::Div).append([
                                el(El::Div).st([St::FontMedium, St::TextSm]).text(&r.title),
                                el(El::Div).st([St::TextXs, St::TextMuted]).text(&r.section),
                            ]),
                        )
                        .st([
                            St::DisplayBlock,
                            St::PxMd,
                            St::PySm,
                            St::NoDecoration,
                            St::TextDefault,
                            St::TransitionColors,
                            St::CursorPointer,
                        ])
                        .hover([St::BgHover])
                    })
                    .collect()
            });

        container = container.append([backdrop, panel]);
    }

    container
}

#[renderer]
fn render_theme_toggle(theme: &Theme) -> ElementBuilder {
    ThemeToggle::new()
        .mode(theme.mode.into())
        .on_toggle(toggle_theme_spec())
        .build()
}

// ============================================================================
// Sidebar
// ============================================================================

/// Strip numeric ordering prefix from section names (e.g., "01-getting-started" → "getting started").
fn strip_section_prefix(name: &str) -> String {
    let stripped = name
        .strip_prefix(|c: char| c.is_ascii_digit())
        .and_then(|s| s.strip_prefix(|c: char| c.is_ascii_digit()))
        .and_then(|s| s.strip_prefix('-'))
        .unwrap_or(name);
    stripped.replace('-', " ")
}

/// "getting started" → "Getting Started", for the breadcrumb (the sidebar
/// shows the same section in capitals through `TextUppercase`).
fn title_case(words: &str) -> String {
    words
        .split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn build_sidebar(site: &DocSite, active_path: &str) -> ElementBuilder {
    // The generic TreeView (F8 dogfood): each section is a collapsible native
    // <details> branch, expanded when it holds the active page; leaves carry
    // the router Links so navigation stays a data-route interception.
    use rwire_components::{TreeNode, TreeView};

    let mut roots = Vec::new();
    for (section_name, page_paths) in site.sections() {
        let title = el(El::Span)
            .st([
                St::TextXsMuted,
                St::FontSemibold,
                St::TextUppercase,
                St::TrackingWider,
            ])
            .text(&strip_section_prefix(section_name));

        let mut leaves = Vec::new();
        for page_path in page_paths {
            if let Some(page) = site.page(page_path) {
                let is_active = active_path == page_path;
                let link = Link::to(page_path, &page.title).st(if is_active {
                    vec![St::NoDecoration, St::TextAccent12, St::FontMedium]
                } else {
                    vec![St::NoDecoration, St::TextDefault]
                });
                leaves.push(
                    TreeNode::leaf(page_path.trim_start_matches('/').to_string(), link)
                        .selected(is_active),
                );
            }
        }
        roots.push(
            TreeNode::branch(strip_section_prefix(section_name), title, leaves).expanded(true),
        );
    }

    el(El::Nav)
        .st([St::DisplayFlex, St::FlexCol, St::PxSm, St::TextSm])
        .append([TreeView::new().roots(roots).build()])
}

// ============================================================================
// Documentation Page
// ============================================================================

fn build_doc_page(site: &DocSite, path: &str) -> ElementBuilder {
    let page = match site.page(path) {
        Some(p) => p,
        None => {
            return el(El::Div).st([St::PMd]).append([
                el(El::H1)
                    .st([St::Text2xl, St::FontBold, St::MbMd])
                    .text("Page Not Found"),
                el(El::P)
                    .st([St::TextMuted])
                    .text(&format!("No page found at {path}")),
            ]);
        }
    };

    let parsed = parse_markdown(&page.markdown);

    let mut toc = TableOfContents::new();
    for heading in &parsed.headings {
        toc = toc.heading(heading.level, heading.text.clone(), heading.anchor.clone());
    }

    // Find prev/next pages across all sections
    let all_paths: Vec<&str> = site
        .sections()
        .iter()
        .flat_map(|(_, paths)| paths.iter().map(|s| s.as_str()))
        .collect();
    let current_idx = all_paths.iter().position(|p| *p == path);
    let prev_page = current_idx
        .filter(|&i| i > 0)
        .and_then(|i| site.page(all_paths[i - 1]));
    let next_page = current_idx
        .filter(|&i| i + 1 < all_paths.len())
        .and_then(|i| site.page(all_paths[i + 1]));

    let prev_next_nav = build_prev_next_nav(prev_page, next_page);

    let column = reading_column(vec![
        // Breadcrumb (hidden on mobile)
        el(El::Div)
            .st([
                St::DisplayNone,
                St::ItemsCenter,
                St::GapXs,
                St::TextSm,
                St::TextMuted,
                St::MbLg,
            ])
            .md([St::DisplayFlex])
            .append([
                Link::to("/", "Docs")
                    .st([St::NoDecoration, St::CursorPointer, St::TextMuted])
                    .hover([St::TextDefault]),
                el(El::Span).text("/"),
                el(El::Span).text(&title_case(&strip_section_prefix(&page.section))),
                el(El::Span).text("/"),
                el(El::Span).st([St::TextDefault]).text(&page.title),
            ]),
        parsed.content,
        prev_next_nav,
    ]);
    // Table of contents: hidden on mobile, visible at lg+
    let toc_pane = el(El::Div)
        .st([
            St::DisplayNone,
            St::FlexShrink0,
            St::PositionSticky,
            St::TopHeader,
        ])
        .lg([St::DisplayBlock])
        .st([St::W220px, St::SelfStart])
        .append([toc.build()]);
    content_row(column, toc_pane)
}

/// The middle pane's content: the reading column, then the table of contents.
///
/// The column carries no `St::Flex1`. It is `WFull` up to `MaxWProse` (65ch),
/// and `St::JustifyCenter` spreads what the pane has left on both sides, so
/// the text sits in the middle instead of against the sidebar with one wide
/// gap before the contents. Below `lg` the contents are hidden and the column
/// takes the whole pane once the pane is narrower than the cap.
/// The reading column: `WFull` up to the prose cap, so a page of five lines
/// keeps the width of the column instead of shrinking to its text, and no
/// `St::Flex1`, so it never swallows the pane's free width.
fn reading_column(content: Vec<ElementBuilder>) -> ElementBuilder {
    el(El::Div)
        .st([St::WFull, St::MaxWProse, St::MinW0])
        .append(content)
}

fn content_row(column: ElementBuilder, toc: ElementBuilder) -> ElementBuilder {
    el(El::Div)
        .st([St::DisplayFlex, St::GapXl, St::JustifyCenter])
        .append([column, toc])
}

fn build_prev_next_nav(prev: Option<&DocPage>, next: Option<&DocPage>) -> ElementBuilder {
    let mut nav = el(El::Nav)
        .st([
            St::DisplayFlex,
            St::JustifyBetween,
            St::ItemsCenter,
            St::BorderT,
            St::BorderBDefault,
        ])
        .st([St::Mt2xl, St::PtLg]);

    let prev_el = if let Some(p) = prev {
        Link::to(&p.path, &format!("\u{2190} {}", p.title))
            .st([
                St::NoDecoration,
                St::TextMuted,
                St::TextSm,
                St::CursorPointer,
                St::TransitionColors,
            ])
            .hover([St::TextAccent])
    } else {
        el(El::Span)
    };

    let next_el = if let Some(n) = next {
        Link::to(&n.path, &format!("{} \u{2192}", n.title))
            .st([
                St::NoDecoration,
                St::TextMuted,
                St::TextSm,
                St::CursorPointer,
                St::TransitionColors,
            ])
            .hover([St::TextAccent])
    } else {
        el(El::Span)
    };

    nav = nav.append([prev_el, next_el]);
    nav
}

// ============================================================================
// Footer
// ============================================================================

fn build_footer() -> ElementBuilder {
    site_chrome::footer(&site_links())
}

// ============================================================================
// Handlers
// ============================================================================

#[handler]
fn on_route_change(state: &mut DocsState, ctx: &rwire::EventContext) {
    if let Some(path) = ctx.text() {
        if path == "/" {
            state.current_path.clear();
        } else {
            state.current_path = path.to_string();
        }
        state.searching = false;
        state.search_query.clear();
        state.sidebar_open = false;
    }
}

#[handler]
fn toggle_sidebar(state: &mut DocsState) {
    state.sidebar_open = !state.sidebar_open;
}

#[handler]
fn toggle_theme(theme: &mut Theme) {
    theme.mode = theme.mode.toggle();
}

#[handler]
fn on_search_input(state: &mut DocsState, ctx: &rwire::EventContext) {
    if let Some(text) = ctx.text() {
        state.search_query = text.to_string();
        state.searching = !state.search_query.is_empty();
    }
}

#[handler]
fn close_search(state: &mut DocsState) {
    state.searching = false;
    state.search_query.clear();
}

#[cfg(test)]
mod search_a11y_tests {
    #[test]
    fn the_breadcrumb_section_is_title_cased() {
        assert_eq!(super::title_case("getting started"), "Getting Started");
        assert_eq!(super::title_case("theming"), "Theming");
    }

    use super::*;

    /// #63 item 10: the search field has an accessible name.
    #[test]
    fn the_search_input_is_labelled() {
        let html = search_box(&DocsState::default()).to_static_html();
        let input = html
            .find("<input")
            .map(|at| &html[at..at + html[at..].find('>').unwrap_or(0)])
            .unwrap_or("");
        assert!(input.contains(" aria-label=\""), "{input}");
    }

    /// #63 item 2: while results show, Escape closes them. The runtime clicks
    /// the `[data-kbd="escape"]` element on Escape, even from inside the field
    /// (`runtime/src/router.ts`); the backdrop's click closes the search.
    #[test]
    fn escape_closes_the_results() {
        let state = DocsState {
            search_query: "state".to_string(),
            searching: true,
            ..DocsState::default()
        };
        let html = search_box(&state).to_static_html();
        assert!(html.contains(" data-kbd=\"escape\""), "{html}");
    }
}

#[cfg(test)]
mod landmark_tests {
    use super::*;

    /// #63 items 6-7: a skip link to `#main` comes first, the page has a
    /// `<main id="main">` and a `<nav>`.
    #[test]
    fn the_page_has_a_skip_link_main_and_nav() {
        let html = root().to_static_html();
        let first_link = html.find("<a ").map(|at| &html[at..]).unwrap_or("");
        assert!(
            first_link.starts_with("<a ")
                && first_link[..first_link.find('>').unwrap_or(0)].contains("href=\"#main\""),
            "the first link skips to #main"
        );
        assert!(
            html.contains("<main") && html.contains(" id=\"main\""),
            "a <main id=\"main\">"
        );
        assert!(html.contains("<nav"), "a <nav>");
        let main_tag = html
            .find("<main")
            .map(|at| &html[at..at + html[at..].find('>').unwrap_or(0)])
            .unwrap_or("");
        assert!(
            main_tag.contains(" tabindex=\"-1\""),
            "<main> takes focus when the skip link is followed: {main_tag}"
        );
    }
}

#[cfg(test)]
mod shell_link_tests {
    use super::*;

    /// #82 D2: the header's logo link has a text, like the other sites.
    #[test]
    fn the_logo_link_names_rwire() {
        assert!(root().to_static_html().contains(">rwire</a>"));
    }

    /// #82 D1: the footer points at the repository, not at placeholders.
    #[test]
    fn the_footer_links_the_repository() {
        let html = root().to_static_html();
        assert!(html.contains("href=\"https://github.com/arte-fact/rwire\""));
        assert!(!html.contains("discord.gg"));
    }
}

#[cfg(test)]
mod layout_tests {
    use rwire::Read;

    use super::*;

    /// The CSS a tree's style keys generate.
    fn css(tree: &ElementBuilder) -> String {
        let (_, keys) = tree.to_static_html_and_styles(&|_: &Read| None);
        keys.iter().filter_map(|key| key.to_css_rule()).collect()
    }

    /// The middle pane centres its content, and the column keeps its width:
    /// a page of five lines must not shrink to its text and jump to the middle.
    #[test]
    fn the_middle_pane_centres_its_content() {
        let row = css(&content_row(
            reading_column(vec![]),
            el(El::Div).st([St::W220px]),
        ));
        assert!(row.contains("justify-content:center"), "{row}");

        let column = css(&reading_column(vec![]));
        assert!(column.contains("width:100%"), "{column}");
        assert!(column.contains("max-width:65ch"), "{column}");
        assert!(
            !column.contains("flex:1"),
            "a growing column takes all the free width: {column}"
        );
    }
}
