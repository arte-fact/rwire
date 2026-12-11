### Fixed: the todo-combined example follows the guidelines it teaches

`examples/todo-combined` used 26 free CSS class names that had no CSS anywhere (so it rendered unstyled), deleted items through the untyped `item_index()` while toggling through `ItemRef`, used a clickable `<span>` as a checkbox, and had no ids on its inputs (#69). It now uses components and style tokens only, `item_ref()` in every item handler, a labelled `Checkbox` per row, and stable input ids.
