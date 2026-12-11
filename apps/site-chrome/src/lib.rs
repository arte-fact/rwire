//! The header and footer the four rwire sites share (rwire.dev, docs, design,
//! examples): the same wordmark, the same links in the same order, the same footer.
//! Each site passes its own URLs and what only it has (the docs' search, a menu
//! button, the mode toggle).

use rwire::icons::{icon, icon_sized, Icon};
use rwire::{el, At, El, ElementBuilder, Ev, St, Target};
use rwire_components::{Footer, FooterColumn, Gap, Stack, StackAlign};

/// The repository, linked from every header and footer.
pub const REPOSITORY: &str = "https://github.com/arte-fact/rwire";

/// Which site a page belongs to: its header marks that link as current.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Website,
    Docs,
    DesignSystem,
    Examples,
}

/// Where the four sites live (each app reads them from its environment).
pub struct SiteLinks<'a> {
    pub website: &'a str,
    pub docs: &'a str,
    pub design_system: &'a str,
    pub examples: &'a str,
}

/// The wordmark, linking to rwire.dev.
fn wordmark(href: &str) -> ElementBuilder {
    el(El::A)
        .attr("href", href)
        .attr(
            "style",
            "font-family:'Quicksand',sans-serif;font-weight:300;letter-spacing:0.02em",
        )
        .st([St::TextLg, St::TextDefault, St::NoDecoration])
        .focus_visible([St::RingFocus])
        .text("rwire")
}

fn nav_link(label: &str, href: &str, current: bool) -> ElementBuilder {
    let mut a = el(El::A)
        .attr("href", href)
        .st([St::TextSm, St::NoDecoration, St::RoundedSm])
        .sm([St::PxXs])
        .focus_visible([St::RingFocus]);
    if current {
        a = a
            .st([St::TextDefault, St::FontMedium])
            .attr("aria-current", "page");
    } else {
        a = a.st([St::TextMuted]).hover([St::TextDefault]);
    }
    a.text(label)
}

/// Whether the cross-site menu is open below 640 px (client-side, no round trip).
#[derive(Target)]
struct SitesOpen;

/// PROTOTYPE: which mobile variant to render (`SITE_CHROME_VARIANT` = a, b or c).
pub fn variant() -> char {
    std::env::var("SITE_CHROME_VARIANT")
        .ok()
        .and_then(|v| v.chars().next())
        .unwrap_or('0')
}

/// The four destinations, as menu rows (the catalogue DropdownMenu's item look).
fn site_rows(site: Site, links: &SiteLinks, large: bool) -> Vec<ElementBuilder> {
    let row = |label: &str, href: &str, current: bool, leading: Icon| {
        let mut a = el(El::A)
            .attr("href", href)
            .st([
                St::DisplayFlex,
                St::ItemsCenter,
                St::GapSm,
                St::PxMd,
                St::NoDecoration,
                St::TransitionColors,
            ])
            .st(if large { [St::PySm, St::TextBase] } else { [St::PySm, St::TextSm] })
            .hover([St::BgHover])
            .focus_visible([St::RingFocus]);
        if current {
            a = a
                .st([St::BgAccentSubtle, St::TextAccent12, St::FontMedium])
                .attr("aria-current", "page");
        } else {
            a = a.st([St::TextDefault]);
        }
        a.append([icon_sized(leading, 16), el(El::Span).text(label)])
    };
    vec![
        row("rwire.dev", links.website, site == Site::Website, Icon::Home),
        row("Docs", links.docs, site == Site::Docs, Icon::FileText),
        row("Components", links.design_system, site == Site::DesignSystem, Icon::Palette),
        row("Examples", links.examples, site == Site::Examples, Icon::Play),
        row("GitHub", REPOSITORY, false, Icon::GitHub),
    ]
}

/// The floating menu (variants a and c): the DropdownMenu panel look, under the
/// header, at the left or right edge; a transparent backdrop closes it.
fn sites_dropdown(site: Site, links: &SiteLinks, right: bool) -> Vec<ElementBuilder> {
    let backdrop = el(El::Div)
        .st([St::PositionFixed, St::Inset0, St::Z40, St::DisplayNone])
        .when::<SitesOpen>(St::DisplayBlock)
        .toggle::<SitesOpen>(Ev::Click);
    let panel = el(El::Nav)
        .at_str(At::AriaLabel, "rwire sites")
        .st([
            St::PositionFixed,
            St::TopHeader,
            St::BgApp,
            St::BorderSubtle,
            St::RoundedMd,
            St::ShadowLg,
            St::PyXs,
            St::Z50,
            St::W220px,
            St::DisplayNone,
            St::FlexCol,
            St::OverflowHidden,
        ])
        .st([if right { St::RightSm } else { St::LeftSm }])
        .when::<SitesOpen>(St::DisplayFlex)
        .append(site_rows(site, links, false));
    vec![backdrop, panel]
}

/// The full-width sheet under the header (variant b, sites without a drawer).
fn sites_sheet(site: Site, links: &SiteLinks) -> Vec<ElementBuilder> {
    let backdrop = el(El::Div)
        .st([St::PositionFixed, St::Inset0, St::Z40, St::DisplayNone])
        .when::<SitesOpen>(St::DisplayBlock)
        .toggle::<SitesOpen>(Ev::Click);
    let panel = el(El::Nav)
        .at_str(At::AriaLabel, "rwire sites")
        .st([
            St::PositionFixed,
            St::TopHeader,
            St::Left0,
            St::Right0,
            St::BgApp,
            St::BorderBDefault,
            St::ShadowLg,
            St::PySm,
            St::Z50,
            St::DisplayNone,
            St::FlexCol,
        ])
        .when::<SitesOpen>(St::DisplayFlex)
        .append(site_rows(site, links, true));
    vec![backdrop, panel]
}

/// The cross-site links as a drawer section (variant b, sites with a drawer).
pub fn sites_section(site: Site, links: &SiteLinks) -> ElementBuilder {
    el(El::Nav)
        .at_str(At::AriaLabel, "rwire sites")
        .st([
            St::DisplayFlex,
            St::FlexCol,
            St::BorderBSubtle,
            St::PbSm,
            St::MbSm,
        ])
        .append(site_rows(site, links, false))
}

fn mobile_only(el_: ElementBuilder) -> ElementBuilder {
    el(El::Div)
        .st([St::DisplayFlex, St::ItemsCenter])
        .sm([St::DisplayNone])
        .append([el_])
}

/// The shared header: `[leading] rwire · Site │ Docs Components Examples GitHub │ [extras] toggle`.
pub fn header(
    site: Site,
    links: &SiteLinks,
    leading: Option<ElementBuilder>,
    extras: Vec<ElementBuilder>,
    toggle: ElementBuilder,
) -> ElementBuilder {
    let label = match site {
        Site::Website => None,
        Site::Docs => Some("Docs"),
        Site::DesignSystem => Some("Design System"),
        Site::Examples => Some("Examples"),
    };
    let v = variant();
    let mut left: Vec<ElementBuilder> = leading.into_iter().collect();
    // Variant b: a menu button on the sites that have no drawer of their own.
    let mut overlays: Vec<ElementBuilder> = Vec::new();
    if v == 'b' && left.is_empty() {
        left.push(mobile_only(
            el(El::Button)
                .attr("type", "button")
                .at_str(At::AriaLabel, "Menu")
                .st([
                    St::DisplayFlex,
                    St::ItemsCenter,
                    St::BgTransparent,
                    St::BorderNone,
                    St::TextMuted,
                    St::CursorPointer,
                    St::RoundedSm,
                ])
                .hover([St::TextDefault])
                .focus_visible([St::RingFocus])
                .toggle::<SitesOpen>(Ev::Click)
                .append([icon(Icon::Menu)]),
        ));
        overlays.extend(sites_sheet(site, links));
    }
    left.push(wordmark(links.website));
    if v == 'c' {
        // The current site's name, as the switch that opens the menu.
        left.push(mobile_only(
            el(El::Button)
                .attr("type", "button")
                .st([
                    St::DisplayInlineFlex,
                    St::ItemsCenter,
                    St::GapXs,
                    St::BgSubtle,
                    St::BorderSubtle,
                    St::RoundedFull,
                    St::PxSm,
                    St::PyXs,
                    St::TextSm,
                    St::TextDefault,
                    St::FontMedium,
                    St::CursorPointer,
                ])
                .hover([St::BgHover])
                .focus_visible([St::RingFocus])
                .toggle::<SitesOpen>(Ev::Click)
                .append([
                    el(El::Span).text(label.unwrap_or("Home")),
                    icon_sized(Icon::ChevronDown, 14),
                ]),
        ));
        overlays.extend(sites_dropdown(site, links, false));
    }
    if let Some(label) = label {
        left.push(
            el(El::Span)
                .st([St::TextSm, St::TextMuted, St::DisplayNone])
                .sm([St::DisplayInline])
                .text(label),
        );
    }
    let nav = el(El::Nav).attr("aria-label", "rwire sites");
    let nav = if v == '0' {
        nav.st([St::DisplayFlex, St::ItemsCenter, St::GapXs])
            .sm([St::GapSm])
    } else {
        nav.st([St::DisplayNone, St::ItemsCenter, St::GapXs])
            .sm([St::DisplayFlex, St::GapSm])
    };
    let nav = nav
        .append([
            nav_link("Docs", links.docs, site == Site::Docs),
            nav_link(
                "Components",
                links.design_system,
                site == Site::DesignSystem,
            ),
            nav_link("Examples", links.examples, site == Site::Examples),
            // Below 640 px the footer keeps the GitHub link, and the toggle keeps its room.
            el(El::A)
                .attr("href", REPOSITORY)
                .at_str(At::AriaLabel, "GitHub")
                .st([St::TextMuted, St::DisplayNone, St::ItemsCenter])
                .sm([St::DisplayFlex])
                .hover([St::TextDefault])
                .focus_visible([St::RingFocus])
                .append([icon(Icon::GitHub)]),
        ]);
    let mut right = vec![nav];
    if v == 'a' {
        right.push(mobile_only(
            el(El::Button)
                .attr("type", "button")
                .st([
                    St::DisplayInlineFlex,
                    St::ItemsCenter,
                    St::GapXs,
                    St::BgTransparent,
                    St::BorderNone,
                    St::RoundedSm,
                    St::PxXs,
                    St::TextSm,
                    St::TextMuted,
                    St::CursorPointer,
                ])
                .hover([St::TextDefault])
                .focus_visible([St::RingFocus])
                .toggle::<SitesOpen>(Ev::Click)
                .append([el(El::Span).text("Sites"), icon_sized(Icon::ChevronDown, 14)]),
        ));
        overlays.extend(sites_dropdown(site, links, true));
    }
    right.extend(extras);
    right.push(toggle);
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
            St::GapSm,
            St::PxMd,
            St::HHeader,
        ])
        .append([
            Stack::row()
                .gap(Gap::Sm)
                .align(StackAlign::Center)
                .children(left)
                .build(),
            Stack::row()
                .gap(Gap::Sm)
                .align(StackAlign::Center)
                .children(right)
                .build(),
        ])
        .append(overlays)
}

/// The shared page title of a site's home: the wordmark face, a lead line.
pub fn hero(title: &str, lead: &str) -> ElementBuilder {
    el(El::Div)
        .st([
            St::TextCenter,
            St::MxAuto,
            St::MaxW48rem,
            St::PxSm,
            St::PtXl,
            St::PbLg,
        ])
        .append([
            el(El::H1)
                .attr(
                    "style",
                    "font-family:'Quicksand',sans-serif;font-weight:300;letter-spacing:0.02em",
                )
                .st([St::Text3xl, St::LeadingTight, St::TextHigh, St::MbSm])
                .md([St::Text4xl])
                .text(title),
            el(El::P)
                .st([St::TextBase, St::TextMuted, St::LeadingRelaxed])
                .md([St::TextLg])
                .text(lead),
        ])
}

/// The shared footer.
pub fn footer(links: &SiteLinks) -> ElementBuilder {
    let docs = links.docs.trim_end_matches('/');
    Footer::new()
        .logo(wordmark(links.website))
        .tagline("Server-side UI framework with a binary protocol.")
        .column(
            FooterColumn::new("Documentation")
                .external_link(
                    "Getting Started",
                    &format!("{docs}/docs/01-getting-started/install"),
                )
                .external_link(
                    "Core Concepts",
                    &format!("{docs}/docs/02-core-concepts/state"),
                )
                .external_link("Components", &format!("{docs}/docs/03-components/overview")),
        )
        .column(
            FooterColumn::new("Ecosystem")
                .external_link("Website", links.website)
                .external_link("Docs", links.docs)
                .external_link("Components", links.design_system)
                .external_link("Examples", links.examples),
        )
        .column(FooterColumn::new("Community").external_link("GitHub", REPOSITORY))
        .copyright("\u{00a9} 2026 rwire contributors. MIT or Apache-2.0.")
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINKS: SiteLinks<'static> = SiteLinks {
        website: "https://w.test/",
        docs: "https://d.test/",
        design_system: "https://c.test/",
        examples: "https://e.test/",
    };

    fn html_of(site: Site) -> String {
        header(site, &LINKS, None, vec![], el(El::Button)).to_static_html()
    }

    #[test]
    fn only_the_current_sites_link_is_marked_current() {
        for (site, current) in [
            (Site::Docs, "https://d.test/"),
            (Site::DesignSystem, "https://c.test/"),
            (Site::Examples, "https://e.test/"),
        ] {
            let html = html_of(site);
            assert_eq!(html.matches("aria-current=\"page\"").count(), 1, "{html}");
            let tag = html
                .split('<')
                .find(|tag| tag.contains("aria-current"))
                .unwrap();
            assert!(tag.contains(&format!("href=\"{current}\"")), "{tag}");
        }
        assert!(!html_of(Site::Website).contains("aria-current"));
    }

    #[test]
    fn the_header_links_the_repository_with_a_label() {
        let html = html_of(Site::Website);
        let tag = html
            .split('<')
            .find(|tag| tag.contains(REPOSITORY))
            .expect("a GitHub link");
        assert!(tag.contains("aria-label=\"GitHub\""), "{tag}");
        assert_eq!(REPOSITORY, "https://github.com/arte-fact/rwire");
    }

    #[test]
    fn the_footer_has_three_columns_and_the_licence() {
        let html = footer(&LINKS).to_static_html();
        for heading in ["Documentation", "Ecosystem", "Community"] {
            assert!(html.contains(heading), "{heading}: {html}");
        }
        assert!(
            html.contains("https://d.test/docs/01-getting-started/install"),
            "{html}"
        );
        assert!(html.contains(REPOSITORY), "{html}");
        assert!(html.contains("MIT or Apache-2.0"), "{html}");
    }
}
