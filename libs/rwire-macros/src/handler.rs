//! The `#[handler]` attribute macro.
//!
//! The expansion keeps the annotated function exactly as written — a plain,
//! directly callable function with its doc comments and other attributes —
//! and adds a generated registration item next to it, `<name>_spec()`, which
//! returns the [`rwire::HandlerSpec`] to bind at event sites:
//!
//! ```ignore
//! /// Bumps the counter. Callable directly from a unit test.
//! #[handler]
//! fn increment(state: &mut Counter) {
//!     state.count += 1;
//! }
//!
//! // expands to:
//! /// Bumps the counter. Callable directly from a unit test.
//! fn increment(state: &mut Counter) { state.count += 1; }
//! fn increment_spec() -> rwire::HandlerSpec { /* registration */ }
//!
//! el(El::Button).on(Ev::Click, increment_spec())   // bind the spec
//! increment(&mut counter);                           // or call the fn in a test
//! ```
//!
//! # Always re-render
//!
//! An analyzed body that names no field of the state yields an **empty**
//! `ChangeSet`, so nothing re-renders. When that analysis is wrong for a
//! handler — e.g. `fn refresh(_s: &mut S) { GLOBAL.reload() }`, whose side
//! effect must re-render every region of `S` anyway — annotate it with
//! `#[handler(always)]`: the `ChangeSet` is then `all()`, regardless of what
//! the body names. `always` overrides the analysis for the whole handler; any
//! other `#[handler(...)]` argument is a compile error.
//!
//! ```ignore
//! #[handler(always)]
//! fn refresh(_s: &mut S) {
//!     GLOBAL.reload();
//! }
//! ```

use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, FnArg, ItemFn, Type};

/// Attribute macro for handler functions.
///
/// The annotated function stays a plain function: it can be called directly
/// (e.g. from a unit test) and keeps its doc comments. Event bindings take the
/// generated `<name>_spec()` item instead, which returns the
/// [`rwire::HandlerSpec`] for the function.
///
/// The macro determines behavior based on the state's storage type and infers
/// which state fields the handler touches, so only renderers depending on
/// those fields re-render.
///
/// # Example (Memory State - single parameter)
///
/// ```ignore
/// #[derive(State, Default)]
/// struct Counter { count: i32 }
///
/// #[handler]
/// fn increment(state: &mut Counter) {
///     state.count += 1;
/// }
/// // `increment` stays callable as `increment(&mut counter)`;
/// // bind events with `increment_spec()`.
/// ```
///
/// # Example (Memory State - with EventContext)
///
/// ```ignore
/// #[derive(State, Default)]
/// struct TodoState { items: Vec<String> }
///
/// #[handler]
/// fn add_todo(state: &mut TodoState, ctx: &EventContext) {
///     if let Some(text) = ctx.text() {
///         state.items.push(text.to_string());
///     }
/// }
/// // bind events with `add_todo_spec()`.
/// ```
///
/// Parse the `#[handler(...)]` attribute: empty, or exactly `always` (an
/// explicit `ChangeSet::all()` override for the whole handler — the mirror of
/// `#[renderer(always)]`). Anything else is a compile error.
fn parse_attr(attr: proc_macro2::TokenStream) -> Result<bool, syn::Error> {
    if attr.is_empty() {
        return Ok(false);
    }
    let mut idents = attr.clone().into_iter().filter_map(|tt| match tt {
        proc_macro2::TokenTree::Ident(id) => Some(id),
        _ => None,
    });
    match (idents.next(), idents.next()) {
        (Some(id), None) if id == "always" => Ok(true),
        _ => Err(syn::Error::new_spanned(
            attr,
            "unsupported #[handler(...)] attribute; only `always` is supported",
        )),
    }
}

/// The `#[proc_macro_attribute]` shim itself must live at the crate root (a
/// stable-Rust restriction), so it parses and delegates here; `lib.rs` holds
/// the shim. `expand_item` is the testable core: it takes the parsed function.
pub fn expand(attr: TokenStream, item: TokenStream) -> TokenStream {
    let attr2 = proc_macro2::TokenStream::from(attr);
    let force_always = match parse_attr(attr2) {
        Ok(v) => v,
        Err(e) => return e.to_compile_error().into(),
    };
    let input = parse_macro_input!(item as ItemFn);
    TokenStream::from(expand_item(input, force_always))
}

/// Expand a parsed handler function: emit it unchanged plus the `<name>_spec()`
/// registration item. Split from [`expand`] so unit tests can call it without
/// the proc-macro bridge. `force_always` is the parsed `#[handler(always)]`:
/// it overrides the field analysis with `ChangeSet::all()`.
pub fn expand_item(input: ItemFn, force_always: bool) -> proc_macro2::TokenStream {
    let fn_name = &input.sig.ident;
    let spec_name = syn::Ident::new(&format!("{fn_name}_spec"), fn_name.span());
    let vis = &input.vis;
    let attrs = &input.attrs;
    let block = &input.block;

    // Check if this is a 2-parameter handler (state, ctx)
    let has_context_param = input.sig.inputs.len() == 2;

    // Extract the state type from the first parameter
    let (state_type, param_pat) = match input.sig.inputs.first() {
        Some(FnArg::Typed(pat_type)) => {
            // Extract the type from &mut T
            let ty = match pat_type.ty.as_ref() {
                Type::Reference(type_ref) => type_ref.elem.as_ref().clone(),
                other => other.clone(),
            };
            let pat = pat_type.pat.as_ref().clone();
            (ty, pat)
        }
        _ => {
            return syn::Error::new_spanned(
                &input.sig,
                "handler must take &mut State as first argument",
            )
            .to_compile_error();
        }
    };

    // The context parameter pattern, if present. Its type is re-emitted fully
    // qualified (`&rwire::EventContext`), so handlers compile without importing
    // `EventContext` — the same qualification the previous expansion applied.
    let ctx_param_pat = if has_context_param {
        match input.sig.inputs.iter().nth(1) {
            Some(FnArg::Typed(pat_type)) => Some(pat_type.pat.as_ref().clone()),
            _ => None,
        }
    } else {
        None
    };

    // Infer which state fields this handler touches so only renderers depending
    // on those fields re-render. An analyzed body yields exactly the fields it
    // names — including none, in which case the state was not touched through
    // the param and nothing re-renders (an empty ChangeSet). `ChangeSet::all()`
    // is reserved for opaque bodies (the state passed to a function, a method
    // call on it, captured in a closure, …) where we cannot tell what changed —
    // including a mutation hidden inside a macro's token stream
    // (write!(state.buf, …)): infer_accessed_fields' visit_macro scans macro
    // token streams and flags the param there as opaque, so that case arrives
    // here as `None`, not as an empty field set.
    //
    // `#[handler(always)]` overrides the analysis for the whole handler: the
    // ChangeSet is all() even when the body names no field (e.g.
    // `fn refresh(_s: &mut S) { GLOBAL.reload() }`, which must re-render every
    // region of S despite touching none of its fields).
    let changes_expr = if force_always {
        quote! { rwire::ChangeSet::all() }
    } else {
        let param_ident = match &param_pat {
            syn::Pat::Ident(pi) => Some(pi.ident.clone()),
            _ => None,
        };
        match param_ident
            .as_ref()
            .and_then(|p| crate::infer_accessed_fields(block, p))
        {
            Some(fields) => {
                let consts = crate::field_index_consts(&state_type, &fields);
                quote! { rwire::ChangeSet::from_fields(&[#(#consts),*]) }
            }
            None => quote! { rwire::ChangeSet::all() },
        }
    };

    // The parameter list of the plain function: the state parameter keeps its
    // pattern and type; a second parameter is the event context, re-emitted
    // fully qualified (`&rwire::EventContext`) so handlers compile without
    // importing `EventContext` — the qualification the previous expansion
    // applied to its inner function.
    let params = match (&ctx_param_pat, has_context_param) {
        (Some(ctx_pat), true) => {
            quote! { #param_pat: &mut #state_type, #ctx_pat: &rwire::EventContext }
        }
        _ => quote! { #param_pat: &mut #state_type },
    };

    // The annotated function is emitted as a plain function under its own name
    // (attributes included, so doc comments survive) — directly callable from
    // tests. The registration lives in the generated `<name>_spec()` item,
    // which refers to the function by name.
    let registration = if has_context_param {
        quote! {
            rwire::HandlerSpec::from_fn_with_context_and_changes::<#state_type>(#fn_name, CHANGES)
        }
    } else {
        quote! {
            rwire::HandlerSpec::from_fn_with_changes::<#state_type>(#fn_name, CHANGES)
        }
    };

    // The `<name>_spec()` item is the public binding API (event sites bind it),
    // so it is documented, not hidden: what it returns and how to bind it.
    let spec_doc = format!(
        "Returns the [`rwire::HandlerSpec`] for [`{fn_name}`] — bind it at event sites, \
         e.g. `.on(Ev::Click, {fn_name}_spec())`. The handler itself stays a plain fn, \
         directly callable as `{fn_name}(&mut state)` from tests."
    );

    let expanded = quote! {
        #(#attrs)* #vis fn #fn_name(#params) #block

        #[doc = #spec_doc]
        #vis fn #spec_name() -> rwire::HandlerSpec {
            const CHANGES: rwire::ChangeSet = #changes_expr;
            #registration
                .with_handler_id(rwire::stable_handler_id(module_path!(), stringify!(#fn_name)))
        }
    };

    expanded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand(src: proc_macro2::TokenStream) -> String {
        expand_with_attr(src, false)
    }

    fn expand_with_attr(src: proc_macro2::TokenStream, force_always: bool) -> String {
        let input: ItemFn = syn::parse2(src).unwrap();
        expand_item(input, force_always).to_string()
    }

    #[test]
    fn the_annotated_fn_stays_plain_and_callable() {
        let out = expand(quote::quote! {
            fn bump(state: &mut Counter) {
                state.n += 1;
            }
        });
        // The function itself is emitted with its original signature, so it can
        // be called directly: `bump(&mut counter)`.
        assert!(out.contains("fn bump ("), "{out}");
        assert!(
            out.contains("state : & mut Counter"),
            "the state parameter must survive verbatim: {out}"
        );
        // The old shape (a zero-arg fn returning the spec under the same name)
        // must be gone.
        assert!(!out.contains("fn bump ()"), "{out}");
        assert!(
            out.contains("fn bump_spec () -> rwire :: HandlerSpec"),
            "{out}"
        );
        // Registration moved to a generated item.
        assert!(
            out.contains("from_fn_with_changes :: < Counter > (bump , CHANGES)"),
            "{out}"
        );
    }

    #[test]
    fn doc_comments_and_other_attributes_survive() {
        let out = expand(quote::quote! {
            /// Bumps the counter.
            /// Second line of docs.
            #[allow(dead_code)]
            fn bump(state: &mut Counter) {
                state.n += 1;
            }
        });
        assert!(out.contains("# [doc = r\" Bumps the counter.\"]"), "{out}");
        assert!(
            out.contains("# [doc = r\" Second line of docs.\"]"),
            "{out}"
        );
        assert!(out.contains("# [allow (dead_code)]"), "{out}");
        // The docs sit on the plain fn, before its signature.
        let fn_pos = out.find("fn bump").unwrap();
        let doc_pos = out.find("Bumps the counter.").unwrap();
        assert!(doc_pos < fn_pos, "docs must precede the fn: {out}");
    }

    #[test]
    fn a_context_handler_registers_with_context_and_keeps_its_signature() {
        let out = expand(quote::quote! {
            fn on_change(state: &mut App, ctx: &EventContext) {
                state.text = ctx.text().unwrap_or_default().to_string();
            }
        });
        assert!(out.contains("fn on_change ("), "{out}");
        assert!(
            out.contains("ctx : & rwire :: EventContext"),
            "the ctx parameter must survive, fully qualified: {out}"
        );
        assert!(out.contains("fn on_change_spec ()"), "{out}");
        assert!(
            out.contains("from_fn_with_context_and_changes :: < App > (on_change , CHANGES)"),
            "{out}"
        );
    }

    #[test]
    fn the_handler_id_still_uses_module_path_and_fn_name() {
        let out = expand(quote::quote! {
            fn bump(state: &mut Counter) {
                state.n += 1;
            }
        });
        assert!(
            out.contains("stable_handler_id (module_path ! () , stringify ! (bump))"),
            "{out}"
        );
    }

    #[test]
    fn a_handler_without_a_state_param_is_rejected() {
        let out = expand(quote::quote! {
            fn bump() {}
        });
        assert!(
            out.contains("handler must take &mut State as first argument"),
            "{out}"
        );
    }

    #[test]
    fn an_analyzed_body_naming_no_field_yields_an_empty_changeset() {
        // The state param is never used: the analysis says "no field touched",
        // which must produce ChangeSet::from_fields(&[]) — an empty set, so
        // nothing re-renders — not all().
        let out = expand(quote::quote! {
            fn refresh(_state: &mut Counter) {
                log_something();
            }
        });
        assert!(
            out.contains("ChangeSet :: from_fields (& [])"),
            "an analyzed body with no field access must yield an empty ChangeSet: {out}"
        );
        assert!(!out.contains("ChangeSet :: all ()"), "{out}");
    }

    #[test]
    fn an_opaque_body_still_yields_all() {
        // A method call on the whole state cannot be analyzed field-by-field:
        // ChangeSet::all() stays reserved for that.
        let out = expand(quote::quote! {
            fn resize(state: &mut Counter) {
                state.resize(10);
            }
        });
        assert!(
            out.contains("ChangeSet :: all ()"),
            "an opaque body must keep ChangeSet::all(): {out}"
        );
        assert!(!out.contains("from_fields"), "{out}");
    }

    #[test]
    fn a_mutation_inside_a_macro_token_stream_yields_all() {
        // `write!(state.buf, …)` names `state` only inside the macro's token
        // stream, which the AST field analysis does not descend into — but
        // infer_accessed_fields' visit_macro scans those tokens and flags the
        // param as opaque, so the handler falls back to all() through the
        // `None` arm: an empty ChangeSet would re-render nothing despite the
        // mutation.
        let out = expand(quote::quote! {
            fn save(state: &mut App) {
                write!(state.buf, "hi").unwrap();
            }
        });
        assert!(
            out.contains("ChangeSet :: all ()"),
            "a param used inside a macro's tokens must fall back to all(): {out}"
        );
        assert!(!out.contains("from_fields"), "{out}");
    }

    #[test]
    fn an_always_handler_yields_all_even_when_no_field_is_named() {
        // `#[handler(always)]` overrides the analysis: the body names no field
        // (the param is unused), yet the ChangeSet must be all() — the
        // opt-out for handlers whose side effect re-renders everything.
        let out = expand_with_attr(
            quote::quote! {
                fn refresh(_state: &mut Counter) {
                    log_something();
                }
            },
            true,
        );
        assert!(
            out.contains("ChangeSet :: all ()"),
            "#[handler(always)] must yield ChangeSet::all(): {out}"
        );
        assert!(!out.contains("from_fields"), "{out}");
    }

    #[test]
    fn an_always_handler_still_emits_the_plain_fn_and_the_spec() {
        let out = expand_with_attr(
            quote::quote! {
                fn refresh(_state: &mut Counter) {
                    log_something();
                }
            },
            true,
        );
        assert!(out.contains("fn refresh ("), "{out}");
        assert!(
            out.contains("fn refresh_spec () -> rwire :: HandlerSpec"),
            "{out}"
        );
    }

    #[test]
    fn the_attr_parsing_accepts_only_always() {
        assert!(!parse_attr(quote::quote! {}).unwrap());
        assert!(parse_attr(quote::quote! { always }).unwrap());
        // Any other argument — or more than one — is a compile error.
        let err = parse_attr(quote::quote! { sometimes }).unwrap_err();
        assert!(
            err.to_string()
                .contains("unsupported #[handler(...)] attribute; only `always` is supported"),
            "{err}"
        );
        assert!(parse_attr(quote::quote! { always, always }).is_err());
        assert!(parse_attr(quote::quote! { 42 }).is_err());
    }

    #[test]
    fn a_param_named_only_in_a_string_literal_is_not_a_use() {
        // A bare string literal cannot use the param (implicit captures only
        // exist inside macro invocations, which visit_macro already flags),
        // so the analysis reports "no field touched" and the ChangeSet is
        // exactly empty — not all().
        let out = expand(quote::quote! {
            fn refresh(state: &mut Counter) {
                let _ = "state";
            }
        });
        assert!(
            out.contains("ChangeSet :: from_fields (& [])"),
            "a param named only inside a string literal is untouched: {out}"
        );
        assert!(!out.contains("ChangeSet :: all ()"), "{out}");
    }
}
