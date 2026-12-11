//! Code component.
//!
//! Inline code and code blocks for documentation and code display.
//!
//! # Example
//!
//! ```ignore
//! use rwire_components::Code;
//!
//! // Inline code
//! Code::inline("let x = 42").build()
//!
//! // Code block
//! Code::block("fn main() {\n    println!(\"Hello\");\n}")
//!     .language("rust")
//!     .build()
//! ```

use rwire::style_tokens::St;
use rwire::{el, El, ElementBuilder};
use std::borrow::Cow;

/// Code display mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CodeMode {
    /// Inline code span
    #[default]
    Inline,
    /// Multi-line code block
    Block,
}

/// Code component builder.
#[derive(Clone, Debug, Default)]
pub struct Code {
    mode: CodeMode,
    content: Cow<'static, str>,
    language: Option<Cow<'static, str>>,
    extra_class: Option<Cow<'static, str>>,
}

#[rwire::component]
impl Code {
    /// Create an inline code element.
    pub fn inline(content: impl Into<Cow<'static, str>>) -> Self {
        Self {
            mode: CodeMode::Inline,
            content: content.into(),
            ..Self::default()
        }
    }

    /// Create a code block element.
    pub fn block(content: impl Into<Cow<'static, str>>) -> Self {
        Self {
            mode: CodeMode::Block,
            content: content.into(),
            ..Self::default()
        }
    }

    /// Set the language label (for code blocks).
    pub fn language(mut self, lang: impl Into<Cow<'static, str>>) -> Self {
        self.language = Some(lang.into());
        self
    }

    /// Add custom class.
    pub fn class(mut self, class: impl Into<Cow<'static, str>>) -> Self {
        self.extra_class = Some(class.into());
        self
    }

    /// Compute style tokens for inline code.
    pub fn compute_inline_tokens() -> Vec<St> {
        vec![
            St::FontMono,
            St::BgCode,
            St::TextSm,
            St::RoundedSm,
            St::PxXs,
            St::PyXs,
        ]
    }

    /// Build the code component into an ElementBuilder.
    pub fn build(self) -> ElementBuilder {
        match self.mode {
            CodeMode::Inline => {
                let mut code = el(El::Code)
                    .st(Self::compute_inline_tokens())
                    .text(&self.content);

                if let Some(ref extra) = self.extra_class {
                    code = code.class(extra.as_ref());
                }

                code
            }
            // The one code block of the library: the language, a copy button
            // and syntax highlighting, the same card as a Markdown fenced block.
            CodeMode::Block => {
                let mut block = crate::highlight_code(&self.content, self.language.as_deref());
                if let Some(ref extra) = self.extra_class {
                    block = block.class(extra.as_ref());
                }
                block
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #63 item 8: a code block is a named region that the keyboard can reach
    /// (it scrolls horizontally).
    #[test]
    fn a_code_block_is_a_labelled_focusable_region() {
        let html = Code::block("fn main() {}")
            .language("rust")
            .build()
            .to_static_html();
        let pre = html
            .find("<pre")
            .map(|at| &html[at..at + html[at..].find('>').unwrap_or(0)])
            .unwrap_or("");
        assert!(pre.contains(" role=\"region\""), "{pre}");
        assert!(pre.contains(" tabindex=\"0\""), "{pre}");
        assert!(pre.contains(" aria-label=\"Code (rust)\""), "{pre}");
    }

    #[test]
    fn test_code_inline() {
        let code = Code::inline("let x = 42");
        assert_eq!(code.mode, CodeMode::Inline);
        assert_eq!(code.content.as_ref(), "let x = 42");
    }

    #[test]
    fn test_code_block() {
        let code = Code::block("fn main() {}");
        assert_eq!(code.mode, CodeMode::Block);
    }

    #[test]
    fn test_code_inline_tokens() {
        let tokens = Code::compute_inline_tokens();
        assert!(tokens.contains(&St::FontMono));
        assert!(tokens.contains(&St::BgCode));
        assert!(tokens.contains(&St::TextSm));
        assert!(tokens.contains(&St::RoundedSm));
    }

    #[test]
    fn a_code_block_is_the_shared_card_with_a_copy_button() {
        let html = Code::block("fn main() {}")
            .language("rust")
            .build()
            .to_static_html();
        assert!(html.contains("data-copy=\"fn main() {}\""), "{html}");
        assert!(html.contains(">rust<"), "{html}");
        // Highlighted: the keyword is its own span.
        assert!(html.contains(">fn<"), "{html}");
    }

    #[test]
    fn test_code_with_language() {
        let code = Code::block("fn main() {}").language("rust");
        assert_eq!(code.language.as_deref(), Some("rust"));
    }
}
