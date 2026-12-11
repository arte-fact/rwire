### Fixed: the mobile site switch's menu items are tall enough to tap

The items of the site switch's menu, at 375 px, measured 37 px tall: under the 44 × 44 px the
project asks of a visible interactive target. They take `PyMd` instead of `PySm`, reaching 53 px,
and the menu grows from 195 px to 275 px. The keyboard path, the closed menu's `inert`, the
backdrop and the `aria-current` marking are unchanged.
