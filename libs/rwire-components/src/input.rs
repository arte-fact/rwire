//! Input component.
//!
//! Text input with size variants and validation states.
//!
//! # Example
//!
//! ```ignore
//! use rwire_components::{Input, InputSize};
//!
//! Input::text()
//!     .placeholder("Enter your name")
//!     .name("username")
//!     .build()
//!
//! Input::password()
//!     .placeholder("Password")
//!     .required(true)
//!     .build()
//! ```

use rwire::attr_tokens::{At, Av};
use rwire::style_tokens::St;
use rwire::{el, El, ElementBuilder, Ev, HandlerSpec};
use std::borrow::Cow;

/// Input type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputType {
    #[default]
    Text,
    Password,
    Email,
    Number,
    Search,
    Tel,
    Url,
}

impl InputType {
    fn av(self) -> Av {
        match self {
            InputType::Text => Av::Text,
            InputType::Password => Av::Password,
            InputType::Email => Av::Email,
            InputType::Number => Av::Number,
            InputType::Search => Av::Search,
            InputType::Tel => Av::Tel,
            InputType::Url => Av::Url,
        }
    }
}

/// Input size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputSize {
    /// Small: 28px height
    Sm,
    /// Medium: 36px height (default)
    #[default]
    Md,
    /// Large: 44px height
    Lg,
}

/// Input builder.
#[derive(Clone, Debug, Default)]
pub struct Input {
    input_type: InputType,
    size: InputSize,
    placeholder: Option<Cow<'static, str>>,
    value: Option<Cow<'static, str>>,
    name: Option<Cow<'static, str>>,
    id: Option<Cow<'static, str>>,
    disabled: bool,
    readonly: bool,
    required: bool,
    invalid: bool,
    autocomplete: Option<Cow<'static, str>>,
    spellcheck: Option<bool>,
    min: Option<Cow<'static, str>>,
    max: Option<Cow<'static, str>>,
    step: Option<Cow<'static, str>>,
    pattern: Option<Cow<'static, str>>,
    maxlength: Option<u32>,
    autocapitalize: Option<Av>,
    autofocus: bool,
    extra_class: Option<Cow<'static, str>>,
}

#[rwire::component]
impl Input {
    /// Create a new text input.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a text input.
    pub fn text() -> Self {
        Self::new()
    }

    /// Create a password input.
    pub fn password() -> Self {
        Self::new().input_type(InputType::Password)
    }

    /// Create an email input.
    pub fn email() -> Self {
        Self::new().input_type(InputType::Email)
    }

    /// Create a number input.
    pub fn number() -> Self {
        Self::new().input_type(InputType::Number)
    }

    /// Create a search input.
    pub fn search() -> Self {
        Self::new().input_type(InputType::Search)
    }

    /// Set the input type.
    pub fn input_type(mut self, input_type: InputType) -> Self {
        self.input_type = input_type;
        self
    }

    /// Set the input size.
    pub fn size(mut self, size: InputSize) -> Self {
        self.size = size;
        self
    }

    /// Set placeholder text.
    pub fn placeholder(mut self, placeholder: impl Into<Cow<'static, str>>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Set initial value.
    pub fn value(mut self, value: impl Into<Cow<'static, str>>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Set the name attribute.
    pub fn name(mut self, name: impl Into<Cow<'static, str>>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Set the id attribute.
    pub fn id(mut self, id: impl Into<Cow<'static, str>>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Set disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set readonly state.
    pub fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    /// Set required state.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Set invalid state.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Add custom class.
    pub fn class(mut self, class: impl Into<Cow<'static, str>>) -> Self {
        self.extra_class = Some(class.into());
        self
    }

    /// Set the `autocomplete` attribute (e.g. `"off"`, `"username"`, `"current-password"`).
    pub fn autocomplete(mut self, value: impl Into<Cow<'static, str>>) -> Self {
        self.autocomplete = Some(value.into());
        self
    }

    /// Set the `spellcheck` attribute.
    pub fn spellcheck(mut self, on: bool) -> Self {
        self.spellcheck = Some(on);
        self
    }

    /// Maximum number of characters (`maxlength`).
    pub fn maxlength(mut self, n: u32) -> Self {
        self.maxlength = Some(n);
        self
    }

    /// Virtual-keyboard capitalisation (`autocapitalize`): `Av::Off`,
    /// `Av::Characters`, ...
    pub fn autocapitalize(mut self, mode: Av) -> Self {
        self.autocapitalize = Some(mode);
        self
    }

    /// Set the `min` attribute (for `number`/`range`/date inputs).
    pub fn min(mut self, min: impl Into<Cow<'static, str>>) -> Self {
        self.min = Some(min.into());
        self
    }

    /// Set the `max` attribute (for `number`/`range`/date inputs).
    pub fn max(mut self, max: impl Into<Cow<'static, str>>) -> Self {
        self.max = Some(max.into());
        self
    }

    /// Set the `step` attribute (for `number`/`range` inputs).
    pub fn step(mut self, step: impl Into<Cow<'static, str>>) -> Self {
        self.step = Some(step.into());
        self
    }

    /// Set the `pattern` attribute (a validation regex).
    pub fn pattern(mut self, pattern: impl Into<Cow<'static, str>>) -> Self {
        self.pattern = Some(pattern.into());
        self
    }

    /// Autofocus the input on mount.
    pub fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }

    // ========================================================================
    // Token computation
    // ========================================================================

    /// Compute style tokens for this input configuration.
    pub fn compute_tokens(&self) -> Vec<St> {
        let mut tokens = vec![
            St::DisplayBlock,
            St::WFull,
            St::TextSm,
            St::LeadingNormal,
            St::TextHigh,
            St::BgApp,
            St::BorderField,
            St::RoundedMd,
            St::TransTheme,
            St::BorderWTheme,
        ];

        match self.size {
            InputSize::Sm => {
                tokens.retain(|t| !matches!(t, St::TextSm));
                tokens.push(St::TextXs);
            }
            // The theme's density sets the default size's text (`--Qzt`).
            InputSize::Md => {
                tokens.retain(|t| *t != St::TextSm);
                tokens.push(St::TextControl);
            }
            InputSize::Lg => {
                tokens.retain(|t| !matches!(t, St::TextSm));
                tokens.push(St::TextBase);
            }
        }

        // Search field density (/app target): 13 px text, 8 px radius, .45rem .7rem
        // padding. The 44 px touch target comes from the theme's coarse-pointer
        // rule (`min-height:44px` on inputs), not from the input itself.
        // The radius stays `RoundedMd` (`--R2`: 8 px with studio).
        // On the surface, in the ordinary ink (the dense sidebar search).
        if self.input_type == InputType::Search && self.size == InputSize::Sm {
            tokens.retain(|t| !matches!(t, St::TextXs | St::TextHigh | St::BgApp));
            tokens.extend([St::TextSearchSm, St::TextDefault, St::BgSurface]);
        }

        if self.invalid {
            tokens.push(St::BorderFieldInvalid);
        }

        tokens
    }

    /// Compute size-specific style tokens.
    fn size_tokens(&self) -> Vec<St> {
        match self.size {
            InputSize::Sm => vec![St::H1_75rem, St::Py0, St::PxSm],
            InputSize::Md => vec![St::HControl, St::Py0, St::PxSp3],
            InputSize::Lg => vec![St::H2_75rem, St::Py0, St::PxMd],
        }
    }

    // ========================================================================
    // Build
    // ========================================================================

    /// Build the input into an ElementBuilder.
    pub fn build(self) -> ElementBuilder {
        let mut tokens = self.compute_tokens();
        tokens.extend(self.size_tokens());
        if self.input_type == InputType::Search && self.size == InputSize::Sm {
            // Its padding, inline and block apart so an app's `.st([St::PxMd])` wins;
            // its height comes from it (13 px × 1.5 + .45rem × 2 + the border:
            // 35.9 px), not from a fixed height.
            tokens.retain(|t| !matches!(t, St::PxSm | St::Py0 | St::H1_75rem));
            tokens.extend([St::PxSearchSm, St::PySearchSm]);
        }
        let mut builder = el(El::Input)
            .st(tokens)
            // The search placeholder is the faint ink (AA in both modes), apart
            // from the typed text; other inputs keep the soft ink.
            .placeholder_style([if self.input_type == InputType::Search {
                St::TextFaint
            } else {
                St::TextMuted
            }])
            .hover(if self.invalid {
                vec![]
            } else {
                vec![St::BorderEmphasis]
            })
            .focus([St::BorderPrimary, St::OutlineTheme])
            .at(At::Type, self.input_type.av());

        if self.disabled {
            builder = builder.disabled_style([
                St::Opacity50,
                St::CursorNotAllowed,
                St::PointerEventsNone,
            ]);
        }

        if let Some(ref placeholder) = self.placeholder {
            builder = builder.at_str(At::Placeholder, placeholder);
        }
        if let Some(ref value) = self.value {
            builder = builder.at_str(At::Value, value);
        }
        if let Some(ref name) = self.name {
            builder = builder.at_str(At::Name, name);
        }
        if let Some(ref id) = self.id {
            builder = builder.at_str(At::Id, id);
        }
        if self.disabled {
            builder = builder.bool_attr(At::Disabled);
        }
        if self.readonly {
            builder = builder.bool_attr(At::Readonly);
        }
        if self.required {
            builder = builder.bool_attr(At::Required);
        }
        if self.invalid {
            builder = builder.at(At::AriaInvalid, Av::True);
        }
        if let Some(ref autocomplete) = self.autocomplete {
            builder = builder.at_str(At::Autocomplete, autocomplete);
        }
        if let Some(spellcheck) = self.spellcheck {
            builder = builder.at(
                At::Spellcheck,
                if spellcheck { Av::True } else { Av::False },
            );
        }
        if let Some(ref min) = self.min {
            builder = builder.at_str(At::Min, min);
        }
        if let Some(ref max) = self.max {
            builder = builder.at_str(At::Max, max);
        }
        if let Some(n) = self.maxlength {
            builder = builder.at_str(At::Maxlength, &n.to_string());
        }
        if let Some(mode) = self.autocapitalize {
            builder = builder.at(At::Autocapitalize, mode);
        }
        if let Some(ref step) = self.step {
            builder = builder.at_str(At::Step, step);
        }
        if let Some(ref pattern) = self.pattern {
            builder = builder.at_str(At::Pattern, pattern);
        }
        if self.autofocus {
            builder = builder.bool_attr(At::Autofocus);
        }
        if let Some(ref extra) = self.extra_class {
            builder = builder.class(extra.as_ref());
        }

        builder
    }

    /// Build with input event handler.
    pub fn on_input(self, handler: HandlerSpec) -> ElementBuilder {
        self.build().on(Ev::Input, handler)
    }

    /// Build with debounced input event handler.
    ///
    /// The handler fires only after `delay_ms` milliseconds of inactivity.
    /// Useful for search inputs to reduce server round-trips.
    pub fn on_input_debounced(self, handler: HandlerSpec, delay_ms: u16) -> ElementBuilder {
        self.build().on_debounced(Ev::Input, handler, delay_ms)
    }

    /// Build with change event handler.
    pub fn on_change(self, handler: HandlerSpec) -> ElementBuilder {
        self.build().on(Ev::Change, handler)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_input_defaults() {
        let input = Input::new();
        assert_eq!(input.input_type, InputType::Text);
        assert_eq!(input.size, InputSize::Md);
    }

    #[test]
    fn test_input_default_tokens() {
        let input = Input::new();
        let tokens = input.compute_tokens();
        assert!(tokens.contains(&St::DisplayBlock));
        assert!(tokens.contains(&St::WFull));
        assert!(tokens.contains(&St::BgApp));
        assert!(tokens.contains(&St::BorderField));
    }

    #[test]
    fn test_input_small_tokens() {
        let input = Input::new().size(InputSize::Sm);
        let tokens = input.compute_tokens();
        assert!(tokens.contains(&St::TextXs));
        assert!(!tokens.contains(&St::TextSm));
    }

    #[test]
    fn test_search_small_follows_the_app_density() {
        let input = Input::search().size(InputSize::Sm);
        let tokens = input.compute_tokens();
        assert!(
            tokens.contains(&St::RoundedMd),
            "radius 8 with studio (--R2): {tokens:?}"
        );
        assert!(tokens.contains(&St::TextSearchSm), "13 px: {tokens:?}");
        let html = input.build().to_static_html();
        assert!(html.contains("type=\"search\""), "{html}");
        // Tokens only: no inline style (an app can still override with `.st()`).
        assert!(!html.contains(" style="), "{html}");
        let built = Input::search().size(InputSize::Sm).build();
        let utils = built.get_style_utils();
        for st in [St::PxSearchSm, St::PySearchSm, St::TextSearchSm] {
            assert!(utils.contains(&st.as_u16()), "{st:?}");
        }
        assert_eq!(St::PySearchSm.css(), "padding-block:.45rem");
        let over = built.st([St::PxMd]);
        assert!(over.get_style_utils().contains(&St::PxMd.as_u16()));
        assert!(
            !over.get_style_utils().contains(&St::PxSearchSm.as_u16()),
            "PxMd replaces it"
        );
    }

    /// The dense sidebar search: its height comes from its padding (no
    /// fixed height), on the surface, in the ordinary ink.
    #[test]
    fn the_small_search_matches_the_old_front() {
        let built = Input::search().size(InputSize::Sm).build();
        let utils = built.get_style_utils();
        for st in [
            St::BgSurface,
            St::TextDefault,
            St::LeadingNormal,
            St::BorderField,
        ] {
            assert!(utils.contains(&st.as_u16()), "{st:?}");
        }
        for st in [St::H1_75rem, St::HControl, St::BgApp, St::TextHigh] {
            assert!(!utils.contains(&st.as_u16()), "{st:?} must go");
        }
        // Other inputs keep theirs.
        let text = Input::text().size(InputSize::Sm).build();
        assert!(text.get_style_utils().contains(&St::H1_75rem.as_u16()));
    }

    /// The search placeholder is the faint ink (AA in both modes), not the
    /// soft ink, which is too close to the typed text in dark mode.
    #[test]
    fn the_search_placeholder_is_the_faint_ink() {
        let built = Input::search().size(InputSize::Sm).build();
        let placeholder: Vec<u16> = built
            .get_pseudo_groups()
            .iter()
            .flat_map(|(_, c)| c.iter().copied())
            .collect();
        assert!(
            placeholder.contains(&St::TextFaint.as_u16()),
            "{placeholder:?}"
        );
        assert!(
            !placeholder.contains(&St::TextMuted.as_u16()),
            "{placeholder:?}"
        );
    }

    #[test]
    fn test_input_invalid_tokens() {
        let input = Input::new().invalid(true);
        let tokens = input.compute_tokens();
        assert!(tokens.contains(&St::BorderFieldInvalid));
    }

    #[test]
    fn test_input_pseudo_groups() {
        let input = Input::new().build();
        let groups = input.get_pseudo_groups();
        assert!(!groups.is_empty());
    }

    #[test]
    fn an_invalid_field_keeps_its_invalid_border_on_hover() {
        let hover_borders = |built: &ElementBuilder| {
            built
                .get_pseudo_groups()
                .iter()
                .filter(|(pc, _)| *pc == 0x00) // Pc::Hover
                .flat_map(|(_, sts)| sts.iter().copied())
                .any(|st| st == St::BorderEmphasis.as_u16())
        };
        assert!(hover_borders(&Input::text().build()));
        assert!(!hover_borders(&Input::text().invalid(true).build()));
    }
}
