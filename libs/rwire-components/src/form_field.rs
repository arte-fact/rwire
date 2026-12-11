//! FormField component.
//!
//! Wraps form inputs with label, help text, and error messages.
//!
//! # Example
//!
//! ```ignore
//! use rwire_components::{FormField, Input};
//!
//! FormField::new()
//!     .label("Email")
//!     .input(Input::new().name("email").build())
//!     .help("We'll never share your email")
//!     .build()
//!
//! FormField::new()
//!     .label("Password")
//!     .input(Input::new().attr("type", "password").build())
//!     .error("Password must be at least 8 characters")
//!     .build()
//! ```

use rwire::attr_tokens::{At, Av};
use rwire::style_tokens::St;
use rwire::{el, El, ElementBuilder};
use std::borrow::Cow;

/// FormField wrapper builder.
#[derive(Clone, Default)]
pub struct FormField {
    label: Option<Cow<'static, str>>,
    input: Option<ElementBuilder>,
    help: Option<Cow<'static, str>>,
    error: Option<Cow<'static, str>>,
    required: bool,
    extra_class: Option<Cow<'static, str>>,
}

#[rwire::component]
impl FormField {
    /// Create a new form field.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the label text.
    pub fn label(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Set the input element (pre-built).
    pub fn input(mut self, input: ElementBuilder) -> Self {
        self.input = Some(input);
        self
    }

    /// Set help text.
    pub fn help(mut self, help: impl Into<Cow<'static, str>>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Set error message.
    pub fn error(mut self, error: impl Into<Cow<'static, str>>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// Set required state.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Add custom class.
    pub fn class(mut self, class: impl Into<Cow<'static, str>>) -> Self {
        self.extra_class = Some(class.into());
        self
    }

    /// Compute style tokens for the form field container.
    pub fn compute_tokens(&self) -> Vec<St> {
        vec![St::DisplayFlex, St::FlexCol, St::GapSm]
    }

    /// Build the form field into an ElementBuilder.
    pub fn build(self) -> ElementBuilder {
        // ID for input-label association: keep an explicit id on the input (stable
        // across re-renders, so the runtime can restore focus/value), else generate.
        // Without one, derive it from the input's name (unique within a form),
        // else from the label: stable across renders. Only a field with none of
        // them (or no ASCII letter or digit in them) gets a per-render id.
        let field_id = self
            .input
            .as_ref()
            .and_then(|i| i.element_id().map(str::to_string))
            .or_else(|| {
                self.input
                    .as_ref()
                    .and_then(|i| i.attr_value(At::Name))
                    .and_then(label_id)
            })
            .or_else(|| self.label.as_deref().and_then(label_id))
            .unwrap_or_else(|| rwire::builder::generate_element_id("field_"));
        let help_id = format!("{field_id}-help");
        let error_id = format!("{field_id}-error");

        let mut container = el(El::Div).st(self.compute_tokens());

        if let Some(ref extra) = self.extra_class {
            container = container.class(extra.as_ref());
        }

        // Add label if provided
        if let Some(label_text) = self.label {
            let mut label = el(El::Label)
                .st([St::TextSm, St::FontMedium, St::TextHigh])
                .at_str(At::For, &field_id)
                .text(&label_text);

            if self.required {
                label = label.append([el(El::Span).st([St::TextError]).text(" *")]);
            }

            container = container.append([label]);
        }

        // Add input if provided
        if let Some(mut input) = self.input {
            // Set ID on input for label association
            if input.element_id().is_none() {
                input = input.at_str(At::Id, &field_id);
            }
            let described_by: Vec<&str> = [
                self.help.as_ref().map(|_| help_id.as_str()),
                self.error.as_ref().map(|_| error_id.as_str()),
            ]
            .into_iter()
            .flatten()
            .collect();
            if !described_by.is_empty() && !input.has_attr(At::AriaDescribedby) {
                input = input.at_str(At::AriaDescribedby, &described_by.join(" "));
            }
            if self.error.is_some() && !input.has_attr(At::AriaInvalid) {
                input = input.at(At::AriaInvalid, Av::True);
            }
            if self.required && !input.has_attr(At::Required) {
                input = input.bool_attr(At::Required);
            }
            container = container.append([input]);
        }

        // Add help text if provided
        if let Some(help_text) = self.help {
            container = container.append([el(El::Div)
                .st([St::TextXs, St::TextMuted])
                .at_str(At::Id, &help_id)
                .text(&help_text)]);
        }

        // Add error message if provided
        if let Some(error_text) = self.error {
            container = container.append([el(El::Div)
                .st([St::TextXs, St::TextError])
                .at_str(At::Id, &error_id)
                .text(&error_text)]);
        }

        container
    }
}

/// `field-<slug>` of a name or label: lowercase ASCII letters and digits, runs
/// of anything else become one `-`. `None` when nothing is left (a label with
/// no ASCII letter or digit).
fn label_id(label: &str) -> Option<String> {
    let mut slug = String::new();
    for c in label.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    (!slug.is_empty()).then(|| format!("field-{slug}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_form_field_defaults() {
        let field = FormField::new();
        assert!(field.label.is_none());
        assert!(field.input.is_none());
        assert!(field.help.is_none());
        assert!(field.error.is_none());
    }

    #[test]
    fn test_form_field_tokens() {
        let field = FormField::new();
        let tokens = field.compute_tokens();
        assert!(tokens.contains(&St::DisplayFlex));
        assert!(tokens.contains(&St::FlexCol));
        assert!(tokens.contains(&St::GapSm));
    }
}
