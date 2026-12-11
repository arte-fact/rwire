---
title: Custom Themes
description: Creating custom palettes and extending the token system
order: 5
---
# Custom Themes

rwire's theming system is configured through `Theme` and `CapsuleConfig`. You can customize the color palette, accent color, border radius, font stacks and style preset on the `Theme` builder; web fonts are loaded through `CapsuleConfig`.

```rust
use rwire::capsule_gen::{CapsuleConfig, FontFace};
use rwire::theme::{Theme, RadiusScale, ThemeStyle};

let config = CapsuleConfig::new()
    .theme(
        Theme::dark()
            .accent("#5E81AC")
            .radius(RadiusScale::Large)
            .style(ThemeStyle::soft())
    )
    .font(FontFace::google("Inter", &[400, 600]));
```

## Custom Accent Color

Set a custom accent color from a single CSS color. A full 12-step scale is auto-generated:

```rust
use rwire::theme::Theme;

// From hex
let theme = Theme::dark().accent("#5E81AC");

// From oklch
let theme = Theme::dark().accent("oklch(0.55 0.08 250)");
```

The accent controls primary buttons, links, focus rings, and other interactive elements. The 12-step scale is derived at build time using oklch lightness and chroma ramps.

## Custom Color Palettes

For full control, build a palette by providing 12-step color scales for each role:

```rust
use rwire::tokens::palette::{ColorPalette, ColorScale};

let palette = ColorPalette::new()
    .with_neutral(ColorScale::from_hex([
        "#FAFAF9", "#F5F5F4", "#E7E5E4", "#D6D3D1",
        "#A8A29E", "#78716C", "#57534E", "#44403C",
        "#292524", "#1C1917", "#141210", "#0C0A09",
    ]))
    .with_accent(ColorScale::from_hex([
        "#F0FDF4", "#DCFCE7", "#BBF7D0", "#86EFAC",
        "#4ADE80", "#22C55E", "#16A34A", "#15803D",
        "#166534", "#14532D", "#0F3D22", "#052E16",
    ]))
    .with_red(ColorScale::from_hex([
        "#FEF2F2", "#FEE2E2", "#FECACA", "#FCA5A5",
        "#F87171", "#EF4444", "#DC2626", "#B91C1C",
        "#991B1B", "#7F1D1D", "#6B1414", "#450A0A",
    ]));
// .with_green() and .with_amber() follow the same pattern
```

Then pass it to the `Theme`:

```rust
let config = CapsuleConfig::new()
    .theme(Theme::dark().palette(palette));
```

## Seed-Based Themes

For the simplest approach, set seed colors directly on `Theme`. Each seed auto-generates a complete 12-step scale:

```rust
use rwire::theme::Theme;

let theme = Theme::dark()
    .accent("#5E81AC")    // primary actions
    .neutral("#2E3440")   // backgrounds and text
    .error("#BF616A")     // error states
    .success("#A3BE8C")   // success states
    .warning("#EBCB8B");  // warning states
```

Any omitted role uses the default oklch palette.

## Radius Scale

Control component border radius globally:

```rust
Theme::light().radius(RadiusScale::Full)   // pill shapes
Theme::light().radius(RadiusScale::Large)   // pronounced rounding
Theme::light().radius(RadiusScale::Medium)  // default
Theme::light().radius(RadiusScale::Small)   // subtle rounding
Theme::light().radius(RadiusScale::None)    // sharp corners
```

## Custom Fonts

Load Google Fonts or self-hosted fonts:

```rust
// Google Fonts with specific weights
let config = CapsuleConfig::new()
    .font(FontFace::google("Inter", &[400, 500, 600, 700]));

// Self-hosted font
let config = CapsuleConfig::new()
    .font(FontFace::custom("MyFont")
        .src("/fonts/myfont.woff2", "woff2")
        .weight(400));
```

Google Fonts generate an `@import` tag in the capsule HTML. The body reads its face from the `--Qft` variable (falling back to `system-ui`), so a loaded font is put to use with the theme's font stacks, no extra CSS needed:

```rust
Theme::new().fonts(
    Fonts::new()
        .ui("Inter, system-ui, sans-serif")   // --Qft, the interface face
        .read("Georgia, serif")               // --Qfr, St::FontRead
        .mono("'JetBrains Mono', monospace"), // --Qm, St::FontMono
)
```

## Beyond the tokens

There is no API for extra CSS: style with `St` tokens and the theme. For a value only known at render time (a computed width, a position), set an inline `Style` on the element with `.style(..)`, and reference the theme's short variables (`--a` through `--L`, `--n1`..`--n12`) or the primitives (`--S*` spacing, `--R*` radius, `--T*` text size, `--Z*` shadow) rather than hard-coded colors.

## How It All Fits Together

The capsule CSS is assembled in layers:

1. **Base reset** -- Box-sizing, body margins, the body font (`--Qft`)
2. **All CSS variables** -- Spacing, radius, typography, shadows and the color primitives, shipped whole (lazy rules reference them, and the set is small)
3. **Theme `:root`** -- The semantic variables for the mode, with the style preset and radius applied
4. **Keyframes** used by the animation utilities
5. **Composite classes** (`.c{id}`)
6. **Font faces** from `CapsuleConfig::font`

The utility, pseudo-class and breakpoint rules are not in the capsule: they stream over the wire (`STYLE_DEF`) the first time a connection uses them.

The theme is state: a handler can change any of its fields at runtime (mode, palette or accent, style, radius), and the built-in renderer re-emits the `:root{}` block. There are no `data-theme` selectors.

The theme block is about 3.3KB for a forced light or dark mode and about 5.5KB with `ThemeMode::System` (both palettes); the whole global CSS of a default capsule is about 9KB.
