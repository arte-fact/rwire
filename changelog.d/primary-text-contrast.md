### Fixed: the text on a primary fill reads at AA in every theme

The text on the solid primary fill (`St::TextOnPrimary` on `St::BgPrimary` and on
`St::BgPrimaryHover`: primary buttons, the skip link) was set by each style with no
contrast check, and fell to 2.9:1 (Nord, soft, dark) and 3.9:1 (Nord, soft, light). The theme now
computes it after the style: the fill, the palette's signature, stays, and the text moves
until it reads at 4.5:1 on the fill and its hover. It goes away from the fill first, then to the
other end of the palette's neutral scale (Polar Night on Frost under Nord). Only a mid-tone
fill that no text can read on moves itself, with white or black text: that happens in 35 of the
198 built-in presets. In 28 of them the fill darkens slightly: Nord, Tokyo Night and Rosé Pine under
solid, brutalist, minimal, glass and neon, and One Dark under studio (light); for example, Nord
minimal goes from `#5E81AC` to `#5778a1`. In the other 7 only the hover moves. The presets the rwire
sites use keep their fill. The rwire-themes contrast test covers both pairs
for every built-in palette, style and mode (218 failing pairs before).
