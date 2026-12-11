//! The header and footer the four rwire sites share (rwire.dev, docs, design,
//! examples): the same wordmark, the same links in the same order, the same footer.
//! Each site passes its own URLs and what only it has (the docs' search, a menu
//! button, the mode toggle).

use rwire::icons::{icon, icon_sized, Icon};
use rwire::{
    el, handler, At, Av, CapsuleConfig, El, ElementBuilder, Ev, Fonts, RendererDeps, St, State,
};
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

impl Site {
    /// The site's name, the same in the site switch's pill and in its menu.
    pub fn name(self) -> &'static str {
        match self {
            Site::Website => "Home",
            Site::Docs => "Docs",
            Site::DesignSystem => "Design System",
            Site::Examples => "Examples",
        }
    }
}

/// Where the four sites live (each app reads them from its environment).
pub struct SiteLinks<'a> {
    pub website: &'a str,
    pub docs: &'a str,
    pub design_system: &'a str,
    pub examples: &'a str,
}

/// Where the sites serve the wordmark's face (Quicksand, latin, weights 300 to 700;
/// SIL Open Font License, `assets/OFL-quicksand.txt`). Self-hosted: a page view makes
/// no request to another domain.
pub const WORDMARK_FONT_PATH: &str = "/fonts/quicksand-latin.woff2";

/// The wordmark's face, served at [`WORDMARK_FONT_PATH`].
pub const WORDMARK_FONT: &[u8] = include_bytes!("../assets/quicksand-latin.woff2");

/// The sites' font stacks: the wordmark's face is the theme's display face
/// (`--Qfd`, read by `St::FontDisplay`).
pub fn fonts() -> Fonts {
    Fonts::new().display("Quicksand, sans-serif")
}

/// The capsule's `@font-face` for the wordmark's face.
pub fn wordmark_font_face(capsule: CapsuleConfig) -> CapsuleConfig {
    capsule.font_face("Quicksand", 300..=700, WORDMARK_FONT_PATH)
}

/// The wordmark, linking to rwire.dev.
fn wordmark(href: &str) -> ElementBuilder {
    el(El::A)
        .attr("href", href)
        .st([St::FontDisplay, St::FontLight, St::TrackingWide])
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

/// The id of the switch's menu, which the pill controls.
const MENU_ID: &str = "site-switch-menu";

/// Whether this connection's site switch menu is open. The switch is hidden
/// from 640 px up, its menu with it, so a resize never leaves it shown.
#[derive(State, Default)]
#[storage(memory)]
struct SiteSwitch {
    open: bool,
}

#[handler]
fn toggle_site_switch(switch: &mut SiteSwitch) {
    switch.open = !switch.open;
}

/// The four sites and the repository, as the menu's items (the catalogue
/// DropdownMenu's item look). The current site's item is marked.
fn site_items(site: Site, links: &SiteLinks) -> Vec<ElementBuilder> {
    let item = |label: &str, href: &str, current: bool, leading: Icon| {
        let mut a = el(El::A)
            .attr("href", href)
            .at(At::Role, Av::RoleMenuItem)
            .st([
                St::DisplayFlex,
                St::ItemsCenter,
                St::GapSm,
                St::PxMd,
                St::PySp3,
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
    let sites = [
        (Site::Website, links.website, Icon::Home),
        (Site::Docs, links.docs, Icon::FileText),
        (Site::DesignSystem, links.design_system, Icon::Palette),
        (Site::Examples, links.examples, Icon::Play),
    ];
    let mut items: Vec<ElementBuilder> = sites
        .into_iter()
        .map(|(each, href, leading)| item(each.name(), href, each == site, leading))
        .collect();
    items.push(item("GitHub", REPOSITORY, false, Icon::GitHub));
    items
}

/// The site switch as it renders, closed or open: a pill with the current
/// site's name and the menu of the sites, shown over a backdrop while open. The
/// keyboard is the DropdownMenu's: the a11y extension focuses the first item,
/// Up/Down move, Escape clicks the backdrop, and the focus goes back to the pill.
fn site_switch_view(site: Site, links: &SiteLinks, open: bool) -> ElementBuilder {
    let name = site.name();
    let pill = el(El::Button)
        .at(At::Type, Av::Button)
        .at_str(At::AriaLabel, &format!("{name}, switch site"))
        .at_str(At::AriaHaspopup, "menu")
        .at(At::AriaExpanded, if open { Av::True } else { Av::False })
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
        .on(Ev::Click, toggle_site_switch_spec())
        .append([el(El::Span).text(name), icon_sized(Icon::ChevronDown, 14)]);
    let pill = pill.at_str(At::AriaControls, MENU_ID);
    let mut menu = el(El::Div)
        .id(MENU_ID)
        .at(At::Role, Av::RoleMenu)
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
            St::FlexCol,
            St::OverflowHidden,
        ])
        .append(site_items(site, links));
    let mut switch = el(El::Div)
        .st([St::DisplayFlex, St::ItemsCenter])
        .sm([St::DisplayNone])
        .ext("a11y")
        .append([pill]);
    if open {
        // Escape clicks the backdrop only while it is there: closed, Escape
        // stays the page's (the docs' search has its own).
        let backdrop = el(El::Div)
            .st([St::PositionFixed, St::Inset0, St::Z40])
            .on(Ev::Click, toggle_site_switch_spec())
            .data("kbd", "escape");
        menu = menu.st([St::DisplayFlex]).data("focus-first", "");
        switch = switch.append([backdrop]);
    } else {
        menu = menu
            .st([St::DisplayNone])
            .bool_attr(At::Inert)
            .at(At::AriaHidden, Av::True);
    }
    switch.append([menu])
}

/// Below 640 px the header's links give way to the site switch, a region of
/// its own: opening it re-renders only the switch.
fn site_switch(site: Site, links: &SiteLinks) -> ElementBuilder {
    let hrefs = [
        links.website,
        links.docs,
        links.design_system,
        links.examples,
    ]
    .map(String::from);
    ElementBuilder::synced_with_storage::<SiteSwitch, _>(
        move |switch| {
            let links = SiteLinks {
                website: &hrefs[0],
                docs: &hrefs[1],
                design_system: &hrefs[2],
                examples: &hrefs[3],
            };
            site_switch_view(site, &links, switch.open)
        },
        RendererDeps::always(),
    )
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
    let mut left: Vec<ElementBuilder> = leading.into_iter().collect();
    left.push(wordmark(links.website));
    left.push(site_switch(site, links));
    // rwire.dev is the wordmark itself; the other sites name themselves after it.
    if site != Site::Website {
        let label = site.name();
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
                .st([St::FontDisplay, St::FontLight, St::TrackingWide])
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

    fn switch_of(site: Site, open: bool) -> String {
        site_switch_view(site, &LINKS, open).to_static_html()
    }

    #[test]
    fn only_the_current_sites_link_is_marked_current() {
        for (site, current) in [
            (Site::Docs, "https://d.test/"),
            (Site::DesignSystem, "https://c.test/"),
            (Site::Examples, "https://e.test/"),
        ] {
            // The desktop link and the switch menu's item.
            assert_eq!(current_hrefs(&html_of(site)), [current, current]);
        }
        // rwire.dev has no desktop link of its own (the wordmark is it).
        assert_eq!(current_hrefs(&html_of(Site::Website)), ["https://w.test/"]);
    }

    #[test]
    fn the_header_holds_the_site_switch_closed() {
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
            assert!(pill.contains("aria-expanded=\"false\""), "{pill}");
            assert!(pill.contains(&format!("<span>{name}</span>")), "{pill}");
            assert!(
                pill.contains("aria-controls=\"site-switch-menu\""),
                "{pill}"
            );
        }
    }

    #[test]
    fn the_pill_opens_and_closes_the_menu() {
        let mut switch = SiteSwitch::default();
        toggle_site_switch(&mut switch);
        assert!(switch.open);
        toggle_site_switch(&mut switch);
        assert!(!switch.open);
    }

    #[test]
    fn the_open_menu_lists_the_four_sites_and_github() {
        let html = switch_of(Site::Docs, true);
        assert!(html.contains("aria-expanded=\"true\""), "{html}");
        let menu = html.split("role=\"menu\"").nth(1).expect("the menu");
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
        assert_eq!(menu.matches("role=\"menuitem\"").count(), 5, "{menu}");
        for label in ["Home", "Docs", "Design System", "Examples", "GitHub"] {
            assert!(
                menu.contains(&format!("<span>{label}</span>")),
                "{label}: {menu}"
            );
        }
        assert_eq!(current_hrefs(menu), ["https://d.test/"]);
    }

    /// The keyboard hooks the a11y extension and the core runtime read: the
    /// first item takes the focus, Escape clicks the backdrop (which closes).
    #[test]
    fn the_open_menu_takes_the_keyboard_and_escape_closes_it() {
        let html = switch_of(Site::Docs, true);
        let menu = html
            .split('<')
            .find(|tag| tag.contains("role=\"menu\""))
            .unwrap();
        assert!(menu.contains("data-focus-first"), "{menu}");
        let backdrop = html
            .split('<')
            .find(|tag| tag.contains("data-kbd=\"escape\""))
            .expect("a backdrop Escape clicks");
        assert!(backdrop.starts_with("div"), "{backdrop}");
        // Closed, nothing takes Escape (it stays the page's), and the menu is
        // out of reach: hidden, inert, no focus target.
        let closed = switch_of(Site::Docs, false);
        assert!(!closed.contains("data-kbd"), "{closed}");
        assert!(!closed.contains("data-focus-first"), "{closed}");
        let menu = closed
            .split('<')
            .find(|tag| tag.contains("id=\"site-switch-menu\""))
            .expect("the menu, rendered closed");
        assert!(menu.contains(" inert"), "{menu}");
        assert!(menu.contains("aria-hidden=\"true\""), "{menu}");
    }

    #[test]
    fn the_header_links_the_repository_with_a_label() {
        // The desktop icon link has no text: its label names it.
        let html = html_of(Site::Website);
        let nav = html.split("<nav").nth(1).expect("the desktop links");
        let tag = nav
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
