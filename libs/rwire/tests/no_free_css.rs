//! The `no_free_css` guard over this repository's apps and examples.
//!
//! The rule (`skills/rwire/references/components-theme.md` §5): a page is
//! styled by the theme and by `St` / `At` / `Av` tokens; `.class(…)`,
//! `El::Style`, `.style(…)`, `Style::new`, `At::Style`, `.attr("style", …)`,
//! a `*_CSS` constant, a literal colour, `fn filter_css(` and `.grid_cols(`
//! are bypasses. The counters follow the guard a downstream app runs on its
//! own pages (the skill's `verification.md`), plus `.attr("style", …)`, which
//! the audit #66 found it missed.
//!
//! [`BUDGET`] lists every bypass still allowed, per file and counter. The test
//! fails **above** a budget (free CSS added) and **below** it (free CSS removed
//! without lowering the budget): the budget is a ratchet that only goes down.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The bypasses still allowed: `(file, counter, count)`. Every entry names
/// why it is there and what removes it.
const BUDGET: &[(&str, &str, usize)] = &[
    // llama-modnitor's own look: inline styles with constant values, to become
    // tokens and components (#71).
    ("apps/llama-modnitor/src/ui/cards.rs", "style", 3),
    ("apps/llama-modnitor/src/ui/cards.rs", "style_new", 3),
    ("apps/llama-modnitor/src/ui/dashboard.rs", "style", 6),
    ("apps/llama-modnitor/src/ui/dashboard.rs", "style_new", 6),
    ("apps/llama-modnitor/src/ui/form.rs", "style", 9),
    ("apps/llama-modnitor/src/ui/form.rs", "style_new", 9),
    ("apps/llama-modnitor/src/ui/mod.rs", "style", 7),
    ("apps/llama-modnitor/src/ui/mod.rs", "style_new", 7),
    // Not CSS: `GpuCard::class()` (the material class of a GPU card).
    ("apps/llama-modnitor/src/ui/mod.rs", "class", 1),
    // The four sites' constant inline styles (#80); the logo font is now set once,
    // in the shared header and footer.
    ("apps/rwire-design-system/src/main.rs", "attr_style", 7),
    ("apps/rwire-docs/src/main.rs", "attr_style", 2),
    ("apps/rwire-examples/src/main.rs", "attr_style", 1),
    ("apps/rwire-website/src/main.rs", "attr_style", 1),
    // The wordmark's font, the one inline style left of the ten (#80, P11: the
    // theme's display face replaces it).
    ("apps/site-chrome/src/lib.rs", "attr_style", 1),
    ("apps/rwire-website/src/main.rs", "style", 1),
    ("apps/rwire-website/src/main.rs", "style_new", 1),
    // Not free CSS: the theme's style preset, `Theme::style(styles::studio())`.
    ("apps/rwire-design-system/src/main.rs", "style", 1),
];

/// The bypass counts of one source file. Lines that start with `//` are
/// skipped; colours are not counted in `main.rs` (where the theme is defined).
fn count(text: &str, is_main: bool) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    let mut add = |key: &'static str, n: usize| {
        if n > 0 {
            *counts.entry(key).or_insert(0) += n;
        }
    };
    let lines: Vec<&str> = text.lines().collect();
    for line in &lines {
        if line.trim_start().starts_with("//") {
            continue;
        }
        add("class", line.matches(".class(").count());
        add("el_style", line.matches("El::Style").count());
        add("style", line.matches(".style(").count());
        add("style_new", line.matches("Style::new").count());
        add("at_style", line.matches("At::Style").count());
        add("sheet", usize::from(declares_css_const(line)));
        add("grid_cols", line.matches(".grid_cols(").count());
        add("filter_css", line.matches("fn filter_css(").count());
        if !is_main {
            add("colour", colours(line));
        }
    }
    // `.attr(` and `"style"` may sit on two lines.
    let mut rest = text;
    let mut offset = 0;
    while let Some(at) = rest.find(".attr(") {
        let after = rest[at + 6..].trim_start();
        let line = text[..offset + at].matches('\n').count();
        if after.starts_with("\"style\"") && !lines[line].trim_start().starts_with("//") {
            add("attr_style", 1);
        }
        offset += at + 6;
        rest = &rest[at + 6..];
    }
    counts
}

/// `const FOO_CSS` (or `pub const`): a stylesheet of the app's own.
fn declares_css_const(line: &str) -> bool {
    let line = line.trim_start().trim_start_matches("pub ");
    line.strip_prefix("const ").is_some_and(|rest| {
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        name.ends_with("_CSS")
    })
}

/// Literal colours: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb(`, `rgba(`, `oklch(`.
fn colours(line: &str) -> usize {
    let hex = line
        .match_indices('#')
        .filter(|(at, _)| {
            let digits = line[at + 1..]
                .chars()
                .take_while(char::is_ascii_hexdigit)
                .count();
            let next = line[at + 1 + digits..].chars().next();
            matches!(digits, 3 | 4 | 6 | 8) && !next.is_some_and(|c| c.is_ascii_alphanumeric())
        })
        .count();
    hex + line.matches("rgb(").count()
        + line.matches("rgba(").count()
        + line.matches("oklch(").count()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn apps_and_examples_stay_within_the_free_css_budget() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().expect("the repository root");
    let mut files = Vec::new();
    rust_files(&root.join("apps"), &mut files);
    rust_files(&root.join("examples"), &mut files);
    assert!(
        !files.is_empty(),
        "no source found under {}",
        root.display()
    );

    let mut found: BTreeMap<(String, &'static str), usize> = BTreeMap::new();
    for path in &files {
        let rel = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(path).unwrap();
        let is_main = path.file_name().is_some_and(|n| n == "main.rs");
        for (key, n) in count(&text, is_main) {
            found.insert((rel.clone(), key), n);
        }
    }
    let budget: BTreeMap<(String, &str), usize> = BUDGET
        .iter()
        .map(|&(file, key, n)| ((file.to_string(), key), n))
        .collect();

    let mut problems = Vec::new();
    for ((file, key), &n) in &found {
        let allowed = budget.get(&(file.clone(), *key)).copied().unwrap_or(0);
        if n > allowed {
            problems.push(format!(
                "{file}: {key} {n} > budget {allowed} (free CSS added)"
            ));
        }
    }
    for ((file, key), &allowed) in &budget {
        let n = found.get(&(file.clone(), *key)).copied().unwrap_or(0);
        if n < allowed {
            problems.push(format!(
                "{file}: {key} {n} < budget {allowed} (free CSS removed: lower the budget)"
            ));
        }
    }
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

/// The guard bites: each counter sees its pattern.
#[test]
fn every_counter_detects_its_pattern() {
    let sample = r##"
        el(El::Div).class("x").style(Style::new().set("a", "b"));
        el(El::Style).at(At::Style, Av::None);
        el(El::Span).attr(
            "style",
            "min-width:4px",
        );
        const PAGE_CSS: &str = "";
        fn filter_css() {}
        el(El::Div).grid_cols(3);
        let c = ("#1a2b3c", "#fff", "rgb(0,0,0)", "oklch(1 0 0)");
        // .class("commented out") is not counted
        let not_a_colour = "#main";
    "##;
    let counts = count(sample, false);
    for (key, n) in [
        ("class", 1),
        ("style", 1),
        ("style_new", 1),
        ("el_style", 1),
        ("at_style", 1),
        ("attr_style", 1),
        ("sheet", 1),
        ("filter_css", 1),
        ("grid_cols", 1),
        ("colour", 4),
    ] {
        assert_eq!(counts.get(key).copied(), Some(n), "{key}: {counts:?}");
    }
    assert_eq!(
        count(sample, true).get("colour"),
        None,
        "no colour count in main.rs"
    );
}
