//! WCAG contrast of the text tokens on the "subtle" backgrounds they are set
//! on, for every built-in palette and style, in light and dark mode, as the
//! theme CSS actually resolves them (style overrides included).
//!
//! The pairs are named by their `St` tokens; the CSS variable each one reads
//! is taken from the token itself, so the test follows the tokens.

use std::collections::HashMap;

use rwire::theme::{
    contrast_ratio, generate_theme_css, Theme, ThemeStyle, MIN_TEXT_CONTRAST, MIN_UI_CONTRAST,
};
use rwire::tokens::palette::css_color_to_hex;
use rwire::{ColorPalette, ColorScale, St};
use rwire_themes::{palettes, styles};

/// (text token, background token).
const PAIRS: &[(St, St)] = &[
    // A status color as text on its own subtle ground (the Nord report).
    (St::TextWarning, St::BgWarningSubtle),
    (St::TextSuccess, St::BgSuccessSubtle),
    (St::TextError, St::BgErrorSubtle),
    // The dedicated on-subtle texts.
    (St::TextOnWarningSubtle, St::BgWarningSubtle),
    (St::TextOnSuccessSubtle, St::BgSuccessSubtle),
    (St::TextOnErrorSubtle, St::BgErrorSubtle),
    (St::TextOnInfoSubtle, St::BgInfoSubtle),
    (St::TextOnDestructiveSubtle, St::BgDestructiveSubtle),
    (St::TextOnPrimarySubtle, St::BgPrimarySubtle),
    // The text on the solid primary fill (buttons, the skip link) and on its hover.
    (St::TextOnPrimary, St::BgPrimary),
    (St::TextOnPrimary, St::BgPrimaryHover),
    // The current page of Pagination, the composer's send button.
    (St::TextOnAccent, St::BgAccent),
    (St::TextOnAccent, St::BgAccentHover),
    // The text on the solid destructive fill and on its hover.
    (St::TextOnDestructive, St::BgDestructive),
    (St::TextOnDestructive, St::BgDestructiveHover),
    // Links on the grounds they sit on.
    (St::TextLink, St::BgApp),
    (St::TextLink, St::BgSubtle),
    (St::TextLink, St::BgSurface),
    // Ordinary text on the accent-subtle ground (a selected row).
    // The accent text on it: the active entry of a sidebar or a tree (TreeView).
    (St::TextAccent12, St::BgAccentSubtle),
    (St::TextDefault, St::BgAccentSubtle),
    (St::TextHigh, St::BgAccentSubtle),
    // The muted text (secondary text, help, breadcrumbs) on the plain grounds.
    (St::TextMuted, St::BgApp),
    (St::TextMuted, St::BgSubtle),
    (St::TextMuted, St::BgSurface),
    (St::TextMuted, St::BgSurfaceRaised),
    // Ordinary text on the plain subtle ground.
    (St::TextDefault, St::BgSubtle),
    (St::TextHigh, St::BgSubtle),
    // A status color as text on the plain grounds it also lands on: the subtle
    // ground, a surface and a raised surface (a card), as each style sets them.
    (St::TextWarning, St::BgSubtle),
    (St::TextSuccess, St::BgSubtle),
    (St::TextError, St::BgSubtle),
    (St::TextWarning, St::BgSurface),
    (St::TextSuccess, St::BgSurface),
    (St::TextError, St::BgSurface),
    (St::TextWarning, St::BgSurfaceRaised),
    (St::TextSuccess, St::BgSurfaceRaised),
    (St::TextError, St::BgSurfaceRaised),
    // Text on the canvas (the sunken reading ground, `--Qw`).
    (St::TextDefault, St::BgCanvas),
    (St::TextHigh, St::BgCanvas),
    // The faint ink, the neutral tone and the categorical tones (`Tone`): their ink on
    // their own ground and on the plain grounds, and the text on their solid fill.
    (St::TextFaint, St::BgApp),
    (St::TextFaint, St::BgSubtle),
    (St::TextFaint, St::BgSurface),
    (St::TextFaint, St::BgSurfaceRaised),
    (St::TextNeutral, St::BgNeutralSubtle),
    (St::TextNeutral, St::BgApp),
    (St::TextNeutral, St::BgSurface),
    (St::TextNeutral, St::BgSurfaceRaised),
    (St::TextCat1, St::BgCat1Subtle),
    (St::TextCat1, St::BgApp),
    (St::TextCat1, St::BgSubtle),
    (St::TextCat1, St::BgSurface),
    (St::TextCat1, St::BgSurfaceRaised),
    (St::TextOnCat1, St::BgCat1),
    (St::TextCat2, St::BgCat2Subtle),
    (St::TextCat2, St::BgApp),
    (St::TextCat2, St::BgSubtle),
    (St::TextCat2, St::BgSurface),
    (St::TextCat2, St::BgSurfaceRaised),
    (St::TextOnCat2, St::BgCat2),
    (St::TextCat3, St::BgCat3Subtle),
    (St::TextCat3, St::BgApp),
    (St::TextCat3, St::BgSubtle),
    (St::TextCat3, St::BgSurface),
    (St::TextCat3, St::BgSurfaceRaised),
    (St::TextOnCat3, St::BgCat3),
    (St::TextCat4, St::BgCat4Subtle),
    (St::TextCat4, St::BgApp),
    (St::TextCat4, St::BgSubtle),
    (St::TextCat4, St::BgSurface),
    (St::TextCat4, St::BgSurfaceRaised),
    (St::TextOnCat4, St::BgCat4),
    (St::TextCat5, St::BgCat5Subtle),
    (St::TextCat5, St::BgApp),
    (St::TextCat5, St::BgSubtle),
    (St::TextCat5, St::BgSurface),
    (St::TextCat5, St::BgSurfaceRaised),
    (St::TextOnCat5, St::BgCat5),
    (St::TextCat6, St::BgCat6Subtle),
    (St::TextCat6, St::BgApp),
    (St::TextCat6, St::BgSubtle),
    (St::TextCat6, St::BgSurface),
    (St::TextCat6, St::BgSurfaceRaised),
    (St::TextOnCat6, St::BgCat6),
];

fn palettes() -> Vec<(&'static str, Option<ColorPalette>)> {
    vec![
        ("default", None),
        ("nord", Some(palettes::nord())),
        // The default palette with a seeded accent (what `Theme::accent` gives),
        // not a built-in: an app that only picks its brand colour.
        (
            "default+accent",
            Some(ColorPalette::default().with_accent(ColorScale::from_color("#5e81ac"))),
        ),
        ("catppuccin", Some(palettes::catppuccin())),
        ("dracula", Some(palettes::dracula())),
        ("solarized", Some(palettes::solarized())),
        ("gruvbox", Some(palettes::gruvbox())),
        ("tokyo_night", Some(palettes::tokyo_night())),
        ("rose_pine", Some(palettes::rose_pine())),
        ("one_dark", Some(palettes::one_dark())),
        ("indigo", Some(palettes::indigo())),
        ("cloth", Some(palettes::cloth())),
    ]
}

fn styles() -> Vec<(&'static str, ThemeStyle)> {
    vec![
        ("soft", ThemeStyle::soft()),
        ("flat", ThemeStyle::flat()),
        ("solid", styles::solid()),
        ("brutalist", styles::brutalist()),
        ("minimal", styles::minimal()),
        ("glass", styles::glass()),
        ("neon", styles::neon()),
        ("cloth", styles::cloth()),
        ("studio", styles::studio()),
    ]
}

/// The variable a single-declaration color token reads: `color:var(--p3)` → `p3`
/// (the first one, when it has a fallback).
fn var_of(token: St) -> &'static str {
    let css = token.css();
    let v = css
        .split_once("var(--")
        .unwrap_or_else(|| panic!("{token:?} reads no variable: {css}"))
        .1;
    // The first variable named (`var(--Qs,var(--b))` → `Qs`).
    &v[..v.find([',', ')']).unwrap()]
}

/// `--name:value;` pairs of the theme's `:root` block; a later declaration wins.
fn vars(css: &str) -> HashMap<String, String> {
    let root = &css[css.find(":root{").unwrap() + 6..];
    let root = &root[..root.find('}').unwrap()];
    root.split(';')
        .filter_map(|d| d.strip_prefix("--"))
        .filter_map(|d| d.split_once(':'))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// A variable's color as `#rrggbb`, following `var(--x)` indirections.
fn resolve(vars: &HashMap<String, String>, name: &str) -> String {
    let value = vars
        .get(name)
        .unwrap_or_else(|| panic!("--{name} is not defined"))
        .clone();
    resolve_value(vars, &value)
}

/// A declaration's color as `#rrggbb`, following `var(--x)` indirections and a
/// fallback the mode leaves undefined (`var(--n11a,var(--n11))` in dark mode,
/// which declares no `--n11a`).
fn resolve_value(vars: &HashMap<String, String>, value: &str) -> String {
    let mut v = value.to_string();
    for _ in 0..8 {
        let Some(inner) = v.strip_prefix("var(--").and_then(|r| r.strip_suffix(')')) else {
            break;
        };
        let (wanted, fallback) = match inner.split_once(',') {
            Some((wanted, fallback)) => (wanted, Some(fallback)),
            None => (inner, None),
        };
        v = match (vars.get(wanted), fallback) {
            (Some(value), _) => value.clone(),
            (None, Some(fallback)) => fallback.to_string(),
            (None, None) => panic!("--{wanted} is not defined"),
        };
    }
    css_color_to_hex(&v)
}

/// The color a token paints, resolved from what it declares rather than from the
/// variable it names: a token may name a fallback (`color:var(--n11a,var(--n11))`).
fn resolve_token(vars: &HashMap<String, String>, token: St) -> String {
    let css = token.css();
    let value = css.split_once(':').map_or(css, |(_, value)| value);
    resolve_value(vars, value)
}

/// Every (palette, style, mode, pair) below the AA ratio.
fn failures() -> Vec<String> {
    let mut out = Vec::new();
    for (palette_name, palette) in palettes() {
        for (style_name, style) in styles() {
            for dark in [false, true] {
                let mut theme = if dark { Theme::dark() } else { Theme::light() }.style(style);
                if let Some(p) = palette.clone() {
                    theme = theme.palette(p);
                }
                let v = vars(&generate_theme_css(&theme));
                for &(text, ground) in PAIRS {
                    let (t, g) = (resolve(&v, var_of(text)), resolve(&v, var_of(ground)));
                    let r = contrast_ratio(&t, &g);
                    if r < MIN_TEXT_CONTRAST {
                        out.push(format!(
                            "{palette_name}/{style_name}/{}: {text:?} on {ground:?} = {r:.2} ({t} on {g})",
                            if dark { "dark" } else { "light" }
                        ));
                    }
                }
            }
        }
    }
    out
}

#[test]
fn every_subtle_pair_reads_at_aa_in_every_builtin_theme() {
    let f = failures();
    assert!(
        f.is_empty(),
        "{} pairs below 4.5:1:\n{}",
        f.len(),
        f.join("\n")
    );
}

/// E2 criterion: the studio style with the Nord palette (the reference dashboard's theme),
/// in light and dark, reads at AA on every pair, the canvas and the primary
/// button included.
#[test]
fn studio_with_nord_reads_at_aa() {
    for dark in [false, true] {
        let theme = if dark { Theme::dark() } else { Theme::light() }
            .style(styles::studio())
            .palette(palettes::nord());
        let v = vars(&generate_theme_css(&theme));
        // Beyond the shared pairs: the primary button, and the soft ink (`/app`'s
        // `ink-soft`, `TextMuted`) on every ground the dashboard sets text on.
        let pairs = PAIRS.iter().chain(&[
            (St::TextOnPrimary, St::BgPrimary),
            (St::TextMuted, St::BgApp),
            (St::TextMuted, St::BgSubtle),
            (St::TextMuted, St::BgSurface),
            (St::TextMuted, St::BgSurfaceRaised),
            (St::TextMuted, St::BgCanvas),
            (St::TextFaint, St::BgCanvas),
            (St::TextDefault, St::BgSidebar),
            (St::TextMuted, St::BgSidebar),
        ]);
        for &(text, ground) in pairs {
            let (t, g) = (resolve(&v, var_of(text)), resolve(&v, var_of(ground)));
            let r = contrast_ratio(&t, &g);
            assert!(
                r >= MIN_TEXT_CONTRAST,
                "studio/nord/{}: {text:?} on {ground:?} = {r:.2} ({t} on {g})",
                if dark { "dark" } else { "light" }
            );
        }
    }
}

#[test]
fn the_nord_dark_report_is_fixed() {
    let v = vars(&generate_theme_css(
        &Theme::dark().palette(palettes::nord()),
    ));
    let warning = contrast_ratio(&resolve(&v, "p3"), &resolve(&v, "N"));
    let selected = contrast_ratio(&resolve(&v, "k"), &resolve(&v, "n0"));
    assert!(
        warning >= MIN_TEXT_CONTRAST,
        "TextWarning on BgWarningSubtle: {warning:.2}"
    );
    assert!(
        selected >= MIN_TEXT_CONTRAST,
        "TextDefault on BgAccentSubtle: {selected:.2}"
    );
}

#[test]
fn the_ratio_matches_known_wcag_values() {
    assert!((contrast_ratio("#000000", "#ffffff") - 21.0).abs() < 1e-9);
    assert!((contrast_ratio("#777777", "#ffffff") - 4.48).abs() < 0.01);
    assert!((contrast_ratio("#ffffff", "#ffffff") - 1.0).abs() < 1e-9);
}

/// studio + Nord in `mode`: the theme's variables, resolved.
fn studio_nord(dark: bool) -> HashMap<String, String> {
    let theme = if dark { Theme::dark() } else { Theme::light() }
        .style(styles::studio())
        .palette(palettes::nord());
    vars(&generate_theme_css(&theme))
}

/// The worst contrast of `color` over the plain grounds of studio + Nord
/// (app, subtle, surface, raised, canvas, sidebar).
fn worst_on_grounds(v: &HashMap<String, String>, color: &str) -> f64 {
    ["a", "b", "r", "t", "Qw", "Qs"]
        .iter()
        .map(|g| contrast_ratio(color, &resolve(v, g)))
        .fold(f64::INFINITY, f64::min)
}

/// Parity with the previous front (/app), measured by its parity script:
/// with studio + Nord, a token takes /app's exact value whenever it passes
/// (4.5:1 for text, 3:1 for a non-text mark) on every ground it is used on.
#[test]
fn studio_nord_equals_app_where_contrast_allows() {
    // (mode, variable, /app value, what it is)
    let equal: &[(bool, &str, &str, &str)] = &[
        (false, "a", "#d8dee9", "app ground: nord4"),
        (true, "a", "#2e3440", "app ground: nord0"),
        (true, "r", "#3b4252", "surface: nord1"),
        (true, "t", "#434c5e", "raised: nord2"),
        (false, "t", "#eceff4", "raised: nord6"),
        (false, "Qs", "#e5e9f0", "sidebar: nord5"),
        (true, "Qs", "#2e3440", "sidebar: nord0"),
        (true, "h", "#4c566a", "line: nord3"),
        (false, "j", "#4c566a", "ink-soft: nord3"),
        (true, "j", "#d8dee9", "ink-soft: nord4"),
        (true, "v", "#88c0d0", "accent fill: nord8"),
        (true, "w", "#2e3440", "accent ink: nord0"),
        (false, "Y1i", "#3b5a7f", "runtime claude"),
        (false, "Y2i", "#6b4a66", "runtime vibe"),
        (false, "Y3i", "#335b5a", "runtime pi"),
        (true, "Y5i", "#ebcb8b", "permission ink: nord13"),
        (true, "o", "#a3be8c", "generation dot: nord14"),
    ];
    for &(dark, var, app, what) in equal {
        let v = studio_nord(dark);
        let ours = resolve(&v, var);
        let mode = if dark { "dark" } else { "light" };
        assert!(
            ours.eq_ignore_ascii_case(app),
            "studio/nord/{mode} --{var} ({what}) = {ours}, /app has {app}"
        );
        println!("= {mode:5} --{var:4} {app}  {what}");
    }
}

/// The gaps kept on purpose, each with its reason: /app's value fails the
/// threshold on a ground where the token is used (app, subtle, surface,
/// raised for a hovered row, canvas, sidebar), so rwire takes the nearest
/// value that passes, or keeps its own for a fill that carries text.
#[test]
fn studio_nord_gaps_from_app_are_named() {
    // (mode, variable, /app value, what it is)
    let texts: &[(bool, &str, &str, &str)] = &[
        (false, "j2", "#5d677c", "ink-faint"),
        (true, "j2", "#a7b0c0", "ink-faint"),
        (true, "Y1i", "#88c0d0", "runtime claude"),
        (true, "Y2i", "#cdb0c8", "runtime vibe"),
        (true, "Y3i", "#8fbcbb", "runtime pi"),
        (false, "Y4i", "#9a5536", "wait ink"),
        (true, "Y4i", "#d08770", "wait ink"),
        (false, "Y5i", "#866417", "permission ink"),
    ];
    for &(dark, var, app, what) in texts {
        let v = studio_nord(dark);
        let ours = resolve(&v, var);
        let mode = if dark { "dark" } else { "light" };
        let (app_worst, ours_worst) = (worst_on_grounds(&v, app), worst_on_grounds(&v, &ours));
        assert!(
            app_worst < MIN_TEXT_CONTRAST,
            "--{var} ({mode}, {what}): /app's {app} reads ({app_worst:.2}): take it"
        );
        assert!(
            ours_worst >= MIN_TEXT_CONTRAST,
            "--{var} ({mode}): {ours} = {ours_worst:.2}"
        );
        println!(
            "≠ {mode:5} --{var:4} {what}: /app {app} worst {app_worst:.2}; rwire {ours} worst {ours_worst:.2}"
        );
    }

    // The accent fill in light mode: /app's nord10 under its #f6f8fb text is
    // 3.79:1; rwire keeps nord10 one step darker under white.
    let v = studio_nord(false);
    let app_fill = contrast_ratio("#5e81ac", "#f6f8fb");
    let ours = contrast_ratio(&resolve(&v, "v"), &resolve(&v, "w"));
    assert!(app_fill < MIN_TEXT_CONTRAST && ours >= MIN_TEXT_CONTRAST);
    println!("≠ light --v    accent fill: /app #5e81ac/#f6f8fb {app_fill:.2}; rwire {ours:.2}");

    // Success as a fill in light mode: --o carries text (a solid success
    // button), so it stays; /app's nord14 dot fails even 3:1 on nord4, and so
    // does rwire's (a dot variable at 3:1 is proposed for R2's StatusDot).
    let (app_dot, ours_dot) = (
        contrast_ratio("#a3be8c", &resolve(&v, "a")),
        contrast_ratio(&resolve(&v, "o"), &resolve(&v, "a")),
    );
    assert!(app_dot < 3.0);
    println!("≠ light --o    generation dot: /app #a3be8c {app_dot:.2} on nord4; rwire {} {ours_dot:.2} (kept: text fill)", resolve(&v, "o"));
}

/// Marks on the categorical solid fills (`St::TextCatNMark`, a logotype or an
/// `aria-hidden` glyph) reach 3:1, the WCAG threshold for graphics, in every
/// built-in theme; the read text on the same fills (`TextOnCatN`) stays at
/// 4.5:1 (it is in `PAIRS`).
#[test]
fn categorical_marks_reach_3_to_1_on_their_fill() {
    use rwire::theme::MIN_MARK_CONTRAST;
    let marks = [
        (St::TextCat1Mark, St::BgCat1),
        (St::TextCat2Mark, St::BgCat2),
        (St::TextCat3Mark, St::BgCat3),
        (St::TextCat4Mark, St::BgCat4),
        (St::TextCat5Mark, St::BgCat5),
        (St::TextCat6Mark, St::BgCat6),
    ];
    let mut out = Vec::new();
    for (palette_name, palette) in palettes() {
        for (style_name, style) in styles() {
            for dark in [false, true] {
                let mut theme = if dark { Theme::dark() } else { Theme::light() }.style(style);
                if let Some(p) = palette.clone() {
                    theme = theme.palette(p);
                }
                let v = vars(&generate_theme_css(&theme));
                for (mark, fill) in marks {
                    let (m, f) = (resolve(&v, var_of(mark)), resolve(&v, var_of(fill)));
                    let r = contrast_ratio(&m, &f);
                    if r < MIN_MARK_CONTRAST {
                        out.push(format!(
                            "{palette_name}/{style_name}/{dark}: {mark:?} = {r:.2}"
                        ));
                    }
                }
            }
        }
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
}

/// The brand mark of a dashboard: an "m" in nord6 on `Cat(1)` (nord10), as the
/// previous front draws it (3.6:1, a logotype).
#[test]
fn the_nord_brand_mark_is_nord6_on_cat_1() {
    for dark in [false, true] {
        let v = studio_nord(dark);
        let mark = resolve(&v, "Y1m");
        assert!(mark.eq_ignore_ascii_case("#eceff4"), "{dark}: {mark}");
        let r = contrast_ratio(&mark, &resolve(&v, "Y1"));
        println!("Y1m {mark} on Y1 {} = {r:.2}", resolve(&v, "Y1"));
        // The read text on that fill is still at AA.
        assert!(contrast_ratio(&resolve(&v, "Y1o"), &resolve(&v, "Y1")) >= MIN_TEXT_CONTRAST);
    }
}

/// Status dots (`Tone::dot`, `--Y?d`) reach 3:1, the WCAG threshold for
/// graphics, on every ground a dot sits on: app, subtle, surface, raised (a
/// hovered row), the selected row and the sidebar, in every built-in theme.
#[test]
fn status_dots_reach_3_to_1_on_every_ground() {
    use rwire::theme::MIN_MARK_CONTRAST;
    let dots = [
        "Y0d", "Yad", "Yid", "Ysd", "Ywd", "Yxd", "Y1d", "Y2d", "Y3d", "Y4d", "Y5d", "Y6d",
    ];
    let mut out = Vec::new();
    for (palette_name, palette) in palettes() {
        for (style_name, style) in styles() {
            for dark in [false, true] {
                let mut theme = if dark { Theme::dark() } else { Theme::light() }.style(style);
                if let Some(p) = palette.clone() {
                    theme = theme.palette(p);
                }
                let v = vars(&generate_theme_css(&theme));
                for dot in dots {
                    let d = resolve(&v, dot);
                    for g in ["a", "b", "r", "t", "n0", "Qs"] {
                        if !v.contains_key(g) {
                            continue;
                        }
                        let r = contrast_ratio(&d, &resolve(&v, g));
                        if r < MIN_MARK_CONTRAST {
                            out.push(format!(
                                "{palette_name}/{style_name}/{dark}: --{dot} {d} on --{g} = {r:.2}"
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(
        out.is_empty(),
        "{} below 3:1:\n{}",
        out.len(),
        out.join("\n")
    );
}

/// studio + Nord dots against the previous front's (/app): equal where /app's
/// passes 3:1 on every dot ground, else the nearest that does (named gaps).
#[test]
fn studio_nord_dots_match_app_where_contrast_allows() {
    use rwire::theme::MIN_MARK_CONTRAST;
    let worst = |v: &HashMap<String, String>, c: &str| {
        ["a", "b", "r", "t", "n0", "Qs"]
            .iter()
            .map(|g| contrast_ratio(c, &resolve(v, g)))
            .fold(f64::INFINITY, f64::min)
    };
    // (dark, var, /app value, what)
    let cases: &[(bool, &str, &str, &str)] = &[
        (true, "Ysd", "#a3be8c", "generating: nord14"),
        (true, "Y5d", "#ebcb8b", "validation: nord13"),
        (false, "Ysd", "#a3be8c", "generating: nord14"),
        (false, "Y5d", "#ebcb8b", "validation: nord13"),
        (false, "Y0d", "#9aa3b5", "idle / inactive"),
        (true, "Y0d", "#4c566a", "idle / inactive: nord3"),
    ];
    for &(dark, var, app, what) in cases {
        let v = studio_nord(dark);
        let ours = resolve(&v, var);
        let mode = if dark { "dark" } else { "light" };
        let (app_w, ours_w) = (worst(&v, app), worst(&v, &ours));
        assert!(
            ours_w >= MIN_MARK_CONTRAST,
            "--{var} {mode}: {ours} = {ours_w:.2}"
        );
        if app_w >= MIN_MARK_CONTRAST {
            assert!(
                ours.eq_ignore_ascii_case(app),
                "--{var} {mode} ({what}): /app's {app} passes ({app_w:.2}), rwire has {ours}"
            );
            println!("= {mode:5} --{var:4} {app}  {what}");
        } else {
            assert!(!ours.eq_ignore_ascii_case(app));
            println!("≠ {mode:5} --{var:4} {what}: /app {app} worst {app_w:.2}; rwire {ours} worst {ours_w:.2}");
        }
    }
}

/// Links (`St::TextLink`, `--lk`) read at AA on the app, surface and sidebar
/// grounds, in every built-in theme and mode (they were the fixed accent step
/// 11, 2.28:1 on Nord's dark ground).
#[test]
fn links_read_at_aa_on_every_ground() {
    let mut out = Vec::new();
    for (palette_name, palette) in palettes() {
        for (style_name, style) in styles() {
            for dark in [false, true] {
                let mut theme = if dark { Theme::dark() } else { Theme::light() }.style(style);
                if let Some(p) = palette.clone() {
                    theme = theme.palette(p);
                }
                let v = vars(&generate_theme_css(&theme));
                let link = resolve(&v, var_of(St::TextLink));
                for g in ["a", "r", "Qs"] {
                    if !v.contains_key(g) {
                        continue;
                    }
                    let r = contrast_ratio(&link, &resolve(&v, g));
                    if r < MIN_TEXT_CONTRAST {
                        out.push(format!(
                            "{palette_name}/{style_name}/{dark}: --lk {link} on --{g} = {r:.2}"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        out.is_empty(),
        "{} below AA:\n{}",
        out.len(),
        out.join("\n")
    );
}

/// studio + Nord links against the previous front's `--link`: nord8 in dark mode
/// (equal); in light mode the previous front's `#4b6d96`, like the accent's step 11
/// `#4c6b94`, is under AA on nord4 (the app ground), so rwire takes the nearest
/// that reads (a named gap).
#[test]
fn studio_nord_links_match_the_old_front() {
    let v = studio_nord(true);
    let dark = resolve(&v, "lk");
    assert!(dark.eq_ignore_ascii_case("#88c0d0"), "{dark}");
    let v = studio_nord(false);
    let light = resolve(&v, "lk");
    let worst = |c: &str| {
        ["a", "r", "Qs"]
            .iter()
            .map(|g| contrast_ratio(c, &resolve(&v, g)))
            .fold(f64::INFINITY, f64::min)
    };
    let (app, ours) = (worst("#4b6d96"), worst(&light));
    assert!(app < MIN_TEXT_CONTRAST && ours >= MIN_TEXT_CONTRAST);
    println!("≠ light --lk  /app #4b6d96 worst {app:.2}; old rwire #4c6b94 worst {:.2}; rwire {light} worst {ours:.2}", worst("#4c6b94"));
    println!("= dark  --lk  #88c0d0 (nord8)");
}

/// Accent text on the plain grounds: `St::TextAccent` (`--n11`: rwire-markdown's
/// links and code keywords) and `St::TextAccent12` (`--n12`: the active entry of
/// a sidebar or a table of contents).
const ACCENT_TEXT_ON_PLAIN: [(St, St); 8] = [
    (St::TextAccent, St::BgApp),
    (St::TextAccent, St::BgSubtle),
    (St::TextAccent, St::BgSurface),
    (St::TextAccent, St::BgSurfaceRaised),
    (St::TextAccent12, St::BgApp),
    (St::TextAccent12, St::BgSubtle),
    (St::TextAccent12, St::BgSurface),
    (St::TextAccent12, St::BgSurfaceRaised),
];

/// The accent text on the accent fills a primary tag and an active step paint it
/// on (`--n4`, `--n3`): `St::TextAccentOnFill`, which is `--n11a` in light mode
/// and falls back to `--n11` in dark mode.
const ACCENT_TEXT_ON_ACCENT: [(St, St); 2] = [
    (St::TextAccentOnFill, St::BgAccent4),
    (St::TextAccentOnFill, St::BgAccent3),
];

/// Every (palette, style, pair) of `pairs` below AA in one mode.
fn accent_text_failures(dark: bool, pairs: &[(St, St)]) -> Vec<String> {
    let mut out = Vec::new();
    for (palette_name, palette) in palettes() {
        for (style_name, style) in styles() {
            let mut theme = if dark { Theme::dark() } else { Theme::light() }.style(style);
            if let Some(p) = palette.clone() {
                theme = theme.palette(p);
            }
            let v = vars(&generate_theme_css(&theme));
            for &(text, ground) in pairs {
                let (t, g) = (resolve_token(&v, text), resolve(&v, var_of(ground)));
                let r = contrast_ratio(&t, &g);
                if r < MIN_TEXT_CONTRAST {
                    out.push(format!(
                        "{palette_name}/{style_name}: {text:?} on {ground:?} = {r:.2} ({t} on {g})"
                    ));
                }
            }
        }
    }
    out
}

/// Dark mode: accent text reads at AA on the plain grounds and on the accent
/// grounds, in every built-in theme. rwire-markdown sets its links and code
/// keywords in `TextAccent`; the accent scale was the same in both modes, so the dark mode
/// kept the light mode's darkest steps (2.67:1 for Nord's links on the app
/// ground, 2.28:1 on the subtle ground of a code block).
#[test]
fn accent_text_reads_at_aa_in_dark_mode() {
    let pairs = [&ACCENT_TEXT_ON_PLAIN[..], &ACCENT_TEXT_ON_ACCENT[..]].concat();
    let out = accent_text_failures(true, &pairs);
    assert!(
        out.is_empty(),
        "{} below AA:\n{}",
        out.len(),
        out.join("\n")
    );
}

/// Light mode: accent text reads at AA on the plain grounds and on the accent
/// fills, in every built-in theme. The light text steps were the palette's steps
/// as given, and some fall short: Nord's step 11 (`#4c6b94`) is 4.49:1 on the
/// subtle ground of a code block, where rwire-markdown sets its keywords. On the
/// accent fills (`--n4`, `--n3`) the link step cannot serve at all: those grounds
/// are the palette's own steps, and several are dark — Nord's `--n11` reads
/// 3.15:1 on `--n4`, cloth's 1.10:1 — so light mode gives that text its own step,
/// `--n11a`, which may go lighter as well as darker.
#[test]
fn accent_text_reads_at_aa_in_light_mode() {
    let pairs = [&ACCENT_TEXT_ON_PLAIN[..], &ACCENT_TEXT_ON_ACCENT[..]].concat();
    let out = accent_text_failures(false, &pairs);
    assert!(
        out.is_empty(),
        "{} below AA:\n{}",
        out.len(),
        out.join("\n")
    );
}

/// The accent text step never rewrites an accent fill: `--n3` and `--n4` are
/// declared once and for all, by the palette in light mode and by the brand step
/// laid over the background in dark mode.
///
/// Serving the text by moving those fills is not a fix: a tag and an active step
/// are *seen* by their fill, and the palettes' fills are already as faint as a
/// tint can be against the page (tokyo_night's `--n3` is 1.02:1 on the app
/// ground, its `--n8` border 2.12:1), so a fill pushed further toward the
/// background stops being a shape at all (WCAG 1.4.11). The text has to move
/// instead: `--n11a`, which may go lighter as well as darker.
#[test]
fn the_accent_text_step_never_moves_an_accent_fill() {
    let mut out = Vec::new();
    for (palette_name, palette) in palettes() {
        for (style_name, style) in styles() {
            for dark in [false, true] {
                let mut theme = if dark { Theme::dark() } else { Theme::light() }.style(style);
                if let Some(p) = palette.clone() {
                    theme = theme.palette(p);
                }
                let css = generate_theme_css(&theme);
                for fill in ["n3", "n4"] {
                    let declared = css.matches(&format!("--{fill}:")).count();
                    if declared != 1 {
                        out.push(format!(
                            "{palette_name}/{style_name}/{}: --{fill} declared {declared} times",
                            if dark { "dark" } else { "light" }
                        ));
                    }
                }
            }
        }
    }
    assert!(
        out.is_empty(),
        "{} accent fills moved after the palette:\n{}",
        out.len(),
        out.join("\n")
    );
}

/// The focus ring (`--K`, and `--Qf` that the theme outline reads) is visible at
/// 3:1 (WCAG non-text contrast) on the app, subtle, surface and raised grounds, in
/// every built-in theme.
#[test]
fn the_focus_ring_is_visible_in_every_builtin_theme() {
    let mut out = Vec::new();
    for (palette_name, palette) in palettes() {
        for (style_name, style) in styles() {
            for dark in [false, true] {
                let mut theme = if dark { Theme::dark() } else { Theme::light() }.style(style);
                if let Some(p) = palette.clone() {
                    theme = theme.palette(p);
                }
                let v = vars(&generate_theme_css(&theme));
                for ring in ["K", "Qf"] {
                    for ground in [St::BgApp, St::BgSubtle, St::BgSurface, St::BgSurfaceRaised] {
                        let (r, g) = (resolve(&v, ring), resolve(&v, var_of(ground)));
                        let ratio = contrast_ratio(&r, &g);
                        if ratio < MIN_UI_CONTRAST {
                            out.push(format!(
                                "{palette_name}/{style_name}/{}: --{ring} on {ground:?} = {ratio:.2} ({r} on {g})",
                                if dark { "dark" } else { "light" }
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(
        out.is_empty(),
        "{} below 3:1:\n{}",
        out.len(),
        out.join("\n")
    );
}

/// A form field's resting border (`--hf`, `BorderField`) and its invalid border
/// (`BorderFieldInvalid`) are visible at 3:1 on the grounds fields sit on, in every
/// built-in theme.
#[test]
fn field_borders_are_visible_in_every_builtin_theme() {
    let mut out = Vec::new();
    for (palette_name, palette) in palettes() {
        for (style_name, style) in styles() {
            for dark in [false, true] {
                let mut theme = if dark { Theme::dark() } else { Theme::light() }.style(style);
                if let Some(p) = palette.clone() {
                    theme = theme.palette(p);
                }
                let v = vars(&generate_theme_css(&theme));
                let grounds = [St::BgApp, St::BgSubtle, St::BgSurface, St::BgSurfaceRaised];
                for (border, ground) in [St::BorderField, St::BorderFieldInvalid]
                    .into_iter()
                    .flat_map(|b| grounds.map(|g| (b, g)))
                {
                    let (b, g) = (resolve(&v, var_of(border)), resolve(&v, var_of(ground)));
                    let ratio = contrast_ratio(&b, &g);
                    if ratio < MIN_UI_CONTRAST {
                        out.push(format!(
                            "{palette_name}/{style_name}/{}: {border:?} on {ground:?} = {ratio:.2} ({b} on {g})",
                            if dark { "dark" } else { "light" }
                        ));
                    }
                }
            }
        }
    }
    assert!(
        out.is_empty(),
        "{} below 3:1:\n{}",
        out.len(),
        out.join("\n")
    );
}

/// The studio style in dark mode with the default neutral palette: its grounds
/// are so light that even the faint ink has to be near-white to read on all of
/// them, which leaves no room for three inks in order. Accepted on #107: studio
/// is made for Nord.
const INK_ORDER_EXCEPTIONS: &[(&str, &str, bool)] = &[
    ("default", "studio", true),
    ("default+accent", "studio", true),
];

/// #107: default text reads stronger than muted, and muted stronger than faint,
/// each at AA on the app ground, in every built-in palette, style and mode.
#[test]
fn the_text_inks_keep_their_order() {
    let mut out = Vec::new();
    for (palette_name, palette) in palettes() {
        for (style_name, style) in styles() {
            for dark in [false, true] {
                if INK_ORDER_EXCEPTIONS.contains(&(palette_name, style_name, dark)) {
                    continue;
                }
                let mut theme = if dark { Theme::dark() } else { Theme::light() }.style(style);
                if let Some(p) = palette.clone() {
                    theme = theme.palette(p);
                }
                let v = vars(&generate_theme_css(&theme));
                let on_app = |ink: &str| contrast_ratio(&resolve(&v, ink), &resolve(&v, "a"));
                let (default, muted, faint) = (on_app("k"), on_app("j"), on_app("j2"));
                if !(default > muted && muted > faint && faint >= MIN_TEXT_CONTRAST) {
                    out.push(format!(
                        "{palette_name}/{style_name}/{}: default {default:.2}, muted {muted:.2}, faint {faint:.2}",
                        if dark { "dark" } else { "light" }
                    ));
                }
            }
        }
    }
    assert!(
        out.is_empty(),
        "{} out of order:\n{}",
        out.len(),
        out.join("\n")
    );
}

/// The exceptions are still needed: once a theme change fixes them, drop them.
#[test]
fn the_ink_order_exceptions_are_still_out_of_order() {
    for &(palette_name, style_name, dark) in INK_ORDER_EXCEPTIONS {
        let palette = palettes()
            .into_iter()
            .find(|(n, _)| *n == palette_name)
            .unwrap()
            .1;
        let style = styles()
            .into_iter()
            .find(|(n, _)| *n == style_name)
            .unwrap()
            .1;
        let mut theme = if dark { Theme::dark() } else { Theme::light() }.style(style);
        if let Some(p) = palette {
            theme = theme.palette(p);
        }
        let v = vars(&generate_theme_css(&theme));
        let on_app = |ink: &str| contrast_ratio(&resolve(&v, ink), &resolve(&v, "a"));
        assert!(
            on_app("k") <= on_app("j") || on_app("j") <= on_app("j2"),
            "{palette_name}/{style_name} is in order now: drop it from INK_ORDER_EXCEPTIONS"
        );
    }
}
