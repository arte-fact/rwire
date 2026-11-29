//! The `#[handler]` macro keeps the annotated function a plain, directly
//! callable function — doc comments and all — and generates a `<name>_spec()`
//! item next to it that carries the `HandlerSpec` to bind at event sites.
//!
//! These tests pin both halves: the fn is callable from an ordinary unit test,
//! and the generated `_spec()` item registers that same fn.

use rwire::{handler, stable_handler_id, EventContext, State};
use std::any::Any;

#[derive(State, Default)]
struct Counter {
    n: u32,
}

/// Bumps the counter. The doc comment must survive the macro.
#[handler]
fn bump(state: &mut Counter) {
    state.n += 1;
}

/// Sets the counter from the event text. Two-parameter handler.
#[handler]
fn set_from_text(state: &mut Counter, ctx: &EventContext) {
    if let Some(t) = ctx.text() {
        state.n = t.parse().unwrap_or(0);
    }
}

#[test]
fn a_handler_fn_is_callable_directly_from_a_unit_test() {
    let mut c = Counter::default();
    bump(&mut c);
    bump(&mut c);
    assert_eq!(
        c.n, 2,
        "the annotated fn is a plain fn: call it with its args"
    );
}

#[test]
fn a_context_handler_fn_is_callable_directly_too() {
    let mut c = Counter::default();
    let ctx = EventContext::from_text("41");
    set_from_text(&mut c, &ctx);
    assert_eq!(c.n, 41);
    let empty = EventContext::empty();
    set_from_text(&mut c, &empty);
    assert_eq!(c.n, 41, "no text payload leaves the state alone");
}

#[test]
fn the_generated_spec_item_registers_the_same_fn() {
    let spec = bump_spec();
    assert_ne!(spec.handler_id(), 0, "the macro still assigns a stable id");
    assert_eq!(
        spec.handler_id(),
        stable_handler_id(module_path!(), "bump"),
        "the id is still derived from module path + fn name"
    );

    // The spec's remote handler is the annotated fn itself: calling through the
    // spec mutates the state exactly like calling the fn directly.
    let mut c = Counter::default();
    spec.remote_handler
        .as_ref()
        .expect("a macro-generated spec carries the remote handler")
        .call(&mut c as &mut dyn Any);
    assert_eq!(c.n, 1);
}

#[test]
fn the_context_spec_registers_the_two_arg_fn() {
    let spec = set_from_text_spec();
    let mut c = Counter::default();
    let ctx = EventContext::from_text("7");
    spec.remote_handler
        .as_ref()
        .unwrap()
        .call_with_context(&mut c as &mut dyn Any, &ctx);
    assert_eq!(c.n, 7);
}

#[test]
fn the_spec_keeps_the_inferred_changeset() {
    // `bump` only touches `n`, so the macro must infer FIELD_N, not `all()`.
    let spec = bump_spec();
    assert!(
        !spec.changes.all_changed,
        "must not fall back to all(): {spec:?}"
    );
    assert_eq!(
        spec.changes.mask,
        1u64 << Counter::FIELD_N,
        "the inferred ChangeSet must be exactly FIELD_N: {spec:?}"
    );
}

/// A handler whose analyzed body touches no field of the state: the param is
/// never used, so nothing can have changed and nothing re-renders.
#[handler]
fn refresh(_state: &mut Counter) {
    // side effect only (logging, an outbox, …) — no state field touched
}

impl Counter {
    fn touch_nothing(&mut self) {}
}

/// A handler using the state opaquely (method call on the whole state):
/// the analysis cannot name fields, so all() is the safe over-approximation.
#[handler]
fn opaque(state: &mut Counter) {
    state.touch_nothing();
}

#[test]
fn a_body_naming_no_field_gets_an_empty_changeset() {
    let spec = refresh_spec();
    assert!(
        spec.changes.is_empty(),
        "an analyzed body with no field access must yield an empty ChangeSet: {spec:?}"
    );
    assert!(!spec.changes.all_changed);
    assert_eq!(spec.changes.mask, 0);
}

#[test]
fn an_opaque_body_keeps_all() {
    let spec = opaque_spec();
    assert!(
        spec.changes.all_changed,
        "an opaque body (method call on the state) must keep ChangeSet::all(): {spec:?}"
    );
}

#[derive(State, Default)]
struct Log {
    buf: Vec<u8>,
}

/// Mutates the state through a macro: `state` appears only inside `write!(…)`'s
/// token stream, which the field analysis cannot see, so the ChangeSet must
/// fall back to `all()` — an empty set would re-render nothing.
#[handler]
fn append(state: &mut Log) {
    use std::io::Write as _;
    write!(state.buf, "x").unwrap();
}

#[test]
fn a_macro_mutation_keeps_all() {
    let spec = append_spec();
    assert!(
        spec.changes.all_changed,
        "a handler mutating through write!(state.buf, …) must keep ChangeSet::all(): {spec:?}"
    );
}

struct Global;
static GLOBAL: Global = Global;
impl Global {
    fn reload(&self) {}
}

/// The opt-out for the empty ChangeSet: the body names no field of the state
/// (the side effect goes through a global), but every region of the state
/// must re-render anyway — `#[handler(always)]` makes the ChangeSet all().
#[handler(always)]
fn refresh_always(_state: &mut Counter) {
    GLOBAL.reload();
}

#[test]
fn a_handler_always_yields_all_even_when_no_field_is_named() {
    // Same shape as `refresh` above (no field named), but with the attribute:
    // without it the ChangeSet is empty, with it the ChangeSet is all().
    let without = refresh_spec();
    assert!(
        without.changes.is_empty(),
        "without the attribute the analyzed empty body yields an empty ChangeSet: {without:?}"
    );
    let spec = refresh_always_spec();
    assert!(
        spec.changes.all_changed,
        "#[handler(always)] must yield ChangeSet::all(): {spec:?}"
    );
    assert_eq!(spec.changes.mask, !0);
}
