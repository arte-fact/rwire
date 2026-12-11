//! rwire - WebSocket server with binary DOM opcodes and reactive state.
//!
//! This library provides:
//! - A binary protocol for efficient DOM manipulation
//! - WebSocket server infrastructure
//! - HTML capsule serving for the client-side runtime
//! - Fluent builder API for constructing components
//! - Reactive state management with synced elements
//!
//! # Example
//!
//! ```ignore
//! use rwire::{el, El, Ev, Server, State, handler, renderer};
//!
//! #[derive(State, Default)]
//! #[storage(memory)]
//! struct Counter {
//!     count: i32,
//! }
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     Server::bind("127.0.0.1:9000")?
//!         .root(build_counter)
//!         .run()
//!         .await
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

#[macro_use]
mod token_macro;

pub mod action;
pub mod actions;
mod asset_dir;
pub mod attr_tokens;
pub mod builder;
pub mod capsule;
pub mod capsule_gen;
mod compress;
pub mod config;
pub mod delegated_auth;
pub mod ext_socket;
pub mod form;
pub mod health;
pub mod icons;
pub mod item_ref;
pub mod metrics;
#[cfg(feature = "persist")]
pub mod persist;
pub mod protocol;
pub mod pwa;
pub mod registry;
pub mod router;
pub mod server;
pub mod session;
pub mod state;
pub mod store;
pub mod style;
pub mod style_groups;
pub mod style_tokens;
pub mod theme;
pub mod tokens;
pub mod tone;
pub mod url_safety;
// Builder API exports
pub use actions::{reflect_action, reflect_action_errors, ActionKey, Actions, Phase, Resolver};
pub use builder::{
    el, ElementBuilder, ElementKey, LiveBind, LiveOutput, LiveSource, LiveSum, Read, ReadSpec,
    StateLookup, StaticStates,
};

// Item reference exports
pub use item_ref::{ItemRef, IterWithRef};

// State exports
pub use state::{
    stable_handler_id, ChangeSet, EventContext, EventPayload, HandlerFn, HandlerSpec, MemoryState,
    PersistedState, RendererDeps, State, StorageType,
};

// Protocol exports
pub use protocol::{ClientEvent, DecodeError, El, Ev, OpcodeBuffer};

// Server exports
#[cfg(feature = "persist")]
pub use server::persist_task;
pub use server::{
    session_eviction_task, BroadcastMsg, Server, ServerBuilder, ServerWithRoot, SharedServerState,
    ROUTER_WITHOUT_OUTLET,
};

// Delegated authentication exports
pub use delegated_auth::{AuthRequest, DelegatedAuth, Identity, Validation};
pub use ext_socket::{ConnectionInfo, ExtSocket, NextTicket};
pub use server::{AUTH_CONFLICT, SHUTDOWN_GRACE};

// Store exports
pub use store::{JsonFileStore, MemoryStore, StateStore, StoreError};

// Persist exports
#[cfg(feature = "persist")]
pub use persist::{PersistError, PersistRegistry, PersistableType, SqliteStore};

// Re-export rusqlite for use in load_fn/save_fn implementations
#[cfg(feature = "persist")]
pub use rusqlite;

/// Emitted by `#[derive(State)]` for `#[storage(persisted)]`: nothing with the
/// `persist` feature.
#[cfg(feature = "persist")]
#[doc(hidden)]
#[macro_export]
macro_rules! __persisted_storage_check {
    () => {};
}

/// Emitted by `#[derive(State)]` for `#[storage(persisted)]`: without the
/// `persist` feature, a compile error rather than a silent fallback to memory.
#[cfg(not(feature = "persist"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __persisted_storage_check {
    () => {
        ::core::compile_error!(
            "`#[storage(persisted)]` needs rwire's `persist` feature (SQLite persistence), \
             which is disabled: enable it (`rwire = { features = [\"persist\"] }`, it is a \
             default feature) or use `#[storage(memory)]` / `#[storage(shared)]`"
        );
    };
}

// Config exports
pub use config::{ProxyDecision, ProxyResolver, ServerConfig, MIN_IDLE_TIMEOUT};

// Registry exports
pub use pwa::{Pwa, PwaDisplay};
pub use registry::{AdmissionError, ConnectionGuard, ConnectionRegistry};

// Health exports
pub use health::{HealthResponse, HealthStatus, ReadyResponse};

// Form exports
pub use form::{Field, FieldType, Form, ValidationRule};

// Router exports
pub use router::{outlet, CurrentRoute, Link, RouteParams, RoutePattern, Router};

// Style exports
pub use style::{ScopedClass, Style};

// Attribute token exports (binary-encoded attributes)
pub use attr_tokens::{At, Av};

// Style token exports (binary-encoded styles)
pub use style_tokens::{Bp, Pc, St, StyleKey, StyleProp, StyleValue};
pub use tone::Tone;

// Token exports
pub use tokens::css::minify_css;
pub use tokens::{color, font_size, font_weight, line_height, radius, shadow, space, transition};
pub use tokens::{ColorPalette, ColorScale};

// Theme exports
pub use theme::{
    css_var, generate_base_css, generate_theme_css, Density, Fonts, IntoPalette, IntoStyle,
    RadiusScale, ResolvedPalette, Theme, ThemeMode, ThemeProvider, ThemeStyle,
};

// Icon exports
pub use icons::{icon, icon_sized, icon_with_class, Icon};

// Capsule styling exports
pub use capsule_gen::{
    generate_capsule_css, generate_styled_capsule, render_static_page, CapsuleConfig,
};

// Metrics exports
pub use metrics::{Counter, Gauge, Histogram, Metrics};

// Session exports
pub use session::{Session, SessionId};

// Action exports (client-side targets & selectors)
pub use action::{Selector, Target};

// Macro re-exports
pub use rwire_macros::{component, handler, renderer, theme, Selector, State, Target};

// Re-export common types for convenience
pub use bytes::Bytes;
