# #83 Design audit, step 1: the current state

The four sites run locally from `main` (272cd8c). Screenshots are in `shots/`: `<page>-<mode>-<width>.png`, light and dark,
1280 px and 375 px, full page. They were taken in headless Chrome with real web fonts (Inter, JetBrains Mono, Source Serif 4,
Google-hosted Quicksand), and `system-ui`/`sans-serif` resolve to an Arial-metric face.
Contrast is WCAG 2 and measured in the page from the resolved colours. There are two sources:
- **token pairs**: every semantic foreground/background pair the `St` tokens combine, per site and mode (`vars/*.json`);
- **rendered text**: every visible text node against its effective background (`contrast/*.json`).

(A full-page capture stretches the viewport, so the sticky 100vh sidebars of the docs and the design system look cut short in the full-page shots. In a browser they fill the window; the viewport shots show it.)

Pages: `www` (rwire.dev), `docs-install`, `docs-tokens` (docs.), `ds-home`, `ds-button`, `ds-alert` (design.), `ex` (examples.).

---

## A. Colour and the Nord signature

| # | Finding | Evidence |
|---|---|---|
| A1 | **The website is not Nord.** `Theme::default().accent("#5e81ac")` gives neutral greys with one Nord accent: light `#fafafa`, dark `#222222`, with `#636363` cards. The other three sites use `palettes::nord()`. The original plan put Nord on every site. | `apps/rwire-website/src/main.rs:61-64`; shots `www-dark-1280` vs `docs-install-dark-1280`; `docs/archive/website-roadmap/README.md:52-64` |
| A2 | **Four sites, three looks.** The website, docs and examples use the `soft` style; the design system uses `studio`, its own font stacks and a density switch. | `apps/*/src/main.rs` `#[theme]` fns |
| A3 | **Developer controls in public headers.** "Soft", "Nord" and "Comfortable" buttons cycle the style, palette and density. The palette button's label is the *current* palette, so clicking "Nord" turns Nord off. On a marketing page and in docs, these read as noise; in the design system they are a feature. | shots `www-light-1280`, `docs-install-light-1280` (header) |
| A4 | **Off-palette greys.** `St::TextMedium` reads the raw neutral primitive `--N9` (`#717171` under Nord), used by the Breadcrumb. `TextFaint` (`--j2`, about `#9e9e9e`) is used for chat timestamps and code line numbers. | `style_tokens.rs:583,1074`; `breadcrumb.rs:142,146`; contrast below |
| A5 | **Primary emphasis flips between modes.** In the `soft` style a primary button is a pale tint in light mode and a solid fill in dark mode ("Get Started", "Read the docs"), so the same CTA is quiet in one mode and loud in the other. | `theme.rs:1520-1533`; shots `www-light/dark-1280` |

## B. Contrast (AA: 4.5:1 text, 3:1 large text and UI boundaries)

Token pairs, per site and mode (✗ = below the threshold):

| Pair | www L | www D | docs L | docs D | ds L | ds D | ex L | ex D |
|---|---|---|---|---|---|---|---|---|
| on-primary `w` / primary `v` | 4.98 | **3.75 ✗** | **3.91 ✗** | **2.90 ✗** | 4.69 | 6.24 | **3.91 ✗** | **2.90 ✗** |
| on-primary `w` / primary-hover `x` | **4.26 ✗** | **2.74 ✗** | **3.11 ✗** | **2.44 ✗** | 5.47 | 5.99 | **3.11 ✗** | **2.44 ✗** |
| on-accent `m` / accent `n9` (Nord `#5E81AC`) | **4.03 ✗** | **4.03 ✗** | **4.03 ✗** | **4.03 ✗** | **4.03 ✗** | **4.03 ✗** | **4.03 ✗** | **4.03 ✗** |
| on-destructive `G` / destructive `F` | 6.40 | **4.08 ✗** | 5.10 | **4.26 ✗** | 5.44 | 5.44 | 5.10 | **4.26 ✗** |
| on-destructive `G` / hover `H` | 5.28 | **2.95 ✗** | **3.94 ✗** | **3.73 ✗** | 6.35 | 6.35 | **3.94 ✗** | **3.73 ✗** |
| focus ring `K` / app `a` (3:1) | 3.75 | 7.40 | **2.78 ✗** | 7.29 | **2.98 ✗** | 6.24 | **2.78 ✗** | 7.29 |
| focus ring `K` / subtle `b` (3:1) | 3.59 | 4.26 | **2.63 ✗** | 6.24 | 3.31 | 5.03 | **2.63 ✗** | 6.24 |
| accent outline `n8` / app (Link focus) | 3.75 | 4.06 | **2.78 ✗** | 4.55 | **2.37 ✗** | 3.90 | **2.78 ✗** | 4.55 |
| text muted `j` / muted bg `c` | **4.09 ✗** | **4.05 ✗** | 6.39 | 5.43 | 5.46 | 7.45 | 6.39 | 5.43 |
| link `lk` / subtle `b` | 5.60 | **4.26 ✗** | **4.49 ✗** | 6.24 | 5.06 | 5.03 | **4.49 ✗** | 6.24 |
| border default `h` / app (input boundary, 3:1) | **1.25 ✗** | 3.26 | **1.37 ✗** | **1.69 ✗** | **1.08 ✗** | **1.69 ✗** | **1.37 ✗** | **1.69 ✗** |

These hold everywhere: text default/high on every surface (5.5–15:1), success/warning/error text (`--o3/--p3/--q3`, 4.5–13:1:
they are computed), primary-subtle (`z`/`y`), and the accent text `n11`.

**Rendered text that fails** (the worst cases):

| # | Where | Pair | Ratio | Cause |
|---|---|---|---|---|
| B1 | docs sidebar, active page ("Installation") | `#3d5a80` on `#5e81ac` (L), `#a3c9dc` on `#5e81ac` (D) | **1.75 / 2.29** | TreeView's selected row is `BgAccent` (n9); docs puts `TextAccent12` on it (`apps/rwire-docs/src/main.rs:409-416`, `tree_view.rs:89`). The design system uses `BgAccentSubtle` + `TextAccent12` for the same role, which passes. |
| B2 | primary buttons: "Get Started" (www dark), examples "All" filter | `w`/`v` | **3.75 / 3.91 / 2.90** | soft style's primary pair is not contrast-checked (`theme.rs:1520-1533`) |
| B3 | design-system home, category titles | UA link blue `#0000ee`/`#9e9eff` | **3.61** (D) | `Link::to_with_content` around a Card: the `<h3>` inherits the browser's link colour (`apps/rwire-design-system/src/main.rs:455-475`) |
| B4 | design-system breadcrumb ("Forms") | `#717171` on `#d8dee9` / `#2e3440` | **3.61 / 2.56** | `TextMedium` = raw `--N9` (A4) |
| B5 | design-system code playground (light) | syntax colours and muted text on `--Qc #babfc8` | **3.32–4.0** | the studio style's code background is dark for light mode |
| B6 | chat timestamps (website demo, design system), CodeEditor line numbers | `#9e9e9e` on `#fafafa` / `#eceff4` | **2.57 / 2.32** | `TextFaint` |
| B7 | website dark, stat labels and table text on `#636363` cards | `#d4d4d4` on `#636363` | **4.05** | neutral palette, raised surface too light (A1) |
| B8 | examples, "Advanced" badge (warning) | `#875a00` on `#f6d389` | **4.18** | warning badge tint |
| B9 | design-system Tabs, inactive label | `#717171` on `#434c5e` | **1.77** (D) | `TextMedium` again |

## C. Readability

| # | Finding | Evidence |
|---|---|---|
| C1 | **Three code-block designs.** The docs (Markdown) have a language header, a copy button and highlighting. The website's `Code::block` has a floating "rust" label above the box and no highlighting. The design-system playground has a grey slab with no header or copy button, and fails contrast in light mode (B5). | shots `docs-install`, `www`, `ds-button` |
| C2 | **Design-system home at 375 px**: the 3-column grid stays at 3 columns. Titles wrap ("Data / Display"), "DropdownMenu" overflows (page `scrollWidth` 382 > 375), and the "Design System" badge wraps to two lines in the header. | shot `ds-home-dark-375` |
| C3 | **Docs at 375 px**: search is hidden below `md`, with no replacement, and there is no table of contents. | shots `docs-*-375` |
| C4 | **Examples code previews** show the first 20 lines (doc comments and imports), clipped on the right at desktop width. | shot `ex-light-1280` |
| C5 | **Type.** The body is `system-ui` on three sites and the Inter stack on the design system (declared, not loaded, so a system fallback). The "rwire" wordmark is Quicksand 300 from Google Fonts: a third-party request on every page view, for five letters. Text sizes and line heights are otherwise sound: prose 16 px / 1.75, a content column of about 600 px in the docs. | `capsule_config` in each `main.rs` |
| C6 | **Docs: the table of contents does not follow the scroll** (no active section), and the active sidebar row is the least legible text on the page (B1). | shots `docs-*` |

## D. Coherence across the four sites

| | rwire.dev | docs. | design. | examples. |
|---|---|---|---|---|
| Palette / style | default + Nord accent / soft | Nord / soft | Nord / studio + fonts + density | Nord / soft |
| Header left | "rwire" (not a link) | empty link (no text) | "rwire" + "Design System" badge | "rwire" link |
| Header nav | Docs · Components · Examples | search · Components · Examples | Docs · Examples | Docs · Components |
| Header controls | Soft · Nord · mode | Soft · Nord · mode | Studio · Nord · Comfortable · mode | Soft · Nord · mode |
| Footer columns | Documentation · Ecosystem · Community | Documentation · Ecosystem · Community (+ placeholder Discord) | Ecosystem · Community | Ecosystem · Community |
| Hero | Quicksand 300 wordmark | none | bold sans "rwire Design System" | Quicksand 300 "rwire Examples" |
| Active nav item | none | solid accent bar (B1) | subtle accent tint | filter buttons (primary vs ghost) |
| Code block | label + plain block | header + copy + highlight | grey slab | label + plain block, clipped |

None of the four headers links to all three sister sites plus home in the same order. Each site hand-rolls its header
and footer from `el(El::A)` + `St` lists.

## E. Is the design system enough to build the four sites without free CSS?

Almost: what remains is mostly composition.

- **Free CSS still in the sites:** the Quicksand `font-family` inline styles (4 headers, 2 heroes, 4 footers: #80), the docs sidebar's
  `position:sticky;top:56px;height:calc(100vh - 56px);width:260px` (`apps/rwire-docs/src/main.rs:164`), and the website editor demo's `max-height`.
- **Missing pieces that would make the sites coherent by construction:**
  1. a **site chrome** (header + footer) shared by the four sites: one component or one small shared crate, with the sister links built once;
  2. **one code block** (`Code::block` with the Markdown code block's header, copy button and highlighting), used by the website, the examples and the playground;
  3. a **section heading** pattern (title + lead), repeated by hand 5 times on the website;
  4. the website hand-rolls its stats row: `Stat` exists and is not used.
- **Contrast guarantees are partial.** Status text (`--o3/--p3/--q3`) and the subtle pairs are computed to reach 4.5:1. The primary
  pair, the accent pair, the destructive pair and the focus ring are not (table B). That is the single biggest lever: fix it in
  the theme and every component and site inherits it.
- **Tokens:** sufficient. 909 `St` variants. No missing token blocked anything in this audit.

## F. Unfinished intentions of the archived roadmaps

| # | Intention | Source | Status at main | Worth finishing? |
|---|---|---|---|---|
| F1 | Nord, light and dark, on **every** site, including the website | website-roadmap/README.md:21,52-64; website-study.md:248-259 | **Not done** on the website (A1) | **Yes**: it is the signature |
| F2 | Syntax highlighting of the website's code, in Nord Aurora | website-roadmap/README.md:63; website-study.md:229 | **Not done** (plain block); the docs highlight | **Yes**, with the shared code block (E2) |
| F3 | Comparison table: rwire column highlighted (`BgAccentSubtle`), "Real numbers" subtitle, link to the full study | 03-landing-page.md:160-166 | **Not done** | Maybe: cheap, but the competitor figures need sources first (#82) |
| F4 | Hero: second CTA (GitHub, ghost) | 03-landing-page.md:33-40 | **Not done** (one CTA) | Yes: cheap |
| F5 | Accessibility audit: contrast ≥ 4.5, visible focus, skip link, landmarks, search label, heading order | 05-polish.md (Step 5.4) | **Partial**: skip link and landmarks in #84/#72; contrast and focus fail (B) | **Yes**: B is this checklist |
| F6 | Page `<title>`, meta description, Open Graph; `lang` | 05-polish.md (Step 5.5) | **Not done**: no site has a `<title>` or `lang`, although `CapsuleConfig::title`/`lang` exist | **Yes**: S cost, a11y too (WCAG 2.4.2, 3.1.1) |
| F7 | Visual regression (Playwright, light/dark, 375/768/1024/1440) as a quality gate | website-roadmap/README.md:66-73; 05-polish.md (Step 5.6) | **Not done** | Yes, light: the screenshot + contrast scripts of this audit could become a manual check |
| F8 | Performance audit (Lighthouse) | 05-polish.md (Step 5.3) | **Deferred, not done** | Maybe, after the visual fixes |
| F9 | Docs: TOC highlighting synced to scroll | docs-upgrade-roadmap.md:41,94 | **Not done** | Maybe: needs a small runtime extension |
| F10 | Examples: code + **live preview** cards | website-study.md:237-240; 05-polish.md (Step 5.1) | **Not done**: the gallery shows 4 of 11 examples, with no live demo | Yes, partly: the sites already render real components (the website's surfaces section) |
| F11 | Theming study: components use the paired tokens (`BgPrimary`/`TextOnPrimary`), not `BgAccent`/`TextOnAccent`; "accessibility by structural bg/fg pairs" | theming-study.md:302-318,366-380 | **Partial**: TreeView still uses `BgAccent` + `TextOnEmphasis` (B1); the primary pair is not contrast-checked (B2) | **Yes**: same lever as E |
| F12 | Docs visual phases 1–3 (prose width and line height, sticky sidebar, code blocks) | docs-upgrade-roadmap.md:59-99 | **Done** (prose 1.75, about 600 px column, sticky sidebar, headers on code blocks) | — |
