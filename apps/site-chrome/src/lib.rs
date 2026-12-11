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

/// Whether the site switch's menu is open (below 640 px; client-side, no round trip).
#[derive(Target)]
struct SitesOpen;

/// The four sites and the repository, as the menu's rows (the catalogue
/// DropdownMenu's item look). The current site's row is marked.
fn site_rows(site: Site, links: &SiteLinks) -> Vec<ElementBuilder> {
    let row = |label: &str, href: &str, current: bool, leading: Icon| {
        let mut a = el(El::A)
            .attr("href", href)
            .st([
                St::DisplayFlex,
                St::ItemsCenter,
                St::GapSm,
                St::PxMd,
                St::PySm,
                St::TextSm,
                St::NoDecoration,
                St::TransitionColors,
            ])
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
        row(
            "rwire.dev",
            links.website,
            site == Site::Website,
            Icon::Home,
        ),
        row("Docs", links.docs, site == Site::Docs, Icon::FileText),
        row(
            "Components",
            links.design_system,
            site == Site::DesignSystem,
            Icon::Palette,
        ),
        row(
            "Examples",
            links.examples,
            site == Site::Examples,
            Icon::Play,
        ),
        row("GitHub", REPOSITORY, false, Icon::GitHub),
    ]
}

/// Below 640 px the header's links give way to a switch: a pill with the current
/// site's name that opens a menu of the sites. Returns the pill (shown below 640 px
/// only) and the menu with its backdrop, which a click on either closes.
fn site_switch(site: Site, name: &str, links: &SiteLinks) -> (ElementBuilder, [ElementBuilder; 2]) {
    let pill = el(El::Button)
        .attr("type", "button")
        .at_str(At::AriaLabel, &format!("{name}, switch site"))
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
        .sm([St::DisplayNone])
        .hover([St::BgHover])
        .focus_visible([St::RingFocus])
        .toggle::<SitesOpen>(Ev::Click)
        .append([el(El::Span).text(name), icon_sized(Icon::ChevronDown, 14)]);
    let backdrop = el(El::Div)
        .st([St::PositionFixed, St::Inset0, St::Z40, St::DisplayNone])
        .when::<SitesOpen>(St::DisplayBlock)
        .toggle::<SitesOpen>(Ev::Click);
    let menu = el(El::Nav)
        .at_str(At::AriaLabel, "rwire sites")
        .st([
            St::PositionFixed,
            St::TopHeader,
            St::LeftSm,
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
        .when::<SitesOpen>(St::DisplayFlex)
        .append(site_rows(site, links));
    (pill, [backdrop, menu])
}

/// The shared header: `[leading] rwire · Site │ Docs Components Examples GitHub │ [extras] toggle`.
///
/// Below 640 px the links give way to the site switch: `[leading] rwire (Site ▾) │ [extras] toggle`.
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
    let (pill, menu) = site_switch(site, label.unwrap_or("Home"), links);
    left.push(pill);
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
        .st([St::DisplayNone, St::ItemsCenter, St::GapXs])
        .sm([St::DisplayFlex, St::GapSm])
        .append([
            nav_link("Docs", links.docs, site == Site::Docs),
            nav_link(
                "Components",
                links.design_system,
                site == Site::DesignSystem,
            ),
            nav_link("Examples", links.examples, site == Site::Examples),
            el(El::A)
                .attr("href", REPOSITORY)
                .at_str(At::AriaLabel, "GitHub")
                .st([St::TextMuted, St::DisplayFlex, St::ItemsCenter])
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
        .append(menu)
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

    /// The `href` of every tag marked `aria-current`.
    fn current_hrefs(html: &str) -> Vec<&str> {
        html.split('<')
            .filter(|tag| tag.contains("aria-current=\"page\""))
            .map(|tag| {
                tag.split("href=\"")
                    .nth(1)
                    .unwrap()
                    .split('"')
                    .next()
                    .unwrap()
            })
            .collect()
    }

    #[test]
    fn only_the_current_sites_links_are_marked_current() {
        // The desktop link and the switch's menu row.
        for (site, current) in [
            (Site::Docs, "https://d.test/"),
            (Site::DesignSystem, "https://c.test/"),
            (Site::Examples, "https://e.test/"),
        ] {
            assert_eq!(current_hrefs(&html_of(site)), [current, current]);
        }
        // rwire.dev has no desktop link of its own (the wordmark is it).
        assert_eq!(current_hrefs(&html_of(Site::Website)), ["https://w.test/"]);
    }

    #[test]
    fn the_site_switch_names_the_current_site() {
        for (site, name) in [
            (Site::Website, "Home"),
            (Site::Docs, "Docs"),
            (Site::DesignSystem, "Design System"),
            (Site::Examples, "Examples"),
        ] {
            let html = html_of(site);
            let label = format!("aria-label=\"{name}, switch site\"");
            let pill = html
                .split("<button")
                .find(|tag| tag.contains(&label))
                .unwrap_or_else(|| panic!("no switch named {name}: {html}"));
            assert!(pill.contains(&format!("<span>{name}</span>")), "{pill}");
        }
    }

    #[test]
    fn the_site_switch_menu_lists_the_four_sites_and_github() {
        let html = html_of(Site::Docs);
        let menu = html
            .rsplit("<nav")
            .next()
            .expect("the switch's menu, last in the header");
        let hrefs: Vec<&str> = menu
            .split("href=\"")
            .skip(1)
            .map(|rest| rest.split('"').next().unwrap())
            .collect();
        assert_eq!(
            hrefs,
            [
                "https://w.test/",
                "https://d.test/",
                "https://c.test/",
                "https://e.test/",
                REPOSITORY
            ]
        );
        for label in ["rwire.dev", "Docs", "Components", "Examples", "GitHub"] {
            assert!(
                menu.contains(&format!("<span>{label}</span>")),
                "{label}: {menu}"
            );
        }
        assert_eq!(current_hrefs(menu), ["https://d.test/"]);
    }

    /// The switch opens and closes in the browser: one `Target`, closed at first,
    /// toggled by a click on the pill or on the backdrop, showing the backdrop and
    /// the menu while open.
    #[test]
    fn the_site_switch_toggles_client_side() {
        use rwire::builder::BuildContext;
        use rwire::protocol::opcodes::{BIND_TARGET, BIND_TOGGLE, INIT_TARGET};

        let root = header(Site::Docs, &LINKS, None, vec![], el(El::Button));
        let mut ctx = BuildContext::new();
        ctx.collect_symbols(&root, &());
        ctx.emit(&root, &());
        let bytes = ctx.finish().to_vec();
        let varint = |n: u16| -> Vec<u8> {
            if n < 0x80 {
                vec![n as u8]
            } else {
                vec![(n as u8 & 0x7f) | 0x80, (n >> 7) as u8]
            }
        };
        // `[op, ref, rest…]` with a one-byte element ref (the header has fewer than 128).
        let count = |op: u8, rest: &[u8]| {
            bytes
                .windows(2 + rest.len())
                .filter(|w| w[0] == op && w[1] < 0x80 && &w[2..] == rest)
                .count()
        };

        let inits = bytes
            .windows(3)
            .filter(|w| *w == [INIT_TARGET, 0, 0])
            .count();
        assert_eq!(inits, 1, "one Target, closed: {bytes:02x?}");
        let click = Ev::Click as u8;
        assert_eq!(count(BIND_TOGGLE, &[click, 0]), 2, "pill + backdrop");
        for shown in [St::DisplayBlock, St::DisplayFlex] {
            let mut rest = vec![0];
            rest.extend(varint(shown as u16));
            rest.push(0);
            assert_eq!(count(BIND_TARGET, &rest), 1, "{shown:?} while open");
        }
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
