//! The header and footer the four rwire sites share (rwire.dev, docs, design,
//! examples): the same wordmark, the same links in the same order, the same footer.
//! Each site passes its own URLs and what only it has (the docs' search, a menu
//! button, the mode toggle).

use rwire::icons::{icon, Icon};
use rwire::{el, At, El, ElementBuilder, St};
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
    let mut left: Vec<ElementBuilder> = leading.into_iter().collect();
    left.push(wordmark(links.website));
    if let Some(label) = label {
        left.push(
            el(El::Span)
                .st([St::TextSm, St::TextMuted, St::DisplayNone])
                .sm([St::DisplayInline])
                .text(label),
        );
    }
    let nav = el(El::Nav)
        .attr("aria-label", "rwire sites")
        .st([St::DisplayFlex, St::ItemsCenter, St::GapXs])
        .sm([St::GapSm])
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
