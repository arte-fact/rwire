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

## P11 · #80: the sites' constant inline styles (decided case by case)

Token ladder: theme → component → existing token → new token. Inline styles are only for dynamic values.
Lines refer to `origin/main` 2308273.

| Where | Inline style | Decision | Look |
|---|---|---|---|
| design-system `:627`, `:761` (variant and text labels) | `min-width:64px` | **new `St::MinW6rem`**, the same for every label column of the playground | the controls line up across all row types (they did not: 64 vs 88 px) |
| design-system `:686` (number labels) | `min-width:88px` | `St::MinW6rem` (same token) | as above |
| design-system `:702` (slider readout) | `min-width:36px;text-align:right` | existing `St::W2_5rem` + `St::TextRight` | no visible change |
| design-system `:709` (number field) | `width:96px` | **new `St::W6rem`** | none |
| design-system `:855` ("Close demo") | `position:fixed;top:1rem;right:1rem;z-index:9999` | existing `PositionFixed` `TopSm` `RightSm` `Z9999` | moves from 16 to 8 px off the corner, the same offset as the approved skip link (#84) |
| docs `:318` (search results) | `top:100%;margin-top:4px;max-height:400px` | **new `St::TopFull`** (`top:100%`) + existing `MtXs` + `MaxH96` (24rem) | the list is 16 px shorter at most |
| website `:526` (editor demo) | `max-height:14rem` | **remove**: the demo has 4 lines, so the cap never applies | none |
| the wordmark, 10 places | `font-family:'Quicksand'…;font-weight:300;letter-spacing:0.02em` | **theme display face**: `Fonts::display(stack)` (new, sets `--Qfd`), read by the existing `St::FontDisplay`. **New `St::FontLight`** (300), existing `TrackingWide` (0.025em). No component uses `FontDisplay` today, so nothing else changes. Folds into P3 (one site chrome). | none (0.02 → 0.025em tracking) |
| `dropdown.rs:198` (library) | `top:100%;margin-top:4px;min-width:160px` | `TopFull` + `MtXs` + existing `MinW…`: nearest is a new `MinW10rem`, or drop it (the items set the width) | to check with the PR |
| `slider.rs:221` (library) | `top:50%;left:0;right:0;transform:translateY(-50%)` | new `St::CenterY` (`top:50%;transform:translateY(-50%)`) + existing `Left0` `Right0` | none |

New tokens: `MinW6rem`, `W6rem`, `TopFull`, `FontLight`, `CenterY` (+ maybe `MinW10rem`), and one theme API, `Fonts::display`.
Mockup of the only visible change: [sheet-80](sheets/sheet-80.png).

## P12 · #71: llama-modnitor's inline styles

Merged with the implementer's assessment (25 inline styles inventoried). Both recommend **(a): the nearest existing tokens, no app-specific tokens**, with before/after screenshots for the owner, since the look shifts slightly in many places. Where the two differ, this table goes one rung higher on the ladder for two families: the flex-basis tiles become a `Grid::auto()` (a component) rather than flex utilities, and the hand-styled fields become the `Input`/`Select` components. Font sizes 0.75–0.85rem go to `TextXs`, or `TextSm` for the fields. `opacity:.4` becomes `Opacity50`. The dynamic values (bar widths, the computed basis, the per-class border colour) stay inline.

| Where | Today | Decision |
|---|---|---|
| `mod.rs:279` `field_style()` and every field built on it | hand-styled inputs and selects | the **`Input` / `Select` components** (as the ticket says) |
| `cards.rs:23`, `dashboard.rs:169,296`, `form.rs:637,640`, `mod.rs:126` | tiles in a wrapping flex row, `flex:1 1 Nrem` | **`Grid::auto()`** (existing `GridColsAuto`) instead of hand-made flex bases; the tile itself is a `Card` (`BgSubtle`/`BgApp`, `BorderSubtle`) or a `Stat` |
| `cards.rs:44` | `font-weight:600;min-width:0` | `FontSemibold` + `MinW0` |
| `cards.rs:103`, `form.rs:243`, `mod.rs:154` | `color:var(--i)` / `var(--j)`, sizes .75/.78/.8rem | `TextMuted` + `TextXs`. `--i` is a **border** colour used as text: a contrast fix as well |
| `dashboard.rs:110`, `mod.rs:168` | warning and error banners with raw scale borders (`--A10`, `--O10`) | **`Alert`** (warning / error) |
| `dashboard.rs:223`, `mod.rs:261`, `dashboard.rs:328` (border by state) | borders | `BorderSubtle`, or the status border tokens chosen by state |
| `dashboard.rs:244`, `:328` | `max-height:22rem` / `16rem` | existing `MaxH96` (24rem) for both |
| `form.rs:189` | `border-top` + `padding-top` | existing `BorderTSubtle` + `PtMd` |
| `form.rs:484` | `max-width:18rem` | existing `MaxW280px` (17.5rem) |
| `mod.rs:217,222` (selected or dimmed card) | ring 3px `--n9`, radius, `opacity:.4` | `RingAccent` + `RoundedLg`; `Opacity50` (0.5, nearest existing) |
| `mod.rs:279` padding `0.45rem 0.6rem` (in `field_style`) | | gone with the `Input`/`Select` components (their own `InputSize::Sm` padding) |
| `form.rs:526-555` (VRAM bar) | dynamic segment widths (allowed) + constant height and colours | the widths stay inline; the constants become tokens (`BgMuted`, `BgEmphasis`, height via a new `H2_5`/`H10px` or a `Meter` component later) |

Screenshots come with the PR: the app needs its probes running to render.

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

P1a (ready, right after #84) → P2 → P4 + P5 → P11 (#80) (one PR: the contrast of the navigation) → P6 → P1b → P8 → P3 → P7 → P9 → P10.
Visual PRs go one at a time, each with its before/after sheet.

## Decisions for the owner

1. **P1a, dark mode:** dark Polar Night text on the unchanged Frost fill (as built, the minimal departure), or white text on a fill one step darker?
2. **P2:** the website in Nord, and the public headers without the style/palette buttons: yes or no?
3. **The order above**, or another?
