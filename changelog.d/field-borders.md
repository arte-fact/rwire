### Fixed: form fields have a visible border, and checkboxes show their invalid state

- New `St::BorderField` (`border-style:solid;border-color:var(--hf)`): `--hf` is the default
  border darkened or lightened until it reaches 3:1 (WCAG non-text contrast) on the app,
  subtle and surface grounds. Input, Select, Textarea, Checkbox, Radio and Switch use it for
  their resting border (1.1–1.7:1 before under Nord); decorative borders keep `BorderDefault`.
- New `St::BorderFieldInvalid` (`border-color:var(--q3)`, the theme's error ink, so it follows the
  palette and reads at 3:1 everywhere), after `BorderField` in code order: the six fields' invalid
  colour. Checkbox, Radio and Switch never showed their red invalid border: their 2px default
  border came later in token order and covered it. A hovered invalid field keeps its invalid
  colour (the hover border no longer applies to it).
- Textarea takes the theme's border width (`BorderWTheme`) like Input and Select.
