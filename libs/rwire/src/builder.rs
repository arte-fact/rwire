//! Fluent builder API for constructing DOM elements with reactive synced regions.
//!
//! This module provides a high-level, ergonomic API for building DOM structures
//! that get compiled down to the binary opcode protocol.
//!
//! # Example
//!
//! ```ignore
//! use rwire::{el, El, Ev, State, handler, renderer};
//!
//! #[derive(State, Default)]
//! #[storage(memory)]
//! struct Counter {
//!     count: i32,
//! }
//!
//! fn build_counter() -> ElementBuilder {
//!     el(El::Div).class("counter").append([
//!         el(El::Button).text("-").on(Ev::Click, decrement),
//!         render_count(),
//!         el(El::Button).text("+").on(Ev::Click, increment),
//!     ])
//! }
//!
//! #[renderer]
//! fn render_count(state: &Counter) -> ElementBuilder {
//!     el(El::Span).text(&state.count.to_string())
//! }
//!
//! #[handler]
//! fn increment(state: &mut Counter) {
//!     state.count += 1;
//! }
//!
//! #[handler]
//! fn decrement(state: &mut Counter) {
//!     state.count -= 1;
//! }
//! ```

use bytes::{BufMut, Bytes, BytesMut};
use std::any::{Any, TypeId};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use crate::action::{Selector, Target};
use crate::attr_tokens::{At, Av};
use crate::item_ref::ItemRef;
use crate::protocol::encoder::{
    NAME_ATTR_KEY, NAME_ATTR_VALUE, NAME_ELEMENT, NAME_EVENT, NAME_STYLE_PROP, NAME_STYLE_VALUE,
};
use crate::protocol::opcodes::{
    ELEMENT_MAPPINGS, EVENT_MAPPINGS, MAP_DEF, STYLE_DEF, SVG_ELEMENT_CODES,
};
use crate::protocol::varint::write_varint;
use crate::protocol::{El, Ev, OpcodeBuffer};
use crate::state::{ChangeSet, HandlerFn, HandlerSpec, RendererDeps, State, StorageType};
use crate::style_tokens::StyleKey;

/// Encode a `STYLE_DEF` opcode block carrying complete CSS rule strings.
///
/// Format: `[STYLE_DEF, count_varint, (order_varint, rule_len_varint, rule_utf8){count}]`,
/// where `order` is the rule's place in the stylesheet (the runtime inserts it there).
fn encode_style_def(rules: &[(u32, String)]) -> BytesMut {
    let mut buf = BytesMut::new();
    buf.put_u8(STYLE_DEF);
    write_varint(&mut buf, rules.len() as u32);
    for (order, rule) in rules {
        write_varint(&mut buf, *order);
        write_varint(&mut buf, rule.len() as u32);
        buf.put_slice(rule.as_bytes());
    }
    buf
}

/// HTML void elements: emitted with no closing tag and no children.
fn is_void_element(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "source"
            | "track"
            | "wbr"
    )
}

fn push_attr_escaped(out: &mut String, value: &str) {
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
}

/// The text of a raw-text element (`<style>`, `<script>`): not
/// entity-escaped (CSS such as `a>b` must survive), only kept from closing the
/// element early: `</` becomes `<\\/`. In a `<script>`, `<!--` also becomes
/// `<\\!--` (the same string to JavaScript), so the text cannot put the HTML
/// parser in its "script data escaped" state, where a `<script>` in the text
/// would keep the element open past its `</script>`. A `<style>` has no such
/// state, and in CSS `<\\!--` would not read as `<!--` outside a string: it is
/// left as is.
fn push_raw_text(out: &mut String, tag: &str, text: &str) {
    let text = text.replace("</", "<\\/");
    if tag == "script" {
        out.push_str(&text.replace("<!--", "<\\!--"));
    } else {
        out.push_str(&text);
    }
}

fn push_text_escaped(out: &mut String, value: &str) {
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
}

/// Add `new` to an element's utility tokens, last one winning: the tokens
/// whose properties `new` sets again, all of them, are dropped (see
/// [`ElementBuilder::st`]). Returns the earlier tokens that keep part of
/// `new`'s properties from it (partial overlap, higher code).
fn merge_style_util(
    utils: &mut Vec<u16>,
    new: crate::style_tokens::St,
) -> Vec<crate::style_tokens::St> {
    use crate::style_tokens::St;
    let code = new.as_u16();
    let covers = new.longhands();
    let mut loses_to = Vec::new();
    utils.retain(|&old| {
        if old == code {
            return false;
        }
        let Ok(old_token) = St::try_from(old) else {
            return true;
        };
        let props = old_token.longhands();
        if props.is_empty() || covers.is_empty() {
            return true;
        }
        if props.iter().all(|p| covers.contains(p)) {
            return false;
        }
        // Partial overlap: the stylesheet gives the shared properties to the
        // higher code. Only a later call that loses is worth a report.
        if old > code && props.iter().any(|p| covers.contains(p)) {
            loses_to.push(old_token);
        }
        true
    });
    utils.push(code);
    loses_to
}

/// A later token that loses part of its properties to an earlier one (the
/// earlier has the higher code, so its rule comes later in the stylesheet).
/// Reported once per pair, in debug builds only.
#[cfg(debug_assertions)]
fn report_partial_override(old: crate::style_tokens::St, new: crate::style_tokens::St) {
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashSet<(u16, u16)>>> = OnceLock::new();
    let first = SEEN
        .get_or_init(Default::default)
        .lock()
        .map(|mut seen| seen.insert((old.as_u16(), new.as_u16())))
        .unwrap_or(false);
    if first {
        let shared: Vec<&str> = old
            .longhands()
            .iter()
            .filter(|p| new.longhands().contains(p))
            .copied()
            .collect();
        eprintln!(
            "rwire: st([{new:?}]) loses {} to the earlier St::{old:?}: utility rules \
             apply in token code order, not call order, and {old:?} sets them too. \
             Use tokens that do not overlap.",
            shared.join(", ")
        );
    }
    PARTIAL_OVERRIDES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(not(debug_assertions))]
fn report_partial_override(_old: crate::style_tokens::St, _new: crate::style_tokens::St) {}

/// How many partial overrides debug builds have reported (tests).
#[cfg(debug_assertions)]
#[doc(hidden)]
pub static PARTIAL_OVERRIDES: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

/// Build the `STYLE_DEF` prefix for class-referenced rules in `referenced` that
/// this connection (`sent`) has not yet received, marking them sent.
///
/// Returns empty bytes when there is nothing new. Prepend the result to a batch's
/// body so each rule lands before (or with) the node that uses it. Used for both
/// the initial DOM and every incremental update — see
/// `docs/archive/tree-shaking-redesign.md` (Phase 2).
pub fn style_def_prefix(referenced: &BTreeSet<StyleKey>, sent: &mut HashSet<StyleKey>) -> BytesMut {
    let mut new_rules: Vec<(u32, String)> = Vec::new();
    for &key in referenced {
        // `insert` returns true the first time this connection sees the key.
        if sent.insert(key) {
            if let Some(rule) = key.to_css_rule() {
                new_rules.push((key.sheet_order(), rule));
            }
        }
    }
    if new_rules.is_empty() {
        return BytesMut::new();
    }
    encode_style_def(&new_rules)
}

/// Prepend a (possibly empty) lazy-delivery prefix to a body buffer.
fn prepend(prefix: BytesMut, body: Bytes) -> Bytes {
    if prefix.is_empty() {
        return body;
    }
    let mut out = prefix;
    out.extend_from_slice(&body);
    out.freeze()
}

/// Encode a `MAP_DEF` opcode block carrying `(kind, code, name)` entries.
///
/// Format: `[MAP_DEF, count_varint, (kind_u8, code_u8, name_len_varint, name_utf8){count}]`.
fn encode_map_def(entries: &[(u8, u8, &'static str)]) -> BytesMut {
    let mut buf = BytesMut::new();
    buf.put_u8(MAP_DEF);
    write_varint(&mut buf, entries.len() as u32);
    for &(kind, code, name) in entries {
        buf.put_u8(kind);
        buf.put_u8(code);
        write_varint(&mut buf, name.len() as u32);
        buf.put_slice(name.as_bytes());
    }
    buf
}

/// Look up the wire name for a `(category, code)` name-map reference.
fn name_for(category: u8, code: u8) -> Option<&'static str> {
    use crate::attr_tokens::{AT_MAPPINGS, AV_MAPPINGS};
    use crate::style_tokens::{PROP_MAPPINGS, VALUE_MAPPINGS};
    let table: &[(u8, &str)] = match category {
        NAME_ELEMENT => ELEMENT_MAPPINGS,
        NAME_EVENT => EVENT_MAPPINGS,
        NAME_ATTR_KEY => AT_MAPPINGS,
        NAME_ATTR_VALUE => AV_MAPPINGS,
        NAME_STYLE_PROP => PROP_MAPPINGS,
        NAME_STYLE_VALUE => VALUE_MAPPINGS,
        _ => return None,
    };
    table.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

/// Build the `MAP_DEF` prefix for `(category, code)` name references in `referenced`
/// that this connection (`sent`) has not yet received, marking them sent.
///
/// Mirrors [`style_def_prefix`] for the lazy delivery of element/event/attribute/
/// style-token names: the capsule ships empty maps and each name arrives the first time
/// its code is referenced. SVG element codes are emitted with wire `kind` 6, so the client
/// sets both `E[code]` and `SE[code]=1`. Returns empty bytes when there is nothing new.
/// `MOD_DEF` bytes for the lazy runtime-extension names this message references.
/// No per-connection tracking: the runtime's page-level import set makes
/// re-hints idempotent, and a hint is ~7 bytes. Empty when nothing referenced.
pub fn mod_def_prefix(referenced: &BTreeSet<&'static str>) -> BytesMut {
    if referenced.is_empty() {
        return BytesMut::new();
    }
    let mut out = BytesMut::new();
    out.put_u8(crate::protocol::opcodes::MOD_DEF);
    crate::protocol::varint::write_varint(&mut out, referenced.len() as u32);
    for name in referenced {
        crate::protocol::varint::write_varint(&mut out, name.len() as u32);
        out.extend_from_slice(name.as_bytes());
    }
    out
}

pub fn map_def_prefix(referenced: &BTreeSet<(u8, u8)>, sent: &mut HashSet<(u8, u8)>) -> BytesMut {
    let mut new_entries: Vec<(u8, u8, &'static str)> = Vec::new();
    for &(category, code) in referenced {
        // `insert` returns true the first time this connection sees the (category, code).
        if sent.insert((category, code)) {
            if let Some(name) = name_for(category, code) {
                let kind = if category == NAME_ELEMENT && SVG_ELEMENT_CODES.contains(&code) {
                    6
                } else {
                    category
                };
                new_entries.push((kind, code, name));
            }
        }
    }
    if new_entries.is_empty() {
        return BytesMut::new();
    }
    encode_map_def(&new_entries)
}

/// A per-connection set of already-delivered `(category, code)` name entries (`MAP_DEF`).
pub type SentMaps<'a> = Option<&'a mut HashSet<(u8, u8)>>;

/// A typed attribute: enum key + enum value, enum key + symbol value, or bool attr.
#[derive(Clone, Debug)]
pub enum TypedAttr {
    /// Enum key + enum value (SET_ATTR_ENUM: 4 bytes)
    Enum(At, Av),
    /// Boolean attribute, presence-only (SET_ATTR_BOOL: 3 bytes)
    Bool(At),
    /// Enum key + string value (SET_ATTR_KEY_SYM: 4-5 bytes)
    KeySym(At, String),
}

/// Global counter for generating unique element IDs.
static NEXT_ELEMENT_ID: AtomicU32 = AtomicU32::new(0);

/// Generate a unique element ID with the given prefix.
///
/// Used for form element associations (label ↔ input).
///
/// # Example
///
/// ```ignore
/// let id = generate_element_id("field_");
/// el(El::Label).attr("for", &id)
/// el(El::Input).attr("id", &id)
/// ```
pub fn generate_element_id(prefix: &str) -> String {
    let id = NEXT_ELEMENT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{}{}", prefix, id)
}

/// Extract all synced renderers from an element tree recursively.
///
/// This is used during capsule generation to discover all renderer types
/// so we can create default state instances for proper tree walking during
/// symbol collection.
///
/// Returns a vector of cloned renderers found in the tree.
pub fn extract_renderers(el: &ElementBuilder) -> Vec<Box<dyn SyncedRenderer>> {
    let mut renderers = Vec::new();

    // Check if this element has a synced renderer
    if let Some(renderer) = &el.synced {
        renderers.push(renderer.clone_box());
    }

    // Recursively extract from children
    for child in &el.children {
        renderers.extend(extract_renderers(child));
    }

    renderers
}

/// Whether `root` contains a synced region matching `found`, including regions that
/// only appear in another region's output: like a connection's discovery pass, each
/// region is rendered with its default state and its output searched in turn (to a
/// bounded depth, so a self-nesting renderer cannot loop).
pub(crate) fn tree_has_region(
    root: &ElementBuilder,
    found: &dyn Fn(&dyn SyncedRenderer) -> bool,
) -> bool {
    const MAX_NESTING: usize = 32;
    fn walk(
        el: &ElementBuilder,
        found: &dyn Fn(&dyn SyncedRenderer) -> bool,
        depth: usize,
    ) -> bool {
        if let Some(renderer) = &el.synced {
            if found(renderer.as_ref()) {
                return true;
            }
            if depth < MAX_NESTING {
                let rendered = render_with_default_states(renderer.as_ref());
                if rendered.is_some_and(|out| walk(&out, found, depth + 1)) {
                    return true;
                }
            }
        }
        el.children.iter().any(|child| walk(child, found, depth))
    }
    walk(root, found, 0)
}

/// Render a region with a default instance of every read it declares (the
/// discovery pass renders regions this way). `None` when a read has no default.
pub(crate) fn render_with_default_states(renderer: &dyn SyncedRenderer) -> Option<ElementBuilder> {
    let mut defaults: HashMap<TypeId, Box<dyn Any + Send + Sync>> = HashMap::new();
    for read in renderer.reads() {
        if let Some(default) = renderer.default_state_for(read.type_id) {
            defaults.insert(read.type_id, default);
        }
    }
    let lookup = |type_id: TypeId| {
        defaults
            .get(&type_id)
            .map(|state| as_dyn_any(state.as_ref()))
    };
    renderer.render_with_states(&lookup)
}

/// Create a new element builder.
///
/// # Example
///
/// ```ignore
/// use rwire::{el, El};
///
/// let button = el(El::Button).text("Click me").class("primary");
/// ```
pub fn el(el_type: El) -> ElementBuilder {
    ElementBuilder::new(el_type)
}

/// Trait for type-erased synced renderers.
///
/// This trait allows renderers to be stored and invoked without knowing
/// the concrete state type at compile time.
/// A stable per-sibling identity for keyed morphing (see [`ElementBuilder::key`]).
/// Strings hash with FNV-1a (32-bit); integers use their value (folded to 32
/// bits) — distinct ids stay distinct.
pub trait ElementKey {
    fn key_code(&self) -> u32;
}

fn fnv1a32(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811C_9DC5;
    for &b in bytes {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

impl ElementKey for &str {
    fn key_code(&self) -> u32 {
        fnv1a32(self.as_bytes())
    }
}
impl ElementKey for String {
    fn key_code(&self) -> u32 {
        fnv1a32(self.as_bytes())
    }
}
impl ElementKey for u32 {
    fn key_code(&self) -> u32 {
        *self
    }
}
impl ElementKey for u64 {
    fn key_code(&self) -> u32 {
        (*self ^ (*self >> 32)) as u32
    }
}
impl ElementKey for usize {
    fn key_code(&self) -> u32 {
        (*self as u64).key_code()
    }
}

/// For a static render: the state a synced region renders one of its reads
/// from, given that read (`None`: the read's default).
///
/// Passed to [`ElementBuilder::to_static_html_and_styles`]. Match on
/// [`Read::type_id`] to decide which read gets which state:
///
/// ```ignore
/// let state = Counter { n: 42 };
/// let state_for = |r: &Read| -> Option<&dyn Any> {
///     if r.type_id == TypeId::of::<Counter>() { Some(&state as &dyn Any) } else { None }
/// };
/// let (html, keys) = tree.to_static_html_and_styles(&state_for);
/// ```
pub type StaticStates<'a> = dyn Fn(&Read) -> Option<&'a dyn Any> + 'a;

/// One state a synced region reads: its type, where that state lives (so the
/// connection can resolve it and subscribe to its cache key), and the field
/// mask the renderer depends on for it.
///
/// A single-state region has exactly one read — the primary type
/// ([`SyncedRenderer::state_type_id`]); a multi-state region (a `#[renderer]`
/// with several `&State` parameters) has one per parameter, in order.
#[derive(Clone, Debug)]
pub struct Read {
    /// The state type this read resolves.
    pub type_id: TypeId,
    /// Where that state lives (per-connection memory, or the shared/persisted cache).
    pub storage: StorageType,
    /// Cache-key base for shared/persisted state (the State `TABLE_NAME`).
    pub table: Option<&'static str>,
    /// The fields of this state the renderer reads.
    pub deps: RendererDeps,
}

impl Read {
    /// The read of a `#[renderer]` parameter `&S`, with `deps` the parameter's
    /// field mask.
    pub fn new<S: State>(deps: RendererDeps) -> Self {
        Self {
            type_id: TypeId::of::<S>(),
            storage: S::STORAGE_TYPE,
            table: if S::TABLE_NAME.is_empty() {
                None
            } else {
                Some(S::TABLE_NAME)
            },
            deps,
        }
    }
}

/// Resolves one of a renderer's reads at render time: the state for `type_id`,
/// or `None` when the connection does not hold it (a missing state makes the
/// render return `None`, as a missing single state does today).
pub type StateLookup<'a> = dyn Fn(TypeId) -> Option<&'a dyn Any> + 'a;

fn as_dyn_any(state: &(dyn Any + Send + Sync)) -> &dyn Any {
    state
}

/// A [`StateLookup`] over a connection's state map.
pub(crate) fn state_lookup<'m>(
    states: &'m HashMap<TypeId, &(dyn Any + Send + Sync)>,
) -> impl Fn(TypeId) -> Option<&'m dyn Any> + 'm {
    move |type_id| states.get(&type_id).copied().map(as_dyn_any)
}

/// A one-entry [`StateLookup`] holding only the single state the single-state
/// entry points (`collect_symbols` / `emit`) were given, keyed by its TypeId:
/// every read of that type resolves to it, every other read stays unresolved.
fn single_state_lookup<'a>(state: &'a dyn Any) -> impl Fn(TypeId) -> Option<&'a dyn Any> + 'a {
    move |type_id| (type_id == state.type_id()).then_some(state)
}

/// Render `renderer` in an update pass: every read resolves from the pass's
/// state map or, when the type is missing from it (a region discovered mid-pass
/// may read a memory state never seeded), from a fresh default of that read.
/// A read that cannot be resolved at all makes the render return `None`.
/// `reads` is the renderer's read list (the region's cached reads, so the hot
/// pass does not re-allocate it).
fn render_in_pass(
    renderer: &dyn SyncedRenderer,
    reads: &[Read],
    states: &HashMap<TypeId, &(dyn Any + Send + Sync)>,
) -> Option<ElementBuilder> {
    let mut defaults: Vec<(TypeId, Box<dyn Any + Send + Sync>)> = Vec::new();
    for read in reads {
        if !states.contains_key(&read.type_id) {
            if let Some(default) = renderer.default_state_for(read.type_id) {
                defaults.push((read.type_id, default));
            }
        }
    }
    let lookup = |type_id: TypeId| {
        states.get(&type_id).copied().map(as_dyn_any).or_else(|| {
            defaults
                .iter()
                .find(|(tid, _)| *tid == type_id)
                .map(|(_, default)| as_dyn_any(default.as_ref()))
        })
    };
    renderer.render_with_states(&lookup)
}

pub trait SyncedRenderer: Send + Sync {
    /// Render with the given state, returning a new ElementBuilder.
    ///
    /// This is the single-state entry point: it supplies the primary read only.
    /// A renderer that reads several states renders through
    /// [`Self::render_with_states`] instead.
    fn render_with_state(&self, state: &dyn Any) -> Option<ElementBuilder>;
    /// Render resolving every read through `states`. A read `states` cannot
    /// resolve makes the whole render return `None`. Default: the primary
    /// (first) read, via [`Self::render_with_state`].
    fn render_with_states<'a>(
        &self,
        states: &dyn Fn(TypeId) -> Option<&'a dyn Any>,
    ) -> Option<ElementBuilder> {
        let reads = self.reads();
        let read = reads.first()?;
        states(read.type_id).and_then(|state| self.render_with_state(state))
    }
    /// Clone this renderer into a boxed trait object.
    fn clone_box(&self) -> Box<dyn SyncedRenderer>;
    /// Every state this renderer reads; the first is the primary type.
    ///
    /// Default: the single read of the existing one-state API, derived from
    /// [`Self::state_type_id`], [`Self::storage_type`], [`Self::table_name`]
    /// and [`Self::deps`]. Renderers over several states override it.
    fn reads(&self) -> Vec<Read> {
        vec![Read {
            type_id: self.state_type_id(),
            storage: self.storage_type(),
            table: self.table_name(),
            deps: self.deps(),
        }]
    }
    /// Get the TypeId of the state type this renderer expects (the primary read).
    fn state_type_id(&self) -> TypeId;
    /// Create a default state instance for this renderer's state type.
    fn create_default_state(&self) -> Box<dyn Any + Send + Sync>;
    /// A default instance for one of this renderer's read types (discovery and
    /// SSR fallbacks). Default: the primary read only.
    fn default_state_for(&self, type_id: TypeId) -> Option<Box<dyn Any + Send + Sync>> {
        (type_id == self.state_type_id()).then(|| self.create_default_state())
    }
    /// Storage class of this renderer's state (default: memory).
    fn storage_type(&self) -> StorageType {
        StorageType::Memory
    }
    /// Cache-key base for shared/persisted state (default: none).
    fn table_name(&self) -> Option<&'static str> {
        None
    }
    /// Get the dependency information for this renderer.
    fn deps(&self) -> RendererDeps;
    /// A stable identity for this region, when one exists (e.g. an action reflector's
    /// `(handler_id, param)` key). When a parent region re-renders, a nested region carrying an
    /// identity is matched to its previous wire id **by identity**; identity-less regions match
    /// positionally per state type. Without this, same-typed siblings (every action reflector is
    /// `Actions`-typed) swap ids whenever the parent's set of them changes — the morph then
    /// preserves a live span with the *wrong* content in the *wrong* slot.
    fn identity(&self) -> Option<u64> {
        None
    }
    /// An optional human-readable name for this region, printed by `RWIRE_TRACE`
    /// (e.g. `[rwire-trace] se=3 (agent_window) RENDER`). The `#[renderer]` macro
    /// names the region after its function; see [`ElementBuilder::with_name`].
    fn name(&self) -> Option<&'static str> {
        None
    }
    /// Whether this region is the router's [`outlet`](crate::router::outlet). Only the
    /// built-in outlet answers `true`; the server checks at startup that an app which
    /// registers a `Router` has one.
    fn is_outlet(&self) -> bool {
        false
    }
}

/// Implementation of SyncedRenderer for a specific state type.
struct SyncedRendererImpl<S: Default + Send + Sync + 'static> {
    render: Arc<dyn Fn(&S) -> ElementBuilder + Send + Sync>,
    deps: RendererDeps,
    /// Storage class of S, so the connection can resolve where its state lives
    /// (per-connection vs shared/persisted cache) even with no handler present.
    storage_type: StorageType,
    /// Cache-key base for shared/persisted state (the State `TABLE_NAME`).
    table_name: Option<&'static str>,
}

impl<S: Default + Send + Sync + 'static> SyncedRenderer for SyncedRendererImpl<S> {
    fn render_with_state(&self, state: &dyn Any) -> Option<ElementBuilder> {
        state.downcast_ref::<S>().map(|s| (self.render)(s))
    }

    fn clone_box(&self) -> Box<dyn SyncedRenderer> {
        Box::new(SyncedRendererImpl {
            render: Arc::clone(&self.render),
            deps: self.deps,
            storage_type: self.storage_type,
            table_name: self.table_name,
        })
    }

    fn state_type_id(&self) -> TypeId {
        TypeId::of::<S>()
    }

    fn create_default_state(&self) -> Box<dyn Any + Send + Sync> {
        Box::new(S::default())
    }

    fn storage_type(&self) -> StorageType {
        self.storage_type
    }

    fn table_name(&self) -> Option<&'static str> {
        self.table_name
    }

    fn deps(&self) -> RendererDeps {
        self.deps
    }
}

impl Clone for Box<dyn SyncedRenderer> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// A [`SyncedRenderer`] wrapper that attaches a stable identity to a region —
/// see [`ElementBuilder::with_identity`]. Everything delegates to the inner
/// renderer; only `identity()` is overridden.
struct IdentityRenderer {
    inner: Box<dyn SyncedRenderer>,
    identity: u64,
}

impl SyncedRenderer for IdentityRenderer {
    fn render_with_state(&self, state: &dyn Any) -> Option<ElementBuilder> {
        self.inner.render_with_state(state)
    }
    fn render_with_states<'a>(
        &self,
        states: &dyn Fn(TypeId) -> Option<&'a dyn Any>,
    ) -> Option<ElementBuilder> {
        self.inner.render_with_states(states)
    }
    fn clone_box(&self) -> Box<dyn SyncedRenderer> {
        Box::new(IdentityRenderer {
            inner: self.inner.clone_box(),
            identity: self.identity,
        })
    }
    fn reads(&self) -> Vec<Read> {
        self.inner.reads()
    }
    fn state_type_id(&self) -> TypeId {
        self.inner.state_type_id()
    }
    fn create_default_state(&self) -> Box<dyn Any + Send + Sync> {
        self.inner.create_default_state()
    }
    fn default_state_for(&self, type_id: TypeId) -> Option<Box<dyn Any + Send + Sync>> {
        self.inner.default_state_for(type_id)
    }
    fn storage_type(&self) -> StorageType {
        self.inner.storage_type()
    }
    fn table_name(&self) -> Option<&'static str> {
        self.inner.table_name()
    }
    fn deps(&self) -> RendererDeps {
        self.inner.deps()
    }
    fn identity(&self) -> Option<u64> {
        Some(self.identity)
    }
    fn name(&self) -> Option<&'static str> {
        self.inner.name()
    }
    fn is_outlet(&self) -> bool {
        self.inner.is_outlet()
    }
}

/// The boxed render closure of a multi-state region: it receives the state
/// lookup and returns the rendered content (or `None` when a read is missing).
/// The lookup is borrowed for `'x` and resolves states living `'a`.
type MultiRenderFn = dyn for<'x, 'a> Fn(&'x (dyn Fn(TypeId) -> Option<&'a dyn Any> + 'x)) -> Option<ElementBuilder>
    + Send
    + Sync;

/// A [`Read`] plus a default-state factory for it, used by the discovery and
/// SSR fallbacks. What the `#[renderer]` macro emits one of, per `&State`
/// parameter.
pub struct ReadSpec {
    read: Read,
    default: Arc<dyn Fn() -> Box<dyn Any + Send + Sync> + Send + Sync>,
}

impl ReadSpec {
    /// The read of a `#[renderer]` parameter `&S`, with `deps` the parameter's
    /// field mask, and `S::default()` as the fallback state.
    pub fn new<S: State + Default>(deps: RendererDeps) -> Self {
        Self {
            read: Read::new::<S>(deps),
            default: Arc::new(|| Box::new(S::default()) as Box<dyn Any + Send + Sync>),
        }
    }
}

/// Implementation of [`SyncedRenderer`] for a region reading several states
/// (what the `#[renderer]` macro emits for N `&State` parameters).
struct MultiStateRenderer {
    specs: Vec<ReadSpec>,
    render: Arc<MultiRenderFn>,
}

impl SyncedRenderer for MultiStateRenderer {
    fn render_with_state(&self, state: &dyn Any) -> Option<ElementBuilder> {
        // The single-state entry point supplies the primary read only; the
        // other reads stay unresolved, so the render returns `None`.
        let primary = self.specs.first()?.read.type_id;
        let lookup = |type_id: TypeId| {
            if type_id == primary {
                Some(state)
            } else {
                None
            }
        };
        self.render_with_states(&lookup)
    }

    fn render_with_states<'a>(
        &self,
        states: &dyn Fn(TypeId) -> Option<&'a dyn Any>,
    ) -> Option<ElementBuilder> {
        (self.render)(states)
    }

    fn clone_box(&self) -> Box<dyn SyncedRenderer> {
        Box::new(MultiStateRenderer {
            specs: self
                .specs
                .iter()
                .map(|spec| ReadSpec {
                    read: spec.read.clone(),
                    default: Arc::clone(&spec.default),
                })
                .collect(),
            render: Arc::clone(&self.render),
        })
    }

    fn reads(&self) -> Vec<Read> {
        self.specs.iter().map(|spec| spec.read.clone()).collect()
    }

    fn state_type_id(&self) -> TypeId {
        self.specs[0].read.type_id
    }

    fn create_default_state(&self) -> Box<dyn Any + Send + Sync> {
        (self.specs[0].default)()
    }

    fn default_state_for(&self, type_id: TypeId) -> Option<Box<dyn Any + Send + Sync>> {
        self.specs
            .iter()
            .find(|spec| spec.read.type_id == type_id)
            .map(|spec| (spec.default)())
    }

    fn storage_type(&self) -> StorageType {
        self.specs[0].read.storage
    }

    fn table_name(&self) -> Option<&'static str> {
        self.specs[0].read.table
    }

    fn deps(&self) -> RendererDeps {
        self.specs[0].read.deps
    }
}

/// A [`SyncedRenderer`] wrapper that attaches a human-readable name to a region —
/// see [`ElementBuilder::with_name`]. Everything delegates to the inner renderer;
/// only `name()` is overridden.
struct NameRenderer {
    inner: Box<dyn SyncedRenderer>,
    name: &'static str,
}

impl SyncedRenderer for NameRenderer {
    fn render_with_state(&self, state: &dyn Any) -> Option<ElementBuilder> {
        self.inner.render_with_state(state)
    }
    fn render_with_states<'a>(
        &self,
        states: &dyn Fn(TypeId) -> Option<&'a dyn Any>,
    ) -> Option<ElementBuilder> {
        self.inner.render_with_states(states)
    }
    fn clone_box(&self) -> Box<dyn SyncedRenderer> {
        Box::new(NameRenderer {
            inner: self.inner.clone_box(),
            name: self.name,
        })
    }
    fn reads(&self) -> Vec<Read> {
        self.inner.reads()
    }
    fn state_type_id(&self) -> TypeId {
        self.inner.state_type_id()
    }
    fn create_default_state(&self) -> Box<dyn Any + Send + Sync> {
        self.inner.create_default_state()
    }
    fn default_state_for(&self, type_id: TypeId) -> Option<Box<dyn Any + Send + Sync>> {
        self.inner.default_state_for(type_id)
    }
    fn storage_type(&self) -> StorageType {
        self.inner.storage_type()
    }
    fn table_name(&self) -> Option<&'static str> {
        self.inner.table_name()
    }
    fn deps(&self) -> RendererDeps {
        self.inner.deps()
    }
    fn identity(&self) -> Option<u64> {
        self.inner.identity()
    }
    fn is_outlet(&self) -> bool {
        self.inner.is_outlet()
    }
    fn name(&self) -> Option<&'static str> {
        Some(self.name)
    }
}

/// A binding from an element to a Target's boolean state.
#[derive(Clone, Debug)]
struct TargetBinding {
    type_id: TypeId,
    st: u16,
    invert: bool,
    default: bool,
}

/// A trigger that toggles a Target on an event.
#[derive(Clone, Debug)]
struct TargetToggle {
    ev: Ev,
    type_id: TypeId,
}

/// A binding from an element to a Selector variant match.
#[derive(Clone, Debug)]
struct SelectorBinding {
    type_id: TypeId,
    match_val: u8,
    st: u16,
    default_val: u8,
}

/// A trigger that sets a Selector value on an event.
#[derive(Clone, Debug)]
struct SelectorSet {
    ev: Ev,
    type_id: TypeId,
    val: u8,
}

/// A trigger that sets a Target to true on event, then reverts to false after a delay.
/// Repeated events restart the timer.
#[derive(Clone, Debug)]
struct TimedTargetToggle {
    ev: Ev,
    type_id: TypeId,
    delay_ms: u16,
}

/// A delayed toggle that flips a Target boolean once after a delay from mount.
#[derive(Clone, Debug)]
struct AutoToggle {
    type_id: TypeId,
    delay_ms: u16,
}

/// Builder for constructing DOM elements with a fluent API.
#[derive(Clone)]
pub struct ElementBuilder {
    /// Set on a wrapper that has no box of its own (`display:contents`), such
    /// as an action reflector: attributes or styles set on it would land on no
    /// visible element, so debug builds panic instead (see [`Self::boxless`]).
    boxless: Option<&'static str>,
    el_type: El,
    text: Option<String>,
    class: Option<String>,
    attrs: Vec<(String, String)>,
    /// Binary-encoded typed attributes (At/Av enums)
    typed_attrs: Vec<TypedAttr>,
    events: Vec<(Ev, HandlerSpec)>,
    /// Morph key (`__k`): sibling-local identity for keyed reordering.
    key: Option<u32>,
    /// This element is a drag handle resizing its previous sibling (BIND_RESIZE).
    resize_handle: bool,
    children: Vec<ElementBuilder>,
    synced: Option<Box<dyn SyncedRenderer>>,
    exts: Vec<&'static str>,
    /// Binary-encoded style utility tokens (compact 1-byte each)
    style_utils: Vec<u16>,
    /// Binary-encoded style property+value pairs (2 bytes each)
    style_props: Vec<(u8, u8)>,
    /// Pseudo-class/pseudo-element groups: (Pc code, St tokens)
    pseudo_groups: Vec<(u8, Vec<u16>)>,
    /// Responsive breakpoint groups: (Bp code, St tokens)
    breakpoint_groups: Vec<(u8, Vec<u16>)>,
    /// Target bindings: (TypeId, St code, invert, default)
    target_bindings: Vec<TargetBinding>,
    /// Target toggles: (Ev, TypeId)
    target_toggles: Vec<TargetToggle>,
    /// Selector bindings: (TypeId, match_val, St code, default_val)
    selector_bindings: Vec<SelectorBinding>,
    /// Selector sets: (Ev, TypeId, val)
    selector_sets: Vec<SelectorSet>,
    /// Timed target toggles: set true on event, revert after delay
    timed_toggles: Vec<TimedTargetToggle>,
    /// Auto toggles: flip target after delay from mount
    auto_toggles: Vec<AutoToggle>,
    /// Live value channel this element feeds (client-side, on `input`).
    live_source: Option<u16>,
    /// Live value channels this element follows.
    live_binds: Vec<LiveBind>,
}

/// A client-side binding of an element to live value channel(s) (see
/// [`ElementBuilder::live_source`]): what the value is, and what it drives.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LiveBind {
    pub source: LiveSource,
    pub output: LiveOutput,
}

/// Where a live binding's value comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LiveSource {
    /// The source element's value on `channel`.
    Channel(u16),
    /// `base − Σ values` of every channel (what is left of a budget).
    Remainder { base: u32, channels: Vec<u16> },
}

/// What a live binding does with its value `v`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LiveOutput {
    /// `textContent = v`; `grouped` formats it with thousands separators in the
    /// page's language (`CapsuleConfig::lang`).
    Text { grouped: bool },
    /// `width` as a percentage: `v`'s position between the source's `min`/`max`
    /// for a channel, the spent share `Σ / base` for a remainder.
    Fill,
    /// `textContent = round(v · num / den)`, `grouped` as for [`Self::Text`].
    Scaled { num: u32, den: u32, grouped: bool },
    /// Shows child `i` only, for `thresholds[i-1] <= v < thresholds[i]`
    /// (`thresholds.len() + 1` children, ascending thresholds).
    Switch { thresholds: Vec<u32> },
    /// `textContent` = `table` read at `v`'s position between the source's
    /// `min`/`max`, interpolated between its evenly spaced entries (a curve
    /// sampled server-side); `grouped` as for [`Self::Text`], `signed` prefixes
    /// `+`/`−`.
    Lookup {
        table: Vec<i32>,
        grouped: bool,
        signed: bool,
    },
    /// `textContent` = `low` (see [`LiveSum`]), or `low … high` when `high` is
    /// given (the one figure when both agree); digit-grouped, `signed`
    /// prefixes `+`/`−`.
    Sum {
        low: LiveSum,
        high: Option<LiveSum>,
        signed: bool,
    },
    /// `left`/`width` as percentages: the segment `low … high` (two
    /// [`LiveSum`]s) clipped to `window`, placed on an axis running from
    /// `axis.0` to `axis.1` (a range gauge).
    Span {
        low: LiveSum,
        high: LiveSum,
        axis: (i32, i32),
        window: (i32, i32),
    },
    /// `textContent = v / 10^digits` with that many fraction digits, in the
    /// page's language (a slider counting in tenths).
    Decimal { digits: u8 },
}

/// A figure that depends on several sliders: `base + Σ tables`, each table
/// read at its own channel's position (see [`ElementBuilder::live_lookup`]).
/// Centre every table on the sliders' current values (`table(value) = 0`, so
/// `base` is the figure now) and the sum is exact while one thumb moves at a
/// time; re-render after a round-trip to re-centre.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LiveSum {
    pub base: i32,
    pub terms: Vec<(u16, Vec<i32>)>,
}

impl ElementBuilder {
    /// Create a new element builder with the given element type.
    pub fn new(el_type: El) -> Self {
        Self {
            el_type,
            text: None,
            class: None,
            attrs: Vec::new(),
            typed_attrs: Vec::new(),
            events: Vec::new(),
            key: None,
            resize_handle: false,
            children: Vec::new(),
            synced: None,
            exts: Vec::new(),
            boxless: None,
            style_utils: Vec::new(),
            style_props: Vec::new(),
            pseudo_groups: Vec::new(),
            breakpoint_groups: Vec::new(),
            target_bindings: Vec::new(),
            target_toggles: Vec::new(),
            selector_bindings: Vec::new(),
            selector_sets: Vec::new(),
            timed_toggles: Vec::new(),
            auto_toggles: Vec::new(),
            live_source: None,
            live_binds: Vec::new(),
        }
    }

    /// Create a synced element that re-renders on any state change (legacy).
    ///
    /// Prefer `synced_with_deps` for fine-grained re-render filtering.
    pub fn synced<S, F>(render: F) -> Self
    where
        S: Default + Send + Sync + 'static,
        F: Fn(&S) -> ElementBuilder + Send + Sync + 'static,
    {
        Self::synced_with_deps::<S, F>(render, RendererDeps::always())
    }

    /// Create a memory-state synced element with explicit dependency tracking.
    ///
    /// Used for framework internals (e.g. Theme) and types that impl only the
    /// legacy `MemoryState` marker.
    pub fn synced_with_deps<S, F>(render: F, deps: RendererDeps) -> Self
    where
        S: Default + Send + Sync + 'static,
        F: Fn(&S) -> ElementBuilder + Send + Sync + 'static,
    {
        Self::synced_from(Box::new(SyncedRendererImpl {
            render: Arc::new(render),
            deps,
            storage_type: StorageType::Memory,
            table_name: None,
        }))
    }

    /// Create a synced element carrying its state's storage class.
    ///
    /// This is what the `#[renderer]` macro emits. Reading `S::STORAGE_TYPE` and
    /// `S::TABLE_NAME` lets the connection resolve where a renderer's state lives
    /// (per-connection memory vs. shared/persisted cache) even when no handler
    /// references that state.
    ///
    /// `render` may be a closure. Nesting a closure region inside another
    /// renderer is how per-connection data (e.g. a session token from memory
    /// state) is threaded into a view over shared state:
    ///
    /// ```ignore
    /// #[renderer]
    /// fn root(me: &Me) -> ElementBuilder {
    ///     let token = me.token;
    ///     ElementBuilder::synced_with_storage::<Room, _>(
    ///         move |room| board(room, token),
    ///         RendererDeps::always(),
    ///     )
    /// }
    /// ```
    pub fn synced_with_storage<S, F>(render: F, deps: RendererDeps) -> Self
    where
        S: State + Default,
        F: Fn(&S) -> ElementBuilder + Send + Sync + 'static,
    {
        let table_name = if S::TABLE_NAME.is_empty() {
            None
        } else {
            Some(S::TABLE_NAME)
        };
        Self::synced_from(Box::new(SyncedRendererImpl {
            render: Arc::new(render),
            deps,
            storage_type: S::STORAGE_TYPE,
            table_name,
        }))
    }

    /// Attach a stable identity to this synced region (no-op on a plain element).
    ///
    /// When the parent region re-renders, a region carrying an identity is
    /// matched to its previous wire id **by identity**, never positionally —
    /// so prepending a sibling region does not shift this region's id, and its
    /// live DOM span (plus its own standalone updates) survives unchanged.
    /// Identity-less regions keep matching positionally per state type.
    ///
    /// Semantics:
    /// - `identity` is an app-supplied stable key (e.g. a block's first message
    ///   index); it must be unique per parent region and per state type.
    /// - On collision (two children with the same identity under one parent),
    ///   the first unconsumed match wins.
    /// - Contract: a parent must re-emit ALL its windowed children on every
    ///   render (placeholders included) — a child the parent stops emitting is
    ///   unregistered (`reconcile_nested_regions`).
    /// - Overrides any identity the renderer itself carries (action reflectors
    ///   set their own; don't call this on those).
    ///
    /// ```ignore
    /// ElementBuilder::synced_with_storage::<ConvView, _>(move |_| bloc(key), deps)
    ///     .with_identity(key)
    /// ```
    pub fn with_identity(mut self, identity: u64) -> Self {
        if let Some(r) = self.synced.take() {
            self.synced = Some(Box::new(IdentityRenderer { inner: r, identity }));
        }
        self
    }

    /// Attach a human-readable name to this synced region (no-op on a plain
    /// element). The name is printed by `RWIRE_TRACE` alongside the region id —
    /// `[rwire-trace] se=3 (agent_window) RENDER` — so a render trace can be read
    /// without mapping ids back to code. The `#[renderer]` macro names its
    /// region after the function; call this to override it:
    ///
    /// ```ignore
    /// ElementBuilder::synced_with_storage::<FleetView, _>(view, deps)
    ///     .with_name("agent_window.fleet")
    /// ```
    pub fn with_name(mut self, name: &'static str) -> Self {
        if let Some(r) = self.synced.take() {
            self.synced = Some(Box::new(NameRenderer { inner: r, name }));
        }
        self
    }

    /// Create a synced region that reads several states, one [`ReadSpec`] per
    /// `&State` parameter of a `#[renderer]` function.
    ///
    /// `render` receives a lookup resolving each read's TypeId to its state and
    /// returns the content, or `None` when a read is missing (as a missing
    /// single state does today). This is what the `#[renderer]` macro emits for
    /// a function with more than one state parameter; prefer the macro.
    ///
    /// The first spec is the primary read: it keys nested-region matching and
    /// the single-state accessors.
    ///
    /// A `#[renderer]` with several state parameters compiles and tracks each
    /// parameter's fields separately:
    ///
    /// ```
    /// use rwire::{el, renderer, El, ElementBuilder, State};
    ///
    /// #[derive(State, Default)]
    /// struct Route { path: String }
    ///
    /// #[derive(State, Default)]
    /// #[storage(shared)]
    /// struct Fleet { count: u32 }
    ///
    /// #[renderer]
    /// fn panel(route: &Route, fleet: &Fleet) -> ElementBuilder {
    ///     let path = route.path.clone();
    ///     el(El::P).text(&format!("{path} / {}", fleet.count))
    /// }
    ///
    /// let region = panel();
    /// assert!(region.is_synced());
    /// ```
    ///
    /// A duplicated state type is a compile error:
    ///
    /// ```compile_fail
    /// use rwire::{el, renderer, El, ElementBuilder, State};
    ///
    /// #[derive(State, Default)]
    /// struct A { x: u8 }
    ///
    /// #[derive(State, Default)]
    /// struct B { y: u8 }
    ///
    /// #[renderer]
    /// fn dup(a: &A, b: &B, c: &A) -> ElementBuilder {
    ///     el(El::Div)
    /// }
    /// ```
    ///
    /// A `&mut` parameter is a compile error:
    ///
    /// ```compile_fail
    /// use rwire::{el, renderer, El, ElementBuilder, State};
    ///
    /// #[derive(State, Default)]
    /// struct A { x: u8 }
    ///
    /// #[renderer]
    /// fn mutating(a: &mut A) -> ElementBuilder {
    ///     el(El::Div)
    /// }
    /// ```
    ///
    /// A tuple parameter is a compile error (pass each state separately):
    ///
    /// ```compile_fail
    /// use rwire::{el, renderer, El, ElementBuilder, State};
    ///
    /// #[derive(State, Default)]
    /// struct A { x: u8 }
    ///
    /// #[derive(State, Default)]
    /// struct B { y: u8 }
    ///
    /// #[renderer]
    /// fn tupled(pair: (&A, &B)) -> ElementBuilder {
    ///     el(El::Div)
    /// }
    /// ```
    pub fn synced_multi<F>(specs: Vec<ReadSpec>, render: F) -> Self
    where
        F: for<'x, 'a> Fn(
                &'x (dyn Fn(TypeId) -> Option<&'a dyn Any> + 'x),
            ) -> Option<ElementBuilder>
            + Send
            + Sync
            + 'static,
    {
        Self::synced_from(Box::new(MultiStateRenderer {
            specs,
            render: Arc::new(render),
        }))
    }

    /// A readable alias of [`Self::synced_with_storage`] with
    /// [`RendererDeps::always`]: a region over `S` that re-renders on any
    /// change of `S`.
    ///
    /// ```ignore
    /// #[renderer]
    /// fn root(me: &Me) -> ElementBuilder {
    ///     ElementBuilder::region::<Room>(|room| board(room, me.token))
    /// }
    /// ```
    pub fn region<S>(render: impl Fn(&S) -> ElementBuilder + Send + Sync + 'static) -> Self
    where
        S: State + Default,
    {
        Self::synced_with_storage::<S, _>(render, RendererDeps::always())
    }

    /// [`Self::region`] with an explicit dependency mask: the region re-renders
    /// only when one of the fields in `deps` changes.
    pub fn region_with_deps<S>(
        render: impl Fn(&S) -> ElementBuilder + Send + Sync + 'static,
        deps: RendererDeps,
    ) -> Self
    where
        S: State + Default,
    {
        Self::synced_with_storage::<S, _>(render, deps)
    }

    /// Wrap a boxed synced renderer in a placeholder element.
    pub(crate) fn synced_from(synced: Box<dyn SyncedRenderer>) -> Self {
        Self {
            el_type: El::Div, // Placeholder, will be replaced by rendered content
            text: None,
            class: None,
            attrs: Vec::new(),
            typed_attrs: Vec::new(),
            events: Vec::new(),
            key: None,
            resize_handle: false,
            children: Vec::new(),
            synced: Some(synced),
            exts: Vec::new(),
            boxless: None,
            style_utils: Vec::new(),
            style_props: Vec::new(),
            pseudo_groups: Vec::new(),
            breakpoint_groups: Vec::new(),
            target_bindings: Vec::new(),
            target_toggles: Vec::new(),
            selector_bindings: Vec::new(),
            selector_sets: Vec::new(),
            timed_toggles: Vec::new(),
            auto_toggles: Vec::new(),
            live_source: None,
            live_binds: Vec::new(),
        }
    }

    /// Mark this builder as a wrapper with no box of its own (`what` names
    /// it, for the message). Setting an attribute, a class, a style or text on
    /// it afterwards would change nothing the user sees: the classic case is
    /// `Button::…().on_click(h).attr("title", …)`, where the title lands on the
    /// action-reflection wrapper instead of the button. Debug builds panic at
    /// the offending call; release builds keep ignoring it.
    pub fn boxless(mut self, what: &'static str) -> Self {
        self.boxless = Some(what);
        self
    }

    /// Panic (debug builds) when `method` is called on a [boxless](Self::boxless) wrapper.
    #[track_caller]
    fn guard(&self, method: &str) {
        #[cfg(debug_assertions)]
        if let Some(what) = self.boxless {
            panic!(
                "rwire: `.{method}()` on {what}, which has no box: it would never reach the \
                 visible element. Set it on the component before building it."
            );
        }
        #[cfg(not(debug_assertions))]
        let _ = method;
    }

    /// Set the text content of this element.
    #[track_caller]
    pub fn text(mut self, s: &str) -> Self {
        self.guard("text");
        self.text = Some(s.to_string());
        self
    }

    /// Set the CSS class of this element.
    #[track_caller]
    pub fn class(mut self, s: &str) -> Self {
        self.guard("class");
        self.class = Some(s.to_string());
        self
    }

    /// Set the `id` attribute on this element.
    #[track_caller]
    pub fn id(self, id: &str) -> Self {
        self.attr("id", id)
    }

    /// Whether the attribute `key` is set on this element, typed or raw (a
    /// wrapper that adds an attribute only when the caller has not).
    pub fn has_attr(&self, key: At) -> bool {
        self.typed_attrs.iter().any(|ta| match ta {
            TypedAttr::Enum(k, _) | TypedAttr::Bool(k) | TypedAttr::KeySym(k, _) => *k == key,
        }) || self.attrs.iter().any(|(k, _)| k == key.name())
    }

    /// The value of the string attribute `key`, if set (typed via `at_str`, or
    /// raw under the same name).
    pub fn attr_value(&self, key: At) -> Option<&str> {
        self.typed_attrs
            .iter()
            .find_map(|ta| match ta {
                TypedAttr::KeySym(k, v) if *k == key => Some(v.as_str()),
                _ => None,
            })
            .or_else(|| {
                self.attrs
                    .iter()
                    .find(|(k, _)| k == key.name())
                    .map(|(_, v)| v.as_str())
            })
    }

    /// The element's `id` attribute, if one was set (raw or via `At::Id`).
    pub fn element_id(&self) -> Option<&str> {
        self.typed_attrs
            .iter()
            .find_map(|ta| match ta {
                TypedAttr::KeySym(At::Id, v) => Some(v.as_str()),
                _ => None,
            })
            .or_else(|| {
                self.attrs
                    .iter()
                    .find(|(k, _)| k == "id")
                    .map(|(_, v)| v.as_str())
            })
    }

    /// Declare that this element needs the named lazy runtime extension
    /// (e.g. `"vim"`). The server hints it via MOD_DEF; the runtime imports
    /// `/_rw/ext/{name}.js` once per page. Idempotent client-side, so the
    /// server re-hints per batch instead of tracking per connection.
    pub fn ext(mut self, name: &'static str) -> Self {
        self.exts.push(name);
        self
    }

    /// Set an attribute on this element.
    #[track_caller]
    pub fn attr(mut self, key: &str, value: &str) -> Self {
        self.guard("attr");
        self.attrs.push((key.to_string(), value.to_string()));
        self
    }

    /// Set a data attribute on this element (e.g., `data-id="5"`).
    ///
    /// This is a convenience method that prefixes the key with "data-".
    /// The value can be retrieved in handlers via `ctx.data("key")`.
    ///
    /// # Example
    ///
    /// ```ignore
    /// el(El::Button)
    ///     .text("Delete")
    ///     .data("id", &item.id.to_string())
    ///     .on(Ev::Click, delete_item_spec())
    /// ```
    #[track_caller]
    pub fn data(self, key: &str, value: &str) -> Self {
        self.attr(&format!("data-{}", key), value)
    }

    /// Set a typed attribute with enum key + enum value.
    ///
    /// Uses binary encoding: 4 bytes on wire (SET_ATTR_ENUM opcode).
    /// Much more compact than string-based `.attr()` for common attributes.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use rwire::{el, El, At, Av};
    ///
    /// el(El::Button).at(At::Type, Av::Button)
    /// el(El::Input).at(At::Type, Av::Email)
    /// ```
    #[track_caller]
    pub fn at(mut self, key: At, value: Av) -> Self {
        self.guard("at");
        self.typed_attrs.push(TypedAttr::Enum(key, value));
        self
    }

    /// Set a boolean attribute (presence-only, no value).
    ///
    /// Uses binary encoding: 3 bytes on wire (SET_ATTR_BOOL opcode).
    ///
    /// # Example
    ///
    /// ```ignore
    /// use rwire::{el, El, At};
    ///
    /// el(El::Button).bool_attr(At::Disabled)
    /// el(El::Input).bool_attr(At::Required)
    /// ```
    #[track_caller]
    pub fn bool_attr(mut self, key: At) -> Self {
        self.guard("bool_attr");
        self.typed_attrs.push(TypedAttr::Bool(key));
        self
    }

    /// Set a typed attribute with enum key + string value.
    ///
    /// Uses binary encoding: 4-5 bytes on wire (SET_ATTR_KEY_SYM opcode).
    /// The key is a binary enum, the value goes through the symbol table.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use rwire::{el, El, At};
    ///
    /// el(El::Button).at_str(At::AriaLabel, "Close dialog")
    /// el(El::Path).at_str(At::D, "M6 9l6 6 6-6")
    /// ```
    #[track_caller]
    pub fn at_str(mut self, key: At, value: &str) -> Self {
        self.guard("at_str");
        self.typed_attrs
            .push(TypedAttr::KeySym(key, value.to_string()));
        self
    }

    /// Set inline style on this element, merging with any existing inline style.
    ///
    /// A second `.style(...)` augments the first rather than replacing it, so a
    /// selection ring layered onto a card that already set `flex`/`background`
    /// keeps both (later declarations win per CSS property).
    #[track_caller]
    pub fn style(mut self, style: crate::style::Style) -> Self {
        self.guard("style");
        let css = style.to_css();
        if css.is_empty() {
            return self;
        }
        if let Some((_, existing)) = self.attrs.iter_mut().find(|(k, _)| k == "style") {
            if !existing.is_empty() && !existing.trim_end().ends_with(';') {
                existing.push(';');
            }
            existing.push_str(&css);
            self
        } else {
            self.attr("style", &css)
        }
    }

    /// A grid of `n` equal columns: `grid-template-columns:repeat(n,minmax(0,1fr))`.
    ///
    /// For when the fixed [`St::GridCols1`]..=[`St::GridCols4`] tokens are not
    /// enough (a column count computed from state, e.g. one column per day of
    /// the week). Pair with [`St::DisplayGrid`], which sets `display:grid`.
    ///
    /// Unlike the `St` tokens, this is an inline style (the `style` attribute):
    /// it travels as a plain attribute both on the wire and in static HTML, so
    /// any `n` works with no new token. It merges with any earlier `.style(..)`.
    ///
    /// # Example
    ///
    /// ```ignore
    /// el(El::Div).st([St::DisplayGrid]).grid_cols(week.days.len() as u32)
    /// ```
    ///
    /// # Panics
    ///
    /// Panics if `n` is 0 (`repeat(0,…)` is not valid CSS).
    #[track_caller]
    pub fn grid_cols(self, n: u32) -> Self {
        self.guard("grid_cols");
        assert!(
            n >= 1,
            "rwire: .grid_cols({n}) — the column count must be at least 1"
        );
        self.style(
            crate::style::Style::new().grid_template_columns(&format!("repeat({n},minmax(0,1fr))")),
        )
    }

    /// Collect every utility/pseudo/breakpoint `StyleKey` this tree references, so a
    /// static page can emit their CSS rules up front (the live capsule delivers them
    /// lazily over the wire instead). Recurses into children.
    pub fn collect_style_keys(&self, keys: &mut BTreeSet<StyleKey>) {
        for &code in &self.style_utils {
            keys.insert(StyleKey::Util(code));
        }
        for (pc, codes) in &self.pseudo_groups {
            for &st in codes {
                keys.insert(StyleKey::Pseudo(*pc, st));
            }
        }
        for (bp, codes) in &self.breakpoint_groups {
            for &st in codes {
                keys.insert(StyleKey::Breakpoint(*bp, st));
            }
        }
        for child in &self.children {
            child.collect_style_keys(keys);
        }
    }

    /// Serialize this element tree to a self-contained HTML string, for pages
    /// rendered *before* the WebSocket capsule exists (e.g. the auth login).
    ///
    /// Structure, text, attributes, and inline styles (`.style(..)` -> the `style`
    /// attribute) are emitted directly. `.st(..)` utility tokens become `u<code>`
    /// classes (and pseudo/breakpoint variants); pair this with
    /// `capsule_gen::render_static_page`, which inlines the matching CSS so the
    /// tokens resolve. Event handlers, synced renderers, and client-action bindings
    /// are runtime-only and omitted.
    pub fn to_static_html(&self) -> String {
        let mut out = String::new();
        self.write_static_html(&mut out, None, &|_: &Read| None);
        out
    }

    /// Collect every utility/pseudo/breakpoint style key this tree references
    /// (descending into synced regions at their default state), so a statically
    /// rendered page (SSR) can inline exactly the CSS its classes need.
    pub fn static_style_rules(&self) -> std::collections::BTreeSet<StyleKey> {
        let mut keys = std::collections::BTreeSet::new();
        self.collect_static_style_rules(&mut keys, &|_: &Read| None);
        keys
    }

    /// [`Self::to_static_html`] and [`Self::static_style_rules`] in one pass,
    /// with synced regions rendered from the state `state_for` returns for each
    /// of their reads (`None`: that read's default).
    ///
    /// This is the public SSR entry point: it renders a whole tree — including
    /// its synced regions, each read from the state you supply — and collects
    /// the `St`/pseudo/breakpoint style keys the tree references, so a static
    /// page can inline exactly the CSS its `u<code>` classes need (pair with
    /// `capsule_gen::render_static_page` or format the rules yourself with
    /// `StyleKey::to_css_rule`).
    ///
    /// # Example
    ///
    /// ```ignore
    /// use rwire::{el, El, ElementBuilder, Read, RendererDeps, State, StaticStates};
    /// use std::any::{Any, TypeId};
    ///
    /// #[derive(State, Default)]
    /// struct Counter { n: u32 }
    ///
    /// let tree = el(El::Div).append([ElementBuilder::synced_with_storage::<Counter, _>(
    ///     |c: &Counter| el(El::Span).text(&c.n.to_string()),
    ///     RendererDeps::always(),
    /// )]);
    ///
    /// let state = Counter { n: 42 };
    /// let state_for: &StaticStates<'_> = &|r: &Read| {
    ///     if r.type_id == TypeId::of::<Counter>() { Some(&state as &dyn Any) } else { None }
    /// };
    /// let (html, keys) = tree.to_static_html_and_styles(state_for);
    /// assert!(html.contains("42"));
    /// ```
    pub fn to_static_html_and_styles(
        &self,
        state_for: &StaticStates<'_>,
    ) -> (String, std::collections::BTreeSet<StyleKey>) {
        let mut out = String::new();
        let mut keys = std::collections::BTreeSet::new();
        self.write_static_html(&mut out, Some(&mut keys), state_for);
        (out, keys)
    }

    fn collect_static_style_rules(
        &self,
        keys: &mut std::collections::BTreeSet<StyleKey>,
        state_for: &StaticStates<'_>,
    ) {
        self.insert_own_style_keys(keys);
        if let Some(tree) = self.render_static_region(state_for) {
            tree.collect_static_style_rules(keys, state_for);
        }
        for child in &self.children {
            child.collect_static_style_rules(keys, state_for);
        }
    }

    /// The style keys of this element alone (not its region or children).
    fn insert_own_style_keys(&self, keys: &mut std::collections::BTreeSet<StyleKey>) {
        for &u in &self.style_utils {
            keys.insert(StyleKey::Util(u));
        }
        for (pc, codes) in &self.pseudo_groups {
            for &u in codes {
                keys.insert(StyleKey::Pseudo(*pc, u));
            }
        }
        for (bp, codes) in &self.breakpoint_groups {
            for &u in codes {
                keys.insert(StyleKey::Breakpoint(*bp, u));
            }
        }
    }

    /// A synced region's content for a static render: every read resolved
    /// through `state_for` (a read it cannot resolve falls back to that read's
    /// default), then rendered through [`SyncedRenderer::render_with_states`].
    fn render_static_region(&self, state_for: &StaticStates<'_>) -> Option<ElementBuilder> {
        let renderer = self.synced.as_ref()?;
        let reads = renderer.reads();
        // Defaults are built up front so the resolved references below can
        // borrow them while `state_for` results come in.
        let mut defaults: HashMap<TypeId, Box<dyn Any + Send + Sync>> = HashMap::new();
        for read in &reads {
            if state_for(read).is_none() {
                if let Some(default) = renderer.default_state_for(read.type_id) {
                    defaults.insert(read.type_id, default);
                }
            }
        }
        let mut resolved: Vec<(TypeId, &dyn Any)> = Vec::with_capacity(reads.len());
        for read in &reads {
            let state = match state_for(read) {
                Some(state) => state,
                None => defaults
                    .get(&read.type_id)
                    .map(|default| as_dyn_any(default.as_ref()))?,
            };
            resolved.push((read.type_id, state));
        }
        let lookup = |type_id: TypeId| {
            resolved
                .iter()
                .find(|(tid, _)| *tid == type_id)
                .map(|(_, state)| *state)
        };
        renderer.render_with_states(&lookup)
    }

    /// Write this tree's static HTML to `out`, and its style keys to `keys`
    /// when given.
    fn write_static_html(
        &self,
        out: &mut String,
        mut keys: Option<&mut std::collections::BTreeSet<StyleKey>>,
        state_for: &StaticStates<'_>,
    ) {
        if let Some(keys) = keys.as_deref_mut() {
            self.insert_own_style_keys(keys);
        }
        // A synced region's wrapper is the live render's: a `<span>`, here marked
        // `data-rwr` (the live one has `id="__synced_N"`). Without classes the
        // base CSS makes both `display:contents`: the region adds no box, in the
        // static paint as in the live page.
        let region = self.synced.is_some();
        let tag = if region { "span" } else { self.el_type.name() };
        out.push('<');
        out.push_str(tag);
        if region {
            out.push_str(" data-rwr");
        }

        let mut classes: Vec<String> = Vec::new();
        // A region's own `.class()` and attributes are not applied (the live
        // wrapper never gets them, see `emit_wrapper_styles`); its tokens are.
        if let Some(c) = self.class.as_ref().filter(|_| !region) {
            if !c.is_empty() {
                classes.push(c.clone());
            }
        }
        for u in &self.style_utils {
            classes.push(format!("u{u}"));
        }
        for (pc, codes) in &self.pseudo_groups {
            for u in codes {
                classes.push(format!("h{pc}u{u}"));
            }
        }
        for (bp, codes) in &self.breakpoint_groups {
            for u in codes {
                classes.push(format!("b{bp}u{u}"));
            }
        }
        if !classes.is_empty() {
            out.push_str(" class=\"");
            push_attr_escaped(out, &classes.join(" "));
            out.push('"');
        }

        let (attrs, typed_attrs): (&[_], &[_]) = if region {
            (&[], &[])
        } else {
            (&self.attrs, &self.typed_attrs)
        };
        for (key, value) in attrs {
            // Like the runtime: no `javascript:` (or other executable) URL.
            if crate::url_safety::is_executable_attr(key, value) {
                continue;
            }
            out.push(' ');
            out.push_str(key);
            out.push_str("=\"");
            push_attr_escaped(out, value);
            out.push('"');
        }
        for ta in typed_attrs {
            match ta {
                TypedAttr::Enum(at, av) => {
                    out.push(' ');
                    out.push_str(at.name());
                    out.push_str("=\"");
                    push_attr_escaped(out, av.value());
                    out.push('"');
                }
                TypedAttr::KeySym(at, value) => {
                    if crate::url_safety::is_executable_attr(at.name(), value) {
                        continue;
                    }
                    out.push(' ');
                    out.push_str(at.name());
                    out.push_str("=\"");
                    push_attr_escaped(out, value);
                    out.push('"');
                }
                TypedAttr::Bool(at) => {
                    out.push(' ');
                    out.push_str(at.name());
                }
            }
        }
        out.push('>');

        if is_void_element(tag) {
            return;
        }

        if let Some(text) = &self.text {
            if matches!(tag, "style" | "script") {
                push_raw_text(out, tag, text);
            } else {
                push_text_escaped(out, text);
            }
        }
        // Synced region: render its content (from the supplied state, else the
        // default) so crawlers and the pre-WebSocket paint see real markup (the
        // live render replaces it).
        if let Some(tree) = self.render_static_region(state_for) {
            tree.write_static_html(out, keys.as_deref_mut(), state_for);
        }
        for child in &self.children {
            child.write_static_html(out, keys.as_deref_mut(), state_for);
        }

        out.push_str("</");
        out.push_str(tag);
        out.push('>');
    }

    /// Apply a binary-encoded style utility token.
    ///
    /// Style utilities are pre-combined property+value pairs encoded as single bytes.
    /// This is more compact than string-based styles for common patterns.
    ///
    /// Wire format: [STYLE_UTIL, ref, util_byte] = 3 bytes
    ///
    /// # Example
    ///
    /// ```ignore
    /// use rwire::St;
    ///
    /// el(El::Div).st([St::BgApp, St::FlexCenter])
    /// ```
    pub fn style_util(self, util: crate::style_tokens::St) -> Self {
        self.st([util])
    }

    /// Apply a binary-encoded style property+value pair.
    ///
    /// More flexible than utility tokens, allowing any property+value combination
    /// from the predefined sets.
    ///
    /// Wire format: [STYLE_PROP, ref, prop_byte, value_byte] = 4 bytes
    ///
    /// # Example
    ///
    /// ```ignore
    /// use rwire::style_tokens::{StyleProp, StyleValue};
    ///
    /// el(El::Div)
    ///     .style_prop(StyleProp::Gap, StyleValue::Space4)
    ///     .style_prop(StyleProp::Padding, StyleValue::Space2)
    /// ```
    pub fn style_prop(
        mut self,
        prop: crate::style_tokens::StyleProp,
        value: crate::style_tokens::StyleValue,
    ) -> Self {
        self.style_props.push((prop.as_u8(), value.as_u8()));
        self
    }

    /// Apply style utilities (short form).
    ///
    /// The preferred way to apply typed styles to elements.
    /// Uses semantic tokens that adapt to light/dark theme.
    ///
    /// Wire format: [STYLE_MULTI, ref, count, util1, util2, ...] = 3+n bytes
    ///
    /// # Example
    ///
    /// ```ignore
    /// use rwire::{el, El, St};
    ///
    /// el(El::Div).st([
    ///     St::BgApp,
    ///     St::MinHScreen,
    ///     St::FlexCenter,
    /// ])
    /// ```
    ///
    /// **The last token wins.** A token replaces the earlier ones whose every
    /// CSS property it sets again (shorthands expanded): `.st([DisplayFlex])`
    /// then `.st([DisplayNone])` hides the element, `.st([PMd])` then
    /// `.st([PLg])` keeps `PLg` only. The cascade could not decide it: utility
    /// rules have equal specificity, and the stylesheet keeps them in token
    /// code order, which has nothing to do with the order of the calls.
    ///
    /// A token that sets only *part* of an earlier token's properties
    /// (`St::BorderNone` then `St::BorderB2Accent`) cannot replace it without
    /// losing the rest, so both stay and the shared properties go to the
    /// higher code. When that is the earlier token, the later call loses
    /// (`St::FontInheritAll` then `St::TextXs`: `font:inherit` keeps the
    /// inherited size). Debug builds report that case once per pair on
    /// stderr; pick tokens that do not overlap.
    ///
    /// **Hiding needs care with compound tokens.** `St::DisplayNone` replaces
    /// `St::DisplayFlex` but not `St::FlexCenter` (`display:flex` plus the
    /// alignment): both stay, `FlexCenter`'s higher code wins `display`, and
    /// `.st([St::FlexCenter]).st([St::DisplayNone])` **still shows the
    /// element** (debug builds report it; release builds say nothing). The
    /// `hidden` attribute does not help either: the base CSS has no `[hidden]`
    /// rule, so any `display` class beats the browser's default. To hide an
    /// element safely, choose its display token instead of stacking one:
    ///
    /// ```ignore
    /// el(El::Div).st([if visible { St::FlexCenter } else { St::DisplayNone }])
    /// ```
    ///
    /// or do not render it at all.
    #[track_caller]
    pub fn st<I>(mut self, utils: I) -> Self
    where
        I: IntoIterator<Item = crate::style_tokens::St>,
    {
        self.guard("st");
        for u in utils {
            for earlier in merge_style_util(&mut self.style_utils, u) {
                report_partial_override(earlier, u);
            }
        }
        self
    }

    /// Apply pseudo-class style tokens (hover, focus, disabled, etc.)
    ///
    /// Pseudo tokens generate CSS class rules with pseudo-selectors.
    /// Unlike `.st()` which sets base visual styles, `.ps()` handles
    /// interactive state changes.
    ///
    /// # Example
    ///
    /// ```ignore
    /// el(El::Button)
    ///     .st([St::BgAccent, St::TextOnAccent])
    ///     .hover([St::BgAccentHover])
    ///     .focus_visible([St::OutlineAccent, St::OutlineOffset2])
    /// ```
    #[track_caller]
    pub fn pseudo<I>(mut self, pc: crate::style_tokens::Pc, tokens: I) -> Self
    where
        I: IntoIterator<Item = crate::style_tokens::St>,
    {
        self.guard("pseudo");
        let st_codes: Vec<u16> = tokens.into_iter().map(|s| s.as_u16()).collect();
        if !st_codes.is_empty() {
            self.pseudo_groups.push((pc.as_u8(), st_codes));
        }
        self
    }

    /// Apply hover styles.
    #[track_caller]
    pub fn hover<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.pseudo(crate::style_tokens::Pc::Hover, tokens)
    }

    /// Apply focus styles.
    pub fn focus<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.pseudo(crate::style_tokens::Pc::Focus, tokens)
    }

    /// Apply focus-visible styles.
    pub fn focus_visible<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.pseudo(crate::style_tokens::Pc::FocusVisible, tokens)
    }

    /// Apply active styles.
    pub fn active<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.pseudo(crate::style_tokens::Pc::Active, tokens)
    }

    /// Apply disabled styles.
    pub fn disabled_style<I: IntoIterator<Item = crate::style_tokens::St>>(
        self,
        tokens: I,
    ) -> Self {
        self.pseudo(crate::style_tokens::Pc::Disabled, tokens)
    }

    /// Apply checked styles.
    pub fn checked<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.pseudo(crate::style_tokens::Pc::Checked, tokens)
    }

    /// Apply placeholder styles.
    pub fn placeholder_style<I: IntoIterator<Item = crate::style_tokens::St>>(
        self,
        tokens: I,
    ) -> Self {
        self.pseudo(crate::style_tokens::Pc::Placeholder, tokens)
    }

    /// Apply ::after pseudo-element styles.
    pub fn after<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.pseudo(crate::style_tokens::Pc::After, tokens)
    }

    /// Apply ::before pseudo-element styles.
    pub fn before<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.pseudo(crate::style_tokens::Pc::Before, tokens)
    }

    /// Apply :last-child styles.
    pub fn last_child<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.pseudo(crate::style_tokens::Pc::LastChild, tokens)
    }

    /// Apply :nth-child(even) styles.
    pub fn nth_even<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.pseudo(crate::style_tokens::Pc::NthEven, tokens)
    }

    /// Apply :not(:last-child) styles.
    pub fn not_last_child<I: IntoIterator<Item = crate::style_tokens::St>>(
        self,
        tokens: I,
    ) -> Self {
        self.pseudo(crate::style_tokens::Pc::NotLastChild, tokens)
    }

    /// Apply :checked::after styles.
    pub fn checked_after<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.pseudo(crate::style_tokens::Pc::CheckedAfter, tokens)
    }

    /// Get the pseudo-class groups.
    pub fn get_pseudo_groups(&self) -> &[(u8, Vec<u16>)] {
        &self.pseudo_groups
    }

    /// Apply responsive breakpoint style tokens (mobile-first, min-width).
    ///
    /// Breakpoint tokens generate `@media(min-width:...)` CSS rules.
    /// Styles are applied at the specified breakpoint and above.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use rwire::{el, El, St};
    /// use rwire::style_tokens::Bp;
    ///
    /// el(El::Div)
    ///     .st([St::FlexCol, St::GapMd])       // mobile: column layout
    ///     .md([St::FlexRow])                    // 768px+: row layout
    ///     .lg([St::GridCols3])                  // 1024px+: 3-column grid
    /// ```
    pub fn breakpoint<I>(mut self, bp: crate::style_tokens::Bp, tokens: I) -> Self
    where
        I: IntoIterator<Item = crate::style_tokens::St>,
    {
        let st_codes: Vec<u16> = tokens.into_iter().map(|s| s.as_u16()).collect();
        if !st_codes.is_empty() {
            self.breakpoint_groups.push((bp.as_u8(), st_codes));
        }
        self
    }

    /// Apply styles at the `sm` breakpoint (640px+).
    pub fn sm<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.breakpoint(crate::style_tokens::Bp::Sm, tokens)
    }

    /// Apply styles at the `md` breakpoint (768px+).
    pub fn md<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.breakpoint(crate::style_tokens::Bp::Md, tokens)
    }

    /// Apply styles at the `lg` breakpoint (1024px+).
    pub fn lg<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.breakpoint(crate::style_tokens::Bp::Lg, tokens)
    }

    /// Apply styles at the `xl` breakpoint (1280px+).
    pub fn xl<I: IntoIterator<Item = crate::style_tokens::St>>(self, tokens: I) -> Self {
        self.breakpoint(crate::style_tokens::Bp::Xl, tokens)
    }

    /// Get the breakpoint groups.
    pub fn get_breakpoint_groups(&self) -> &[(u8, Vec<u16>)] {
        &self.breakpoint_groups
    }

    // ========================================================================
    // Client Actions (Targets & Selectors)
    // ========================================================================

    /// Bind a CSS class to a Target's boolean state.
    ///
    /// When the target is `true`, adds the `St` class to this element.
    /// Use with `.st([St::DisplayNone])` for hide-by-default patterns.
    ///
    /// # Example
    ///
    /// ```ignore
    /// #[derive(Target)]
    /// struct ModalOpen;
    ///
    /// el(El::Div)
    ///     .when::<ModalOpen>(St::DisplayFlex)
    ///     .st([St::DisplayNone])  // hidden by default
    /// ```
    pub fn when<F: Target>(mut self, st: crate::style_tokens::St) -> Self {
        self.target_bindings.push(TargetBinding {
            type_id: TypeId::of::<F>(),
            st: st.as_u16(),
            invert: false,
            default: F::default_value(),
        });
        self
    }

    /// Bind a CSS class to a Target's inverse state.
    ///
    /// When the target is `false`, adds the `St` class to this element.
    ///
    /// # Example
    ///
    /// ```ignore
    /// el(El::Div).unless::<SidebarOpen>(St::DisplayNone)
    /// ```
    pub fn unless<F: Target>(mut self, st: crate::style_tokens::St) -> Self {
        self.target_bindings.push(TargetBinding {
            type_id: TypeId::of::<F>(),
            st: st.as_u16(),
            invert: true,
            default: F::default_value(),
        });
        self
    }

    /// Toggle a Target on an event (e.g., click toggles modal open/close).
    ///
    /// # Example
    ///
    /// ```ignore
    /// el(El::Button)
    ///     .text("Open Modal")
    ///     .toggle::<ModalOpen>(Ev::Click)
    /// ```
    pub fn toggle<F: Target>(mut self, ev: Ev) -> Self {
        self.target_toggles.push(TargetToggle {
            ev,
            type_id: TypeId::of::<F>(),
        });
        self
    }

    /// Bind a CSS class to a Selector variant match.
    ///
    /// When the selector's value equals this variant, adds the `St` class.
    ///
    /// # Example
    ///
    /// ```ignore
    /// el(El::Div).when_eq(ActiveTab::Home, St::DisplayBlock)
    /// ```
    pub fn when_eq<S: Selector>(mut self, variant: S, st: crate::style_tokens::St) -> Self {
        self.selector_bindings.push(SelectorBinding {
            type_id: TypeId::of::<S>(),
            match_val: variant.variant_value(),
            st: st.as_u16(),
            default_val: S::default_value(),
        });
        self
    }

    /// Set a Selector value on an event (e.g., click activates a tab).
    ///
    /// # Example
    ///
    /// ```ignore
    /// el(El::Button).select(ActiveTab::Settings, Ev::Click)
    /// ```
    pub fn select<S: Selector>(mut self, variant: S, ev: Ev) -> Self {
        self.selector_sets.push(SelectorSet {
            ev,
            type_id: TypeId::of::<S>(),
            val: variant.variant_value(),
        });
        self
    }

    /// Timed toggle: on event, set target to true, then revert to false after delay.
    /// Repeated events restart the timer.
    ///
    /// # Example
    ///
    /// ```ignore
    /// el(El::Button).toggle_timed::<CopyFeedback>(Ev::Click, 2000)
    /// ```
    pub fn toggle_timed<F: Target>(mut self, ev: Ev, delay_ms: u16) -> Self {
        self.timed_toggles.push(TimedTargetToggle {
            ev,
            type_id: TypeId::of::<F>(),
            delay_ms,
        });
        self
    }

    /// Auto toggle: flip target boolean once after delay from mount.
    ///
    /// # Example
    ///
    /// ```ignore
    /// el(El::Div)
    ///     .when::<ToastDismiss>(St::DisplayNone)
    ///     .auto_toggle::<ToastDismiss>(5000)
    /// ```
    pub fn auto_toggle<F: Target>(mut self, delay_ms: u16) -> Self {
        self.auto_toggles.push(AutoToggle {
            type_id: TypeId::of::<F>(),
            delay_ms,
        });
        self
    }

    /// Feed a live value channel from this input: on every `input` event the
    /// client pushes the value to the elements bound with [`Self::live_text`] /
    /// [`Self::live_fill`] — no server round-trip. Channels come from
    /// [`next_live_channel`].
    pub fn live_source(mut self, channel: u16) -> Self {
        self.live_source = Some(channel);
        self
    }

    fn live(mut self, source: LiveSource, output: LiveOutput) -> Self {
        self.live_binds.push(LiveBind { source, output });
        self
    }

    /// Mirror a live channel's value as this element's text.
    pub fn live_text(self, channel: u16) -> Self {
        self.live(
            LiveSource::Channel(channel),
            LiveOutput::Text { grouped: false },
        )
    }

    /// [`Self::live_text`] with thousands separators in the page's language
    /// (`CapsuleConfig::lang`), matching a server-side formatted figure.
    pub fn live_text_grouped(self, channel: u16) -> Self {
        self.live(
            LiveSource::Channel(channel),
            LiveOutput::Text { grouped: true },
        )
    }

    /// Set this element's width to the live value's position between the
    /// source's `min` and `max` (a fill bar).
    pub fn live_fill(self, channel: u16) -> Self {
        self.live(LiveSource::Channel(channel), LiveOutput::Fill)
    }

    /// Text = `round(value · num / den)` — e.g. the value as a percentage of a
    /// reference (`num = 100`, `den = reference`).
    pub fn live_scaled(self, channel: u16, num: u32, den: u32) -> Self {
        self.live(
            LiveSource::Channel(channel),
            LiveOutput::Scaled {
                num,
                den,
                grouped: false,
            },
        )
    }

    /// Show the value on `channel` divided by `10^digits`, with `digits`
    /// fraction digits in the page's language — a slider counting in tenths
    /// reads `5,0`.
    pub fn live_decimal(self, channel: u16, digits: u8) -> Self {
        self.live(LiveSource::Channel(channel), LiveOutput::Decimal { digits })
    }

    /// [`Self::live_scaled`] with thousands separators (see [`Self::live_text_grouped`]).
    pub fn live_scaled_grouped(self, channel: u16, num: u32, den: u32) -> Self {
        self.live(
            LiveSource::Channel(channel),
            LiveOutput::Scaled {
                num,
                den,
                grouped: true,
            },
        )
    }

    /// Show only the child whose band contains the value: child `i` for
    /// `thresholds[i-1] <= value < thresholds[i]` (`thresholds.len() + 1`
    /// children, ascending thresholds). Render the initial state yourself with
    /// `At::Hidden` on the other children.
    pub fn live_switch(self, channel: u16, thresholds: &[u32]) -> Self {
        self.live(
            LiveSource::Channel(channel),
            LiveOutput::Switch {
                thresholds: thresholds.to_vec(),
            },
        )
    }

    /// Text = `table` read at the value's position between the source's `min`
    /// and `max`, interpolated between its evenly spaced entries (at most 255):
    /// a curve of the value sampled server-side, followed client-side.
    pub fn live_lookup(self, channel: u16, table: &[i32]) -> Self {
        self.live(
            LiveSource::Channel(channel),
            LiveOutput::Lookup {
                table: table.to_vec(),
                grouped: false,
                signed: false,
            },
        )
    }

    /// [`Self::live_lookup`] for a delta: thousands separators (see
    /// [`Self::live_text_grouped`]) and an explicit `+`/`−` sign.
    pub fn live_lookup_signed(self, channel: u16, table: &[i32]) -> Self {
        self.live(
            LiveSource::Channel(channel),
            LiveOutput::Lookup {
                table: table.to_vec(),
                grouped: true,
                signed: true,
            },
        )
    }

    /// Text = a [`LiveSum`]: a figure driven by several sliders, with
    /// thousands separators (see [`Self::live_text_grouped`]).
    pub fn live_sum(self, sum: LiveSum) -> Self {
        self.live_sum_with(sum, None, false)
    }

    /// [`Self::live_sum`] for a delta: an explicit `+`/`−` sign.
    pub fn live_sum_signed(self, sum: LiveSum) -> Self {
        self.live_sum_with(sum, None, true)
    }

    /// Text = `low … high`, two [`LiveSum`]s bounding a figure (one figure
    /// when they agree), with thousands separators.
    pub fn live_range(self, low: LiveSum, high: LiveSum) -> Self {
        self.live_sum_with(low, Some(high), false)
    }

    /// [`Self::live_range`] for a delta: explicit `+`/`−` signs.
    pub fn live_range_signed(self, low: LiveSum, high: LiveSum) -> Self {
        self.live_sum_with(low, Some(high), true)
    }

    fn live_sum_with(self, low: LiveSum, high: Option<LiveSum>, signed: bool) -> Self {
        let channel = low.terms.first().map_or(0, |(ch, _)| *ch);
        self.live(
            LiveSource::Channel(channel),
            LiveOutput::Sum { low, high, signed },
        )
    }

    /// `left` and `width` = the segment `low … high` (two [`LiveSum`]s) clipped
    /// to `window`, as percentages of the `axis` run: a range gauge. Set the
    /// initial `left`/`width` yourself; give the element `St::GaugeSpan`.
    pub fn live_span(
        self,
        low: LiveSum,
        high: LiveSum,
        axis: (i32, i32),
        window: (i32, i32),
    ) -> Self {
        let channel = low
            .terms
            .first()
            .or(high.terms.first())
            .map_or(0, |(ch, _)| *ch);
        self.live(
            LiveSource::Channel(channel),
            LiveOutput::Span {
                low,
                high,
                axis,
                window,
            },
        )
    }

    /// Text = `base − Σ values` of the given channels (what is left of a budget).
    pub fn live_remainder(self, base: u32, channels: &[u16]) -> Self {
        self.live(
            LiveSource::Remainder {
                base,
                channels: channels.to_vec(),
            },
            LiveOutput::Text { grouped: false },
        )
    }

    /// [`Self::live_remainder`] with thousands separators (see [`Self::live_text_grouped`]).
    pub fn live_remainder_grouped(self, base: u32, channels: &[u16]) -> Self {
        self.live(
            LiveSource::Remainder {
                base,
                channels: channels.to_vec(),
            },
            LiveOutput::Text { grouped: true },
        )
    }

    /// Width = `Σ values / base` of the given channels, as a percentage (a
    /// budget gauge).
    pub fn live_remainder_fill(self, base: u32, channels: &[u16]) -> Self {
        self.live(
            LiveSource::Remainder {
                base,
                channels: channels.to_vec(),
            },
            LiveOutput::Fill,
        )
    }

    /// [`Self::live_switch`] on `base − Σ values` of the given channels (e.g. a
    /// warning shown while a budget is exceeded: `thresholds = [0]`).
    pub fn live_remainder_switch(self, base: u32, channels: &[u16], thresholds: &[u32]) -> Self {
        self.live(
            LiveSource::Remainder {
                base,
                channels: channels.to_vec(),
            },
            LiveOutput::Switch {
                thresholds: thresholds.to_vec(),
            },
        )
    }

    /// Bind an event handler to this element.
    ///
    /// The handler function will be called when the event occurs.
    /// The event triggers a server round-trip where the handler runs.
    pub fn on(mut self, ev: Ev, handler: HandlerSpec) -> Self {
        self.events.push((ev, handler));
        self
    }

    /// Bind a debounced event handler to this element.
    ///
    /// The handler will only fire after `delay_ms` milliseconds of inactivity.
    /// Useful for search inputs to avoid sending a server request on every keystroke.
    pub fn on_debounced(mut self, ev: Ev, handler: HandlerSpec, delay_ms: u16) -> Self {
        let mut h = handler;
        h.debounce_ms = delay_ms;
        self.events.push((ev, h));
        self
    }

    /// Bind an event handler with an item reference parameter.
    ///
    /// This is used for dynamically-generated content where each item needs
    /// its own event handler. The `ItemRef<T>` is encoded and sent back with
    /// the event, enabling type-safe item lookup in the handler.
    ///
    /// # Example
    ///
    /// ```ignore
    /// state.items.iter_with_ref().map(|(item_ref, item)| {
    ///     el(El::Li)
    ///         .text(&item.text)
    ///         .on_ref(Ev::Click, toggle_item_spec(), item_ref)
    /// })
    /// ```
    pub fn on_ref<T: 'static>(
        mut self,
        ev: Ev,
        handler: HandlerSpec,
        item_ref: ItemRef<T>,
    ) -> Self {
        // Encode the item reference to bytes
        let mut param_bytes = Vec::new();
        item_ref.encode(&mut param_bytes);

        // Clone the handler and attach the param bytes
        let handler_with_params = handler.with_param_bytes(param_bytes);
        self.events.push((ev, handler_with_params));
        self
    }

    /// Bind a one-shot visibility sentinel to this element (infinite scroll /
    /// content streaming). When the element nears the viewport, `handler`
    /// fires once with `next` as its param — read it via `ctx.item_index()`
    /// and ignore stale values. Each render must pass the new `next`: params
    /// are part of the content hash, so that change alone re-emits the
    /// binding, which re-keys it (`__hk`) and the morph installs a fresh
    /// observer — one request in flight is therefore structural, not a
    /// convention, and no extra attribute is needed to re-arm the sentinel.
    /// `next` must be a deterministic function of the state (see
    /// [`HandlerSpec::with_param_bytes`]).
    ///
    /// ```ignore
    /// el(El::Div).on_visible(load_more_spec(), state.delivered as u32)
    /// ```
    pub fn on_visible(mut self, handler: HandlerSpec, next: u32) -> Self {
        let mut param_bytes = Vec::new();
        crate::item_ref::ItemRef::<()>::new(next as usize).encode(&mut param_bytes);
        let handler_with_params = handler.with_param_bytes(param_bytes);
        self.events.push((Ev::Visible, handler_with_params));
        self
    }

    /// Give this element a stable identity among its siblings, so list
    /// reorders morph by identity instead of positionally — the moved DOM
    /// nodes (with their input values, scroll, and focus) travel with their
    /// items. Strings hash (FNV-1a, 32-bit); integers are used directly. Use
    /// your domain id (`todo.id`, message id), NOT the list index — an index
    /// is exactly the positional identity keying exists to replace.
    ///
    /// ```ignore
    /// state.items.iter_with_ref().map(|(item_ref, item)| {
    ///     el(El::Li).key(item.id).text(&item.text)
    /// })
    /// ```
    pub fn key<K: ElementKey>(mut self, key: K) -> Self {
        self.key = Some(key.key_code());
        self
    }

    /// Make this element a pointer-drag resize handle for its **previous
    /// sibling** (horizontal, client-side only). The SplitPane primitive.
    pub fn resize_handle(mut self) -> Self {
        self.resize_handle = true;
        self
    }

    /// Append child elements to this element.
    pub fn append<I>(mut self, children: I) -> Self
    where
        I: IntoIterator<Item = ElementBuilder>,
    {
        self.children.extend(children);
        self
    }

    /// Check if this element is a synced element.
    pub fn is_synced(&self) -> bool {
        self.synced.is_some()
    }

    /// Get the element type.
    pub fn el_type(&self) -> El {
        self.el_type
    }

    /// Get the text content.
    pub fn text_content(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// Get the class.
    pub fn class_name(&self) -> Option<&str> {
        self.class.as_deref()
    }

    /// Get the attributes.
    pub fn attributes(&self) -> &[(String, String)] {
        &self.attrs
    }

    /// Get the children.
    pub fn children(&self) -> &[ElementBuilder] {
        &self.children
    }

    /// Get the events.
    pub fn events(&self) -> &[(Ev, HandlerSpec)] {
        &self.events
    }

    /// The lazy runtime extensions this element hints (see [`Self::ext`]).
    pub fn extensions(&self) -> &[&'static str] {
        &self.exts
    }

    /// Get the style utility tokens.
    pub fn get_style_utils(&self) -> &[u16] {
        &self.style_utils
    }

    /// Get the style property tokens.
    pub fn get_style_props(&self) -> &[(u8, u8)] {
        &self.style_props
    }

    /// Compute a content hash of the element tree for render dedup.
    ///
    /// Hashes the deterministic visual content: element type, class, text,
    /// attributes, style tokens, morph key, events (type + handler id + param
    /// bytes), and children (recursive). Skips: synced renderer boxes, handler
    /// closures.
    ///
    /// Event params are hashed so that a re-render changing only a binding's
    /// params is re-emitted (the client re-keys the binding, e.g. re-arming a
    /// one-shot sentinel). Anti-loop contract: params must be a deterministic
    /// function of the state — never of a clock, an RNG or a hidden counter,
    /// or every render would re-emit.
    pub fn content_hash(&self) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.hash_content(&mut hasher);
        hasher.finish()
    }

    /// Hash the visual content of this element into the given hasher.
    fn hash_content(&self, hasher: &mut impl Hasher) {
        self.el_type.as_u8().hash(hasher);
        self.class.hash(hasher);
        self.text.hash(hasher);
        self.attrs.hash(hasher);
        // Hash typed attrs
        for ta in &self.typed_attrs {
            match ta {
                TypedAttr::Enum(k, v) => {
                    0u8.hash(hasher);
                    k.as_u8().hash(hasher);
                    v.as_u8().hash(hasher);
                }
                TypedAttr::Bool(k) => {
                    1u8.hash(hasher);
                    k.as_u8().hash(hasher);
                }
                TypedAttr::KeySym(k, v) => {
                    2u8.hash(hasher);
                    k.as_u8().hash(hasher);
                    v.hash(hasher);
                }
            }
        }
        self.style_utils.hash(hasher);
        self.style_props.hash(hasher);
        self.pseudo_groups.hash(hasher);
        self.breakpoint_groups.hash(hasher);
        // Morph key: part of the element's identity for later reconciliations.
        self.key.hash(hasher);
        // A synced child's identity (when it has one) is part of this element's
        // hash: the parent's render dedup must notice when its SET of keyed
        // children changes (prepend/trim of a windowed list), even though every
        // placeholder looks alike.
        self.synced.as_ref().and_then(|r| r.identity()).hash(hasher);
        // Events: type, handler identity and param bytes. Params are hashed on
        // purpose — a re-render that changes only a binding's params (e.g. a
        // sentinel's cursor) must be re-emitted, or the client never re-keys
        // the binding. Anti-loop contract: params must be a deterministic
        // function of the state (see `HandlerSpec::with_param_bytes`).
        for (ev, spec) in &self.events {
            ev.as_u8().hash(hasher);
            let id = spec.handler_id();
            if id != 0 {
                id.hash(hasher);
            } else if let Some(h) = &spec.remote_handler {
                // Same fallback the wire id uses at registration (wire_handler_id).
                h.fn_id().hash(hasher);
            }
            spec.param_bytes.hash(hasher);
        }
        // Hash target/selector bindings
        for tb in &self.target_bindings {
            tb.type_id.hash(hasher);
            tb.st.hash(hasher);
            tb.invert.hash(hasher);
        }
        for tt in &self.target_toggles {
            tt.ev.as_u8().hash(hasher);
            tt.type_id.hash(hasher);
        }
        for sb in &self.selector_bindings {
            sb.type_id.hash(hasher);
            sb.match_val.hash(hasher);
            sb.st.hash(hasher);
        }
        for ss in &self.selector_sets {
            ss.ev.as_u8().hash(hasher);
            ss.type_id.hash(hasher);
            ss.val.hash(hasher);
        }
        for tt in &self.timed_toggles {
            tt.ev.as_u8().hash(hasher);
            tt.type_id.hash(hasher);
            tt.delay_ms.hash(hasher);
        }
        for at in &self.auto_toggles {
            at.type_id.hash(hasher);
            at.delay_ms.hash(hasher);
        }
        self.live_source.hash(hasher);
        self.live_binds.hash(hasher);
        for child in &self.children {
            child.hash_content(hasher);
        }
    }
}

/// Represents how a text string should be encoded.
#[derive(Clone, Debug)]
pub enum TextEncoding {
    /// Use symbol table (traditional approach)
    Symbol(u32),
    /// Use word indices (space-separated words)
    Words(Vec<u8>),
    /// Use integer encoding (for pure numeric strings)
    Int(i32),
}

/// Context for building the DOM tree with state support.
pub struct BuildContext {
    buf: OpcodeBuffer,
    symbols: Vec<String>,
    symbol_map: HashMap<String, u32>,
    /// Remote handlers keyed by stable handler id (see [`crate::stable_handler_id`]).
    handlers: HashMap<u32, HandlerFn>,
    synced_elements: Vec<SyncedElement>,
    /// The content hash of every synced region rendered, by id: the seed of
    /// the connection's dedup, so the first update after the initial render
    /// skips what it did not change.
    synced_hashes: HashMap<u32, u64>,
    next_synced_id: u32,
    /// The synced region currently being emitted into, so nested regions record their
    /// owning parent (used to prune a swapped-out view's regions). Saved/restored
    /// around each synced region's content emission.
    current_synced_parent: Option<u32>,
    /// Word frequency counts (built during collect_symbols)
    word_counts: HashMap<String, usize>,
    /// Word table: word -> index (built after collect_symbols, before emit)
    word_indices: HashMap<String, u8>,
    /// Ordered word list (most frequent first)
    words: Vec<String>,
    /// Text encoding decisions (text -> encoding)
    text_encodings: HashMap<String, TextEncoding>,
    /// Composite style table (pre-analyzed patterns for compression)
    composite_table: crate::style_groups::CompositeTable,
    /// Cache for synced element renders (single-render path).
    /// Populated during collect_symbols, consumed during emit.
    /// This avoids rendering synced elements twice, which would produce
    /// different generate_element_id() values between passes.
    synced_render_cache: HashMap<u32, ElementBuilder>,
    /// Mapping from target TypeId to target index (u8)
    target_indices: HashMap<TypeId, u8>,
    /// Next available target index
    next_target_idx: u8,
    /// Mapping from selector TypeId to selector index (u8)
    selector_indices: HashMap<TypeId, u8>,
    /// Next available selector index
    next_selector_idx: u8,
    /// Whether any targets or selectors are used (for capsule tree-shaking)
    has_client_actions: bool,
    /// Target defaults: target_idx → default_value (for INIT_TARGET emission)
    target_defaults: HashMap<u8, bool>,
    /// Selector defaults: selector_idx → default_value (for INIT_SELECTOR emission)
    selector_defaults: HashMap<u8, u8>,
}

/// A parent region's previously-registered nested children, bucketed by state type: each entry
/// is `(wire id, renderer identity)` — the pool `emit_update_element` matches a re-render's
/// nested regions against (by identity when the renderer has one, positionally otherwise).
type NestedChildSlots = HashMap<TypeId, Vec<(u32, Option<u64>)>>;

/// Information about a synced element for later updates.
pub struct SyncedElement {
    /// Unique ID for this synced element (used in __synced_N wrapper IDs).
    pub id: u32,
    pub(crate) renderer: Box<dyn SyncedRenderer>,
    pub(crate) state_type_id: TypeId,
    /// Dependency information for fine-grained updates.
    pub deps: RendererDeps,
    /// The enclosing synced region's id, or `None` for a top-level region. Lets a
    /// region's whole subtree be pruned when its parent swaps it out (router outlet).
    pub(crate) parent: Option<u32>,
    /// The region's reads, cached at construction so an update pass borrows a
    /// slice instead of allocating a `Vec` per region per pass.
    reads: Vec<Read>,
}

impl Clone for SyncedElement {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            renderer: self.renderer.clone_box(),
            state_type_id: self.state_type_id,
            deps: self.deps,
            parent: self.parent,
            reads: self.reads.clone(),
        }
    }
}

impl SyncedElement {
    /// Create a new SyncedElement with explicit dependencies.
    ///
    /// This is primarily used for testing the fine-grained reactivity system.
    pub fn new_with_deps(
        id: u32,
        renderer: Box<dyn SyncedRenderer>,
        state_type_id: TypeId,
        deps: RendererDeps,
    ) -> Self {
        let reads = renderer.reads();
        Self {
            id,
            renderer,
            state_type_id,
            deps,
            parent: None,
            reads,
        }
    }

    /// Get the TypeId of the state type this element renders from.
    pub fn state_type_id(&self) -> TypeId {
        self.state_type_id
    }

    /// Every state this region reads; the first is the primary type (matching
    /// [`Self::state_type_id`]). The single-state case is a one-element list.
    pub fn reads(&self) -> &[Read] {
        &self.reads
    }

    /// The region's human-readable name, when it has one (see
    /// [`ElementBuilder::with_name`]); printed by `RWIRE_TRACE`.
    pub fn name(&self) -> Option<&'static str> {
        self.renderer.name()
    }

    /// A default instance for one of this region's read types, when the
    /// renderer can produce one.
    pub fn create_default_state_for(&self, type_id: TypeId) -> Option<Box<dyn Any + Send + Sync>> {
        self.renderer.default_state_for(type_id)
    }

    /// The enclosing synced region's id, or `None` for a top-level region.
    pub fn parent(&self) -> Option<u32> {
        self.parent
    }

    /// Create a default state instance for this element's state type.
    pub fn create_default_state(&self) -> Box<dyn Any + Send + Sync> {
        self.renderer.create_default_state()
    }
}

impl BuildContext {
    pub fn new() -> Self {
        Self {
            buf: OpcodeBuffer::new(),
            symbols: Vec::new(),
            symbol_map: HashMap::new(),
            handlers: HashMap::new(),
            synced_elements: Vec::new(),
            synced_hashes: HashMap::new(),
            next_synced_id: 0,
            current_synced_parent: None,
            word_counts: HashMap::new(),
            word_indices: HashMap::new(),
            words: Vec::new(),
            text_encodings: HashMap::new(),
            composite_table: crate::style_groups::CompositeTable::new(),
            synced_render_cache: HashMap::new(),
            target_indices: HashMap::new(),
            next_target_idx: 0,
            selector_indices: HashMap::new(),
            next_selector_idx: 0,
            has_client_actions: false,
            target_defaults: HashMap::new(),
            selector_defaults: HashMap::new(),
        }
    }

    /// Analyze a text string and count word frequencies.
    fn analyze_text(&mut self, text: &str) {
        // Check if it's a pure integer
        if text.parse::<i32>().is_ok() {
            return; // Will use SET_TEXT_INT
        }

        // Tokenize into words and count
        for word in text.split_whitespace() {
            *self.word_counts.entry(word.to_string()).or_insert(0) += 1;
        }
    }

    /// Build the word table after collecting all text.
    /// Call this after collect_symbols and before emit.
    pub fn build_word_table(&mut self) {
        // Sort words by frequency (most common first)
        let mut word_freq: Vec<_> = self.word_counts.drain().collect();
        word_freq.sort_by_key(|entry| std::cmp::Reverse(entry.1));

        // Only include words that appear more than once or are short common words
        // Limit to 255 words (u8 index)
        for (word, count) in word_freq.into_iter().take(255) {
            // Include if: appears multiple times, OR is a common short word
            if count > 1 || (word.len() <= 4 && count > 0) {
                let idx = self.words.len() as u8;
                self.word_indices.insert(word.clone(), idx);
                self.words.push(word);
            }
        }

        // Now decide encoding for each text string
        self.decide_text_encodings();
    }

    /// Analyze style patterns in the element tree and build composite table.
    ///
    /// Call this after collect_symbols and before emit for optimal compression.
    pub fn analyze_style_patterns(&mut self, root: &ElementBuilder) {
        let collector = crate::style_groups::collect_patterns(root);
        let analysis = crate::style_groups::analyze_patterns(&collector);
        self.composite_table = analysis.composite_table;
    }

    /// Get the composite table for capsule generation.
    pub fn composite_table(&self) -> &crate::style_groups::CompositeTable {
        &self.composite_table
    }

    /// Set the composite table directly (reuse startup table for per-connection rendering).
    pub fn set_composite_table(&mut self, table: crate::style_groups::CompositeTable) {
        self.composite_table = table;
    }

    /// Decide optimal encoding for each text string.
    fn decide_text_encodings(&mut self) {
        // Collect all text strings from symbols that look like text content
        let texts: Vec<String> = self.symbols.clone();

        for text in texts {
            let encoding = self.choose_encoding(&text);
            self.text_encodings.insert(text, encoding);
        }
    }

    /// Choose the best encoding for a text string.
    fn choose_encoding(&self, text: &str) -> TextEncoding {
        // Try integer encoding first
        // Only when the number prints back as the same text: "007", "+5" or
        // " 5" would come out as "7", "5", "5".
        if let Some(n) = text.parse::<i32>().ok().filter(|n| n.to_string() == text) {
            // Integer encoding: 3 bytes base + varint (1-5 bytes)
            // Symbol encoding: 3 bytes + symbol table entry
            // Integer is better for most numbers
            return TextEncoding::Int(n);
        }

        // Try word encoding
        let words: Vec<&str> = text.split_whitespace().collect();
        if !words.is_empty() {
            let word_indices: Vec<u8> = words
                .iter()
                .filter_map(|w| self.word_indices.get(*w).copied())
                .collect();

            // If all words are in the table, consider word encoding -- only
            // when the words joined by one space give the text back: a text
            // node's leading or trailing space, or a double space, is part of
            // the text ("cible " before a bold word), and the decoder joins
            // words with single spaces.
            if word_indices.len() == words.len() && words.join(" ") == text {
                // Word encoding cost: 3 + word_count bytes
                let word_cost = 3 + word_indices.len();
                // Symbol encoding cost: 3 bytes (but symbol adds to table)
                // For reused symbols, symbol is better
                // For unique text with common words, words may be better

                // Use word encoding if text is longer than encoding
                if text.len() > word_cost + 2 {
                    return TextEncoding::Words(word_indices);
                }
            }
        }

        // Fall back to symbol encoding
        if let Some(&idx) = self.symbol_map.get(text) {
            TextEncoding::Symbol(idx)
        } else {
            // Will be interned during emit
            TextEncoding::Symbol(0) // Placeholder
        }
    }

    /// Get the encoding for a text string.
    pub fn get_text_encoding(&self, text: &str) -> Option<&TextEncoding> {
        self.text_encodings.get(text)
    }

    /// Get the word table for emission.
    pub fn word_table(&self) -> &[String] {
        &self.words
    }

    /// Maximum number of unique symbols per render pass.
    /// Varint supports more, but this prevents unbounded memory growth from buggy renderers.
    const MAX_SYMBOLS: usize = 16_384;

    fn intern(&mut self, s: &str) -> u32 {
        if let Some(&idx) = self.symbol_map.get(s) {
            return idx;
        }
        assert!(
            self.symbols.len() < Self::MAX_SYMBOLS,
            "symbol table overflow: exceeded {} unique symbols",
            Self::MAX_SYMBOLS
        );
        // Symbol indices start at 0x80 and can grow with varint encoding
        let idx = 0x80 + self.symbols.len() as u32;
        self.symbols.push(s.to_string());
        self.symbol_map.insert(s.to_string(), idx);
        idx
    }

    /// Get a symbol from the map, or intern it if not found.
    /// This handles dynamically generated strings that weren't collected during collect_symbols.
    fn get_or_intern_symbol(&mut self, s: &str) -> u32 {
        if let Some(&idx) = self.symbol_map.get(s) {
            idx
        } else {
            // Symbol wasn't collected - intern it now
            // This can happen with dynamically generated IDs
            self.intern(s)
        }
    }

    /// Register a handler under its stable id (idempotent), returning the id
    /// to emit in the bind opcode.
    fn register_remote_handler(&mut self, spec: &HandlerSpec, handler: &HandlerFn) -> u32 {
        let id = wire_handler_id(spec, handler);
        self.handlers.entry(id).or_insert_with(|| handler.clone());
        id
    }

    /// Collect all symbols from an element tree (first pass).
    /// Also tracks used element and event types for tree shaking.
    ///
    /// Synced regions render through [`SyncedRenderer::render_with_states`] with
    /// a one-entry lookup holding only the `state` passed here (keyed by its
    /// TypeId): a single-state region resolves its one read exactly as before,
    /// while a multi-state region's other reads stay unresolved and it renders
    /// `None` — pass a full state map to [`Self::collect_symbols_multi`] instead
    /// (the server does whenever it holds more than one state).
    ///
    /// Note: Synced element IDs are no longer interned as symbols - they use
    /// dedicated CREATE_SYNCED/GET_SYNCED opcodes with varint encoding.
    pub fn collect_symbols(&mut self, el: &ElementBuilder, state: &dyn Any) {
        // If this is a synced element, render it first with state
        if let Some(renderer) = &el.synced {
            if let Some(rendered) = renderer.render_with_states(&single_state_lookup(state)) {
                self.collect_symbols(&rendered, state);
            }
            return;
        }

        if let Some(ref text) = el.text {
            self.analyze_text(text);
            self.intern(text);
        }
        if let Some(ref class) = el.class {
            self.intern(class);
        }
        for (key, value) in &el.attrs {
            self.intern(key);
            self.intern(value);
        }
        // Intern string values in typed attrs (Enum/Bool need no interning)
        for ta in &el.typed_attrs {
            if let TypedAttr::KeySym(_, value) = ta {
                self.intern(value);
            }
        }
        // Register target/selector types and client actions
        self.register_client_actions(el);
        // Process synced children - just track the ID counter, no symbol interning needed
        for child in &el.children {
            if child.synced.is_some() {
                // Track synced ID but don't intern - using CREATE_SYNCED opcode instead
                self.next_synced_id += 1;
            }
            self.collect_symbols(child, state);
        }
    }

    /// Collect all symbols from an element tree with multi-state support.
    /// Each synced element is rendered with its corresponding state type.
    ///
    /// Note: Synced element IDs are no longer interned as symbols - they use
    /// dedicated CREATE_SYNCED/GET_SYNCED opcodes with varint encoding.
    pub fn collect_symbols_multi(
        &mut self,
        el: &ElementBuilder,
        states: &HashMap<TypeId, &(dyn Any + Send + Sync)>,
    ) {
        // If this is a synced element, render it once and cache for emit pass
        if let Some(renderer) = &el.synced {
            let synced_id = self.next_synced_id;
            self.next_synced_id += 1;

            // Render once, cache result for emit pass (single-render path)
            let lookup = state_lookup(states);
            if let Some(rendered) = renderer.render_with_states(&lookup) {
                self.collect_symbols_multi(&rendered, states);
                self.synced_render_cache.insert(synced_id, rendered);
            }
            return;
        }

        if let Some(ref text) = el.text {
            self.analyze_text(text);
            self.intern(text);
        }
        if let Some(ref class) = el.class {
            self.intern(class);
        }
        for (key, value) in &el.attrs {
            self.intern(key);
            self.intern(value);
        }
        // Intern string values in typed attrs (Enum/Bool need no interning)
        for ta in &el.typed_attrs {
            if let TypedAttr::KeySym(_, value) = ta {
                self.intern(value);
            }
        }
        // Register target/selector types and client actions
        self.register_client_actions(el);
        // Process children
        for child in &el.children {
            self.collect_symbols_multi(child, states);
        }
    }

    /// Emit opcodes for an element tree (second pass).
    ///
    /// Like [`Self::collect_symbols`], synced regions render through
    /// [`SyncedRenderer::render_with_states`] with a one-entry lookup holding
    /// only `state`: a multi-state region renders `None` here — use
    /// [`Self::emit_multi`] with a full state map for those.
    pub fn emit(&mut self, el: &ElementBuilder, state: &dyn Any) -> u32 {
        // Reset synced_id counter - we increment again during emit
        self.next_synced_id = 0;

        // Build word table and decide text encodings
        self.build_word_table();

        // Emit symbol table first (only on first call)
        if !self.symbols.is_empty() {
            self.buf.begin_symbols(self.symbols.len() as u32);
            for sym in self.symbols.drain(..) {
                self.buf.add_symbol(&sym);
            }
        }

        // Emit word table if we have words
        if !self.words.is_empty() {
            self.buf.begin_word_table(self.words.len() as u8);
            for word in &self.words {
                self.buf.add_word(word);
            }
        }

        // Emit composite table if we have composites
        if !self.composite_table.is_empty() {
            self.buf.composite_table(&self.composite_table);
        }

        // Emit INIT_TARGET and INIT_SELECTOR for all registered types
        if self.has_client_actions {
            self.emit_client_action_inits();
        }

        self.emit_element(el, None, state)
    }

    /// Emit opcodes for an element tree with multi-state support.
    pub fn emit_multi(&mut self, el: &ElementBuilder) -> u32 {
        // Reset synced_id counter - we increment again during emit
        self.next_synced_id = 0;

        // Build word table and decide text encodings
        self.build_word_table();

        // Emit symbol table first (only on first call)
        if !self.symbols.is_empty() {
            self.buf.begin_symbols(self.symbols.len() as u32);
            for sym in self.symbols.drain(..) {
                self.buf.add_symbol(&sym);
            }
        }

        // Emit word table if we have words
        if !self.words.is_empty() {
            self.buf.begin_word_table(self.words.len() as u8);
            for word in &self.words {
                self.buf.add_word(word);
            }
        }

        // Emit composite table if we have composites
        if !self.composite_table.is_empty() {
            self.buf.composite_table(&self.composite_table);
        }

        // Emit INIT_TARGET and INIT_SELECTOR for all registered types
        if self.has_client_actions {
            self.emit_client_action_inits();
        }

        self.emit_element_multi(el, None)
    }

    /// Emit text content using the best encoding.
    fn emit_text(&mut self, ref_idx: u32, text: &str) {
        match self.text_encodings.get(text) {
            Some(TextEncoding::Int(n)) => {
                self.buf.set_text_int(ref_idx, *n);
            }
            Some(TextEncoding::Words(indices)) => {
                self.buf.set_text_words(ref_idx, indices);
            }
            _ => {
                // Fall back to symbol encoding
                let sym = self.get_or_intern_symbol(text);
                self.buf.set_text(ref_idx, sym);
            }
        }
    }

    fn emit_element(
        &mut self,
        el: &ElementBuilder,
        parent_ref: Option<u32>,
        state: &dyn Any,
    ) -> u32 {
        // If this is a synced element, render it and wrap with an ID
        if let Some(renderer) = &el.synced {
            let synced_id = self.next_synced_id;
            self.next_synced_id += 1;

            // Store the synced element info for later updates
            self.synced_elements.push(SyncedElement {
                id: synced_id,
                state_type_id: renderer.state_type_id(),
                renderer: renderer.clone_box(),
                deps: renderer.deps(),
                parent: self.current_synced_parent,
                reads: renderer.reads(),
            });

            if let Some(rendered) = renderer.render_with_states(&single_state_lookup(state)) {
                self.synced_hashes
                    .insert(synced_id, rendered.content_hash());
                // Use CREATE_SYNCED opcode - more compact than CREATE span + SET_ATTR id
                let ref_idx = self.buf.create_synced(synced_id);
                // The synced element's own style tokens land on the wrapper —
                // regions can be flex items (`render_x().st([St::Flex1, ...])`).
                emit_wrapper_styles(&mut self.buf, ref_idx, el);

                // Emit the rendered content as a child, tagging nested regions with this
                // region as their parent.
                let saved_parent = self.current_synced_parent;
                self.current_synced_parent = Some(synced_id);
                self.emit_element(&rendered, Some(ref_idx), state);
                self.current_synced_parent = saved_parent;

                // Append wrapper to parent
                if let Some(parent) = parent_ref {
                    self.buf.append(parent, ref_idx);
                } else {
                    self.buf.append_to_body(ref_idx);
                }

                return ref_idx;
            }
        }

        for e in &el.exts {
            self.buf.ref_ext(e);
        }
        let ref_idx = self.buf.create(el.el_type.as_u8());

        if let Some(ref class) = el.class {
            let sym = self.get_or_intern_symbol(class);
            self.buf.set_class(ref_idx, sym);
        }

        if let Some(ref text) = el.text {
            self.emit_text(ref_idx, text);
        }

        for (key, value) in &el.attrs {
            let key_sym = self.get_or_intern_symbol(key);
            let val_sym = self.get_or_intern_symbol(value);
            self.buf.set_attr(ref_idx, key_sym, val_sym);
        }

        // Emit typed attributes (binary-encoded)
        for ta in &el.typed_attrs {
            match ta {
                TypedAttr::Enum(key, value) => {
                    self.buf.set_attr_enum(ref_idx, key.as_u8(), value.as_u8());
                }
                TypedAttr::Bool(key) => {
                    self.buf.set_attr_bool(ref_idx, key.as_u8());
                }
                TypedAttr::KeySym(key, value) => {
                    let val_sym = self.get_or_intern_symbol(value);
                    self.buf.set_attr_key_sym(ref_idx, key.as_u8(), val_sym);
                }
            }
        }

        // Emit style tokens (binary-encoded styles)
        if !el.style_utils.is_empty() {
            // Check if this pattern has a composite
            if let Some(composite_id) = self.composite_table.get_composite_id(&el.style_utils) {
                self.buf.style_composite(ref_idx, composite_id);
            } else if el.style_utils.len() >= 3 {
                // Use STYLE_MULTI for 3+ utilities
                self.buf.style_multi(ref_idx, &el.style_utils);
            } else {
                // Individual STYLE_UTIL for 1-2 utilities
                for &util in &el.style_utils {
                    self.buf.style_util(ref_idx, util);
                }
            }
        }

        // Emit style property+value pairs
        for &(prop, value) in &el.style_props {
            self.buf.style_prop(ref_idx, prop, value);
        }

        // Emit pseudo-class groups
        for (pc_code, st_codes) in &el.pseudo_groups {
            self.buf.style_pseudo(ref_idx, *pc_code, st_codes);
        }

        // Emit breakpoint groups
        for (bp_code, st_codes) in &el.breakpoint_groups {
            self.buf.style_breakpoint(ref_idx, *bp_code, st_codes);
        }

        // Emit client action bindings (targets & selectors)
        self.emit_client_action_bindings(ref_idx, el);
        // Morph key for keyed reordering
        if let Some(k) = el.key {
            self.buf.set_key(ref_idx, k);
        }
        if el.resize_handle {
            self.buf.bind_resize(ref_idx);
        }
        // Bind events
        for (ev, handler_spec) in &el.events {
            if let Some(handler) = &handler_spec.remote_handler {
                let handler_idx = self.register_remote_handler(handler_spec, handler);

                if *ev == Ev::Visible {
                    let empty = Vec::new();
                    let params = handler_spec.param_bytes.as_ref().unwrap_or(&empty);
                    self.buf.bind_sentinel(ref_idx, handler_idx, params);
                } else if let Some(param_bytes) = &handler_spec.param_bytes {
                    self.buf
                        .bind_remote_param(ref_idx, ev.as_u8(), handler_idx, param_bytes);
                } else if handler_spec.debounce_ms > 0 {
                    self.buf.bind_debounced(
                        ref_idx,
                        ev.as_u8(),
                        handler_idx,
                        handler_spec.debounce_ms,
                    );
                } else {
                    self.buf.bind_remote(ref_idx, ev.as_u8(), handler_idx);
                }
            }
        }

        // Emit children
        for child in &el.children {
            self.emit_element(child, Some(ref_idx), state);
        }

        // Append to parent
        if let Some(parent) = parent_ref {
            self.buf.append(parent, ref_idx);
        } else {
            self.buf.append_to_body(ref_idx);
        }

        ref_idx
    }

    /// Emit an element with multi-state support.
    fn emit_element_multi(&mut self, el: &ElementBuilder, parent_ref: Option<u32>) -> u32 {
        // If this is a synced element, use the cached render from collect_symbols_multi
        if let Some(renderer) = &el.synced {
            let synced_id = self.next_synced_id;
            self.next_synced_id += 1;

            // Store the synced element info for later updates
            self.synced_elements.push(SyncedElement {
                id: synced_id,
                state_type_id: renderer.state_type_id(),
                renderer: renderer.clone_box(),
                deps: renderer.deps(),
                parent: self.current_synced_parent,
                reads: renderer.reads(),
            });

            // Use cached render from collect_symbols_multi (single-render path)
            if let Some(rendered) = self.synced_render_cache.remove(&synced_id) {
                self.synced_hashes
                    .insert(synced_id, rendered.content_hash());
                let ref_idx = self.buf.create_synced(synced_id);
                emit_wrapper_styles(&mut self.buf, ref_idx, el);
                let saved_parent = self.current_synced_parent;
                self.current_synced_parent = Some(synced_id);
                self.emit_element_multi(&rendered, Some(ref_idx));
                self.current_synced_parent = saved_parent;

                if let Some(parent) = parent_ref {
                    self.buf.append(parent, ref_idx);
                } else {
                    self.buf.append_to_body(ref_idx);
                }

                return ref_idx;
            }
            return 0;
        }

        for e in &el.exts {
            self.buf.ref_ext(e);
        }
        let ref_idx = self.buf.create(el.el_type.as_u8());

        if let Some(ref class) = el.class {
            let sym = self.get_or_intern_symbol(class);
            self.buf.set_class(ref_idx, sym);
        }

        if let Some(ref text) = el.text {
            self.emit_text(ref_idx, text);
        }

        for (key, value) in &el.attrs {
            let key_sym = self.get_or_intern_symbol(key);
            let val_sym = self.get_or_intern_symbol(value);
            self.buf.set_attr(ref_idx, key_sym, val_sym);
        }

        // Emit typed attributes (binary-encoded)
        for ta in &el.typed_attrs {
            match ta {
                TypedAttr::Enum(key, value) => {
                    self.buf.set_attr_enum(ref_idx, key.as_u8(), value.as_u8());
                }
                TypedAttr::Bool(key) => {
                    self.buf.set_attr_bool(ref_idx, key.as_u8());
                }
                TypedAttr::KeySym(key, value) => {
                    let val_sym = self.get_or_intern_symbol(value);
                    self.buf.set_attr_key_sym(ref_idx, key.as_u8(), val_sym);
                }
            }
        }

        // Emit style tokens (binary-encoded styles)
        if !el.style_utils.is_empty() {
            // Check if this pattern has a composite
            if let Some(composite_id) = self.composite_table.get_composite_id(&el.style_utils) {
                self.buf.style_composite(ref_idx, composite_id);
            } else if el.style_utils.len() >= 3 {
                // Use STYLE_MULTI for 3+ utilities
                self.buf.style_multi(ref_idx, &el.style_utils);
            } else {
                // Individual STYLE_UTIL for 1-2 utilities
                for &util in &el.style_utils {
                    self.buf.style_util(ref_idx, util);
                }
            }
        }

        // Emit style property+value pairs
        for &(prop, value) in &el.style_props {
            self.buf.style_prop(ref_idx, prop, value);
        }

        // Emit pseudo-class groups
        for (pc_code, st_codes) in &el.pseudo_groups {
            self.buf.style_pseudo(ref_idx, *pc_code, st_codes);
        }

        // Emit breakpoint groups
        for (bp_code, st_codes) in &el.breakpoint_groups {
            self.buf.style_breakpoint(ref_idx, *bp_code, st_codes);
        }

        // Emit client action bindings (targets & selectors)
        self.emit_client_action_bindings(ref_idx, el);
        // Morph key for keyed reordering
        if let Some(k) = el.key {
            self.buf.set_key(ref_idx, k);
        }
        if el.resize_handle {
            self.buf.bind_resize(ref_idx);
        }
        // Bind events
        for (ev, handler_spec) in &el.events {
            if let Some(handler) = &handler_spec.remote_handler {
                let handler_idx = self.register_remote_handler(handler_spec, handler);

                if *ev == Ev::Visible {
                    let empty = Vec::new();
                    let params = handler_spec.param_bytes.as_ref().unwrap_or(&empty);
                    self.buf.bind_sentinel(ref_idx, handler_idx, params);
                } else if let Some(param_bytes) = &handler_spec.param_bytes {
                    self.buf
                        .bind_remote_param(ref_idx, ev.as_u8(), handler_idx, param_bytes);
                } else if handler_spec.debounce_ms > 0 {
                    self.buf.bind_debounced(
                        ref_idx,
                        ev.as_u8(),
                        handler_idx,
                        handler_spec.debounce_ms,
                    );
                } else {
                    self.buf.bind_remote(ref_idx, ev.as_u8(), handler_idx);
                }
            }
        }

        // Emit children
        for child in &el.children {
            self.emit_element_multi(child, Some(ref_idx));
        }

        // Append to parent
        if let Some(parent) = parent_ref {
            self.buf.append(parent, ref_idx);
        } else {
            self.buf.append_to_body(ref_idx);
        }

        ref_idx
    }

    /// Finish building and return the bytes.
    pub fn finish(mut self) -> Bytes {
        self.buf.end();
        self.buf.finish()
    }

    /// The class-referenced style rules emitted so far (for lazy CSS delivery).
    pub fn referenced_styles(&self) -> &BTreeSet<StyleKey> {
        self.buf.referenced_styles()
    }

    /// Finish building, prepending a `STYLE_DEF` block for any class-referenced
    /// rules not yet sent to this connection (`sent`). Used for the initial DOM so
    /// the styles it uses are delivered alongside it. See
    /// `docs/archive/tree-shaking-redesign.md` (Phase 2).
    pub fn finish_with_style_defs(
        mut self,
        sent: &mut HashSet<StyleKey>,
        sent_maps: &mut HashSet<(u8, u8)>,
    ) -> Bytes {
        self.buf.end();
        // Names (MAP_DEF) before CSS (STYLE_DEF); both land before the body that uses them.
        let mut prefix = mod_def_prefix(self.buf.referenced_exts());
        prefix.extend_from_slice(&map_def_prefix(self.buf.referenced_names(), sent_maps));
        prefix.extend_from_slice(&style_def_prefix(self.buf.referenced_styles(), sent));
        let body = self.buf.finish();
        prepend(prefix, body)
    }

    /// Get the registered remote handlers, keyed by stable handler id.
    pub fn handlers(&self) -> &HashMap<u32, HandlerFn> {
        &self.handlers
    }

    /// Take the synced elements.
    pub fn take_synced_elements(&mut self) -> Vec<SyncedElement> {
        std::mem::take(&mut self.synced_elements)
    }

    /// Take the content hashes of the synced regions rendered, by id: what
    /// the connection's update dedup starts from.
    pub fn take_synced_hashes(&mut self) -> HashMap<u32, u64> {
        std::mem::take(&mut self.synced_hashes)
    }

    /// Get the symbol map for tracking sent symbols.
    ///
    /// This returns a clone of the symbol map after rendering, which can be
    /// used to track which symbols were sent to the client for incremental
    /// symbol updates.
    pub fn take_symbol_map(&self) -> HashMap<String, u32> {
        self.symbol_map.clone()
    }

    /// Snapshot the target/selector index assignments made during this render.
    ///
    /// Synced updates re-render regions with a free `emit_update_element` that has
    /// no `BuildContext`, so the connection keeps this snapshot to re-emit
    /// `BIND_TARGET`/`BIND_SELECTOR`/etc against the same client-side slots.
    pub fn client_action_indices(&self) -> ClientActionIndices {
        ClientActionIndices {
            targets: self.target_indices.clone(),
            selectors: self.selector_indices.clone(),
        }
    }

    /// Get or assign a u8 index for a target TypeId.
    fn get_or_create_target_idx(&mut self, type_id: TypeId, default: bool) -> u8 {
        if let Some(&idx) = self.target_indices.get(&type_id) {
            return idx;
        }
        let idx = self.next_target_idx;
        self.next_target_idx += 1;
        self.target_indices.insert(type_id, idx);
        self.target_defaults.insert(idx, default);
        self.has_client_actions = true;
        idx
    }

    /// Get or assign a u8 index for a selector TypeId.
    fn get_or_create_selector_idx(&mut self, type_id: TypeId, default_val: u8) -> u8 {
        if let Some(&idx) = self.selector_indices.get(&type_id) {
            return idx;
        }
        let idx = self.next_selector_idx;
        self.next_selector_idx += 1;
        self.selector_indices.insert(type_id, idx);
        self.selector_defaults.insert(idx, default_val);
        self.has_client_actions = true;
        idx
    }

    /// Register all target/selector types from an element's bindings.
    fn register_client_actions(&mut self, el: &ElementBuilder) {
        for tb in &el.target_bindings {
            self.get_or_create_target_idx(tb.type_id, tb.default);
        }
        for tt in &el.target_toggles {
            // Ensure the target type is registered even if only toggles exist
            self.get_or_create_target_idx(tt.type_id, false);
        }
        for sb in &el.selector_bindings {
            self.get_or_create_selector_idx(sb.type_id, sb.default_val);
        }
        for ss in &el.selector_sets {
            // Ensure the selector type is registered even if only sets exist
            self.get_or_create_selector_idx(ss.type_id, 0);
        }
        for tt in &el.timed_toggles {
            self.get_or_create_target_idx(tt.type_id, false);
        }
        for at in &el.auto_toggles {
            self.get_or_create_target_idx(at.type_id, false);
        }
    }

    /// Emit INIT_TARGET and INIT_SELECTOR opcodes for all registered types.
    /// Called once at the start of the opcode stream.
    fn emit_client_action_inits(&mut self) {
        for (&idx, &default) in &self.target_defaults.clone() {
            self.buf.init_target(idx, default);
        }
        for (&idx, &default) in &self.selector_defaults.clone() {
            self.buf.init_selector(idx, default);
        }
    }

    /// Emit target/selector binding and trigger opcodes for an element.
    fn emit_client_action_bindings(&mut self, ref_idx: u32, el: &ElementBuilder) {
        emit_live_bindings(&mut self.buf, ref_idx, el);
        for tb in &el.target_bindings {
            let idx = self.target_indices[&tb.type_id];
            self.buf.bind_target(ref_idx, idx, tb.st, tb.invert);
        }
        for tt in &el.target_toggles {
            let idx = self.target_indices[&tt.type_id];
            self.buf.bind_toggle(ref_idx, tt.ev.as_u8(), idx);
        }
        for sb in &el.selector_bindings {
            let idx = self.selector_indices[&sb.type_id];
            self.buf.bind_selector(ref_idx, idx, sb.match_val, sb.st);
        }
        for ss in &el.selector_sets {
            let idx = self.selector_indices[&ss.type_id];
            self.buf.bind_select(ref_idx, ss.ev.as_u8(), idx, ss.val);
        }
        for tt in &el.timed_toggles {
            let idx = self.target_indices[&tt.type_id];
            self.buf
                .bind_timed_toggle(ref_idx, tt.ev.as_u8(), idx, tt.delay_ms);
        }
        for at in &el.auto_toggles {
            let idx = self.target_indices[&at.type_id];
            self.buf.auto_toggle(idx, at.delay_ms);
        }
    }
}

impl Default for BuildContext {
    fn default() -> Self {
        Self::new()
    }
}

/// Target/selector index assignments captured from the initial render.
///
/// Client-side actions (`.target()`, `.toggle()`, `.selector()`, `.timed_toggle()`,
/// auto-toggles) reference a per-`TypeId` `u8` slot that is `INIT`-ed once in the
/// initial DOM. A synced re-render regenerates the elements carrying those
/// bindings, so the connection holds these indices to re-emit the per-element
/// `BIND_*` opcodes against the same slots. (The `INIT_*` of a known slot is not
/// repeated — the client retains it.) A type first met in an update — absent
/// from the first render, e.g. a reload that first rendered another page — gets
/// the next slot and its `INIT_*` in that update.
#[derive(Default, Clone)]
pub struct ClientActionIndices {
    /// TypeId → target slot index.
    pub targets: HashMap<TypeId, u8>,
    /// TypeId → selector slot index.
    pub selectors: HashMap<TypeId, u8>,
}

impl ClientActionIndices {
    /// The slot of target `type_id`; a new one is allocated and `INIT_TARGET`-ed
    /// into `buf` (before any binding that uses it) when the type is unknown.
    fn target_slot(&mut self, buf: &mut OpcodeBuffer, type_id: TypeId, default: bool) -> u8 {
        if let Some(&idx) = self.targets.get(&type_id) {
            return idx;
        }
        // Slots are allocated densely from 0, here as at initial render.
        let idx = self.targets.len() as u8;
        buf.init_target(idx, default);
        self.targets.insert(type_id, idx);
        idx
    }

    /// The slot of selector `type_id`, allocated and `INIT_SELECTOR`-ed like
    /// [`Self::target_slot`].
    fn selector_slot(&mut self, buf: &mut OpcodeBuffer, type_id: TypeId, default: u8) -> u8 {
        if let Some(&idx) = self.selectors.get(&type_id) {
            return idx;
        }
        let idx = self.selectors.len() as u8;
        buf.init_selector(idx, default);
        self.selectors.insert(type_id, idx);
        idx
    }
}

/// Type alias for the optional per-connection set of CSS rules already delivered.
pub type SentCss<'a> = Option<&'a mut HashSet<StyleKey>>;

/// Build an update for synced elements with multi-state support.
///
/// Each synced element will be rendered with its corresponding state type.
/// Handlers are passed to enable event rebinding on dynamically created elements.
/// New handlers discovered during re-render will be added to the handlers vector.
///
/// The `changes` parameter specifies which state fields were modified by the handler.
/// Only synced elements whose dependencies overlap with the changed fields will be
/// re-rendered. This provides zero-runtime overhead filtering using u64 bitmask operations.
///
/// Nested synced elements are properly handled: when a parent synced element
/// re-renders, any nested synced elements within its content are wrapped with
/// their correct IDs so subsequent updates can find them.
///
/// Note: This function uses GET_SYNCED opcodes with varint-encoded IDs instead of
/// GET_BY_ID with symbol table entries for "__synced_N" strings. This significantly
/// reduces update message sizes (~15 bytes per synced element).
/// The `RWIRE_TRACE` label of a region: its wire id, plus its name when it has
/// one (`3 (agent_window)`).
fn trace_label(id: u32, name: Option<&str>) -> String {
    match name {
        Some(name) => format!("{id} ({name})"),
        None => id.to_string(),
    }
}

pub fn build_synced_update_multi(
    synced: &[SyncedElement],
    states: &HashMap<TypeId, &(dyn Any + Send + Sync)>,
    handlers: &mut std::collections::HashMap<u32, HandlerFn>,
    changes: ChangeSet,
) -> Bytes {
    build_synced_update_with_known_symbols(
        synced, states, handlers, changes, None, None, None, None, None, None, None, 0, None,
    )
}

/// Build an update for synced elements with incremental symbol support.
///
/// This is the same as `build_synced_update_multi` but supports tracking which
/// symbols have already been sent to the client. If `known_symbols` is provided:
/// - Only new symbols are sent using SYMBOLS_EXTEND
/// - Known symbols use their existing indices
/// - `known_symbols` is updated with any new symbols after this call
///
/// **TypeId filtering**: If `changed_state_type_id` is provided, only synced elements
/// bound to that state type are re-rendered. This skips irrelevant renderers when
/// a handler modifies only one state type.
///
/// **Render hash dedup**: If `prev_hashes` is provided, the content hash of each
/// rendered element is compared with the previous hash. If identical, the element
/// is skipped (no opcodes emitted). This avoids redundant DOM updates.
///
/// This can reduce update message sizes by 50-90% for repeated updates.
#[allow(clippy::too_many_arguments)]
pub fn build_synced_update_with_known_symbols(
    synced: &[SyncedElement],
    states: &HashMap<TypeId, &(dyn Any + Send + Sync)>,
    handlers: &mut std::collections::HashMap<u32, HandlerFn>,
    changes: ChangeSet,
    known_symbols: Option<&mut HashMap<String, u32>>,
    changed_state_type_id: Option<TypeId>,
    mut prev_hashes: Option<&mut HashMap<u32, u64>>,
    sent_css: SentCss<'_>,
    sent_maps: SentMaps<'_>,
    discovered_out: Option<&mut Vec<SyncedElement>>,
    rerendered_out: Option<&mut Vec<u32>>,
    synced_id_floor: u32,
    mut client_actions: Option<&mut ClientActionIndices>,
) -> Bytes {
    let mut buf = OpcodeBuffer::new();

    // Collect all symbols first (but NOT synced element IDs - those use GET_SYNCED opcode)
    let mut new_symbols: Vec<String> = Vec::new();

    // Work directly on the connection's known-symbol map when present, rather than
    // cloning the whole table in (and writing it back out) on every event. New
    // strings are interned into this map in place and the delta tracked in
    // `new_symbols` for the SYMBOLS_EXTEND opcode; the connection's map is thus
    // updated as a side effect, exactly as before but without the O(N) clones.
    // Without a known map (full render) a local map backs the same logic.
    let had_known = known_symbols.is_some();
    let mut local_map: HashMap<String, u32> = HashMap::new();
    let symbol_map: &mut HashMap<String, u32> = match known_symbols {
        Some(known) => known,
        None => &mut local_map,
    };

    // New symbols are assigned indices immediately after the ones already known.
    let next_symbol_idx: u32 = 0x80u32 + symbol_map.len() as u32;
    let mut current_next_idx = next_symbol_idx;

    // Single-render path: render each synced element ONCE and cache the result.
    // This avoids the double-render problem where non-deterministic values
    // (like generate_element_id()) produce different outputs between symbol
    // collection and emission passes.
    //
    // The counter starts at `synced_id_floor` so newly-introduced regions get ids
    // above any the client may still hold from a just-removed region (a router view
    // swap) — reusing an id would make the client morph preserve the stale span.
    let mut synced_counter: u32 = synced_id_floor;
    let mut has_updates = false;
    let mut rendered_cache: HashMap<u32, ElementBuilder> = HashMap::new();
    // Existing nested regions whose renderer was refreshed by a parent re-render.
    let mut refreshed: Vec<SyncedElement> = Vec::new();

    // Single O(synced) pass: index every region's children by (parent, state type) —
    // each with its renderer identity, for identity-first matching — and find the
    // highest existing id. Children stay in `synced` order within each bucket,
    // matching positional reuse order.
    let mut children_by_parent: HashMap<u32, NestedChildSlots> = HashMap::new();
    let mut emit_synced_counter: u32 = synced_id_floor;
    for s in synced {
        if s.id >= emit_synced_counter {
            emit_synced_counter = s.id + 1;
        }
        if let Some(parent) = s.parent {
            children_by_parent
                .entry(parent)
                .or_default()
                .entry(s.state_type_id)
                .or_default()
                .push((s.id, s.renderer.identity()));
        }
    }
    // Nested regions the render-pass cascade already re-rendered (matched children
    // of a re-rendered parent), emitted or not: the outer loop must not render them
    // a second time with their stored (older) renderer.
    let mut cascade_touched: HashSet<u32> = HashSet::new();
    let no_children: NestedChildSlots = HashMap::new();

    let trace = std::env::var_os("RWIRE_TRACE").is_some();
    for se in synced {
        // Track the highest synced ID to know where nested ones start
        if se.id >= synced_counter {
            synced_counter = se.id + 1;
        }

        // Already rendered as a nested region of a parent re-rendered above (with
        // the parent's fresh renderer, which takes precedence over the stored one).
        // `cascade_touched` covers the children the cascade re-rendered even when
        // their output was unchanged: re-rendering them here with the stored (old)
        // renderer would only burn CPU — the fresh render already proved the
        // content unchanged.
        if rendered_cache.contains_key(&se.id) || cascade_touched.contains(&se.id) {
            continue;
        }

        // Layer 1: the changed type must be one of the region's reads (for a
        // single-state region, its one read — unchanged behaviour).
        let reads = se.reads();
        if let Some(changed_id) = changed_state_type_id {
            if !reads.iter().any(|read| read.type_id == changed_id) {
                if trace {
                    eprintln!(
                        "[rwire-trace] se={} skip: state-type",
                        trace_label(se.id, se.renderer.name())
                    );
                }
                continue;
            }
        }

        // The mask check uses the matching read's deps (any read's deps when no
        // changed type is given), so a change to an untouched field of one state
        // does not re-render the region.
        let needs_update = match changed_state_type_id {
            Some(changed_id) => reads
                .iter()
                .find(|read| read.type_id == changed_id)
                .map(|read| read.deps)
                .unwrap_or(se.deps)
                .needs_update(changes),
            None => reads.iter().any(|read| read.deps.needs_update(changes)),
        };
        if !needs_update {
            if trace {
                eprintln!(
                    "[rwire-trace] se={} skip: deps mask={:#x} always={} changes={:?}",
                    trace_label(se.id, se.renderer.name()),
                    se.deps.mask,
                    se.deps.always,
                    changes
                );
            }
            continue;
        }

        // Render once, use for both symbol collection and emission. Every read
        // resolves from the pass's map or, when the type is missing from it (a
        // region discovered mid-pass may read a memory state never seeded),
        // from a fresh default of that read; a read that cannot be resolved
        // yields None, as before.
        if let Some(rendered) = render_in_pass(&*se.renderer, reads, states) {
            // Layer 2: emit the region itself only if its output changed.
            let parent_changed = match prev_hashes {
                Some(ref mut hashes) => {
                    let hash = rendered.content_hash();
                    if hashes.get(&se.id) == Some(&hash) {
                        if trace {
                            eprintln!("[rwire-trace] se={} skip: hash unchanged", se.id);
                        }
                        false
                    } else {
                        hashes.insert(se.id, hash);
                        true
                    }
                }
                None => true,
            };
            if parent_changed {
                collect_symbols_recursive_with_known(
                    &rendered,
                    &mut new_symbols,
                    symbol_map,
                    &mut current_next_idx,
                    &mut synced_counter,
                    states,
                );
                has_updates = true;
            }
            if trace {
                eprintln!(
                    "[rwire-trace] se={} RENDER",
                    trace_label(se.id, se.renderer.name())
                );
            }

            // A nested region's content is a function of its parent's render (a
            // closure region captures values from it), so every EXISTING nested
            // region of a re-rendered parent is re-rendered with the parent's
            // fresh renderer — even when the parent's own output (often just the
            // nested placeholder) is unchanged. Matching mirrors the emit pass:
            // by identity when the renderer has one, else by state type in
            // document order, against this parent's children.
            let mut pending: Vec<(u32, Vec<Box<dyn SyncedRenderer>>)> =
                vec![(se.id, nested_synced_renderers(&rendered))];
            if parent_changed {
                rendered_cache.insert(se.id, rendered);
            }
            while let Some((parent_id, renderers)) = pending.pop() {
                let ids_by_type = children_by_parent.get(&parent_id).unwrap_or(&no_children);
                let mut consumed_ids: HashSet<u32> = HashSet::new();
                for renderer in renderers {
                    let tid = renderer.state_type_id();
                    let wanted = renderer.identity();
                    let Some(child_id) = ids_by_type.get(&tid).and_then(|slots| {
                        slots
                            .iter()
                            .find(|(id, identity)| {
                                !consumed_ids.contains(id) && *identity == wanted
                            })
                            .map(|(id, _)| *id)
                    }) else {
                        continue; // genuinely new: built inline by the emit pass
                    };
                    consumed_ids.insert(child_id);
                    cascade_touched.insert(child_id);
                    let reads = renderer.reads();
                    // Multi-read resolution: render_in_pass resolves EVERY read
                    // of the child (from the pass's state map or a fresh default
                    // of that read). The single-state render_with_state would
                    // leave a multi-state child's secondary reads unresolved and
                    // return None — and since its id already landed in
                    // cascade_touched, the outer loop would skip it, leaving the
                    // child stale (0 bytes) while a single-state sibling updates.
                    let child_render = render_in_pass(&*renderer, &reads, states);
                    // The connection adopts the fresh renderer either way.
                    refreshed.push(SyncedElement {
                        id: child_id,
                        state_type_id: tid,
                        renderer: renderer.clone_box(),
                        deps: renderer.deps(),
                        parent: Some(parent_id),
                        reads,
                    });
                    let Some(child) = child_render else {
                        continue;
                    };
                    // The cascade must reach this child's own nested regions
                    // even when its output is unchanged: they are re-created by
                    // this render and may capture new values, so a change of an
                    // outer state reaches level 3+ through an unchanged parent.
                    pending.push((child_id, nested_synced_renderers(&child)));
                    let child_changed = match prev_hashes {
                        Some(ref mut hashes) => {
                            let hash = child.content_hash();
                            if hashes.get(&child_id) == Some(&hash) {
                                if trace {
                                    eprintln!(
                                            "[rwire-trace] se={child_id} nested of {parent_id}: skip: hash unchanged"
                                        );
                                }
                                false
                            } else {
                                hashes.insert(child_id, hash);
                                true
                            }
                        }
                        None => true,
                    };
                    if child_changed {
                        if trace {
                            eprintln!("[rwire-trace] se={child_id} nested of {parent_id}: RENDER");
                        }
                        collect_symbols_recursive_with_known(
                            &child,
                            &mut new_symbols,
                            symbol_map,
                            &mut current_next_idx,
                            &mut synced_counter,
                            states,
                        );
                        rendered_cache.insert(child_id, child);
                        has_updates = true;
                    }
                }
            }
        }
    }

    // Early return if no updates needed
    if !has_updates {
        if let Some(out) = discovered_out {
            *out = refreshed;
        }
        return Bytes::new();
    }

    // Emit symbol table if we have any NEW symbols
    if !new_symbols.is_empty() {
        if had_known {
            // Use SYMBOLS_EXTEND for incremental update
            buf.begin_symbols_extend(new_symbols.len() as u32, next_symbol_idx);
        } else {
            // Use regular SYMBOLS for full table
            buf.begin_symbols(new_symbols.len() as u32);
        }
        for sym in &new_symbols {
            buf.add_symbol(sym);
        }
    }

    // (No write-back needed: when `known_symbols` was supplied we interned new
    // strings directly into it above, so the connection's map is already current.)

    // Emit pass: use cached renders (no second render call).
    //
    // Each region is emitted at most once (the cache entry is taken below). Nested
    // synced regions are NOT folded into their parent's emission: the parent emits a
    // CREATE_SYNCED placeholder (so the morph preserves the live span) while the
    // nested region's own entry here emits its standalone GET_SYNCED + rebuild.

    // Nested regions encountered while re-rendering each region this pass, tagged with
    // their owning parent — the caller reconciles registrations from this.
    let mut discovered: Vec<SyncedElement> = Vec::new();

    let mut rerendered: Vec<u32> = Vec::new();
    for se in synced {
        // Use the cached render result (rendered exactly once above; taking the
        // entry guarantees each region is emitted at most once).
        if let Some(rendered) = rendered_cache.remove(&se.id) {
            rerendered.push(se.id);
            // Match nested regions only against THIS region's own children, so they
            // reuse their previous ids — while a sibling region's same-typed regions
            // (e.g. after a router view swap) are treated as new rather than hijacking
            // another region's live spans.
            let ids_by_type = children_by_parent.get(&se.id).unwrap_or(&no_children);
            let mut consumed_ids: HashSet<u32> = HashSet::new();

            let wrapper_ref = buf.get_synced(se.id);
            buf.clear_children(wrapper_ref);

            emit_update_element(
                &rendered,
                wrapper_ref,
                &mut buf,
                &*symbol_map,
                handlers,
                ids_by_type,
                &mut consumed_ids,
                &mut emit_synced_counter,
                states,
                Some(se.id),
                &mut discovered,
                client_actions.as_deref_mut(),
            );
        }
    }

    if let Some(out) = discovered_out {
        discovered.extend(refreshed);
        *out = discovered;
    }
    if let Some(out) = rerendered_out {
        *out = rerendered;
    }

    buf.end();

    // Lazy delivery: prepend MAP_DEF (element/event/attr/style-token names) then STYLE_DEF
    // (CSS rules) for anything this batch references that the connection hasn't received yet.
    // Both land before the body opcodes that use them.
    let mut prefix = mod_def_prefix(buf.referenced_exts());
    prefix.extend_from_slice(&match sent_maps {
        Some(sent) => map_def_prefix(buf.referenced_names(), sent),
        None => BytesMut::new(),
    });
    let style_prefix = match sent_css {
        Some(sent) => style_def_prefix(buf.referenced_styles(), sent),
        None => BytesMut::new(),
    };
    prefix.extend_from_slice(&style_prefix);
    let body = buf.finish();
    prepend(prefix, body)
}

/// Emit live value source/binding opcodes for an element (client-side only, so
/// identical on initial render and updates).
fn emit_live_bindings(buf: &mut OpcodeBuffer, ref_idx: u32, el: &ElementBuilder) {
    if let Some(ch) = el.live_source {
        buf.live_source(ref_idx, ch);
    }
    for bind in &el.live_binds {
        buf.live_bind(ref_idx, bind);
    }
}

static NEXT_LIVE_CHANNEL: AtomicU32 = AtomicU32::new(1);

/// Allocate a fresh live value channel (see [`ElementBuilder::live_source`]).
pub fn next_live_channel() -> u16 {
    (NEXT_LIVE_CHANNEL.fetch_add(1, Ordering::Relaxed) % 0x3FFF) as u16 + 1
}

/// The nested synced regions directly inside `el`'s render, in document order
/// (not descending into them: their content is rendered separately).
fn nested_synced_renderers(el: &ElementBuilder) -> Vec<Box<dyn SyncedRenderer>> {
    fn walk(el: &ElementBuilder, out: &mut Vec<Box<dyn SyncedRenderer>>) {
        match &el.synced {
            Some(r) => out.push(r.clone_box()),
            None => el.children.iter().for_each(|c| walk(c, out)),
        }
    }
    let mut out = Vec::new();
    walk(el, &mut out);
    out
}

/// The stable wire id for a handler binding.
///
/// Prefers the macro-assigned [`HandlerSpec::handler_id`]; for handlers built
/// without the macro (id `0`) it folds the runtime fn-pointer id to a non-zero
/// `u32` (stable within a process run, which is sufficient — a reconnecting
/// client re-renders and re-binds from scratch).
fn wire_handler_id(spec: &HandlerSpec, handler: &HandlerFn) -> u32 {
    let id = spec.handler_id();
    if id != 0 {
        return id;
    }
    let raw = handler.fn_id() as u64;
    let folded = ((raw ^ (raw >> 32)) as u32) & crate::state::HANDLER_ID_MAX;
    if folded == 0 {
        1
    } else {
        folded
    }
}

/// A region wrapper's own styles: its tokens, pseudo-classes and breakpoints
/// (`render_x().st([St::Flex1]).md([…])`). Its `.class()` and attributes are
/// not applied, live or static: a region's wrapper is the framework's.
fn emit_wrapper_styles(buf: &mut OpcodeBuffer, wrapper: u32, el: &ElementBuilder) {
    if !el.style_utils.is_empty() {
        buf.style_multi(wrapper, &el.style_utils);
    }
    for (pc_code, st_codes) in &el.pseudo_groups {
        buf.style_pseudo(wrapper, *pc_code, st_codes);
    }
    for (bp_code, st_codes) in &el.breakpoint_groups {
        buf.style_breakpoint(wrapper, *bp_code, st_codes);
    }
}

/// Emit an element and its children during a synced update.
///
/// This creates new DOM elements and appends them to the parent.
/// Event handlers are rebound using existing handler indices, or new handlers
/// are registered if they weren't present during initial render.
///
/// For an EXISTING nested synced element, this emits a CREATE_SYNCED placeholder
/// only (the morph preserves the live span; the region's own standalone update owns
/// its children). A genuinely new nested region is built inline.
#[allow(clippy::too_many_arguments)]
fn emit_update_element(
    el: &ElementBuilder,
    parent_ref: u32,
    buf: &mut OpcodeBuffer,
    symbol_map: &HashMap<String, u32>,
    handlers: &mut std::collections::HashMap<u32, HandlerFn>,
    ids_by_type: &NestedChildSlots,
    consumed_ids: &mut HashSet<u32>,
    synced_counter: &mut u32,
    states: &HashMap<TypeId, &(dyn Any + Send + Sync)>,
    enclosing_synced: Option<u32>,
    discovered: &mut Vec<SyncedElement>,
    mut client_actions: Option<&mut ClientActionIndices>,
) -> u32 {
    // Handle nested synced elements
    if let Some(renderer) = &el.synced {
        let state_type_id = renderer.state_type_id();

        // Resolve the wire id and whether this nested region already exists on the
        // client. A renderer with an identity is matched to the previous child that
        // carried the SAME identity — never positionally, so same-typed siblings can't
        // hijack each other's live spans when the parent's set of them changes. An
        // identity-less renderer matches the next unconsumed identity-less child of
        // its state type (document order), as before.
        let matched = ids_by_type.get(&state_type_id).and_then(|slots| {
            let wanted = renderer.identity();
            slots
                .iter()
                .find(|(id, slot_identity)| !consumed_ids.contains(id) && *slot_identity == wanted)
                .map(|(id, _)| *id)
        });
        let (synced_id, is_existing) = match matched {
            Some(id) => {
                consumed_ids.insert(id);
                (id, true)
            }
            None => {
                // No previous child to take over — a new region.
                let id = *synced_counter;
                *synced_counter += 1;
                (id, false)
            }
        };

        // Record every nested region encountered (existing or new) with its owning
        // parent, so the caller can reconcile a swapped view's registrations.
        discovered.push(SyncedElement {
            id: synced_id,
            state_type_id,
            renderer: renderer.clone_box(),
            deps: renderer.deps(),
            parent: enclosing_synced,
            reads: renderer.reads(),
        });

        let wrapper_ref = buf.create_synced(synced_id);
        emit_wrapper_styles(buf, wrapper_ref, el);

        if is_existing {
            // The region already exists on the client. Emit ONLY the wrapper as a
            // placeholder: the parent morph preserves the live span (the client's
            // `me` skips recursing into `__synced_` regions), and the region's OWN
            // standalone update reconciles its children - including removals.
            //
            // We deliberately do NOT mark it rendered, so the main emit loop still
            // emits its standalone CLEAR_CHILDREN + rebuild when its deps changed.
            // Rebuilding its content here instead would be discarded by that same
            // client short-circuit, leaving stale / append-only content.
        } else {
            // A genuinely new nested region: no standalone update covers it, so
            // build its content inline. It has no prior children, so its own nested
            // regions match against an empty scope (all fresh) rather than the
            // enclosing region's children. A read missing from the pass's map (a
            // memory state never seeded) renders from a fresh default so the span
            // is not left empty.
            if let Some(rendered) = render_in_pass(&**renderer, &renderer.reads(), states) {
                let child_ids: NestedChildSlots = HashMap::new();
                let mut child_consumed: HashSet<u32> = HashSet::new();
                emit_update_element(
                    &rendered,
                    wrapper_ref,
                    buf,
                    symbol_map,
                    handlers,
                    &child_ids,
                    &mut child_consumed,
                    synced_counter,
                    states,
                    Some(synced_id),
                    discovered,
                    client_actions.as_deref_mut(),
                );
            }
        }

        buf.append(parent_ref, wrapper_ref);
        return wrapper_ref;
    }

    // Create the element
    for e in &el.exts {
        buf.ref_ext(e);
    }
    let ref_idx = buf.create(el.el_type.as_u8());

    // Set class
    if let Some(ref class) = el.class {
        if let Some(&sym) = symbol_map.get(class) {
            buf.set_class(ref_idx, sym);
        }
    }

    // Set text content
    if let Some(ref text) = el.text {
        if let Some(&sym) = symbol_map.get(text) {
            buf.set_text(ref_idx, sym);
        }
    }

    // Set attributes
    for (key, value) in &el.attrs {
        if let (Some(&key_sym), Some(&val_sym)) = (symbol_map.get(key), symbol_map.get(value)) {
            buf.set_attr(ref_idx, key_sym, val_sym);
        }
    }

    // Set typed attributes (binary-encoded)
    for ta in &el.typed_attrs {
        match ta {
            TypedAttr::Enum(key, value) => {
                buf.set_attr_enum(ref_idx, key.as_u8(), value.as_u8());
            }
            TypedAttr::Bool(key) => {
                buf.set_attr_bool(ref_idx, key.as_u8());
            }
            TypedAttr::KeySym(key, value) => {
                if let Some(&val_sym) = symbol_map.get(value) {
                    buf.set_attr_key_sym(ref_idx, key.as_u8(), val_sym);
                }
            }
        }
    }

    // Morph key for keyed reordering
    if let Some(k) = el.key {
        buf.set_key(ref_idx, k);
    }
    if el.resize_handle {
        buf.bind_resize(ref_idx);
    }

    // Emit style tokens (binary-encoded styles)
    if !el.style_utils.is_empty() {
        if el.style_utils.len() >= 3 {
            buf.style_multi(ref_idx, &el.style_utils);
        } else {
            for &util in &el.style_utils {
                buf.style_util(ref_idx, util);
            }
        }
    }

    // Emit style property+value pairs
    for &(prop, value) in &el.style_props {
        buf.style_prop(ref_idx, prop, value);
    }

    // Emit pseudo-class groups
    for (pc_code, st_codes) in &el.pseudo_groups {
        buf.style_pseudo(ref_idx, *pc_code, st_codes);
    }

    // Emit breakpoint groups
    for (bp_code, st_codes) in &el.breakpoint_groups {
        buf.style_breakpoint(ref_idx, *bp_code, st_codes);
    }

    // Bind events - look up handler index from existing handlers by function pointer
    // If handler not found, register it as a new handler
    for (ev, spec) in &el.events {
        if let Some(handler) = &spec.remote_handler {
            // Register under the stable handler id (idempotent across renders).
            let handler_id = wire_handler_id(spec, handler);
            handlers
                .entry(handler_id)
                .or_insert_with(|| handler.clone());

            // Use BIND_REMOTE_PARAM if we have param bytes,
            // BIND_DEBOUNCED if debounced, otherwise BIND_REMOTE
            if *ev == Ev::Visible {
                let empty = Vec::new();
                let params = spec.param_bytes.as_ref().unwrap_or(&empty);
                buf.bind_sentinel(ref_idx, handler_id, params);
            } else if let Some(param_bytes) = &spec.param_bytes {
                buf.bind_remote_param(ref_idx, ev.as_u8(), handler_id, param_bytes);
            } else if spec.debounce_ms > 0 {
                buf.bind_debounced(ref_idx, ev.as_u8(), handler_id, spec.debounce_ms);
            } else {
                buf.bind_remote(ref_idx, ev.as_u8(), handler_id);
            }
        }
    }

    emit_live_bindings(buf, ref_idx, el);

    // Re-emit client-side action bindings (target/selector/toggle) against the
    // connection's slots, so elements regenerated by this synced update stay wired
    // to the same client-side target/selector state. A type with no slot yet (absent
    // from the first render) gets one here, `INIT`-ed before its first binding;
    // defaults follow `register_client_actions`, in the same element order.
    if let Some(ca) = client_actions.as_deref_mut() {
        for tb in &el.target_bindings {
            let idx = ca.target_slot(buf, tb.type_id, tb.default);
            buf.bind_target(ref_idx, idx, tb.st, tb.invert);
        }
        for tt in &el.target_toggles {
            let idx = ca.target_slot(buf, tt.type_id, false);
            buf.bind_toggle(ref_idx, tt.ev.as_u8(), idx);
        }
        for sb in &el.selector_bindings {
            let idx = ca.selector_slot(buf, sb.type_id, sb.default_val);
            buf.bind_selector(ref_idx, idx, sb.match_val, sb.st);
        }
        for ss in &el.selector_sets {
            let idx = ca.selector_slot(buf, ss.type_id, 0);
            buf.bind_select(ref_idx, ss.ev.as_u8(), idx, ss.val);
        }
        for tt in &el.timed_toggles {
            let idx = ca.target_slot(buf, tt.type_id, false);
            buf.bind_timed_toggle(ref_idx, tt.ev.as_u8(), idx, tt.delay_ms);
        }
        for at in &el.auto_toggles {
            let idx = ca.target_slot(buf, at.type_id, false);
            buf.auto_toggle(idx, at.delay_ms);
        }
    }

    // Recursively emit children (same enclosing region — regular elements are not a
    // synced boundary).
    for child in &el.children {
        emit_update_element(
            child,
            ref_idx,
            buf,
            symbol_map,
            handlers,
            ids_by_type,
            consumed_ids,
            synced_counter,
            states,
            enclosing_synced,
            discovered,
            client_actions.as_deref_mut(),
        );
    }

    // Append to parent
    buf.append(parent_ref, ref_idx);

    ref_idx
}

/// Collect symbols recursively with support for incremental symbol updates.
/// Only new symbols (not in the initial symbol_map) are added to new_symbols.
fn collect_symbols_recursive_with_known(
    el: &ElementBuilder,
    new_symbols: &mut Vec<String>,
    symbol_map: &mut HashMap<String, u32>,
    next_idx: &mut u32,
    synced_counter: &mut u32,
    states: &HashMap<TypeId, &(dyn Any + Send + Sync)>,
) {
    fn intern_with_known(
        s: &str,
        new_symbols: &mut Vec<String>,
        symbol_map: &mut HashMap<String, u32>,
        next_idx: &mut u32,
    ) {
        if symbol_map.contains_key(s) {
            return;
        }
        let idx = *next_idx;
        *next_idx += 1;
        new_symbols.push(s.to_string());
        symbol_map.insert(s.to_string(), idx);
    }

    // Handle synced elements - recursive symbol collection but NO wrapper ID interning
    // (using CREATE_SYNCED opcode instead)
    if let Some(renderer) = &el.synced {
        // Track synced ID but don't intern - using CREATE_SYNCED opcode instead
        *synced_counter += 1;

        // Render and collect symbols from the rendered content. A read missing
        // from the pass's map renders from a fresh default so the new region's
        // strings are interned (without this they were never sent and the region
        // painted empty).
        if let Some(rendered) = render_in_pass(&**renderer, &renderer.reads(), states) {
            collect_symbols_recursive_with_known(
                &rendered,
                new_symbols,
                symbol_map,
                next_idx,
                synced_counter,
                states,
            );
        }
        return;
    }

    if let Some(ref text) = el.text {
        intern_with_known(text, new_symbols, symbol_map, next_idx);
    }
    if let Some(ref class) = el.class {
        intern_with_known(class, new_symbols, symbol_map, next_idx);
    }
    for (key, value) in &el.attrs {
        intern_with_known(key, new_symbols, symbol_map, next_idx);
        intern_with_known(value, new_symbols, symbol_map, next_idx);
    }
    // Intern string values in typed attrs
    for ta in &el.typed_attrs {
        if let TypedAttr::KeySym(_, value) = ta {
            intern_with_known(value, new_symbols, symbol_map, next_idx);
        }
    }
    for child in &el.children {
        collect_symbols_recursive_with_known(
            child,
            new_symbols,
            symbol_map,
            next_idx,
            synced_counter,
            states,
        );
    }
}

#[cfg(test)]
mod map_def_tests {
    use super::*;
    use std::collections::{BTreeSet, HashSet};

    #[test]
    fn mod_def_prefix_format_and_emptiness() {
        let mut refs: BTreeSet<&'static str> = BTreeSet::new();
        assert!(mod_def_prefix(&refs).is_empty());
        refs.insert("vim");
        let bytes = mod_def_prefix(&refs);
        assert_eq!(
            &bytes[..],
            &[crate::protocol::opcodes::MOD_DEF, 1, 3, b'v', b'i', b'm']
        );
    }

    #[test]
    fn ext_rides_the_message_as_a_mod_def_prefix() {
        let element = el(El::Div).ext("vim").text("x");
        let mut ctx = BuildContext::new();
        ctx.collect_symbols(&element, &());
        ctx.emit(&element, &());
        let mut css = HashSet::new();
        let mut maps = HashSet::new();
        let bytes = ctx.finish_with_style_defs(&mut css, &mut maps);
        let needle = [crate::protocol::opcodes::MOD_DEF, 1, 3, b'v', b'i', b'm'];
        assert!(
            bytes.windows(needle.len()).any(|w| w == needle),
            "MOD_DEF hint missing from emission"
        );
    }

    #[test]
    fn map_def_prefix_encodes_names_and_dedups_per_connection() {
        // Element code 0x00 = "div", wire kind 0.
        let mut referenced = BTreeSet::new();
        referenced.insert((NAME_ELEMENT, 0u8));
        let mut sent: HashSet<(u8, u8)> = HashSet::new();

        let bytes = map_def_prefix(&referenced, &mut sent);
        assert_eq!(bytes[0], MAP_DEF);
        assert_eq!(bytes[1], 1, "count = 1 entry (varint)");
        assert_eq!(bytes[2], 0, "kind = element");
        assert_eq!(bytes[3], 0, "code = 0 (div)");
        assert_eq!(bytes[4], 3, "name length (varint)");
        assert_eq!(&bytes[5..8], b"div");

        // Same connection + same code → already delivered → nothing re-sent.
        assert!(map_def_prefix(&referenced, &mut sent).is_empty());
    }

    /// `El::Iframe` owns its element code, is named "iframe" in the table, and an
    /// emitted iframe carries that name to the client through `MAP_DEF` (as an HTML
    /// element, kind 0) along with its `src`.
    #[test]
    fn iframe_encodes_and_ships_its_name() {
        let code = El::Iframe.as_u8();
        assert_eq!(El::Iframe.name(), "iframe");
        assert_eq!(El::try_from(code), Ok(El::Iframe));
        let owners: Vec<_> = ELEMENT_MAPPINGS
            .iter()
            .filter(|(c, _)| *c == code)
            .collect();
        assert_eq!(owners, [&(code, "iframe")]);
        assert!(
            !SVG_ELEMENT_CODES.contains(&code),
            "iframe is an HTML element"
        );

        let src = "https://player.example/embed/42";
        let frame = el(El::Iframe).at_str(At::Src, src);
        let mut ctx = BuildContext::new();
        ctx.collect_symbols(&frame, &());
        ctx.emit(&frame, &());
        let mut css = HashSet::new();
        let mut maps = HashSet::new();
        let bytes = ctx.finish_with_style_defs(&mut css, &mut maps);

        let needle = [&[0u8, code, 6][..], b"iframe"].concat();
        assert!(
            bytes.windows(needle.len()).any(|w| w == needle),
            "MAP_DEF entry for iframe missing"
        );
        assert!(maps.contains(&(NAME_ELEMENT, code)));
        assert!(
            bytes.windows(src.len()).any(|w| w == src.as_bytes()),
            "src missing from the symbol table"
        );
        assert_eq!(
            frame.to_static_html(),
            format!("<iframe src=\"{src}\"></iframe>")
        );
    }

    /// `El::Time` owns its element code, is named "time" in the table, ships that
    /// name to the client through `MAP_DEF`, and renders `<time>` at SSR.
    #[test]
    fn time_encodes_and_ships_its_name() {
        let code = El::Time.as_u8();
        assert_eq!(El::Time.name(), "time");
        assert_eq!(El::try_from(code), Ok(El::Time));
        let owners: Vec<_> = ELEMENT_MAPPINGS
            .iter()
            .filter(|(c, _)| *c == code)
            .collect();
        assert_eq!(owners, [&(code, "time")]);
        assert!(
            !SVG_ELEMENT_CODES.contains(&code),
            "time is an HTML element"
        );

        let tree = el(El::Time).text("12:00");
        let mut ctx = BuildContext::new();
        ctx.collect_symbols(&tree, &());
        ctx.emit(&tree, &());
        let mut css = HashSet::new();
        let mut maps = HashSet::new();
        let bytes = ctx.finish_with_style_defs(&mut css, &mut maps);

        let needle = [&[0u8, code, 4][..], b"time"].concat();
        assert!(
            bytes.windows(needle.len()).any(|w| w == needle),
            "MAP_DEF entry for time missing"
        );
        assert!(maps.contains(&(NAME_ELEMENT, code)));
        assert_eq!(tree.to_static_html(), "<time>12:00</time>");
    }

    /// `El::B` owns its element code, is named "b" in the table, ships that
    /// name to the client through `MAP_DEF`, and renders `<b>` at SSR.
    #[test]
    fn b_encodes_and_ships_its_name() {
        let code = El::B.as_u8();
        assert_eq!(El::B.name(), "b");
        assert_eq!(El::try_from(code), Ok(El::B));
        let owners: Vec<_> = ELEMENT_MAPPINGS
            .iter()
            .filter(|(c, _)| *c == code)
            .collect();
        assert_eq!(owners, [&(code, "b")]);
        assert!(!SVG_ELEMENT_CODES.contains(&code), "b is an HTML element");

        let tree = el(El::B).text("bold");
        let mut ctx = BuildContext::new();
        ctx.collect_symbols(&tree, &());
        ctx.emit(&tree, &());
        let mut css = HashSet::new();
        let mut maps = HashSet::new();
        let bytes = ctx.finish_with_style_defs(&mut css, &mut maps);

        let needle = [&[0u8, code, 1][..], b"b"].concat();
        assert!(
            bytes.windows(needle.len()).any(|w| w == needle),
            "MAP_DEF entry for b missing"
        );
        assert!(maps.contains(&(NAME_ELEMENT, code)));
        assert_eq!(tree.to_static_html(), "<b>bold</b>");
    }

    /// The single SSR pass yields what the two separate static walks do.
    #[test]
    fn static_html_and_styles_match_the_separate_walks() {
        use crate::style_tokens::St;
        let tree = el(El::Div).style_util(St::FlexCenter).append([
            el(El::P).style_util(St::BgApp).text("a"),
            el(El::Input).style_util(St::FlexCenter),
        ]);
        let (html, keys) = tree.to_static_html_and_styles(&|_: &Read| None);
        assert_eq!(html, tree.to_static_html());
        assert_eq!(keys, tree.static_style_rules());
        assert_eq!(keys.len(), 2);
    }

    #[test]
    fn map_def_prefix_tags_svg_elements_with_kind_6() {
        // 0x18 is an SVG element code, so it is emitted with wire kind 6 — the client
        // sets both E[code] and SE[code]=1.
        let mut referenced = BTreeSet::new();
        referenced.insert((NAME_ELEMENT, 0x18u8));
        let mut sent: HashSet<(u8, u8)> = HashSet::new();
        let bytes = map_def_prefix(&referenced, &mut sent);
        assert_eq!(bytes[0], MAP_DEF);
        assert_eq!(bytes[2], 6, "svg element uses kind 6");
        assert_eq!(bytes[3], 0x18);
    }
}

#[cfg(test)]
mod client_action_update_tests {
    use super::*;
    use crate::action::{Selector, Target};
    use crate::protocol::opcodes::{BIND_SELECT, BIND_TOGGLE, INIT_SELECTOR, INIT_TARGET};
    use crate::style_tokens::St;

    struct TestTarget;
    impl Target for TestTarget {}

    struct OtherTarget;
    impl Target for OtherTarget {
        fn default_value() -> bool {
            true
        }
    }

    enum Tab {
        Second,
    }
    impl Selector for Tab {
        fn default_value() -> u8 {
            1
        }
        fn variant_value(&self) -> u8 {
            match self {
                Tab::Second => 2,
            }
        }
    }

    /// Drive `el` through the synced update emitter and return the produced
    /// opcode bytes.
    fn emit_update(
        el: ElementBuilder,
        client_actions: Option<&mut ClientActionIndices>,
    ) -> Vec<u8> {
        let mut buf = OpcodeBuffer::new();
        let mut handlers: HashMap<u32, HandlerFn> = HashMap::new();
        let ids_by_type: NestedChildSlots = HashMap::new();
        let mut consumed_ids: HashSet<u32> = HashSet::new();
        let mut synced_counter = 0u32;
        let states: HashMap<TypeId, &(dyn Any + Send + Sync)> = HashMap::new();
        let mut discovered: Vec<SyncedElement> = Vec::new();

        emit_update_element(
            &el,
            0,
            &mut buf,
            &HashMap::new(),
            &mut handlers,
            &ids_by_type,
            &mut consumed_ids,
            &mut synced_counter,
            &states,
            None,
            &mut discovered,
            client_actions,
        );
        buf.end();
        buf.finish().to_vec()
    }

    /// A single element carrying a `.toggle()` binding.
    fn emit_toggle_update(client_actions: Option<&mut ClientActionIndices>) -> Vec<u8> {
        emit_update(
            el(El::Button).text("x").toggle::<TestTarget>(Ev::Click),
            client_actions,
        )
    }

    fn find(bytes: &[u8], pattern: &[u8]) -> Option<usize> {
        bytes.windows(pattern.len()).position(|w| w == pattern)
    }

    #[test]
    fn synced_update_reemits_client_action_bindings() {
        // Regression for M1: a `.toggle()` inside a synced region must keep its
        // client-side binding after the region re-renders. With the index map the
        // update stream re-emits BIND_TOGGLE; without it (legacy behavior) it does not.
        let mut indices = ClientActionIndices::default();
        indices.targets.insert(TypeId::of::<TestTarget>(), 0);

        let with = emit_toggle_update(Some(&mut indices));
        assert!(
            with.contains(&BIND_TOGGLE),
            "expected BIND_TOGGLE (0x{BIND_TOGGLE:02x}) to be re-emitted on synced update"
        );
        // A slot the client already holds is not initialised again.
        assert!(find(&with, &[INIT_TARGET, 0]).is_none(), "{with:02x?}");

        // No index map → no client-action binding emitted (documents the old gap).
        let without = emit_toggle_update(None);
        assert!(!without.contains(&BIND_TOGGLE));
    }

    /// A connection whose first render had no `Target` at all (a reload of a
    /// page without one) meets one in a later update: the toggle must still
    /// arrive bound, or the control is dead for the rest of the connection.
    #[test]
    fn a_target_first_met_in_an_update_is_bound() {
        let mut first_render_had_none = ClientActionIndices::default();
        let bytes = emit_toggle_update(Some(&mut first_render_had_none));
        assert!(
            bytes.contains(&BIND_TOGGLE),
            "BIND_TOGGLE (0x{BIND_TOGGLE:02x}) missing: the toggle is dead"
        );
        // The client gets the slot, initialised before the binding uses it, and
        // the connection remembers it for the next updates.
        let init = find(&bytes, &[INIT_TARGET, 0, 0]).expect("INIT_TARGET for slot 0");
        assert!(bytes[init..].contains(&BIND_TOGGLE), "{bytes:02x?}");
        assert_eq!(
            first_render_had_none
                .targets
                .get(&TypeId::of::<TestTarget>()),
            Some(&0)
        );
        let again = emit_toggle_update(Some(&mut first_render_had_none));
        assert!(find(&again, &[INIT_TARGET, 0]).is_none(), "{again:02x?}");
    }

    /// A new type takes the next free slot, with its own default.
    #[test]
    fn a_new_target_takes_the_next_slot_with_its_default() {
        let mut indices = ClientActionIndices::default();
        indices.targets.insert(TypeId::of::<TestTarget>(), 0);
        let bytes = emit_update(
            el(El::Div).unless::<OtherTarget>(St::DisplayNone),
            Some(&mut indices),
        );
        assert!(find(&bytes, &[INIT_TARGET, 1, 1]).is_some(), "{bytes:02x?}");
        assert_eq!(indices.targets.get(&TypeId::of::<OtherTarget>()), Some(&1));
    }

    #[test]
    fn a_selector_first_met_in_an_update_is_bound() {
        let mut indices = ClientActionIndices::default();
        let bytes = emit_update(
            el(El::Button).select(Tab::Second, Ev::Click),
            Some(&mut indices),
        );
        let init = find(&bytes, &[INIT_SELECTOR, 0, 0]).expect("INIT_SELECTOR for slot 0");
        assert!(bytes[init..].contains(&BIND_SELECT), "{bytes:02x?}");
        assert_eq!(indices.selectors.get(&TypeId::of::<Tab>()), Some(&0));
    }
}

#[cfg(test)]
mod style_order_tests {
    use super::*;
    use crate::style_tokens::{St, StyleKey};

    /// The element's tokens after a sequence of `.st()` calls.
    fn after(calls: &[&[St]]) -> Vec<St> {
        let mut b = el(El::Div);
        for c in calls {
            b = b.st(c.iter().copied());
        }
        b.get_style_utils()
            .iter()
            .map(|&c| St::try_from(c).unwrap())
            .collect()
    }

    /// The earlier tokens a later `new` loses to, after `earlier`.
    fn loses(earlier: &[St], new: St) -> Vec<St> {
        let mut utils: Vec<u16> = earlier.iter().map(|s| s.as_u16()).collect();
        merge_style_util(&mut utils, new)
    }

    #[test]
    fn the_last_call_wins_within_a_property_group() {
        // The reported case: display:none after display:flex hides.
        assert_eq!(
            after(&[&[St::DisplayFlex], &[St::DisplayNone]]),
            [St::DisplayNone]
        );
        assert_eq!(
            after(&[&[St::DisplayNone], &[St::DisplayFlex]]),
            [St::DisplayFlex]
        );
        // Within one call too, and other tokens are kept in place.
        assert_eq!(
            after(&[&[St::BgApp, St::DisplayFlex, St::PMd, St::DisplayGrid]]),
            [St::BgApp, St::PMd, St::DisplayGrid]
        );
        // Position, padding, background, radius, flex: a full override replaces.
        assert_eq!(
            after(&[&[St::PositionAbsolute], &[St::PositionRelative]]),
            [St::PositionRelative]
        );
        assert_eq!(after(&[&[St::PLg], &[St::PMd]]), [St::PMd]);
        // Not a full override: BgShimmer also carries `background-size` and the
        // animation, which BgApp does not set, so it is kept beside it.
        assert_eq!(
            after(&[&[St::BgShimmer], &[St::BgApp]]),
            [St::BgShimmer, St::BgApp]
        );
        assert_eq!(
            after(&[&[St::RoundedTLg], &[St::RoundedMd]]),
            [St::RoundedMd]
        );
        assert_eq!(after(&[&[St::FlexGrow], &[St::Flex1]]), [St::Flex1]);
        // A repeated token moves to the end, once.
        assert_eq!(
            after(&[&[St::PMd, St::BgApp], &[St::PMd]]),
            [St::BgApp, St::PMd]
        );
    }

    #[test]
    fn shorthands_cover_their_longhands() {
        // padding covers padding-inline; margin covers margin-inline; inset covers top.
        assert_eq!(after(&[&[St::PxLg], &[St::PMd]]), [St::PMd]);
        assert_eq!(after(&[&[St::MxAuto], &[St::MAuto]]), [St::MAuto]);
        assert_eq!(after(&[&[St::Top0], &[St::Inset0]]), [St::Inset0]);
        // position+inset covers each of them.
        assert_eq!(
            after(&[&[St::PositionRelative, St::Inset0], &[St::AbsoluteFill]]),
            [St::AbsoluteFill]
        );
        // overflow covers overflow-x; border covers a side.
        assert_eq!(
            after(&[&[St::OverflowXAuto], &[St::OverflowHidden]]),
            [St::OverflowHidden]
        );
        assert_eq!(
            after(&[&[St::BorderB2Accent], &[St::BorderNone]]),
            [St::BorderNone]
        );
    }

    #[test]
    fn a_partial_overlap_keeps_both_and_reports_only_a_losing_later_call() {
        // Refinement whose code is higher: it wins on the shared side, no report.
        assert_eq!(
            after(&[&[St::BorderNone], &[St::BorderB2Accent]]),
            [St::BorderNone, St::BorderB2Accent]
        );
        assert!(loses(&[St::BorderNone], St::BorderB2Accent).is_empty());
        assert!(loses(&[St::PMd], St::PxLg).is_empty());
        // Lower code: the earlier token's rule comes later in the sheet, the call loses.
        assert_eq!(
            loses(&[St::FontInheritAll], St::TextXs),
            [St::FontInheritAll]
        );
        assert_eq!(loses(&[St::FlexCenter], St::DisplayGrid), [St::FlexCenter]);
        // Overflow: overflow-x (0x84) after Truncate's overflow (0x7E) wins.
        assert!(loses(&[St::Truncate], St::OverflowXAuto).is_empty());
        assert_eq!(loses(&[St::OverflowXAuto], St::Truncate), Vec::<St>::new());
        // Disjoint properties: nothing to say.
        assert!(loses(&[St::DisplayFlex], St::BgApp).is_empty());
    }

    #[test]
    fn hover_and_breakpoint_groups_are_untouched() {
        let b = el(El::Div)
            .st([St::BgApp])
            .hover([St::BgSubtle])
            .hover([St::BgMuted]);
        assert_eq!(b.get_style_utils(), [St::BgApp.as_u16()]);
        let hover: Vec<u16> = b
            .get_pseudo_groups()
            .iter()
            .flat_map(|(_, codes)| codes.iter().copied())
            .collect();
        assert!(hover.contains(&St::BgSubtle.as_u16()), "{hover:?}");
        assert!(hover.contains(&St::BgMuted.as_u16()), "{hover:?}");
        // A breakpoint group neither merges with the base tokens nor within itself.
        let b = el(El::Div)
            .st([St::DisplayFlex])
            .md([St::DisplayGrid])
            .md([St::DisplayNone]);
        assert_eq!(b.get_style_utils(), [St::DisplayFlex.as_u16()]);
        let md = crate::style_tokens::Bp::Md.as_u8();
        assert_eq!(
            b.get_breakpoint_groups(),
            [
                (md, vec![St::DisplayGrid.as_u16()]),
                (md, vec![St::DisplayNone.as_u16()])
            ]
        );
        // style_util goes through the same merge.
        let b = el(El::Div)
            .style_util(St::DisplayFlex)
            .style_util(St::DisplayNone);
        assert_eq!(b.get_style_utils(), [St::DisplayNone.as_u16()]);
    }

    /// Frozen on purpose (see the `st()` doc): `DisplayNone` covers only part of
    /// `FlexCenter`, so both stay and the element is still shown. The safe way is
    /// to choose one display token.
    #[test]
    fn display_none_after_a_compound_display_token_does_not_hide() {
        assert_eq!(
            after(&[&[St::FlexCenter], &[St::DisplayNone]]),
            [St::FlexCenter, St::DisplayNone]
        );
        // FlexCenter (0xB0) comes after DisplayNone (0x00) in the sheet: it wins
        // `display`, and the later call is the one reported.
        assert!(St::FlexCenter.as_u16() > St::DisplayNone.as_u16());
        assert_eq!(loses(&[St::FlexCenter], St::DisplayNone), [St::FlexCenter]);
        // The base CSS has no `[hidden]` rule to fall back on.
        assert!(!crate::theme::generate_base_css().contains("[hidden]"));
    }

    #[test]
    fn longhands_of_the_main_groups() {
        assert_eq!(St::DisplayNone.longhands(), ["display"]);
        assert_eq!(St::PxLg.longhands(), ["padding-left", "padding-right"]);
        assert_eq!(St::Inset0.longhands(), ["top", "right", "bottom", "left"]);
        assert!(St::Truncate.longhands().contains(&"overflow-y"));
        assert!(St::FontInheritAll.longhands().contains(&"font-size"));
        assert!(St::BgApp.longhands().contains(&"background-color"));
        assert!(St::BorderNone.longhands().contains(&"border-bottom-width"));
        // A token with nested rules styles other boxes: no set, never merged.
        assert!(St::SliderThumb.longhands().is_empty());
        assert_eq!(
            after(&[&[St::SliderThumb], &[St::BgApp]]),
            [St::SliderThumb, St::BgApp]
        );
    }

    #[test]
    fn sheet_order_follows_key_order_and_fits_a_varint() {
        use crate::style_tokens::UTIL_MAPPINGS;
        let max = UTIL_MAPPINGS.iter().map(|&(c, _)| c).max().unwrap();
        assert!(
            max < 4096,
            "token codes must stay below 4096 for sheet_order"
        );
        let mut keys: Vec<StyleKey> = Vec::new();
        for &(c, _) in UTIL_MAPPINGS.iter().step_by(7) {
            keys.push(StyleKey::Util(c));
            keys.push(StyleKey::Pseudo(0, c));
            keys.push(StyleKey::Pseudo(40, c));
            keys.push(StyleKey::Breakpoint(1, c));
            keys.push(StyleKey::Breakpoint(4, c));
        }
        keys.sort();
        let orders: Vec<u32> = keys.iter().map(|k| k.sheet_order()).collect();
        assert!(orders.windows(2).all(|w| w[0] < w[1]), "same order as Ord");
        assert!(StyleKey::Breakpoint(255, max).sheet_order() <= 4_210_687);
        assert!(
            StyleKey::Pseudo(255, max).sheet_order() < StyleKey::Breakpoint(0, 0).sheet_order()
        );
    }

    #[test]
    fn style_def_carries_the_order() {
        let mut referenced = BTreeSet::new();
        referenced.insert(StyleKey::Util(St::DisplayNone.as_u16()));
        let mut sent = HashSet::new();
        let buf = style_def_prefix(&referenced, &mut sent);
        // [STYLE_DEF, count=1, order=0, len, rule]
        assert_eq!(&buf[..3], &[STYLE_DEF, 1, 0]);
        assert_eq!(&buf[4..], b".u0{display:none}");
    }
}

#[cfg(test)]
mod raw_text_tests {
    use super::push_raw_text;

    /// A `<script>` whose text holds `<!--` then `<script>` would put the HTML
    /// parser in its "script data escaped" state, where the `</script>` that
    /// ends the element no longer does and the rest of the document is
    /// swallowed: `<!--` is neutralised in script text.
    #[test]
    fn script_text_cannot_open_an_escaped_state() {
        let mut out = String::from("<script>");
        push_raw_text(&mut out, "script", "var a = '<!--'; var b = '<script>';");
        out.push_str("</script><p>after</p>");
        assert!(!out.contains("<!--"), "{out}");
        assert!(out.contains("var a = '<\\!--'"), "{out}");
        // Only one `</script>`, the one that ends the element.
        assert_eq!(out.matches("</script>").count(), 1, "{out}");
        assert!(out.ends_with("</script><p>after</p>"), "{out}");
    }

    #[test]
    fn closing_sequences_are_neutralised_and_css_stays_raw() {
        let mut out = String::new();
        push_raw_text(&mut out, "style", "a>b{c:d}</style>");
        assert_eq!(out, "a>b{c:d}<\\/style>");
    }
}

#[cfg(test)]
mod content_hash_tests {
    use super::*;

    fn spec_with(handler_id: u32, params: Option<Vec<u8>>) -> HandlerSpec {
        HandlerSpec {
            storage_type: StorageType::Memory,
            state_type_id: None,
            remote_handler: None,
            param_bytes: params,
            changes: ChangeSet::all(),
            debounce_ms: 0,
            handler_id,
        }
    }

    #[test]
    fn event_handler_id_and_params_are_hashed() {
        let a = el(El::Div).on(Ev::Click, spec_with(7, Some(vec![1])));
        let same = el(El::Div).on(Ev::Click, spec_with(7, Some(vec![1])));
        let other_param = el(El::Div).on(Ev::Click, spec_with(7, Some(vec![2])));
        let other_handler = el(El::Div).on(Ev::Click, spec_with(8, Some(vec![1])));
        let no_params = el(El::Div).on(Ev::Click, spec_with(7, None));
        assert_eq!(a.content_hash(), same.content_hash());
        assert_ne!(
            a.content_hash(),
            other_param.content_hash(),
            "a param change alone must change the hash (sentinel re-arm)"
        );
        assert_ne!(
            a.content_hash(),
            other_handler.content_hash(),
            "the handler id must change the hash"
        );
        assert_ne!(
            a.content_hash(),
            no_params.content_hash(),
            "present vs absent params must differ"
        );
    }

    #[test]
    fn morph_key_is_hashed() {
        let a = el(El::Div).key(1u32);
        let same = el(El::Div).key(1u32);
        let other = el(El::Div).key(2u32);
        let none = el(El::Div);
        assert_eq!(a.content_hash(), same.content_hash());
        assert_ne!(a.content_hash(), other.content_hash());
        assert_ne!(a.content_hash(), none.content_hash());
    }
}

#[cfg(test)]
mod identity_renderer_tests {
    use super::*;

    struct Unit;
    impl Default for Unit {
        fn default() -> Self {
            Unit
        }
    }

    /// The macro's expansion for a named region plus `.with_identity(k)`:
    /// NameRenderer inside IdentityRenderer (multi-state renderers nest the
    /// same way).
    fn named_keyed_region() -> Box<dyn SyncedRenderer> {
        let inner = SyncedRendererImpl::<Unit> {
            render: Arc::new(|_| el(El::Div)),
            deps: RendererDeps::always(),
            storage_type: StorageType::Memory,
            table_name: None,
        };
        let named = NameRenderer {
            inner: Box::new(inner),
            name: "panel",
        };
        Box::new(IdentityRenderer {
            inner: Box::new(named),
            identity: 7,
        })
    }

    #[test]
    fn identity_renderer_forwards_name_and_every_accessor() {
        let r = named_keyed_region();
        assert_eq!(
            r.name(),
            Some("panel"),
            "with_identity must not drop the region name (RWIRE_TRACE loses it)"
        );
        assert_eq!(r.identity(), Some(7));
        assert_eq!(r.state_type_id(), TypeId::of::<Unit>());
        assert_eq!(r.storage_type(), StorageType::Memory);
        assert_eq!(r.table_name(), None);
        assert_eq!(r.deps(), RendererDeps::always());
        assert_eq!(r.reads().len(), 1);
        assert!(!r.is_outlet());
        assert!(r.render_with_state(&Unit).is_some());
        // The trace line prints the name next to the region id.
        assert_eq!(trace_label(3, r.name()), "3 (panel)");
        assert_eq!(
            format!("[rwire-trace] se={} RENDER", trace_label(3, r.name())),
            "[rwire-trace] se=3 (panel) RENDER"
        );
    }
}

#[cfg(test)]
mod text_encoding_tests {
    use super::{BuildContext, TextEncoding};

    fn ctx_with_words(words: &[&str]) -> BuildContext {
        let mut ctx = BuildContext::new();
        for (i, w) in words.iter().enumerate() {
            ctx.word_indices.insert((*w).to_string(), i as u8);
            ctx.words.push((*w).to_string());
        }
        ctx
    }

    /// Word encoding joins words with single spaces, so a text it would
    /// change keeps the symbol table: the space before a bold word in
    /// Markdown ("cible " then "wasm") used to vanish.
    #[test]
    fn word_encoding_never_changes_the_text() {
        let ctx = ctx_with_words(&["cible", "pour", "la", "une"]);
        for text in [
            "cible pour la ",
            " pour la une",
            "cible  pour la",
            "cible\npour la",
        ] {
            assert!(
                !matches!(ctx.choose_encoding(text), TextEncoding::Words(_)),
                "{text:?}"
            );
        }
        assert!(matches!(
            ctx.choose_encoding("cible pour la une"),
            TextEncoding::Words(_)
        ));
    }

    /// An integer encoding prints the number back: only a text that is its
    /// own canonical form may use it.
    #[test]
    fn integer_encoding_never_changes_the_text() {
        let ctx = BuildContext::new();
        assert!(matches!(ctx.choose_encoding("42"), TextEncoding::Int(42)));
        assert!(matches!(ctx.choose_encoding("-7"), TextEncoding::Int(-7)));
        for text in ["007", "+5"] {
            assert!(
                !matches!(ctx.choose_encoding(text), TextEncoding::Int(_)),
                "{text:?}"
            );
        }
    }
}
