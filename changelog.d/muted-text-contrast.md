### Fixed: muted text reads at AA in every theme

`--j` (`St::TextMuted`: secondary text, help, breadcrumbs) is now checked after the style, like
the links and the faint ink: kept as the style sets it where it reads at 4.5:1 on the app, subtle,
surface and raised grounds, else the nearest darker (light mode) or lighter (dark mode) colour
that does. It moves in 48 of the 198 built-in presets (as low as 2.25:1 before, default palette
under studio, light); Nord is unchanged. The contrast test covers `TextMuted` on the four grounds.
