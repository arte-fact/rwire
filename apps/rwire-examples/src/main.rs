//! rwire Examples
//!
//! Gallery website showcasing all rwire example projects.

use rwire::capsule_gen::{CapsuleConfig, FontFace};
use rwire::style_tokens::St;
use rwire::theme::{Theme, ThemeStyle};
use rwire::{el, handler, renderer, theme, At, Av, El, ElementBuilder, Server, State};
use rwire_components::*;
use rwire_themes::{palettes, styles};

// ============================================================================
// Configuration
// ============================================================================

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

struct Config {
    bind_addr: String,
    website_url: String,
    docs_url: String,
    design_system_url: String,
}

impl Config {
    fn from_env() -> Self {
        Self {
            bind_addr: env_or("BIND_ADDR", "0.0.0.0:9003"),
            website_url: env_or("WEBSITE_URL", "http://127.0.0.1:9000"),
            docs_url: env_or("DOCS_URL", "http://127.0.0.1:9001"),
            design_system_url: env_or("DESIGN_SYSTEM_URL", "http://127.0.0.1:9002"),
        }
    }
}

static mut WEBSITE_URL: &str = "";
static mut DOCS_URL: &str = "";
static mut DESIGN_SYSTEM_URL: &str = "";

fn website_url() -> &'static str {
    unsafe { WEBSITE_URL }
}

fn docs_url() -> &'static str {
    unsafe { DOCS_URL }
}

fn design_system_url() -> &'static str {
    unsafe { DESIGN_SYSTEM_URL }
}

// ============================================================================
// Example Data
// ============================================================================

const COUNTER_CODE: &str = include_str!("../../../examples/counter/src/main.rs");
const TODOLIST_CODE: &str = include_str!("../../../examples/todolist/src/main.rs");
const FINE_GRAINED_CODE: &str = include_str!("../../../examples/fine-grained/src/main.rs");
const TODO_COMBINED_CODE: &str = include_str!("../../../examples/todo-combined/src/main.rs");
const ASYNC_ACTION_CODE: &str = include_str!("../../../examples/async-action/src/main.rs");
const ROUTER_CODE: &str = include_str!("../../../examples/router/src/main.rs");
const NESTED_CODE: &str = include_str!("../../../examples/nested/src/main.rs");
const CHAT_CODE: &str = include_str!("../../../examples/chat/src/main.rs");
const EDITOR_CODE: &str = include_str!("../../../examples/editor/src/main.rs");
const PUSH_CODE: &str = include_str!("../../../examples/push/src/main.rs");
const AUDIO_CODE: &str = include_str!("../../../examples/audio/src/main.rs");

#[derive(Clone)]
struct Example {
    title: &'static str,
    description: &'static str,
    complexity: Complexity,
    tags: &'static [&'static str],
    run_command: &'static str,
    code: Option<&'static str>,
    external_url: Option<fn() -> &'static str>,
}

#[derive(Clone, Copy, PartialEq)]
enum Complexity {
    Beginner,
    Intermediate,
    Advanced,
}

impl Complexity {
    fn label(self) -> &'static str {
        match self {
            Self::Beginner => "Beginner",
            Self::Intermediate => "Intermediate",
            Self::Advanced => "Advanced",
        }
    }

    fn filter_index(self) -> usize {
        match self {
            Self::Beginner => 1,
            Self::Intermediate => 2,
            Self::Advanced => 3,
        }
    }
}

fn examples() -> Vec<Example> {
    vec![
        Example {
            title: "Counter",
            description: "A minimal counter app demonstrating state, handlers, and renderers. The simplest possible rwire application.",
            complexity: Complexity::Beginner,
            tags: &["State", "Handlers", "Renderers"],
            run_command: "cargo run -p counter",
            code: Some(COUNTER_CODE),
            external_url: None,
        },
        Example {
            title: "Todo List",
            description: "A todo list with add, toggle, and filter functionality. Shows reactive state with collections and form handling.",
            complexity: Complexity::Beginner,
            tags: &["Collections", "Forms", "Filtering"],
            run_command: "cargo run -p todolist",
            code: Some(TODOLIST_CODE),
            external_url: None,
        },
        Example {
            title: "Fine-Grained Reactivity",
            description: "Demonstrates TypeId-based filtering for selective re-renders. Only the renderers that depend on changed state are re-invoked.",
            complexity: Complexity::Intermediate,
            tags: &["TypeId", "Selective Re-render", "Performance"],
            run_command: "cargo run -p fine-grained",
            code: Some(FINE_GRAINED_CODE),
            external_url: None,
        },
        Example {
            title: "Multi-State TodoMVC",
            description: "A full TodoMVC implementation with memory and persisted state: it wires SQLite persistence and uses ItemRef for type-safe dynamic content.",
            complexity: Complexity::Advanced,
            tags: &["Persisted (SQLite)", "Memory State", "ItemRef"],
            run_command: "cargo run -p todo-combined",
            code: Some(TODO_COMBINED_CODE),
            external_url: None,
        },
        Example {
            title: "Router",
            description: "A persistent shell with an outlet(): Link navigation without page reloads, deep links, back/forward, and a nav highlight that follows the URL.",
            complexity: Complexity::Beginner,
            tags: &["Router", "outlet()", "Deep Links"],
            run_command: "cargo run -p router",
            code: Some(ROUTER_CODE),
            external_url: None,
        },
        Example {
            title: "Async Actions",
            description: "Handlers that call ctx.defer(): ordinary buttons and forms spin while the work runs and show its error when it fails, with no reflection code.",
            complexity: Complexity::Intermediate,
            tags: &["ctx.defer()", "Action Reflection", "Forms"],
            run_command: "cargo run -p async-action",
            code: Some(ASYNC_ACTION_CODE),
            external_url: None,
        },
        Example {
            title: "Nested Regions",
            description: "A synced region inside another one, both over the same state: each re-renders only for the fields it reads.",
            complexity: Complexity::Intermediate,
            tags: &["Nested Renderers", "Field Masks"],
            run_command: "cargo run -p nested",
            code: Some(NESTED_CODE),
            external_url: None,
        },
        Example {
            title: "Chatroom",
            description: "An ephemeral multi-tab chatroom: messages broadcast live to every connection through shared state, with a typing indicator and the Chat components.",
            complexity: Complexity::Intermediate,
            tags: &["Shared State", "Multi-tab", "Chat"],
            run_command: "cargo run -p chat",
            code: Some(CHAT_CODE),
            external_url: None,
        },
        Example {
            title: "Web Push",
            description: "Notifications with rwire-push: one button subscribes the browser, another sends a notification to every subscriber.",
            complexity: Complexity::Intermediate,
            tags: &["rwire-push", "Notifications", "VAPID"],
            run_command: "cargo run -p push",
            code: Some(PUSH_CODE),
            external_url: None,
        },
        Example {
            title: "File Editor",
            description: "A file explorer and editor over a sample tree: markdown preview, code highlighting, autosave, managed create/rename/delete, guarded conflicts and an optional vim mode.",
            complexity: Complexity::Advanced,
            tags: &["FileEditor", "Autosave", "Runtime Extension"],
            run_command: "cargo run -p editor",
            code: Some(EDITOR_CODE),
            external_url: None,
        },
        Example {
            title: "Microphone & Playback",
            description: "Microphone capture and gapless playback over a dedicated audio socket: speak and hear it back, or play a tone with marks.",
            complexity: Complexity::Advanced,
            tags: &["rwire-audio", "Microphone", "Extension Socket"],
            run_command: "cargo run -p audio",
            code: Some(AUDIO_CODE),
            external_url: None,
        },
        Example {
            title: "Design System",
            description: "Interactive showcase of 65 rwire components across layout, forms, data display, feedback, navigation and overlay categories.",
            complexity: Complexity::Intermediate,
            tags: &["Components", "Interactive", "Showcase"],
            run_command: "cargo run -p rwire-design-system",
            code: None,
            external_url: Some(design_system_url),
        },
    ]
}

// ============================================================================
// State
// ============================================================================

#[derive(State, Default)]
#[storage(memory)]
struct GalleryState {
    active_filter: usize, // 0=all, 1=beginner, 2=intermediate, 3=advanced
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

    unsafe {
        WEBSITE_URL = Box::leak(config.website_url.into_boxed_str());
        DOCS_URL = Box::leak(config.docs_url.into_boxed_str());
        DESIGN_SYSTEM_URL = Box::leak(config.design_system_url.into_boxed_str());
    }

    println!("rwire Examples");
    println!("Open http://127.0.0.1:9003 in your browser");
    println!();

    let capsule_config =
        CapsuleConfig::new().font(FontFace::google("Quicksand", &[300, 400, 600, 700]));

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
                .append([build_hero(), render_gallery()]),
            build_footer(),
        ])
}

// ============================================================================
// Header
// ============================================================================

fn build_header() -> ElementBuilder {
    let left = el(El::A)
        .attr("href", website_url())
        .attr(
            "style",
            "font-family:'Quicksand',sans-serif;font-weight:300;letter-spacing:0.02em",
        )
        .st([
            St::TextLg,
            St::CursorPointer,
            St::TextDefault,
            St::NoDecoration,
        ])
        .text("rwire");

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
                ]),
            el(El::Div)
                .st([St::DisplayNone])
                .md([St::DisplayFlex])
                .append([render_style_switcher()]),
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

#[renderer]
fn render_style_switcher(theme: &Theme) -> ElementBuilder {
    Stack::row()
        .gap(Gap::Xs)
        .align(StackAlign::Center)
        .children([
            Button::ghost(theme.style.label())
                .size(ButtonSize::Sm)
                .on_click(cycle_theme_style_spec()),
            Button::ghost(if theme.palette_ref().is_some() {
                "Nord"
            } else {
                "Default"
            })
            .size(ButtonSize::Sm)
            .on_click(cycle_palette_spec()),
        ])
        .build()
}

// ============================================================================
// Hero
// ============================================================================

fn build_hero() -> ElementBuilder {
    el(El::Div)
        .st([St::TextCenter, St::MxAuto, St::MaxW48rem, St::PxSm])
        .st([St::PtXl, St::PbLg])
        .append([
            el(El::H1)
                .attr(
                    "style",
                    "font-family:'Quicksand',sans-serif;font-weight:300;letter-spacing:0.02em",
                )
                .st([St::Text3xl, St::LeadingTight, St::TextHigh, St::MbSm])
                .md([St::Text4xl])
                .text("rwire Examples"),
            el(El::P)
                .st([St::TextBase, St::TextMuted, St::LeadingRelaxed])
                .md([St::TextLg])
                .text("Learn by example. Each project demonstrates a different rwire capability."),
        ])
}

// ============================================================================
// Gallery
// ============================================================================

#[renderer]
fn render_gallery(state: &GalleryState) -> ElementBuilder {
    let all_examples = examples();
    let filtered: Vec<&Example> = all_examples
        .iter()
        .filter(|e| state.active_filter == 0 || e.complexity.filter_index() == state.active_filter)
        .collect();

    let f = state.active_filter;

    el(El::Div)
        .st([St::MxAuto, St::MaxW56rem, St::PxMd, St::PbXl])
        .append([
            // Filter bar
            Stack::row()
                .gap(Gap::Sm)
                .justify(StackJustify::Center)
                .children([
                    if f == 0 {
                        Button::primary("All")
                    } else {
                        Button::ghost("All")
                    }
                    .size(ButtonSize::Sm)
                    .on_click(set_filter_all_spec()),
                    if f == 1 {
                        Button::primary("Beginner")
                    } else {
                        Button::ghost("Beginner")
                    }
                    .size(ButtonSize::Sm)
                    .on_click(set_filter_beginner_spec()),
                    if f == 2 {
                        Button::primary("Intermediate")
                    } else {
                        Button::ghost("Intermediate")
                    }
                    .size(ButtonSize::Sm)
                    .on_click(set_filter_intermediate_spec()),
                    if f == 3 {
                        Button::primary("Advanced")
                    } else {
                        Button::ghost("Advanced")
                    }
                    .size(ButtonSize::Sm)
                    .on_click(set_filter_advanced_spec()),
                ])
                .build(),
            // Grid
            el(El::Div)
                .st([St::DisplayGrid, St::GridCols1, St::GapLg, St::MtLg])
                .md([St::GridCols2])
                .append(
                    filtered
                        .iter()
                        .map(|e| build_example_card(e))
                        .collect::<Vec<_>>(),
                ),
        ])
}

fn build_example_card(example: &Example) -> ElementBuilder {
    let badge_intent = match example.complexity {
        Complexity::Beginner => BadgeIntent::Success,
        Complexity::Intermediate => BadgeIntent::Primary,
        Complexity::Advanced => BadgeIntent::Warning,
    };

    let mut content = Stack::column().gap(Gap::Sm).children([
        // Complexity badge + title
        Stack::row()
            .gap(Gap::Sm)
            .align(StackAlign::Center)
            .children([
                Badge::new()
                    .intent(badge_intent)
                    .text(example.complexity.label())
                    .build(),
                el(El::H3)
                    .st([St::FontSemibold, St::TextLg])
                    .text(example.title),
            ])
            .build(),
        // Description
        el(El::P)
            .st([St::TextSm, St::TextMuted])
            .text(example.description),
        // Tags
        Stack::row()
            .gap(Gap::Xs)
            .children(
                example
                    .tags
                    .iter()
                    .map(|tag| Badge::default_badge(tag.to_string()).build())
                    .collect::<Vec<_>>(),
            )
            .build(),
    ]);

    // Code preview: ~20 lines of the app's own code
    if let Some(code) = example.code {
        let preview = code_excerpt(code);
        content = content.children([el(El::Div)
            .st([St::OverflowXAuto, St::RoundedMd, St::MtSm])
            .append([Code::block(preview).language("rust").build()])]);
    }

    // Run command
    content = content.children([el(El::Div)
        .st([
            St::DisplayFlex,
            St::ItemsCenter,
            St::GapSm,
            St::BgSubtle,
            St::RoundedMd,
            St::PxSm,
            St::PySm,
            St::MtSm,
        ])
        .append([
            el(El::Span).st([St::TextMuted, St::TextXs]).text("$"),
            Code::inline(example.run_command).build(),
            CopyButton::new(example.run_command).build(),
        ])]);

    // External link if available
    if let Some(url_fn) = example.external_url {
        content = content.children([el(El::A)
            .attr("href", url_fn())
            .st([
                St::TextSm,
                St::TextAccent,
                St::NoDecoration,
                St::CursorPointer,
            ])
            .hover([St::TextDefault])
            .text("View live \u{2192}")]);
    }

    Card::new()
        .shadow(CardShadow::Sm)
        .child(content.build())
        .build()
}

// ============================================================================
// Footer
// ============================================================================

fn build_footer() -> ElementBuilder {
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
            FooterColumn::new("Ecosystem")
                .external_link("Website", website_url())
                .external_link("Docs", docs_url())
                .external_link("Components", design_system_url()),
        )
        .column(
            FooterColumn::new("Community")
                .external_link("GitHub", "https://github.com/arte-fact/rwire"),
        )
        .copyright("\u{00a9} 2026 rwire contributors. MIT License.")
        .build()
}

// ============================================================================
// Handlers
// ============================================================================

#[handler]
fn set_filter_all(state: &mut GalleryState) {
    state.active_filter = 0;
}

#[handler]
fn set_filter_beginner(state: &mut GalleryState) {
    state.active_filter = 1;
}

#[handler]
fn set_filter_intermediate(state: &mut GalleryState) {
    state.active_filter = 2;
}

#[handler]
fn set_filter_advanced(state: &mut GalleryState) {
    state.active_filter = 3;
}

#[handler]
fn toggle_theme(theme: &mut Theme) {
    theme.mode = theme.mode.toggle();
}

#[handler]
fn cycle_theme_style(theme: &mut Theme) {
    let mut all = vec![ThemeStyle::soft()];
    all.extend(styles::ALL.iter().map(|f| f()));
    let idx = all.iter().position(|s| *s == theme.style).unwrap_or(0);
    theme.style = all[(idx + 1) % all.len()];
}

#[handler]
fn cycle_palette(theme: &mut Theme) {
    if theme.palette_ref().is_some() {
        theme.clear_palette();
    } else {
        theme.set_palette(palettes::nord());
    }
}

/// About 20 lines of an example's source, from its first state, handler or
/// renderer: the file's head is a doc comment and imports.
fn code_excerpt(code: &str) -> String {
    let lines: Vec<&str> = code.lines().collect();
    let start = lines
        .iter()
        .position(|line| {
            ["#[derive(State", "#[handler", "#[renderer"]
                .iter()
                .any(|marker| line.starts_with(marker))
        })
        .unwrap_or(0);
    lines[start..]
        .iter()
        .take(20)
        .copied()
        .collect::<Vec<_>>()
        .join("\n")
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
mod gallery_tests {
    use super::*;

    /// #82 X1: every example under `examples/` has a card.
    #[test]
    fn every_example_is_listed() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
        let listed: Vec<&str> = examples()
            .iter()
            .filter_map(|e| e.run_command.strip_prefix("cargo run -p "))
            .collect();
        for entry in std::fs::read_dir(dir).expect("examples/") {
            let name = entry
                .expect("entry")
                .file_name()
                .into_string()
                .expect("utf-8");
            assert!(listed.contains(&name.as_str()), "{name} has no card");
        }
    }

    /// #82 X5: a code preview starts at the app's code, not at its doc comment.
    #[test]
    fn previews_show_app_code() {
        for example in examples() {
            if let Some(code) = example.code {
                let preview = code_excerpt(code);
                assert!(
                    preview.starts_with("#[derive(State")
                        || preview.starts_with("#[handler")
                        || preview.starts_with("#[renderer"),
                    "{}: {}",
                    example.title,
                    preview.lines().next().unwrap_or("")
                );
            }
        }
    }
}
