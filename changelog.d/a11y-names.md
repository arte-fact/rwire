### Fixed: accessible names and roles (#88)

- `CopyButton` is named (`aria-label` and `title`, "Copy" by default, `.label(..)` to localise).
- `Tag`'s remove button is named `Remove <tag>` and is `type="button"`.
- An image `Avatar` has `role="img"` with its alt as name, or `aria-hidden` without an alt.
- Closed `Accordion` content is `inert` and `aria-hidden`; triggers carry `aria-controls` (`Accordion::id` sets the prefix of the content ids).
- `Toast` is `role="status"` for info and success, `role="alert"` for warning and error.
- Downstream: closed Accordion sections are now `inert`; info and success toasts are announced politely instead of interrupting.
