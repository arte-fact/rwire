### Fixed: the mobile site switch's menu items are tall enough to tap

The items of the site switch's menu, at 375 px, measured 37 px tall: under the 44 × 44 px the
project asks of a visible interactive target. They take `PySp3` (`--S3`, 12 px of `padding-block`)
instead of `PySm` (`--S2`, 8 px), reaching 45 px, and the menu grows from 195 px to 235 px. The
keyboard path, the closed menu's `inert`, the backdrop and the `aria-current` marking are unchanged.
