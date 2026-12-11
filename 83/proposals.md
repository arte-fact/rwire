# #83 Design proposals, step 2: for the owner's approval

Each proposal says what changes, why (the audit finding and its measure), what it costs, and how it looks. The mockups are
built from a local prototype of all of them (`before` = main; `after` = the prototype), so they show the real result, not a drawing.
Nothing is merged without approval of these screenshots. Each proposal is one small PR.

| # | Proposal | Why (finding) | Cost | Mockup |
|---|---|---|---|---|
| **P1** | **Computed contrast for the solid fills and the focus ring.** The text on primary (`--w`), on destructive (`--G`), and the focus ring (`--K`, ≥ 3:1) are computed after the style, like `--o3/--p3/--q3` and the links already are: the fill (the Nord signature) stays and the text moves; only a fill that no text can read on moves. Links also check the subtle ground. | B: primary 2.9–3.9:1, destructive hover 2.95:1, focus ring 2.6–2.8:1 in Nord light, links 4.49:1 on subtle | S per part. **P1a, the primary text, is ready** (branch `fix/primary-contrast`, 218 failing pairs → 0, with a test). P1b (destructive, focus ring, links on subtle) follows the same pattern. | [pr-assets/83-primary-contrast](https://github.com/arte-fact/rwire/tree/pr-assets/83-primary-contrast/primary) (zoom, desktop, 375 px); P1b in [sheet-p3-contrast](sheets/sheet-p3-contrast.png) |
| **P2** | **The website in Nord, and only the mode toggle in the public headers.** Website: `.palette(palettes::nord())` instead of a neutral palette with one Nord accent. Website, docs and examples drop the "Soft" / "Nord" buttons; the design system keeps its style, palette and density switches (there they are the product). | A1 (the website is not Nord; the original plan put Nord on every site), A3 (developer controls; the "Nord" button turns Nord off), B7 (website dark 4.05:1) | S (two lines per site) | [sheet-p2-website-nord](sheets/sheet-p2-website-nord.png) |
| **P3** | **One site chrome for the four sites.** A shared header and footer (a small module the four apps use): the wordmark linking home, then Docs · Components · Examples · GitHub in the same order everywhere, and the mode toggle; one footer with the same three columns. | D (four header and footer variants, the docs' empty logo link, a placeholder Discord link) | M | none yet: a mockup comes with the PR, after P2 |
| **P4** | **One "active nav" treatment: the subtle accent pair.** TreeView's selected row moves from the solid accent (`BgAccent`, white or accent text on it) to `BgAccentSubtle` + `TextAccent12`, the treatment the design-system sidebar already uses. | B1 (docs active page 1.75:1 light, 2.29:1 dark → **5.05 / 4.99**), F11 (theming study: components on the paired tokens) | S (one line in `tree_view.rs`) | [sheet-p3-contrast](sheets/sheet-p3-contrast.png) (docs sidebar) |
| **P5** | **Palette-aware greys.** Breadcrumb, Tabs and FormField use `TextMuted` instead of `TextMedium`, which reads the raw neutral primitive `--N9` (`#717171` under Nord). `TextFaint` stays for decoration only; timestamps and line numbers move to `TextMuted`. | A4, B4 (3.61 / 2.56:1), B6 (2.3–2.6:1), B9 (1.77:1) | S | [sheet-p3-contrast](sheets/sheet-p3-contrast.png) (breadcrumb) |
| **P6** | **Design-system home: themed titles, responsive grid, guides apart.** The category titles take the theme's text colour instead of the browser's link blue. The grid is `GridColumns::Auto`: 1 column at 375 px, 3 on desktop, no overflow. "65 components and 5 guides". | B3 (3.61:1, default link colours), C2 (overflow at 375 px), the 70-vs-65 count of #82 | S | [sheet-p6-ds-home](sheets/sheet-p6-ds-home.png) |
| **P7** | **One code block everywhere.** `Code::block` gets the Markdown code block's look: a language header, a copy button and syntax highlighting. The website, the examples and the design-system playground all use it. The syntax colours are checked against the code ground (`--Qc`), like every other text pair. The studio style's light code ground moves from 86% to about 93% of the page. | C1 (three code-block designs), B5 (3.3–4.0:1 on the playground in light mode), F2 (Nord-coloured highlighting on the website, planned) | M | partial: the 93% ground is in the prototype (3.3 → 3.9:1); the syntax colours still need their own check |
| **P8** | **Page titles, `lang`, meta description** on the four sites (`CapsuleConfig::title` / `lang` exist and are unused). | F6; WCAG 2.4.2 (page titled) and 3.1.1 (language of page); tabs show a bare URL today | S | not visual (the tab title) |
| **P9** | **Input borders at 3:1.** Inputs, selects and text areas take `BorderEmphasis`, checked at 3:1 against the app and surface grounds. Decorative dividers keep `BorderDefault`. | B (input boundaries 1.1–1.7:1; WCAG 1.4.11) | S | to do with the PR |
| **P10** | **The wordmark without Google Fonts.** Serve Quicksand from the sites themselves (`ServerWithRoot::asset`), or set the wordmark in the display face. | C6 (a third-party request on every page view, for five letters) | S | not visual if self-hosted |

## Intentions from the archived roadmaps worth finishing

These are ranked; the full table is in the step-1 audit, section F.

1. **Nord on every site** (F1) → P2.
2. **The accessibility checklist** of the original Phase 5 (F5): contrast → P1, P4, P5, P9; skip link and landmarks → #84/#72; page titles → P8.
3. **Syntax highlighting in Nord on the website** (F2) → P7.
4. **Hero second CTA (GitHub)** and the **highlighted rwire column** in the comparison table (F3, F4): S each, after the content PR 1 (#82).
5. **Examples with live previews** (F10): the website already renders real components; the gallery could do the same for the 7 missing examples. M–L, after #82's PR 7.
6. **A visual check as a quality gate** (F7): the screenshot and contrast scripts of this audit, kept under `bench/` or `scripts/`, run by hand before a visual PR. S.

Not worth it now: Lighthouse (F8; the sites have bigger issues first), and the scroll-synced table of contents (F9; it needs a runtime extension for a small gain).

## Suggested order

P1a (ready, right after #84) → P2 → P4 + P5 (one PR: the contrast of the navigation) → P6 → P1b → P8 → P3 → P7 → P9 → P10.
Visual PRs go one at a time, each with its before/after sheet.

## Decisions for the owner

1. **P1a, dark mode:** dark Polar Night text on the unchanged Frost fill (as built, the minimal departure), or white text on a fill one step darker?
2. **P2:** the website in Nord, and the public headers without the style/palette buttons: yes or no?
3. **The order above**, or another?
