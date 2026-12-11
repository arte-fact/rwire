//! rwire Website
//!
//! The official rwire marketing landing page.
//! Built with rwire itself, demonstrating the framework's capabilities.

use rwire::capsule_gen::{CapsuleConfig, FontFace};
use rwire::icons::{icon, Icon};
use rwire::style_tokens::St;
use rwire::theme::Theme;
use rwire::{el, handler, renderer, theme, At, Av, El, ElementBuilder, Server};
use rwire_components::*;
use rwire_themes::palettes;

// ============================================================================
// Configuration
// ============================================================================

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

struct Config {
    bind_addr: String,
    docs_url: String,
    design_system_url: String,
    examples_url: String,
}

impl Config {
    fn from_env() -> Self {
        Self {
            bind_addr: env_or("BIND_ADDR", "0.0.0.0:9000"),
            docs_url: env_or("DOCS_URL", "http://127.0.0.1:9001"),
            design_system_url: env_or("DESIGN_SYSTEM_URL", "http://127.0.0.1:9002"),
            examples_url: env_or("EXAMPLES_URL", "http://127.0.0.1:9003"),
        }
    }
}

// Store cross-site URLs as static strings (set once at startup)
static mut DOCS_URL: &str = "";
static mut DESIGN_SYSTEM_URL: &str = "";
static mut EXAMPLES_URL: &str = "";

fn docs_url() -> &'static str {
    unsafe { DOCS_URL }
}

fn design_system_url() -> &'static str {
    unsafe { DESIGN_SYSTEM_URL }
}

fn examples_url() -> &'static str {
    unsafe { EXAMPLES_URL }
}

// ============================================================================
// Entry Point
// ============================================================================

#[theme]
fn site_theme() -> Theme {
    Theme::default().palette(palettes::nord())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env();

    // Leak strings so they live for 'static — only called once at startup
    unsafe {
        DOCS_URL = Box::leak(config.docs_url.into_boxed_str());
        DESIGN_SYSTEM_URL = Box::leak(config.design_system_url.into_boxed_str());
        EXAMPLES_URL = Box::leak(config.examples_url.into_boxed_str());
    }

    println!("rwire Website");
    println!("Open http://127.0.0.1:9000 in your browser");
    println!();

    let capsule_config =
        CapsuleConfig::new()
        .font(FontFace::google("Quicksand", &[300, 400, 600, 700]))
        .title("rwire: server-side UI for Rust over a binary protocol")
        .lang("en")
        .description("rwire is a Rust UI framework: the server owns the state and renders the DOM over a compact binary WebSocket protocol, with a small runtime in the browser.");

    Server::bind(&config.bind_addr)?
        .root(root)
        .capsule_config(capsule_config)
        .theme(site_theme())
        .run()
        .await
}

// ============================================================================
// Root Layout
// ============================================================================

fn root() -> ElementBuilder {
    el(El::Div)
        .st([St::BgApp, St::TextDefault, St::MinHScreen])
        .append([
            rwire_components::Link::skip_to("main").build(),
            build_header(),
            el(El::Main)
                .attr("id", "main")
                .at(At::Tabindex, Av::MinusOne)
                .st([St::ScrollMtHeader])
                .append([build_landing_page()]),
            build_footer(),
        ])
}

// ============================================================================
// Header
// ============================================================================

fn build_header() -> ElementBuilder {
    // Left side: logo
    let left = el(El::Span)
        .attr(
            "style",
            "font-family:'Quicksand',sans-serif;font-weight:300;letter-spacing:0.02em",
        )
        .st([St::TextLg, St::TextDefault])
        .text("rwire");

    // Right side: nav links + theme controls
    let right = Stack::row()
        .gap(Gap::Sm)
        .align(StackAlign::Center)
        .children([
            el(El::Nav)
                .st([St::DisplayFlex, St::ItemsCenter, St::GapSm])
                .append([
                    el(El::A)
                        .attr("href", docs_url())
                        .st([
                            St::TextSm,
                            St::TextMuted,
                            St::NoDecoration,
                            St::CursorPointer,
                        ])
                        .hover([St::TextDefault])
                        .text("Docs"),
                    el(El::A)
                        .attr("href", design_system_url())
                        .st([
                            St::TextSm,
                            St::TextMuted,
                            St::NoDecoration,
                            St::CursorPointer,
                        ])
                        .hover([St::TextDefault])
                        .text("Components"),
                    el(El::A)
                        .attr("href", examples_url())
                        .st([
                            St::TextSm,
                            St::TextMuted,
                            St::NoDecoration,
                            St::CursorPointer,
                        ])
                        .hover([St::TextDefault])
                        .text("Examples"),
                ]),
            render_theme_toggle(),
        ])
        .build();

    el(El::Header)
        .st([
            St::PositionSticky,
            St::Top0,
            St::Z50,
            St::BgApp,
            St::BorderBDefault,
            St::DisplayFlex,
            St::ItemsCenter,
            St::JustifyBetween,
            St::PxMd,
        ])
        .st([St::HHeader])
        .append([left, right])
}

#[renderer]
fn render_theme_toggle(theme: &Theme) -> ElementBuilder {
    ThemeToggle::new()
        .mode(theme.mode.into())
        .on_toggle(toggle_theme_spec())
        .build()
}

// ============================================================================
// Landing Page
// ============================================================================

fn build_landing_page() -> ElementBuilder {
    el(El::Div).append([
        section_hero(),
        section_stats(),
        section_code_example(),
        section_features(),
        section_surfaces(),
        section_comparison(),
        section_cta(),
    ])
}

// -- Section 1: Hero ----------------------------------------------------------

fn section_hero() -> ElementBuilder {
    let get_started_url = format!(
        "{}/docs/01-getting-started/install",
        docs_url().trim_end_matches('/')
    );

    el(El::Div)
        .st([St::TextCenter, St::MxAuto, St::MaxW48rem, St::PxSm])
        .st([St::Pt3xl, St::PbXl])
        .append([
            // Title
            el(El::H1)
                .attr(
                    "style",
                    "font-family:'Quicksand',sans-serif;font-weight:300;letter-spacing:0.02em",
                )
                .st([St::Text3xl, St::LeadingTight, St::TextHigh, St::MbMd])
                .md([St::Text5xl])
                .text("rwire"),
            // Subtitle
            el(El::P)
                .st([St::TextBase, St::TextMuted, St::LeadingRelaxed, St::MbLg])
                .md([St::TextXl])
                .text("Server-side UI with a binary protocol."),
            // Install command
            el(El::Div)
                .st([
                    St::DisplayInlineFlex,
                    St::ItemsCenter,
                    St::GapSm,
                    St::BgSubtle,
                    St::RoundedMd,
                    St::PxMd,
                    St::PySm,
                    St::MbLg,
                ])
                .append([
                    el(El::Span).st([St::TextMuted]).text("$"),
                    Code::inline(INSTALL).build(),
                    CopyButton::new(INSTALL).build(),
                ]),
            // CTAs
            Stack::row()
                .gap(Gap::Md)
                .justify(StackJustify::Center)
                .children([el(El::A)
                    .attr("href", &get_started_url)
                    .st([St::NoDecoration])
                    .append([Button::primary("Get Started \u{2192}").build()])])
                .build(),
        ])
}

// -- Section 2: Stats ---------------------------------------------------------

/// rwire is not on crates.io yet: it installs from the repository.
const INSTALL: &str = "cargo add --git https://github.com/arte-fact/rwire rwire";

fn section_stats() -> ElementBuilder {
    let stats = [
        ("~12KB", "Client, gzipped (runtime + styles)"),
        ("~30 bytes", "Per UI update"),
        ("65", "Components + 5 guides"),
        ("~42KB", "Server memory per connection"),
    ];

    el(El::Div)
        .st([St::MxAuto, St::MaxW56rem, St::PxMd])
        .st([St::PtXl, St::Pb3xl])
        .append([Card::new()
            .shadow(CardShadow::None)
            .child(
                el(El::Div)
                    .st([St::DisplayGrid, St::GridCols2, St::GapLg, St::TextCenter])
                    .md([St::GridCols4])
                    .append(
                        stats
                            .iter()
                            .map(|(value, label)| {
                                el(El::Div).append([
                                    el(El::Div)
                                        .st([St::Text3xl, St::FontBold, St::TextAccent])
                                        .text(value),
                                    el(El::Div).st([St::TextSm, St::TextMuted]).text(label),
                                ])
                            })
                            .collect::<Vec<_>>(),
                    ),
            )
            .build()])
}

// -- Section 3: Code Example --------------------------------------------------

/// The sample is a real program: `sample_counter.rs` is compiled by the test below.
const COUNTER_SAMPLE: &str = include_str!("sample_counter.rs");

fn section_code_example() -> ElementBuilder {
    let code = COUNTER_SAMPLE;

    let annotations = [
        (
            "#[derive(State)]",
            "State is a Rust struct. Typed, owned, serializable.",
        ),
        ("#[handler]", "Handlers are plain functions. No ceremony."),
        (
            "#[renderer]",
            "Renderers re-run automatically when state changes.",
        ),
    ];

    el(El::Div)
        .st([St::BgSubtle, St::Py3xl, St::PxLg])
        .append([el(El::Div).st([St::MxAuto, St::MaxW56rem]).append([
            // Header
            el(El::H2)
                .st([St::Text2xl, St::FontSemibold, St::TextCenter, St::MbSm])
                .text(&format!(
                    "A complete app in {} lines",
                    COUNTER_SAMPLE.trim_end().lines().count()
                )),
            el(El::P)
                .st([St::TextMuted, St::TextCenter, St::MbLg])
                .text(
                    "Define state, write handlers, attach renderers. The macros handle the rest.",
                ),
            // Two-column layout: code + annotations
            el(El::Div)
                .st([St::DisplayFlex, St::FlexCol, St::GapLg])
                .md([St::FlexRow])
                .append([
                    // Code block (left, wider)
                    el(El::Div)
                        .st([St::Flex1, St::MinW0, St::OverflowXAuto])
                        .append([Code::block(code).language("rust").build()]),
                    // Annotations (right, narrower)
                    el(El::Div)
                        .st([
                            St::MaxW280px,
                            St::DisplayFlex,
                            St::FlexCol,
                            St::GapMd,
                            St::JustifyCenter,
                        ])
                        .append(
                            annotations
                                .iter()
                                .map(|(macro_name, desc)| {
                                    el(El::Div).st([St::PySm]).append([
                                        Code::inline(macro_name.to_string()).build(),
                                        el(El::P)
                                            .st([St::TextSm, St::TextMuted, St::MtXs])
                                            .text(desc),
                                    ])
                                })
                                .collect::<Vec<_>>(),
                        ),
                ]),
        ])])
}

// -- Section 4: Feature Grid --------------------------------------------------

fn section_features() -> ElementBuilder {
    let features: [(Icon, &str, &str); 6] = [
        (
            Icon::Zap,
            "Binary Protocol",
            "A UI update is tens of bytes of binary opcodes \u{2014} not JSON, not HTML fragments \u{2014} parsed in microseconds.",
        ),
        (
            Icon::Feather,
            "~12KB Client",
            "The whole client \u{2014} runtime plus styles \u{2014} in one small document, about 12KB gzipped. Element/event maps and CSS stream lazily over the wire, so you only receive what your app uses.",
        ),
        (
            Icon::Shield,
            "Fully Typed",
            "State, handlers, renderers, components, even list keys \u{2014} all Rust. Reorders morph by identity and keep input focus.",
        ),
        (
            Icon::Cpu,
            "Lean Connections",
            "About 42KB of server memory per live connection on a minimal app: 5,000 connections fit in about 210MB (measured with bench/conn-memory). No GC pauses, no JVM warmup.",
        ),
        (
            Icon::Palette,
            "Batteries: 65 Components",
            "Chat surfaces with seamless history, file trees, a code editor with dirty tracking, streamed content \u{2014} typed, themed, catalogued.",
        ),
        (
            Icon::Leaf,
            "Low Carbon",
            "Tiny binary diffs instead of re-rendered HTML or JSON. Fewer bytes = less energy across the stack.",
        ),
    ];

    el(El::Div).st([St::Py3xl, St::PxLg]).append([el(El::Div)
        .st([St::MxAuto, St::MaxW56rem])
        .append([
            el(El::H2)
                .st([St::Text2xl, St::FontSemibold, St::TextCenter, St::MbLg])
                .text("Why rwire"),
            el(El::Div)
                .st([St::DisplayGrid, St::GridCols1, St::GapLg])
                .md([St::GridCols2])
                .lg([St::GridCols3])
                .append(
                    features
                        .iter()
                        .map(|(ico, title, desc)| {
                            Card::new()
                                .shadow(CardShadow::None)
                                .child(
                                    Stack::column()
                                        .gap(Gap::Sm)
                                        .children([
                                            el(El::Div).st([St::TextAccent]).append([icon(*ico)]),
                                            el(El::Div).st([St::FontSemibold]).text(title),
                                            el(El::P).st([St::TextSm, St::TextMuted]).text(desc),
                                        ])
                                        .build(),
                                )
                                .build()
                        })
                        .collect::<Vec<_>>(),
                ),
        ])])
}

// -- Section 5: Comparison Table ----------------------------------------------

// -- Section: built-in surfaces (F8) -------------------------------------------
// Not screenshots: these are the actual components, rendered by the framework
// this page runs on.
fn section_surfaces() -> ElementBuilder {
    use rwire_components::{ChatAuthor, ChatEntry, CodeEditor, TypingIndicator};

    let chat_demo = el(El::Div)
        .st([
            St::DisplayFlex,
            St::FlexCol,
            St::GapMd,
            St::BgSurface,
            St::PMd,
            St::RoundedMd,
        ])
        .append([
            ChatEntry::new(
                ChatAuthor::user("you"),
                el(El::P).st([St::TextSm]).text("Ship the release?"),
            )
            .key("w1")
            .time("14:31")
            .build(),
            ChatEntry::new(
                ChatAuthor::agent("agent"),
                el(El::P)
                    .st([St::TextSm])
                    .text("Checks are green \u{2014} shipping."),
            )
            .key("w2")
            .time("14:32")
            .build(),
            TypingIndicator::new()
                .label("agent is typing\u{2026}")
                .build(),
        ]);

    let editor_demo = el(El::Div)
        .st([
            St::BgSurface,
            St::PMd,
            St::RoundedMd,
            St::DisplayFlex,
            St::FlexCol,
        ])
        .style(rwire::style::Style::new().set("max-height", "14rem"))
        .append([CodeEditor::new(
            "www-editor",
            "fn main() {\n    let ui = el(El::Div);\n    println!(\"no build step\");\n}",
        )
        .dirty_lines(&[false, true, false, false])
        .build()]);

    let card = |title: &str, sub: &str, body: ElementBuilder| {
        el(El::Div)
            .st([St::DisplayFlex, St::FlexCol, St::GapSm, St::MinW0])
            .append([
                el(El::H3).st([St::TextLg, St::FontSemibold]).text(title),
                el(El::P).st([St::TextSm, St::TextMuted]).text(sub),
                body,
            ])
    };

    el(El::Div).st([St::Py3xl, St::PxLg, St::BgSubtle]).append([el(El::Div)
        .st([St::MxAuto, St::MaxW56rem])
        .append([
            el(El::H2)
                .st([St::Text2xl, St::FontSemibold, St::TextCenter, St::MbSm])
                .text("Application surfaces, built in"),
            el(El::P)
                .st([St::TextSm, St::TextMuted, St::TextCenter, St::MbLg])
                .append([
                    el(El::Span).text("These aren't screenshots \u{2014} they're the real components, rendered by the framework this page runs on. For the live versions, run "),
                    Code::inline("cargo run -p chat").build(),
                    el(El::Span).text(" and "),
                    Code::inline("cargo run -p editor").build(),
                    el(El::Span).text("."),
                ]),
            el(El::Div)
                .st([St::DisplayGrid, St::GridCols1, St::GapLg])
                .md([St::GridCols2])
                .append([
                    card(
                        "Chat",
                        "ChatItem trait, seamless history via scroll sentinels, typing indicators, shared-state broadcast.",
                        chat_demo,
                    ),
                    card(
                        "Editor",
                        "File tree over a sandboxed root, dirty-line tracking, a save button that only lights up when it should.",
                        editor_demo,
                    ),
                ]),
        ])])
}

fn section_comparison() -> ElementBuilder {
    el(El::Div)
        .st([St::BgSubtle, St::Py3xl, St::PxLg])
        .append([el(El::Div).st([St::MxAuto, St::MaxW56rem]).append([
            el(El::H2)
                .st([St::Text2xl, St::FontSemibold, St::TextCenter, St::MbSm])
                .text("How rwire compares"),
            el(El::P)
                .st([St::TextMuted, St::TextCenter, St::MbLg])
                .text("Architecture and ballpark sizes; competitor figures are approximate."),
            el(El::Div).st([St::OverflowXAuto]).append([Table::new()
                .headers(["", "rwire", "LiveView", "Blazor", "htmx"])
                .row(TableRow::new().cells([
                    "Client runtime (gzipped)",
                    "~8KB",
                    "~47KB",
                    "~200KB*",
                    "~17KB",
                ]))
                .row(TableRow::new().cells(["Wire format", "Binary", "JSON", "JSON", "HTML"]))
                .row(TableRow::new().cells([
                    "Update cost",
                    "~30 bytes",
                    "25 bytes",
                    "100+ bytes",
                    "100+ bytes",
                ]))
                .row(TableRow::new().cells([
                    "Memory/conn",
                    "~42KB",
                    "5\u{2013}50KB",
                    "250KB",
                    "N/A",
                ]))
                .row(TableRow::new().cells(["Language", "Rust", "Elixir", "C#", "Any"]))
                .striped(true)
                .build()]),
            el(El::P)
                .st([St::TextSm, St::TextMuted, St::MtSm])
                .text("* Not gzipped and not re-measured; the other runtime sizes are gzipped."),
        ])])
}

// -- Section 6: CTA -----------------------------------------------------------

fn section_cta() -> ElementBuilder {
    let docs_base = docs_url().trim_end_matches('/');
    let read_docs_url = format!("{docs_base}/docs/01-getting-started/install");

    el(El::Div)
        .st([St::BgAccentSubtle, St::TextCenter, St::Py4xl, St::PxLg])
        .append([
            el(El::H2)
                .st([St::Text3xl, St::FontBold, St::MbLg])
                .text("Ready to build?"),
            // Install command
            el(El::Div)
                .st([
                    St::DisplayInlineFlex,
                    St::ItemsCenter,
                    St::GapSm,
                    St::BgApp,
                    St::RoundedMd,
                    St::PxMd,
                    St::PySm,
                    St::MbLg,
                ])
                .append([
                    el(El::Span).st([St::TextMuted]).text("$"),
                    Code::inline(INSTALL).build(),
                    CopyButton::new(INSTALL).build(),
                ]),
            // CTAs
            Stack::row()
                .gap(Gap::Md)
                .justify(StackJustify::Center)
                .children([
                    el(El::A)
                        .attr("href", &read_docs_url)
                        .st([St::NoDecoration])
                        .append([Button::primary("Read the docs \u{2192}").build()]),
                    el(El::A)
                        .attr("href", examples_url())
                        .st([St::NoDecoration])
                        .append([Button::ghost("Browse examples \u{2192}").build()]),
                ])
                .build(),
        ])
}

// ============================================================================
// Footer
// ============================================================================

fn build_footer() -> ElementBuilder {
    let docs_base = docs_url().trim_end_matches('/');

    Footer::new()
        .logo(
            el(El::Span)
                .attr(
                    "style",
                    "font-family:'Quicksand',sans-serif;font-weight:300;letter-spacing:0.02em",
                )
                .st([St::TextLg, St::TextDefault])
                .text("rwire"),
        )
        .tagline("Server-side UI framework with a binary protocol.")
        .column(
            FooterColumn::new("Documentation")
                .external_link(
                    "Getting Started",
                    &format!("{docs_base}/docs/01-getting-started/install"),
                )
                .external_link(
                    "Core Concepts",
                    &format!("{docs_base}/docs/02-core-concepts/state"),
                )
                .external_link(
                    "Components",
                    &format!("{docs_base}/docs/03-components/overview"),
                ),
        )
        .column(
            FooterColumn::new("Ecosystem")
                .external_link("Docs", docs_url())
                .external_link("Components", design_system_url())
                .external_link("Examples", examples_url()),
        )
        .column(
            FooterColumn::new("Community")
                .external_link("GitHub", "https://github.com/arte-fact/rwire"),
        )
        .copyright("\u{00a9} 2026 rwire contributors. MIT or Apache-2.0.")
        .build()
}

// ============================================================================
// Handlers
// ============================================================================

#[handler]
fn toggle_theme(theme: &mut Theme) {
    theme.mode = theme.mode.toggle();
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
mod tests {
    // The landing page's sample, compiled and rendered here so it cannot drift from the API.
    include!("sample_counter.rs");

    #[test]
    fn the_landing_sample_renders_its_button_and_count() {
        // `main` is part of the sample but never called here: naming it keeps dead_code quiet.
        let _ = main;
        let html = root().to_static_html();
        assert!(html.contains("<button"), "{html}");
        assert!(html.contains(">0<"), "{html}");
    }
}
