### Fixed: the components docs match the catalogue (#82)

- The overview lists the 65 components in the catalogue's six categories (Overlay
  replaces "Utilities"), says where the core types come from, and explains what
  `Button::on_click` adds over `build().on(..)` (action reflection, `.reflect(false)`).
- AppShell: the default sidebar is 264px, and a short "Three columns" section covers
  the panel, resize, mobile and fold options.
- Forms: the `Outline` intent, the `Xs` size, density-dependent `Md`, stable input ids;
  the Textarea sizes are gone until `TextareaSize` is exported (#90).
- Text lists `label()` and the heading variants; Alert's warning is amber; Modal no
  longer claims focus or keyboard handling (#86) and stays in the DOM when closed.
- Navigation: the routing setup uses `.routes(..)` and `outlet()`; Tabs render every
  panel; Tabs and Pagination say they bind no event yet (#85); Breadcrumb mentions client
  routing, `.external_links()` and the mobile collapse.
