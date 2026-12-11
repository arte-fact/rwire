### Fixed: the docs site's search field is labelled, and Escape closes its results

The search input of `apps/rwire-docs` had a placeholder only; it now has the accessible name "Search docs". Its results panel closed only on a click outside; Escape now closes it too, keeping the focus in the field, through the runtime's existing `data-kbd` shortcut hook (#73, accessibility items 2 and 10 of #63).
