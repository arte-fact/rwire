### Fixed: form fields have a visible border, and checkboxes show their invalid state

- New `St::BorderField` (`border-style:solid;border-color:var(--hf)`): `--hf` is the default
  border darkened or lightened until it reaches 3:1 (WCAG non-text contrast) on the app,
  subtle and surface grounds. Input, Select, Textarea, Checkbox, Radio and Switch use it for
  their resting border (1.1–1.7:1 before under Nord); decorative borders keep `BorderDefault`.
- New `St::BorderFieldInvalid` (`border-color:var(--qb)`), after `BorderField` in code order: the
  six fields' invalid colour, at 3:1 on the app, subtle, surface and raised grounds in every
  theme. Light mode: the error ink (`--q3`). Dark mode: the palette's error red lightened in Oklch,
  its hue and chroma kept, only as far as 3:1 needs: a clear red (Nord: `#de7d84`), not the paler
  text ink. Checkbox, Radio and Switch never showed their invalid border: their 2px default border
  came later in token order and covered it. A hovered invalid field keeps its invalid colour.
- Textarea takes the theme's border width (`BorderWTheme`) like Input and Select.
